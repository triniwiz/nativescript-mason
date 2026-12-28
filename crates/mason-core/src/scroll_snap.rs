//! Where a scroll container comes to rest under CSS scroll snap.

use crate::css::scroll_snap::{margin, padding, STOP_ALWAYS};
use crate::style::{Overflow, StyleKeys, WritingMode};
use crate::style::{
    SCROLL_SNAP_BLOCK, SCROLL_SNAP_INLINE, SCROLL_SNAP_MANDATORY, SCROLL_SNAP_X, SCROLL_SNAP_Y,
};
use crate::tree::{resolved_writing_mode, Id, TreeInner};
use crate::Mason;

/// How far a `proximity` container reaches for a snap position, in scrollports.
const PROXIMITY: f32 = 1.0 / 3.0;
const EPSILON: f32 = 0.01;

/// A scroll about to end, in the container's own (platform pixel) scroll offsets.
#[derive(Clone, Copy, Debug)]
pub struct SnapScroll {
    pub from: (f32, f32),
    pub to: (f32, f32),
    /// The largest offsets.
    pub max: (f32, f32),
    /// A fling or a relative scroll: it doesn't go back, and stops at `scroll-snap-stop: always`.
    pub directional: bool,
    /// The scrollport's size when another view scrolls the container; its own padding box if none.
    pub port: Option<(f32, f32)>,
}

struct Area {
    id: Id,
    /// Start and end on x and y, with the scroll margins, from the scrolled content's origin.
    span: [(f32, f32); 2],
    align: [u8; 2],
    stop: bool,
}

#[derive(Clone, Copy)]
struct Hit {
    id: Id,
    offset: f32,
    /// Offsets on the other axis that keep the area in sight.
    visible: (f32, f32),
}

struct Container {
    /// The snapport in the scrollport, on x and y.
    port: [(f32, f32); 2],
    size: [f32; 2],
    max: [f32; 2],
    axes: [bool; 2],
    mandatory: bool,
    areas: Vec<Area>,
}

fn is_scroll_container(o: Overflow) -> bool {
    !matches!(o, Overflow::Visible | Overflow::Clip)
}

fn collect(tree: &TreeInner, parent: Id, origin: (f32, f32), vertical: bool, out: &mut Vec<Area>) {
    for &id in tree.children.get(parent).into_iter().flatten() {
        let Some(node) = tree.nodes.get(id) else {
            continue;
        };
        let style = node.style();
        if style.get_display() == taffy::Display::None
            || style.get_position() == taffy::Position::Fixed
        {
            continue;
        }
        let layout = tree.placed_layout(id, tree.use_rounding);
        let (x, y) = (origin.0 + layout.location.x, origin.1 + layout.location.y);
        let data = style.data();
        let align = data[StyleKeys::SCROLL_SNAP_ALIGN as usize];
        if align & 0xf != 0 && !style.is_contents() {
            let [t, r, b, l] = margin(data);
            let (block, inline) = (align & 3, align >> 2 & 3);
            out.push(Area {
                id,
                span: [
                    (x - l, x + layout.size.width + r),
                    (y - t, y + layout.size.height + b),
                ],
                align: if vertical {
                    [block, inline]
                } else {
                    [inline, block]
                },
                stop: align & STOP_ALWAYS != 0,
            });
        }
        let overflow = style.get_overflow();
        if !is_scroll_container(overflow.x) && !is_scroll_container(overflow.y) {
            collect(tree, id, (x, y), vertical, out);
        }
    }
}

impl Container {
    fn of(tree: &TreeInner, id: Id, max: (f32, f32), port: Option<(f32, f32)>) -> Option<Self> {
        let node = tree.nodes.get(id)?;
        let data = node.style().data();
        let kind = data[StyleKeys::SCROLL_SNAP_TYPE as usize] as i8;
        if kind == 0 {
            return None;
        }
        let vertical = resolved_writing_mode(tree, id) != WritingMode::HorizontalTb;
        let layout = tree.placed_layout(id, tree.use_rounding);
        let border = layout.border;
        let size = port.map_or(
            [
                (layout.size.width - border.left - border.right).max(0.0),
                (layout.size.height - border.top - border.bottom).max(0.0),
            ],
            |(w, h)| [w.max(0.0), h.max(0.0)],
        );
        let [t, r, b, l] = padding(data, size[0], size[1]);
        let axes = match kind & !SCROLL_SNAP_MANDATORY {
            SCROLL_SNAP_X => [true, false],
            SCROLL_SNAP_Y => [false, true],
            SCROLL_SNAP_BLOCK => [vertical, !vertical],
            SCROLL_SNAP_INLINE => [!vertical, vertical],
            _ => [true, true],
        };
        let mut areas = Vec::new();
        collect(tree, id, (-border.left, -border.top), vertical, &mut areas);
        Some(Self {
            port: [(l, size[0] - r), (t, size[1] - b)],
            size,
            max: [max.0.max(0.0), max.1.max(0.0)],
            axes,
            mandatory: kind & SCROLL_SNAP_MANDATORY != 0,
            areas,
        })
    }

    /// Where `area` snaps for a scroll meant to end at `to`: anywhere it covers the snapport.
    fn offset(&self, area: &Area, axis: usize, to: f32) -> f32 {
        let ((start, end), (from, until)) = (area.span[axis], self.port[axis]);
        let at_start = start - from;
        let at_end = end - until;
        let offset = if at_end > at_start && to >= at_start && to <= at_end {
            to
        } else if at_end > at_start && area.align[axis] != 2 {
            to.clamp(at_start, at_end)
        } else {
            match area.align[axis] {
                1 => at_start,
                2 => (at_start + at_end) / 2.0,
                _ => at_end,
            }
        };
        offset.clamp(0.0, self.max[axis])
    }

    fn hit(&self, area: &Area, axis: usize, to: f32) -> Hit {
        let (start, end) = area.span[1 - axis];
        let (from, until) = self.port[1 - axis];
        Hit {
            id: area.id,
            offset: self.offset(area, axis, to),
            visible: (start - until, end - from),
        }
    }

    /// The nearest position to `to` whose area stays in sight with the other axis at `cross`.
    fn nearest(
        &self,
        axis: usize,
        to: f32,
        cross: f32,
        with: Option<Hit>,
        valid: impl Fn(&Area, f32) -> bool,
        mut range: f32,
    ) -> Option<Hit> {
        let mut best = None;
        for area in self.areas.iter().filter(|a| a.align[axis] != 0) {
            let hit = self.hit(area, axis, to);
            let in_sight = |range: (f32, f32), at: f32| at > range.0 && at < range.1;
            if !in_sight(hit.visible, cross)
                || with.is_some_and(|w| !in_sight(w.visible, hit.offset))
                || !valid(area, hit.offset)
            {
                continue;
            }
            let distance = (hit.offset - to).abs();
            if distance < range {
                range = distance;
                best = Some(hit);
            }
        }
        best
    }

    fn find(
        &self,
        axis: usize,
        scroll: &SnapScroll,
        cross: f32,
        with: Option<Hit>,
    ) -> Option<Hit> {
        let pick = |p: (f32, f32)| if axis == 0 { p.0 } else { p.1 };
        let max = self.max[axis];
        let from = pick(scroll.from).clamp(0.0, max);
        let to = pick(scroll.to);
        let range = if self.mandatory {
            f32::INFINITY
        } else {
            self.size[axis] * PROXIMITY
        };
        let distance = to - from;
        if !scroll.directional || distance.abs() < EPSILON {
            return self.nearest(axis, to.clamp(0.0, max), cross, with, |_, _| true, range);
        }
        let ahead = |at: f32| (at - from) * distance.signum() > EPSILON;
        let hit = self.nearest(axis, to, cross, with, |_, at| ahead(at), range);
        if let Some(hit) = hit {
            let stop = self.nearest(
                axis,
                from,
                cross,
                with,
                |area, at| area.stop && ahead(at) && (at - from).abs() < (hit.offset - from).abs(),
                f32::INFINITY,
            );
            return stop.or(Some(hit));
        }
        if !self.mandatory {
            return None;
        }
        self.nearest(axis, from, cross, with, |_, _| true, range)
    }

    fn snap(&self, scroll: &SnapScroll) -> [Option<Hit>; 2] {
        let to = [
            scroll.to.0.clamp(0.0, self.max[0]),
            scroll.to.1.clamp(0.0, self.max[1]),
        ];
        let moves = [
            (scroll.to.0 - scroll.from.0).abs() > EPSILON,
            (scroll.to.1 - scroll.from.1).abs() > EPSILON,
        ];
        let mut hits = [None, None];
        for axis in 0..2 {
            if self.axes[axis] && (!scroll.directional || moves[axis]) {
                hits[axis] = self.find(axis, scroll, to[1 - axis], None);
            }
        }
        let [Some(x), Some(y)] = hits else {
            return hits;
        };
        let sees = |a: Hit, b: Hit| b.offset > a.visible.0 && b.offset < a.visible.1;
        if !sees(x, y) || !sees(y, x) {
            // keep the closer axis and look again on the other
            let keep = ((x.offset - to[0]).abs() > (y.offset - to[1]).abs()) as usize;
            let kept = [x, y][keep];
            hits[1 - keep] = self.find(1 - keep, scroll, kept.offset, Some(kept));
        }
        hits
    }
}

impl Mason {
    /// Where the scroll container `id` comes to rest for `scroll`, and `None` when it doesn't snap.
    pub fn snap_scroll(&mut self, id: Id, scroll: SnapScroll) -> Option<(f32, f32)> {
        let mut tree = self.0.inner_mut();
        let container = Container::of(&tree, id, scroll.max, scroll.port)?;
        let [x, y] = container.snap(&scroll);
        if scroll.directional {
            let kept = tree.snapped.get(id).copied().unwrap_or_default();
            let of = |hit: Option<Hit>, moved: bool, kept| {
                if moved {
                    hit.map(|h| (h.id, h.offset))
                } else {
                    kept
                }
            };
            let ids = [
                of(x, (scroll.to.0 - scroll.from.0).abs() > EPSILON, kept[0]),
                of(y, (scroll.to.1 - scroll.from.1).abs() > EPSILON, kept[1]),
            ];
            tree.snapped.insert(id, ids);
        } else {
            tree.snapped
                .insert(id, [x, y].map(|hit| hit.map(|h| (h.id, h.offset))));
        }
        Some((
            x.map_or(scroll.to.0.clamp(0.0, container.max[0]), |h| h.offset),
            y.map_or(scroll.to.1.clamp(0.0, container.max[1]), |h| h.offset),
        ))
    }

    /// The offset after a layout: what the container was snapped to stays snapped.
    pub fn resnap_scroll(
        &mut self,
        id: Id,
        at: (f32, f32),
        max: (f32, f32),
        port: Option<(f32, f32)>,
    ) -> Option<(f32, f32)> {
        let kept = {
            let tree = self.0.inner();
            let container = Container::of(&tree, id, max, port)?;
            let snapped = tree.snapped.get(id).copied().unwrap_or_default();
            let offset = |axis: usize, at: f32| {
                let (target, was) = snapped[axis].filter(|_| container.axes[axis])?;
                // it was scrolled away since, by more than a shorter range
                if (at - was.min(container.max[axis])).abs() > 1.0 {
                    return None;
                }
                let area = container.areas.iter().find(|a| a.id == target)?;
                (area.align[axis] != 0).then(|| container.offset(area, axis, at))
            };
            (offset(0, at.0), offset(1, at.1))
        };
        let to = (kept.0.unwrap_or(at.0), kept.1.unwrap_or(at.1));
        self.snap_scroll(
            id,
            SnapScroll {
                from: to,
                to,
                max,
                directional: false,
                port,
            },
        )
    }

    /// `scroll-padding` of a scroll container: top, right, bottom, left.
    pub fn scroll_padding(&self, id: Id, port: Option<(f32, f32)>) -> [f32; 4] {
        let tree = self.0.inner();
        let Some(node) = tree.nodes.get(id) else {
            return [0.0; 4];
        };
        let layout = tree.placed_layout(id, tree.use_rounding);
        let border = layout.border;
        let (w, h) = port.unwrap_or((
            layout.size.width - border.left - border.right,
            layout.size.height - border.top - border.bottom,
        ));
        padding(node.style().data(), w.max(0.0), h.max(0.0))
    }

    /// `scroll-margin`: top, right, bottom, left.
    pub fn scroll_margin(&self, id: Id) -> [f32; 4] {
        let tree = self.0.inner();
        tree.nodes
            .get(id)
            .map_or([0.0; 4], |node| margin(node.style().data()))
    }
}
