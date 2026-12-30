use crate::aria_tests::{child, show};
use crate::css_ffi_tests::apply_style;
use crate::element::{Element, Kind};
use crate::ffi::{mason_gtk_scroll_new, mason_gtk_scroll_relative, mason_gtk_scroll_to};
use crate::gtk_test::on_gtk;
use crate::scroll;
use gtk::glib;
use gtk::glib::translate::*;
use gtk::prelude::*;
use mason_core::css::style_write_keys::property;
use mason_core::style::StyleKeys;

fn css(el: &Element, property: u8, value: &str) {
    assert!(apply_style(el.upcast_ref::<gtk::Widget>().to_glib_none().0, false, property, value));
    el.invalidate_layout();
}

fn pages(scroller: &Element, kind: &str) -> Vec<Element> {
    css(scroller, property::SCROLL_SNAP_TYPE, kind);
    (0..4)
        .map(|_| {
            let page = child(Kind::View, scroller);
            css(&page, property::HEIGHT, "200px");
            css(&page, property::SCROLL_SNAP_ALIGN, "start");
            page
        })
        .collect()
}

fn spin(ms: u128) {
    let start = std::time::Instant::now();
    while start.elapsed().as_millis() < ms {
        glib::MainContext::default().iteration(false);
    }
}

fn wait(el: &Element) {
    for _ in 0..40 {
        spin(50);
        if !el.motion().1 {
            break;
        }
    }
}

#[test]
fn an_element_rests_on_its_snap_positions() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let scroller = child(Kind::View, &root);
        css(&scroller, property::HEIGHT, "200px");
        crate::engine::style_mut(&scroller.node())[StyleKeys::OVERFLOW_Y as usize] = 2;
        let pages = pages(&scroller, "y mandatory");
        let window = show(&root);
        let y = || scroll::offset(&scroller).1;
        let ptr: *mut gtk::ffi::GtkWidget = scroller.upcast_ref::<gtk::Widget>().to_glib_none().0;
        unsafe {
            mason_gtk_scroll_to(ptr, f64::NAN, 130.0, false);
            assert_eq!(y(), 200.0);
            mason_gtk_scroll_relative(ptr, f64::NAN, 210.0, false);
            assert_eq!(y(), 400.0);
            mason_gtk_scroll_to(ptr, f64::NAN, 20.0, true);
        }
        assert_eq!(y(), 400.0, "a smooth scroll takes its time");
        wait(&scroller);
        assert_eq!(y(), 0.0);

        scroll::settle_when_idle(&scroller);
        scroll::scroll_by(&scroller, 0.0, 110.0);
        assert_eq!(y(), 110.0);
        spin(200);
        wait(&scroller);
        assert_eq!(y(), 200.0);

        scroll::wheel_turned(&scroller);
        scroll::settle_when_idle(&scroller);
        scroll::scroll_by(&scroller, 0.0, 34.0);
        spin(200);
        wait(&scroller);
        assert_eq!(y(), 400.0, "a notch goes to the next page");
        scroll::settle_when_idle(&scroller);
        scroll::scroll_by(&scroller, 0.0, -34.0);
        spin(200);
        wait(&scroller);
        assert_eq!(y(), 400.0, "a short drag goes back");
        scroll::wheel_turned(&scroller);
        scroll::settle_when_idle(&scroller);
        scroll::scroll_by(&scroller, 0.0, -34.0);
        spin(200);
        wait(&scroller);
        assert_eq!(y(), 200.0, "and back a page");

        css(&pages[0], property::HEIGHT, "250px");
        spin(100);
        assert_eq!(y(), 250.0, "what it snapped to stays snapped");

        css(&scroller, property::SCROLL_PADDING, "20px 0 0");
        css(&pages[2], property::SCROLL_MARGIN, "5px");
        css(&scroller, property::SCROLL_SNAP_TYPE, "none");
        scroll::into_view(&pages[2], 0, 3, false);
        assert_eq!(y(), 425.0);
        window.destroy();
    });
}

#[test]
fn a_scrolled_window_rests_on_its_contents_snap_positions() {
    on_gtk(|| {
        let content = Element::new(Kind::View);
        let _pages = pages(&content, "y mandatory");
        let widget: *mut gtk::ffi::GtkWidget = content.upcast_ref::<gtk::Widget>().to_glib_none().0;
        let scroller: gtk::ScrolledWindow = unsafe {
            from_glib_none(mason_gtk_scroll_new(widget) as *mut gtk::ffi::GtkScrolledWindow)
        };
        // the compositor makes the window taller
        scroller.set_valign(gtk::Align::Start);
        scroller.set_size_request(300, 200);
        let window = gtk::Window::new();
        window.set_child(Some(&scroller));
        window.set_default_size(300, 200);
        window.present();
        spin(100);
        assert_eq!(scroller.vadjustment().page_size(), 200.0);
        let y = || scroller.vadjustment().value();
        unsafe { mason_gtk_scroll_to(widget, f64::NAN, 130.0, false) };
        assert_eq!(y(), 200.0);
        scroller.vadjustment().set_value(310.0);
        spin(200);
        wait(&content);
        assert_eq!(y(), 400.0);
        window.destroy();
    });
}

#[test]
fn a_scrolled_windows_content_scrolls_sideways_itself() {
    on_gtk(|| {
        let content = Element::new(Kind::View);
        crate::engine::style_mut(&content.node())[StyleKeys::OVERFLOW_X as usize] = 2;
        let wide = child(Kind::View, &content);
        css(&wide, property::WIDTH, "750px");
        css(&wide, property::HEIGHT, "600px");
        let last = child(Kind::View, &wide);
        css(&last, property::MARGIN, "0 0 0 600px");
        css(&last, property::HEIGHT, "50px");
        let widget: *mut gtk::ffi::GtkWidget = content.upcast_ref::<gtk::Widget>().to_glib_none().0;
        let scroller: gtk::ScrolledWindow = unsafe {
            from_glib_none(mason_gtk_scroll_new(widget) as *mut gtk::ffi::GtkScrolledWindow)
        };
        scroller.set_halign(gtk::Align::Start);
        scroller.set_valign(gtk::Align::Start);
        scroller.set_size_request(300, 200);
        let window = gtk::Window::new();
        window.set_child(Some(&scroller));
        window.present();
        spin(100);
        let metric = |which| unsafe { crate::ffi::mason_gtk_scroll_metric(widget, which) };
        assert_eq!([metric(2), metric(3), metric(4), metric(5)], [750.0, 600.0, 300.0, 200.0]);
        unsafe { mason_gtk_scroll_to(widget, 120.0, 80.0, false) };
        assert_eq!([metric(0), metric(1)], [120.0, 80.0]);
        scroll::into_view(&last, 0, 0, false);
        assert_eq!([metric(0), metric(1)], [450.0, 0.0]);
        window.destroy();
    });
}

#[test]
fn touch_action_of_what_is_touched_decides_the_axes() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        css(&root, property::HEIGHT, "300px");
        let outer = child(Kind::View, &root);
        css(&outer, property::HEIGHT, "100px");
        let slider = child(Kind::View, &outer);
        css(&slider, property::HEIGHT, "50px");
        let knob = child(Kind::View, &slider);
        css(&knob, property::HEIGHT, "20px");
        let window = show(&root);
        let axes = |y: f64| scroll::touch_axes(outer.upcast_ref(), &outer, 10.0, y);
        assert_eq!([axes(10.0), axes(80.0)], [(true, true); 2]);
        slider.set_touch_action(2);
        assert_eq!([axes(10.0), axes(40.0), axes(80.0)], [(false, true), (false, true), (true, true)]);
        knob.set_touch_action(1);
        assert_eq!(axes(10.0), (false, false));
        root.set_touch_action(0);
        assert_eq!(axes(80.0), (true, true));
        window.destroy();
    });
}
