//! `<input>` / `<textarea>`: a bare GTK control in the content box.

use crate::element::{mark_internal, Element};
use crate::engine::{self, mason};
use crate::events::{self, EventInit};
use crate::text::{resolve_style, TextStyle};
use gtk::gdk;
use gtk::glib::translate::*;
use gtk::pango;
use gtk::prelude::*;
use mason_core::style::{DisplayMode, StyleKeys};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

pub const TEXT: i32 = 0;
pub const BUTTON: i32 = 1;
pub const CHECKBOX: i32 = 2;
pub const PASSWORD: i32 = 4;
pub const RADIO: i32 = 6;
pub const NUMBER: i32 = 7;
pub const RANGE: i32 = 8;
pub const COLOR: i32 = 11;
pub const FILE: i32 = 12;
pub const SUBMIT: i32 = 13;
pub const RESET: i32 = 19;
pub const HIDDEN: i32 = 20;
pub const SELECT: i32 = 21;

pub(crate) const HIDDEN_KEY: &str = "mason-input-hidden";

pub struct InputState {
    pub kind: Cell<i32>,
    pub area: bool,
    pub control: RefCell<Option<gtk::Widget>>,
    /// The editable inside: GtkEntry or GtkTextView.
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
    /// `min`, `max` and `step` of a range.
    bounds: Cell<(f64, f64, f64)>,
    choices: RefCell<Vec<Choice>>,
    pub selected: Cell<i32>,
    /// What the last `change` reported.
    committed: RefCell<String>,
    font_family: RefCell<String>,
    css: gtk::CssProvider,
    class: String,
    /// Set while the value is written from JS, so no input event fires.
    quiet: Cell<bool>,
    editing: Editing,
}

/// The user's edit in progress, as `beforeinput` and `input` describe it.
#[derive(Default)]
struct Editing {
    /// What the key pressed or the menu item chosen is about to do, and since when.
    intent: Cell<Option<(&'static str, Instant)>>,
    /// The edit `beforeinput` allowed.
    edit: RefCell<Option<(String, String)>>,
    /// The selection typing took out, and where it was: put back if what replaces it is refused.
    taken: RefCell<Option<(i32, String)>>,
    /// Inside one of GtkTextBuffer's user actions, which raise one `input`.
    grouped: Cell<bool>,
    composing: Cell<bool>,
    composed: RefCell<String>,
    /// The selection of an entry without the focus. GTK would scroll to a caret set at the end.
    selection: Cell<Option<(i32, i32)>>,
}

/// How long a paste may take to arrive.
const INTENT: Duration = Duration::from_secs(1);

impl Editing {
    fn intent(&self) -> Option<&'static str> {
        let (kind, since) = self.intent.get()?;
        (since.elapsed() < INTENT).then_some(kind)
    }
}

/// A line of a `<select>`'s menu.
#[derive(Clone)]
struct Choice {
    label: String,
    title: bool,
    grouped: bool,
    disabled: bool,
}

/// Lines split by U+001E, each `flags U+001F label`: see `Select._push`.
fn parse_choices(text: &str) -> Vec<Choice> {
    text.split('\u{1e}')
        .filter_map(|line| line.split_once('\u{1f}'))
        .map(|(flags, label)| Choice {
            label: label.to_string(),
            title: flags.contains('g'),
            grouped: flags.contains('i'),
            disabled: flags.contains('d'),
        })
        .collect()
}

/// The menu line of option `index`, whose count leaves out group titles.
fn line_of(choices: &[Choice], index: i32) -> Option<usize> {
    let index = usize::try_from(index).ok()?;
    let mut options = choices.iter().enumerate().filter(|(_, c)| !c.title);
    options.nth(index).map(|(line, _)| line)
}

fn index_of(choices: &[Choice], line: u32) -> i32 {
    match choices.get(line as usize) {
        Some(c) if !c.title => {
            choices[..line as usize].iter().filter(|c| !c.title).count() as i32
        }
        _ => -1,
    }
}

thread_local! {
    static NEXT_ID: Cell<u32> = const { Cell::new(1) };
}

impl InputState {
    pub fn dispose(&self) {
        if let Some(display) = gdk::Display::default() {
            gtk::style_context_remove_provider_for_display(&display, &self.css);
        }
    }

    pub fn value(&self) -> String {
        self.value.borrow().clone()
    }

    /// Fonts, colors and the bare look of text controls.
    pub fn style_changed(&self, el: &Element) {
        let style = resolve_style(el);
        let c = style.color;
        let color = format!(
            "rgba({},{},{},{:.3})",
            (c >> 16) & 0xff,
            (c >> 8) & 0xff,
            c & 0xff,
            (c >> 24) as f32 / 255.0
        );
        let family = {
            let f = self.font_family.borrow();
            if f.is_empty() {
                style.family.clone()
            } else {
                f.clone()
            }
        };
        let family = crate::fonts::resolve(&family, style.weight, style.italic).replace('"', "");
        let kind = self.kind.get();
        let bare = self.area
            || !matches!(kind, CHECKBOX | RADIO | RANGE | COLOR)
            || self.appearance_none.get();
        let mut css = format!(
            ".{cls}, .{cls} text, .{cls} textview, .{cls} textview text, .{cls} label {{ color: {color}; font-family: \"{family}\"; font-size: {size}px; font-weight: {weight}; font-style: {italic}; }}\n",
            cls = self.class,
            size = style.size,
            weight = style.weight,
            italic = if style.italic { "italic" } else { "normal" },
        );
        if kind == SELECT {
            css += &format!(
                ".{cls}, .{cls} > button, .{cls} > button > box {{ background: none; border: none; box-shadow: none; outline: none; padding: 0; margin: 0; min-height: 0; min-width: 0; }}\n",
                cls = self.class
            );
            if self.appearance_none.get() {
                css += &format!(".{} > button arrow {{ -gtk-icon-size: 0; min-width: 0; }}\n", self.class);
            }
        } else if kind == COLOR {
            css += &format!(
                ".{cls}, .{cls} > button, .{cls} colorswatch, .{cls} colorswatch overlay {{ background: none; border: none; border-radius: 0; box-shadow: none; outline: none; padding: 0; margin: 0; min-height: 0; min-width: 0; }}\n",
                cls = self.class
            );
        } else if bare {
            css += &format!(
                ".{cls}, .{cls} > *, .{cls} textview, .{cls} textview text {{ background: none; border: none; box-shadow: none; outline: none; padding: 0; margin: 0; min-height: 0; min-width: 0; }}\n",
                cls = self.class
            );
        }
        if let Some(pc) = self.placeholder_color.get() {
            css += &format!(
                ".{cls} text placeholder {{ color: rgba({},{},{},{:.3}); }}\n",
                (pc >> 16) & 0xff,
                (pc >> 8) & 0xff,
                pc & 0xff,
                (pc >> 24) as f32 / 255.0,
                cls = self.class
            );
        }
        let shadows: Vec<String> = crate::text::text_shadows(el)
            .iter()
            .map(|s| {
                format!(
                    "{}px {}px {}px rgba({},{},{},{:.3})",
                    s.dx,
                    s.dy,
                    s.blur,
                    (s.argb >> 16) & 0xff,
                    (s.argb >> 8) & 0xff,
                    s.argb & 0xff,
                    (s.argb >> 24) as f32 / 255.0
                )
            })
            .collect();
        if !shadows.is_empty() {
            css += &format!(
                ".{cls} text, .{cls} textview text {{ text-shadow: {}; }}\n",
                shadows.join(", "),
                cls = self.class
            );
        }
        self.css.load_from_data(&css);
        self.align(&style);
    }

    fn align(&self, style: &TextStyle) {
        let control = self.control.borrow();
        let Some(control) = control.as_ref() else { return };
        let rtl = style.direction == 2;
        let direction = match style.direction {
            0 => gtk::TextDirection::None,
            2 => gtk::TextDirection::Rtl,
            _ => gtk::TextDirection::Ltr,
        };
        let right = match style.align {
            2 => true,
            1 | 3 => false,
            6 => !rtl,
            _ => rtl,
        };
        if let Some(view) = text_view(control) {
            view.set_direction(direction);
            view.set_justification(match style.align {
                3 => gtk::Justification::Center,
                4 => gtk::Justification::Fill,
                _ if right => gtk::Justification::Right,
                _ => gtk::Justification::Left,
            });
        } else if let Some(entry) = control.downcast_ref::<gtk::Entry>() {
            entry.set_direction(direction);
            if let Some(text) = entry.delegate() {
                text.upcast_ref::<gtk::Widget>().set_direction(direction);
            }
            let x = if style.align == 3 { 0.5 } else { f32::from(right) };
            // GTK counts from the right when the text itself, or the entry for text without letters, runs so.
            let text = entry.text();
            let from_right = match pango::find_base_dir(&text) {
                // The placeholder's label takes it as it is.
                _ if text.is_empty() => false,
                pango::Direction::Rtl | pango::Direction::WeakRtl if entry.property::<bool>("visibility") => true,
                pango::Direction::Ltr | pango::Direction::WeakLtr if entry.property::<bool>("visibility") => false,
                _ => rtl,
            };
            EditableExt::set_alignment(entry, if from_right { 1.0 - x } else { x });
        }
    }
}

/// A check box or radio the platform draws; it has no background of its own.
pub fn draws_native_mark(el: &Element) -> bool {
    el.input_state()
        .as_ref()
        .is_some_and(|s| matches!(s.kind.get(), CHECKBOX | RADIO) && !s.appearance_none.get())
}

fn control_for(kind: i32, area: bool) -> Option<gtk::Widget> {
    if area {
        let view = gtk::TextView::new();
        view.set_wrap_mode(gtk::WrapMode::WordChar);
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_child(Some(&view));
        return Some(scroller.upcast());
    }
    if kind == HIDDEN {
        return None;
    }
    Some(match kind {
        CHECKBOX => gtk::CheckButton::new().upcast(),
        RADIO => {
            // GTK draws a round one only in a group; the script unchecks the others.
            let check = gtk::CheckButton::new();
            let group = gtk::CheckButton::new();
            check.set_group(Some(&group));
            unsafe { check.set_data("mason-radio-group", group) };
            check.upcast()
        }
        RANGE => gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0).upcast(),
        COLOR => gtk::ColorButton::new().upcast(),
        SELECT => gtk::DropDown::builder().build().upcast(),
        BUTTON | SUBMIT | RESET | FILE => gtk::Button::new().upcast(),
        _ => {
            let entry = gtk::Entry::new();
            entry.set_has_frame(false);
            match kind {
                PASSWORD => entry.set_visibility(false),
                NUMBER => entry.set_input_purpose(gtk::InputPurpose::Number),
                3 => entry.set_input_purpose(gtk::InputPurpose::Email),
                9 => entry.set_input_purpose(gtk::InputPurpose::Phone),
                10 => entry.set_input_purpose(gtk::InputPurpose::Url),
                _ => {}
            }
            entry.upcast()
        }
    })
}

fn text_view(control: &gtk::Widget) -> Option<gtk::TextView> {
    control
        .downcast_ref::<gtk::ScrolledWindow>()?
        .child()?
        .downcast::<gtk::TextView>()
        .ok()
}

/// Whether a point is on `el` but beside its control, which its padding and border belong to.
pub fn on_padding(el: &Element, x: f64, y: f64) -> bool {
    el.is_sensitive() && crate::space::pick_in(el, x, y).as_ref() == Some(el.upcast_ref())
}

pub fn press_padding(el: &Element) {
    let control = el.input_state().as_ref().and_then(|s| s.control.borrow().clone());
    if let Some(control) = control {
        text_view(&control).map_or(control, |view| view.upcast()).grab_focus();
    }
}

pub fn init(el: &Element, area: bool) {
    let id = NEXT_ID.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    });
    let state = InputState {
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
        bounds: Cell::new((0.0, 100.0, 1.0)),
        choices: RefCell::new(Vec::new()),
        selected: Cell::new(-1),
        committed: RefCell::new(String::new()),
        font_family: RefCell::new(String::new()),
        css: gtk::CssProvider::new(),
        class: format!("mason-input-{id}"),
        quiet: Cell::new(false),
        editing: Editing::default(),
    };
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &state.css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
    }
    el.input_state_mut().replace(state);
    rebuild_control(el);
    let padding = gtk::GestureClick::new();
    let weak = el.downgrade();
    padding.connect_pressed(move |_, _, x, y| {
        if let Some(el) = weak.upgrade().filter(|el| on_padding(el, x, y)) {
            press_padding(&el);
        }
    });
    let weak = el.downgrade();
    padding.connect_released(move |_, _, x, y| {
        if let Some(el) = weak.upgrade().filter(|el| on_padding(el, x, y)) {
            activate(&el);
        }
    });
    el.add_controller(padding);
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
    if let Some(old) = el
        .input_state()
        .as_ref()
        .and_then(|s| s.control.borrow_mut().take())
    {
        old.unparent();
    }
    if let Some(control) = control_for(kind, area) {
        mark_internal(&control);
        if let Some(s) = el.input_state().as_ref() {
            control.add_css_class(&s.class);
            s.control.replace(Some(control.clone()));
        }
        control.set_parent(el);
        crate::aria::reapply(el);
        crate::hover::reapply(el);
        wire(el, &control, kind, area);
        if kind == SELECT {
            fill_menu(el);
        }
        apply_value(el);
        if let Some(s) = el.input_state().as_ref() {
            s.style_changed(el);
        }
    }
    if !area {
        let hidden = kind == HIDDEN;
        let was_visible = el.is_visible();
        if hidden {
            unsafe { el.set_data(HIDDEN_KEY, true) };
            if was_visible {
                el.set_visible(false);
            }
        } else {
            unsafe {
                let _ = el.steal_data::<bool>(HIDDEN_KEY);
            }
            let hidden_by_details =
                unsafe { el.data::<bool>(crate::details::HIDDEN_KEY).is_some() };
            if !hidden_by_details && !was_visible {
                el.set_visible(true);
            }
        }
        if el.is_visible() != was_visible {
            if let Some(parent) = Element::mason_parent(el.upcast_ref()) {
                parent.mark_children_dirty();
            }
        }
    }
    el.invalidate_layout();
}

fn emit(el: &Element, kind: &str, data: String) {
    let quiet = el.input_state().as_ref().is_some_and(|s| s.quiet.get());
    if quiet {
        return;
    }
    events::dispatch(
        el,
        EventInit {
            kind: kind.to_string(),
            data,
            bubbles: true,
            cancelable: false,
            ..Default::default()
        },
    );
}

fn with_editing<T>(el: &Element, f: impl FnOnce(&Editing) -> T) -> Option<T> {
    el.input_state().as_ref().map(|s| f(&s.editing))
}

fn is_quiet(el: &Element) -> bool {
    el.input_state().as_ref().is_none_or(|s| s.quiet.get())
}

fn dispatch_edit(el: &Element, kind: &str, input_type: &str, data: &str, cancelable: bool) -> bool {
    let composing = with_editing(el, |e| e.composing.get()).unwrap_or(false);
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
    let allowed = dispatch_edit(el, "beforeinput", input_type, data, true);
    with_editing(el, |e| {
        e.edit
            .replace(allowed.then(|| (input_type.to_string(), data.to_string())))
    });
    allowed
}

/// What an insertion is, and its data: a line break has none.
fn insertion(el: &Element, text: &str) -> (&'static str, String) {
    let (intent, composing) =
        with_editing(el, |e| (e.intent(), e.composing.get())).unwrap_or_default();
    match intent {
        Some("insertFromPaste") => ("insertFromPaste", text.to_string()),
        _ if composing => ("insertCompositionText", text.to_string()),
        _ if text == "\n" => ("insertLineBreak", String::new()),
        _ => ("insertText", text.to_string()),
    }
}

/// `text` is about to go in; false when a listener refused it.
fn inserts(el: &Element, text: &str) -> bool {
    let (kind, data) = insertion(el, text);
    with_editing(el, |e| {
        e.intent.set(None);
        if e.composing.get() {
            e.composed.replace(text.to_string());
        }
    });
    allows(el, kind, &data)
}

/// Text is about to be taken out; false when a listener refused it.
fn deletes(el: &Element, start: i32, text: String) -> bool {
    match with_editing(el, |e| e.intent()).flatten() {
        Some(kind) if kind.starts_with("delete") => {
            with_editing(el, |e| e.intent.set(None));
            allows(el, kind, "")
        }
        // Typed or pasted over: the insertion that follows asks.
        _ => {
            with_editing(el, |e| e.taken.replace(Some((start, text))));
            true
        }
    }
}

/// The control holds `text` now.
fn edited(el: &Element, text: String) {
    let changed = el
        .input_state()
        .as_ref()
        .is_some_and(|s| s.value.replace(text.clone()) != text);
    if is_quiet(el) {
        return;
    }
    let edit = with_editing(el, |e| e.edit.take()).flatten();
    if edit.is_none() && with_editing(el, |e| e.taken.borrow().is_some()) == Some(true) {
        // GTK reports this before what is typed over the selection goes in.
        let weak = el.downgrade();
        gtk::glib::idle_add_local_once(move || {
            let Some(el) = weak.upgrade() else { return };
            if with_editing(&el, |e| e.taken.take()).flatten().is_some() {
                dispatch_edit(&el, "input", "deleteContentBackward", "", false);
            }
        });
        return;
    }
    with_editing(el, |e| e.taken.take());
    if edit.is_none() && !changed {
        return;
    }
    let (kind, data) = edit.unwrap_or_else(|| ("deleteContentBackward".into(), String::new()));
    dispatch_edit(el, "input", &kind, &data, false);
    if kind == "insertCompositionText" {
        end_composition(el);
    }
}

/// The keyboard shows `text` as not committed yet. GTK keeps it out of the value until it is.
fn preedit(el: &Element, text: &str) {
    if is_quiet(el) {
        return;
    }
    if text.is_empty() {
        // What is committed can come after this.
        let weak = el.downgrade();
        with_editing(el, |e| e.composed.replace(String::new()));
        gtk::glib::idle_add_local_once(move || {
            let Some(el) = weak.upgrade() else { return };
            if with_editing(&el, |e| e.composed.borrow().is_empty()) == Some(true) {
                end_composition(&el);
            }
        });
        return;
    }
    if with_editing(el, |e| e.composing.replace(true)) == Some(false) {
        let replaced = selected_text(el);
        dispatch_edit(el, "compositionstart", "", &replaced, false);
    }
    with_editing(el, |e| e.composed.replace(text.to_string()));
    dispatch_edit(el, "compositionupdate", "", text, false);
}

fn end_composition(el: &Element) {
    if with_editing(el, |e| e.composing.get()) != Some(true) {
        return;
    }
    let text = with_editing(el, |e| e.composed.take()).unwrap_or_default();
    dispatch_edit(el, "compositionend", "", &text, false);
    with_editing(el, |e| e.composing.set(false));
}

/// Notes what GTK's own key bindings and menu items are about to do.
fn wire_intents(el: &Element, control: &gtk::Widget) {
    for signal in [
        "backspace",
        "delete-from-cursor",
        "cut-clipboard",
        "paste-clipboard",
    ] {
        let weak = el.downgrade();
        control.connect_local(signal, false, move |values| {
            let el = weak.upgrade()?;
            let kind = match signal {
                "backspace" => "deleteContentBackward",
                "cut-clipboard" => "deleteByCut",
                "paste-clipboard" => "insertFromPaste",
                _ if values.get(2).and_then(|v| v.get::<i32>().ok()).unwrap_or(1) < 0 => {
                    "deleteContentBackward"
                }
                _ => "deleteContentForward",
            };
            with_editing(&el, |e| e.intent.set(Some((kind, Instant::now()))));
            None
        });
    }
}

fn wire_text_view(el: &Element, view: &gtk::TextView) {
    let buffer = view.buffer();
    wire_intents(el, view.upcast_ref());
    let whole = |buffer: &gtk::TextBuffer| {
        buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), false)
            .to_string()
    };
    let w = el.downgrade();
    view.connect_preedit_changed(move |_, text| {
        if let Some(el) = w.upgrade() {
            preedit(&el, text);
        }
    });
    let w = el.downgrade();
    buffer.connect_insert_text(move |buffer, at, text| {
        let Some(el) = w.upgrade().filter(|el| !is_quiet(el)) else {
            return;
        };
        if inserts(&el, text) {
            return;
        }
        buffer.stop_signal_emission_by_name("insert-text");
        if let Some((start, text)) = with_editing(&el, |e| e.taken.take()).flatten() {
            hush(&el, || {
                buffer.insert(at, &text);
                edited(&el, whole(buffer));
            });
            buffer.select_range(&buffer.iter_at_offset(start), at);
        }
    });
    let w = el.downgrade();
    buffer.connect_delete_range(move |buffer, start, end| {
        let Some(el) = w.upgrade().filter(|el| !is_quiet(el)) else {
            return;
        };
        let text = buffer.text(start, end, false).to_string();
        if !deletes(&el, start.offset(), text) {
            buffer.stop_signal_emission_by_name("delete-range");
        }
    });
    let w = el.downgrade();
    buffer.connect_begin_user_action(move |_| {
        if let Some(el) = w.upgrade() {
            with_editing(&el, |e| e.grouped.set(true));
        }
    });
    let w = el.downgrade();
    buffer.connect_end_user_action(move |buffer| {
        let Some(el) = w.upgrade() else { return };
        with_editing(&el, |e| e.grouped.set(false));
        edited(&el, whole(buffer));
    });
    let w = el.downgrade();
    buffer.connect_changed(move |buffer| {
        let Some(el) = w.upgrade() else { return };
        if with_editing(&el, |e| e.grouped.get()) != Some(true) {
            edited(&el, whole(buffer));
        }
        el.invalidate_layout();
        el.queue_draw();
    });
}

fn wire_entry(el: &Element, entry: &gtk::Entry) {
    let w = el.downgrade();
    entry.connect_changed(move |entry| {
        let Some(el) = w.upgrade() else { return };
        if let Some(s) = el.input_state().as_ref() {
            s.align(&resolve_style(&el));
        }
        edited(&el, entry.text().to_string());
    });
    let w = el.downgrade();
    entry.connect_activate(move |_| {
        if let Some(el) = w.upgrade() {
            commit(&el);
        }
    });
    // The GtkText inside raises these, not the entry.
    let Some(text) = entry.delegate().and_downcast::<gtk::Text>() else {
        return;
    };
    wire_intents(el, text.upcast_ref());
    let w = el.downgrade();
    text.connect_preedit_changed(move |_, text| {
        if let Some(el) = w.upgrade() {
            preedit(&el, text);
        }
    });
    let w = el.downgrade();
    text.connect_insert_text(move |field, text, at| {
        let Some(el) = w.upgrade().filter(|el| !is_quiet(el)) else {
            return;
        };
        if inserts(&el, text) {
            return;
        }
        field.stop_signal_emission_by_name("insert-text");
        if let Some((start, text)) = with_editing(&el, |e| e.taken.take()).flatten() {
            let mut end = start;
            hush(&el, || field.insert_text(&text, &mut end));
            *at = end;
            // GTK is about to put the caret there.
            let field = field.downgrade();
            gtk::glib::idle_add_local_once(move || {
                if let Some(field) = field.upgrade() {
                    field.select_region(start, end);
                }
            });
        }
    });
    let w = el.downgrade();
    text.connect_delete_text(move |field, start, end| {
        let Some(el) = w.upgrade().filter(|el| !is_quiet(el)) else {
            return;
        };
        if !deletes(&el, start, field.chars(start, end).to_string()) {
            field.stop_signal_emission_by_name("delete-text");
        }
    });
}

/// Runs `f` without raising events for what it does to the text.
fn hush(el: &Element, f: impl FnOnce()) {
    let set = |quiet| {
        if let Some(s) = el.input_state().as_ref() {
            s.quiet.set(quiet);
        }
    };
    set(true);
    f();
    set(false);
}

fn wire(el: &Element, control: &gtk::Widget, kind: i32, area: bool) {
    let weak = el.downgrade();
    if area {
        if let Some(view) = text_view(control) {
            wire_text_view(el, &view);
        }
        return;
    }
    if let Some(entry) = control.downcast_ref::<gtk::Entry>() {
        wire_entry(el, entry);
        return;
    }
    if let Some(check) = control.downcast_ref::<gtk::CheckButton>() {
        let w = weak.clone();
        check.connect_toggled(move |check| {
            let Some(el) = w.upgrade() else { return };
            let checked = check.is_active();
            if kind == RADIO && !checked {
                return;
            }
            if let Some(s) = el.input_state().as_ref() {
                s.checked.set(checked);
            }
            emit(
                &el,
                "input",
                if checked { "on".into() } else { String::new() },
            );
            emit(
                &el,
                "change",
                if checked { "on".into() } else { String::new() },
            );
        });
        return;
    }
    if let Some(scale) = control.downcast_ref::<gtk::Scale>() {
        let w = weak.clone();
        scale.connect_value_changed(move |scale| {
            let Some(el) = w.upgrade() else { return };
            let snapped = snap(&el, scale.value());
            if snapped != scale.value() {
                // Raises this again with the value on the step.
                scale.set_value(snapped);
                return;
            }
            let v = format!("{snapped}");
            if let Some(s) = el.input_state().as_ref() {
                if *s.value.borrow() == v {
                    return;
                }
                s.value.replace(v.clone());
            }
            emit(&el, "input", v.clone());
            emit(&el, "change", v);
        });
        return;
    }
    if let Some(menu) = control.downcast_ref::<gtk::DropDown>() {
        let w = weak.clone();
        menu.connect_selected_notify(move |menu| {
            let Some(el) = w.upgrade() else { return };
            let value = {
                let guard = el.input_state();
                let Some(s) = guard.as_ref() else { return };
                if s.quiet.get() {
                    return;
                }
                let index = index_of(&s.choices.borrow(), menu.selected());
                if index < 0 || s.selected.replace(index) == index {
                    return;
                }
                let label = s.choices.borrow()[menu.selected() as usize].label.clone();
                label
            };
            emit(&el, "input", value.clone());
            emit(&el, "change", value);
        });
        return;
    }
    if let Some(button) = control.downcast_ref::<gtk::ColorButton>() {
        let w = weak.clone();
        button.connect_color_set(move |button| {
            let Some(el) = w.upgrade() else { return };
            let c = button.rgba();
            let v = format!(
                "#{:02x}{:02x}{:02x}",
                (c.red() * 255.0) as u8,
                (c.green() * 255.0) as u8,
                (c.blue() * 255.0) as u8
            );
            if let Some(s) = el.input_state().as_ref() {
                s.value.replace(v.clone());
            }
            emit(&el, "input", v.clone());
            emit(&el, "change", v);
        });
        return;
    }
    if let Some(button) = control.downcast_ref::<gtk::Button>() {
        let w = weak.clone();
        button.connect_clicked(move |button| {
            let Some(el) = w.upgrade() else { return };
            if kind == FILE {
                open_file_chooser(&el, button.upcast_ref());
            } else {
                events::dispatch(
                    &el,
                    EventInit {
                        kind: "click".into(),
                        bubbles: true,
                        cancelable: true,
                        ..Default::default()
                    },
                );
            }
        });
    }
}

/// A range value inside the limits and on a step.
fn snap(el: &Element, value: f64) -> f64 {
    let (min, max, step) = el
        .input_state()
        .as_ref()
        .map_or((0.0, 100.0, 1.0), |s| s.bounds.get());
    let max = max.max(min);
    let value = value.clamp(min, max);
    if step <= 0.0 {
        return value;
    }
    let mut steps = ((value - min) / step).round();
    if min + steps * step > max + step * 1e-9 {
        steps -= 1.0;
    }
    // Steps such as 0.1 add up with an error in the last digits.
    ((min + steps * step) * 1e10).round() / 1e10
}

/// Raises `change` when the text differs from what the last one reported.
pub fn commit(el: &Element) {
    let value = {
        let guard = el.input_state();
        let Some(s) = guard.as_ref() else { return };
        if !s.area && !is_text(s.kind.get()) {
            return;
        }
        let value = s.value();
        if *s.committed.borrow() == value {
            return;
        }
        s.committed.replace(value.clone());
        value
    };
    emit(el, "change", value);
}

fn is_text(kind: i32) -> bool {
    !matches!(
        kind,
        BUTTON | CHECKBOX | RADIO | RANGE | COLOR | FILE | SUBMIT | RESET | HIDDEN | SELECT
    )
}

fn menu_line(choice: &Choice) -> gtk::Label {
    let label = gtk::Label::new(Some(&choice.label));
    label.set_xalign(0.0);
    label.set_sensitive(!choice.disabled && !choice.title);
    if choice.title {
        let bold = gtk::pango::AttrList::new();
        bold.insert(gtk::pango::AttrInt::new_weight(gtk::pango::Weight::Bold));
        label.set_attributes(Some(&bold));
    }
    if choice.grouped {
        label.set_margin_start(12);
    }
    label
}

fn fill_menu(el: &Element) {
    let (menu, choices) = {
        let guard = el.input_state();
        let Some(s) = guard.as_ref() else { return };
        let Some(menu) = s
            .control
            .borrow()
            .clone()
            .and_then(|c| c.downcast::<gtk::DropDown>().ok())
        else {
            return;
        };
        s.quiet.set(true);
        let choices = s.choices.borrow().clone();
        (menu, choices)
    };
    let model = gtk::StringList::new(&[]);
    choices.iter().for_each(|c| model.append(&c.label));
    let shown = gtk::SignalListItemFactory::new();
    shown.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        let text = item.item().and_downcast::<gtk::StringObject>();
        let label = gtk::Label::new(text.map(|t| t.string()).as_deref());
        label.set_xalign(0.0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        item.set_child(Some(&label));
    });
    let lines = gtk::SignalListItemFactory::new();
    lines.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        let Some(choice) = choices.get(item.position() as usize) else { return };
        let takes = !choice.disabled && !choice.title;
        item.set_activatable(takes);
        item.set_selectable(takes);
        item.set_child(Some(&menu_line(choice)));
    });
    menu.set_factory(Some(&shown));
    menu.set_list_factory(Some(&lines));
    menu.set_model(Some(&model));
    if let Some(s) = el.input_state().as_ref() {
        s.quiet.set(false);
    }
}

pub fn set_options(el: &Element, text: &str) {
    if let Some(s) = el.input_state().as_ref() {
        s.choices.replace(parse_choices(text));
    }
    fill_menu(el);
    apply_value(el);
    el.invalidate_layout();
}

pub fn set_selected(el: &Element, index: i32) {
    if let Some(s) = el.input_state().as_ref() {
        s.selected.set(index);
    }
    apply_value(el);
}

/// `min`, `max` and `step` as written; empty or invalid ones take HTML's defaults.
pub fn set_bounds(el: &Element, min: &str, max: &str, step: &str) {
    let number = |v: &str| v.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    let min = number(min).unwrap_or(0.0);
    let max = number(max).unwrap_or(100.0);
    let step = match number(step) {
        Some(step) if step > 0.0 => step,
        _ if step.trim().eq_ignore_ascii_case("any") => 0.0,
        _ => 1.0,
    };
    if let Some(s) = el.input_state().as_ref() {
        s.bounds.set((min, max, step));
    }
    apply_value(el);
}

pub fn set_read_only(el: &Element, value: bool) {
    if let Some(s) = el.input_state().as_ref() {
        s.read_only.set(value);
    }
    apply_value(el);
}

/// Does what a click on the control does: toggles it, or opens its picker or menu.
pub fn activate(el: &Element) {
    let control = el
        .input_state()
        .as_ref()
        .and_then(|s| s.control.borrow().clone());
    let Some(control) = control else { return };
    if let Some(check) = control.downcast_ref::<gtk::CheckButton>() {
        if kind(el) == CHECKBOX || !check.is_active() {
            check.set_active(!check.is_active());
        }
    } else if let Some(menu) = control.downcast_ref::<gtk::DropDown>() {
        menu.emit_by_name::<()>("activate", &[]);
    } else if let Some(button) = control.downcast_ref::<gtk::Button>() {
        button.emit_clicked();
    } else if let Some(button) = control
        .first_child()
        .and_then(|c| c.downcast::<gtk::Button>().ok())
    {
        button.emit_clicked();
    }
}

fn open_file_chooser(el: &Element, anchor: &gtk::Widget) {
    let window = anchor.root().and_then(|r| r.downcast::<gtk::Window>().ok());
    let chooser = gtk::FileChooserNative::new(
        None,
        window.as_ref(),
        gtk::FileChooserAction::Open,
        None,
        None,
    );
    let multiple = el.input_state().as_ref().is_some_and(|s| s.multiple.get());
    chooser.set_select_multiple(multiple);
    let weak = el.downgrade();
    chooser.connect_response(move |chooser, response| {
        let Some(el) = weak.upgrade() else { return };
        if response == gtk::ResponseType::Accept {
            let files = chooser.files();
            let mut paths = Vec::new();
            for i in 0..files.n_items() {
                if let Some(path) = files
                    .item(i)
                    .and_then(|f| f.downcast::<gtk::gio::File>().ok())
                    .and_then(|f| f.path())
                {
                    paths.push(path.to_string_lossy().to_string());
                }
            }
            let value = paths.first().cloned().unwrap_or_default();
            if let Some(s) = el.input_state().as_ref() {
                s.value.replace(value.clone());
            }
            events::dispatch(
                &el,
                EventInit {
                    kind: "input".into(),
                    data: value.clone(),
                    files: paths.clone(),
                    bubbles: true,
                    ..Default::default()
                },
            );
            events::dispatch(
                &el,
                EventInit {
                    kind: "change".into(),
                    data: value,
                    files: paths,
                    bubbles: true,
                    ..Default::default()
                },
            );
        }
        chooser.destroy();
    });
    chooser.show();
}

/// Writes the state into the control without raising input events.
fn apply_value(el: &Element) {
    let snapshot = el.input_state().as_ref().and_then(|s| {
        let control = s.control.borrow().clone()?;
        s.quiet.set(true);
        Some((
            control,
            s.value.borrow().clone(),
            s.placeholder.borrow().clone(),
            s.max_length.get(),
            s.checked.get(),
            s.kind.get(),
            s.read_only.get(),
        ))
    });
    let Some((control, value, placeholder, max_length, checked, kind, read_only)) = snapshot
    else {
        return;
    };
    if let Some(view) = text_view(&control) {
        let buffer = view.buffer();
        if buffer.text(&buffer.start_iter(), &buffer.end_iter(), false) != value {
            buffer.set_text(&value);
            buffer.place_cursor(&buffer.end_iter());
        }
        view.set_editable(!read_only);
    } else if let Some(entry) = control.downcast_ref::<gtk::Entry>() {
        if entry.text() != value {
            entry.set_text(&value);
            let end = value.chars().count() as i32;
            if el.focus_child().is_some() {
                entry.set_position(end);
            } else {
                with_editing(el, |e| e.selection.set(Some((end, end))));
            }
        }
        entry.set_placeholder_text(Some(&placeholder));
        entry.set_max_length(max_length.max(0));
        entry.set_editable(!read_only);
    } else if let Some(check) = control.downcast_ref::<gtk::CheckButton>() {
        check.set_active(checked);
    } else if let Some(scale) = control.downcast_ref::<gtk::Scale>() {
        let (min, max, step) = el
            .input_state()
            .as_ref()
            .map_or((0.0, 100.0, 1.0), |s| s.bounds.get());
        // A value that isn't a number is the midpoint, as on the web.
        let number = value.trim().parse::<f64>().ok().filter(|v| v.is_finite());
        let value = snap(el, number.unwrap_or(min + (max - min) / 2.0));
        scale.set_range(min, max.max(min));
        let small = if step > 0.0 { step } else { (max - min) / 100.0 };
        scale.set_increments(small, small.max((max - min) / 10.0));
        scale.set_round_digits(-1);
        scale.set_value(value);
        if let Some(s) = el.input_state().as_ref() {
            s.value.replace(format!("{value}"));
        }
    } else if let Some(menu) = control.downcast_ref::<gtk::DropDown>() {
        let line = el
            .input_state()
            .as_ref()
            .and_then(|s| line_of(&s.choices.borrow(), s.selected.get()));
        menu.set_selected(line.map_or(gtk::INVALID_LIST_POSITION, |line| line as u32));
    } else if let Some(button) = control.downcast_ref::<gtk::ColorButton>() {
        if let Ok(c) = gdk::RGBA::parse(&value) {
            button.set_rgba(&c);
        }
    } else if let Some(button) = control.downcast_ref::<gtk::Button>() {
        let label = if !value.is_empty() {
            value
        } else {
            match kind {
                SUBMIT => "Submit".into(),
                RESET => "Reset".into(),
                FILE => "Choose File".into(),
                _ => String::new(),
            }
        };
        button.set_label(&label);
    }
    if let Some(s) = el.input_state().as_ref() {
        s.quiet.set(false);
    }
}

pub fn set_kind(el: &Element, kind: i32) {
    let changed = el
        .input_state()
        .as_ref()
        .is_some_and(|s| s.kind.replace(kind) != kind);
    if changed {
        rebuild_control(el);
    }
}

pub fn kind(el: &Element) -> i32 {
    el.input_state().as_ref().map_or(0, |s| s.kind.get())
}

pub fn set_value(el: &Element, value: &str) {
    if let Some(s) = el.input_state().as_ref() {
        s.value.replace(value.to_string());
        s.committed.replace(value.to_string());
    }
    apply_value(el);
}

pub fn value(el: &Element) -> String {
    el.input_state()
        .as_ref()
        .map(|s| s.value())
        .unwrap_or_default()
}

pub fn set_placeholder(el: &Element, value: &str) {
    if let Some(s) = el.input_state().as_ref() {
        s.placeholder.replace(value.to_string());
    }
    apply_value(el);
    el.invalidate_layout();
    el.queue_draw();
}

/// A `GtkTextView` has no placeholder of its own.
pub fn snapshot_placeholder(el: &Element, s: &gtk::Snapshot, g: &crate::paint::BoxGeometry) {
    let state = el.input_state();
    let Some(state) = state.as_ref() else { return };
    let text = state.placeholder.borrow();
    if text.is_empty() || !state.value.borrow().is_empty() {
        return;
    }
    crate::text::snapshot_hint(el, s, g.content_box().bounds(), &text, state.placeholder_color.get());
}

pub fn placeholder(el: &Element) -> String {
    el.input_state()
        .as_ref()
        .map(|s| s.placeholder.borrow().clone())
        .unwrap_or_default()
}

pub fn set_checked(el: &Element, value: bool) {
    if let Some(s) = el.input_state().as_ref() {
        s.checked.set(value);
    }
    apply_value(el);
}

pub fn set_appearance_none(el: &Element, value: bool) {
    if let Some(s) = el.input_state().as_ref() {
        s.appearance_none.set(value);
        s.style_changed(el);
    }
    el.queue_draw();
}

pub fn text_shadow_changed(el: &Element) {
    if let Some(s) = el.input_state().as_ref() {
        s.style_changed(el);
    }
}

pub fn set_placeholder_color(el: &Element, argb: Option<u32>) {
    if let Some(s) = el.input_state().as_ref() {
        s.placeholder_color.set(argb);
        s.style_changed(el);
    }
}

pub fn set_font_family(el: &Element, family: &str) {
    if let Some(s) = el.input_state().as_ref() {
        s.font_family.replace(family.to_string());
        s.style_changed(el);
    }
    el.invalidate_layout();
}

pub fn set_int(el: &Element, which: &str, value: i32) {
    if let Some(s) = el.input_state().as_ref() {
        match which {
            "rows" => s.rows.set(value.max(1)),
            "cols" => s.cols.set(value.max(1)),
            _ => s.max_length.set(value),
        }
    }
    apply_value(el);
    el.invalidate_layout();
}

pub fn allocate(el: &Element, _width: f32, _height: f32) {
    let control = el
        .input_state()
        .as_ref()
        .and_then(|s| s.control.borrow().clone());
    let Some(control) = control else { return };
    let content = el.content_box();
    let (_, nat_h, ..) = control.measure(gtk::Orientation::Vertical, content.width() as i32);
    let area = el.input_state().as_ref().is_some_and(|s| s.area);
    // single-line controls center in their box
    let h = if area {
        content.height()
    } else {
        (nat_h as f32).min(content.height().max(nat_h as f32))
    };
    let y = if area {
        content.y()
    } else {
        content.y() + ((content.height() - h) / 2.0).max(0.0)
    };
    crate::element::allocate_widget(&control, content.x(), y, content.width(), h, None);
}

/// Where the text sits in a content box `height` tall, which centers it. Controls without text
/// have no baseline and sit on their bottom edge.
fn text_baseline(kind: i32, control: &gtk::Widget, height: f32) -> Option<f32> {
    if matches!(kind, CHECKBOX | RADIO | RANGE | COLOR) {
        return None;
    }
    let layout = control.create_pango_layout(Some("0"));
    let (_, text) = layout.pixel_size();
    let baseline = layout.baseline() as f32 / gtk::pango::SCALE as f32;
    Some((height - text as f32) / 2.0 + baseline)
}

extern "C" fn measure(data: *const std::ffi::c_void, kw: f32, kh: f32, aw: f32, _ah: f32) -> i64 {
    let widget: gtk::Widget = unsafe { from_glib_none(data as *mut gtk::ffi::GtkWidget) };
    let Ok(el) = widget.downcast::<Element>() else {
        return engine::pack(0.0, 0.0);
    };
    let guard = el.input_state();
    let Some(s) = guard.as_ref() else {
        return engine::pack(0.0, 0.0);
    };
    let Some(control) = s.control.borrow().clone() else {
        return engine::pack(0.0, 0.0);
    };
    if aw == crate::text::BASELINE_QUERY {
        let baseline = if s.area { None } else { text_baseline(s.kind.get(), &control, kh) };
        return engine::pack(baseline.unwrap_or(f32::NAN), crate::text::BASELINE_QUERY);
    }
    let style = resolve_style(&el);
    let (_, nat_w, ..) = control.measure(gtk::Orientation::Horizontal, -1);
    let char_w = style.size * 0.5;
    let line = control.create_pango_layout(Some("0"));
    line.set_font_description(Some(&crate::text::font_desc(&style)));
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
                    let indent = if choice.grouped { 12 } else { 0 };
                    widest.max(line.pixel_size().0 + indent)
                });
                let arrow = if s.appearance_none.get() { 0.0 } else { 24.0 };
                (widest as f32 + arrow, line_h)
            }
            BUTTON | SUBMIT | RESET | FILE => {
                let (_, nat_h, ..) = control.measure(gtk::Orientation::Vertical, -1);
                (nat_w as f32, nat_h as f32)
            }
            _ => (20.0 * char_w, line_h),
        }
    };
    engine::pack(
        if kw.is_nan() { w } else { kw },
        if kh.is_nan() { h } else { kh },
    )
}

/// The text control and what it holds.
fn field(el: &Element) -> Option<(gtk::Widget, String)> {
    let guard = el.input_state();
    let s = guard.as_ref()?;
    let control = s.control.borrow().clone()?;
    (s.area || is_text(s.kind.get())).then(|| (control, s.value.borrow().clone()))
}

/// GTK counts characters, the DOM UTF-16 units.
fn to_units(text: &str, chars: i32) -> i32 {
    text.chars()
        .take(chars.max(0) as usize)
        .map(|c| c.len_utf16() as i32)
        .sum()
}

fn to_chars(text: &str, units: i32) -> i32 {
    let mut left = units;
    text.chars()
        .take_while(|c| {
            left -= c.len_utf16() as i32;
            left >= 0
        })
        .count() as i32
}

fn selected_chars(el: &Element, control: &gtk::Widget) -> (i32, i32) {
    if let Some(view) = text_view(control) {
        let buffer = view.buffer();
        return buffer.selection_bounds().map_or_else(
            || (buffer.cursor_position(), buffer.cursor_position()),
            |(start, end)| (start.offset(), end.offset()),
        );
    }
    let Some(entry) = control.downcast_ref::<gtk::Entry>() else {
        return (0, 0);
    };
    with_editing(el, |e| e.selection.get())
        .flatten()
        .or_else(|| entry.selection_bounds())
        .unwrap_or_else(|| (entry.position(), entry.position()))
}

fn selected_text(el: &Element) -> String {
    let Some((control, text)) = field(el) else {
        return String::new();
    };
    let (start, end) = selected_chars(el, &control);
    text.chars()
        .skip(start as usize)
        .take((end - start) as usize)
        .collect()
}

/// Where the selection starts and ends, in UTF-16 units.
pub fn selection(el: &Element) -> (i32, i32) {
    let Some((control, text)) = field(el) else {
        return (0, 0);
    };
    let (start, end) = selected_chars(el, &control);
    (to_units(&text, start), to_units(&text, end))
}

pub fn select(el: &Element, start: i32, end: i32) {
    let Some((control, text)) = field(el) else {
        return;
    };
    let (start, end) = (to_chars(&text, start), to_chars(&text, end));
    if let Some(view) = text_view(&control) {
        let buffer = view.buffer();
        buffer.select_range(&buffer.iter_at_offset(end), &buffer.iter_at_offset(start));
    } else if let Some(entry) = control.downcast_ref::<gtk::Entry>() {
        let focused = el.focus_child().is_some();
        with_editing(el, |e| e.selection.set((!focused).then_some((start, end))));
        if focused {
            entry.select_region(start, end);
        }
    }
}

/// GTK drops an entry's selection when another widget selects something.
pub fn blurred(el: &Element) {
    end_composition(el);
    let Some((control, _)) = field(el) else {
        return;
    };
    if control.is::<gtk::Entry>() {
        let range = selected_chars(el, &control);
        with_editing(el, |e| e.selection.set(Some(range)));
    }
}

/// The user put the caret somewhere by focusing the field.
pub fn focused(el: &Element) {
    with_editing(el, |e| e.selection.set(None));
}

/// Focuses the field from code, which keeps its selection. GTK selects everything by itself.
pub fn focus(el: &Element) {
    let Some(control) = el
        .input_state()
        .as_ref()
        .and_then(|s| s.control.borrow().clone())
    else {
        return;
    };
    let Some(entry) = control.downcast_ref::<gtk::Entry>() else {
        text_view(&control)
            .map_or(control, |view| view.upcast())
            .grab_focus();
        return;
    };
    if el.focus_child().is_some() {
        return;
    }
    let (start, end) = selected_chars(el, &control);
    entry.grab_focus_without_selecting();
    entry.select_region(start, end);
}
