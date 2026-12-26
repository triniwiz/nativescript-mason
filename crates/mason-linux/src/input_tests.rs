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
