use crate::utils::{
    align_content_from_enum, align_items_from_enum, align_self_from_enum, box_sizing_from_enum,
    direction_from_enum, display_from_enum, flex_direction_from_enum, flex_wrap_from_enum,
    grid_auto_flow_from_enum, justify_content_from_enum, overflow_from_enum, position_from_enum,
    text_align_from_enum,
};
use taffy::geometry::Point;

use crate::style::StyleKeys;
use crate::Style;
use taffy::style::{
    LengthPercentage, LengthPercentageAuto, MinTrackSizingFunction, TrackSizingFunction,
};
use taffy::style_helpers::{
    FromLength, FromPercent, TaffyAuto, TaffyFitContent, TaffyMaxContent, TaffyMinContent,
};
use taffy::{CalcHandle, CompactLength, Dimension, MaxTrackSizingFunction, Rect, Size};

// <style-keys:codes> generated from tools/scripts/style-keys/style-keys.schema, run `npm run gen:style-keys`
pub const CALC_TYPE: i8 = 10;            // calc() mixing % with a length: VALUE is the percent (a fraction), *_CALC_LENGTH the length
pub const DISPLAY_MODE_CONTENTS: i8 = 4; // display: contents
pub const TABLE_PART_TABLE: i8 = 1;
pub const TABLE_PART_HEADER_GROUP: i8 = 2;
pub const TABLE_PART_ROW_GROUP: i8 = 3;
pub const TABLE_PART_FOOTER_GROUP: i8 = 4;
pub const TABLE_PART_ROW: i8 = 5;
pub const TABLE_PART_CELL: i8 = 6;
pub const TABLE_PART_CAPTION: i8 = 7;
pub const TABLE_PART_COLUMN: i8 = 8;
pub const TABLE_PART_COLUMN_GROUP: i8 = 9;
pub const TABLE_COLLAPSE: i8 = 1;       // border-collapse: collapse
pub const TABLE_CAPTION_BOTTOM: i8 = 2; // caption-side: bottom
pub const TABLE_FIXED: i8 = 4;          // table-layout: fixed
pub const TABLE_CELLS_MIDDLE: i8 = 8;   // cells without a vertical-align are centred, as in an HTML table
pub const OUTLINE_STYLE_AUTO: i8 = 1;
pub const OUTLINE_STYLE_NONE: i8 = 10; // written by the author; 0 is unset and keeps the focus ring
pub const SCROLL_SNAP_X: i8 = 1;
pub const SCROLL_SNAP_Y: i8 = 2;
pub const SCROLL_SNAP_BOTH: i8 = 3;
pub const SCROLL_SNAP_BLOCK: i8 = 4;
pub const SCROLL_SNAP_INLINE: i8 = 5;
pub const SCROLL_SNAP_MANDATORY: i8 = 16;
pub const STACKING_Z_INDEX: i8 = 1;    // a z-index other than auto
pub const STACKING_ISOLATE: i8 = 2;    // isolation: isolate
pub const CONTAIN_INLINE_SIZE: i8 = 1; // its content doesn't set its width
pub const CONTAIN_BLOCK_SIZE: i8 = 2;  // nor its height
pub const SPACE_PRESERVE: i8 = 1;      // transform-style: preserve-3d
pub const SPACE_HIDDEN_BACK: i8 = 2;   // backface-visibility: hidden
pub const SPACE_ORIGIN: i8 = 4;        // perspective-origin is set
pub const SPACE_TRANSFORMED: i8 = 8;   // has a transform, set by the platform
// </style-keys:codes>

/// A percentage and a length packed into a calc handle. Taffy keeps its tag in the low 3 bits, so
/// the percentage is rounded to 20 mantissa bits (well under 1/64 px at any real size).
#[inline(always)]
pub fn calc_handle(percent: f32, length: f32) -> CalcHandle {
    let rounded = percent.to_bits().wrapping_add(4) & !0x7;
    // The handle must be non-zero.
    let low = if rounded == 0 && length.to_bits() == 0 { 0x8 } else { rounded };
    CalcHandle::from_bits(((length.to_bits() as u64) << 32) | low as u64)
}

/// The (percentage, length) a [`calc_handle`] holds.
#[inline(always)]
pub fn calc_parts(handle: CalcHandle) -> (f32, f32) {
    let bits = handle.to_bits();
    (f32::from_bits(bits as u32 & !0x7), f32::from_bits((bits >> 32) as u32))
}

/// A calc value against `basis`: taffy's `resolve_calc_value` and every resolve outside it.
#[inline(always)]
pub fn resolve_calc(handle: CalcHandle, basis: f32) -> f32 {
    let (percent, length) = calc_parts(handle);
    resolve_calc_slot(percent, length, basis)
}

/// As [`resolve_calc`] from a slot's value and `*_CALC_LENGTH`. A NaN length marks an expression
/// in the math table, with the value as its number.
#[inline(always)]
pub fn resolve_calc_slot(value: f32, length: f32, basis: f32) -> f32 {
    if length.is_nan() {
        return crate::css::math::resolve(value as u32, basis);
    }
    value * basis + length
}

/// The length part of a calc value, 0 for any other value.
#[inline(always)]
pub fn calc_length(raw: CompactLength) -> f32 {
    if raw.is_plain_calc() {
        calc_parts(raw.calc_value()).1
    } else {
        0.0
    }
}

#[inline(always)]
fn calc_format(raw: CompactLength) -> String {
    let (percent, length) = calc_parts(raw.calc_value());
    if length.is_nan() {
        return std::format!("math({percent})");
    }
    std::format!("calc({:?}% + {:?})", percent * 100.0, length)
}

#[inline(always)]
#[track_caller]
pub fn length_percentage_auto_from_slot(value_type: i8, value: f32, data: &[u8], calc: StyleKeys) -> LengthPercentageAuto {
    if value_type == CALC_TYPE {
        return LengthPercentageAuto::calc(calc_handle(value, get_style_data_f32(data, calc)));
    }
    length_percentage_auto_from_type_value(value_type, value)
}

#[inline(always)]
#[track_caller]
pub fn length_percentage_from_slot(value_type: i8, value: f32, data: &[u8], calc: StyleKeys) -> LengthPercentage {
    if value_type == CALC_TYPE {
        return LengthPercentage::calc(calc_handle(value, get_style_data_f32(data, calc)));
    }
    length_percentage_from_type_value(value_type, value)
}

#[inline(always)]
#[track_caller]
pub fn dimension_from_slot(value_type: i8, value: f32, data: &[u8], calc: StyleKeys) -> Dimension {
    if value_type == CALC_TYPE {
        return Dimension::calc(calc_handle(value, get_style_data_f32(data, calc)));
    }
    dimension_from_type_value(value_type, value)
}

#[inline(always)]
#[track_caller]
pub fn length_percentage_auto_from_type_value(value_type: i8, value: f32) -> LengthPercentageAuto {
    match value_type {
        0 => LengthPercentageAuto::auto(),
        1 => LengthPercentageAuto::length(value),
        2 => LengthPercentageAuto::percent(value),
        // A calc() read without its length keeps the percentage.
        CALC_TYPE => LengthPercentageAuto::percent(value),
        _ => unreachable!(),
    }
}

#[inline(always)]
pub fn length_percentage_auto_to_type_value(value: LengthPercentageAuto) -> (i8, f32) {
    if value.is_auto() {
        return (0, 0.0);
    }
    let raw = value.into_raw();
    if raw.is_plain_calc() {
        return (CALC_TYPE, calc_parts(raw.calc_value()).0);
    }
    match raw.tag() {
        CompactLength::LENGTH_TAG => (1, raw.value()),
        CompactLength::PERCENT_TAG => (2, raw.value()),
        _ => unreachable!(),
    }
}

#[inline(always)]
pub fn length_percentage_auto_to_format_type_value(value: LengthPercentageAuto) -> String {
    if value.is_auto() {
        return "auto".to_string();
    }
    let raw = value.into_raw();
    if raw.is_plain_calc() {
        return calc_format(raw);
    }
    match raw.tag() {
        CompactLength::LENGTH_TAG => std::format!("{:?}", raw.value()),
        CompactLength::PERCENT_TAG => std::format!("{:?}%", raw.value()),
        _ => unreachable!(),
    }
}

#[inline(always)]
pub fn length_percentage_to_type_value(value: LengthPercentage) -> (i8, f32) {
    let raw = value.into_raw();
    if raw.is_plain_calc() {
        return (CALC_TYPE, calc_parts(raw.calc_value()).0);
    }
    match raw.tag() {
        CompactLength::LENGTH_TAG => (0, raw.value()),
        CompactLength::PERCENT_TAG => (1, raw.value()),
        _ => unreachable!(),
    }
}

#[inline(always)]
pub fn length_percentage_to_format_type_value(value: LengthPercentage) -> String {
    let raw = value.into_raw();
    if raw.is_plain_calc() {
        return calc_format(raw);
    }
    match raw.tag() {
        CompactLength::LENGTH_TAG => std::format!("{:?}", raw.value()),
        CompactLength::PERCENT_TAG => std::format!("{:?}%", raw.value()),
        _ => unreachable!(),
    }
}

#[inline(always)]
#[track_caller]
pub fn length_percentage_from_type_value(value_type: i8, value: f32) -> LengthPercentage {
    match value_type {
        0 => LengthPercentage::length(value),
        1 => LengthPercentage::percent(value),
        CALC_TYPE => LengthPercentage::percent(value),
        _ => unreachable!(),
    }
}

#[inline(always)]
#[track_caller]
pub fn dimension_from_type_value(value_type: i8, value: f32) -> Dimension {
    // todo handle calc when supported
    match value_type {
        0 => Dimension::auto(),
        1 => Dimension::length(value),
        2 => Dimension::percent(value),
        3 => Dimension::min_content(),
        4 => Dimension::max_content(),
        5 => Dimension::fit_content(),
        6 => Dimension::fit_content_px(value),
        7 => Dimension::fit_content_percent(value),
        8 => Dimension::stretch(),
        9 => Dimension::content(),
        CALC_TYPE => Dimension::percent(value),
        _ => unreachable!(),
    }
}

#[inline(always)]
pub fn dimension_to_type_value(value: Dimension) -> (i8, f32) {
    if value.is_auto() {
        return (0, 0.0);
    }
    let raw = value.into_raw();
    if raw.is_plain_calc() {
        return (CALC_TYPE, calc_parts(raw.calc_value()).0);
    }
    match raw.tag() {
        CompactLength::LENGTH_TAG => (1, raw.value()),
        CompactLength::PERCENT_TAG => (2, raw.value()),
        CompactLength::MIN_CONTENT_TAG => (3, 0.0),
        CompactLength::MAX_CONTENT_TAG => (4, 0.0),
        CompactLength::FIT_CONTENT_KEYWORD_TAG => (5, 0.0),
        CompactLength::FIT_CONTENT_PX_TAG => (6, raw.value()),
        CompactLength::FIT_CONTENT_PERCENT_TAG => (7, raw.value()),
        CompactLength::STRETCH_TAG => (8, 0.0),
        CompactLength::CONTENT_TAG => (9, 0.0),
        _ => unreachable!(),
    }
}

#[inline(always)]
pub fn dimension_to_format_type_value(value: Dimension) -> String {
    if value.is_auto() {
        return "auto".to_string();
    }
    let raw = value.into_raw();
    if raw.is_plain_calc() {
        return calc_format(raw);
    }
    match raw.tag() {
        CompactLength::LENGTH_TAG => std::format!("{:?}", raw.value()),
        CompactLength::PERCENT_TAG => std::format!("{:?}%", raw.value()),
        CompactLength::MIN_CONTENT_TAG => "min-content".to_string(),
        CompactLength::MAX_CONTENT_TAG => "max-content".to_string(),
        CompactLength::FIT_CONTENT_KEYWORD_TAG => "fit-content".to_string(),
        CompactLength::FIT_CONTENT_PX_TAG => std::format!("fit-content({:?})", raw.value()),
        CompactLength::FIT_CONTENT_PERCENT_TAG => std::format!("fit-content({:?}%)", raw.value()),
        CompactLength::STRETCH_TAG => "stretch".to_string(),
        CompactLength::CONTENT_TAG => "content".to_string(),
        _ => unreachable!(),
    }
}

pub const fn dimension_with_auto(t: i8, v: f32) -> LengthPercentageAuto {
    match t {
        0 => LengthPercentageAuto::AUTO,
        1 => LengthPercentageAuto::length(v),
        2 => LengthPercentageAuto::percent(v),
        _ => panic!(),
    }
}

const fn dimension(t: i8, v: f32) -> LengthPercentage {
    match t {
        0 => LengthPercentage::length(v),
        1 => LengthPercentage::percent(v),
        _ => panic!(),
    }
}

pub fn min_max_from_values(
    min_type: i8,
    min_value: f32,
    max_type: i8,
    max_value: f32,
) -> TrackSizingFunction {
    TrackSizingFunction {
        min: match min_type {
            0 => MinTrackSizingFunction::AUTO,
            1 => MinTrackSizingFunction::MIN_CONTENT,
            2 => MinTrackSizingFunction::MAX_CONTENT,
            3 => MinTrackSizingFunction::from_length(min_value),
            4 => MinTrackSizingFunction::from_percent(min_value),
            _ => panic!(),
        },
        max: match max_type {
            0 => MaxTrackSizingFunction::AUTO,
            1 => MaxTrackSizingFunction::MIN_CONTENT,
            2 => MaxTrackSizingFunction::MAX_CONTENT,
            3 => MaxTrackSizingFunction::from_length(max_value),
            4 => MaxTrackSizingFunction::from_percent(max_value),
            5 => MaxTrackSizingFunction::fr(max_value),
            6 => MaxTrackSizingFunction::fit_content(LengthPercentage::length(max_value)),
            7 => MaxTrackSizingFunction::fit_content(LengthPercentage::percent(max_value)),
            _ => panic!(),
        },
    }
}

pub fn set_inset_lrtb(
    style: &mut Style,
    left: LengthPercentageAuto,
    right: LengthPercentageAuto,
    top: LengthPercentageAuto,
    bottom: LengthPercentageAuto,
) {
    style.set_inset(Rect {
        left,
        right,
        top,
        bottom,
    });
}

pub fn set_margin_lrtb(
    style: &mut Style,
    left: LengthPercentageAuto,
    right: LengthPercentageAuto,
    top: LengthPercentageAuto,
    bottom: LengthPercentageAuto,
) {
    style.set_margin(Rect {
        left,
        right,
        top,
        bottom,
    });
}

pub fn set_padding_lrtb(
    style: &mut Style,
    left: LengthPercentage,
    right: LengthPercentage,
    top: LengthPercentage,
    bottom: LengthPercentage,
) {
    style.set_padding(Rect {
        left,
        right,
        top,
        bottom,
    });
}

pub fn set_border_lrtb(
    style: &mut Style,
    left: LengthPercentage,
    right: LengthPercentage,
    top: LengthPercentage,
    bottom: LengthPercentage,
) {
    style.set_border(Rect {
        left,
        right,
        top,
        bottom,
    });
}

pub fn set_aspect_ratio(style: &mut Style, ratio: Option<f32>) {
    style.set_aspect_ratio(ratio);
}

#[allow(clippy::too_many_arguments)]
pub fn update_from_ffi(
    style: &mut Style,
    display: i8,
    position: i8,
    direction: i8,
    flex_direction: i8,
    flex_wrap: i8,
    _overflow: i8,
    align_items: i8,
    align_self: i8,
    align_content: i8,
    justify_items: i8,
    justify_self: i8,
    justify_content: i8,
    inset_left_type: i8,
    inset_left_value: f32,
    inset_right_type: i8,
    inset_right_value: f32,
    inset_top_type: i8,
    inset_top_value: f32,
    inset_bottom_type: i8,
    inset_bottom_value: f32,
    margin_left_type: i8,
    margin_left_value: f32,
    margin_right_type: i8,
    margin_right_value: f32,
    margin_top_type: i8,
    margin_top_value: f32,
    margin_bottom_type: i8,
    margin_bottom_value: f32,
    padding_left_type: i8,
    padding_left_value: f32,
    padding_right_type: i8,
    padding_right_value: f32,
    padding_top_type: i8,
    padding_top_value: f32,
    padding_bottom_type: i8,
    padding_bottom_value: f32,
    border_left_type: i8,
    border_left_value: f32,
    border_right_type: i8,
    border_right_value: f32,
    border_top_type: i8,
    border_top_value: f32,
    border_bottom_type: i8,
    border_bottom_value: f32,
    flex_grow: f32,
    flex_shrink: f32,
    flex_basis_type: i8,
    flex_basis_value: f32,
    width_type: i8,
    width_value: f32,
    height_type: i8,
    height_value: f32,
    min_width_type: i8,
    min_width_value: f32,
    min_height_type: i8,
    min_height_value: f32,
    max_width_type: i8,
    max_width_value: f32,
    max_height_type: i8,
    max_height_value: f32,
    gap_row_type: i8,
    gap_row_value: f32,
    gap_column_type: i8,
    gap_column_value: f32,
    aspect_ratio: f32,
    grid_auto_rows: Option<&str>,
    grid_auto_columns: Option<&str>,
    grid_auto_flow: i8,
    grid_column: Option<&str>,
    grid_column_start: Option<&str>,
    grid_column_end: Option<&str>,
    grid_row: Option<&str>,
    grid_row_start: Option<&str>,
    grid_row_end: Option<&str>,
    grid_template_rows: Option<&str>,
    grid_template_columns: Option<&str>,
    overflow_x: i8,
    overflow_y: i8,
    scrollbar_width: f32,
    text_align: i8,
    box_sizing: i8,
    grid_area: Option<&str>,
    grid_template_areas: Option<&str>,
) {
    if let Some(display) = display_from_enum(display) {
        style.set_display(display);
    }

    if let Some(position) = position_from_enum(position) {
        style.set_position(position);
    }

    if let Some(direction) = direction_from_enum(direction) {
        style.set_direction(direction);
    }

    if let Some(flex_direction) = flex_direction_from_enum(flex_direction) {
        style.set_flex_direction(flex_direction);
    }

    if let Some(flex_wrap) = flex_wrap_from_enum(flex_wrap) {
        style.set_flex_wrap(flex_wrap);
    }

    style.set_scrollbar_width(scrollbar_width);

    if let Some(overflow) = overflow_from_enum(_overflow) {
        style.set_overflow(Point {
            x: overflow,
            y: overflow,
        })
    }

    if let Some(overflow_x) = overflow_from_enum(overflow_x) {
        style.set_overflow_x(overflow_x);
    }

    if let Some(overflow_y) = overflow_from_enum(overflow_y) {
        style.set_overflow_y(overflow_y);
    }

    if align_items == -1 {
        style.set_align_items(None);
    } else if let Some(align_items) = align_items_from_enum(align_items) {
        style.set_align_items(Some(align_items));
    }

    if align_self == -1 {
        style.set_align_self(None);
    } else if let Some(align_self) = align_self_from_enum(align_self) {
        style.set_align_self(Some(align_self));
    }

    if align_content == -1 {
        style.set_align_content(None);
    } else if let Some(align_content) = align_content_from_enum(align_content) {
        style.set_align_content(Some(align_content));
    }

    if justify_items == -1 {
        style.set_justify_items(None);
    } else if let Some(justify_items) = align_items_from_enum(justify_items) {
        style.set_justify_items(Some(justify_items));
    }

    if justify_self == -1 {
        style.set_justify_self(None);
    } else if let Some(justify_self) = align_self_from_enum(justify_self) {
        style.set_justify_self(Some(justify_self));
    }

    if justify_content == -1 {
        style.set_justify_content(None);
    } else if let Some(justify_content) = justify_content_from_enum(justify_content) {
        style.set_justify_content(Some(justify_content));
    }

    style.set_inset(Rect {
        left: dimension_with_auto(inset_left_type, inset_left_value),
        top: dimension_with_auto(inset_top_type, inset_top_value),
        bottom: dimension_with_auto(inset_bottom_type, inset_bottom_value),
        right: dimension_with_auto(inset_right_type, inset_right_value),
    });

    style.set_margin(Rect {
        left: dimension_with_auto(margin_left_type, margin_left_value),
        right: dimension_with_auto(margin_right_type, margin_right_value),
        top: dimension_with_auto(margin_top_type, margin_top_value),
        bottom: dimension_with_auto(margin_bottom_type, margin_bottom_value),
    });

    style.set_padding(Rect {
        left: dimension(padding_left_type, padding_left_value),
        right: dimension(padding_right_type, padding_right_value),
        top: dimension(padding_top_type, padding_top_value),
        bottom: dimension(padding_bottom_type, padding_bottom_value),
    });

    style.set_border(Rect {
        left: dimension(border_left_type, border_left_value),
        right: dimension(border_right_type, border_right_value),
        top: dimension(border_top_type, border_top_value),
        bottom: dimension(border_bottom_type, border_bottom_value),
    });

    // width = column-gap, height = row-gap
    style.set_gap(Size {
        width: dimension(gap_column_type, gap_column_value),
        height: dimension(gap_row_type, gap_row_value),
    });
    style.set_flex_grow(flex_grow);
    style.set_flex_shrink(flex_shrink);

    style.set_flex_basis(dimension_with_auto(flex_basis_type, flex_basis_value).into());

    style.set_size(Size {
        width: dimension_with_auto(width_type, width_value).into(),
        height: dimension_with_auto(height_type, height_value).into(),
    });

    style.set_min_size(Size {
        width: dimension_with_auto(min_width_type, min_width_value).into(),
        height: dimension_with_auto(min_height_type, min_height_value).into(),
    });

    style.set_max_size(Size {
        width: dimension_with_auto(max_width_type, max_width_value).into(),
        height: dimension_with_auto(max_height_type, max_height_value).into(),
    });

    style.set_aspect_ratio(if f32::is_nan(aspect_ratio) {
        None
    } else {
        Some(aspect_ratio)
    });

    if let Some(area) = grid_area {
        style.set_grid_area(area);
    }

    if let Some(grid_template_rows) = grid_template_rows {
        style.set_grid_template_rows_css(grid_template_rows);
    }

    if let Some(grid_template_columns) = grid_template_columns {
        style.set_grid_template_columns_css(grid_template_columns);
    }

    if let Some(grid_auto_rows) = grid_auto_rows {
        style.set_grid_auto_rows_css(grid_auto_rows);
    }

    if let Some(grid_auto_columns) = grid_auto_columns {
        style.set_grid_auto_columns_css(grid_auto_columns);
    }

    if let Some(grid_auto_flow) = grid_auto_flow_from_enum(grid_auto_flow) {
        style.set_grid_auto_flow(grid_auto_flow);
    }

    if let Some(grid_row) = grid_row {
        style.set_grid_row_css(grid_row)
    }

    if let Some(start) = grid_row_start {
        style.set_grid_row_start_css(start)
    }

    if let Some(end) = grid_row_end {
        style.set_grid_row_end_css(end)
    }

    if let Some(grid_column) = grid_column {
        style.set_grid_column_css(grid_column)
    }

    if let Some(start) = grid_column_start {
        style.set_grid_column_start_css(start)
    }

    if let Some(end) = grid_column_end {
        style.set_grid_column_end_css(end)
    }

    if let Some(text_align) = text_align_from_enum(text_align) {
        style.set_text_align(text_align);
    }

    if let Some(box_sizing) = box_sizing_from_enum(box_sizing) {
        style.set_box_sizing(box_sizing);
    }

    if let Some(areas) = grid_template_areas {
        style.set_grid_template_areas_css(areas)
    }
}

#[inline(always)]
pub(crate) fn set_style_data_i32(style: &mut [u8], position: StyleKeys, value: i32) {
    let offset = position as usize;
    unsafe {
        let ptr = style.as_mut_ptr().add(offset) as *mut i32;
        ptr.write_unaligned(value.to_le());
    }
}

#[inline(always)]
pub(crate) fn set_style_data_u32(style: &mut [u8], position: StyleKeys, value: u32) {
    let offset = position as usize;

    unsafe {
        let ptr = style.as_mut_ptr().add(offset) as *mut u32;
        ptr.write_unaligned(value.to_le());
    }
}

#[inline(always)]
pub(crate) fn set_style_data_f32(style: &mut [u8], position: StyleKeys, value: f32) {
    let offset = position as usize;
    unsafe {
        let ptr = style.as_mut_ptr().add(offset) as *mut u32;
        ptr.write_unaligned(value.to_bits().to_le());
    }
}

#[inline(always)]
pub(crate) fn get_style_data_i32(style: &[u8], position: StyleKeys) -> i32 {
    let offset = position as usize;
    let ptr: [u8; 4] = <[u8; 4]>::try_from(&style[offset..offset + 4]).unwrap();

    if cfg!(target_endian = "little") {
        i32::from_le_bytes(ptr)
    } else {
        i32::from_be_bytes(ptr)
    }
}

#[inline(always)]
pub(crate) fn get_style_data_f32(style: &[u8], position: StyleKeys) -> f32 {
    let offset = position as usize;
    unsafe {
        let ptr = style.as_ptr().add(offset) as *const u32;
        f32::from_bits(u32::from_le(ptr.read_unaligned()))
    }
}

#[inline(always)]
pub(crate) fn set_style_data_bool(style: &mut [u8], position: StyleKeys, value: bool) {
    unsafe {
        *style.as_mut_ptr().add(position as usize) = value as u8;
    }
}

#[inline(always)]
pub(crate) fn get_style_data_bool(style: &[u8], position: StyleKeys) -> bool {
    unsafe { *style.as_ptr().add(position as usize) != 0 }
}

#[inline(always)]
pub(crate) fn set_style_data_u8(style: &mut [u8], position: StyleKeys, value: u8) {
    unsafe { *style.as_mut_ptr().add(position as usize) = value }
}

#[inline(always)]
pub(crate) fn get_style_data_u8(style: &[u8], position: StyleKeys) -> u8 {
    unsafe { *style.as_ptr().add(position as usize) }
}

#[inline(always)]
pub(crate) fn set_style_data_i8(style: &mut [u8], position: StyleKeys, value: i8) {
    unsafe { *style.as_mut_ptr().add(position as usize) = value as u8 }
}

#[inline(always)]
pub(crate) fn get_style_data_i8(style: &[u8], position: StyleKeys) -> i8 {
    unsafe { *style.as_ptr().add(position as usize) as i8 }
}

#[inline(always)]
pub(crate) fn set_style_data_i8_raw(style: &mut [u8], position: usize, value: i8) {
    unsafe { *style.as_mut_ptr().add(position) = value as u8 };
}

#[inline(always)]
pub(crate) fn get_style_data_i8_raw(style: &[u8], position: usize) -> i8 {
    unsafe { style.as_ptr().add(position) as i8 }
}
