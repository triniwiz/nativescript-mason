//! `z-index` and stacking contexts.
//!
//! A box with a `z-index` or a blend mode paints among the children of the nearest element around
//! it that is a stacking context. When that isn't its parent it is lifted there, as a fixed box is to the root.

use crate::element::{element_of, Element};
use crate::engine::StyleView;
use crate::{content, positioning, scroll, space};
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use mason_core::runs::{self, Grouping};
use mason_core::style::utils::{STACKING_ISOLATE, STACKING_Z_INDEX};
use mason_core::style::StyleKeys;
use std::cell::{Cell, RefCell};

const FIXED: u8 = 3;
const STICKY: u8 = 4;

thread_local! {
    /// The elements with a `z-index`, a blend mode or `isolation: isolate`.
    static NUMBERED: RefCell<Vec<glib::WeakRef<Element>>> = const { RefCell::new(Vec::new()) };
    static BLENDS: Cell<bool> = const { Cell::new(false) };
    static STALE: Cell<bool> = const { Cell::new(false) };
}

#[derive(Default)]
pub struct StackingState {
    is_known: Cell<bool>,
    is_context: Cell<bool>,
    order: Cell<i64>,
    blend: Cell<u8>,
    /// Painted in the element it stacks in rather than in its parent.
    pub is_lifted: Cell<bool>,
}

fn has_z_index(style: &StyleView) -> bool {
    style.u8(StyleKeys::STACKING) & STACKING_Z_INDEX as u8 != 0
}

/// Whether its parent lays it out as a flex or grid item.
fn is_item(el: &Element) -> bool {
    let mut at = positioning::parent_of(&scroll::outer(el));
    while let Some(parent) = at.and_then(|w| Element::from_widget(&w)) {
        if !parent.is_contents() {
            return runs::grouping_of(parent.style().0) == Grouping::Items;
        }
        at = positioning::parent_of(parent.upcast_ref());
    }
    false
}

fn is_numbered(el: &Element) -> bool {
    let style = el.style();
    has_z_index(&style) && (runs::is_positioned(style.0) || is_item(el))
}

/// 0 when it has none that applies.
pub fn z_index(el: &Element) -> i32 {
    if is_numbered(el) { el.style().i32(StyleKeys::Z_INDEX) } else { 0 }
}

/// Index into the core's `BLEND_MODES`, 0 for `normal`.
pub fn blend_mode(el: &Element) -> u8 {
    el.style().u8(StyleKeys::MIX_BLEND_MODE)
}

pub fn any_blends() -> bool {
    BLENDS.with(Cell::get)
}

fn is_isolated(el: &Element) -> bool {
    blend_mode(el) != 0 || el.style().u8(StyleKeys::STACKING) & STACKING_ISOLATE as u8 != 0
}

fn has_effects(el: &Element) -> bool {
    let css = el.css_ref();
    is_isolated(el)
        || scroll::outer(el).opacity() < 1.0
        || css.transform(1.0, 1.0).is_some()
        || !css.filters.is_empty()
        || !css.backdrop.is_empty()
        || css.mask.is_some()
        || space::is_space(el)
}

/// Whether it paints with the positioned boxes.
pub fn is_positioned(el: &Element) -> bool {
    runs::is_positioned(el.style().0) || has_effects(el)
}

fn is_context(el: &Element) -> bool {
    matches!(el.style().u8(StyleKeys::POSITION), FIXED | STICKY)
        || is_numbered(el)
        || has_effects(el)
}

// A box can't leave what clips or scrolls it, or the text that lays it out.
fn confines(el: &Element) -> bool {
    el.overflow_clips() || scroll::window_of(el).is_some() || !el.lays_out_children()
}

/// The element `el` paints in when that isn't its parent.
pub fn host(el: &Element) -> Option<Element> {
    if z_index(el) == 0 && !is_isolated(el) || matches!(el.style().u8(StyleKeys::POSITION), FIXED | STICKY) {
        return None;
    }
    let widget = scroll::outer(el);
    let parent = Element::from_widget(&positioning::parent_of(&widget)?)?;
    if !parent.lays_out_children() && !content::is_out_of_flow(el.upcast_ref()) {
        return None;
    }
    let mut at = parent.clone();
    while !is_context(&at) && (at == parent && !parent.lays_out_children() || !confines(&at)) {
        let outer = positioning::parent_of(&scroll::outer(&at));
        let Some(next) = outer.and_then(|w| Element::from_widget(&w)) else { break };
        at = next;
    }
    (at != parent && at.lays_out_children()).then_some(at)
}

/// Call when a style changed.
pub fn style_changed(el: &Element) {
    let state = &el.imp().stacking;
    let blend = blend_mode(el);
    if (has_z_index(&el.style()) || is_isolated(el)) && !state.is_known.replace(true) {
        NUMBERED.with(|n| n.borrow_mut().push(el.downgrade()));
    }
    let order = crate::order::key(el.upcast_ref());
    let context = is_context(el);
    if state.blend.replace(blend) != blend {
        BLENDS.with(|b| b.set(true));
        // Inline text of its own mode isn't merged into its parent's.
        std::iter::successors(el.parent(), |w| w.parent()).take(2).for_each(|w| w.queue_draw());
        invalidate();
    }
    let moved = state.order.replace(order) != order;
    if moved {
        let above = std::iter::successors(el.parent(), |w| w.parent()).find(|w| w.is::<Element>());
        if let Some(parent) = above {
            parent.queue_allocate();
        }
    }
    if (state.is_context.replace(context) != context || moved) && NUMBERED.with(|n| !n.borrow().is_empty()) {
        invalidate();
    }
}

fn invalidate() {
    STALE.with(|s| s.set(true));
    content::schedule();
}

/// Call when an element was put in a tree.
pub fn rooted(el: &Element) {
    if el.imp().stacking.is_known.get() {
        invalidate();
    }
}

/// Lifts and lowers the boxes whose surroundings changed; whether there were any.
pub fn flush() -> bool {
    if !STALE.with(|s| s.replace(false)) {
        return false;
    }
    let numbered = NUMBERED.with(|n| {
        n.borrow_mut().retain(|el| el.upgrade().is_some());
        n.borrow().clone()
    });
    for el in numbered.iter().filter_map(glib::WeakRef::upgrade) {
        let lifted = host(&el).is_some();
        if el.imp().stacking.is_lifted.replace(lifted) != lifted {
            content::requeue(&el);
        } else if lifted {
            positioning::rehost(&el);
        }
    }
    true
}

/// Opacity and transforms change without a style: what they moved is found at the next layout.
pub fn check() {
    let differs = NUMBERED.with(|n| {
        n.borrow().iter().filter_map(glib::WeakRef::upgrade).any(|el| {
            let host = host(&el);
            let held = el.imp().stacking.is_lifted.get();
            host.is_some() != held || held && scroll::outer(&el).parent().and_downcast::<Element>() != host
        })
    });
    if differs {
        invalidate();
    }
}

pub fn is_lifted(widget: &gtk::Widget) -> bool {
    element_of(widget).is_some_and(|el| el.imp().stacking.is_lifted.get())
}
