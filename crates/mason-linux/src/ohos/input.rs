//! `<input>` / `<textarea>` on HarmonyOS: a bare ArkUI control in the content box.

use crate::controls::{self, is_text as is_line, *};
pub use crate::controls::{BUTTON, HIDDEN_KEY, RESET, SUBMIT};
use crate::element::{mark_internal, Element};
use crate::engine::{self, mason};
use crate::events::{self, EventInit};
use crate::ohos::dialogs::{self, DATE, DATE_TIME, MONTH, TIME};
use crate::text::{resolve_style, TextStyle};
use gtk::controls::{ControlEvent, Dialog};
use gtk::glib;
use gtk::glib::translate::*;
use gtk::pango;
use gtk::platform::{density, get_i32, set_f32, set_i32, set_string, set_u32, set_values};
use gtk::prelude::*;
use gtk::sys::*;
use mason_core::style::{DisplayMode, StyleKeys};
use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_void};
use std::time::{Duration, Instant};

const NO_ARROW: f32 = 0.0;
const ARROW: f32 = 24.0;
const DISABLED_OPACITY: f64 = 0.4;
/// GTK's and the web's grey for a placeholder, over the text's own color.
const PLACEHOLDER_ALPHA: u32 = 55;
/// ArkTS's `SliderChangeMode.End`, which `Click` follows.
const SLIDER_END: i32 = 2;
const GROUP_INDENT: i32 = 12;

pub struct InputState {
    pub kind: Cell<i32>,
    pub area: bool,
    pub control: RefCell<Option<gtk::Widget>>,
    value: RefCell<String>,
    placeholder: RefCell<String>,
    placeholder_color: Cell<Option<u32>>,
    pub checked: Cell<bool>,
    pub appearance_none: Cell<bool>,
    pub multiple: Cell<bool>,
    pub accept: RefCell<String>,
    pub rows: Cell<i32>,
    pub cols: Cell<i32>,
    pub max_length: Cell<i32>,
    pub read_only: Cell<bool>,
    bounds: Cell<(f64, f64, f64)>,
    choices: RefCell<Vec<Choice>>,
    pub selected: Cell<i32>,
    /// What the last `change` reported.
    committed: RefCell<String>,
    font_family: RefCell<String>,
    dialog: RefCell<Option<Dialog>>,
    editing: Editing,
}

/// The user's edit in progress, as `beforeinput` and `input` describe it.
#[derive(Default)]
struct Editing {
    /// What the menu item chosen is about to do, and since when.
    intent: Cell<Option<(&'static str, Instant)>>,
    /// The edit `beforeinput` allowed.
    edit: RefCell<Option<(String, String)>>,
    composing: Cell<bool>,
    composed: RefCell<String>,
    /// The selection of a field without the focus.
    selection: Cell<Option<(i32, i32)>>,
}

/// How long a paste may take to arrive.
const INTENT: Duration = Duration::from_secs(1);

impl Editing {
    fn intent(&self) -> Option<&'static str> {
        let (kind, since) = self.intent.take()?;
        (since.elapsed() < INTENT).then_some(kind)
    }
}

impl InputState {
    pub fn dispose(&self) {
        self.dialog.take();
    }

    pub fn value(&self) -> String {
        self.value.borrow().clone()
    }

    fn is_text(&self) -> bool {
        self.area || is_text(self.kind.get())
    }

    pub fn style_changed(&self, el: &Element) {
        let control = self.control.borrow();
        let Some(control) = control.as_ref() else {
            return;
        };
        let style = resolve_style(el);
        let node = control.node();
        match self.kind.get() {
            CHECKBOX | RADIO => {
                let opacity = if self.appearance_none.get() {
                    0.0
                } else {
                    faded(el)
                };
                set_f32(node, NODE_OPACITY, &[opacity as f32]);
                return;
            }
            RANGE | COLOR if !self.area => {
                set_f32(node, NODE_OPACITY, &[faded(el) as f32]);
                return;
            }
            _ => {}
        }
        let family = {
            let own = self.font_family.borrow();
            let family = if own.is_empty() { &style.family } else { &*own };
            crate::fonts::resolve(family, style.weight, style.italic)
        };
        let size = style.size * density();
        let weight = (style.weight as i32 / 100 - 1).clamp(0, 8);
        set_f32(node, NODE_FONT_SIZE, &[size]);
        set_i32(node, NODE_FONT_WEIGHT, &[weight]);
        set_i32(node, NODE_FONT_STYLE, &[style.italic as i32]);
        set_string(node, NODE_FONT_FAMILY, &family);
        set_u32(node, NODE_FONT_COLOR, &[style.color]);
        self.align(&style);
        if !self.is_text() {
            return;
        }
        let hint = self.placeholder_color.get().unwrap_or(
            (style.color & 0x00ff_ffff) | ((style.color >> 24) * PLACEHOLDER_ALPHA / 100) << 24,
        );
        let font = [
            ArkUI_NumberValue { f32_: size },
            ArkUI_NumberValue {
                i32_: style.italic as i32,
            },
            ArkUI_NumberValue { i32_: weight },
        ];
        let (caret, color, hint_font) = if self.area {
            (
                NODE_TEXT_AREA_CARET_COLOR,
                NODE_TEXT_AREA_PLACEHOLDER_COLOR,
                NODE_TEXT_AREA_PLACEHOLDER_FONT,
            )
        } else {
            (
                NODE_TEXT_INPUT_CARET_COLOR,
                NODE_TEXT_INPUT_PLACEHOLDER_COLOR,
                NODE_TEXT_INPUT_PLACEHOLDER_FONT,
            )
        };
        set_u32(node, caret, &[style.color]);
        set_u32(node, color, &[hint]);
        set_values(node, hint_font, &font, Some(&family), std::ptr::null_mut());
    }

    fn align(&self, style: &TextStyle) {
        let control = self.control.borrow();
        let Some(control) = control.as_ref() else {
            return;
        };
        let rtl = style.direction == 2;
        let direction = if rtl {
            ARKUI_DIRECTION_RTL
        } else {
            ARKUI_DIRECTION_LTR
        };
        set_i32(control.node(), NODE_DIRECTION, &[direction as i32]);
        let align = match style.align {
            1 => {
                if rtl {
                    ARKUI_TEXT_ALIGNMENT_END
                } else {
                    ARKUI_TEXT_ALIGNMENT_START
                }
            }
            2 => {
                if rtl {
                    ARKUI_TEXT_ALIGNMENT_START
                } else {
                    ARKUI_TEXT_ALIGNMENT_END
                }
            }
            3 => ARKUI_TEXT_ALIGNMENT_CENTER,
            4 if self.area => ARKUI_TEXT_ALIGNMENT_JUSTIFY,
            6 => ARKUI_TEXT_ALIGNMENT_END,
            _ => ARKUI_TEXT_ALIGNMENT_START,
        };
        set_i32(control.node(), NODE_TEXT_ALIGN, &[align as i32]);
    }
}

fn is_text(kind: i32) -> bool {
    is_line(kind) && !matches!(kind, DATE | TIME | DATE_TIME | MONTH)
}

fn faded(el: &Element) -> f64 {
    if el.is_sensitive() {
        1.0
    } else {
        DISABLED_OPACITY
    }
}

/// A check box or radio the platform draws; it has no background of its own.
pub fn draws_native_mark(el: &Element) -> bool {
    el.input_state()
        .as_ref()
        .is_some_and(|s| matches!(s.kind.get(), CHECKBOX | RADIO) && !s.appearance_none.get())
}

fn make_bare(control: &gtk::Widget) {
    let node = control.node();
    set_u32(node, NODE_BACKGROUND_COLOR, &[0]);
    for sides in [
        NODE_PADDING,
        NODE_MARGIN,
        NODE_BORDER_WIDTH,
        NODE_BORDER_RADIUS,
    ] {
        set_f32(node, sides, &[0.0]);
    }
}

fn control_for(kind: i32, area: bool) -> Option<gtk::Widget> {
    if area {
        let control = gtk::Widget::control(ARKUI_NODE_TEXT_AREA);
        make_bare(&control);
        set_i32(control.node(), NODE_TEXT_AREA_ENABLE_AUTO_FILL, &[0]);
        return Some(control);
    }
    let made = match kind {
        HIDDEN => return None,
        CHECKBOX => {
            let control = gtk::Widget::control(ARKUI_NODE_CHECKBOX);
            set_i32(
                control.node(),
                NODE_CHECKBOX_SHAPE,
                &[ArkUI_CHECKBOX_SHAPE_ROUNDED_SQUARE as i32],
            );
            set_f32(control.node(), NODE_MARGIN, &[0.0]);
            control
        }
        RADIO => {
            let control = gtk::Widget::control(ARKUI_NODE_RADIO);
            set_f32(control.node(), NODE_MARGIN, &[0.0]);
            control
        }
        RANGE => return Some(gtk::Widget::control(ARKUI_NODE_SLIDER)),
        COLOR => gtk::Widget::control(ARKUI_NODE_STACK),
        BUTTON | SUBMIT | RESET | FILE | SELECT | DATE | TIME | DATE_TIME | MONTH => {
            let control = gtk::Widget::control(ARKUI_NODE_TEXT);
            make_bare(&control);
            set_i32(control.node(), NODE_TEXT_MAX_LINES, &[1]);
            set_i32(
                control.node(),
                NODE_TEXT_OVERFLOW,
                &[ARKUI_TEXT_OVERFLOW_ELLIPSIS as i32],
            );
            control
        }
        _ => {
            let control = gtk::Widget::control(ARKUI_NODE_TEXT_INPUT);
            let node = control.node();
            make_bare(&control);
            let keyboard = match kind {
                PASSWORD => ARKUI_TEXTINPUT_TYPE_PASSWORD,
                NUMBER => ARKUI_TEXTINPUT_TYPE_NUMBER_DECIMAL,
                3 => ARKUI_TEXTINPUT_TYPE_EMAIL,
                9 => ARKUI_TEXTINPUT_TYPE_PHONE_NUMBER,
                _ => ARKUI_TEXTINPUT_TYPE_NORMAL,
            };
            set_i32(node, NODE_TEXT_INPUT_TYPE, &[keyboard as i32]);
            set_i32(node, NODE_TEXT_INPUT_SHOW_PASSWORD_ICON, &[0]);
            set_i32(
                node,
                NODE_TEXT_INPUT_CANCEL_BUTTON,
                &[ARKUI_CANCELBUTTON_STYLE_INVISIBLE as i32],
            );
            return Some(control);
        }
    };
    made.set_passive();
    Some(made)
}

pub fn init(el: &Element, area: bool) {
    el.input_state_mut().replace(InputState {
        kind: Cell::new(TEXT),
        area,
        control: RefCell::new(None),
        value: RefCell::new(String::new()),
        placeholder: RefCell::new(String::new()),
        placeholder_color: Cell::new(None),
        checked: Cell::new(false),
        appearance_none: Cell::new(false),
        multiple: Cell::new(false),
        accept: RefCell::new(String::new()),
        rows: Cell::new(2),
        cols: Cell::new(20),
        max_length: Cell::new(-1),
        read_only: Cell::new(false),
        bounds: Cell::new(BOUNDS),
        choices: RefCell::new(Vec::new()),
        selected: Cell::new(-1),
        committed: RefCell::new(String::new()),
        font_family: RefCell::new(String::new()),
        dialog: RefCell::new(None),
        editing: Editing::default(),
    });
    rebuild_control(el);
    let press = gtk::GestureClick::new();
    let weak = el.downgrade();
    press.connect_pressed(move |press, _, _, _| {
        let is_touch = press
            .current_event()
            .is_some_and(|e| e.event_type() == gtk::gdk::EventType::TouchBegin);
        if let Some(el) = weak.upgrade().filter(|el| !is_touch && el.is_sensitive()) {
            focus(&el);
        }
    });
    let weak = el.downgrade();
    press.connect_released(move |_, _, _, _| {
        if let Some(el) = weak
            .upgrade()
            .filter(|el| el.is_sensitive() && !matches!(kind(el), BUTTON | SUBMIT | RESET))
        {
            activate(&el);
        }
    });
    el.add_controller(press);
    // Before the listeners hear of the click.
    let tap = gtk::GestureClick::new();
    tap.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = el.downgrade();
    tap.connect_released(move |_, _, _, _| {
        if let Some(el) = weak.upgrade().filter(|el| el.is_sensitive()) {
            focus(&el);
        }
    });
    el.add_controller(tap);
    el.connect_sensitive_notify(|el| {
        if let Some(s) = el.input_state().as_ref() {
            s.style_changed(el);
        }
    });
    let node = el.node();
    // An inline-block that keeps its own width as a block.
    let style = engine::style_mut(&node);
    style[StyleKeys::ITEM_IS_REPLACED as usize] = 1;
    style[StyleKeys::DISPLAY_MODE as usize] = DisplayMode::Box as u8;
    mason().set_measure(node.id(), Some(measure), el.as_ptr() as *mut _);
}

fn rebuild_control(el: &Element) {
    let (kind, area) = match el.input_state().as_ref() {
        Some(s) => (s.kind.get(), s.area),
        None => return,
    };
    let old = el
        .input_state()
        .as_ref()
        .and_then(|s| s.control.borrow_mut().take());
    if let Some(old) = old {
        old.unparent();
    }
    if let Some(control) = control_for(kind, area) {
        mark_internal(&control);
        if let Some(s) = el.input_state().as_ref() {
            s.control.replace(Some(control.clone()));
        }
        control.set_parent(el);
        crate::aria::reapply(el);
        crate::hover::reapply(el);
        wire(el, &control, kind, area);
        apply_value(el);
        if let Some(s) = el.input_state().as_ref() {
            s.style_changed(el);
        }
    }
    if !area {
        show(el, kind != HIDDEN);
    }
    el.invalidate_layout();
}

fn show(el: &Element, on: bool) {
    let was_visible = el.is_visible();
    if on {
        unsafe {
            let _ = el.steal_data::<bool>(HIDDEN_KEY);
        }
        let by_details = unsafe { el.data::<bool>(crate::details::HIDDEN_KEY).is_some() };
        if !by_details && !was_visible {
            el.set_visible(true);
        }
    } else {
        unsafe { el.set_data(HIDDEN_KEY, true) };
        el.set_visible(false);
    }
    if el.is_visible() != was_visible {
        if let Some(parent) = Element::mason_parent(el.upcast_ref()) {
            parent.mark_children_dirty();
        }
    }
}

fn emit(el: &Element, kind: &str, data: String, files: Vec<String>) {
    let init = EventInit {
        kind: kind.to_string(),
        data,
        files,
        bubbles: true,
        ..Default::default()
    };
    events::dispatch(el, init);
}

fn chosen(el: &Element, value: &str) {
    for kind in ["input", "change"] {
        emit(el, kind, value.to_string(), Vec::new());
    }
}

fn with_state<T>(el: &Element, f: impl FnOnce(&InputState) -> T) -> Option<T> {
    el.input_state().as_ref().map(f)
}

fn dispatch_edit(el: &Element, kind: &str, input_type: &str, data: &str, cancelable: bool) -> bool {
    let composing = with_state(el, |s| s.editing.composing.get()).unwrap_or(false);
    let event = events::dispatch(
        el,
        EventInit {
            kind: kind.into(),
            input_type: input_type.into(),
            data: data.into(),
            bubbles: true,
            cancelable,
            composing,
            ..Default::default()
        },
    );
    !event.default_prevented()
}

/// Raises `beforeinput`; false when the edit must not happen.
fn allows(el: &Element, input_type: &str, data: &str) -> bool {
    if with_state(el, |s| s.read_only.get()) == Some(true) {
        return false;
    }
    let allowed = dispatch_edit(el, "beforeinput", input_type, data, true);
    with_state(el, |s| {
        s.editing
            .edit
            .replace(allowed.then(|| (input_type.to_string(), data.to_string())))
    });
    allowed
}

fn inserts(el: &Element, text: &str) -> bool {
    let (intent, composing) =
        with_state(el, |s| (s.editing.intent(), s.editing.composing.get())).unwrap_or_default();
    match intent {
        Some("insertFromPaste") => allows(el, "insertFromPaste", text),
        _ if composing => {
            with_state(el, |s| s.editing.composed.replace(text.to_string()));
            allows(el, "insertCompositionText", text)
        }
        _ if text == "\n" => allows(el, "insertLineBreak", ""),
        _ => allows(el, "insertText", text),
    }
}

fn deletes(el: &Element, forward: bool) -> bool {
    let intent = with_state(el, |s| s.editing.intent())
        .flatten()
        .filter(|i| i.starts_with("delete"));
    allows(
        el,
        intent.unwrap_or(if forward {
            "deleteContentForward"
        } else {
            "deleteContentBackward"
        }),
        "",
    )
}

/// The input type and data of an edit ArkUI made at once: a paste, a cut or a drop.
fn whole_edit(el: &Element, before: &str, after: &str) -> (String, String) {
    let intent = with_state(el, |s| s.editing.intent()).flatten();
    let same = |a: &mut dyn Iterator<Item = char>, b: &mut dyn Iterator<Item = char>| {
        a.zip(b).take_while(|(a, b)| a == b).count()
    };
    let start = same(&mut before.chars(), &mut after.chars());
    let (old, new) = (before.chars().count(), after.chars().count());
    let end = same(&mut before.chars().rev(), &mut after.chars().rev()).min(old.min(new) - start);
    let added: String = after.chars().skip(start).take(new - end - start).collect();
    let kind = intent.unwrap_or(if added.is_empty() {
        "deleteByCut"
    } else {
        "insertFromPaste"
    });
    (kind.into(), added)
}

fn edited(el: &Element, text: String) {
    let before = value(el);
    if before == text {
        return;
    }
    let known = with_state(el, |s| s.editing.edit.take()).flatten();
    let (kind, data) = known
        .clone()
        .unwrap_or_else(|| whole_edit(el, &before, &text));
    let composing = with_state(el, |s| s.editing.composing.get()).unwrap_or(false);
    if known.is_none() && !composing && !allows(el, &kind, &data) {
        return apply_value(el);
    }
    with_state(el, |s| {
        s.editing.edit.take();
        s.value.replace(text);
    });
    dispatch_edit(el, "input", &kind, &data, false);
    if kind == "insertCompositionText" {
        end_composition(el);
    }
    el.invalidate_layout();
}

/// The keyboard shows `text` as not committed yet.
fn preedit(el: &Element, text: &str) {
    if text.is_empty() {
        // What is committed can come after this.
        let weak = el.downgrade();
        glib::idle_add_local_once(move || {
            if let Some(el) = weak.upgrade() {
                end_composition(&el);
            }
        });
        return;
    }
    if with_state(el, |s| s.editing.composed.replace(text.to_string()) == text) == Some(true) {
        return;
    }
    if with_state(el, |s| s.editing.composing.replace(true)) == Some(false) {
        let replaced = selected_text(el);
        dispatch_edit(el, "compositionstart", "", &replaced, false);
    }
    dispatch_edit(el, "compositionupdate", "", text, false);
}

fn end_composition(el: &Element) {
    if with_state(el, |s| s.editing.composing.get()) != Some(true) {
        return;
    }
    let text = with_state(el, |s| s.editing.composed.take()).unwrap_or_default();
    dispatch_edit(el, "compositionend", "", &text, false);
    with_state(el, |s| s.editing.composing.set(false));
}

fn wire_text(el: &Element, control: &gtk::Widget, area: bool) {
    let listen = |kind: ArkUI_NodeEventType, run: fn(&Element, &ControlEvent)| {
        let weak = el.downgrade();
        control.on(kind, move |event| {
            if let Some(el) = weak.upgrade() {
                run(&el, event);
            }
        });
    };
    let pick = |entry, area_kind| if area { area_kind } else { entry };
    listen(
        pick(
            NODE_TEXT_INPUT_ON_WILL_INSERT,
            NODE_TEXT_AREA_ON_WILL_INSERT,
        ),
        |el, event| {
            event.answer(inserts(el, &event.asked_text()));
        },
    );
    listen(
        pick(
            NODE_TEXT_INPUT_ON_WILL_DELETE,
            NODE_TEXT_AREA_ON_WILL_DELETE,
        ),
        |el, event| {
            event.answer(deletes(el, event.asked_int(1) == 1));
        },
    );
    listen(
        pick(NODE_TEXT_INPUT_ON_CHANGE, NODE_TEXT_AREA_ON_CHANGE),
        |el, event| edited(el, event.text()),
    );
    // Where the system has this one, it comes instead of the plain change.
    listen(
        pick(
            NODE_TEXT_INPUT_ON_CHANGE_WITH_PREVIEW_TEXT,
            NODE_TEXT_AREA_ON_CHANGE_WITH_PREVIEW_TEXT,
        ),
        |el, event| {
            preedit(el, &event.preview());
            edited(el, event.text());
        },
    );
    listen(
        pick(NODE_TEXT_INPUT_ON_PASTE, NODE_TEXT_AREA_ON_PASTE),
        |el, _| {
            with_state(el, |s| {
                s.editing
                    .intent
                    .set(Some(("insertFromPaste", Instant::now())))
            });
        },
    );
    if !area {
        listen(NODE_TEXT_INPUT_ON_CUT, |el, _| {
            with_state(el, |s| {
                s.editing.intent.set(Some(("deleteByCut", Instant::now())))
            });
        });
        listen(NODE_TEXT_INPUT_ON_SUBMIT, |el, _| {
            commit(el);
            crate::focus::submitted(el);
        });
    }
    control.follow_focus();
}

fn wire(el: &Element, control: &gtk::Widget, kind: i32, area: bool) {
    if area || is_text(kind) {
        return wire_text(el, control, area);
    }
    if kind != RANGE {
        return;
    }
    control.follow_focus();
    let weak = el.downgrade();
    control.on(NODE_SLIDER_EVENT_ON_CHANGE, move |event| {
        let Some(el) = weak.upgrade() else { return };
        let value = snap(&el, event.float(0) as f64);
        let v = format!("{value}");
        let is_moved = with_state(&el, |s| s.value.replace(v.clone()) != v) == Some(true);
        if is_moved {
            emit(&el, "input", v, Vec::new());
        }
        let is_done = event.int(1) >= SLIDER_END;
        if is_done {
            commit_range(&el);
        }
    });
}

fn commit_range(el: &Element) {
    let value = value(el);
    if with_state(el, |s| s.committed.replace(value.clone()) != value) == Some(true) {
        emit(el, "change", value, Vec::new());
    }
}

/// A range value inside the limits and on a step.
fn snap(el: &Element, value: f64) -> f64 {
    controls::snap(with_state(el, |s| s.bounds.get()).unwrap_or(BOUNDS), value)
}

pub fn commit(el: &Element) {
    let value = value(el);
    let is_changed = with_state(el, |s| {
        s.is_text() && s.committed.replace(value.clone()) != value
    });
    if is_changed == Some(true) {
        emit(el, "change", value, Vec::new());
    }
}

pub fn set_options(el: &Element, text: &str) {
    with_state(el, |s| s.choices.replace(parse_choices(text)));
    apply_value(el);
    el.invalidate_layout();
}

pub fn set_selected(el: &Element, index: i32) {
    with_state(el, |s| s.selected.set(index));
    apply_value(el);
}

pub fn set_bounds(el: &Element, min: &str, max: &str, step: &str) {
    with_state(el, |s| s.bounds.set(controls::bounds(min, max, step)));
    apply_value(el);
}

pub fn set_read_only(el: &Element, value: bool) {
    with_state(el, |s| s.read_only.set(value));
    apply_value(el);
}

/// A click by keyboard or by an accessibility service.
pub fn click(el: &Element) {
    let click = EventInit {
        kind: "click".into(),
        bubbles: true,
        cancelable: true,
        ..Default::default()
    };
    if !events::dispatch(el, click).default_prevented()
        && !matches!(kind(el), BUTTON | SUBMIT | RESET)
    {
        activate(el);
    }
}

/// Does what a click on the control does: toggles it, or opens its picker or menu.
pub fn activate(el: &Element) {
    match kind(el) {
        CHECKBOX | RADIO => {
            let is_on = with_state(el, |s| s.checked.get()) == Some(true);
            if kind(el) == RADIO && is_on {
                return;
            }
            set_checked(el, !is_on);
            chosen(el, if is_on { "" } else { "on" });
        }
        SELECT => open_menu(el),
        DATE | TIME | DATE_TIME | MONTH => open_picker(el),
        COLOR => open_colors(el),
        FILE => open_files(el),
        BUTTON | SUBMIT | RESET => {
            let click = EventInit {
                kind: "click".into(),
                bubbles: true,
                cancelable: true,
                ..Default::default()
            };
            events::dispatch(el, click);
        }
        _ => {}
    }
}

/// Whether Enter and Space do what a click does.
pub fn activation_keys(el: &Element) -> (bool, bool) {
    match kind(el) {
        BUTTON | SUBMIT | RESET | FILE | COLOR => (true, true),
        CHECKBOX | RADIO | SELECT | DATE | TIME | DATE_TIME | MONTH => (false, true),
        _ => (false, false),
    }
}

fn hold(el: &Element, dialog: Option<Dialog>) {
    with_state(el, |s| s.dialog.replace(dialog));
}

fn open_menu(el: &Element) {
    let Some((choices, selected)) =
        with_state(el, |s| (s.choices.borrow().clone(), s.selected.get()))
    else {
        return;
    };
    let weak = el.downgrade();
    let dialog = dialogs::menu(&choices, line_of(&choices, selected), move |line| {
        let Some(el) = weak.upgrade() else { return };
        hold(&el, None);
        let Some((index, label)) = with_state(&el, |s| {
            let choices = s.choices.borrow();
            (
                index_of(&choices, line as u32),
                choices
                    .get(line)
                    .map(|c| c.label.clone())
                    .unwrap_or_default(),
            )
        }) else {
            return;
        };
        if index >= 0 && with_state(&el, |s| s.selected.get()) != Some(index) {
            set_selected(&el, index);
            chosen(&el, &label);
        }
    });
    hold(el, dialog);
}

fn open_picker(el: &Element) {
    if with_state(el, |s| s.read_only.get()) == Some(true) {
        return;
    }
    let weak = el.downgrade();
    let dialog = dialogs::moment(kind(el), &value(el), move |picked| {
        let Some(el) = weak.upgrade() else { return };
        hold(&el, None);
        let Some(picked) = picked.filter(|picked| *picked != value(&el)) else {
            return;
        };
        set_value(&el, &picked);
        chosen(&el, &picked);
    });
    hold(el, dialog);
}

fn open_colors(el: &Element) {
    let weak = el.downgrade();
    let dialog = dialogs::colors(rgb_of(&value(el)), move |color| {
        let Some(el) = weak.upgrade() else { return };
        hold(&el, None);
        let Some(color) = color else { return };
        let color = format!("#{color:06x}");
        if value(&el) != color {
            set_value(&el, &color);
            chosen(&el, &color);
        }
    });
    hold(el, dialog);
}

type FilePicker = extern "C" fn(el: *mut c_void, multiple: bool, accept: *const c_char);

thread_local! {
    static FILE_PICKER: Cell<Option<FilePicker>> = const { Cell::new(None) };
}

/// Called to let the user choose files, which come back through [`set_files`].
pub fn set_file_picker(picker: Option<FilePicker>) {
    FILE_PICKER.with(|p| p.set(picker));
}

fn open_files(el: &Element) {
    let Some(picker) = FILE_PICKER.with(Cell::get) else {
        return;
    };
    let (multiple, accept) = with_state(el, |s| {
        (s.multiple.get(), s.accept.borrow().replace('\0', ""))
    })
    .unwrap_or_default();
    let accept = std::ffi::CString::new(accept).unwrap_or_default();
    picker(el.as_ptr() as *mut c_void, multiple, accept.as_ptr());
}

/// The paths the user chose, one a line.
pub fn set_files(el: &Element, paths: &str) {
    let paths: Vec<String> = paths.lines().map(str::to_string).collect();
    let Some(first) = paths.first().cloned() else {
        return;
    };
    with_state(el, |s| s.value.replace(first.clone()));
    for kind in ["input", "change"] {
        emit(el, kind, first.clone(), paths.clone());
    }
}

/// `#rrggbb`, or black as on the web.
fn rgb_of(value: &str) -> u32 {
    let digits = value.trim().strip_prefix('#').filter(|d| d.len() == 6);
    digits
        .and_then(|d| u32::from_str_radix(d, 16).ok())
        .unwrap_or(0)
}

/// Writes the state into the control without raising input events.
fn apply_value(el: &Element) {
    let guard = el.input_state();
    let Some(s) = guard.as_ref() else { return };
    let control = s.control.borrow().clone();
    let Some(node) = control.map(|c| c.node()) else {
        return;
    };
    let value = s.value();
    if s.is_text() {
        let (text, hint, length, keyboard) = if s.area {
            (
                NODE_TEXT_AREA_TEXT,
                NODE_TEXT_AREA_PLACEHOLDER,
                NODE_TEXT_AREA_MAX_LENGTH,
                NODE_TEXT_AREA_ENABLE_KEYBOARD_ON_FOCUS,
            )
        } else {
            (
                NODE_TEXT_INPUT_TEXT,
                NODE_TEXT_INPUT_PLACEHOLDER,
                NODE_TEXT_INPUT_MAX_LENGTH,
                NODE_TEXT_INPUT_ENABLE_KEYBOARD_ON_FOCUS,
            )
        };
        if gtk::platform::get_string(node, text).unwrap_or_default() != value {
            set_string(node, text, &value);
            let end = value.encode_utf16().count() as i32;
            s.editing.selection.set(Some((end, end)));
        }
        set_string(node, hint, &s.placeholder.borrow());
        match s.max_length.get() {
            most if most >= 0 => {
                set_i32(node, length, &[most]);
            }
            _ => gtk::platform::reset(node, length),
        }
        set_i32(node, keyboard, &[!s.read_only.get() as i32]);
        return;
    }
    match s.kind.get() {
        CHECKBOX => {
            set_i32(node, NODE_CHECKBOX_SELECT, &[s.checked.get() as i32]);
        }
        RADIO => {
            set_i32(node, NODE_RADIO_CHECKED, &[s.checked.get() as i32]);
        }
        RANGE => {
            let (min, max, step) = s.bounds.get();
            // A value that isn't a number is the midpoint, as on the web.
            let number = value.trim().parse::<f64>().ok().filter(|v| v.is_finite());
            let value = controls::snap((min, max, step), number.unwrap_or(min + (max - min) / 2.0));
            set_f32(node, NODE_SLIDER_MIN_VALUE, &[min as f32]);
            set_f32(node, NODE_SLIDER_MAX_VALUE, &[max.max(min) as f32]);
            let step = if step > 0.0 {
                step
            } else {
                (max - min) / 1000.0
            };
            set_f32(node, NODE_SLIDER_STEP, &[step.clamp(0.01, 100.0) as f32]);
            set_f32(node, NODE_SLIDER_VALUE, &[value as f32]);
            s.value.replace(format!("{value}"));
        }
        COLOR => {
            set_u32(node, NODE_BACKGROUND_COLOR, &[0xff00_0000 | rgb_of(&value)]);
        }
        SELECT => {
            let choices = s.choices.borrow();
            let label = line_of(&choices, s.selected.get()).map_or("", |line| &choices[line].label);
            set_string(node, NODE_TEXT_CONTENT, label);
        }
        kind => {
            let label = match kind {
                FILE => "Choose File",
                SUBMIT if value.is_empty() => "Submit",
                RESET if value.is_empty() => "Reset",
                kind if value.is_empty() => dialogs::pattern(kind),
                _ => &value,
            };
            set_string(node, NODE_TEXT_CONTENT, label);
        }
    }
}

pub fn set_kind(el: &Element, kind: i32) {
    if with_state(el, |s| s.kind.replace(kind) != kind) == Some(true) {
        rebuild_control(el);
    }
}

pub fn kind(el: &Element) -> i32 {
    with_state(el, |s| s.kind.get()).unwrap_or(0)
}

pub fn set_value(el: &Element, value: &str) {
    with_state(el, |s| {
        s.value.replace(value.to_string());
        s.committed.replace(value.to_string());
    });
    apply_value(el);
}

pub fn value(el: &Element) -> String {
    with_state(el, InputState::value).unwrap_or_default()
}

pub fn set_placeholder(el: &Element, value: &str) {
    with_state(el, |s| s.placeholder.replace(value.to_string()));
    apply_value(el);
    el.invalidate_layout();
}

/// ArkUI's text area draws its own.
pub fn snapshot_placeholder(_el: &Element, _s: &gtk::Snapshot, _g: &crate::paint::BoxGeometry) {}

pub fn placeholder(el: &Element) -> String {
    with_state(el, |s| s.placeholder.borrow().clone()).unwrap_or_default()
}

pub fn set_checked(el: &Element, value: bool) {
    with_state(el, |s| s.checked.set(value));
    apply_value(el);
}

pub fn set_appearance_none(el: &Element, value: bool) {
    with_state(el, |s| {
        s.appearance_none.set(value);
        s.style_changed(el);
    });
    el.invalidate_layout();
    el.queue_draw();
}

/// ArkUI has no shadows for a field's text.
pub fn text_shadow_changed(_el: &Element) {}

pub fn set_placeholder_color(el: &Element, argb: Option<u32>) {
    with_state(el, |s| {
        s.placeholder_color.set(argb);
        s.style_changed(el);
    });
}

pub fn set_font_family(el: &Element, family: &str) {
    with_state(el, |s| {
        s.font_family.replace(family.to_string());
        s.style_changed(el);
    });
    el.invalidate_layout();
}

pub fn set_int(el: &Element, which: &str, value: i32) {
    with_state(el, |s| match which {
        "rows" => s.rows.set(value.max(1)),
        "cols" => s.cols.set(value.max(1)),
        _ => s.max_length.set(value),
    });
    apply_value(el);
    el.invalidate_layout();
}

pub fn allocate(el: &Element, _width: f32, _height: f32) {
    let Some((Some(control), kind, area)) =
        with_state(el, |s| (s.control.borrow().clone(), s.kind.get(), s.area))
    else {
        return;
    };
    let content = el.content_box();
    let (mut x, mut width) = (content.x(), content.width());
    if !area && matches!(kind, CHECKBOX | RADIO) {
        let side = width.min(content.height());
        x += (width - side) / 2.0;
        width = side;
    }
    if !area && kind == RANGE {
        let (across, down) = (
            ARKUI_SLIDER_DIRECTION_HORIZONTAL as i32,
            ARKUI_SLIDER_DIRECTION_VERTICAL as i32,
        );
        let is_vertical = crate::text::vertical(el).is_some();
        set_i32(
            control.node(),
            NODE_SLIDER_DIRECTION,
            &[if is_vertical { down } else { across }],
        );
        set_i32(
            control.node(),
            NODE_SLIDER_REVERSE,
            &[(resolve_style(el).direction == 2) as i32],
        );
    }
    crate::element::allocate_widget(&control, x, content.y(), width, content.height(), None);
}

fn line(el: &Element, style: &TextStyle) -> pango::Layout {
    let layout = el.create_pango_layout(Some("0"));
    layout.set_font_description(Some(&crate::text::font_desc(style)));
    layout
}

/// Where the text sits in a content box `height` tall; controls without text sit on their bottom edge.
fn text_baseline(kind: i32, line: &pango::Layout, height: f32) -> Option<f32> {
    if matches!(kind, CHECKBOX | RADIO | RANGE | COLOR) {
        return None;
    }
    let (_, text) = line.pixel_size();
    let baseline = line.baseline() as f32 / pango::SCALE as f32;
    Some((height - text as f32) / 2.0 + baseline)
}

extern "C" fn measure(data: *const c_void, kw: f32, kh: f32, aw: f32, _ah: f32) -> i64 {
    let widget: gtk::Widget = unsafe { from_glib_none(data as *mut gtk::ffi::GtkWidget) };
    let Ok(el) = widget.downcast::<Element>() else {
        return engine::pack(0.0, 0.0);
    };
    let guard = el.input_state();
    let Some(s) = guard.as_ref().filter(|s| s.control.borrow().is_some()) else {
        return engine::pack(0.0, 0.0);
    };
    let style = resolve_style(&el);
    let line = line(&el, &style);
    if aw == crate::text::BASELINE_QUERY {
        let baseline = if s.area {
            None
        } else {
            text_baseline(s.kind.get(), &line, kh)
        };
        return engine::pack(baseline.unwrap_or(f32::NAN), crate::text::BASELINE_QUERY);
    }
    let char_w = style.size * 0.5;
    let line_h = line.pixel_size().1 as f32;
    let (w, h) = if s.area {
        (s.cols.get() as f32 * char_w, s.rows.get() as f32 * line_h)
    } else {
        match s.kind.get() {
            CHECKBOX | RADIO => (style.size.max(13.0), style.size.max(13.0)),
            RANGE => (129.0, style.size.max(16.0)),
            COLOR => (50.0, 27.0),
            SELECT => {
                let widest = s.choices.borrow().iter().fold(0, |widest, choice| {
                    line.set_text(&choice.label);
                    let indent = if choice.grouped { GROUP_INDENT } else { 0 };
                    widest.max(line.pixel_size().0 + indent)
                });
                let arrow = if s.appearance_none.get() {
                    NO_ARROW
                } else {
                    ARROW
                };
                (widest as f32 + arrow, line_h)
            }
            BUTTON | SUBMIT | RESET | FILE => {
                let label = s
                    .control
                    .borrow()
                    .as_ref()
                    .and_then(|c| gtk::platform::get_string(c.node(), NODE_TEXT_CONTENT));
                line.set_text(&label.unwrap_or_default());
                (line.pixel_size().0 as f32, line_h)
            }
            _ => (20.0 * char_w, line_h),
        }
    };
    engine::pack(
        if kw.is_nan() { w } else { kw },
        if kh.is_nan() { h } else { kh },
    )
}

fn field(el: &Element) -> Option<(ArkUI_NodeHandle, ArkUI_NodeAttributeType)> {
    let guard = el.input_state();
    let s = guard.as_ref().filter(|s| s.is_text())?;
    let control = s.control.borrow().clone()?;
    Some((
        control.node(),
        if s.area {
            NODE_TEXT_AREA_TEXT_SELECTION
        } else {
            NODE_TEXT_INPUT_TEXT_SELECTION
        },
    ))
}

fn selected_text(el: &Element) -> String {
    let (start, end) = selection(el);
    let units: Vec<u16> = value(el)
        .encode_utf16()
        .skip(start as usize)
        .take((end - start).max(0) as usize)
        .collect();
    String::from_utf16_lossy(&units)
}

/// Where the selection starts and ends, in UTF-16 units.
pub fn selection(el: &Element) -> (i32, i32) {
    let Some((node, attribute)) = field(el) else {
        return (0, 0);
    };
    let kept = with_state(el, |s| s.editing.selection.get()).flatten();
    kept.unwrap_or_else(|| {
        (
            get_i32(node, attribute, 0).unwrap_or(0),
            get_i32(node, attribute, 1).unwrap_or(0),
        )
    })
}

pub fn select(el: &Element, start: i32, end: i32) {
    let Some((node, attribute)) = field(el) else {
        return;
    };
    let length = value(el).encode_utf16().count() as i32;
    let end = end.clamp(0, length);
    let range = (start.clamp(0, end), end);
    let is_focused = el.focus_child().is_some();
    with_state(el, |s| {
        s.editing.selection.set((!is_focused).then_some(range))
    });
    if is_focused {
        set_i32(node, attribute, &[range.0, range.1]);
    }
}

/// ArkUI drops the selection with the focus.
pub fn blurred(el: &Element) {
    end_composition(el);
    if field(el).is_some() {
        let range = selection(el);
        with_state(el, |s| s.editing.selection.set(Some(range)));
    }
}

/// The user put the caret somewhere by focusing the field.
pub fn focused(el: &Element) {
    with_state(el, |s| s.editing.selection.set(None));
}

/// Focuses the field from code, which keeps its selection.
pub fn focus(el: &Element) {
    let Some(control) = with_state(el, |s| s.control.borrow().clone()).flatten() else {
        return;
    };
    if el.focus_child().is_some() {
        return;
    }
    let kept = with_state(el, |s| s.editing.selection.get()).flatten();
    control.grab_focus();
    if let (Some((start, end)), true) = (kept, field(el).is_some()) {
        select(el, start, end);
    }
}
