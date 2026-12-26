//! Element geometry for `getBoundingClientRect` and `offset*`, in CSS pixels.

use crate::element::{element_of, Element};
use crate::engine;
use crate::events::anchor;
use crate::{positioning, stacking};
use gtk::graphene::{Point, Rect};
use gtk::prelude::*;

fn flushed(widget: &gtk::Widget) -> Option<Element> {
    let el = Element::from_widget(widget);
    if let Some(el) = el.clone().or_else(|| Element::mason_parent(widget)) {
        anchor(&el).flush_layout();
    }
    el
}

/// In the window with transforms applied: one box, or one for each line of an inline element.
pub fn client_rects(widget: &gtk::Widget) -> Vec<Rect> {
    let el = flushed(widget);
    if el.as_ref().is_some_and(|el| el.is_undisplayed() || el.is_contents()) {
        return Vec::new();
    }
    let host = el.as_ref().map_or_else(|| widget.clone(), |el| anchor(el).upcast());
    let Some(root) = host.root().filter(|_| host.is_mapped()) else {
        return Vec::new();
    };
    match el.filter(|el| el.upcast_ref::<gtk::Widget>() != &host) {
        Some(nested) => {
            let Some(to_root) = host.compute_transform(&root) else {
                return Vec::new();
            };
            let host = host.downcast::<Element>().expect("a text element");
            crate::text::rects_of(&host, &nested).iter().map(|r| to_root.transform_bounds(r)).collect()
        }
        None => host.compute_bounds(&root).into_iter().collect(),
    }
}

/// left and top from the padding edge of `ancestor` (or the outermost Mason element), width and
/// height, then the borders and the paddings (top, right, bottom, left), before transforms and scrolling.
pub fn offset_box(widget: &gtk::Widget, ancestor: Option<&gtk::Widget>) -> [f32; 12] {
    let el = flushed(widget);
    let host = el.as_ref().map_or_else(|| widget.clone(), |el| anchor(el).upcast());
    let nested = el.as_ref().filter(|el| el.upcast_ref::<gtk::Widget>() != &host);
    let (mut w, mut h) = (widget.width() as f32, widget.height() as f32);
    let (mut x, mut y) = (0.0, 0.0);
    if let Some(nested) = nested {
        let rects = crate::text::rects_of(host.downcast_ref().expect("a text element"), nested);
        let all = rects.into_iter().reduce(|a, b| a.union(&b)).unwrap_or_else(Rect::zero);
        (x, y, w, h) = (all.x(), all.y(), all.width(), all.height());
    } else if let Some(el) = el.as_ref().filter(|el| !el.is_layout_root()) {
        (w, h) = el.layout_size();
    }
    let mut at = host.clone();
    while Some(&at) != ancestor {
        let parent = if stacking::is_lifted(&at) { positioning::parent_of(&at) } else { at.parent() };
        let Some(parent) = parent else { break };
        if ancestor.is_none() && Element::from_widget(&parent).is_none() {
            break;
        }
        let (dx, dy) = position(&at, &parent);
        x += dx;
        y += dy;
        at = parent;
    }
    if let Some(edge) = Element::from_widget(&at).filter(|_| at != host) {
        let border = engine::layout(edge.node().id()).border;
        x -= border.left;
        y -= border.top;
    }
    let mut out = [0.0; 12];
    out[..4].copy_from_slice(&[x, y, w, h]);
    if let Some(node) = el.as_ref().and_then(|el| el.try_node()) {
        let l = engine::layout(node.id());
        out[4..8].copy_from_slice(&[l.border.top, l.border.right, l.border.bottom, l.border.left]);
        out[8..].copy_from_slice(&[l.padding.top, l.padding.right, l.padding.bottom, l.padding.left]);
    }
    out
}

/// A widget's place in its parent, without the parent's scrolling.
pub fn position(widget: &gtk::Widget, parent: &gtk::Widget) -> (f32, f32) {
    let Some(host) = parent.downcast_ref::<Element>() else {
        let at = widget.compute_point(parent, &Point::zero());
        return at.map_or((0.0, 0.0), |p| (p.x(), p.y()));
    };
    if host.text_state().is_some() && !crate::content::is_out_of_flow(widget) {
        let at = widget.compute_point(parent, &Point::zero());
        return at.map_or((0.0, 0.0), |p| (p.x(), p.y()));
    }
    let l = engine::layout(Element::child_node(widget).id());
    let (dx, dy) = element_of(widget).map_or((0.0, 0.0), |el| crate::positioning::shift(&el));
    (l.location.x + dx, l.location.y + dy)
}
