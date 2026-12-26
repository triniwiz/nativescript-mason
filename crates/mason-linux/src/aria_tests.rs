use crate::aria;
use crate::content::{flush, insert};
use crate::element::{Element, Kind};
use crate::gtk_test::on_gtk;
use crate::textnode::TextNode;
use gtk::glib;
use gtk::prelude::*;

pub fn child(kind: Kind, parent: &Element) -> Element {
    let el = Element::new(kind);
    insert(parent, el.upcast_ref(), -1);
    el
}

pub fn run(parent: &Element, data: &str) -> TextNode {
    let run = TextNode::new();
    run.set_data(data);
    insert(parent, run.upcast_ref(), -1);
    run
}

pub fn show(root: &Element) -> gtk::Window {
    flush();
    let window = gtk::Window::new();
    window.set_default_size(300, 300);
    window.set_child(Some(root));
    window.present();
    settle(root);
    window
}

fn settle(root: &Element) {
    let start = std::time::Instant::now();
    while root.width() == 0 || start.elapsed().as_millis() < 60 {
        assert!(start.elapsed().as_secs() < 2, "never laid out");
        glib::MainContext::default().iteration(false);
    }
}

fn role(el: &impl IsA<glib::Object>) -> String {
    let value = el.property_value("accessible-role");
    let (_, value) = glib::EnumValue::from_value(&value).unwrap();
    value.nick().to_string()
}

#[test]
fn elements_have_their_own_roles() {
    on_gtk(|| {
        let kinds = [Kind::View, Kind::Text, Kind::Button, Kind::Image, Kind::Li];
        assert_eq!(kinds.map(|k| role(&Element::new(k))), ["generic", "label", "button", "img", "list-item"]);
    });
}

#[test]
fn a_role_can_be_set_changed_and_cleared() {
    on_gtk(|| {
        let el = Element::new(Kind::View);
        for (name, nick) in [("checkbox", "checkbox"), ("tabpanel", "tab-panel"), ("contentinfo", "region"), ("widget", "generic"), ("none", "presentation"), ("made-up button", "button"), ("made-up", "generic"), ("", "generic")] {
            aria::set(&el, "role", name);
            assert_eq!(role(&el), nick, "{name}");
        }
    });
}

#[test]
fn names_come_from_the_content_until_a_label_is_set() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let card = child(Kind::View, &root);
        aria::set(&card, "role", "button");
        let title = child(Kind::Text, &child(Kind::View, &card));
        let words = run(&title, "Open  the ");
        run(&child(Kind::Text, &title), "mail");
        let icon = child(Kind::Image, &card);
        aria::set(&icon, "aria-label", "app");
        let window = show(&root);
        assert_eq!(aria::name(&title), "Open the mail");
        assert_eq!(aria::name(&card), "Open the mail app");
        words.set_data("Read the ");
        settle(&root);
        assert_eq!(aria::name(&card), "Read the mail app");
        aria::set(&card, "aria-label", "Mail");
        assert_eq!(aria::name(&card), "Mail");
        aria::set(&card, "aria-label", "");
        assert_eq!(aria::name(&card), "Read the mail app");
        assert_eq!(aria::name(&root), "");
        window.destroy();
    });
}

#[test]
fn an_input_puts_them_on_its_control() {
    on_gtk(|| {
        let input = Element::new(Kind::Input);
        aria::set(&input, "role", "searchbox");
        let control = input.input_state().as_ref().unwrap().control.borrow().clone().unwrap();
        assert_eq!((role(&input).as_str(), role(&control).as_str()), ("generic", "search-box"));
    });
}

#[test]
fn a_name_loses_what_is_removed() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let card = child(Kind::View, &root);
        aria::set(&card, "role", "button");
        run(&child(Kind::Text, &card), "Mail");
        let badge = child(Kind::View, &card);
        run(&child(Kind::Text, &badge), "new");
        let window = show(&root);
        assert_eq!(aria::name(&card), "Mail new");
        crate::content::remove(&card, badge.upcast_ref());
        flush();
        assert_eq!(aria::name(&card), "Mail");
        window.destroy();
    });
}

#[test]
fn a_live_region_reads_changes_but_not_what_it_starts_with() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let texts: Vec<_> = ["status", "alert", "note"]
            .iter()
            .map(|role| {
                let region = child(Kind::View, &root);
                aria::set(&region, "role", role);
                let text = child(Kind::Text, &region);
                run(&text, "Ready");
                text
            })
            .collect();
        let read = || texts.iter().map(|t| aria::live_region(t).map(|(_, p, all)| (p, all))).collect::<Vec<_>>();
        flush();
        assert_eq!(read(), [None, Some((2, true)), None]);
        let window = show(&root);
        assert_eq!(read(), [Some((1, true)), Some((2, true)), None]);
        window.destroy();
    });
}

#[test]
fn hidden_survives_mapping() {
    const HIDDEN: std::ffi::c_int = 4;
    extern "C" {
        fn gtk_test_accessible_check_state(
            el: *mut std::ffi::c_void,
            state: std::ffi::c_int,
            ...
        ) -> *mut std::ffi::c_char;
    }
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let part = child(Kind::View, &root);
        let hidden = |on: i32| unsafe {
            gtk_test_accessible_check_state(part.as_ptr() as *mut _, HIDDEN, on).is_null()
        };
        aria::set(&part, "aria-hidden", "true");
        let window = show(&root);
        assert!(hidden(1));
        aria::set(&part, "aria-hidden", "");
        assert!(hidden(0));
        window.destroy();
    });
}
