//! Text selection and CSS `user-select`. The app has one selection at a time, as a document has.

use crate::element::Element;
use crate::events::{self, EventInit};
use crate::text;
use gtk::gdk;
use gtk::glib;
use gtk::graphene::{Point, Rect};
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::{Cell, RefCell};

const NONE: i32 = 1;
const TEXT: i32 = 2;
const ALL: i32 = 3;

/// How far a press moves before it selects, and what still counts as a tap.
const SLOP: f64 = 4.0;
const HIGHLIGHT: (f32, f32, f32, f32) = (0.21, 0.52, 0.89, 0.35);

#[derive(Default)]
pub struct SelectState {
    user_select: Cell<i32>,
    range: Cell<(usize, usize)>,
    /// Shows the text cursor set by a selectable text.
    beam: Cell<bool>,
}

#[derive(Clone, PartialEq)]
struct Mark {
    host: Element,
    at: usize,
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Unit {
    #[default]
    Char,
    Word,
    Block,
}

#[derive(Default)]
struct State {
    /// What the press selected; dragging extends from it.
    base: Option<(Mark, Mark)>,
    unit: Unit,
    selected: Vec<Element>,
    /// The texts a drag can reach, in document order.
    reach: Vec<Element>,
    dragging: bool,
    pointer: (f64, f64),
    press: (f64, f64),
    last_press: (u32, i32),
    changed: glib::WeakRef<Element>,
    notifying: bool,
}

thread_local! {
    static USED: Cell<bool> = const { Cell::new(false) };
    static STATE: RefCell<State> = RefCell::default();
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

fn of(el: &Element) -> &SelectState {
    &el.imp().selection
}

pub fn set_user_select(el: &Element, value: i32) {
    of(el).user_select.set(value);
    USED.with(|u| u.set(true));
    if with(|s| s.base.is_some()) {
        refresh();
    }
}

/// `auto` takes the parent's value; nothing is selectable until an ancestor says so.
fn used(el: &Element) -> i32 {
    for el in events::chain(el) {
        if el.is_control() {
            return NONE;
        }
        match of(&el).user_select.get() {
            0 => {}
            value => return value,
        }
    }
    NONE
}

pub fn selectable(el: &Element) -> bool {
    USED.with(|u| u.get()) && used(el) != NONE
}

fn text_of(host: &Element) -> String {
    text::laid_out(host).unwrap_or_default()
}

/// The parts of a paragraph that can be selected; nested elements have a `user-select` of their own.
fn segments(host: &Element) -> Vec<(usize, usize)> {
    let len = text_of(host).len();
    let nested: Vec<(usize, usize, bool)> = host.text_state().as_ref().map_or_else(Vec::new, |s| {
        s.ranges.borrow().iter().map(|(a, b, el)| (*a as usize, *b as usize, used(el) != NONE)).collect()
    });
    let whole = used(host) != NONE;
    let mut edges: Vec<usize> = nested.iter().flat_map(|(a, b, _)| [*a, *b]).chain([0, len]).collect();
    edges.retain(|e| *e <= len);
    edges.sort_unstable();
    edges.dedup();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for pair in edges.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let inner = nested.iter().rev().filter(|n| n.0 <= a && b <= n.1).min_by_key(|n| n.1 - n.0);
        if !inner.map_or(whole, |n| n.2) {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.1 == a => last.1 = b,
            _ => out.push((a, b)),
        }
    }
    out
}

/// The selectable texts under a widget, in document order.
fn collect(widget: &gtk::Widget, out: &mut Vec<Element>) {
    if !widget.is_mapped() {
        return;
    }
    if let Some(el) = Element::from_widget(widget) {
        if el.is_control() {
            return;
        }
        if el.text_state().is_some() && !el.lays_out_children() && !segments(&el).is_empty() {
            out.push(el);
        }
    }
    let mut child = widget.first_child();
    while let Some(c) = child {
        collect(&c, out);
        child = c.next_sibling();
    }
}

fn texts(widget: &impl IsA<gtk::Widget>) -> Vec<Element> {
    let mut out = Vec::new();
    collect(widget.upcast_ref(), &mut out);
    out
}

/// The caret position nearest a point of the window.
fn locate(window: &gtk::Widget, x: f64, y: f64, texts: &[Element]) -> Option<Mark> {
    let away = |at: f32, from: f32, size: f32| (from - at).max(at - from - size).max(0.0);
    let (x, y) = (x as f32, y as f32);
    let host = texts
        .iter()
        .filter_map(|host| host.compute_bounds(window).map(|b| (host, b)))
        .min_by(|(_, a), (_, b)| {
            let far = |r: &Rect| (away(y, r.y(), r.height()), away(x, r.x(), r.width()));
            far(a).partial_cmp(&far(b)).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(host, _)| host.clone())?;
    let at = window.compute_point(&host, &Point::new(x, y))?;
    let at = text::index_at(&host, at.x() as f64, at.y() as f64);
    Some(Mark { host, at })
}

fn whole(texts: &[Element]) -> Option<(Mark, Mark)> {
    let (first, last) = (texts.first()?.clone(), texts.last()?.clone());
    let at = text_of(&last).len();
    Some((Mark { host: first, at: 0 }, Mark { host: last, at }))
}

/// Everything in the outermost `user-select: all` element around a position.
fn all_around(mark: &Mark) -> Option<(Mark, Mark)> {
    let nested = mark.host.text_state().as_ref().and_then(|s| {
        let ranges = s.ranges.borrow();
        let around = ranges.iter().rev().filter(|(a, b, _)| *a as usize <= mark.at && mark.at <= *b as usize);
        around.min_by_key(|(a, b, _)| b - a).map(|(_, _, el)| el.clone())
    });
    let mut found = None;
    for el in events::chain(&nested.unwrap_or_else(|| mark.host.clone())) {
        match of(&el).user_select.get() {
            ALL => found = Some(el),
            0 => {}
            _ => break,
        }
    }
    let el = found?;
    if events::anchor(&el) == el {
        return whole(&texts(&el));
    }
    let state = mark.host.text_state();
    let ranges = state.as_ref()?.ranges.borrow();
    let (a, b, _) = ranges.iter().find(|(_, _, t)| *t == el)?;
    let mark = |at: u32| Mark { host: mark.host.clone(), at: at as usize };
    Some((mark(*a), mark(*b)))
}

fn around(mark: Mark, unit: Unit) -> (Mark, Mark) {
    if let Some(all) = all_around(&mark) {
        return all;
    }
    let (start, end) = match unit {
        Unit::Char => (mark.at, mark.at),
        Unit::Word => text::word_at(&mark.host, mark.at),
        Unit::Block => (0, text_of(&mark.host).len()),
    };
    (Mark { host: mark.host.clone(), at: start }, Mark { host: mark.host, at: end })
}

fn select(texts: &[Element], start: &Mark, end: &Mark) {
    let index = |m: &Mark| texts.iter().position(|t| *t == m.host);
    let (Some(first), Some(last)) = (index(start), index(end)) else {
        return;
    };
    let old = with(|s| std::mem::take(&mut s.selected));
    let mut new = Vec::new();
    let mut changed = false;
    for (i, host) in texts.iter().enumerate().take(last + 1).skip(first) {
        let from = if i == first { start.at } else { 0 };
        let to = if i == last { end.at } else { text_of(host).len() };
        if from >= to {
            continue;
        }
        if of(host).range.replace((from, to)) != (from, to) {
            changed = true;
            host.queue_draw();
        }
        new.push(host.clone());
    }
    for host in old.iter().filter(|h| !new.contains(h)) {
        of(host).range.set((0, 0));
        host.queue_draw();
        changed = true;
    }
    with(|s| s.selected = new);
    if changed {
        notify(&start.host);
    }
}

/// Raises one `selectionchange` for a turn's changes, where the selection starts.
fn notify(el: &Element) {
    let queued = with(|s| {
        s.changed.set(Some(el));
        std::mem::replace(&mut s.notifying, true)
    });
    if queued {
        return;
    }
    glib::idle_add_local_once(|| {
        let el = with(|s| {
            s.notifying = false;
            s.changed.upgrade()
        });
        if let Some(el) = el {
            events::dispatch(&el, EventInit { kind: "selectionchange".into(), bubbles: true, ..Default::default() });
        }
    });
}

pub fn clear() {
    let (old, base) = with(|s| {
        s.dragging = false;
        s.reach.clear();
        (std::mem::take(&mut s.selected), s.base.take())
    });
    for host in &old {
        of(host).range.set((0, 0));
        host.queue_draw();
    }
    if let (false, Some((start, _))) = (old.is_empty(), base) {
        notify(&start.host);
    }
}

/// An element left its window.
pub fn removed(el: &Element) {
    let holds = with(|s| {
        s.selected.contains(el) || s.base.as_ref().is_some_and(|(a, b)| a.host == *el || b.host == *el)
    });
    if holds {
        clear();
    }
}

/// After a `user-select` changed under a selection.
fn refresh() {
    let gone = with(|s| s.selected.clone()).iter().any(|host| segments(host).is_empty());
    if gone {
        clear();
    }
}

pub fn select_element(widget: &gtk::Widget) {
    let el = Element::from_widget(widget);
    if let Some(el) = &el {
        events::anchor(el).flush_layout();
    }
    clear();
    let nested = el.filter(|el| events::anchor(el) != *el);
    let range = match &nested {
        Some(el) => {
            let host = events::anchor(el);
            let state = host.text_state();
            state.as_ref().and_then(|s| {
                let ranges = s.ranges.borrow();
                let (a, b, _) = ranges.iter().find(|(_, _, t)| t == el)?;
                let mark = |at: u32| Mark { host: host.clone(), at: at as usize };
                Some((vec![host.clone()], (mark(*a), mark(*b))))
            })
        }
        None => {
            let texts = texts(widget);
            whole(&texts).map(|range| (texts, range))
        }
    };
    let Some((texts, (start, end))) = range.filter(|(t, _)| !segments(&t[0]).is_empty()) else {
        return;
    };
    with(|s| s.base = Some((start.clone(), end.clone())));
    select(&texts, &start, &end);
}

/// A selected part of a paragraph, as a list of byte ranges.
fn parts(host: &Element) -> Vec<(usize, usize)> {
    let (from, to) = of(host).range.get();
    let clipped = segments(host).into_iter().map(|(a, b)| (a.max(from), b.min(to)));
    clipped.filter(|(a, b)| a < b).collect()
}

pub fn selected_text() -> String {
    let hosts = with(|s| s.selected.clone());
    let lines: Vec<String> = hosts
        .iter()
        .map(|host| {
            let text = text_of(host);
            let parts = parts(host);
            parts.iter().filter_map(|(a, b)| text.get(*a..*b)).collect::<String>().replace('\u{fffc}', "")
        })
        .collect();
    lines.join("\n")
}

/// The selection's boxes in its window, one for each line of each text.
pub fn rects() -> Vec<Rect> {
    let hosts = with(|s| s.selected.clone());
    let mut out = Vec::new();
    for host in &hosts {
        let Some(to_root) = host.root().and_then(|root| host.compute_transform(&root)) else {
            continue;
        };
        for (a, b) in parts(host) {
            out.extend(text::range_rects(host, a as i32, b as i32).iter().map(|r| to_root.transform_bounds(r)));
        }
    }
    out
}

/// The highlight, under a paragraph's text.
pub fn snapshot(el: &Element, s: &gtk::Snapshot) {
    if of(el).range.get() == (0, 0) {
        return;
    }
    let (r, g, b, a) = HIGHLIGHT;
    for (from, to) in parts(el) {
        for rect in text::range_rects(el, from as i32, to as i32) {
            s.append_color(&gdk::RGBA::new(r, g, b, a), &rect);
        }
    }
}

/// A press at a point of the window: starts a selection there, or drops the one there is.
pub fn press(window: &gtk::Widget, x: f64, y: f64, clicks: i32, extend: bool) -> bool {
    if !USED.with(|u| u.get()) {
        return false;
    }
    let Some(target) = events::element_at(window, x, y).filter(|el| used(el) != NONE) else {
        clear();
        return false;
    };
    let reach = texts(window);
    with(|s| {
        s.press = (x, y);
        s.pointer = (x, y);
    });
    if extend && with(|s| s.base.is_some()) {
        with(|s| {
            s.reach = reach;
            s.dragging = true;
        });
        drag(window, x, y);
        return true;
    }
    let Some(at) = locate(window, x, y, &reach) else {
        clear();
        return false;
    };
    let start = EventInit { kind: "selectstart".into(), bubbles: true, cancelable: true, ..Default::default() };
    if events::dispatch(&target, start).default_prevented() {
        return false;
    }
    let unit = match clicks {
        1 => Unit::Char,
        2 => Unit::Word,
        _ => Unit::Block,
    };
    let (start, end) = around(at, unit);
    clear();
    with(|s| {
        s.base = Some((start.clone(), end.clone()));
        s.unit = unit;
        s.reach = reach.clone();
        s.dragging = true;
    });
    select(&reach, &start, &end);
    true
}

/// The held pointer moved: selects from the press to it.
pub fn drag(window: &gtk::Widget, x: f64, y: f64) {
    let Some((base, unit, reach)) = with(|s| {
        s.pointer = (x, y);
        s.dragging.then(|| s.base.clone().map(|b| (b, s.unit, s.reach.clone()))).flatten()
    }) else {
        return;
    };
    let Some(at) = locate(window, x, y, &reach) else { return };
    let to = around(at, unit);
    let order = |m: &Mark| (reach.iter().position(|t| *t == m.host), m.at);
    let start = if order(&to.0) < order(&base.0) { to.0 } else { base.0 };
    let end = if order(&to.1) > order(&base.1) { to.1 } else { base.1 };
    select(&reach, &start, &end);
}

pub fn release() {
    with(|s| {
        s.dragging = false;
        s.reach.clear();
    });
}

fn point(window: &gtk::Window, event: &gdk::Event) -> Option<(f64, f64)> {
    let (x, y) = event.position()?;
    let (sx, sy) = window.surface_transform();
    Some((x - sx, y - sy))
}

/// A button press no element's `mousedown` listener canceled.
pub fn pressed(window: &gtk::Window, event: &gdk::Event) {
    let Some(button) = event.downcast_ref::<gdk::ButtonEvent>().map(|b| b.button()) else {
        return;
    };
    let Some((x, y)) = point(window, event).filter(|_| USED.with(|u| u.get())) else {
        return;
    };
    match button {
        1 => {
            let clicks = with(|s| {
                let (time, clicks) = s.last_press;
                let wait = window.settings().gtk_double_click_time() as u32;
                let near = (x - s.press.0).abs() <= SLOP && (y - s.press.1).abs() <= SLOP;
                let clicks = if near && event.time().wrapping_sub(time) <= wait { clicks % 3 + 1 } else { 1 };
                s.last_press = (event.time(), clicks);
                s.press = (x, y);
                clicks
            });
            let shift = event.modifier_state().contains(gdk::ModifierType::SHIFT_MASK);
            if press(window.upcast_ref(), x, y, clicks, shift) {
                scroll_while_dragging(window);
            }
        }
        3 if events::element_at(window.upcast_ref(), x, y).is_some_and(|el| used(&el) != NONE) => {
            show_menu(window, x, y);
        }
        _ => {}
    }
}

/// Every event of a window before its widgets see it: a drag goes on wherever the pointer is.
pub fn observe(window: &gtk::Window, event: &gdk::Event) {
    use gdk::EventType as T;
    if !USED.with(|u| u.get()) {
        return;
    }
    let dragging = with(|s| s.dragging);
    match event.event_type() {
        T::MotionNotify | T::TouchUpdate if dragging => {
            if let Some((x, y)) = point(window, event) {
                let moved = with(|s| (x - s.press.0).abs().max((y - s.press.1).abs()) > SLOP || !s.selected.is_empty());
                if moved {
                    drag(window.upcast_ref(), x, y);
                }
            }
        }
        T::MotionNotify => {
            if let Some((x, y)) = point(window, event) {
                show_beam(window, x, y);
            }
        }
        T::ButtonRelease if dragging => {
            release();
            let text = selected_text();
            if !text.is_empty() {
                window.primary_clipboard().set_text(&text);
            }
        }
        T::TouchBegin => {
            if let Some(at) = point(window, event) {
                with(|s| s.press = at);
            }
        }
        T::TouchEnd => {
            release();
            let Some((x, y)) = point(window, event) else { return };
            if dragging {
                show_menu(window, x, y);
            } else if with(|s| (x - s.press.0).abs().max((y - s.press.1).abs()) <= SLOP) {
                clear();
            }
        }
        T::TouchCancel => release(),
        _ => {}
    }
}

/// A long touch selects a word, and dragging on from it more words.
pub fn install(window: &gtk::Window) {
    let hold = gtk::GestureLongPress::new();
    hold.set_touch_only(true);
    hold.set_propagation_phase(gtk::PropagationPhase::Capture);
    hold.connect_pressed(|hold, x, y| {
        let Some(window) = hold.widget() else { return };
        if press(&window, x, y, 2, false) {
            hold.set_state(gtk::EventSequenceState::Claimed);
        }
    });
    window.add_controller(hold);
}

/// The text cursor over selectable text that has no `cursor` of its own.
fn show_beam(window: &gtk::Window, x: f64, y: f64) {
    let picked = window.pick(x, y, gtk::PickFlags::DEFAULT).and_then(|w| Element::from_widget(&w));
    let Some(host) = picked.filter(|h| h.text_state().is_some() && !crate::hover::follows(h)) else {
        return;
    };
    let Some(at) = window.compute_point(&host, &Point::new(x as f32, y as f32)) else { return };
    let el = text::hit_text(&host, at.x() as f64, at.y() as f64);
    let beam = used(&el) != NONE && !events::chain(&el).iter().any(crate::hover::has_cursor);
    if of(&host).beam.replace(beam) != beam {
        host.set_cursor_from_name(beam.then_some("text"));
    }
}

/// Scrolls the container the drag left, for as long as it is held outside.
fn scroll_while_dragging(window: &gtk::Window) {
    window.add_tick_callback(|window, _| {
        let Some((base, (x, y))) = with(|s| s.base.clone().filter(|_| s.dragging).map(|b| (b.0.host, s.pointer))) else {
            return glib::ControlFlow::Break;
        };
        let scroller = events::chain(&base).into_iter().find(crate::scroll::active);
        let Some(bounds) = scroller.as_ref().and_then(|s| s.compute_bounds(window)) else {
            return glib::ControlFlow::Continue;
        };
        let past = |at: f64, from: f32, size: f32| {
            let (from, to) = (from as f64, (from + size) as f64);
            (at - from).min(0.0) + (at - to).max(0.0)
        };
        let (dx, dy) = (past(x, bounds.x(), bounds.width()), past(y, bounds.y(), bounds.height()));
        if (dx != 0.0 || dy != 0.0) && crate::scroll::scroll_by(scroller.as_ref().unwrap(), dx * 0.2, dy * 0.2) {
            drag(window.upcast_ref(), x, y);
        }
        glib::ControlFlow::Continue
    });
}

/// Ctrl+C and Ctrl+A where no field has the focus.
pub fn key(window: &gtk::Window, keyval: gdk::Key, mods: gdk::ModifierType) -> bool {
    let chord = mods & (gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SHIFT_MASK);
    if chord != gdk::ModifierType::CONTROL_MASK || !USED.with(|u| u.get()) {
        return false;
    }
    let field = RootExt::focus(window).is_some_and(|f| f.is::<gtk::Text>() || f.is::<gtk::TextView>());
    match keyval.to_lower() {
        gdk::Key::c if !field => copy(window),
        gdk::Key::a if !field => select_all(window),
        _ => false,
    }
}

fn copy(window: &gtk::Window) -> bool {
    let text = selected_text();
    if !text.is_empty() {
        window.clipboard().set_text(&text);
    }
    !text.is_empty()
}

fn select_all(window: &gtk::Window) -> bool {
    select_element(window.upcast_ref());
    with(|s| !s.selected.is_empty())
}

fn show_menu(window: &gtk::Window, x: f64, y: f64) {
    let menu = gtk::Popover::new();
    menu.add_css_class("menu");
    menu.set_has_arrow(false);
    menu.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    let items = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let add = |label: &str, enabled: bool, run: fn(&gtk::Window) -> bool| {
        let label = gtk::Label::with_mnemonic(&glib::dgettext(Some("gtk40"), label));
        label.set_xalign(0.0);
        let item = gtk::Button::builder().child(&label).has_frame(false).sensitive(enabled).build();
        let (window, menu) = (window.downgrade(), menu.downgrade());
        item.connect_clicked(move |_| {
            if let Some(menu) = menu.upgrade() {
                menu.popdown();
            }
            if let Some(window) = window.upgrade() {
                run(&window);
            }
        });
        items.append(&item);
    };
    add("_Copy", !selected_text().is_empty(), copy);
    add("Select _All", true, select_all);
    menu.set_child(Some(&items));
    menu.set_parent(window);
    menu.connect_closed(|menu| {
        let menu = menu.clone();
        glib::idle_add_local_once(move || menu.unparent());
    });
    menu.popup();
}
