use crate::aria_tests::{child, show};
use crate::content::{flush, insert, remove};
use crate::css_ffi_tests::apply_style;
use crate::element::{Element, Kind};
use crate::ffi::mason_gtk_scroll_new;
use crate::geometry::client_rects;
use crate::gtk_test::on_gtk;
use crate::{events, order, scroll};
use gtk::glib;
use gtk::glib::translate::*;
use gtk::prelude::*;
use mason_core::css::style_write_keys::property;
use mason_core::style::StyleKeys;

const STATIC: u8 = 0;
const RELATIVE: u8 = 1;
const FIXED: u8 = 3;
const STICKY: u8 = 4;

fn css(el: &Element, property: u8, value: &str) {
    assert!(apply_style(el.upcast_ref::<gtk::Widget>().to_glib_none().0, false, property, value));
    el.style_synced(u128::MAX);
}

fn byte(el: &Element, key: StyleKeys, value: u8) {
    crate::engine::style_mut(&el.node())[key as usize] = value;
    el.style_synced(u128::MAX);
}

fn tall(parent: &Element, height: &str) -> Element {
    let el = child(Kind::View, parent);
    css(&el, property::HEIGHT, height);
    el
}

fn scroller(parent: &Element) -> Element {
    let el = tall(parent, "200px");
    byte(&el, StyleKeys::OVERFLOW_Y, 2);
    el
}

fn rect(el: &Element) -> [f32; 4] {
    let r = client_rects(el.upcast_ref())[0];
    [r.x(), r.y(), r.width(), r.height()]
}

fn top(el: &Element) -> f32 {
    rect(el)[1]
}

pub fn spin() {
    let start = std::time::Instant::now();
    while start.elapsed().as_millis() < 60 {
        glib::MainContext::default().iteration(false);
    }
}

fn picked(window: &gtk::Window, x: f64, y: f64) -> Option<Element> {
    events::element_at(window.upcast_ref(), x, y)
}

#[test]
fn a_fixed_box_leaves_the_scroller_it_is_in() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        css(&root, property::HEIGHT, "300px");
        tall(&root, "50px");
        let list = scroller(&root);
        tall(&list, "100px");
        let fixed = tall(&list, "20px");
        byte(&fixed, StyleKeys::POSITION, FIXED);
        css(&fixed, property::BOTTOM, "10px");
        css(&fixed, property::WIDTH, "40px");
        let after = tall(&list, "600px");
        let window = show(&root);
        assert_eq!(fixed.parent().as_ref(), Some(root.upcast_ref()));
        assert_eq!(Element::mason_parent(fixed.upcast_ref()).as_ref(), Some(&list));
        assert_eq!(rect(&fixed), [0.0, root.height() as f32 - 30.0, 40.0, 20.0]);
        assert_eq!(top(&after), 150.0);
        scroll::scroll_to(&list, f64::NAN, 80.0);
        spin();
        assert_eq!((top(&after), top(&fixed)), (70.0, root.height() as f32 - 30.0));
        assert_eq!(events::chain(&fixed), [fixed.clone(), list.clone(), root.clone()]);

        let shown = list.style().u8(StyleKeys::DISPLAY);
        byte(&list, StyleKeys::DISPLAY, 0);
        spin();
        assert!(!fixed.is_child_visible());
        byte(&list, StyleKeys::DISPLAY, shown);
        spin();
        assert!(fixed.is_child_visible());

        byte(&fixed, StyleKeys::POSITION, STATIC);
        spin();
        assert_eq!(fixed.parent().as_ref(), Some(list.upcast_ref()));
        assert_eq!(top(&after), 170.0);
        byte(&fixed, StyleKeys::POSITION, FIXED);
        spin();
        assert_eq!(fixed.parent().as_ref(), Some(root.upcast_ref()));
        remove(&root, list.upcast_ref());
        flush();
        assert!(fixed.parent().is_none());
        insert(&root, list.upcast_ref(), -1);
        spin();
        assert_eq!(fixed.parent().as_ref(), Some(root.upcast_ref()));
        remove(&list, fixed.upcast_ref());
        flush();
        assert!(fixed.parent().is_none());
        window.destroy();
    });
}

#[test]
fn a_fixed_box_in_a_line_of_text_is_placed_in_the_root() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let text = child(Kind::Text, &root);
        crate::aria_tests::run(&text, "Some text ");
        let inside = child(Kind::View, &text);
        byte(&inside, StyleKeys::DISPLAY_MODE, 2);
        css(&inside, property::WIDTH, "60px");
        css(&inside, property::HEIGHT, "20px");
        let fixed = tall(&inside, "10%");
        byte(&fixed, StyleKeys::POSITION, FIXED);
        css(&fixed, property::RIGHT, "0");
        css(&fixed, property::TOP, "30px");
        css(&fixed, property::WIDTH, "50%");
        css(&root, property::HEIGHT, "300px");
        let window = show(&root);
        let half = (root.width() as f32 / 2.0).round();
        assert_eq!(rect(&fixed), [root.width() as f32 - half, 30.0, half, (root.height() as f32 / 10.0).round()]);
        window.destroy();
    });
}

#[test]
fn a_root_scroller_is_as_tall_as_its_window() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        byte(&root, StyleKeys::OVERFLOW_Y, 4);
        let first = tall(&root, "100px");
        tall(&root, "2900px");
        let fixed = tall(&root, "20px");
        byte(&fixed, StyleKeys::POSITION, FIXED);
        css(&fixed, property::BOTTOM, "0");
        flush();
        let scrolled = unsafe { mason_gtk_scroll_new(root.upcast_ref::<gtk::Widget>().to_glib_none().0) };
        let scrolled: gtk::ScrolledWindow = unsafe { gtk::Widget::from_glib_none(scrolled) }.downcast().unwrap();
        let window = gtk::Window::new();
        window.set_default_size(300, 300);
        window.set_child(Some(&scrolled));
        window.present();
        spin();
        spin();
        let page = scrolled.height() as f32;
        let adjustment = scrolled.vadjustment();
        assert!(page > 100.0);
        assert_eq!(top(&fixed), page - 20.0);
        assert_eq!(adjustment.upper() as f32, 3000.0);
        adjustment.set_value(400.0);
        spin();
        assert_eq!((top(&first), top(&fixed)), (-400.0, page - 20.0));
        scrolled.set_valign(gtk::Align::Start);
        scrolled.set_size_request(-1, 200);
        spin();
        spin();
        assert_eq!((scrolled.height(), top(&fixed)), (200, 180.0));
        window.destroy();
    });
}

#[test]
fn a_sticky_box_is_held_while_its_parent_is_in_sight() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let list = scroller(&root);
        let section = child(Kind::View, &list);
        let header = tall(&section, "30px");
        byte(&header, StyleKeys::POSITION, STICKY);
        css(&header, property::TOP, "0");
        let row = tall(&section, "270px");
        tall(&list, "600px");
        let window = show(&root);
        let at = |y: f64| {
            scroll::scroll_to(&list, f64::NAN, y);
            spin();
            top(&header)
        };
        assert_eq!([at(0.0), at(100.0), at(290.0)], [0.0, 0.0, -20.0]);
        at(100.0);
        assert_eq!(picked(&window, 5.0, 5.0).as_ref(), Some(&header));
        assert_eq!(order::children(section.upcast_ref()), [header.clone().upcast::<gtk::Widget>(), row.clone().upcast()]);
        scroll::scroll_to(&list, f64::NAN, 290.0);
        assert_eq!(top(&header), -20.0);
        at(0.0);
        assert_eq!(section.last_child().as_ref(), Some(header.upcast_ref()));
        byte(&header, StyleKeys::POSITION, STATIC);
        assert_eq!(at(100.0), -100.0);
        window.destroy();
    });
}

#[test]
fn a_box_is_picked_where_it_is_drawn_on_top() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let first = tall(&root, "100px");
        let second = tall(&root, "100px");
        css(&second, property::MARGIN_TOP, "-60px");
        let window = show(&root);
        assert_eq!(picked(&window, 5.0, 70.0).as_ref(), Some(&second));
        byte(&first, StyleKeys::POSITION, RELATIVE);
        crate::engine::style_mut(&first.node())[StyleKeys::Z_INDEX as usize] = 2;
        first.style_synced(1 << 50);
        spin();
        assert_eq!(picked(&window, 5.0, 70.0).as_ref(), Some(&first));
        let third = tall(&root, "10px");
        spin();
        let expected = [&first, &second, &third].map(|el| el.clone().upcast::<gtk::Widget>());
        assert_eq!(order::children(root.upcast_ref()), expected);
        assert_eq!(top(&third), 140.0);
        window.destroy();
    });
}

#[test]
fn a_table_row_is_never_picked() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let part = |parent: &Element, part: i8| {
            let el = child(Kind::View, parent);
            byte(&el, StyleKeys::TABLE_PART, part as u8);
            el
        };
        let cell = |row: &Element, rows: u8| {
            let el = part(row, mason_core::style::TABLE_PART_CELL);
            byte(&el, StyleKeys::ROW_SPAN, rows);
            css(&el, property::WIDTH, "40px");
            css(&el, property::HEIGHT, "20px");
            el
        };
        let table = part(&root, mason_core::style::TABLE_PART_TABLE);
        let first = part(&table, mason_core::style::TABLE_PART_ROW);
        let spanning = cell(&first, 2);
        cell(&first, 1);
        let second = part(&table, mason_core::style::TABLE_PART_ROW);
        let last = cell(&second, 1);
        let window = show(&root);
        // The second row's box covers the lower half of the spanning cell.
        assert_eq!(picked(&window, 10.0, 30.0).as_ref(), Some(&spanning));
        assert_eq!(picked(&window, 50.0, 30.0).as_ref(), Some(&last));
        window.destroy();
    });
}

#[test]
fn widths_stay_while_a_box_scrolls() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        css(&root, property::WIDTH, "100%");
        let row = tall(&root, "20px");
        byte(&row, StyleKeys::OVERFLOW_X, 4);
        css(&tall(&row, "10px"), property::WIDTH, "400px");
        let list = scroller(&root);
        let header = tall(&list, "30px");
        byte(&header, StyleKeys::POSITION, STICKY);
        css(&header, property::TOP, "0");
        tall(&list, "600px");
        let fixed = tall(&list, "10px");
        byte(&fixed, StyleKeys::POSITION, FIXED);
        let window = show(&root);
        let width = root.width() as f32;
        for y in [0.0, 50.0, 100.0] {
            root.measure(gtk::Orientation::Horizontal, -1);
            root.measure(gtk::Orientation::Vertical, 100 + y as i32);
            scroll::scroll_to(&list, f64::NAN, y);
            assert_eq!(rect(&header), [0.0, 20.0, width, 30.0], "{y}");
        }
        window.destroy();
    });
}
