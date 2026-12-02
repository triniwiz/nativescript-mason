//! The CSS setters native.linux.ts calls, which parse through mason-core.

use crate::css::Filter;
use crate::element::{Element, Kind};
use crate::ffi::*;
use crate::gtk_test::on_gtk;
use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use std::ffi::CString;

const RED: u32 = 0xffff_0000;

fn element() -> Element {
    Element::new(Kind::View)
}

fn ptr(el: &Element) -> *mut gtk::ffi::GtkWidget {
    el.upcast_ref::<gtk::Widget>().to_glib_none().0
}

fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}

fn set_filter(el: &Element, value: &str, backdrop: bool) {
    unsafe { mason_gtk_css_set_filter(ptr(el), c(value).as_ptr(), backdrop, RED, 10.0, 20.0) };
}

#[test]
fn filters_resolve_lengths_and_colors() {
    on_gtk(|| {
        let el = element();
        set_filter(&el, "grayscale(1) brightness(0.5) blur(1em) drop-shadow(2px 1rem 4px)", false);
        let filters = el.css_ref().filters.clone();
        assert_eq!(filters.len(), 3, "adjacent colour functions fold into one matrix: {filters:?}");
        let Filter::Matrix(m) = filters[0] else { panic!("{filters:?}") };
        assert!((m[0] - 0.2126 * 0.5).abs() < 1e-4, "{m:?}");
        assert!(matches!(filters[1], Filter::Blur(s) if s == 10.0));
        assert!(matches!(filters[2], Filter::DropShadow { dx, dy, sigma, argb } if dx == 2.0 && dy == 20.0 && sigma == 2.0 && argb == RED));

        set_filter(&el, "drop-shadow(blue 1px 2px)", false);
        assert!(matches!(el.css_ref().filters[..], [Filter::DropShadow { argb: 0xff00_00ff, dx, dy, .. }] if dx == 1.0 && dy == 2.0));

        set_filter(&el, "blur(-1px)", false);
        assert!(el.css_ref().filters.is_empty(), "an invalid value clears the filter");

        set_filter(&el, "grayscale()", true);
        assert!(el.css_ref().filters.is_empty());
        assert!(matches!(el.css_ref().backdrop[..], [Filter::Matrix(m)] if (m[0] - 0.2126).abs() < 1e-4));
    });
}

#[test]
fn shadows_resolve_lengths_and_colors() {
    on_gtk(|| {
        let el = element();
        unsafe { mason_gtk_css_set_box_shadow(ptr(&el), c("0 4px 1em rgba(0,0,0,0.5), inset 1px 2px 3px 1rem").as_ptr(), RED, 10.0, 20.0) };
        let shadows = el.css_ref().shadows.clone();
        assert_eq!(shadows.len(), 2, "{shadows:?}");
        let (a, b) = (shadows[0], shadows[1]);
        assert!(!a.inset && a.dx == 0.0 && a.dy == 4.0 && a.blur == 10.0 && a.argb == 0x8000_0000, "{a:?}");
        assert!(b.inset && b.dx == 1.0 && b.spread == 20.0 && b.argb == RED, "a shadow without a colour uses currentColor: {b:?}");

        unsafe { mason_gtk_css_set_box_shadow(ptr(&el), c("1px 1px red blue").as_ptr(), RED, 10.0, 20.0) };
        assert!(el.css_ref().shadows.is_empty(), "an invalid value clears the shadows");

        unsafe { mason_gtk_text_set_shadow(ptr(&el), c("1px 2px 3px").as_ptr(), RED, 10.0, 20.0) };
        assert!(matches!(el.css_ref().text_shadows[..], [s] if s.dy == 2.0 && s.blur == 3.0 && s.argb == RED));
        unsafe { mason_gtk_text_set_shadow(ptr(&el), c("inset 1px 2px").as_ptr(), RED, 10.0, 20.0) };
        assert!(el.css_ref().text_shadows.is_empty(), "text shadows take no inset");
    });
}

#[test]
fn transforms_resolve_against_the_box() {
    on_gtk(|| {
        let el = element();
        let set = |value: &str| unsafe { mason_gtk_css_set_transform(ptr(&el), c(value).as_ptr(), 100.0, 40.0, 10.0, 20.0) };
        let near = |m: Option<[f64; 6]>, want: [f64; 6]| m.is_some_and(|m| m.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-4));

        set("translate(50%, 10px) rotate(90deg)");
        assert!(near(el.css_ref().matrix, [0.0, 1.0, -1.0, 0.0, 50.0, 10.0]), "{:?}", el.css_ref().matrix);
        set("scale(2) translateX(1em)");
        assert!(near(el.css_ref().matrix, [2.0, 0.0, 0.0, 2.0, 20.0, 0.0]), "{:?}", el.css_ref().matrix);
        set("matrix(1, 0.2, 0.3, 1, 5, 6)");
        assert!(near(el.css_ref().matrix, [1.0, 0.2, 0.3, 1.0, 5.0, 6.0]), "{:?}", el.css_ref().matrix);

        set("skew(1px)");
        assert!(el.css_ref().matrix.is_none(), "an invalid value clears the transform");
        set("none");
        assert!(el.css_ref().matrix.is_none());
    });
}
