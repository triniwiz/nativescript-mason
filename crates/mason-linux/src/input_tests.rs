use crate::aria_tests::{child, show};
use crate::content::flush;
use crate::element::{Element, Kind};
use crate::events;
use crate::focus;
use crate::gtk_test::on_gtk;
use crate::input;
use crate::text::text_color;
use mason_core::style::StyleKeys;
use gtk::glib::translate::*;
use gtk::prelude::*;
use std::cell::RefCell;

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record(_: i32, event: *mut gtk::glib::gobject_ffi::GObject) {
    let event: gtk::glib::Object = unsafe { from_glib_none(event) };
    let event = event.downcast::<events::Event>().unwrap();
    LOG.with(|l| l.borrow_mut().push(event.init().kind.clone()));
}

fn log() -> Vec<String> {
    LOG.with(|l| l.take())
}

fn control(el: &Element) -> gtk::Widget {
    let guard = el.input_state();
    let control = guard.as_ref().unwrap().control.borrow().clone();
    control.unwrap()
}

fn select(options: &str) -> Element {
    let el = Element::new(Kind::Input);
    input::set_kind(&el, input::SELECT);
    input::set_options(&el, options);
    el
}

const FRUIT: &str = "\u{1f}Apple\u{1e}g\u{1f}Citrus\u{1e}i\u{1f}Lemon\u{1e}id\u{1f}Lime\u{1e}\u{1f}Pear";

fn listen(el: &Element, kinds: &[&str]) {
    events::set_dispatcher(Some(record));
    for kind in kinds {
        events::add_listener(el, kind);
    }
}

#[test]
fn a_select_counts_options_without_group_titles() {
    on_gtk(|| {
        let el = select(FRUIT);
        let menu = control(&el).downcast::<gtk::DropDown>().unwrap();
        assert_eq!(menu.selected(), gtk::INVALID_LIST_POSITION);
        input::set_selected(&el, 1);
        assert_eq!(menu.selected(), 2);
        input::set_selected(&el, 3);
        assert_eq!(menu.selected(), 4);
        listen(&el, &["input", "change"]);
        log();
        menu.set_selected(0);
        assert_eq!(log(), ["input", "change"]);
        assert_eq!(el.input_state().as_ref().unwrap().selected.get(), 0);
        // from code: no events
        input::set_selected(&el, -1);
        assert_eq!(menu.selected(), gtk::INVALID_LIST_POSITION);
        assert!(log().is_empty());
    });
}

#[test]
fn a_select_is_as_wide_as_its_widest_option() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let narrow = child(Kind::Input, &root);
        let wide = child(Kind::Input, &root);
        for (el, options) in [(&narrow, "\u{1f}A"), (&wide, "\u{1f}A\u{1e}\u{1f}A much longer option")] {
            input::set_kind(el, input::SELECT);
            input::set_options(el, options);
            input::set_selected(el, 0);
        }
        flush();
        let window = show(&root);
        assert!(wide.width() > narrow.width() + 60, "{} {}", wide.width(), narrow.width());
        assert!(narrow.width() > 24);
        window.destroy();
    });
}

#[test]
fn a_range_keeps_to_its_limits_and_steps() {
    on_gtk(|| {
        let el = Element::new(Kind::Input);
        input::set_kind(&el, input::RANGE);
        assert_eq!(input::value(&el), "50");
        input::set_bounds(&el, "10", "20", "4");
        input::set_value(&el, "15.5");
        assert_eq!(input::value(&el), "14");
        input::set_value(&el, "99");
        assert_eq!(input::value(&el), "18");
        input::set_bounds(&el, "0", "1", "0.1");
        input::set_value(&el, "0.3");
        assert_eq!(input::value(&el), "0.3");
        input::set_bounds(&el, "0", "1", "any");
        input::set_value(&el, "0.123");
        assert_eq!(input::value(&el), "0.123");
        input::set_value(&el, "nope");
        assert_eq!(input::value(&el), "0.5");

        listen(&el, &["input", "change"]);
        log();
        let scale = control(&el).downcast::<gtk::Scale>().unwrap();
        input::set_bounds(&el, "", "", "5");
        input::set_value(&el, "0");
        assert!(log().is_empty());
        scale.set_value(12.0);
        assert_eq!(input::value(&el), "10");
        assert_eq!(log(), ["input", "change"]);
    });
}

#[test]
fn a_range_follows_the_writing_mode_and_direction() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let el = child(Kind::Input, &root);
        input::set_kind(&el, input::RANGE);
        let window = show(&root);
        let scale = control(&el).downcast::<gtk::Scale>().unwrap();
        let shown = |direction: u8, writing_mode: u8| {
            let style = crate::engine::style_mut(&el.node());
            style[StyleKeys::DIRECTION as usize] = direction;
            style[StyleKeys::WRITING_MODE_STATE as usize] = 1;
            style[StyleKeys::WRITING_MODE as usize] = writing_mode;
            el.style_synced(u128::MAX);
            crate::positioning_tests::spin();
            (scale.orientation(), scale.is_inverted())
        };
        assert_eq!(shown(2, 0), (gtk::Orientation::Horizontal, true));
        assert_eq!(shown(2, 1), (gtk::Orientation::Vertical, true));
        assert_eq!(shown(1, 1), (gtk::Orientation::Vertical, false));
        window.destroy();
    });
}

#[test]
fn a_text_field_reports_change_when_it_is_left() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let field = child(Kind::Input, &root);
        let area = child(Kind::TextArea, &root);
        focus::attach(&root);
        let window = show(&root);
        listen(&field, &["input", "change", "blur"]);
        listen(&area, &["input", "change", "blur"]);
        focus::focus(&field);
        log();
        focus::focus(&area);
        assert_eq!(log(), ["blur"]);
        focus::focus(&field);
        log();
        let entry = control(&field).downcast::<gtk::Entry>().unwrap();
        entry.insert_text("hi", &mut 0);
        focus::focus(&area);
        assert_eq!(log(), ["input", "change", "blur"]);
        // Enter reports it, and leaving after that does not again
        focus::focus(&field);
        entry.insert_text("a", &mut 0);
        log();
        entry.emit_activate();
        entry.emit_activate();
        focus::focus(&area);
        assert_eq!(log(), ["change", "blur"]);
        window.destroy();
    });
}

#[test]
fn a_read_only_field_takes_no_typing() {
    on_gtk(|| {
        let el = Element::new(Kind::Input);
        input::set_read_only(&el, true);
        let entry = control(&el).downcast::<gtk::Entry>().unwrap();
        assert!(!entry.is_editable());
        input::set_value(&el, "from code");
        assert_eq!(entry.text(), "from code");
        input::set_read_only(&el, false);
        assert!(entry.is_editable());
    });
}

#[test]
fn activating_toggles_a_check_box_and_only_checks_a_radio() {
    on_gtk(|| {
        for (kind, after) in [(input::CHECKBOX, false), (input::RADIO, true)] {
            let el = Element::new(Kind::Input);
            input::set_kind(&el, kind);
            listen(&el, &["change"]);
            log();
            input::activate(&el);
            assert!(el.input_state().as_ref().unwrap().checked.get());
            assert_eq!(log(), ["change"]);
            input::activate(&el);
            assert_eq!(el.input_state().as_ref().unwrap().checked.get(), after);
        }
    });
}

#[test]
fn controls_fade_and_buttons_keep_their_own_color() {
    fn paint(el: &Element, state: u8, argb: u32) {
        let style = crate::engine::style_mut(&el.node());
        style[StyleKeys::FONT_COLOR_STATE as usize] = state;
        let at = StyleKeys::FONT_COLOR as usize;
        style[at..at + 4].copy_from_slice(&argb.to_le_bytes());
    }
    on_gtk(|| {
        let root = Element::new(Kind::View);
        paint(&root, 1, 0xffff_ffff);
        let button = child(Kind::Button, &root);
        let label = child(Kind::Text, &button);
        let submit = child(Kind::Input, &root);
        input::set_kind(&submit, input::SUBMIT);
        let field = child(Kind::Input, &root);
        paint(&submit, 2, 0xffff_ffff);
        let window = show(&root);
        assert_eq!([&button, &label, &submit, &field].map(text_color), [0xff00_0000, 0xff00_0000, 0xff00_0000, 0xffff_ffff]);
        paint(&field, 2, 0xff11_2233);
        button.set_sensitive(false);
        field.set_sensitive(false);
        assert_eq!([&button, &label, &field].map(text_color), [0x6600_0000, 0x6600_0000, 0x6611_2233]);
        paint(&button, 1, 0xff00_ff00);
        assert_eq!([&button, &label].map(text_color), [0xff00_ff00; 2]);
        window.destroy();
    });
}

#[test]
fn a_press_on_the_padding_reaches_the_control() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let field = child(Kind::Input, &root);
        let widget: *mut gtk::ffi::GtkWidget = field.upcast_ref::<gtk::Widget>().to_glib_none().0;
        assert!(crate::css_ffi_tests::apply_style(widget, false, mason_core::css::style_write_keys::property::PADDING, "20px"));
        let window = show(&root);
        assert!(input::on_padding(&field, 3.0, 3.0));
        assert!(!input::on_padding(&field, 30.0, 25.0));
        input::press_padding(&field);
        assert!(RootExt::focus(&window).is_some_and(|w| w.is_ancestor(&field)));
        field.set_sensitive(false);
        assert!(!input::on_padding(&field, 3.0, 3.0));
        window.destroy();
    });
}

thread_local! {
    static EDITS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static REFUSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

extern "C" fn record_edit(_: i32, event: *mut gtk::glib::gobject_ffi::GObject) {
    let event: gtk::glib::Object = unsafe { from_glib_none(event) };
    let event = event.downcast::<events::Event>().unwrap();
    let init = event.init();
    let composing = if init.composing { " composing" } else { "" };
    EDITS.with(|l| {
        l.borrow_mut().push(format!(
            "{} {} [{}]{composing}",
            init.kind, init.input_type, init.data
        ))
    });
    drop(init);
    if REFUSE.get() {
        event.prevent_default();
    }
}

fn edits() -> Vec<String> {
    EDITS.with(|l| l.take())
}

/// An `<input>` and a `<textarea>` on screen with their text widget.
fn fields(test: impl Fn(&Element, &gtk::Widget)) {
    for kind in [Kind::Input, Kind::TextArea] {
        REFUSE.set(false);
        let root = Element::new(Kind::View);
        let el = child(kind, &root);
        flush();
        let window = show(&root);
        events::set_dispatcher(Some(record_edit));
        for kind in [
            "beforeinput",
            "input",
            "compositionstart",
            "compositionupdate",
            "compositionend",
        ] {
            events::add_listener(&el, kind);
        }
        let control = control(&el);
        let widget = match control.downcast_ref::<gtk::Entry>() {
            Some(entry) => entry
                .delegate()
                .unwrap()
                .upcast::<gtk::glib::Object>()
                .downcast::<gtk::Widget>()
                .unwrap(),
            None => control
                .downcast::<gtk::ScrolledWindow>()
                .unwrap()
                .child()
                .unwrap(),
        };
        input::focus(&el);
        flush();
        edits();
        test(&el, &widget);
        window.destroy();
    }
}

/// Lets idle callbacks run.
fn idle() {
    let context = gtk::glib::MainContext::default();
    let until = std::time::Instant::now() + std::time::Duration::from_millis(50);
    while std::time::Instant::now() < until {
        context.iteration(false);
    }
}

/// Types through the widget's input method, as the keyboard does.
fn type_text(widget: &gtk::Widget, text: &str) {
    let controllers = widget.observe_controllers();
    let keys = (0..controllers.n_items())
        .filter_map(|i| {
            controllers
                .item(i)?
                .downcast::<gtk::EventControllerKey>()
                .ok()
        })
        .find_map(|keys| keys.im_context())
        .expect("an input method");
    keys.emit_by_name::<()>("commit", &[&text]);
}

#[test]
fn edits_report_what_was_inserted() {
    on_gtk(|| {
        fields(|el, widget| {
            type_text(widget, "a");
            type_text(widget, "b");
            assert_eq!(
                edits(),
                [
                    "beforeinput insertText [a]",
                    "input insertText [a]",
                    "beforeinput insertText [b]",
                    "input insertText [b]"
                ]
            );
            widget.emit_by_name::<()>("backspace", &[]);
            assert_eq!(input::value(el), "a");
            assert_eq!(
                edits(),
                [
                    "beforeinput deleteContentBackward []",
                    "input deleteContentBackward []"
                ]
            );
            input::set_value(el, "from code");
            assert!(edits().is_empty());
            assert_eq!(input::selection(el), (9, 9));

            REFUSE.set(true);
            type_text(widget, "c");
            widget.emit_by_name::<()>("backspace", &[]);
            assert_eq!(input::value(el), "from code");
            assert_eq!(
                edits(),
                [
                    "beforeinput insertText [c]",
                    "beforeinput deleteContentBackward []"
                ]
            );
        });
    });
}

#[test]
fn a_refused_edit_keeps_the_selected_text() {
    on_gtk(|| {
        fields(|el, widget| {
            input::set_value(el, "one two");
            input::select(el, 0, 3);
            REFUSE.set(true);
            type_text(widget, "x");
            idle();
            assert_eq!(input::value(el), "one two");
            assert_eq!(input::selection(el), (0, 3));
            assert_eq!(edits(), ["beforeinput insertText [x]"]);
            REFUSE.set(false);
            type_text(widget, "x");
            idle();
            assert_eq!(input::value(el), "x two");
            assert_eq!(
                edits(),
                ["beforeinput insertText [x]", "input insertText [x]"]
            );
        });
    });
}

#[test]
fn enter_in_a_textarea_is_a_line_break() {
    on_gtk(|| {
        fields(|el, widget| {
            if widget.is::<gtk::TextView>() {
                type_text(widget, "\n");
                assert_eq!(input::value(el), "\n");
                assert_eq!(
                    edits(),
                    ["beforeinput insertLineBreak []", "input insertLineBreak []"]
                );
            }
        });
    });
}

#[test]
fn composition_events_follow_the_input_method() {
    on_gtk(|| {
        fields(|el, widget| {
            let preedit = |text: &str| widget.emit_by_name::<()>("preedit-changed", &[&text]);
            preedit("n");
            preedit("に");
            assert_eq!(
                edits(),
                [
                    "compositionstart  [] composing",
                    "compositionupdate  [n] composing",
                    "compositionupdate  [に] composing"
                ]
            );
            // Committed after the preedit is cleared, or before.
            preedit("");
            type_text(widget, "二");
            let committed = |text: &str| {
                [
                    format!("beforeinput insertCompositionText [{text}] composing"),
                    format!("input insertCompositionText [{text}] composing"),
                    format!("compositionend  [{text}] composing"),
                ]
            };
            assert_eq!(edits(), committed("二"));
            idle();
            assert!(edits().is_empty());
            preedit("x");
            edits();
            type_text(widget, "y");
            preedit("");
            idle();
            assert_eq!(edits(), committed("y"));
            assert_eq!(input::value(el), "二y");
            // Given up
            preedit("z");
            edits();
            preedit("");
            idle();
            assert_eq!(edits(), ["compositionend  [] composing"]);
            type_text(widget, "a");
            assert_eq!(
                edits(),
                ["beforeinput insertText [a]", "input insertText [a]"]
            );
        });
    });
}

#[test]
fn the_selection_counts_utf16_units_and_outlives_the_focus() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let (first, area) = (child(Kind::Input, &root), child(Kind::TextArea, &root));
        flush();
        let window = show(&root);
        for el in [&first, &area] {
            input::set_value(el, "h👍llo");
            assert_eq!(input::selection(el), (6, 6));
            assert!(focus::focus(el));
            assert_eq!(input::selection(el), (6, 6));
            input::select(el, 1, 3);
            assert_eq!(input::selection(el), (1, 3));
            input::select(el, 0, 6);
            assert_eq!(input::selection(el), (0, 6));
        }
        assert_eq!(input::selection(&first), (0, 6));
        assert!(focus::focus(&first));
        assert_eq!(input::selection(&first), (0, 6));
        window.destroy();
    });
}
