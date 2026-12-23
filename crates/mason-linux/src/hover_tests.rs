use crate::aria;
use crate::element::{Element, Kind};
use crate::gtk_test::on_gtk;
use crate::hover;
use crate::text::rects_of;
use gtk::gdk;
use gtk::prelude::*;

fn cursor_name(el: &Element) -> Option<String> {
    el.cursor().and_then(|c: gdk::Cursor| c.name()).map(|n| n.to_string())
}

#[test]
fn a_cursor_is_set_changed_and_cleared() {
    on_gtk(|| {
        let el = Element::new(Kind::View);
        assert_eq!(cursor_name(&el), None);
        for (css, gtk) in [("pointer", "pointer"), ("auto", "default"), ("col-resize", "col-resize")] {
            hover::set_cursor(&el, css);
            assert_eq!(cursor_name(&el).as_deref(), Some(gtk));
        }
        hover::set_cursor(&el, "");
        assert_eq!(cursor_name(&el), None);
    });
}

#[test]
fn a_title_is_the_tooltip_and_names_what_has_no_name() {
    on_gtk(|| {
        let icon = Element::new(Kind::View);
        hover::set_title(&icon, "Settings");
        assert_eq!(icon.tooltip_text().as_deref(), Some("Settings"));
        assert_eq!(aria::name(&icon), "Settings");
        aria::set(&icon, "aria-label", "Open settings");
        assert_eq!(aria::name(&icon), "Open settings");
        aria::set(&icon, "aria-label", "");
        assert_eq!(aria::name(&icon), "Settings");
        hover::set_title(&icon, "");
        assert_eq!((icon.tooltip_text(), aria::name(&icon)), (None, String::new()));
    });
}

#[test]
fn elements_inside_a_paragraph_have_their_own() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let text = crate::aria_tests::child(Kind::Text, &root);
        hover::set_title(&text, "whole");
        crate::aria_tests::run(&text, "Read ");
        let link = crate::aria_tests::child(Kind::Text, &text);
        hover::set_cursor(&link, "pointer");
        let bold = crate::aria_tests::child(Kind::Text, &link);
        crate::aria_tests::run(&bold, "this page");
        hover::set_title(&bold, "part");
        let window = crate::aria_tests::show(&root);
        assert!(hover::follows(&text));
        let rect = rects_of(&text, &bold)[0];
        let (x, y) = (rect.x() as f64 + 4.0, rect.y() as f64 + 4.0);
        assert_eq!(hover::at(&text, x, y), (Some("pointer".into()), Some("part".into())));
        assert_eq!(hover::at(&text, 2.0, y), (None, Some("whole".into())));
        window.destroy();
    });
}
