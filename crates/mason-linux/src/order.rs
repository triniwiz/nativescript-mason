//! A widget's children in document order. GTK draws and picks them in the order it holds them,
//! which is the painting order here, so an element whose two orders differ keeps the document's.

use crate::element::{element_of, Element};
use crate::positioning::{self, StandIn};
use crate::stacking;
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

fn held(widget: &gtk::Widget) -> Vec<gtk::Widget> {
    std::iter::successors(widget.first_child(), |w| w.next_sibling()).collect()
}

fn authored(el: &Element) -> Vec<gtk::Widget> {
    let mut held = held(el.upcast_ref());
    let order = el.imp().order.borrow();
    if order.is_empty() {
        return held;
    }
    let at = |w: &gtk::Widget| order.iter().position(|o| o.upgrade().as_ref() == Some(w)).unwrap_or(usize::MAX);
    held.sort_by_cached_key(at);
    held
}

/// The children in document order: a fixed box where it was written, not where it is drawn.
pub fn children(widget: &gtk::Widget) -> Vec<gtk::Widget> {
    let mut children = widget.downcast_ref::<Element>().map_or_else(|| held(widget), authored);
    if positioning::any_fixed() {
        children.retain(|c| !positioning::is_lifted(c));
        for child in &mut children {
            if let Some(stand_in) = child.downcast_ref::<StandIn>() {
                *child = stand_in.widget().unwrap_or_else(|| child.clone());
            }
        }
    }
    children
}

pub const PLAIN: i64 = 0;
/// Positioned boxes without a `z-index`: over plain ones, under any `z-index` above 0.
const POSITIONED: i64 = 1;

/// Where a child paints among its siblings.
pub fn key(child: &gtk::Widget) -> i64 {
    let Some(el) = element_of(child) else {
        return if positioning::is_lifted(child) { POSITIONED } else { PLAIN };
    };
    match stacking::z_index(&el) {
        0 if stacking::is_positioned(&el) => POSITIONED,
        z => z as i64 * 2,
    }
}

fn put(el: &Element, children: &[gtk::Widget]) {
    let mut after: Option<&gtk::Widget> = None;
    for child in children {
        if child.prev_sibling().as_ref() != after {
            child.insert_after(el, after);
        }
        after = Some(child);
    }
}

/// Back to document order, before children are added or moved.
pub fn restore(el: &Element) {
    if !el.imp().order.borrow().is_empty() {
        put(el, &authored(el));
        el.imp().order.take();
    }
}

pub fn arrange(el: &Element) {
    let document = authored(el);
    let mut painted = document.clone();
    painted.sort_by_cached_key(key);
    put(el, &painted);
    let order = if painted == document {
        Vec::new()
    } else {
        document.iter().map(ObjectExt::downgrade).collect::<Vec<glib::WeakRef<gtk::Widget>>>()
    };
    el.imp().order.replace(order);
}
