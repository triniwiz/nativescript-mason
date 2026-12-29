//! `position: fixed` and `sticky`.
//!
//! A fixed box is a child of the outermost Mason element and a `StandIn` keeps its place where it
//! was written. Core lays it out from that place, against the root. Boxes lifted for their
//! `z-index` work the same way, see `stacking`.

use crate::element::{element_of, foreign_leaf, Element};
use crate::engine::{self, mason, StyleView};
use crate::{content, events, scroll, stacking};
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use mason_core::runs::{self, Flow};
use mason_core::style::StyleKeys;
use mason_core::StickyScroll;
use std::cell::{Cell, RefCell};

const FIXED: u8 = 3;
const STICKY: u8 = 4;
const OVERFLOW_VISIBLE: u8 = 0;
const OVERFLOW_CLIP: u8 = 3;
const STAND_IN_KEY: &str = "mason-stand-in";

thread_local! {
    static STAND_INS: Cell<usize> = const { Cell::new(0) };
    static PENDING: RefCell<Vec<glib::WeakRef<StandIn>>> = const { RefCell::new(Vec::new()) };
}

#[derive(Default)]
pub struct PositionState {
    /// How far a sticky box is from where it was laid out.
    shift: Cell<(f32, f32)>,
    /// The sticky boxes this element scrolls.
    sticky: RefCell<Vec<glib::WeakRef<Element>>>,
    /// A sticky child has to be placed again.
    pub stale: Cell<bool>,
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct StandIn {
        pub widget: glib::WeakRef<gtk::Widget>,
    }

    #[cfg_attr(not(target_env = "ohos"), glib::object_subclass)]
    impl ObjectSubclass for StandIn {
        const NAME: &'static str = "MasonStandIn";
        type Type = super::StandIn;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for StandIn {
        fn constructed(&self) {
            self.parent_constructed();
            STAND_INS.with(|n| n.set(n.get() + 1));
        }

        fn dispose(&self) {
            STAND_INS.with(|n| n.set(n.get() - 1));
        }
    }

    impl WidgetImpl for StandIn {
        fn root(&self) {
            self.parent_root();
            queue(&self.obj());
        }

        fn unroot(&self) {
            self.parent_unroot();
            queue(&self.obj());
        }
    }
}

glib::wrapper! {
    pub struct StandIn(ObjectSubclass<imp::StandIn>)
        @extends gtk::Widget,
        @implements gtk::Buildable, gtk::ConstraintTarget;
}

impl StandIn {
    pub fn widget(&self) -> Option<gtk::Widget> {
        self.imp().widget.upgrade()
    }

    /// The element, when it is lifted for its `z-index` and not fixed.
    fn stacked(&self) -> Option<Element> {
        let widget = self.widget()?;
        element_of(&widget).filter(|_| !is_fixed(&widget))
    }

    /// The element it is painted in: the outermost one for a fixed box.
    fn host(&self) -> Option<Element> {
        self.root()?;
        if let Some(el) = self.stacked() {
            return stacking::host(&el);
        }
        let mut host = None;
        let mut at = self.parent();
        while let Some(w) = at {
            if let Some(el) = w.downcast_ref::<Element>() {
                host = Some(el.clone());
            } else if !w.is::<gtk::Viewport>() && !w.is::<gtk::ScrolledWindow>() {
                break;
            }
            at = w.parent();
        }
        host
    }

    /// Whether everything around it down from the host is shown.
    fn is_shown(&self) -> bool {
        let mut at: Option<gtk::Widget> = Some(self.clone().upcast());
        while let Some(w) = at {
            if !w.is_visible() || !w.is_child_visible() {
                return false;
            }
            if w.downcast_ref::<Element>().is_some_and(|el| el.style().u8(StyleKeys::DISPLAY) == 0 && !el.is_contents()) {
                return false;
            }
            at = parent_of(&w).filter(|p| p.is::<Element>() || p.is::<gtk::Viewport>() || p.is::<gtk::ScrolledWindow>());
        }
        true
    }

    /// Whether a line of text around it has the box it is in as a tree of its own.
    fn is_in_line(&self) -> bool {
        if self.stacked().is_some() {
            return false;
        }
        let mut child: gtk::Widget = self.clone().upcast();
        while let Some(parent) = parent_of(&child) {
            let text = parent.downcast_ref::<Element>().is_some_and(|el| !el.lays_out_children());
            if text && !content::is_out_of_flow(&child) {
                return true;
            }
            child = parent;
        }
        false
    }
}

pub fn any_fixed() -> bool {
    STAND_INS.with(|n| n.get()) != 0
}

pub fn stand_in(widget: &gtk::Widget) -> Option<StandIn> {
    if !any_fixed() {
        return None;
    }
    unsafe { widget.data::<StandIn>(STAND_IN_KEY).map(|s| s.as_ref().clone()) }
}

/// A widget's parent in the document.
pub fn parent_of(widget: &gtk::Widget) -> Option<gtk::Widget> {
    match stand_in(widget) {
        Some(stand_in) => stand_in.parent(),
        None => widget.parent(),
    }
}

/// Whether `widget` is held by the element it is painted in rather than by its parent.
pub fn is_lifted(widget: &gtk::Widget) -> bool {
    stand_in(widget).is_some() && widget.parent().is_some()
}

pub fn lifted_in_lines(host: &Element) -> Vec<gtk::Widget> {
    if !any_fixed() {
        return Vec::new();
    }
    std::iter::successors(host.first_child(), |w| w.next_sibling())
        .filter(|w| is_lifted(w) && stand_in(w).is_some_and(|s| s.is_in_line()))
        .collect()
}

/// Its box in a line is no part of the host's tree, so the host lays it out itself.
pub fn is_laid_out_by_host(widget: &gtk::Widget) -> bool {
    is_lifted(widget) && stand_in(widget).is_some_and(|s| s.is_in_line())
}

pub fn is_fixed(widget: &gtk::Widget) -> bool {
    match element_of(widget) {
        Some(el) => {
            let style = el.style();
            style.u8(StyleKeys::POSITION) == FIXED && runs::flow_of(style.0) == Flow::OutOfFlow
        }
        None => StyleView(engine::style(&foreign_leaf(widget))).u8(StyleKeys::POSITION) == FIXED,
    }
}

/// What takes a child's place among its siblings: the child, or the stand-in of a fixed one.
pub fn placed(widget: &gtk::Widget) -> gtk::Widget {
    stand_in(widget).map_or_else(|| widget.clone(), Cast::upcast)
}

/// Gives a child painted elsewhere its stand-in, and takes back one that no longer is.
pub fn sync(widget: &gtk::Widget) {
    let lifted = is_fixed(widget) || stacking::is_lifted(widget);
    if lifted == stand_in(widget).is_some() {
        if let (true, Some(stand_in)) = (lifted, stand_in(widget)) {
            queue(&stand_in);
        }
        return;
    }
    if !lifted {
        release(widget);
        return;
    }
    Element::release_widget(widget);
    let stand_in: StandIn = glib::Object::new();
    stand_in.imp().widget.set(Some(widget));
    unsafe { widget.set_data(STAND_IN_KEY, stand_in) };
}

/// Takes a fixed box and its stand-in out.
pub fn release(widget: &gtk::Widget) {
    let Some(stand_in) = stand_in(widget) else { return };
    lower(widget);
    if stand_in.parent().is_some() {
        Element::release_widget(stand_in.upcast_ref());
    }
    unsafe {
        let _ = widget.steal_data::<StandIn>(STAND_IN_KEY);
    }
}

fn lower(widget: &gtk::Widget) {
    let Some(host) = widget.parent() else { return };
    widget.unparent();
    if let Some(el) = element_of(widget) {
        events::carry(&el, &[]);
    }
    if let Some(host) = host.downcast_ref::<Element>() {
        host.mark_children_dirty();
    }
}

fn queue(stand_in: &StandIn) {
    PENDING.with(|p| p.borrow_mut().push(stand_in.downgrade()));
    content::schedule();
}

/// The element `el` paints in may be another one.
pub fn rehost(el: &Element) {
    if let Some(stand_in) = stand_in(&scroll::outer(el)) {
        queue(&stand_in);
    }
}

/// Moves the lifted boxes whose surroundings changed; whether there were any.
pub fn flush() -> bool {
    let pending = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    for stand_in in pending.iter().filter_map(glib::WeakRef::upgrade) {
        let Some(widget) = stand_in.widget().filter(|w| self::stand_in(w).as_ref() == Some(&stand_in)) else {
            continue;
        };
        let host = stand_in.host();
        if host.is_some() && widget.parent().and_downcast::<Element>() == host {
            continue;
        }
        lower(&widget);
        let Some(host) = host else { continue };
        widget.insert_after(&host, host.last_child().as_ref());
        host.mark_children_dirty();
        if let Some(parent) = Element::mason_parent(&widget) {
            parent.mark_children_dirty();
        }
        if let Some(el) = element_of(&widget) {
            events::carry(&el, &listeners_around(&el));
        }
    }
    !pending.is_empty()
}

/// The elements a lifted box is written in whose GTK controllers its events no longer reach.
fn listeners_around(el: &Element) -> Vec<Element> {
    let mut chain = events::chain(el);
    chain.remove(0);
    chain.retain(|a| !el.is_ancestor(&events::anchor(a)));
    chain
}

pub fn listeners_changed(el: &Element) {
    for lifted in lifted_within(el) {
        events::carry(&lifted, &listeners_around(&lifted));
    }
}

/// The lifted boxes written somewhere in `el`.
fn lifted_within(el: &Element) -> Vec<Element> {
    let Some(root) = el.root().filter(|_| any_fixed()) else {
        return Vec::new();
    };
    fn walk(widget: &gtk::Widget, el: &Element, out: &mut Vec<Element>) {
        for child in std::iter::successors(widget.first_child(), |w| w.next_sibling()) {
            if let Some(lifted) = element_of(&child).filter(|_| is_lifted(&child)) {
                if listeners_around(&lifted).contains(el) {
                    out.push(lifted);
                }
            }
            walk(&child, el, out);
        }
    }
    let mut out = Vec::new();
    walk(root.upcast_ref(), el, &mut out);
    out
}

/// Where a lifted box goes in `host`. A fixed one doesn't scroll with it.
pub fn lifted_at(host: &Element, widget: &gtk::Widget, location: (f32, f32)) -> (f32, f32) {
    if is_fixed(widget) {
        let (x, y) = scroll::viewport_offset(host);
        return (location.0 + x, location.1 + y);
    }
    let (ox, oy) = scroll::offset(host);
    let (mut x, mut y) = (location.0 - ox, location.1 - oy);
    let mut at = parent_of(widget);
    while let Some(parent) = at.filter(|w| w != host.upcast_ref::<gtk::Widget>()) {
        at = parent_of(&parent);
        if let Some(outer) = &at {
            let (dx, dy) = crate::geometry::position(&parent, outer);
            (x, y) = (x + dx, y + dy);
        }
    }
    (x, y)
}

pub fn is_shown(widget: &gtk::Widget) -> bool {
    stand_in(widget).is_none_or(|s| s.is_shown())
}

pub fn shift(el: &Element) -> (f32, f32) {
    el.imp().position.shift.get()
}

fn is_scroller(el: &Element) -> bool {
    let style = el.style();
    let scrolls = |key| !matches!(style.u8(key), OVERFLOW_VISIBLE | OVERFLOW_CLIP);
    scrolls(StyleKeys::OVERFLOW_X) || scrolls(StyleKeys::OVERFLOW_Y) || scroll::window_of(el).is_some()
}

fn is_sticky(el: &Element) -> bool {
    el.style().u8(StyleKeys::POSITION) == STICKY
}

/// How far `child` is held from `location`, where its parent would place it.
pub fn stick(child: &gtk::Widget, location: (f32, f32)) -> (f32, f32) {
    let Some(el) = element_of(child) else {
        return (0.0, 0.0);
    };
    let by = if is_sticky(&el) { held(child, &el, location) } else { (0.0, 0.0) };
    el.imp().position.shift.set(by);
    by
}

fn held(child: &gtk::Widget, el: &Element, location: (f32, f32)) -> (f32, f32) {
    let mut origin = location;
    let mut at = child.parent();
    let scroller = loop {
        let Some(widget) = at else { return (0.0, 0.0) };
        if let Some(found) = widget.downcast_ref::<Element>().filter(|el| is_scroller(el)) {
            break found.clone();
        }
        at = widget.parent();
        if let Some(parent) = &at {
            let (x, y) = crate::geometry::position(&widget, parent);
            origin = (origin.0 + x, origin.1 + y);
        }
    };
    {
        let mut sticky = scroller.imp().position.sticky.borrow_mut();
        sticky.retain(|s| s.upgrade().is_some());
        if !sticky.iter().any(|s| s.upgrade().as_ref() == Some(el)) {
            sticky.push(el.downgrade());
        }
    }
    let (offset, _, port) = scroll::range(&scroller);
    mason().sticky_shift(
        el.node().id(),
        scroller.node().id(),
        StickyScroll {
            origin,
            offset: (offset.0 as f32, offset.1 as f32),
            port,
        },
    )
}

/// Places the sticky boxes in `el` again, after it scrolled or was laid out.
pub fn restick(el: &Element) {
    el.imp().position.sticky.borrow_mut().retain(|s| {
        let Some(sticky) = s.upgrade().filter(is_sticky) else {
            return false;
        };
        let widget = scroll::window_of(&sticky).map_or_else(|| sticky.clone().upcast(), |w| w.upcast::<gtk::Widget>());
        let Some(parent) = widget.parent() else { return false };
        if parent != *el {
            if let Some(parent) = parent.downcast_ref::<Element>() {
                parent.imp().position.stale.set(true);
            }
            parent.queue_allocate();
        }
        true
    });
}

/// The window around `el` scrolled it.
pub fn window_scrolled(el: &Element) {
    let holds_lifted = any_fixed() && el.last_child().is_some_and(|c| is_lifted(&c));
    if holds_lifted || !el.imp().position.sticky.borrow().is_empty() {
        el.imp().position.stale.set(true);
        el.queue_allocate();
        restick(el);
    }
}
