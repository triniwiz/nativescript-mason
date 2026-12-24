use crate::aria_tests::{child, show};
use crate::element::{Element, Kind};
use crate::gtk_test::on_gtk;
use crate::{engine, events, viewport};
use gtk::glib;
use gtk::glib::translate::*;
use gtk::prelude::*;
use mason_core::style::StyleKeys;
use std::cell::RefCell;

thread_local! {
    static SEEN: RefCell<Vec<Vec<f32>>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record(_id: i32, event: *mut glib::gobject_ffi::GObject) {
    let event: glib::Object = unsafe { from_glib_none(event) };
    let event = event.downcast::<events::Event>().unwrap();
    let init = event.init();
    if init.kind == viewport::VIEWPORT {
        let numbers = init.data.split(' ').map(|n| n.parse().unwrap()).collect();
        SEEN.with(|s| s.borrow_mut().push(numbers));
    }
}

fn frames() -> Vec<Vec<f32>> {
    let start = std::time::Instant::now();
    while start.elapsed().as_millis() < 60 {
        glib::MainContext::default().iteration(false);
    }
    SEEN.with(|s| s.take())
}

fn height(el: &Element, value: f32) {
    let data = engine::style_mut(&el.node());
    data[StyleKeys::HEIGHT_TYPE as usize] = 1;
    let key = StyleKeys::HEIGHT_VALUE as usize;
    data[key..key + 4].copy_from_slice(&value.to_ne_bytes());
    el.invalidate_layout();
}

#[test]
fn the_visible_part_is_reported_as_it_scrolls() {
    on_gtk(|| {
        events::set_dispatcher(Some(record));
        let root = Element::new(Kind::View);
        height(&root, 300.0);
        let above = child(Kind::View, &root);
        height(&above, 100.0);
        let list = Element::new(Kind::List);
        let rows: Vec<_> = (0..3).map(|_| child(Kind::View, &list)).collect();
        for row in &rows {
            height(row, 400.0);
        }
        events::add_listener(&list, viewport::VIEWPORT);
        let scroller = unsafe { crate::ffi::mason_gtk_scroll_new(list.upcast_ref::<gtk::Widget>().as_ptr()) };
        let scroller: gtk::ScrolledWindow = unsafe { gtk::Widget::from_glib_none(scroller) }.downcast().unwrap();
        crate::content::insert(&root, scroller.upcast_ref(), -1);
        height(&list, 200.0);
        let window = show(&root);

        let seen = frames();
        let last = seen.last().expect("a report");
        let width = window.width() as f32;
        assert_eq!(last[..4], [0.0, 200.0, width, 200.0]);
        assert_eq!(last[4..], [0.0, 400.0, 0.0, 0.0, 400.0, 400.0, 0.0, 0.0, 800.0, 400.0, 0.0, 0.0]);

        scroller.vadjustment().set_value(250.0);
        assert_eq!(frames(), [vec![250.0, 450.0, width, 200.0]]);
        assert!(frames().is_empty());

        height(&rows[0], 500.0);
        viewport::request(&list);
        let seen = frames();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0][8..10], [500.0, 400.0]);

        window.destroy();
        events::set_dispatcher(None);
    });
}

#[test]
fn a_row_is_numbered_by_its_place_in_the_list() {
    on_gtk(|| {
        let list = Element::new(Kind::List);
        list.set_list_ordered(true);
        let rows: Vec<_> = (0..2).map(|_| child(Kind::Li, &list)).collect();
        crate::content::flush();
        assert_eq!(crate::text::list_index(&rows[1]), 2);
        unsafe { crate::ffi::mason_gtk_set_list_position(rows[1].upcast_ref::<gtk::Widget>().as_ptr(), 41, 100) };
        assert_eq!(crate::text::list_index(&rows[1]), 41);
    });
}
