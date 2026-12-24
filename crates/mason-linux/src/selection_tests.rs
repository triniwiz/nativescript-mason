use crate::aria_tests::{child, run, show};
use crate::element::{Element, Kind};
use crate::gtk_test::on_gtk;
use crate::selection::{clear, drag, press, rects, release, select_element, selected_text, set_user_select};
use crate::text::range_rects;
use gtk::gdk;
use gtk::graphene::Point;
use gtk::prelude::*;
use mason_core::style::StyleKeys;

const TEXT: i32 = 2;

/// A paragraph: a text laid out as a block.
fn text(parent: &Element, data: &str) -> Element {
    let el = Element::new(Kind::Text);
    let node = el.node();
    let style = crate::engine::style_mut(&node);
    style[StyleKeys::DISPLAY as usize] = 3;
    style[StyleKeys::DISPLAY_MODE as usize] = 0;
    crate::content::insert(parent, el.upcast_ref(), -1);
    run(&el, data);
    el
}

/// Just inside the left edge of a byte, on its line, in the window.
fn at(host: &Element, byte: i32) -> (f64, f64) {
    let r = range_rects(host, byte, byte + 1)[0];
    let p = host.compute_point(&host.root().unwrap(), &Point::new(r.x() + 0.5, r.y() + r.height() / 2.0)).unwrap();
    (p.x() as f64, p.y() as f64)
}

fn sweep(window: &gtk::Window, from: (f64, f64), to: (f64, f64), clicks: i32) -> String {
    let window = window.upcast_ref();
    assert!(press(window, from.0, from.1, clicks, false));
    drag(window, to.0, to.1);
    release();
    selected_text()
}

#[test]
fn a_drag_selects_across_paragraphs() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        set_user_select(&root, TEXT);
        let first = text(&root, "Hello wide world");
        let second = text(&root, "Second paragraph");
        let third = text(&root, "Third");
        let window = show(&root);
        assert_eq!(sweep(&window, at(&first, 6), at(&first, 10), 1), "wide");
        assert_eq!(rects().len(), 1);
        assert_eq!(sweep(&window, at(&first, 11), at(&third, 2), 1), "world\nSecond paragraph\nTh");
        assert_eq!(sweep(&window, at(&third, 2), at(&first, 11), 1), "world\nSecond paragraph\nTh");
        // a second click takes words, a third the paragraph
        assert_eq!(sweep(&window, at(&first, 7), at(&first, 7), 2), "wide");
        assert_eq!(sweep(&window, at(&first, 7), at(&second, 2), 2), "wide world\nSecond");
        assert_eq!(sweep(&window, at(&second, 7), at(&second, 7), 3), "Second paragraph");
        // Shift extends what there is
        sweep(&window, at(&first, 6), at(&first, 10), 1);
        let (x, y) = at(&second, 6);
        assert!(press(window.upcast_ref(), x, y, 1, true));
        assert_eq!(selected_text(), "wide world\nSecond");
        clear();
        assert_eq!((selected_text(), rects().len()), (String::new(), 0));
        window.destroy();
    });
}

#[test]
fn user_select_says_what_can_be_selected() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let label = text(&root, "A label");
        let page = child(Kind::View, &root);
        set_user_select(&page, TEXT);
        let first = text(&page, "One ");
        let price = child(Kind::Text, &first);
        run(&price, "two ");
        set_user_select(&price, 1);
        run(&first, "three");
        let code = child(Kind::View, &page);
        set_user_select(&code, 3);
        let line = text(&code, "npm install");
        text(&code, "npm start");
        let last = text(&page, "Last");
        let window = show(&root);
        let (x, y) = at(&label, 1);
        assert!(!press(window.upcast_ref(), x, y, 1, false));
        assert_eq!(sweep(&window, at(&first, 0), at(&first, 12), 1), "One thre");
        assert_eq!(sweep(&window, at(&line, 3), at(&line, 3), 1), "npm install\nnpm start");
        assert_eq!(sweep(&window, at(&last, 2), at(&line, 3), 1), "npm install\nnpm start\nLa");
        select_element(root.upcast_ref());
        assert_eq!(selected_text(), "One three\nnpm install\nnpm start\nLast");
        select_element(label.upcast_ref());
        assert_eq!(selected_text(), "");
        window.destroy();
    });
}

#[test]
fn keys_copy_and_removal_drops_the_selection() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        set_user_select(&root, TEXT);
        let only = text(&root, "Copy this");
        let window = show(&root);
        let ctrl = gdk::ModifierType::CONTROL_MASK;
        assert!(!crate::selection::key(&window, gdk::Key::c, ctrl));
        assert!(crate::selection::key(&window, gdk::Key::a, ctrl));
        assert_eq!(selected_text(), "Copy this");
        assert!(crate::selection::key(&window, gdk::Key::c, ctrl));
        assert!(!crate::selection::key(&window, gdk::Key::c, ctrl | gdk::ModifierType::SHIFT_MASK));
        crate::content::remove(&root, only.upcast_ref());
        crate::content::flush();
        assert_eq!(selected_text(), "");
        window.destroy();
    });
}
