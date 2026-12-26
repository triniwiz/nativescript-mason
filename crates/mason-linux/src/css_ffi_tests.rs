//! The CSS setters native.linux.ts calls, which parse through mason-core.

use crate::css::Filter;
use crate::element::{Element, Kind};
use crate::engine;
use crate::ffi::*;
use crate::gtk_test::on_gtk;
use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use mason_core::css::style_write_keys::property;
use mason_core::css::box_values::LPA_AUTO;
use mason_core::css::decoration::{LINE_THROUGH, OVERLINE, UNDERLINE};
use mason_core::style::StyleKeys;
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
        assert!(matches!(el.css_ref().text_shadows.as_deref(), Some([s]) if s.dy == 2.0 && s.blur == 3.0 && s.argb == RED));
        unsafe { mason_gtk_text_set_shadow(ptr(&el), c("inset 1px 2px").as_ptr(), RED, 10.0, 20.0) };
        assert!(el.css_ref().text_shadows.is_none(), "text shadows take no inset");

        let child = element();
        child.set_parent(&el);
        let set = |el: &Element, css: &str| unsafe { mason_gtk_text_set_shadow(ptr(el), c(css).as_ptr(), RED, 10.0, 20.0) };
        set(&el, "1px 2px 3px");
        assert_eq!(crate::text::text_shadows(&child).len(), 1, "inherited");
        set(&child, "none");
        assert!(crate::text::text_shadows(&child).is_empty(), "none ends it");
        set(&child, "");
        assert_eq!(crate::text::text_shadows(&child).len(), 1, "inherited again");
        child.unparent();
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

fn f32_at(buf: &[u8], key: StyleKeys) -> f32 {
    let at = key as usize;
    f32::from_le_bytes(buf[at..at + 4].try_into().unwrap())
}

fn u32_at(buf: &[u8], key: StyleKeys) -> u32 {
    let at = key as usize;
    u32::from_le_bytes(buf[at..at + 4].try_into().unwrap())
}

pub fn apply_style(w: *mut gtk::ffi::GtkWidget, foreign: bool, property: u8, value: &str) -> bool {
    unsafe { mason_gtk_css_apply_style(w, foreign, property as u32, c(value).as_ptr(), 10.0, 20.0) }
}

#[test]
fn box_shorthands_write_the_style_buffer() {
    on_gtk(|| {
        let el = element();
        let style = || engine::style(&el.node());
        let at = StyleKeys::FONT_COLOR as usize;
        engine::style_mut(&el.node())[at..at + 4].copy_from_slice(&RED.to_le_bytes());

        assert!(apply_style(ptr(&el), false, property::PADDING, "4px 1em"));
        assert_eq!(f32_at(style(), StyleKeys::PADDING_LEFT_VALUE), 10.0);
        assert!(apply_style(ptr(&el), false, property::MARGIN, "1px auto 2rem 10%"));
        assert_eq!(style()[StyleKeys::MARGIN_RIGHT_TYPE as usize], LPA_AUTO as u8);
        assert_eq!(f32_at(style(), StyleKeys::MARGIN_BOTTOM_VALUE), 40.0);

        assert!(apply_style(ptr(&el), false, property::BORDER_LEFT, "3px dashed currentColor"));
        assert_eq!(f32_at(style(), StyleKeys::BORDER_LEFT_VALUE), 3.0);
        assert_eq!(u32_at(style(), StyleKeys::BORDER_LEFT_COLOR), RED);
        assert!(!apply_style(ptr(&el), false, property::BORDER_LEFT, "3px 4px solid"), "an invalid value is rejected");
        assert_eq!(f32_at(style(), StyleKeys::BORDER_LEFT_VALUE), 3.0, "and leaves the buffer as it was");

        assert!(apply_style(ptr(&el), false, property::BORDER_RADIUS, "8px 12px / 4px"));
        assert_eq!(f32_at(style(), StyleKeys::BORDER_RADIUS_TOP_RIGHT_X_VALUE), 12.0);
        assert_eq!(f32_at(style(), StyleKeys::BORDER_RADIUS_TOP_LEFT_Y_VALUE), 4.0, "vertical radii after the slash");

        let label = gtk::Label::new(None);
        let widget: *mut gtk::ffi::GtkWidget = label.upcast_ref::<gtk::Widget>().to_glib_none().0;
        assert!(apply_style(widget, true, property::PADDING, "6px"));
        assert_eq!(f32_at(engine::style(&crate::element::foreign_leaf(label.upcast_ref())), StyleKeys::PADDING_LEFT_VALUE), 6.0);
    });
}

#[test]
fn decorations_and_border_sides_write_the_style_buffer() {
    on_gtk(|| {
        let el = element();
        let style = || engine::style(&el.node());
        let byte = |key: StyleKeys| style()[key as usize];

        assert!(apply_style(ptr(&el), false, property::TEXT_DECORATION, "underline wavy rgb(0 0 255)"));
        assert_eq!((byte(StyleKeys::DECORATION_LINE), byte(StyleKeys::DECORATION_STYLE)), (UNDERLINE, 4));
        assert_eq!(u32_at(style(), StyleKeys::DECORATION_COLOR), 0xff00_00ff);
        assert!(apply_style(ptr(&el), false, property::TEXT_DECORATION_LINE, "overline line-through"));
        assert_eq!(byte(StyleKeys::DECORATION_LINE), OVERLINE | LINE_THROUGH);
        assert_eq!(byte(StyleKeys::DECORATION_STYLE), 4, "a longhand writes only itself");
        assert!(!apply_style(ptr(&el), false, property::TEXT_DECORATION_LINE, "underline none"));

        assert!(apply_style(ptr(&el), false, property::BORDER_COLOR, "red green blue"));
        assert_eq!(u32_at(style(), StyleKeys::BORDER_TOP_COLOR), RED);
        assert_eq!(u32_at(style(), StyleKeys::BORDER_LEFT_COLOR), 0xff00_8000, "the left side repeats the right");
        assert!(apply_style(ptr(&el), false, property::BORDER_STYLE, "solid dashed"));
        assert_eq!((byte(StyleKeys::BORDER_TOP_STYLE), byte(StyleKeys::BORDER_LEFT_STYLE)), (4, 3));
        assert!(apply_style(ptr(&el), false, property::BORDER_WIDTH, "1px 2em"));
        assert_eq!(f32_at(style(), StyleKeys::BORDER_RIGHT_VALUE), 20.0);
    });
}

#[test]
fn inline_declarations_write_the_style_buffer() {
    on_gtk(|| {
        let el = element();
        let style = || engine::style(&el.node());
        let block = "display: flex; padding: 4px 1em; color: rgb(0 0 255); border-left: 2px solid currentColor; background-color: red; font-family: serif";
        let out = unsafe { std::ffi::CStr::from_ptr(mason_gtk_css_apply_declarations(ptr(&el), c(block).as_ptr(), 10.0, 20.0)) }.to_str().unwrap().to_owned();
        let (state, rest) = out.split_once('\u{1d}').expect("state, then the rest");
        let words: Vec<u32> = state.split(',').map(|w| w.parse().unwrap()).collect();
        let bits = words.iter().enumerate().fold(0u128, |acc, (i, w)| acc | (*w as u128) << (32 * i));
        assert!(bits & mason_core::style::StateKeys::PADDING.bits() != 0, "{words:?}");
        assert_eq!(rest, "background-color\u{1f}red\u{1e}font-family\u{1f}serif");
        assert_eq!(f32_at(style(), StyleKeys::PADDING_LEFT_VALUE), 10.0);
        assert_eq!(u32_at(style(), StyleKeys::FONT_COLOR), 0xff00_00ff);
        assert_eq!(u32_at(style(), StyleKeys::BORDER_LEFT_COLOR), 0xff00_00ff, "currentColor is the color set earlier in the block");

        let label = gtk::Label::new(None);
        let widget: *mut gtk::ffi::GtkWidget = label.upcast_ref::<gtk::Widget>().to_glib_none().0;
        let out = unsafe { std::ffi::CStr::from_ptr(mason_gtk_css_apply_declarations(widget, c(block).as_ptr(), 10.0, 20.0)) };
        assert!(out.to_bytes().is_empty(), "a plain widget is left to the caller");
    });
}

#[test]
fn positions_and_text_values_write_the_style_buffer() {
    on_gtk(|| {
        let el = element();
        let style = || engine::style(&el.node());
        let byte = |key: StyleKeys| style()[key as usize];

        assert!(apply_style(ptr(&el), false, property::TRANSFORM_ORIGIN, "right 1em"));
        assert_eq!((byte(StyleKeys::TRANSFORM_ORIGIN_X_TYPE), f32_at(style(), StyleKeys::TRANSFORM_ORIGIN_X_VALUE)), (1, 100.0));
        assert_eq!((byte(StyleKeys::TRANSFORM_ORIGIN_Y_TYPE), f32_at(style(), StyleKeys::TRANSFORM_ORIGIN_Y_VALUE)), (0, 10.0));
        assert!(apply_style(ptr(&el), false, property::OBJECT_POSITION, "-4px top"));
        assert_eq!((byte(StyleKeys::OBJECT_POSITION_X_TYPE), f32_at(style(), StyleKeys::OBJECT_POSITION_X_VALUE)), (0, -4.0));
        assert!(apply_style(ptr(&el), false, property::TEXT_INDENT, "2em hanging"));
        assert_eq!(f32_at(style(), StyleKeys::TEXT_INDENT), 20.0, "GTK lengths are logical px");
        assert!(apply_style(ptr(&el), false, property::WORD_SPACING, "1rem"));
        assert_eq!(f32_at(style(), StyleKeys::WORD_SPACING), 20.0);
        assert!(apply_style(ptr(&el), false, property::FONT_STRETCH, "condensed"));
        assert_eq!(u32_at(style(), StyleKeys::FONT_STRETCH), 7500);
        assert!(apply_style(ptr(&el), false, property::FONT_VARIANT_NUMERIC, "tabular-nums slashed-zero"));
        assert_ne!(byte(StyleKeys::FONT_VARIANT_NUMERIC), 0);

        let before = style().to_vec();
        for (prop, css) in [(property::TRANSFORM_ORIGIN, "1px 2px 3%"), (property::FONT_STRETCH, "-5%"), (property::WORD_SPACING, "red")] {
            apply_style(ptr(&el), false, prop, css);
        }
        assert!(style() == &before[..], "invalid values are ignored");
    });
}
