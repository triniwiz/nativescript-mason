//! 3D transforms. A child is allocated with the map the core gives for it, as a matrix that keeps
//! points of its plane where that map puts them.

use crate::element::{element_of, Element};
use crate::engine::{self, mason};
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{graphene, gsk};
use mason_core::css::filter::LengthBasis;
use mason_core::style::{StyleKeys, SPACE_PRESERVE, SPACE_TRANSFORMED};
use mason_core::{Layout, Placed};
use std::cell::{Cell, RefCell};

thread_local! {
    static USED: Cell<bool> = const { Cell::new(false) };
    static PICKS_IN: RefCell<Option<Element>> = const { RefCell::new(None) };
}

#[derive(Default)]
pub struct SpaceState {
    /// It shows its hidden back: it is neither painted nor hit.
    pub is_hidden: Cell<bool>,
    /// Quarter pixels towards the viewer among siblings in 3D.
    pub depth: Cell<i64>,
    /// Row-major, from its plane to its parent's, when it isn't allocated a 2D transform.
    map: Cell<Option<[f32; 9]>>,
}

fn preserves(el: &Element) -> bool {
    el.style().u8(StyleKeys::SPACE_3D) & SPACE_PRESERVE as u8 != 0
}

/// Whether it is a stacking context because its children are in 3D.
pub fn is_space(el: &Element) -> bool {
    preserves(el) || el.style().f32(StyleKeys::PERSPECTIVE) > 0.0
}

/// Keeps the transform for the core; an empty one removes it.
pub fn set_transform(el: &Element, css: &str, basis: LengthBasis) {
    let node = el.node();
    let is_3d = mason().set_transform(node.id(), css, basis, 1.0);
    if is_3d {
        USED.with(|u| u.set(true));
    }
    let at = StyleKeys::SPACE_3D as usize;
    let bit = SPACE_TRANSFORMED as u8;
    let has = el.css_ref().matrix.is_some();
    if (engine::style(&node)[at] & bit != 0) != has {
        engine::style_mut(&node)[at] ^= bit;
    }
    changed(el);
}

/// The children of a turned box have to be placed again, though their own style is as it was.
pub fn changed(el: &Element) {
    if !preserves(el) {
        return;
    }
    el.queue_allocate();
    let mut child = el.first_child();
    while let Some(c) = child {
        child = c.next_sibling();
        if let Some(child) = element_of(&c) {
            changed(&child);
        }
    }
}

pub fn style_changed(el: &Element) {
    if is_space(el) {
        USED.with(|u| u.set(true));
    }
    if !USED.with(Cell::get) {
        return;
    }
    el.queue_allocate();
    changed(el);
}

#[cfg(not(target_env = "ohos"))]
fn is_software(el: &Element) -> bool {
    el.native().and_then(|n| n.renderer()).is_some_and(|r| r.type_().name() == "GskCairoRenderer")
}

#[cfg(target_env = "ohos")]
fn is_software(_el: &Element) -> bool {
    false
}

/// Row-major, for row vectors.
fn matrix(m: &[f32; 9]) -> gsk::Transform {
    let m = graphene::Matrix::from_float([
        m[0], m[3], 0.0, m[6], m[1], m[4], 0.0, m[7], 0.0, 0.0, 1.0, 0.0, m[2], m[5], 0.0, m[8],
    ]);
    gsk::Transform::new().matrix(&m)
}

/// The flat map that agrees with `m` at the middle of the box.
fn flattened(m: &[f32; 9], (x, y): (f32, f32)) -> Option<gsk::Transform> {
    let w = m[6] * x + m[7] * y + m[8];
    let (px, py) = ((m[0] * x + m[1] * y + m[2]) / w, (m[3] * x + m[4] * y + m[5]) / w);
    let [a, c] = [0, 1].map(|i| (m[i] - px * m[6 + i]) / w);
    let [b, d] = [0, 1].map(|i| (m[3 + i] - py * m[6 + i]) / w);
    crate::css::transform_2d(&[a, b, c, d, px - a * x - c * y, py - b * x - d * y].map(f64::from))
}

/// How `parent` allocates `child`, `None` when nothing around it is in 3D.
pub fn place(parent: &Element, child: &gtk::Widget, l: &Layout) -> Option<gsk::Transform> {
    if !USED.with(Cell::get) {
        return None;
    }
    let placed: Option<Placed> = mason().placed_in_3d(Element::child_node(child).id());
    if let Some(el) = element_of(child) {
        let state = &el.imp().space;
        state.depth.set(placed.and_then(|p| p.depth).map_or(0, |d| (d * 4.0).round() as i64));
        let map = placed.filter(|_| !is_software(parent)).map(|p| {
            let (m, (x, y)) = (p.matrix, (l.location.x, l.location.y));
            std::array::from_fn(|i| m[i] + [x, y, 0.0][i / 3] * m[6 + i % 3])
        });
        state.map.set(map);
        let hidden = placed.is_some_and(|p| p.hidden);
        if state.is_hidden.replace(hidden) != hidden {
            parent.queue_draw();
        }
    }
    let placed = placed?;
    if is_software(parent) {
        return flattened(&placed.matrix, (l.size.width / 2.0, l.size.height / 2.0));
    }
    Some(matrix(&placed.matrix))
}

pub fn is_hidden(child: &gtk::Widget) -> bool {
    USED.with(Cell::get) && element_of(child).is_some_and(|el| el.imp().space.is_hidden.get())
}

#[cfg(not(target_env = "ohos"))]
pub fn is_mapped(child: &Element) -> bool {
    child.imp().space.map.get().is_some()
}

pub fn depth(child: &gtk::Widget) -> i64 {
    if !USED.with(Cell::get) {
        return 0;
    }
    element_of(child).map_or(0, |el| el.imp().space.depth.get())
}

/// Picks inside `el`, whose own coordinates `x` and `y` are in.
#[cfg(not(target_env = "ohos"))]
pub fn pick_in(el: &Element, x: f64, y: f64) -> Option<gtk::Widget> {
    PICKS_IN.with(|p| p.replace(Some(el.clone())));
    let picked = el.pick(x, y, gtk::PickFlags::DEFAULT);
    PICKS_IN.with(|p| p.take());
    picked
}

/// Where a point GTK picks at is in `el`: it maps points back through a matrix without dividing
/// by w, for `el` and everything in it.
pub fn picked_point(el: &Element, x: f64, y: f64) -> (f64, f64) {
    if !USED.with(Cell::get) {
        return (x, y);
    }
    let start = PICKS_IN.with(|p| p.borrow().clone());
    let chain: Vec<gtk::Widget> = std::iter::successors(Some(el.clone().upcast::<gtk::Widget>()), |w| w.parent())
        .take_while(|w| start.as_ref().map_or(true, |s| w != s))
        .collect();
    let map_of = |w: &gtk::Widget| w.downcast_ref::<Element>().and_then(|e| e.imp().space.map.get());
    let Some(outermost) = chain.iter().rposition(|w| map_of(w).is_some()) else {
        return (x, y);
    };
    let mut at = (x, y);
    for widget in &chain[..=outermost] {
        let Some(parent) = widget.parent() else { return (x, y) };
        at = match map_of(widget) {
            Some(map) => undivided(&map, at),
            None => {
                let point = graphene::Point::new(at.0 as f32, at.1 as f32);
                widget.compute_point(&parent, &point).map_or(at, |p| (p.x() as f64, p.y() as f64))
            }
        };
    }
    let point = graphene::Point::new(at.0 as f32, at.1 as f32);
    let from = chain[outermost].parent();
    from.and_then(|from| from.compute_point(el, &point)).map_or((x, y), |p| (p.x() as f64, p.y() as f64))
}

/// The point the inverse of `m` takes to (x, y) when only its first two rows are read.
fn undivided(m: &[f32; 9], (x, y): (f64, f64)) -> (f64, f64) {
    let m = m.map(f64::from);
    let minor = |a: usize, b: usize, c: usize, d: usize| m[a] * m[d] - m[b] * m[c];
    let det = m[0] * minor(4, 5, 7, 8) - m[1] * minor(3, 5, 6, 8) + m[2] * minor(3, 4, 6, 7);
    let [a, b, e] = [minor(4, 5, 7, 8), minor(2, 1, 8, 7), minor(1, 2, 4, 5)].map(|v| v / det);
    let [c, d, f] = [minor(5, 3, 8, 6), minor(0, 2, 6, 8), minor(2, 0, 5, 3)].map(|v| v / det);
    let (x, y, by) = (x - e, y - f, a * d - b * c);
    ((d * x - b * y) / by, (a * y - c * x) / by)
}
