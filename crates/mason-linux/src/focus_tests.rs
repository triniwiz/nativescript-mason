use crate::content::{flush, insert};
use crate::element::{Element, Kind};
use crate::events::{self, Event};
use crate::focus;
use crate::gtk_test::on_gtk;
use crate::textnode::TextNode;
use gtk::prelude::*;
use gtk::{gdk, glib};
use mason_core::style::StyleKeys;
use std::cell::{Cell, RefCell};

const ENTER: (gdk::Key, u32) = (gdk::Key::Return, 36);
const SPACE: (gdk::Key, u32) = (gdk::Key::space, 65);
const TAB: (gdk::Key, u32) = (gdk::Key::Tab, 23);

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CANCEL: Cell<&'static str> = const { Cell::new("") };
}

extern "C" fn record(_id: i32, event: *mut glib::gobject_ffi::GObject) {
    let event: glib::Object = unsafe { glib::translate::from_glib_none(event) };
    let event: Event = event.downcast().unwrap();
    let (kind, key, related) = {
        let init = event.init();
        let related = init.related.upgrade().map(|r| r.widget_name().to_string());
        (init.kind.clone(), init.key.clone(), related)
    };
    if CANCEL.with(|c| c.get()) == kind {
        event.prevent_default();
    }
    let current = event.current_target().unwrap().widget_name();
    let detail = related.unwrap_or(key);
    LOG.with(|l| l.borrow_mut().push(format!("{kind} {current} {detail}").trim_end().to_string()));
}

fn log() -> Vec<String> {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

fn named(kind: Kind, name: &str, parent: &Element) -> Element {
    let el = Element::new(kind);
    el.set_widget_name(name);
    insert(parent, el.upcast_ref(), -1);
    el
}

fn listen(el: &Element, kinds: &[&str]) {
    for kind in kinds {
        events::add_listener(el, kind);
    }
}

fn window(build: impl FnOnce(&Element)) -> (gtk::Window, Element) {
    events::set_dispatcher(Some(record));
    CANCEL.with(|c| c.set(""));
    let root = Element::new(Kind::View);
    root.set_widget_name("root");
    build(&root);
    flush();
    let window = gtk::Window::new();
    window.set_default_size(300, 300);
    window.set_child(Some(&root));
    window.present();
    let context = glib::MainContext::default();
    let start = std::time::Instant::now();
    while root.width() == 0 {
        assert!(start.elapsed().as_secs() < 2, "the window was never laid out");
        context.iteration(false);
    }
    RootExt::set_focus(&window, None::<&gtk::Widget>);
    log();
    (window, root)
}

fn focused(window: &gtk::Window) -> String {
    let Some(widget) = RootExt::focus(window) else {
        return String::new();
    };
    let el = Element::from_widget(&widget).or_else(|| Element::mason_parent(&widget));
    el.unwrap().widget_name().to_string()
}

fn press(window: &gtk::Window, key: (gdk::Key, u32)) -> bool {
    let state = focus::window_state(window).unwrap();
    focus::key_pressed(window, &state, key.0, key.1, gdk::ModifierType::empty()) == glib::Propagation::Stop
}

fn release(window: &gtk::Window, key: (gdk::Key, u32)) {
    let state = focus::window_state(window).unwrap();
    focus::key_released(window, &state, key.0, key.1, gdk::ModifierType::empty());
}

fn tab(window: &gtk::Window, forward: bool) -> String {
    let direction = if forward { gtk::DirectionType::TabForward } else { gtk::DirectionType::TabBackward };
    window.child_focus(direction);
    focused(window)
}

#[test]
fn tab_visits_focusable_elements_in_document_order() {
    on_gtk(|| {
        let (window, _root) = window(|root| {
            focus::set_tab_index(&named(Kind::View, "a", root), 0);
            named(Kind::View, "plain", root);
            focus::set_tab_index(&named(Kind::View, "skipped", root), -1);
            let outer = named(Kind::View, "outer", root);
            focus::set_tab_index(&outer, 0);
            focus::set_tab_index(&named(Kind::View, "inner", &outer), 0);
            named(Kind::Input, "input", root);
            named(Kind::Button, "button", root);
        });
        let order: Vec<_> = (0..5).map(|_| tab(&window, true)).collect();
        assert_eq!(order, ["a", "outer", "inner", "input", "button"]);
        let order: Vec<_> = (0..4).map(|_| tab(&window, false)).collect();
        assert_eq!(order, ["input", "inner", "outer", "a"]);
        window.destroy();
    });
}

#[test]
fn boxes_in_text_are_visited_in_content_order() {
    on_gtk(|| {
        let (window, _root) = window(|root| {
            let text = named(Kind::Text, "text", root);
            named(Kind::Button, "second", &text);
            let first = Element::new(Kind::Button);
            first.set_widget_name("first");
            insert(&text, first.upcast_ref(), 0);
            let run = TextNode::new();
            run.set_data("between");
            insert(&text, run.upcast_ref(), 1);
        });
        assert_eq!([tab(&window, true), tab(&window, true)], ["first", "second"]);
        assert_eq!(tab(&window, false), "first");
        window.destroy();
    });
}

#[test]
fn hidden_and_negative_elements_take_focus_only_as_the_web_allows() {
    on_gtk(|| {
        let mut parts = Vec::new();
        let (window, _root) = window(|root| {
            let gone = named(Kind::View, "gone", root);
            focus::set_tab_index(&gone, 0);
            crate::engine::style_mut(&gone.node())[StyleKeys::DISPLAY as usize] = 0;
            let off = named(Kind::Input, "off", root);
            focus::set_tab_index(&off, -1);
            let button = named(Kind::Button, "button", root);
            parts.extend([off, button, named(Kind::View, "plain", root)]);
        });
        assert_eq!(tab(&window, true), "button");
        assert!(focus::focus(&parts[0]));
        assert_eq!(focused(&window), "off");
        assert!(!focus::focus(&parts[2]));
        assert_eq!(focused(&window), "off");
        focus::blur(&parts[1]);
        assert_eq!(focused(&window), "off");
        focus::blur(&parts[0]);
        assert_eq!(focused(&window), "");
        window.destroy();
    });
}

#[test]
fn focus_events_carry_the_other_element_and_only_two_bubble() {
    on_gtk(|| {
        let mut parts = Vec::new();
        let (window, root) = window(|root| {
            for name in ["a", "b"] {
                let el = named(Kind::View, name, root);
                focus::set_tab_index(&el, 0);
                listen(&el, &["focus", "blur"]);
                parts.push(el);
            }
        });
        listen(&root, &["focus", "blur", "focusin", "focusout"]);
        focus::focus(&parts[0]);
        assert_eq!(log(), ["focus a", "focusin root"]);
        focus::focus(&parts[1]);
        assert_eq!(log(), ["blur a b", "focusout root b", "focus b a", "focusin root a"]);
        focus::blur(&parts[1]);
        assert_eq!(log(), ["blur b", "focusout root"]);
        window.destroy();
    });
}

#[test]
fn enter_and_space_activate_only_native_controls() {
    on_gtk(|| {
        let mut parts = Vec::new();
        let (window, _root) = window(|root| {
            let button = named(Kind::Button, "button", root);
            listen(&button, &["click", "mason:invoked"]);
            let view = named(Kind::View, "view", root);
            focus::set_tab_index(&view, 0);
            listen(&view, &["click", "keydown", "keyup"]);
            parts.extend([button, view]);
        });
        focus::focus(&parts[0]);
        assert!(press(&window, ENTER));
        assert_eq!(log(), ["mason:invoked button", "click button"]);
        release(&window, ENTER);
        assert!(press(&window, SPACE));
        assert!(log().is_empty());
        release(&window, SPACE);
        assert_eq!(log(), ["mason:invoked button", "click button"]);

        press(&window, SPACE);
        focus::focus(&parts[1]);
        release(&window, SPACE);
        assert_eq!(log(), ["keyup view"]);
        assert!(!press(&window, ENTER));
        assert_eq!(log(), ["keydown view Enter"]);
        release(&window, ENTER);
        window.destroy();
    });
}

#[test]
fn keys_bubble_from_the_focus_and_can_be_canceled() {
    on_gtk(|| {
        let mut parts = Vec::new();
        let (window, root) = window(|root| {
            let button = named(Kind::Button, "button", root);
            listen(&button, &["click", "keydown"]);
            parts.push(button);
            named(Kind::Input, "input", root);
        });
        listen(&root, &["keydown", "keyup"]);
        press(&window, TAB);
        assert_eq!(log(), ["keydown root Tab"]);
        release(&window, TAB);
        log();
        focus::focus(&parts[0]);
        CANCEL.with(|c| c.set("keydown"));
        assert!(press(&window, ENTER));
        assert_eq!(log(), ["keydown button Enter", "keydown root Enter"]);
        CANCEL.with(|c| c.set(""));
        focus::focus(&Element::from_widget(&root.last_child().unwrap()).unwrap());
        assert!(!press(&window, SPACE));
        assert_eq!(log(), ["keydown root"]);
        window.destroy();
    });
}

#[test]
fn a_ring_shows_for_keyboard_focus_only() {
    on_gtk(|| {
        let mut parts = Vec::new();
        let (window, _root) = window(|root| {
            for name in ["a", "b"] {
                let el = named(Kind::View, name, root);
                focus::set_tab_index(&el, 0);
                parts.push(el);
            }
        });
        press(&window, TAB);
        tab(&window, true);
        assert!(focus::draws_ring(&parts[0]));
        focus::set_ring(&parts[0], false);
        assert!(focus::is_visible(&parts[0]) && !focus::draws_ring(&parts[0]));
        tab(&window, true);
        assert!(focus::draws_ring(&parts[1]) && !focus::is_visible(&parts[0]));
        window.destroy();
    });
}

#[test]
fn keys_and_codes_have_their_dom_names() {
    let key = |k: gdk::Key| events::key_name(k);
    assert_eq!(key(gdk::Key::KP_Enter), "Enter");
    assert_eq!(key(gdk::Key::ISO_Left_Tab), "Tab");
    assert_eq!(key(gdk::Key::KP_Left), "ArrowLeft");
    assert_eq!(key(gdk::Key::KP_5), "5");
    assert_eq!(key(gdk::Key::Super_L), "Meta");
    assert_eq!(key(gdk::Key::F5), "F5");
    let codes = [9, 23, 36, 38, 65, 96, 104, 113, 119, 134, 255];
    let names = codes.map(focus::code_name);
    assert_eq!(
        names,
        ["Escape", "Tab", "Enter", "KeyA", "Space", "F12", "NumpadEnter", "ArrowLeft", "Delete", "MetaRight", ""]
    );
}

#[test]
fn focus_scrolls_an_element_into_view_both_ways() {
    on_gtk(|| {
        let content = Element::new(Kind::View);
        let mut parts = Vec::new();
        for name in ["a", "b", "c", "d"] {
            let el = named(Kind::View, name, &content);
            focus::set_tab_index(&el, 0);
            let widget = gtk::glib::translate::ToGlibPtr::to_glib_none(el.upcast_ref::<gtk::Widget>()).0;
            unsafe { crate::ffi::mason_gtk_css_apply_declarations(widget, c"height:1200px".as_ptr(), 10.0, 20.0) };
            parts.push(el);
        }
        let scroller: gtk::ScrolledWindow = unsafe {
            let widget = gtk::glib::translate::ToGlibPtr::to_glib_none(content.upcast_ref::<gtk::Widget>()).0;
            glib::translate::from_glib_full(crate::ffi::mason_gtk_scroll_new(widget) as *mut gtk::ffi::GtkScrolledWindow)
        };
        let window = gtk::Window::new();
        window.set_default_size(300, 300);
        window.set_child(Some(&scroller));
        window.present();
        let settle = || {
            let start = std::time::Instant::now();
            while start.elapsed().as_millis() < 60 {
                glib::MainContext::default().iteration(false);
            }
        };
        settle();
        let page = scroller.vadjustment().page_size();
        let mut at = Vec::new();
        for i in [3, 2, 0] {
            assert!(focus::focus(&parts[i]));
            settle();
            at.push(scroller.vadjustment().value());
            assert_eq!(crate::scroll::viewport_offset(&content).1 as f64, scroller.vadjustment().value());
        }
        assert_eq!(at, [4800.0 - page, 2400.0, 0.0]);
        window.destroy();
    });
}
