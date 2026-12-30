//! Keyboard focus as on the web: tabindex, Tab order, focus and key events, keyboard activation.

use crate::details;
use crate::element::{is_chrome, Element, Kind, ROLE_SUMMARY};
use crate::events::{self, anchor, EventInit};
use crate::positioning;
use crate::scroll;
use crate::selection;
use crate::text::{self, Entry};
use gtk::gdk;
use gtk::glib;
use gtk::graphene;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use mason_core::style::StyleKeys;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

pub const UNSET: i32 = i32::MIN;

const WINDOW_KEY: &str = "mason-focus";
const TAP_SLOP: f64 = 10.0;

thread_local! {
    /// Whether the last input was a key, which is what makes a focus `:focus-visible`.
    static KEYBOARD: Cell<bool> = const { Cell::new(true) };
    static PRESS_PREVENTED: Cell<bool> = const { Cell::new(false) };
    static TOUCHED: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
}

#[derive(Default)]
pub(crate) struct WindowFocus {
    focused: glib::WeakRef<Element>,
    holder: glib::WeakRef<Element>,
    /// Held by Space until it's released.
    armed: glib::WeakRef<Element>,
    held: RefCell<HashSet<u32>>,
    roots: RefCell<Vec<glib::WeakRef<Element>>>,
}

pub struct FocusState {
    tab_index: Cell<i32>,
    visible: Cell<bool>,
    ring: Cell<bool>,
    /// The nested text this one holds GTK's focus for.
    inline: glib::WeakRef<Element>,
}

impl Default for FocusState {
    fn default() -> Self {
        Self {
            tab_index: Cell::new(UNSET),
            visible: Cell::new(false),
            ring: Cell::new(true),
            inline: glib::WeakRef::new(),
        }
    }
}

fn state(el: &Element) -> &FocusState {
    &el.imp().focus
}

fn is_input(el: &Element) -> bool {
    matches!(el.kind(), Kind::Input | Kind::TextArea)
}

pub fn set_tab_index(el: &Element, value: i32) {
    state(el).tab_index.set(value);
    sync(el);
}

fn takes_focus(el: &Element) -> bool {
    let native = el.kind() == Kind::Button || el.role() == ROLE_SUMMARY;
    native || (state(el).tab_index.get() != UNSET && !is_input(el))
}

fn host_of(el: &Element) -> Option<Element> {
    Some(anchor(el)).filter(|host| host != el)
}

fn inline_focus(host: &Element) -> Option<Element> {
    state(host).inline.upgrade().filter(|t| host_of(t).as_ref() == Some(host))
}

/// The focused element whose ring `el` draws over its content: the nearest that clips it, or the root.
pub fn ring_in(el: &Element) -> Option<Element> {
    let window = window_of(el)?;
    let focused = window_state(&window)?.focused.upgrade().filter(draws_ring)?;
    let above = |el: &Element| el.parent().and_downcast::<Element>();
    let mut at = host_of(&focused).or_else(|| above(&focused)).unwrap_or_else(|| focused.clone());
    while !at.overflow_clips() {
        match above(&at) {
            Some(parent) => at = parent,
            None => break,
        }
    }
    (at == *el).then_some(focused)
}

pub fn sync(el: &Element) {
    let focusable = takes_focus(el) || state(el).inline.upgrade().is_some();
    if el.is_focusable() != focusable {
        el.set_focusable(focusable);
    }
}

fn skips_tab(el: &Element) -> bool {
    let index = state(el).tab_index.get();
    index != UNSET && index < 0
}

pub fn is_visible(el: &Element) -> bool {
    state(el).visible.get()
}

pub fn draws_ring(el: &Element) -> bool {
    if !is_visible(el) || is_input(el) {
        return false;
    }
    match el.style().u8(StyleKeys::OUTLINE_STYLE) {
        0 => state(el).ring.get(),
        // inline text has no box to outline, so the ring stands in
        style => style != mason_core::style::OUTLINE_STYLE_NONE as u8 && host_of(el).is_some(),
    }
}

pub fn set_ring(el: &Element, on: bool) {
    if state(el).ring.replace(on) != on {
        anchor(el).queue_draw();
    }
}

pub fn focus(el: &Element) -> bool {
    if !is_input(el) {
        return takes_focus(el) && take(el, true);
    }
    crate::input::focus(el);
    let focused = el.focus_child().is_some();
    if focused {
        scroll::into_view(el, 3, 3, false);
    }
    focused
}

fn take(el: &Element, reveal: bool) -> bool {
    let host = anchor(el);
    let Some(window) = window_of(&host) else {
        return false;
    };
    state(&host).inline.set(Some(el).filter(|el| **el != host));
    sync(&host);
    let focused = host.is_focus() || host.grab_focus();
    if !focused {
        state(&host).inline.set(None);
        sync(&host);
        return false;
    }
    // GTK reports no change when the focus moves within one text
    if let Some(state) = window_state(&window) {
        focus_changed(&window, &state);
    }
    if reveal {
        scroll::into_view(el, 3, 3, false);
    }
    true
}

/// Follows a focused nested text to its new host, or drops the focus when it was removed.
pub fn nested_left(host: &Element) {
    let Some(nested) = inline_focus(host) else {
        return;
    };
    let (host, nested) = (host.downgrade(), nested.downgrade());
    glib::idle_add_local_full(glib::Priority::HIGH, move || {
        let window = host.upgrade().filter(|h| h.is_focus()).and_then(|h| window_of(&h));
        if let Some(window) = window.filter(|w| focused_element(w).is_none()) {
            let moved = nested.upgrade().is_some_and(|t| takes_focus(&t) && take(&t, false));
            if !moved {
                RootExt::set_focus(&window, None::<&gtk::Widget>);
            }
        }
        glib::ControlFlow::Break
    });
}

pub fn blur(el: &Element) {
    if let Some(window) = window_of(&anchor(el)) {
        if focused_element(&window).as_ref() == Some(el) {
            RootExt::set_focus(&window, None::<&gtk::Widget>);
        }
    }
}

/// A canceled `mousedown` doesn't move focus.
pub fn press_prevented() {
    PRESS_PREVENTED.with(|p| p.set(true));
}

/// Children in document order: a text's boxes follow its content, not the order they were added.
fn tab_children(el: &Element) -> Vec<Stop> {
    let mut out = Vec::new();
    if !el.lays_out_children() {
        inline_stops(el, &mut out);
        return out;
    }
    for c in crate::order::children(el.upcast_ref()) {
        if is_input(el) || !is_chrome(&c) {
            out.push(Stop::Widget(c));
        }
    }
    out
}

enum Stop {
    Widget(gtk::Widget),
    Inline(Element),
}

fn inline_stops(el: &Element, out: &mut Vec<Stop>) {
    for entry in text::entries(el) {
        match entry {
            Entry::Box(b) => out.push(Stop::Widget(b)),
            Entry::Text(t) if t.style().u8(StyleKeys::DISPLAY) == 0 => {}
            Entry::Text(t) => {
                if takes_focus(&t) {
                    out.push(Stop::Inline(t.clone()));
                }
                inline_stops(&t, out);
            }
            Entry::Run(_) => {}
        }
    }
}

/// The child that holds the focus, in the document.
fn focused_child(el: &Element) -> Option<gtk::Widget> {
    if !positioning::any_fixed() {
        return el.focus_child();
    }
    let focused = el.root().and_then(|r| r.focus());
    let up = std::iter::successors(focused, |w| positioning::parent_of(w));
    let me = el.upcast_ref::<gtk::Widget>();
    up.into_iter().find(|w| positioning::parent_of(w).as_ref() == Some(me))
}

pub fn move_focus(el: &Element, direction: gtk::DirectionType) -> bool {
    let forward = match direction {
        gtk::DirectionType::TabForward => true,
        gtk::DirectionType::TabBackward => false,
        _ => return false,
    };
    if el.style().u8(StyleKeys::DISPLAY) == 0 {
        return false;
    }
    let inside = focused_child(el);
    if is_input(el) && skips_tab(el) && inside.is_none() {
        return false;
    }
    let hidden = el.style().u8(StyleKeys::VISIBILITY) != 0;
    let stops = takes_focus(el) && !skips_tab(el) && !hidden;
    let mut children = tab_children(el);
    if !forward {
        children.reverse();
    }
    let nested = inline_focus(el).filter(|_| el.is_focus());
    let at = children.iter().position(|stop| match stop {
        Stop::Widget(w) => inside.as_ref() == Some(w),
        Stop::Inline(t) => nested.as_ref() == Some(t),
    });
    let first = at.unwrap_or(0);
    if at.is_none() {
        if el.is_focus() {
            if !forward {
                return false;
            }
        } else if forward && stops {
            return take(el, true);
        }
    }
    let moved = children[first.min(children.len())..].iter().any(|stop| match stop {
        Stop::Widget(w) => w.child_focus(direction),
        Stop::Inline(t) => nested.as_ref() != Some(t) && !skips_tab(t) && take(t, true),
    });
    if moved {
        if is_input(el) && inside.is_none() {
            scroll::into_view(el, 3, 3, false);
        }
        return true;
    }
    !forward && stops && take(el, true)
}

fn window_of(widget: &impl IsA<gtk::Widget>) -> Option<gtk::Window> {
    widget.root()?.downcast().ok()
}

pub(crate) fn window_state(window: &gtk::Window) -> Option<Rc<WindowFocus>> {
    unsafe { window.data::<Rc<WindowFocus>>(WINDOW_KEY).map(|s| s.as_ref().clone()) }
}

pub fn attach(el: &Element) {
    let Some(window) = window_of(el) else { return };
    let state = window_state(&window).unwrap_or_else(|| install(&window));
    let mut roots = state.roots.borrow_mut();
    roots.retain(|r| r.upgrade().is_some_and(|r| r != *el));
    roots.push(el.downgrade());
}

fn install(window: &gtk::Window) -> Rc<WindowFocus> {
    let state = Rc::new(WindowFocus::default());
    unsafe { window.set_data(WINDOW_KEY, state.clone()) };

    let key = gtk::EventControllerKey::new();
    key.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (s, w) = (state.clone(), window.downgrade());
    key.connect_key_pressed(move |_, keyval, code, mods| match w.upgrade() {
        Some(window) => key_pressed(&window, &s, keyval, code, mods),
        None => glib::Propagation::Proceed,
    });
    let (s, w) = (state.clone(), window.downgrade());
    key.connect_key_released(move |_, keyval, code, mods| {
        if let Some(window) = w.upgrade() {
            key_released(&window, &s, keyval, code, mods);
        }
    });
    window.add_controller(key);

    let before = gtk::EventControllerLegacy::new();
    before.set_propagation_phase(gtk::PropagationPhase::Capture);
    let w = window.downgrade();
    before.connect_event(move |_, event| {
        if let Some(window) = w.upgrade() {
            selection::observe(&window, event);
        }
        if is_press(event) {
            KEYBOARD.with(|k| k.set(false));
            PRESS_PREVENTED.with(|p| p.set(false));
        }
        if let Some(window) = w.upgrade().filter(|_| is_tap(event)) {
            pressed(&window, event);
        }
        glib::Propagation::Proceed
    });
    window.add_controller(before);

    let after = gtk::EventControllerLegacy::new();
    let w = window.downgrade();
    after.connect_event(move |_, event| {
        if let (gdk::EventType::ButtonPress, Some(window)) = (event.event_type(), w.upgrade()) {
            if !PRESS_PREVENTED.with(|p| p.get()) {
                pressed(&window, event);
                selection::pressed(&window, event);
            }
        }
        glib::Propagation::Proceed
    });
    window.add_controller(after);
    selection::install(window);

    let s = state.clone();
    window.connect_focus_widget_notify(move |window| focus_changed(window, &s));
    let s = state.clone();
    window.connect_is_active_notify(move |window| {
        if !window.is_active() {
            s.held.borrow_mut().clear();
        }
        focus_changed(window, &s);
    });
    state
}

fn is_press(event: &gdk::Event) -> bool {
    matches!(event.event_type(), gdk::EventType::ButtonPress | gdk::EventType::TouchBegin)
}

/// Whether a touch ends where it began. One that scrolls leaves the focus alone.
fn is_tap(event: &gdk::Event) -> bool {
    let at = event.position();
    TOUCHED.with(|t| match event.event_type() {
        gdk::EventType::TouchBegin => {
            t.set(at);
            false
        }
        gdk::EventType::TouchUpdate => {
            let strays = |(x, y): &(f64, f64)| at.is_some_and(|at| (at.0 - x).hypot(at.1 - y) > TAP_SLOP);
            if t.get().as_ref().is_some_and(strays) {
                t.set(None);
            }
            false
        }
        gdk::EventType::TouchCancel => {
            t.set(None);
            false
        }
        gdk::EventType::TouchEnd => t.take().is_some() && !PRESS_PREVENTED.with(Cell::get),
        _ => false,
    })
}

/// The Mason element holding the window's focus, an input for the control inside it.
pub fn focused_element(window: &gtk::Window) -> Option<Element> {
    let widget = RootExt::focus(window)?;
    if let Some(el) = Element::from_widget(&widget) {
        return inline_focus(&el).or_else(|| Some(el).filter(takes_focus));
    }
    Element::mason_parent(&widget).filter(is_input)
}

/// Where key events start: the focus, or the topmost root when nothing has it, as on `<body>`.
fn key_target(window: &gtk::Window, state: &WindowFocus) -> Option<Element> {
    if let Some(widget) = RootExt::focus(window) {
        if let Some(el) = focused_element(window) {
            return Some(el);
        }
        return Element::from_widget(&widget).or_else(|| Element::mason_parent(&widget));
    }
    let roots = state.roots.borrow();
    roots
        .iter()
        .rev()
        .filter_map(glib::WeakRef::upgrade)
        .find(|r| r.is_mapped() && window_of(r).as_ref() == Some(window))
}

fn key_init(kind: &str, keyval: gdk::Key, code: u32, mods: gdk::ModifierType) -> EventInit {
    let mut init = EventInit {
        kind: kind.into(),
        key: events::key_name(keyval),
        code: code_name(code).into(),
        bubbles: true,
        cancelable: true,
        ..Default::default()
    };
    events::modifiers(&mut init, mods);
    init
}

pub(crate) fn key_pressed(
    window: &gtk::Window,
    state: &WindowFocus,
    keyval: gdk::Key,
    code: u32,
    mods: gdk::ModifierType,
) -> glib::Propagation {
    let mut init = key_init("keydown", keyval, code, mods);
    init.repeat = !state.held.borrow_mut().insert(code);
    let chord = init.ctrl || init.alt || init.meta;
    if !chord {
        KEYBOARD.with(|k| k.set(true));
    }
    let Some(target) = key_target(window, state) else {
        return glib::Propagation::Proceed;
    };
    let key = init.key.clone();
    let repeat = init.repeat;
    if events::dispatch(&target, init).default_prevented() {
        return glib::Propagation::Stop;
    }
    if selection::key(window, keyval, mods) {
        return glib::Propagation::Stop;
    }
    if chord || focused_element(window).as_ref() != Some(&target) {
        return glib::Propagation::Proceed;
    }
    let (enter, space) = activation_keys(&target);
    if enter && key == "Enter" {
        activate(&target);
        return glib::Propagation::Stop;
    }
    if space && key == " " {
        if !repeat {
            state.armed.set(Some(&target));
            set_pressed(&target, true);
        }
        return glib::Propagation::Stop;
    }
    glib::Propagation::Proceed
}

pub(crate) fn key_released(
    window: &gtk::Window,
    state: &WindowFocus,
    keyval: gdk::Key,
    code: u32,
    mods: gdk::ModifierType,
) {
    state.held.borrow_mut().remove(&code);
    let init = key_init("keyup", keyval, code, mods);
    let space = init.key == " ";
    let prevented = key_target(window, state)
        .is_some_and(|target| events::dispatch(&target, init).default_prevented());
    if space {
        if let Some(el) = disarm(state) {
            if !prevented {
                activate(&el);
            }
        }
    }
}

/// Enter on a keyboard of the screen, which raises no key events.
#[cfg(target_env = "ohos")]
pub fn submitted(el: &Element) {
    const ENTER: u32 = 36;
    let Some(state) = window_of(el).as_ref().and_then(window_state) else { return };
    if state.held.borrow().contains(&ENTER) {
        return;
    }
    for kind in ["keydown", "keyup"] {
        let init = EventInit { key: "Enter".into(), code: "Enter".into(), kind: kind.into(), bubbles: true, cancelable: true, ..Default::default() };
        events::dispatch(el, init);
    }
}

fn disarm(state: &WindowFocus) -> Option<Element> {
    let el = state.armed.upgrade()?;
    state.armed.set(None);
    set_pressed(&el, false);
    Some(el)
}

fn set_pressed(el: &Element, on: bool) {
    if let Some(s) = el.text_state_mut().as_mut() {
        s.pressed = on;
    }
    if el.has_listener("mason:active") {
        events::dispatch_quiet(el, "mason:active", if on { "1" } else { "0" });
    }
    anchor(el).queue_draw();
}

/// Whether Enter and Space activate a focused element. A `tabindex` alone doesn't make either do so.
fn activation_keys(el: &Element) -> (bool, bool) {
    #[cfg(target_env = "ohos")]
    if is_input(el) {
        return crate::input::activation_keys(el);
    }
    let pressable = el.kind() == Kind::Button || el.role() == ROLE_SUMMARY;
    let link = el.text_state().as_ref().is_some_and(|t| t.is_link);
    (pressable || link, pressable)
}

pub fn activate(el: &Element) {
    #[cfg(target_env = "ohos")]
    if is_input(el) {
        return crate::input::click(el);
    }
    if el.kind() == Kind::Button {
        events::dispatch_quiet(el, "mason:invoked", "");
    }
    let click = EventInit {
        kind: "click".into(),
        bubbles: true,
        cancelable: true,
        ..Default::default()
    };
    if !events::dispatch(el, click).default_prevented() && el.role() == ROLE_SUMMARY {
        details::activate(el);
    }
}

fn pressed(window: &gtk::Window, event: &gdk::Event) {
    let Some((x, y)) = event.position() else { return };
    let (sx, sy) = window.surface_transform();
    let mut cur = window.pick(x - sx, y - sy, gtk::PickFlags::DEFAULT);
    while let Some(widget) = cur {
        if let Some(el) = Element::from_widget(&widget) {
            if is_input(&el) {
                return;
            }
            let point = window
                .compute_point(&el, &graphene::Point::new((x - sx) as f32, (y - sy) as f32))
                .filter(|_| el.text_state().is_some());
            let hit = point.map(|p| text::hit_text(&el, p.x() as f64, p.y() as f64));
            let mut target = Some(hit.unwrap_or_else(|| el.clone()));
            while let Some(t) = target {
                if takes_focus(&t) {
                    if focused_element(window).as_ref() != Some(&t) {
                        take(&t, false);
                    }
                    return;
                }
                target = events::parent(&t).filter(|_| t != el);
            }
        } else if widget.is_focusable()
            && !widget.is::<gtk::ScrolledWindow>()
            && !widget.is::<gtk::Window>()
        {
            return;
        }
        cur = widget.parent();
    }
    if focused_element(window).is_some() {
        RootExt::set_focus(window, None::<&gtk::Widget>);
    }
}

fn focus_changed(window: &gtk::Window, state: &WindowFocus) {
    // a test's window may never be active, without a keyboard on the seat
    let active = cfg!(test) || window.is_active();
    let widget = RootExt::focus(window).and_then(|w| Element::from_widget(&w));
    if let Some(old) = state.holder.upgrade().filter(|h| widget.as_ref() != Some(h)) {
        self::state(&old).inline.set(None);
        sync(&old);
    }
    state.holder.set(widget.as_ref().filter(|w| inline_focus(w).is_some()));
    let new = active.then(|| focused_element(window)).flatten();
    let old = state.focused.upgrade();
    if old == new {
        return;
    }
    state.focused.set(new.as_ref());
    disarm(state);
    if let Some(old) = &old {
        self::state(old).visible.set(false);
        anchor(old).queue_draw();
        if is_input(old) {
            crate::input::blurred(old);
            crate::input::commit(old);
        }
        raise(old, "blur", false, new.as_ref());
        raise(old, "focusout", true, new.as_ref());
    }
    let Some(new) = new.filter(|new| state.focused.upgrade().as_ref() == Some(new)) else {
        return;
    };
    self::state(&new).visible.set(is_input(&new) || KEYBOARD.with(|k| k.get()));
    anchor(&new).queue_draw();
    if is_input(&new) {
        crate::input::focused(&new);
    }
    raise(&new, "focus", false, old.as_ref());
    raise(&new, "focusin", true, old.as_ref());
}

fn raise(el: &Element, kind: &str, bubbles: bool, related: Option<&Element>) {
    let init = EventInit {
        kind: kind.into(),
        bubbles,
        ..Default::default()
    };
    init.related.set(related);
    events::dispatch(el, init);
}

/// DOM `KeyboardEvent.code` for a GTK keycode, which is the evdev code plus 8.
pub(crate) fn code_name(keycode: u32) -> &'static str {
    mason_core::keys::code_from_evdev(keycode.wrapping_sub(8)).to_str().unwrap_or_default()
}
