//! How far `position: sticky` moves a box from where it was laid out.

use crate::style::utils::resolve_calc;
use crate::style::TABLE_PART_TABLE;
use crate::tree::Id;
use crate::Mason;
use taffy::ResolveOrZero;

/// A scroll container's scrolling, in platform pixels.
#[derive(Clone, Copy, Debug, Default)]
pub struct StickyScroll {
    /// Where the sticky box was laid out, from the container's border box without the scrolling.
    pub origin: (f32, f32),
    pub offset: (f32, f32),
    /// The container's size when another view scrolls it; its own box if none.
    pub port: Option<(f32, f32)>,
}

/// One axis: the box and what holds it as (start, end), and its insets.
fn shift(area: (f32, f32), port: (f32, f32), within: (f32, f32), insets: [Option<f32>; 2]) -> f32 {
    let mut by = 0.0;
    if let Some(end) = insets[1] {
        let wanted = port.1 - end - area.1;
        by = wanted.max((within.0 - area.0).min(0.0)).min(0.0);
    }
    if let Some(start) = insets[0] {
        let wanted = port.0 + start - (area.0 + by);
        by += wanted.min((within.1 - (area.1 + by)).max(0.0)).max(0.0);
    }
    by
}

impl Mason {
    pub fn sticky_shift(&self, id: Id, scroller: Id, scroll: StickyScroll) -> (f32, f32) {
        let tree = self.0.inner();
        let (Some(node), true) = (tree.nodes.get(id), tree.nodes.contains_key(scroller)) else {
            return (0.0, 0.0);
        };
        let layout = tree.placed_layout(id, tree.use_rounding);
        let outer = tree.placed_layout(scroller, tree.use_rounding);
        let start =
            |l: &taffy::Layout| [l.border.left + l.padding.left, l.border.top + l.padding.top];
        let end = |l: &taffy::Layout| {
            [
                l.border.right + l.padding.right,
                l.border.bottom + l.padding.bottom,
            ]
        };
        let port = scroll
            .port
            .map_or([outer.size.width, outer.size.height], |(w, h)| [w, h]);
        let origin = [scroll.origin.0, scroll.origin.1];
        let offset = [scroll.offset.0, scroll.offset.1];
        let size = [layout.size.width, layout.size.height];
        let margin = [
            (layout.margin.left, layout.margin.right),
            (layout.margin.top, layout.margin.bottom),
        ];
        // Parts of a table stick within the whole table.
        let mut within = tree.box_parent(id);
        let mut at = [origin[0] - layout.location.x, origin[1] - layout.location.y];
        if node.style().table_part() != 0 {
            while let Some(part) = within.filter(|p| {
                *p != scroller && tree.nodes[*p].style().table_part() > TABLE_PART_TABLE
            }) {
                let l = tree.placed_layout(part, tree.use_rounding);
                at = [at[0] - l.location.x, at[1] - l.location.y];
                within = tree.box_parent(part);
            }
        }
        let within: [(f32, f32); 2] = match within.filter(|p| *p != scroller) {
            Some(parent) => {
                let l = tree.placed_layout(parent, tree.use_rounding);
                let size = [l.size.width, l.size.height];
                [0, 1].map(|i| (at[i] + start(&l)[i], at[i] + size[i] - end(&l)[i]))
            }
            None => {
                let o = outer.scrollable_overflow_rect;
                let content = [outer.border.left + o.right(), outer.border.top + o.bottom()];
                let padding = [outer.padding.right, outer.padding.bottom];
                [0, 1].map(|i| {
                    let box_end = port[i] - end(&outer)[i];
                    (start(&outer)[i], box_end.max(content[i] - padding[i]))
                })
            }
        };
        let view = [0, 1].map(|i| {
            let from = offset[i] + start(&outer)[i];
            (from, (offset[i] + port[i] - end(&outer)[i]).max(from))
        });
        let inset = node.style().get_inset();
        let sides = [(inset.left, inset.right), (inset.top, inset.bottom)];
        let [x, y] = [0, 1].map(|i| {
            let basis = Some(view[i].1 - view[i].0);
            let length = |v: taffy::LengthPercentageAuto| {
                (!v.is_auto()).then(|| v.resolve_or_zero(basis, resolve_calc))
            };
            shift(
                (origin[i], origin[i] + size[i]),
                view[i],
                (within[i].0 + margin[i].0, within[i].1 - margin[i].1),
                [length(sides[i].0), length(sides[i].1)],
            )
        });
        (x, y)
    }
}
