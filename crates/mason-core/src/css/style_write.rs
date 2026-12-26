//! Values mason-core parses straight into a node's style buffer, by `StyleWrite` property code.

use super::box_values::{self, BoxBasis};
use super::decoration;
use super::outline;
use super::scroll_snap;
use super::space;
use super::style_write_keys::property;
use super::table;
use crate::style::arena::STYLE_BUFFER_SIZE;
use crate::style::StyleKeys;

/// Parses `css` for the property code and writes it into `buf`, a node's style buffer.
/// An invalid value leaves `buf` untouched and returns false. `currentColor` is `current_argb`
/// except in `text-decoration`, which stores it as unset so it follows the text color.
pub fn apply(prop: u8, css: &str, basis: &BoxBasis, current_argb: u32, buf: &mut [u8]) -> bool {
    if buf.len() < STYLE_BUFFER_SIZE {
        return false;
    }
    match prop {
        property::TEXT_DECORATION..=property::TEXT_DECORATION_THICKNESS => decoration::apply(prop, css, basis, buf),
        property::TRANSFORM_ORIGIN..=property::FLEX_BASIS => {
            let name = match prop {
                property::TRANSFORM_ORIGIN => "transform-origin",
                property::OBJECT_POSITION => "object-position",
                property::TEXT_INDENT => "text-indent",
                property::WORD_SPACING => "word-spacing",
                property::FONT_STRETCH => "font-stretch",
                property::FIT_TOLERANCE => "fit-tolerance",
                property::WIDTH => "width",
                property::HEIGHT => "height",
                property::MIN_WIDTH => "min-width",
                property::MIN_HEIGHT => "min-height",
                property::MAX_WIDTH => "max-width",
                property::MAX_HEIGHT => "max-height",
                property::TOP => "top",
                property::RIGHT => "right",
                property::BOTTOM => "bottom",
                property::LEFT => "left",
                property::MARGIN_TOP => "margin-top",
                property::MARGIN_RIGHT => "margin-right",
                property::MARGIN_BOTTOM => "margin-bottom",
                property::MARGIN_LEFT => "margin-left",
                property::PADDING_TOP => "padding-top",
                property::PADDING_RIGHT => "padding-right",
                property::PADDING_BOTTOM => "padding-bottom",
                property::PADDING_LEFT => "padding-left",
                property::ROW_GAP => "row-gap",
                property::COLUMN_GAP => "column-gap",
                property::FLEX_BASIS => "flex-basis",
                _ => "font-variant-numeric",
            };
            super::declarations::apply_property(name, css, basis, current_argb, buf)
        }
        property::OUTLINE..=property::OUTLINE_OFFSET => outline::apply(prop, css, basis, buf),
        property::SCROLL_SNAP_TYPE..=property::SCROLL_MARGIN_LEFT => {
            scroll_snap::apply(prop, css, basis, buf)
        }
        property::BORDER_COLLAPSE..=property::TABLE_LAYOUT => table::apply(prop, css, basis, buf),
        property::PERSPECTIVE..=property::BACKFACE_VISIBILITY => space::apply(prop, css, basis, buf),
        _ => box_values::apply(prop, css, basis, current_argb, buf),
    }
}

pub(super) fn put_u8(buf: &mut [u8], at: StyleKeys, v: u8) {
    buf[at as usize] = v;
}

pub(super) fn put_i8(buf: &mut [u8], at: StyleKeys, v: i8) {
    buf[at as usize] = v as u8;
}

pub(super) fn put_f32(buf: &mut [u8], at: StyleKeys, v: f32) {
    let at = at as usize;
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

pub(super) fn put_u32(buf: &mut [u8], at: StyleKeys, v: u32) {
    let at = at as usize;
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
