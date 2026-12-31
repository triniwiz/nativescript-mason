use crate::content::{flush, insert};
use crate::element::{Element, Kind, ROLE_DETAILS, ROLE_SUMMARY};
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

fn run(parent: &Element, data: &str) {
    let run = TextNode::new();
    run.set_data(data);
    insert(parent, run.upcast_ref(), -1);
}

fn link(name: &str, parent: &Element) -> Element {
    let el = named(Kind::Text, name, parent);
    focus::set_tab_index(&el, 0);
    run(&el, name);
    el
}

fn step(window: &gtk::Window, forward: bool) -> String {
    tab(window, forward);
    focus::focused_element(window).map(|el| el.widget_name().to_string()).unwrap_or_default()
}

fn settle() {
    while glib::MainContext::default().iteration(false) {}
}

#[test]
fn links_in_a_paragraph_are_tab_stops() {
    on_gtk(|| {
        let (window, root) = window(|root| {
            focus::set_tab_index(&named(Kind::View, "before", root), 0);
            let text = named(Kind::Text, "text", root);
            run(&text, "Read ");
            link("one", &text);
            let bold = named(Kind::Text, "bold", &text);
            link("two", &bold);
            named(Kind::Button, "box", &text);
            focus::set_tab_index(&link("skipped", &text), -1);
            let hidden = link("hidden", &text);
            crate::engine::style_mut(&hidden.node())[StyleKeys::DISPLAY as usize] = 0;
            link("three", &text);
            focus::set_tab_index(&named(Kind::View, "after", root), 0);
        });
        let order = ["before", "one", "two", "box", "three", "after"];
        assert_eq!(order.map(|_| step(&window, true)), order);
        let back = ["three", "box", "two", "one", "before"];
        assert_eq!(back.map(|_| step(&window, false)), back);
        let text = Element::from_widget(&root.last_child().unwrap().prev_sibling().unwrap()).unwrap();
        assert!(!text.is_focusable(), "the paragraph itself is no stop");
        window.destroy();
    });
}

#[test]
fn a_focused_link_gets_its_events_keys_and_ring() {
    on_gtk(|| {
        let links = RefCell::new(Vec::new());
        let (window, root) = window(|root| {
            let text = named(Kind::Text, "text", root);
            run(&text, "Read ");
            links.borrow_mut().extend([link("one", &text), link("two", &text)]);
        });
        let links = links.into_inner();
        listen(&root, &["focusin", "keydown"]);
        links.iter().for_each(|l| listen(l, &["focus", "blur", "keydown"]));
        step(&window, true);
        step(&window, true);
        let moved = ["focus one", "focusin root", "blur one two", "focus two one", "focusin root one"];
        assert_eq!(log(), moved);
        press(&window, SPACE);
        assert_eq!(log(), ["keydown two", "keydown root"]);
        let host = crate::text::top_host(&links[1]);
        assert_eq!(focus::ring_in(&root).as_ref(), Some(&links[1]));
        let rect = |l: &Element| crate::text::rects_of(&host, l)[0];
        assert!(rect(&links[0]).x() > 0.0 && rect(&links[1]).x() > rect(&links[0]).x());
        focus::blur(&links[1]);
        assert_eq!(log(), ["blur two"]);
        assert!(focus::ring_in(&root).is_none() && !host.is_focusable());
        window.destroy();
    });
}

#[test]
fn removing_a_focused_link_drops_the_focus_and_moving_it_does_not() {
    on_gtk(|| {
        let made = RefCell::new(None);
        let (window, _root) = window(|root| {
            let first = named(Kind::Text, "first", &named(Kind::View, "top", root));
            run(&first, "Read ");
            let one = link("one", &first);
            let second = named(Kind::Text, "second", &named(Kind::View, "bottom", root));
            run(&second, "And ");
            made.replace(Some((one, second)));
        });
        let (one, second) = made.into_inner().unwrap();
        assert!(focus::focus(&one));
        listen(&one, &["focus", "blur"]);
        crate::content::remove(&crate::text::top_host(&one), one.upcast_ref());
        insert(&second, one.upcast_ref(), -1);
        flush();
        settle();
        assert!(crate::text::top_host(&second).is_focus());
        assert_eq!(focus::focused_element(&window).as_ref(), Some(&one));
        assert_eq!(log(), [""; 0]);
        crate::content::remove(&second, one.upcast_ref());
        flush();
        settle();
        assert_eq!(focused(&window), "");
        assert_eq!(log(), ["blur one"]);
        window.destroy();
    });
}

#[test]
fn a_box_in_a_link_bubbles_to_it() {
    on_gtk(|| {
        let boxes = RefCell::new(Vec::new());
        let (window, root) = window(|root| {
            let text = named(Kind::Text, "text", root);
            boxes.borrow_mut().push(named(Kind::Image, "beside", &text));
            boxes.borrow_mut().push(named(Kind::Image, "inside", &link("one", &text)));
        });
        let boxes = boxes.into_inner();
        let names = |el: &Element| events::chain(el).iter().map(|e| e.widget_name().to_string()).collect::<Vec<_>>();
        assert!(!names(&boxes[0]).contains(&"one".to_string()));
        assert_eq!(names(&boxes[1])[..3], ["inside", "one", "text"]);
        drop(root);
        window.destroy();
    });
}

#[test]
fn a_wrapped_link_has_a_rectangle_on_each_line() {
    on_gtk(|| {
        let made = RefCell::new(None);
        let (window, _root) = window(|root| {
            let text = named(Kind::Text, "text", root);
            run(&text, "Read ");
            let long = named(Kind::Text, "long", &text);
            focus::set_tab_index(&long, 0);
            run(&long, &"several words ".repeat(12));
            made.replace(Some(long));
        });
        let long = made.into_inner().unwrap();
        let host = crate::text::top_host(&long);
        let rects = crate::text::rects_of(&host, &long);
        assert!(rects.len() > 2, "{rects:?}");
        assert!(rects.windows(2).all(|r| r[1].y() >= r[0].y() + r[0].height() - 1.0), "{rects:?}");
        assert!(rects[0].x() > rects[1].x(), "{rects:?}");
        assert!(rects.iter().all(|r| r.x() + r.width() <= host.width() as f32 + 1.0), "{rects:?}");
        let r = rects[1];
        let hit = crate::text::hit_text(&host, (r.x() + 5.0) as f64, (r.y() + r.height() / 2.0) as f64);
        assert_eq!(hit, long);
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
            parts.push(named(Kind::Input, "input", root));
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
        focus::focus(&parts[1]);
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
        // a resizable one is retiled as other tests' windows close
        window.set_resizable(false);
        scroller.set_size_request(300, 300);
        window.set_child(Some(&scroller));
        window.present();
        let settle = || {
            let start = std::time::Instant::now();
            while start.elapsed().as_millis() < 60 {
                glib::MainContext::default().iteration(false);
            }
        };
        settle();
        let mut at = Vec::new();
        for i in [3, 2, 0] {
            assert!(focus::focus(&parts[i]));
            settle();
            at.push(scroller.vadjustment().value());
            assert_eq!(crate::scroll::viewport_offset(&content).1 as f64, scroller.vadjustment().value());
        }
        let page = scroller.vadjustment().page_size();
        assert_eq!(at, [4800.0 - page, 2400.0, 0.0]);
        window.destroy();
    });
}

#[test]
fn a_canceled_click_leaves_the_details_as_they_are() {
    on_gtk(|| {
        let mut parts = None;
        let (window, root) = window(|root| {
            let details = named(Kind::View, "details", root);
            details.set_role(ROLE_DETAILS);
            let summary = named(Kind::View, "summary", &details);
            summary.set_role(ROLE_SUMMARY);
            let widget = glib::translate::ToGlibPtr::to_glib_none(summary.upcast_ref::<gtk::Widget>()).0;
            unsafe { crate::ffi::mason_gtk_css_apply_declarations(widget, c"height:50px".as_ptr(), 10.0, 20.0) };
            parts = Some((details, summary));
        });
        let (details, summary) = parts.unwrap();
        listen(&root, &["click"]);
        let click = || {
            let controllers = summary.observe_controllers();
            let gestures: Vec<gtk::GestureClick> = (0..controllers.n_items()).filter_map(|i| controllers.item(i)?.downcast().ok()).collect();
            for signal in ["pressed", "released"] {
                gestures.iter().for_each(|g| g.emit_by_name::<()>(signal, &[&1i32, &5f64, &5f64]));
            }
            // an ancestor hears of it after the summary's own gesture
            events::pointer(&root, &root, "click", 5.0, 5.0, gdk::ModifierType::empty(), 0);
            while glib::MainContext::default().iteration(false) {}
            details.open()
        };
        assert!(click());
        CANCEL.with(|c| c.set("click"));
        assert!(click());
        CANCEL.with(|c| c.set(""));
        assert!(!click());
        assert_eq!(log().iter().filter(|l| *l == "click root").count(), 3);
        window.destroy();
    });
}
