use crate::style::utils::{
    calc_length, dimension_from_slot, dimension_from_type_value, dimension_to_type_value,
    length_percentage_auto_from_slot, length_percentage_from_slot, get_style_data_bool, get_style_data_f32,
    get_style_data_i32, get_style_data_i8, get_style_data_u8, length_percentage_auto_from_type_value,
    length_percentage_auto_to_type_value, length_percentage_from_type_value,
    length_percentage_to_type_value, set_style_data_bool, set_style_data_f32, set_style_data_i32,
    set_style_data_i8, set_style_data_u32, set_style_data_u8,
};
pub use crate::style::utils::{DISPLAY_MODE_CONTENTS, OUTLINE_STYLE_AUTO, OUTLINE_STYLE_NONE};
pub use crate::style::utils::{
    TABLE_CAPTION_BOTTOM, TABLE_CELLS_MIDDLE, TABLE_COLLAPSE, TABLE_FIXED, TABLE_PART_CAPTION, TABLE_PART_CELL,
    TABLE_PART_COLUMN, TABLE_PART_COLUMN_GROUP, TABLE_PART_FOOTER_GROUP, TABLE_PART_HEADER_GROUP,
    TABLE_PART_ROW, TABLE_PART_ROW_GROUP, TABLE_PART_TABLE,
};
pub use crate::style::utils::{
    SCROLL_SNAP_BLOCK, SCROLL_SNAP_BOTH, SCROLL_SNAP_INLINE, SCROLL_SNAP_MANDATORY, SCROLL_SNAP_X,
    SCROLL_SNAP_Y,
};
pub use crate::style::utils::{SPACE_HIDDEN_BACK, SPACE_ORIGIN, SPACE_PRESERVE, SPACE_TRANSFORMED};
use crate::utils::{
    align_content_from_enum, align_content_to_enum, align_items_from_enum, align_items_to_enum,
    align_self_from_enum, align_self_to_enum, boxing_size_from_enum, boxing_size_to_enum,
    clear_from_enum, clear_to_enum, direction_from_enum, direction_to_enum, display_from_enum,
    display_mode_from_enum, display_mode_to_enum, display_to_enum, flex_direction_from_enum,
    flex_direction_to_enum, flex_wrap_from_enum, flex_wrap_to_enum, float_from_enum, float_to_enum,
    grid_auto_flow_from_enum, grid_auto_flow_to_enum, grid_lanes_direction_from_enum,
    grid_lanes_direction_to_enum, object_to_enum, overflow_from_enum,
    overflow_to_enum, position_from_enum, position_to_enum, text_align_from_enum,
    text_align_to_enum,
};
#[cfg(target_os = "android")]
use crate::JVM;
use bitflags::bitflags;

use crate::style::arena::{StyleArena, StyleHandle, STYLE_BUFFER_SIZE};
use std::fmt::{Debug, Formatter};
use std::ops::Deref;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use style_atoms::Atom;
use taffy::{
    AbsoluteAxis, AlignContent, AlignItems, AlignSelf, BlockContainerStyle, BlockItemStyle,
    BoxGenerationMode, BoxSizing, Clear, CompactLength, CoreStyle, Dimension, Direction, Display,
    FitTolerance, FlexDirection, FlexWrap, FlexboxContainerStyle, FlexboxItemStyle, Float,
    GenericGridTemplateComponent, GridAutoFlow, GridContainerStyle, GridItemStyle,
    GridLanesDirection, GridPlacement, GridTemplateArea, GridTemplateComponent,
    GridTemplateRepetition, JustifyContent, JustifyItems, JustifySelf, LengthPercentage,
    LengthPercentageAuto, Line, Point, Position, Rect, Size, SubgridTemplate, TextAlign,
    TrackSizingFunction,
};

pub mod arena;
pub mod debug;
pub mod style_guard;
pub mod utils;

#[inline]
pub(crate) fn dimension_to_length_percentage_auto(value: Dimension) -> LengthPercentageAuto {
    if value.into_raw().is_plain_calc() {
        return LengthPercentageAuto::calc(value.calc_value());
    }
    match value.tag() {
        CompactLength::LENGTH_TAG => LengthPercentageAuto::length(value.value()),
        CompactLength::PERCENT_TAG => LengthPercentageAuto::percent(value.value()),
        CompactLength::AUTO_TAG => LengthPercentageAuto::auto(),
        _ => LengthPercentageAuto::auto(),
    }
}

fn is_sizing_keyword(value: Dimension) -> bool {
    !value.into_raw().is_plain_calc()
        && !matches!(
            value.tag(),
            CompactLength::LENGTH_TAG | CompactLength::PERCENT_TAG | CompactLength::AUTO_TAG
        )
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum ListStylePosition {
    #[default]
    Outside,
    Inside,
}

impl std::fmt::Display for ListStylePosition {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ListStylePosition::Outside => write!(f, "outside"),
            ListStylePosition::Inside => write!(f, "inside"),
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum BorderStyle {
    #[default]
    None,
    Hidden,
    Dotted,
    Dashed,
    Solid,
    Double,
    Groove,
    Ridge,
    Inset,
    Outset,
}

impl std::fmt::Display for BorderStyle {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            BorderStyle::None => write!(f, "none"),
            BorderStyle::Hidden => write!(f, "hidden"),
            BorderStyle::Dotted => write!(f, "dotted"),
            BorderStyle::Dashed => write!(f, "dashed"),
            BorderStyle::Solid => write!(f, "solid"),
            BorderStyle::Double => write!(f, "double"),
            BorderStyle::Groove => write!(f, "groove"),
            BorderStyle::Ridge => write!(f, "ridge"),
            BorderStyle::Inset => write!(f, "inset"),
            BorderStyle::Outset => write!(f, "outset"),
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Overflow {
    #[default]
    Visible,
    Clip,
    Hidden,
    Scroll,
    Auto,
}

impl Into<taffy::style::Overflow> for Overflow {
    fn into(self) -> taffy::Overflow {
        match self {
            Overflow::Visible => taffy::Overflow::Visible,
            Overflow::Clip => taffy::Overflow::Clip,
            Overflow::Hidden => taffy::Overflow::Hidden,
            Overflow::Scroll => taffy::Overflow::Scroll,
            Overflow::Auto => taffy::Overflow::Scroll,
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DisplayMode {
    None,
    Inline,
    Box,
    ListItem,
}

impl std::fmt::Display for DisplayMode {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            DisplayMode::None => write!(f, "NONE"),
            DisplayMode::Inline => write!(f, "INLINE"),
            DisplayMode::Box => write!(f, "BOX"),
            DisplayMode::ListItem => write!(f, "LIST-ITEM"),
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub enum ObjectFit {
    Contain,
    Cover,
    #[default]
    Fill,
    None,
    ScaleDown,
}

impl std::fmt::Display for ObjectFit {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ObjectFit::Contain => write!(f, "container"),
            ObjectFit::Cover => write!(f, "cover"),
            ObjectFit::Fill => write!(f, "fill"),
            ObjectFit::None => write!(f, "none"),
            ObjectFit::ScaleDown => write!(f, "scale-down"),
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum WritingMode {
    #[default]
    HorizontalTb,
    VerticalRl,
    VerticalLr,
}

impl std::fmt::Display for WritingMode {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            WritingMode::HorizontalTb => write!(f, "horizontal-tb"),
            WritingMode::VerticalRl => write!(f, "vertical-rl"),
            WritingMode::VerticalLr => write!(f, "vertical-lr"),
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum UnicodeBidi {
    #[default]
    Normal,
    Embed,
    BidiOverride,
    Isolate,
    IsolateOverride,
    Plaintext,
}

impl std::fmt::Display for UnicodeBidi {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            UnicodeBidi::Normal => write!(f, "normal"),
            UnicodeBidi::Embed => write!(f, "embed"),
            UnicodeBidi::BidiOverride => write!(f, "bidi-override"),
            UnicodeBidi::Isolate => write!(f, "isolate"),
            UnicodeBidi::IsolateOverride => write!(f, "isolate-override"),
            UnicodeBidi::Plaintext => write!(f, "plaintext"),
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Hyphens {
    #[default]
    Manual,
    None,
    Auto,
}

impl std::fmt::Display for Hyphens {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Hyphens::Manual => write!(f, "manual"),
            Hyphens::None => write!(f, "none"),
            Hyphens::Auto => write!(f, "auto"),
        }
    }
}

// Add to your style module

/// Font metrics for text layout and vertical alignment
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct FontMetrics {
    /// Distance from baseline to top of tallest glyph (positive value)
    pub ascent: f32,
    /// Distance from baseline to bottom of lowest glyph (positive value)
    pub descent: f32,
    /// Height of lowercase 'x' (used for middle alignment)
    pub x_height: f32,
    /// Leading (extra space between lines)
    pub leading: f32,
    /// Cap height (height of capital letters)
    pub cap_height: f32,
}

impl FontMetrics {
    pub const NONE: Self = Self {
        ascent: 0.0,
        descent: 0.0,
        x_height: 0.0,
        leading: 0.0,
        cap_height: 0.0,
    };

    /// Default metrics approximating a 16px system font
    pub const DEFAULT: Self = Self {
        ascent: 14.0,
        descent: 4.0,
        x_height: 7.0,
        leading: 0.0,
        cap_height: 10.0,
    };

    pub fn new(ascent: f32, descent: f32) -> Self {
        Self {
            ascent,
            descent,
            x_height: if ascent > 0.0 { ascent * 0.5 } else { 0.0 },
            leading: 0.0,
            cap_height: if ascent > 0.0 { ascent * 0.7 } else { 0.0 },
        }
    }

    pub fn with_full_metrics(
        ascent: f32,
        descent: f32,
        x_height: f32,
        leading: f32,
        cap_height: f32,
    ) -> Self {
        Self {
            ascent,
            descent,
            x_height: if x_height > 0.0 {
                x_height
            } else if ascent > 0.0 {
                ascent * 0.5
            } else {
                0.0
            },
            leading,
            cap_height: if cap_height > 0.0 {
                cap_height
            } else if ascent > 0.0 {
                ascent * 0.7
            } else {
                0.0
            },
        }
    }

    /// Total line height (ascent + descent + leading)
    #[inline]
    pub fn line_height(&self) -> f32 {
        self.ascent + self.descent + self.leading
    }

    /// Check if metrics are set (non-zero)
    #[inline]
    pub fn is_set(&self) -> bool {
        self.ascent > 0.0 || self.descent > 0.0
    }

    /// Get metrics or default if not set
    #[inline]
    pub fn or_default(self) -> Self {
        if self.is_set() {
            self
        } else {
            Self::DEFAULT
        }
    }

    /// Get the baseline position from top of a single line of text
    /// This is the ascent value
    #[inline]
    pub fn baseline_from_top(&self) -> f32 {
        self.ascent
    }

    /// Get the baseline position from bottom of a single line of text
    /// This is the descent value
    #[inline]
    pub fn baseline_from_bottom(&self) -> f32 {
        self.descent
    }
}

/// Vertical alignment mode for inline items
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(u8)]
pub enum VerticalAlign {
    /// Align to text baseline
    #[default]
    Baseline = 0,
    /// Align top of element with top of line box
    Top = 1,
    /// Align top of element with top of parent's font
    TextTop = 2,
    /// Align middle of element with baseline + half x-height
    Middle = 3,
    /// Align bottom of element with bottom of line box
    Bottom = 4,
    /// Align bottom of element with bottom of parent's font
    TextBottom = 5,
    /// Subscript alignment (lowered)
    Sub = 6,
    /// Superscript alignment (raised)
    Super = 7,
}

/// Vertical alignment with optional length/percent offset
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct VerticalAlignValue {
    pub align: VerticalAlign,
    /// Offset value (used when align is Length or Percent mode)
    /// For baseline: positive = up, negative = down
    pub offset: f32,
    /// If true, offset is percentage of line-height; otherwise pixels
    pub is_percent: bool,
}

impl VerticalAlignValue {
    pub const BASELINE: Self = Self {
        align: VerticalAlign::Baseline,
        offset: 0.0,
        is_percent: false,
    };
    pub const TOP: Self = Self {
        align: VerticalAlign::Top,
        offset: 0.0,
        is_percent: false,
    };
    pub const MIDDLE: Self = Self {
        align: VerticalAlign::Middle,
        offset: 0.0,
        is_percent: false,
    };
    pub const BOTTOM: Self = Self {
        align: VerticalAlign::Bottom,
        offset: 0.0,
        is_percent: false,
    };
    pub const TEXT_TOP: Self = Self {
        align: VerticalAlign::TextTop,
        offset: 0.0,
        is_percent: false,
    };
    pub const TEXT_BOTTOM: Self = Self {
        align: VerticalAlign::TextBottom,
        offset: 0.0,
        is_percent: false,
    };
    pub const SUB: Self = Self {
        align: VerticalAlign::Sub,
        offset: 0.0,
        is_percent: false,
    };
    pub const SUPER: Self = Self {
        align: VerticalAlign::Super,
        offset: 0.0,
        is_percent: false,
    };

    pub fn length(offset: f32) -> Self {
        Self {
            align: VerticalAlign::Baseline,
            offset,
            is_percent: false,
        }
    }

    pub fn percent(offset: f32) -> Self {
        Self {
            align: VerticalAlign::Baseline,
            offset,
            is_percent: true,
        }
    }
}

impl std::fmt::Display for VerticalAlignValue {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if self.is_percent {
            return write!(f, "{:?}%", self.offset * 100.0);
        }
        if self.offset > 0. {
            return write!(f, "{:?}px", self.offset);
        }
        match self.align {
            VerticalAlign::Baseline => write!(f, "baseline"),
            VerticalAlign::Sub => write!(f, "sub"),
            VerticalAlign::Super => write!(f, "super"),
            VerticalAlign::Top => write!(f, "top"),
            VerticalAlign::TextTop => write!(f, "text-top"),
            VerticalAlign::Middle => write!(f, "middle"),
            VerticalAlign::Bottom => write!(f, "bottom"),
            VerticalAlign::TextBottom => write!(f, "text-bottom"),
        }
    }
}

#[repr(usize)]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[allow(non_camel_case_types)]
pub enum StyleKeys {
    // <style-keys:offsets> generated from tools/scripts/style-keys/style-keys.schema, run `npm run gen:style-keys`
    DISPLAY = 0,
    POSITION = 1,
    DIRECTION = 2,
    FLEX_DIRECTION = 3,
    FLEX_WRAP = 4,
    OVERFLOW_X = 5,
    OVERFLOW_Y = 6,

    ALIGN_ITEMS = 7,
    ALIGN_SELF = 8,
    ALIGN_CONTENT = 9,

    JUSTIFY_ITEMS = 10,
    JUSTIFY_SELF = 11,
    JUSTIFY_CONTENT = 12,

    // Each box side group: four types, then four values.
    INSET_LEFT_TYPE = 13,
    INSET_RIGHT_TYPE = 14,
    INSET_TOP_TYPE = 15,
    INSET_BOTTOM_TYPE = 16,
    INSET_LEFT_VALUE = 17,   // f32 (17-20)
    INSET_RIGHT_VALUE = 21,  // f32 (21-24)
    INSET_TOP_VALUE = 25,    // f32 (25-28)
    INSET_BOTTOM_VALUE = 29, // f32 (29-32)

    MARGIN_LEFT_TYPE = 33,
    MARGIN_RIGHT_TYPE = 34,
    MARGIN_TOP_TYPE = 35,
    MARGIN_BOTTOM_TYPE = 36,
    MARGIN_LEFT_VALUE = 37,   // f32 (37-40)
    MARGIN_RIGHT_VALUE = 41,  // f32 (41-44)
    MARGIN_TOP_VALUE = 45,    // f32 (45-48)
    MARGIN_BOTTOM_VALUE = 49, // f32 (49-52)

    PADDING_LEFT_TYPE = 53,
    PADDING_RIGHT_TYPE = 54,
    PADDING_TOP_TYPE = 55,
    PADDING_BOTTOM_TYPE = 56,
    PADDING_LEFT_VALUE = 57,   // f32 (57-60)
    PADDING_RIGHT_VALUE = 61,  // f32 (61-64)
    PADDING_TOP_VALUE = 65,    // f32 (65-68)
    PADDING_BOTTOM_VALUE = 69, // f32 (69-72)

    BORDER_LEFT_TYPE = 73,
    BORDER_RIGHT_TYPE = 74,
    BORDER_TOP_TYPE = 75,
    BORDER_BOTTOM_TYPE = 76,
    BORDER_LEFT_VALUE = 77,   // f32 (77-80)
    BORDER_RIGHT_VALUE = 81,  // f32 (81-84)
    BORDER_TOP_VALUE = 85,    // f32 (85-88)
    BORDER_BOTTOM_VALUE = 89, // f32 (89-92)

    FLEX_GROW = 93,   // f32 (93-96)
    FLEX_SHRINK = 97, // f32 (97-100)

    FLEX_BASIS_TYPE = 101,
    FLEX_BASIS_VALUE = 102, // f32 (102-105)

    WIDTH_TYPE = 106,
    HEIGHT_TYPE = 107,
    WIDTH_VALUE = 108,  // f32 (108-111)
    HEIGHT_VALUE = 112, // f32 (112-115)

    MIN_WIDTH_TYPE = 116,
    MIN_HEIGHT_TYPE = 117,
    MIN_WIDTH_VALUE = 118,  // f32 (118-121)
    MIN_HEIGHT_VALUE = 122, // f32 (122-125)

    MAX_WIDTH_TYPE = 126,
    MAX_HEIGHT_TYPE = 127,
    MAX_WIDTH_VALUE = 128,  // f32 (128-131)
    MAX_HEIGHT_VALUE = 132, // f32 (132-135)

    GAP_ROW_TYPE = 136,
    GAP_COLUMN_TYPE = 137,
    GAP_ROW_VALUE = 138,    // f32 (138-141)
    GAP_COLUMN_VALUE = 142, // f32 (142-145)

    ASPECT_RATIO = 146, // f32 (146-149)
    GRID_AUTO_FLOW = 150,
    GRID_COLUMN_START_TYPE = 151,
    GRID_COLUMN_END_TYPE = 152,
    GRID_ROW_START_TYPE = 153,
    GRID_ROW_END_TYPE = 154,
    GRID_COLUMN_START_VALUE = 155, // f32 (155-158)
    GRID_COLUMN_END_VALUE = 159,   // f32 (159-162)
    GRID_ROW_START_VALUE = 163,    // f32 (163-166)
    GRID_ROW_END_VALUE = 167,      // f32 (167-170)
    SCROLLBAR_WIDTH = 171,         // f32 (171-174)
    ALIGN = 175,
    BOX_SIZING = 176,
    OVERFLOW = 177,
    TABLE_PART = 178, // TABLE_PART_*, with a display of block
    ITEM_IS_REPLACED = 179,
    DISPLAY_MODE = 180,
    FORCE_INLINE = 181,
    MIN_CONTENT_WIDTH = 182,  // f32 (182-185)
    MIN_CONTENT_HEIGHT = 186, // f32 (186-189)
    MAX_CONTENT_WIDTH = 190,  // f32 (190-193)
    MAX_CONTENT_HEIGHT = 194, // f32 (194-197)

    BORDER_LEFT_STYLE = 198,
    BORDER_RIGHT_STYLE = 199,
    BORDER_TOP_STYLE = 200,
    BORDER_BOTTOM_STYLE = 201,

    BORDER_LEFT_COLOR = 202,   // u32 (202-205)
    BORDER_RIGHT_COLOR = 206,  // u32 (206-209)
    BORDER_TOP_COLOR = 210,    // u32 (210-213)
    BORDER_BOTTOM_COLOR = 214, // u32 (214-217)

    // Elliptical radii: eight types, eight values, then four squircle exponents.
    BORDER_RADIUS_TOP_LEFT_X_TYPE = 218,
    BORDER_RADIUS_TOP_LEFT_Y_TYPE = 219,
    BORDER_RADIUS_TOP_RIGHT_X_TYPE = 220,
    BORDER_RADIUS_TOP_RIGHT_Y_TYPE = 221,
    BORDER_RADIUS_BOTTOM_RIGHT_X_TYPE = 222,
    BORDER_RADIUS_BOTTOM_RIGHT_Y_TYPE = 223,
    BORDER_RADIUS_BOTTOM_LEFT_X_TYPE = 224,
    BORDER_RADIUS_BOTTOM_LEFT_Y_TYPE = 225,
    BORDER_RADIUS_TOP_LEFT_X_VALUE = 226,      // f32 (226-229)
    BORDER_RADIUS_TOP_LEFT_Y_VALUE = 230,      // f32 (230-233)
    BORDER_RADIUS_TOP_RIGHT_X_VALUE = 234,     // f32 (234-237)
    BORDER_RADIUS_TOP_RIGHT_Y_VALUE = 238,     // f32 (238-241)
    BORDER_RADIUS_BOTTOM_RIGHT_X_VALUE = 242,  // f32 (242-245)
    BORDER_RADIUS_BOTTOM_RIGHT_Y_VALUE = 246,  // f32 (246-249)
    BORDER_RADIUS_BOTTOM_LEFT_X_VALUE = 250,   // f32 (250-253)
    BORDER_RADIUS_BOTTOM_LEFT_Y_VALUE = 254,   // f32 (254-257)
    BORDER_RADIUS_TOP_LEFT_EXPONENT = 258,     // f32 (258-261)
    BORDER_RADIUS_TOP_RIGHT_EXPONENT = 262,    // f32 (262-265)
    BORDER_RADIUS_BOTTOM_RIGHT_EXPONENT = 266, // f32 (266-269)
    BORDER_RADIUS_BOTTOM_LEFT_EXPONENT = 270,  // f32 (270-273)

    FLOAT = 274,
    CLEAR = 275,
    OBJECT_FIT = 276,

    FONT_METRICS_ASCENT_OFFSET = 277,     // f32 (277-280)
    FONT_METRICS_DESCENT_OFFSET = 281,    // f32 (281-284)
    FONT_METRICS_X_HEIGHT_OFFSET = 285,   // f32 (285-288)
    FONT_METRICS_LEADING_OFFSET = 289,    // f32 (289-292)
    FONT_METRICS_CAP_HEIGHT_OFFSET = 293, // f32 (293-296)
    VERTICAL_ALIGN_OFFSET_OFFSET = 297,   // f32 (297-300)
    VERTICAL_ALIGN_IS_PERCENT_OFFSET = 301,
    VERTICAL_ALIGN_ENUM_OFFSET = 302,
    VERTICAL_ALIGN_SET = 303,    // written by the author
    FIRST_BASELINE_OFFSET = 306, // f32 (306-309)
    Z_INDEX = 310,               // i32 (310-313)
    ITEM_IS_LIST = 314,
    ITEM_IS_LIST_ITEM = 315,
    LIST_STYLE_POSITION = 316,
    LIST_STYLE_TYPE = 317,
    LIST_STYLE_POSITION_STATE = 318,
    LIST_STYLE_TYPE_STATE = 319,
    REF_COUNT = 320, // u32 (320-323), copy-on-write share count

    // Inherited text fields. A *_STATE byte is nonzero once the node sets the field.
    FONT_COLOR = 324, // u32 (324-327)
    FONT_COLOR_STATE = 328,
    FONT_SIZE = 329, // f32 (329-332)
    FONT_SIZE_TYPE = 333,
    FONT_SIZE_STATE = 334,
    FONT_WEIGHT = 335, // i32 (335-338)
    FONT_WEIGHT_STATE = 339,
    FONT_STYLE_SLANT = 340, // i32 (340-343)
    FONT_STYLE_TYPE = 344,
    FONT_STYLE_STATE = 345,
    FONT_FAMILY_STATE = 346,
    FONT_RESOLVED_DIRTY = 347,
    BACKGROUND_COLOR = 348, // u32 (348-351)
    BACKGROUND_COLOR_STATE = 352,
    BACKGROUND_COLOR_TYPE = 353,
    DECORATION_LINE = 354,
    DECORATION_LINE_STATE = 355,
    DECORATION_COLOR = 356, // u32 (356-359)
    DECORATION_COLOR_STATE = 360,
    DECORATION_STYLE = 361,
    DECORATION_STYLE_STATE = 362,
    LETTER_SPACING = 363, // f32 (363-366)
    LETTER_SPACING_STATE = 367,
    TEXT_WRAP = 368,
    TEXT_WRAP_STATE = 369,
    WHITE_SPACE = 370,
    WHITE_SPACE_STATE = 371,
    TEXT_TRANSFORM = 372,
    TEXT_TRANSFORM_STATE = 373,
    TEXT_ALIGN = 374,
    TEXT_ALIGN_STATE = 375,
    TEXT_JUSTIFY = 376,
    TEXT_JUSTIFY_STATE = 377,
    TEXT_INDENT = 378,      // f32 (378-381)
    TEXT_INDENT_TYPE = 382, // 0 px, 1 %
    TEXT_INDENT_STATE = 383,
    LINE_HEIGHT = 384, // f32 (384-387)
    LINE_HEIGHT_STATE = 388,
    LINE_HEIGHT_TYPE = 389,
    DECORATION_THICKNESS = 390, // f32 (390-393)
    DECORATION_THICKNESS_STATE = 394,
    TEXT_SHADOW_STATE = 395,
    TEXT_OVERFLOW = 396,
    TEXT_OVERFLOW_STATE = 397,

    // Which StateKeys a pseudo-class buffer sets explicitly (same bit layout).
    PSEUDO_SET_MASK_LOW = 398,  // i64 (398-405)
    PSEUDO_SET_MASK_HIGH = 406, // i64 (406-413)

    GRID_LANES_DIRECTION = 414, // 0 normal, 1 row, 2 column
    FIT_TOLERANCE_TYPE = 415,   // 0 normal (1em), 1 length, 2 percent, 3 infinite
    STACKING = 416,             // STACKING_* bits
    CONTAIN = 417,              // CONTAIN_* bits
    MIX_BLEND_MODE = 418,       // index into the CSS blend mode list
    FONT_VARIANT_NUMERIC = 419, // bitmask
    FONT_VARIANT_NUMERIC_STATE = 420,

    // Up to six inline transform ops, or a full matrix.
    TRANSFORM_COUNT = 422,  // number of inline ops (0-6)
    TRANSFORM_FLAGS = 423,  // bit 0 HAS_MATRIX, bit 1 IS_3D
    TRANSFORM_OP_0 = 424,   // bytes(12) (424-435), type(u8) + pad(3) + a(f32) + b(f32)
    TRANSFORM_OP_1 = 436,   // bytes(12) (436-447)
    TRANSFORM_OP_2 = 448,   // bytes(12) (448-459)
    TRANSFORM_OP_3 = 460,   // bytes(12) (460-471)
    TRANSFORM_OP_4 = 472,   // bytes(12) (472-483)
    TRANSFORM_OP_5 = 484,   // bytes(12) (484-495)
    TRANSFORM_MATRIX = 496, // bytes(64) (496-559), 16 x f32, 4x4 column-major

    OBJECT_POSITION_X_TYPE = 560, // 0 px, 1 %, 2 keyword
    OBJECT_POSITION_Y_TYPE = 561,
    OBJECT_POSITION_X_VALUE = 562, // f32 (562-565)
    OBJECT_POSITION_Y_VALUE = 566, // f32 (566-569)
    OBJECT_POSITION_STATE = 570,
    WRITING_MODE = 571,
    WRITING_MODE_STATE = 572,
    UNICODE_BIDI = 573,
    UNICODE_BIDI_STATE = 574,
    HYPHENS = 575,
    HYPHENS_STATE = 576,
    CARET_COLOR = 577, // u32 (577-580)
    CARET_COLOR_STATE = 581,
    WORD_SPACING = 582,      // f32 (582-585)
    WORD_SPACING_TYPE = 586, // 0 px, 1 %, 2 normal
    WORD_SPACING_STATE = 587,
    FONT_STRETCH = 588, // i32 (588-591), percentage x 100
    FONT_STRETCH_STATE = 592,
    LINE_CLAMP = 593, // i32 (593-596), max lines, 0 none
    LINE_CLAMP_STATE = 597,
    TRANSFORM_ORIGIN_X_TYPE = 598, // 0 px, 1 %
    TRANSFORM_ORIGIN_Y_TYPE = 599,
    TRANSFORM_ORIGIN_X_VALUE = 600, // f32 (600-603)
    TRANSFORM_ORIGIN_Y_VALUE = 604, // f32 (604-607)
    TRANSFORM_ORIGIN_STATE = 608,
    TEXT_ORIENTATION = 609, // 0 mixed, 1 upright, 2 sideways
    TEXT_ORIENTATION_STATE = 610,

    // CSS logical properties, mapped onto physical sides by the box's writing mode and direction.
    // A group's ORDER bytes are its physical slots (top, right, bottom, left; sizes: width, height,
    // min-width, min-height, max-width, max-height) then its logical ones in the order below: 0
    // never written, else the write's LOGICAL_SEQ stamp. A logical value applies to the side it
    // maps to when it was written after that side's physical one. Types are the physical group's.
    LOGICAL_SEQ = 611,
    MARGIN_ORDER = 612, // bytes(8) (612-619)
    MARGIN_BLOCK_START_TYPE = 620,
    MARGIN_INLINE_END_TYPE = 621,
    MARGIN_BLOCK_END_TYPE = 622,
    MARGIN_INLINE_START_TYPE = 623,
    MARGIN_BLOCK_START_VALUE = 624,  // f32 (624-627)
    MARGIN_INLINE_END_VALUE = 628,   // f32 (628-631)
    MARGIN_BLOCK_END_VALUE = 632,    // f32 (632-635)
    MARGIN_INLINE_START_VALUE = 636, // f32 (636-639)
    PADDING_ORDER = 640,             // bytes(8) (640-647)
    PADDING_BLOCK_START_TYPE = 648,
    PADDING_INLINE_END_TYPE = 649,
    PADDING_BLOCK_END_TYPE = 650,
    PADDING_INLINE_START_TYPE = 651,
    PADDING_BLOCK_START_VALUE = 652,  // f32 (652-655)
    PADDING_INLINE_END_VALUE = 656,   // f32 (656-659)
    PADDING_BLOCK_END_VALUE = 660,    // f32 (660-663)
    PADDING_INLINE_START_VALUE = 664, // f32 (664-667)
    INSET_ORDER = 668,                // bytes(8) (668-675)
    INSET_BLOCK_START_TYPE = 676,
    INSET_INLINE_END_TYPE = 677,
    INSET_BLOCK_END_TYPE = 678,
    INSET_INLINE_START_TYPE = 679,
    INSET_BLOCK_START_VALUE = 680,  // f32 (680-683)
    INSET_INLINE_END_VALUE = 684,   // f32 (684-687)
    INSET_BLOCK_END_VALUE = 688,    // f32 (688-691)
    INSET_INLINE_START_VALUE = 692, // f32 (692-695)
    SIZE_ORDER = 696,               // bytes(12) (696-707)
    INLINE_SIZE_TYPE = 708,
    BLOCK_SIZE_TYPE = 709,
    MIN_INLINE_SIZE_TYPE = 710,
    MIN_BLOCK_SIZE_TYPE = 711,
    MAX_INLINE_SIZE_TYPE = 712,
    MAX_BLOCK_SIZE_TYPE = 713,
    INLINE_SIZE_VALUE = 714,     // f32 (714-717)
    BLOCK_SIZE_VALUE = 718,      // f32 (718-721)
    MIN_INLINE_SIZE_VALUE = 722, // f32 (722-725)
    MIN_BLOCK_SIZE_VALUE = 726,  // f32 (726-729)
    MAX_INLINE_SIZE_VALUE = 730, // f32 (730-733)
    MAX_BLOCK_SIZE_VALUE = 734,  // f32 (734-737)
    TEXT_COMBINE_UPRIGHT = 738,  // 0 none, 1 all, 2-4 digits (that many)
    TEXT_COMBINE_UPRIGHT_STATE = 739,
    TEXT_SPACING_TRIM = 740, // 0 normal, 1 space-all, 2 space-first, 3 trim-start, 4 trim-both, 5 trim-all, 6 auto
    TEXT_SPACING_TRIM_STATE = 741,
    VISIBILITY = 742, // 0 visible, 1 hidden, 2 collapse

    // calc() mixing % with a length: the slot's type is CALC_TYPE, its VALUE the percent as a
    // fraction and this the length.
    INSET_LEFT_CALC_LENGTH = 744,     // f32 (744-747)
    INSET_RIGHT_CALC_LENGTH = 748,    // f32 (748-751)
    INSET_TOP_CALC_LENGTH = 752,      // f32 (752-755)
    INSET_BOTTOM_CALC_LENGTH = 756,   // f32 (756-759)
    MARGIN_LEFT_CALC_LENGTH = 760,    // f32 (760-763)
    MARGIN_RIGHT_CALC_LENGTH = 764,   // f32 (764-767)
    MARGIN_TOP_CALC_LENGTH = 768,     // f32 (768-771)
    MARGIN_BOTTOM_CALC_LENGTH = 772,  // f32 (772-775)
    PADDING_LEFT_CALC_LENGTH = 776,   // f32 (776-779)
    PADDING_RIGHT_CALC_LENGTH = 780,  // f32 (780-783)
    PADDING_TOP_CALC_LENGTH = 784,    // f32 (784-787)
    PADDING_BOTTOM_CALC_LENGTH = 788, // f32 (788-791)
    FLEX_BASIS_CALC_LENGTH = 792,     // f32 (792-795)
    WIDTH_CALC_LENGTH = 796,          // f32 (796-799)
    HEIGHT_CALC_LENGTH = 800,         // f32 (800-803)
    MIN_WIDTH_CALC_LENGTH = 804,      // f32 (804-807)
    MIN_HEIGHT_CALC_LENGTH = 808,     // f32 (808-811)
    MAX_WIDTH_CALC_LENGTH = 812,      // f32 (812-815)
    MAX_HEIGHT_CALC_LENGTH = 816,     // f32 (816-819)
    GAP_ROW_CALC_LENGTH = 820,        // f32 (820-823)
    GAP_COLUMN_CALC_LENGTH = 824,     // f32 (824-827)
    FIT_TOLERANCE_VALUE = 828,        // f32 (828-831)
    ORDER = 832,                      // i32 (832-835)
    OUTLINE_WIDTH = 836,              // f32 (836-839)
    OUTLINE_COLOR = 840,              // u32 (840-843), the unset color follows the text
    OUTLINE_OFFSET = 844,             // f32 (844-847)
    OUTLINE_STYLE = 848,              // as BORDER_*_STYLE and OUTLINE_STYLE_*
    SCROLL_SNAP_TYPE = 849,           // SCROLL_SNAP_* axis codes, | SCROLL_SNAP_MANDATORY
    SCROLL_SNAP_ALIGN = 850,          // block in bits 0-1, inline in 2-3 (0 none, 1 start, 2 center, 3 end), 0x10 scroll-snap-stop: always
    SCROLL_PADDING_PERCENT = 851,     // bit per side (top, right, bottom, left): its value is a fraction
    SCROLL_PADDING_TOP = 852,         // f32 (852-855)
    SCROLL_PADDING_RIGHT = 856,       // f32 (856-859)
    SCROLL_PADDING_BOTTOM = 860,      // f32 (860-863)
    SCROLL_PADDING_LEFT = 864,        // f32 (864-867)
    SCROLL_MARGIN_TOP = 868,          // f32 (868-871)
    SCROLL_MARGIN_RIGHT = 872,        // f32 (872-875)
    SCROLL_MARGIN_BOTTOM = 876,       // f32 (876-879)
    SCROLL_MARGIN_LEFT = 880,         // f32 (880-883)
    TABLE_FLAGS = 884,                // TABLE_* bits
    COL_SPAN = 885,                   // 0 is 1
    ROW_SPAN = 886,                   // 0 is 1, 255 to the end of the row group
    BORDER_SPACING_X = 887,           // f32 (887-890)
    BORDER_SPACING_Y = 891,           // f32 (891-894)

    SPACE_3D = 895,                  // SPACE_* bits
    PERSPECTIVE = 896,               // f32 (896-899), 0 none
    PERSPECTIVE_ORIGIN_X_TYPE = 900, // as TRANSFORM_ORIGIN, when SPACE_ORIGIN is set
    PERSPECTIVE_ORIGIN_Y_TYPE = 901,
    PERSPECTIVE_ORIGIN_X_VALUE = 902, // f32 (902-905)
    PERSPECTIVE_ORIGIN_Y_VALUE = 906, // f32 (906-909)
    TRANSFORM_ORIGIN_Z = 910,         // f32 (910-913)
    // </style-keys:offsets>
}

pub const MAX_INLINE_TRANSFORM_OPS: usize = 6;
pub const TRANSFORM_OP_SIZE: usize = 12; // bytes per op

pub const TRANSFORM_FLAG_HAS_MATRIX: u8 = 0x01;
pub const TRANSFORM_FLAG_IS_3D: u8 = 0x02;
pub const VISIBILITY_COLLAPSE: u8 = 2;

pub const STYLE_STATE_INHERIT: u8 = 0;
pub const STYLE_STATE_SET: u8 = 1;
pub const TEXT_INDENT_TYPE_LENGTH: u8 = 0;
pub const TEXT_INDENT_TYPE_PERCENT: u8 = 1;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum TransformOpType {
    None = 0,
    Translate = 1,
    TranslateX = 2,
    TranslateY = 3,
    Scale = 4,
    ScaleX = 5,
    ScaleY = 6,
    Rotate = 7,
    SkewX = 8,
    SkewY = 9,
}

impl TransformOpType {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Translate,
            2 => Self::TranslateX,
            3 => Self::TranslateY,
            4 => Self::Scale,
            5 => Self::ScaleX,
            6 => Self::ScaleY,
            7 => Self::Rotate,
            8 => Self::SkewX,
            9 => Self::SkewY,
            _ => Self::None,
        }
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct StateKeys: u128 {
        // <style-keys:state> generated from tools/scripts/style-keys/style-keys.schema, run `npm run gen:style-keys`
        const DISPLAY = 1u128 << 0;
        const POSITION = 1u128 << 1;
        const DIRECTION = 1u128 << 2;
        const FLEX_DIRECTION = 1u128 << 3;
        const FLEX_WRAP = 1u128 << 4;
        const OVERFLOW_X = 1u128 << 5;
        const OVERFLOW_Y = 1u128 << 6;
        const ALIGN_ITEMS = 1u128 << 7;
        const ALIGN_SELF = 1u128 << 8;
        const ALIGN_CONTENT = 1u128 << 9;
        const JUSTIFY_ITEMS = 1u128 << 10;
        const JUSTIFY_SELF = 1u128 << 11;
        const JUSTIFY_CONTENT = 1u128 << 12;
        const INSET = 1u128 << 13;
        const MARGIN = 1u128 << 14;
        const PADDING = 1u128 << 15;
        const BORDER = 1u128 << 16;
        const FLEX_GROW = 1u128 << 17;
        const FLEX_SHRINK = 1u128 << 18;
        const FLEX_BASIS = 1u128 << 19;
        const SIZE = 1u128 << 20;
        const MIN_SIZE = 1u128 << 21;
        const MAX_SIZE = 1u128 << 22;
        const GAP = 1u128 << 23;
        const ASPECT_RATIO = 1u128 << 24;
        const GRID_AUTO_FLOW = 1u128 << 25;
        const GRID_COLUMN = 1u128 << 26;
        const GRID_ROW = 1u128 << 27;
        const SCROLLBAR_WIDTH = 1u128 << 28;
        const ALIGN = 1u128 << 29;
        const BOX_SIZING = 1u128 << 30;
        const OVERFLOW = 1u128 << 31;
        const TABLE_PART = 1u128 << 32;
        const ITEM_IS_REPLACED = 1u128 << 33;
        const DISPLAY_MODE = 1u128 << 34;
        const FORCE_INLINE = 1u128 << 35;
        const MIN_CONTENT_WIDTH = 1u128 << 36;
        const MIN_CONTENT_HEIGHT = 1u128 << 37;
        const MAX_CONTENT_WIDTH = 1u128 << 38;
        const MAX_CONTENT_HEIGHT = 1u128 << 39;
        const BORDER_STYLE = 1u128 << 40;
        const BORDER_RADIUS = 1u128 << 41;
        const BORDER_COLOR = 1u128 << 42;
        const FLOAT = 1u128 << 43;
        const CLEAR = 1u128 << 44;
        const OBJECT_FIT = 1u128 << 45;
        const Z_INDEX = 1u128 << 46;
        const LIST_STYLE_POSITION = 1u128 << 47;
        const LIST_STYLE_TYPE = 1u128 << 48;
        const INVALIDATE_TEXT = 1u128 << 49; // Kotlin's INVALIDATE_TEXT is every bit
        const FONT_COLOR = 1u128 << 50;
        const DECORATION_LINE = 1u128 << 51;
        const DECORATION_COLOR = 1u128 << 52;
        const TEXT_ALIGN = 1u128 << 53;
        const TEXT_JUSTIFY = 1u128 << 54;
        const BACKGROUND_COLOR = 1u128 << 55;
        const FONT_SIZE = 1u128 << 56;
        const TEXT_TRANSFORM = 1u128 << 57;
        const FONT_STYLE = 1u128 << 58;
        const FONT_STYLE_SLANT = 1u128 << 59;
        const TEXT_WRAP = 1u128 << 60;
        const TEXT_OVERFLOW = 1u128 << 61;
        const DECORATION_STYLE = 1u128 << 62;
        const WHITE_SPACE = 1u128 << 63;
        const FONT_WEIGHT = 1u128 << 64;
        const LINE_HEIGHT = 1u128 << 65;
        const VERTICAL_ALIGN = 1u128 << 66;
        const DECORATION_THICKNESS = 1u128 << 67;
        const TEXT_SHADOWS = 1u128 << 68;
        const FONT_FAMILY = 1u128 << 69;
        const LETTER_SPACING = 1u128 << 70;
        const FONT_VARIANT_NUMERIC = 1u128 << 71;
        const OBJECT_POSITION = 1u128 << 72;
        const WRITING_MODE = 1u128 << 73;
        const UNICODE_BIDI = 1u128 << 74;
        const HYPHENS = 1u128 << 75;
        const CARET_COLOR = 1u128 << 76;
        const WORD_SPACING = 1u128 << 77;
        const FONT_STRETCH = 1u128 << 78;
        const TEXT_INDENT = 1u128 << 79;
        const LINE_CLAMP = 1u128 << 80;
        const TRANSFORM_ORIGIN = 1u128 << 81;
        const TEXT_ORIENTATION = 1u128 << 82;
        const TEXT_COMBINE_UPRIGHT = 1u128 << 83;
        const TEXT_SPACING_TRIM = 1u128 << 84;
        const VISIBILITY = 1u128 << 85;
        const GRID_LANES_DIRECTION = 1u128 << 86;
        const FIT_TOLERANCE = 1u128 << 87;
        const ORDER = 1u128 << 88;
        const OUTLINE = 1u128 << 89;
        const SCROLL_SNAP = 1u128 << 90;
        const SPACE_3D = 1u128 << 91;
        // </style-keys:state>
    }
}

/// Grid-only style that lives outside the flat byte buffer. Boxed on first
/// write: most nodes never set it, and inline it was most of `Style`'s size.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct GridStyle {
    pub(crate) grid_area: Option<Atom>,
    pub(crate) grid_column_start: GridPlacement<Atom>,
    pub(crate) grid_column_end: GridPlacement<Atom>,
    pub(crate) grid_row_start: GridPlacement<Atom>,
    pub(crate) grid_row_end: GridPlacement<Atom>,
    pub(crate) grid_template_rows: Vec<GridTemplateComponent<Atom>>,
    pub(crate) grid_template_rows_raw: Option<Atom>,
    pub(crate) grid_template_columns: Vec<GridTemplateComponent<Atom>>,
    pub(crate) grid_template_columns_raw: Option<Atom>,
    pub(crate) grid_auto_rows: Vec<TrackSizingFunction>,
    pub(crate) grid_auto_rows_raw: Option<Atom>,
    pub(crate) grid_auto_columns: Vec<TrackSizingFunction>,
    pub(crate) grid_auto_columns_raw: Option<Atom>,
    pub(crate) grid_template_areas: Vec<GridTemplateArea<Atom>>,
    pub(crate) grid_template_areas_raw: Atom,
    pub(crate) grid_template_column_names: Vec<Vec<Atom>>,
    pub(crate) grid_template_row_names: Vec<Vec<Atom>>,
    /// Set instead of the tracks and names when the axis is a `subgrid`.
    pub(crate) subgrid_columns: Option<Box<SubgridTemplate<Atom>>>,
    pub(crate) subgrid_rows: Option<Box<SubgridTemplate<Atom>>>,
}

struct DefaultGrid(GridStyle);

// SAFETY: never mutated. The default has empty Vecs and `Auto` placements, so it holds
// none of taffy's `CompactLength` pointers (what makes `GridStyle` !Sync), and its only
// atom is the static empty one, which shared reads don't refcount.
unsafe impl Sync for DefaultGrid {}
unsafe impl Send for DefaultGrid {}

static DEFAULT_GRID: std::sync::LazyLock<DefaultGrid> =
    std::sync::LazyLock::new(|| DefaultGrid(GridStyle::default()));

pub struct Style {
    grid: Option<Box<GridStyle>>,
    background: Option<Box<crate::css::background::BackgroundStyle>>,
    pub(crate) device_scale: Option<Arc<AtomicU32>>,
    raw: *mut u8,
    arena: *mut StyleArena,
    pub(crate) handle: StyleHandle,
    // Generates no box, like `display: none`, while leaving the author's `display` alone
    // (a closed <details>' content).
    pub(crate) hidden: bool,
    // Lengths the sizing keywords in min-width, min-height, max-width and max-height resolve to,
    // set by the container before it lays this box out.
    pub(crate) keyword_limits: [Option<f32>; 4],
    // The box's resolved (inherited) writing mode, which maps its logical sides.
    pub(crate) writing_mode: WritingMode,
    // The direction it takes from its parent when it sets none.
    pub(crate) inherited_direction: Direction,
}

impl Clone for Style {
    fn clone(&self) -> Self {
        let arena = unsafe { &mut *self.arena };
        arena.retain(self.handle);
        Self {
            arena,
            raw: self.raw,
            grid: self.grid.clone(),
            background: self.background.clone(),
            device_scale: self.device_scale.clone(),
            handle: self.handle,
            hidden: self.hidden,
            keyword_limits: self.keyword_limits,
            writing_mode: self.writing_mode,
            inherited_direction: self.inherited_direction,
        }
    }
}

impl Drop for Style {
    fn drop(&mut self) {
        let arena = unsafe { &mut *self.arena };
        arena.release(self.handle)
    }
}

/// Snapshot of the `Style` fields that live outside the flat byte buffer
/// (grid placement/template, owned as `Vec`/`Atom`). Used alongside a
/// buffer comparison to detect a no-op style write in `Tree::with_style_mut`.
pub(crate) struct NonBufferStyleSnapshot(Option<Box<GridStyle>>);

impl PartialEq for NonBufferStyleSnapshot {
    fn eq(&self, other: &Self) -> bool {
        let a = self.0.as_deref().unwrap_or(&DEFAULT_GRID.0);
        let b = other.0.as_deref().unwrap_or(&DEFAULT_GRID.0);
        std::ptr::eq(a, b) || a == b
    }
}

impl Style {
    pub(crate) fn non_buffer_snapshot(&self) -> NonBufferStyleSnapshot {
        NonBufferStyleSnapshot(self.grid.clone())
    }

    #[inline]
    pub(crate) fn has_grid_tracks(&self) -> bool {
        let grid = self.grid();
        (!grid.grid_template_rows.is_empty() || !grid.grid_template_columns.is_empty())
            && matches!(self.get_display(), Display::Grid | Display::GridLanes)
    }

    #[inline]
    pub(crate) fn grid(&self) -> &GridStyle {
        self.grid.as_deref().unwrap_or(&DEFAULT_GRID.0)
    }

    #[inline]
    pub(crate) fn grid_mut(&mut self) -> &mut GridStyle {
        self.grid.get_or_insert_with(Default::default)
    }

    pub fn background(&self) -> Option<&crate::css::background::BackgroundStyle> {
        self.background.as_deref()
    }

    pub(crate) fn background_mut(&mut self) -> &mut crate::css::background::BackgroundStyle {
        self.background.get_or_insert_with(Default::default)
    }
}

pub(crate) const DEFAULT_FONT_SIZE: f32 = 16.0;

/// Logical margin type: `em` of the node's own font size, stored as em times the device
/// scale so layout needs only the font size in CSS px.
pub const MARGIN_EM_TYPE: i8 = 3;
const UNSET_COLOR: u32 = 0xDEADBEEF;

#[allow(clippy::not_unsafe_ptr_arg_deref)]
impl Style {
    pub fn prepare_mut(&mut self) {
        let arena = unsafe { &mut *self.arena };
        let (handle, raw) = arena.prepare_mut(self.handle);
        if handle != self.handle {
            self.raw = raw;
            self.handle = handle;
        }
    }

    #[inline(always)]
    pub fn is_inline(&self) -> bool {
        if self.force_inline() {
            return true;
        }
        let mode = get_style_data_i8(self.data(), StyleKeys::DISPLAY_MODE);
        matches!(mode, 1 | 2)
    }
    pub fn get_device_scale(&self) -> f32 {
        self.device_scale
            .as_ref()
            .map(|scale| f32::from_bits(scale.load(Ordering::Acquire)))
            .unwrap_or(1f32)
    }
    pub(crate) fn init_default_data(buffer: &mut [u8]) {
        set_style_data_u8(
            buffer,
            StyleKeys::DISPLAY,
            display_to_enum(Display::Block) as u8,
        );

        set_style_data_u8(buffer, StyleKeys::LIST_STYLE_TYPE, 2);

        set_style_data_i32(
            buffer,
            StyleKeys::FONT_WEIGHT,
            400, // normal
        );

        set_style_data_f32(buffer, StyleKeys::FONT_SIZE, DEFAULT_FONT_SIZE);

        set_style_data_u32(buffer, StyleKeys::FONT_COLOR, 0xFF000000);

        set_style_data_u32(buffer, StyleKeys::BACKGROUND_COLOR, 0);

        set_style_data_u32(buffer, StyleKeys::DECORATION_COLOR, UNSET_COLOR);
        set_style_data_u32(buffer, StyleKeys::OUTLINE_COLOR, UNSET_COLOR);
        set_style_data_f32(buffer, StyleKeys::OUTLINE_WIDTH, -1.); // medium

        // default ratio to NAN
        set_style_data_f32(buffer, StyleKeys::ASPECT_RATIO, f32::NAN);
        // default shrink to 1
        set_style_data_f32(buffer, StyleKeys::FLEX_SHRINK, 1.);

        /*
        set_style_data_f32(buffer, StyleKeys::BORDER_RADIUS_TOP_LEFT_EXPONENT, 1.);
        set_style_data_f32(buffer, StyleKeys::BORDER_RADIUS_TOP_RIGHT_EXPONENT, 1.);
        set_style_data_f32(buffer, StyleKeys::BORDER_RADIUS_BOTTOM_LEFT_EXPONENT, 1.);
        set_style_data_f32(buffer, StyleKeys::BORDER_RADIUS_BOTTOM_RIGHT_EXPONENT, 1.);
        */

        unsafe {
            let src: [f32; 4] = [1., 1., 1., 1.];

            let ptr = buffer
                .as_mut_ptr()
                .add(StyleKeys::BORDER_RADIUS_TOP_LEFT_EXPONENT as usize)
                as *mut u32;

            for i in 0..4 {
                ptr.add(i).write_unaligned(src[i].to_bits().to_le());
            }
        }

        // Default font metrics

        {
            /*

            set_style_data_f32(buffer, StyleKeys::FONT_METRICS_ASCENT_OFFSET, 14.);

            set_style_data_f32(buffer, StyleKeys::FONT_METRICS_DESCENT_OFFSET, 4.);

            set_style_data_f32(buffer, StyleKeys::FONT_METRICS_X_HEIGHT_OFFSET, 7.);

            // default is zero
            // set_style_data_f32(buffer, StyleKeys::FONT_METRICS_LEADING_OFFSET, 0.);

            set_style_data_f32(buffer, StyleKeys::FONT_METRICS_CAP_HEIGHT_OFFSET, 10.);

            set_style_data_f32(buffer, StyleKeys::FIRST_BASELINE_OFFSET, f32::NAN);

            */

            let src: [u32; 5] = [
                14f32.to_bits(), // ascent
                4f32.to_bits(),  // descent
                7f32.to_bits(),  // x-height
                0f32.to_bits(),  // leading
                10f32.to_bits(), // cap height
            ];

            unsafe {
                let ptr = buffer
                    .as_mut_ptr()
                    .add(StyleKeys::FONT_METRICS_ASCENT_OFFSET as usize)
                    as *mut u32;

                ptr.add(0).write_unaligned(src[0]);
                ptr.add(1).write_unaligned(src[1]);
                ptr.add(2).write_unaligned(src[2]);
                ptr.add(3).write_unaligned(src[3]);
                ptr.add(4).write_unaligned(src[4]);
            }
        }

        set_style_data_i8(
            buffer,
            StyleKeys::OBJECT_FIT,
            object_to_enum(ObjectFit::Fill),
        );

        // Normal
        set_style_data_i8(buffer, StyleKeys::ALIGN_ITEMS, -1);
        set_style_data_i8(buffer, StyleKeys::ALIGN_SELF, -1);
        set_style_data_i8(buffer, StyleKeys::ALIGN_CONTENT, -1);

        set_style_data_i8(buffer, StyleKeys::JUSTIFY_ITEMS, -1);
        set_style_data_i8(buffer, StyleKeys::JUSTIFY_SELF, -1);
        set_style_data_i8(buffer, StyleKeys::JUSTIFY_CONTENT, -1);

        {
            let src: [i8; 4] = [1, 1, 1, 1];
            // set_style_data_i8(buffer, StyleKeys::MARGIN_LEFT_TYPE, 1);
            // set_style_data_i8(buffer, StyleKeys::MARGIN_TOP_TYPE, 1);
            // set_style_data_i8(buffer, StyleKeys::MARGIN_RIGHT_TYPE, 1);
            // set_style_data_i8(buffer, StyleKeys::MARGIN_BOTTOM_TYPE, 1);

            unsafe {
                std::ptr::copy_nonoverlapping(
                    src.as_ptr(),
                    buffer
                        .as_mut_ptr()
                        .add(StyleKeys::MARGIN_LEFT_TYPE as usize) as *mut i8,
                    4,
                );
            }
        }

        set_style_data_i8(buffer, StyleKeys::TEXT_ALIGN, 5);
        set_style_data_i8(buffer, StyleKeys::TEXT_JUSTIFY, -5);
    }

    /// Initialize `buffer` with CSS Preflight/normalize-style defaults.
    ///
    /// This is called instead of (or on top of) `init_default_data` when
    /// `PREFLIGHT_ENABLED` is `true`.  It strips all UA-stylesheet decorations
    /// so that every element starts from a clean, browser-normalized slate:
    ///
    /// * `box-sizing: border-box`   — opt-in sizing model for all elements.
    /// * `margin: 0`                — no browser-injected margin.
    /// * `padding: 0`               — no browser-injected padding.
    /// * `border-width: 0`          — no browser-injected border.
    /// * `background: transparent`  — no opaque UA background.
    /// * `border-style: solid`      — follow web convention (required so that
    ///                                setting border-width alone makes borders
    ///                                visible without also setting border-style).
    ///
    /// Font / color / text defaults from `init_default_data` are preserved
    pub(crate) fn init_preflight_base_data(buffer: &mut [u8]) {
        Self::init_default_data(buffer);

        set_style_data_i8(buffer, StyleKeys::BOX_SIZING, 0); // BorderBox = 0

        {
            let types: [i8; 4] = [1, 1, 1, 1]; // Length
            unsafe {
                std::ptr::copy_nonoverlapping(
                    types.as_ptr(),
                    buffer
                        .as_mut_ptr()
                        .add(StyleKeys::MARGIN_LEFT_TYPE as usize) as *mut i8,
                    4,
                );
            }

            set_style_data_f32(buffer, StyleKeys::MARGIN_LEFT_VALUE, 0.0);
            set_style_data_f32(buffer, StyleKeys::MARGIN_RIGHT_VALUE, 0.0);
            set_style_data_f32(buffer, StyleKeys::MARGIN_TOP_VALUE, 0.0);
            set_style_data_f32(buffer, StyleKeys::MARGIN_BOTTOM_VALUE, 0.0);
        }

        {
            let types: [i8; 4] = [0, 0, 0, 0]; // Length
            unsafe {
                std::ptr::copy_nonoverlapping(
                    types.as_ptr(),
                    buffer
                        .as_mut_ptr()
                        .add(StyleKeys::PADDING_LEFT_TYPE as usize) as *mut i8,
                    4,
                );
            }
            set_style_data_f32(buffer, StyleKeys::PADDING_LEFT_VALUE, 0.0);
            set_style_data_f32(buffer, StyleKeys::PADDING_RIGHT_VALUE, 0.0);
            set_style_data_f32(buffer, StyleKeys::PADDING_TOP_VALUE, 0.0);
            set_style_data_f32(buffer, StyleKeys::PADDING_BOTTOM_VALUE, 0.0);
        }

        {
            let types: [i8; 4] = [0, 0, 0, 0];
            unsafe {
                std::ptr::copy_nonoverlapping(
                    types.as_ptr(),
                    buffer
                        .as_mut_ptr()
                        .add(StyleKeys::BORDER_LEFT_TYPE as usize) as *mut i8,
                    4,
                );
            }
            set_style_data_f32(buffer, StyleKeys::BORDER_LEFT_VALUE, 0.0);
            set_style_data_f32(buffer, StyleKeys::BORDER_RIGHT_VALUE, 0.0);
            set_style_data_f32(buffer, StyleKeys::BORDER_TOP_VALUE, 0.0);
            set_style_data_f32(buffer, StyleKeys::BORDER_BOTTOM_VALUE, 0.0);
        }

        set_style_data_i8(buffer, StyleKeys::BORDER_LEFT_STYLE, 4); // Solid = 4
        set_style_data_i8(buffer, StyleKeys::BORDER_RIGHT_STYLE, 4);
        set_style_data_i8(buffer, StyleKeys::BORDER_TOP_STYLE, 4);
        set_style_data_i8(buffer, StyleKeys::BORDER_BOTTOM_STYLE, 4);

        set_style_data_u32(buffer, StyleKeys::BACKGROUND_COLOR, 0x00000000);
    }

    pub fn new(arena: *mut StyleArena) -> Self {
        let arena = unsafe { &mut *arena };
        Style::new_with_handle(arena, arena.get_default())
    }

    pub fn new_with_handle(arena: *mut StyleArena, handle: StyleHandle) -> Self {
        let arena = unsafe { &mut *arena };
        arena.retain(handle);
        let raw = arena.get_ptr_mut(handle);
        Self {
            arena,
            raw,
            grid: None,
            background: None,
            device_scale: None,
            handle,
            hidden: false,
            keyword_limits: [None; 4],
            writing_mode: WritingMode::HorizontalTb,
            inherited_direction: Direction::Ltr,
        }
    }

    /// Get font metrics
    pub fn font_metrics(&self) -> FontMetrics {
        let data = self.data();

        let mut ascent: f32;
        let mut descent: f32;
        let mut x_height: f32;
        let mut leading: f32;
        let mut cap_height: f32;

        /*
         // Read raw values
        let mut ascent = get_style_data_f32(data, StyleKeys::FONT_METRICS_ASCENT_OFFSET);
        let mut descent = get_style_data_f32(data, StyleKeys::FONT_METRICS_DESCENT_OFFSET);
        let mut x_height = get_style_data_f32(data, StyleKeys::FONT_METRICS_X_HEIGHT_OFFSET);
        let mut leading = get_style_data_f32(data, StyleKeys::FONT_METRICS_LEADING_OFFSET);
        let mut cap_height = get_style_data_f32(data, StyleKeys::FONT_METRICS_CAP_HEIGHT_OFFSET);
         */

        unsafe {
            let ptr = data
                .as_ptr()
                .add(StyleKeys::FONT_METRICS_ASCENT_OFFSET as usize)
                as *const u32;

            ascent = f32::from_bits(u32::from_le(ptr.add(0).read_unaligned()));
            descent = f32::from_bits(u32::from_le(ptr.add(1).read_unaligned()));
            x_height = f32::from_bits(u32::from_le(ptr.add(2).read_unaligned()));
            leading = f32::from_bits(u32::from_le(ptr.add(3).read_unaligned()));
            cap_height = f32::from_bits(u32::from_le(ptr.add(4).read_unaligned()));
        }

        // Defensive sanitization: normalize sign and replace NaN / extremely-small values
        const EPS: f32 = 1e-6;

        if ascent.is_nan() || ascent.abs() < EPS {
            ascent = FontMetrics::DEFAULT.ascent;
        }
        // Android font ascent may be negative; keep ascent positive for layout math
        if ascent <= 0.0 {
            ascent = ascent.abs();
        }

        if descent.is_nan() || descent < 0.0 || descent.abs() < EPS {
            descent = FontMetrics::DEFAULT.descent;
        }

        if x_height.is_nan() || x_height.abs() < EPS {
            x_height = FontMetrics::DEFAULT.x_height;
        }

        if leading.is_nan() || leading.abs() < EPS {
            // allow leading to be zero
            leading = FontMetrics::DEFAULT.leading;
        }

        if cap_height.is_nan() || cap_height.abs() < EPS {
            cap_height = FontMetrics::DEFAULT.cap_height;
        }

        FontMetrics {
            ascent,
            descent,
            x_height,
            leading,
            cap_height,
        }
    }

    /// Set font metrics
    pub fn set_font_metrics(&mut self, metrics: FontMetrics) {
        let data = self.data_mut();
        /*
        set_style_data_f32(data, StyleKeys::FONT_METRICS_ASCENT_OFFSET, metrics.ascent);
        set_style_data_f32(
            data,
            StyleKeys::FONT_METRICS_DESCENT_OFFSET,
            metrics.descent,
        );
        set_style_data_f32(
            data,
            StyleKeys::FONT_METRICS_X_HEIGHT_OFFSET,
            metrics.x_height,
        );
        set_style_data_f32(
            data,
            StyleKeys::FONT_METRICS_LEADING_OFFSET,
            metrics.leading,
        );
        set_style_data_f32(
            data,
            StyleKeys::FONT_METRICS_CAP_HEIGHT_OFFSET,
            metrics.cap_height,
        );

        */

        let src: [f32; 5] = [
            metrics.ascent,
            metrics.descent,
            metrics.x_height,
            metrics.leading,
            metrics.cap_height,
        ];

        unsafe {
            let ptr = data
                .as_mut_ptr()
                .add(StyleKeys::FONT_METRICS_ASCENT_OFFSET as usize)
                as *mut u32;

            for i in 0..5 {
                ptr.add(i).write_unaligned(src[i].to_bits().to_le());
            }
        }
    }

    /// Set font metrics from individual values
    pub fn set_font_metrics_values(
        &mut self,
        ascent: f32,
        descent: f32,
        x_height: f32,
        leading: f32,
        cap_height: f32,
    ) {
        self.set_font_metrics(FontMetrics::with_full_metrics(
            ascent, descent, x_height, leading, cap_height,
        ));
    }

    /// Get vertical alignment
    pub fn vertical_align(&self) -> VerticalAlignValue {
        let align = self.get_vertical_align_enum();
        let data = self.data();
        VerticalAlignValue {
            align,
            offset: get_style_data_f32(data, StyleKeys::VERTICAL_ALIGN_OFFSET_OFFSET),
            is_percent: get_style_data_bool(data, StyleKeys::VERTICAL_ALIGN_IS_PERCENT_OFFSET),
        }
    }

    /// Set vertical alignment
    pub fn set_vertical_align(&mut self, value: VerticalAlignValue) {
        self.prepare_mut();
        self.set_vertical_align_enum(value.align);
        let data = self.data_mut();
        set_style_data_f32(data, StyleKeys::VERTICAL_ALIGN_OFFSET_OFFSET, value.offset);
        set_style_data_bool(
            data,
            StyleKeys::VERTICAL_ALIGN_IS_PERCENT_OFFSET,
            value.is_percent,
        );
    }

    /// The `vertical-align` written on the element, if there is one.
    pub(crate) fn own_vertical_align(&self) -> Option<VerticalAlign> {
        let align = self.get_vertical_align_enum();
        let is_set = get_style_data_u8(self.data(), StyleKeys::VERTICAL_ALIGN_SET) != 0;
        (is_set || align != VerticalAlign::Baseline).then_some(align)
    }

    fn get_vertical_align_enum(&self) -> VerticalAlign {
        match get_style_data_u8(self.data(), StyleKeys::VERTICAL_ALIGN_ENUM_OFFSET) {
            0 => VerticalAlign::Baseline,
            1 => VerticalAlign::Top,
            2 => VerticalAlign::TextTop,
            3 => VerticalAlign::Middle,
            4 => VerticalAlign::Bottom,
            5 => VerticalAlign::TextBottom,
            6 => VerticalAlign::Sub,
            7 => VerticalAlign::Super,
            _ => VerticalAlign::Baseline,
        }
    }

    fn set_vertical_align_enum(&mut self, align: VerticalAlign) {
        self.prepare_mut();
        set_style_data_u8(
            self.data_mut(),
            StyleKeys::VERTICAL_ALIGN_ENUM_OFFSET,
            align as u8,
        );
    }

    pub fn get_float(&self) -> Float {
        float_from_enum(get_style_data_i8(self.data(), StyleKeys::FLOAT))
            .expect("Internal misuse: float enum out of range (expected 0–2)")
    }
    pub fn set_float(&mut self, value: Float) {
        self.prepare_mut();
        set_style_data_i8(self.data_mut(), StyleKeys::FLOAT, float_to_enum(value))
    }
    pub fn get_clear(&self) -> Clear {
        clear_from_enum(get_style_data_i8(self.data(), StyleKeys::CLEAR))
            .expect("Internal misuse: clear enum out of range (expected 0–3)")
    }
    pub fn set_clear(&mut self, value: Clear) {
        self.prepare_mut();
        set_style_data_i8(self.data_mut(), StyleKeys::CLEAR, clear_to_enum(value))
    }

    pub fn set_grid_template_areas_css(&mut self, value: &str) {
        self.prepare_mut();
        if value.is_empty() || value.trim().eq_ignore_ascii_case("none") {
            self.grid_mut().grid_template_areas_raw = Default::default();
            self.grid_mut().grid_template_areas = vec![];
            if self.grid().grid_template_rows_raw.is_none() {
                self.grid_mut().grid_template_rows = vec![];
            }

            if self.grid().grid_template_columns_raw.is_none() {
                self.grid_mut().grid_template_columns = vec![];
            }
            return;
        }
        let areas = crate::utils::parse_grid_template_areas(value);
        if let Ok(areas) = areas {
            if areas.areas.is_empty() {
                self.grid_mut().grid_template_areas_raw = Default::default();
                self.grid_mut().grid_template_areas = vec![];

                // if self.grid().grid_template_rows_raw.is_none() {
                //     self.grid().grid_template_rows = vec![];
                // }
                //
                // if self.grid().grid_template_columns_raw.is_none() {
                //     self.grid().grid_template_columns = vec![];
                // }
            } else {
                self.grid_mut().grid_template_areas_raw = value.into();

                /*
                if self.grid().grid_template_rows_raw.is_none() && areas.row_count > 0
                {
                    self.grid().grid_template_rows =
                        vec![
                            GridTemplateComponent::Repeat(
                                GridTemplateRepetition{
                                    count: RepetitionCount::Count(areas.row_count),
                                    tracks: vec![taffy::MinMax::AUTO],
                                    line_names: vec![],
                                }
                            )
                        ];
                }

                if self.grid().grid_template_columns_raw.is_none() && areas.column_count > 0 {
                    self.grid().grid_template_columns =
                        vec![
                            GridTemplateComponent::Repeat(
                                GridTemplateRepetition{
                                    count: RepetitionCount::Count(areas.column_count),
                                    tracks: vec![taffy::MinMax::AUTO],
                                    line_names: vec![],
                                }
                            )
                        ];
                }



                */
                self.grid_mut().grid_template_areas = areas.areas;
            }
        }
    }

    #[inline]
    pub fn data(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.raw, STYLE_BUFFER_SIZE) }
    }

    #[inline]
    pub fn data_mut(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.raw, STYLE_BUFFER_SIZE) }
    }

    /// Snapshot the style buffer with the internal COW `REF_COUNT` slot zeroed.
    #[inline]
    pub fn snapshot_without_refcount(&self) -> [u8; STYLE_BUFFER_SIZE] {
        let mut snap = [0u8; STYLE_BUFFER_SIZE];
        snap.copy_from_slice(self.data());
        let rc = StyleKeys::REF_COUNT as usize;
        snap[rc..rc + 4].fill(0);
        snap
    }

    /// Returns true if this style's buffer equals `snap` on every byte outside `REF_COUNT`.
    #[inline]
    pub fn matches_snapshot_without_refcount(&self, snap: &[u8; STYLE_BUFFER_SIZE]) -> bool {
        let cur = self.data();
        let rc = StyleKeys::REF_COUNT as usize;
        cur[..rc] == snap[..rc] && cur[rc + 4..] == snap[rc + 4..]
    }

    /// Restore all style bytes from `snap` while preserving the internal COW `REF_COUNT` slot.
    #[inline]
    pub fn reset_from_snapshot(&mut self, snap: &[u8; STYLE_BUFFER_SIZE]) {
        self.prepare_mut();
        let rc = StyleKeys::REF_COUNT as usize;
        let mut saved_rc = [0u8; 4];
        saved_rc.copy_from_slice(&self.data()[rc..rc + 4]);
        let dst = self.data_mut();
        dst.copy_from_slice(snap);
        dst[rc..rc + 4].copy_from_slice(&saved_rc);
    }

    pub fn min_content(&self) -> Size<f32> {
        Size {
            width: get_style_data_f32(self.data(), StyleKeys::MIN_CONTENT_WIDTH),
            height: get_style_data_f32(self.data(), StyleKeys::MIN_CONTENT_HEIGHT),
        }
    }

    pub fn set_min_content(&mut self, value: Size<f32>) {
        self.prepare_mut();
        set_style_data_f32(self.data_mut(), StyleKeys::MIN_CONTENT_WIDTH, value.width);
        set_style_data_f32(self.data_mut(), StyleKeys::MIN_CONTENT_HEIGHT, value.height);
    }

    pub fn min_content_width(&self) -> f32 {
        get_style_data_f32(self.data(), StyleKeys::MIN_CONTENT_WIDTH)
    }

    pub fn min_content_height(&self) -> f32 {
        get_style_data_f32(self.data(), StyleKeys::MIN_CONTENT_HEIGHT)
    }

    pub fn set_min_content_width(&mut self, value: f32) {
        self.prepare_mut();
        set_style_data_f32(self.data_mut(), StyleKeys::MIN_CONTENT_WIDTH, value)
    }

    pub fn set_min_content_height(&mut self, value: f32) {
        self.prepare_mut();
        set_style_data_f32(self.data_mut(), StyleKeys::MIN_CONTENT_HEIGHT, value)
    }

    pub fn max_content(&self) -> Size<f32> {
        Size {
            width: get_style_data_f32(self.data(), StyleKeys::MAX_CONTENT_WIDTH),
            height: get_style_data_f32(self.data(), StyleKeys::MAX_CONTENT_HEIGHT),
        }
    }

    pub fn set_max_content(&mut self, value: Size<f32>) {
        self.prepare_mut();
        set_style_data_f32(self.data_mut(), StyleKeys::MAX_CONTENT_WIDTH, value.width);
        set_style_data_f32(self.data_mut(), StyleKeys::MAX_CONTENT_HEIGHT, value.height);
    }

    pub fn max_content_width(&self) -> f32 {
        get_style_data_f32(self.data(), StyleKeys::MAX_CONTENT_WIDTH)
    }

    pub fn max_content_height(&self) -> f32 {
        get_style_data_f32(self.data(), StyleKeys::MAX_CONTENT_HEIGHT)
    }

    pub fn set_max_content_width(&mut self, value: f32) {
        self.prepare_mut();
        set_style_data_f32(self.data_mut(), StyleKeys::MAX_CONTENT_WIDTH, value)
    }

    pub fn set_max_content_height(&mut self, value: f32) {
        self.prepare_mut();
        set_style_data_f32(self.data_mut(), StyleKeys::MAX_CONTENT_HEIGHT, value)
    }

    // used to force inline when text-view doesn't set a tag
    pub(crate) fn force_inline(&self) -> bool {
        get_style_data_i8(self.data(), StyleKeys::FORCE_INLINE) != 0
    }

    pub fn display_mode(&self) -> DisplayMode {
        display_mode_from_enum(get_style_data_i8(self.data(), StyleKeys::DISPLAY_MODE)).unwrap()
    }

    /// `display: contents`: no box of its own, its children lay out as its parent's.
    #[inline(always)]
    pub fn is_contents(&self) -> bool {
        get_style_data_i8(self.data(), StyleKeys::DISPLAY_MODE) == DISPLAY_MODE_CONTENTS
            && self.get_display() != Display::None
    }

    /// Whether this box can be laid out in another place than its tree position.
    pub(crate) fn reorders_boxes(&self) -> bool {
        self.is_contents() || self.get_order() != 0 || self.get_float() != Float::None
    }

    pub fn set_contents(&mut self) {
        self.set_display(Display::Block);
        set_style_data_i8(self.data_mut(), StyleKeys::DISPLAY_MODE, DISPLAY_MODE_CONTENTS);
    }

    #[inline(always)]
    pub fn get_order(&self) -> i32 {
        get_style_data_i32(self.data(), StyleKeys::ORDER)
    }

    pub fn set_order(&mut self, value: i32) {
        self.prepare_mut();
        set_style_data_i32(self.data_mut(), StyleKeys::ORDER, value);
    }

    pub fn set_display_mode(&mut self, value: DisplayMode) {
        self.prepare_mut();
        set_style_data_i8(
            self.data_mut(),
            StyleKeys::DISPLAY_MODE,
            display_mode_to_enum(value),
        );
    }

    pub fn get_display(&self) -> Display {
        if self.hidden || get_style_data_u8(self.data(), StyleKeys::VISIBILITY) == VISIBILITY_COLLAPSE {
            return Display::None;
        }
        display_from_enum(get_style_data_i8(self.data(), StyleKeys::DISPLAY)).unwrap()
    }

    pub fn set_display(&mut self, value: Display) {
        self.prepare_mut();
        set_style_data_i8(self.data_mut(), StyleKeys::DISPLAY, display_to_enum(value));
    }

    /// What the box is in a table, one of `TABLE_PART_*`; 0 for none.
    #[inline(always)]
    pub fn table_part(&self) -> i8 {
        get_style_data_i8(self.data(), StyleKeys::TABLE_PART)
    }

    pub fn set_table_part(&mut self, part: i8) {
        self.prepare_mut();
        set_style_data_i8(self.data_mut(), StyleKeys::TABLE_PART, part);
    }

    pub(crate) fn has_table_flag(&self, flag: i8) -> bool {
        get_style_data_i8(self.data(), StyleKeys::TABLE_FLAGS) & flag != 0
    }

    /// The columns and rows a cell takes; `None` is every row that is left.
    pub(crate) fn cell_span(&self) -> (usize, Option<usize>) {
        let [cols, rows] = [StyleKeys::COL_SPAN, StyleKeys::ROW_SPAN].map(|k| get_style_data_u8(self.data(), k));
        (cols.max(1) as usize, (rows != 255).then_some(rows.max(1) as usize))
    }

    pub(crate) fn border_spacing(&self) -> Size<f32> {
        let data = self.data();
        Size {
            width: get_style_data_f32(data, StyleKeys::BORDER_SPACING_X),
            height: get_style_data_f32(data, StyleKeys::BORDER_SPACING_Y),
        }
    }

    pub fn get_item_is_replaced(&self) -> bool {
        get_style_data_i8(self.data(), StyleKeys::ITEM_IS_REPLACED) != 0
    }
    pub fn set_item_is_replaced(&mut self, value: bool) {
        self.prepare_mut();
        set_style_data_i8(
            self.data_mut(),
            StyleKeys::ITEM_IS_REPLACED,
            if value { 1 } else { 0 },
        );
    }

    /// `CONTAIN_*` bits.
    pub fn size_containment(&self) -> u8 {
        self.data()[StyleKeys::CONTAIN as usize]
    }

    pub fn get_box_sizing(&self) -> BoxSizing {
        boxing_size_from_enum(get_style_data_i8(self.data(), StyleKeys::BOX_SIZING)).unwrap()
    }

    pub fn set_box_sizing(&mut self, value: BoxSizing) {
        self.prepare_mut();
        set_style_data_i8(
            self.data_mut(),
            StyleKeys::BOX_SIZING,
            boxing_size_to_enum(value),
        );
    }
    pub fn get_overflow(&self) -> Point<Overflow> {
        Point {
            x: overflow_from_enum(get_style_data_i8(self.data(), StyleKeys::OVERFLOW_X)).unwrap(),
            y: overflow_from_enum(get_style_data_i8(self.data(), StyleKeys::OVERFLOW_Y)).unwrap(),
        }
    }

    pub fn set_overflow(&mut self, value: Point<Overflow>) {
        self.prepare_mut();
        set_style_data_i8(
            self.data_mut(),
            StyleKeys::OVERFLOW_X,
            overflow_to_enum(value.x),
        );
        set_style_data_i8(
            self.data_mut(),
            StyleKeys::OVERFLOW_Y,
            overflow_to_enum(value.y),
        );
    }

    pub fn get_overflow_x(&self) -> Overflow {
        overflow_from_enum(get_style_data_i8(self.data(), StyleKeys::OVERFLOW_X)).unwrap()
    }

    pub fn set_overflow_x(&mut self, value: Overflow) {
        self.prepare_mut();
        set_style_data_i8(
            self.data_mut(),
            StyleKeys::OVERFLOW_X,
            overflow_to_enum(value),
        )
    }

    pub fn get_overflow_y(&self) -> Overflow {
        overflow_from_enum(get_style_data_i8(self.data(), StyleKeys::OVERFLOW_Y)).unwrap()
    }

    pub fn set_overflow_y(&mut self, value: Overflow) {
        self.prepare_mut();
        set_style_data_i8(
            self.data_mut(),
            StyleKeys::OVERFLOW_Y,
            overflow_to_enum(value),
        )
    }

    pub fn get_scrollbar_width(&self) -> f32 {
        get_style_data_f32(self.data(), StyleKeys::SCROLLBAR_WIDTH)
    }

    pub fn set_scrollbar_width(&mut self, value: f32) {
        self.prepare_mut();
        set_style_data_f32(self.data_mut(), StyleKeys::SCROLLBAR_WIDTH, value)
    }

    /// Whether absolutely positioned descendants are placed in this box.
    pub fn holds_absolute(&self) -> bool {
        let data = self.data();
        let perspective = StyleKeys::PERSPECTIVE as usize;
        self.get_position() != Position::Static
            || data[StyleKeys::SPACE_3D as usize] & (SPACE_PRESERVE | SPACE_TRANSFORMED) as u8 != 0
            || data[perspective..perspective + 4] != [0; 4]
    }

    pub fn get_position(&self) -> Position {
        position_from_enum(get_style_data_i8(self.data(), StyleKeys::POSITION)).unwrap()
    }

    pub fn set_position(&mut self, value: Position) {
        self.prepare_mut();
        set_style_data_i8(
            self.data_mut(),
            StyleKeys::POSITION,
            position_to_enum(value),
        )
    }

    fn physical_inset(&self) -> Rect<LengthPercentageAuto> {
        let data = self.data();
        unsafe {
            let mut inset_type = [0i8; 4];

            std::ptr::copy_nonoverlapping(
                data.as_ptr().add(StyleKeys::INSET_LEFT_TYPE as usize) as *const i8,
                inset_type.as_mut_ptr(),
                4,
            );

            let ptr = data.as_ptr().add(StyleKeys::INSET_LEFT_VALUE as usize) as *const u32;

            let values = [
                f32::from_bits(ptr.add(0).read_unaligned()),
                f32::from_bits(ptr.add(1).read_unaligned()),
                f32::from_bits(ptr.add(2).read_unaligned()),
                f32::from_bits(ptr.add(3).read_unaligned()),
            ];

            Rect {
                left: length_percentage_auto_from_slot(inset_type[0], values[0], data, StyleKeys::INSET_LEFT_CALC_LENGTH),
                right: length_percentage_auto_from_slot(inset_type[1], values[1], data, StyleKeys::INSET_RIGHT_CALC_LENGTH),
                top: length_percentage_auto_from_slot(inset_type[2], values[2], data, StyleKeys::INSET_TOP_CALC_LENGTH),
                bottom: length_percentage_auto_from_slot(inset_type[3], values[3], data, StyleKeys::INSET_BOTTOM_CALC_LENGTH),
            }
        }
    }

    /// Writes the length part of calc() values to their `*_CALC_LENGTH`. Other values leave it
    /// alone: it is only read when the slot's type is a calc code.
    #[inline(always)]
    fn set_calc_lengths(&mut self, slots: &[(StyleKeys, CompactLength)]) {
        for &(key, raw) in slots {
            if raw.is_plain_calc() {
                set_style_data_f32(self.data_mut(), key, calc_length(raw));
            }
        }
    }

    pub fn set_inset(&mut self, value: Rect<LengthPercentageAuto>) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::INSET_LEFT_CALC_LENGTH, value.left.into_raw()), (StyleKeys::INSET_RIGHT_CALC_LENGTH, value.right.into_raw()), (StyleKeys::INSET_TOP_CALC_LENGTH, value.top.into_raw()), (StyleKeys::INSET_BOTTOM_CALC_LENGTH, value.bottom.into_raw())]);
        self.stamp_physical(StyleKeys::INSET_ORDER, 8, 0b1111);
        let (lt, lv) = length_percentage_auto_to_type_value(value.left);
        let (rt, rv) = length_percentage_auto_to_type_value(value.right);
        let (tt, tv) = length_percentage_auto_to_type_value(value.top);
        let (bt, bv) = length_percentage_auto_to_type_value(value.bottom);

        let inset_type = [lt, rt, tt, bt];
        let inset_value = [lv.to_bits(), rv.to_bits(), tv.to_bits(), bv.to_bits()];

        let data = self.data_mut();

        unsafe {
            std::ptr::copy_nonoverlapping(
                inset_type.as_ptr(),
                data.as_mut_ptr().add(StyleKeys::INSET_LEFT_TYPE as usize) as *mut i8,
                4,
            );

            let ptr = data.as_mut_ptr().add(StyleKeys::INSET_LEFT_VALUE as usize) as *mut u32;

            ptr.add(0).write_unaligned(inset_value[0]);
            ptr.add(1).write_unaligned(inset_value[1]);
            ptr.add(2).write_unaligned(inset_value[2]);
            ptr.add(3).write_unaligned(inset_value[3]);
        }
    }

    pub fn set_left_inset(&mut self, value: LengthPercentageAuto) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::INSET_LEFT_CALC_LENGTH, value.into_raw())]);
        self.stamp_physical(StyleKeys::INSET_ORDER, 8, 0b1000);
        let left = length_percentage_auto_to_type_value(value);
        set_style_data_i8(self.data_mut(), StyleKeys::INSET_LEFT_TYPE, left.0);
        set_style_data_f32(self.data_mut(), StyleKeys::INSET_LEFT_VALUE, left.1);
    }

    pub fn left_inset(&self) -> LengthPercentageAuto {
        length_percentage_auto_from_slot(
            get_style_data_i8(self.data(), StyleKeys::INSET_LEFT_TYPE),
            get_style_data_f32(self.data(), StyleKeys::INSET_LEFT_VALUE),
            self.data(), StyleKeys::INSET_LEFT_CALC_LENGTH,
        )
    }

    pub fn set_right_inset(&mut self, value: LengthPercentageAuto) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::INSET_RIGHT_CALC_LENGTH, value.into_raw())]);
        self.stamp_physical(StyleKeys::INSET_ORDER, 8, 0b10);
        let right = length_percentage_auto_to_type_value(value);
        set_style_data_i8(self.data_mut(), StyleKeys::INSET_RIGHT_TYPE, right.0);
        set_style_data_f32(self.data_mut(), StyleKeys::INSET_RIGHT_VALUE, right.1);
    }

    pub fn right_inset(&self) -> LengthPercentageAuto {
        length_percentage_auto_from_slot(
            get_style_data_i8(self.data(), StyleKeys::INSET_RIGHT_TYPE),
            get_style_data_f32(self.data(), StyleKeys::INSET_RIGHT_VALUE),
            self.data(), StyleKeys::INSET_RIGHT_CALC_LENGTH,
        )
    }

    pub fn set_top_inset(&mut self, value: LengthPercentageAuto) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::INSET_TOP_CALC_LENGTH, value.into_raw())]);
        self.stamp_physical(StyleKeys::INSET_ORDER, 8, 0b1);
        let top = length_percentage_auto_to_type_value(value);
        set_style_data_i8(self.data_mut(), StyleKeys::INSET_TOP_TYPE, top.0);
        set_style_data_f32(self.data_mut(), StyleKeys::INSET_TOP_VALUE, top.1);
    }

    pub fn top_inset(&self) -> LengthPercentageAuto {
        length_percentage_auto_from_slot(
            get_style_data_i8(self.data(), StyleKeys::INSET_TOP_TYPE),
            get_style_data_f32(self.data(), StyleKeys::INSET_TOP_VALUE),
            self.data(), StyleKeys::INSET_TOP_CALC_LENGTH,
        )
    }

    pub fn set_bottom_inset(&mut self, value: LengthPercentageAuto) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::INSET_BOTTOM_CALC_LENGTH, value.into_raw())]);
        self.stamp_physical(StyleKeys::INSET_ORDER, 8, 0b100);
        let bottom = length_percentage_auto_to_type_value(value);
        set_style_data_i8(self.data_mut(), StyleKeys::INSET_BOTTOM_TYPE, bottom.0);
        set_style_data_f32(self.data_mut(), StyleKeys::INSET_BOTTOM_VALUE, bottom.1);
    }

    pub fn bottom_inset(&self) -> LengthPercentageAuto {
        length_percentage_auto_from_slot(
            get_style_data_i8(self.data(), StyleKeys::INSET_BOTTOM_TYPE),
            get_style_data_f32(self.data(), StyleKeys::INSET_BOTTOM_VALUE),
            self.data(), StyleKeys::INSET_BOTTOM_CALC_LENGTH,
        )
    }

    fn physical_margin(&self) -> Rect<LengthPercentageAuto> {
        let data = self.data();
        unsafe {
            let mut margin_type = [0i8; 4];

            std::ptr::copy_nonoverlapping(
                data.as_ptr().add(StyleKeys::MARGIN_LEFT_TYPE as usize) as *const i8,
                margin_type.as_mut_ptr(),
                4,
            );

            let ptr = data.as_ptr().add(StyleKeys::MARGIN_LEFT_VALUE as usize) as *const u32;

            let values = [
                f32::from_bits(ptr.add(0).read_unaligned()),
                f32::from_bits(ptr.add(1).read_unaligned()),
                f32::from_bits(ptr.add(2).read_unaligned()),
                f32::from_bits(ptr.add(3).read_unaligned()),
            ];

            Rect {
                left: length_percentage_auto_from_slot(margin_type[0], values[0], data, StyleKeys::MARGIN_LEFT_CALC_LENGTH),
                right: length_percentage_auto_from_slot(margin_type[1], values[1], data, StyleKeys::MARGIN_RIGHT_CALC_LENGTH),
                top: length_percentage_auto_from_slot(margin_type[2], values[2], data, StyleKeys::MARGIN_TOP_CALC_LENGTH),
                bottom: length_percentage_auto_from_slot(margin_type[3], values[3], data, StyleKeys::MARGIN_BOTTOM_CALC_LENGTH),
            }
        }
    }

    pub fn set_margin(&mut self, value: Rect<LengthPercentageAuto>) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::MARGIN_LEFT_CALC_LENGTH, value.left.into_raw()), (StyleKeys::MARGIN_RIGHT_CALC_LENGTH, value.right.into_raw()), (StyleKeys::MARGIN_TOP_CALC_LENGTH, value.top.into_raw()), (StyleKeys::MARGIN_BOTTOM_CALC_LENGTH, value.bottom.into_raw())]);
        self.stamp_physical(StyleKeys::MARGIN_ORDER, 8, 0b1111);
        let (lt, lv) = length_percentage_auto_to_type_value(value.left);
        let (rt, rv) = length_percentage_auto_to_type_value(value.right);
        let (tt, tv) = length_percentage_auto_to_type_value(value.top);
        let (bt, bv) = length_percentage_auto_to_type_value(value.bottom);

        let margin_type = [lt, rt, tt, bt];
        let margin_value = [lv.to_bits(), rv.to_bits(), tv.to_bits(), bv.to_bits()];

        let data = self.data_mut();

        unsafe {
            std::ptr::copy_nonoverlapping(
                margin_type.as_ptr(),
                data.as_mut_ptr().add(StyleKeys::MARGIN_LEFT_TYPE as usize) as *mut i8,
                4,
            );

            let ptr = data.as_mut_ptr().add(StyleKeys::MARGIN_LEFT_VALUE as usize) as *mut u32;

            ptr.add(0).write_unaligned(margin_value[0]);
            ptr.add(1).write_unaligned(margin_value[1]);
            ptr.add(2).write_unaligned(margin_value[2]);
            ptr.add(3).write_unaligned(margin_value[3]);
        }
    }

    pub fn set_left_margin(&mut self, value: LengthPercentageAuto) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::MARGIN_LEFT_CALC_LENGTH, value.into_raw())]);
        self.stamp_physical(StyleKeys::MARGIN_ORDER, 8, 0b1000);
        let left = length_percentage_auto_to_type_value(value);
        set_style_data_i8(self.data_mut(), StyleKeys::MARGIN_LEFT_TYPE, left.0);
        set_style_data_f32(self.data_mut(), StyleKeys::MARGIN_LEFT_VALUE, left.1);
    }

    pub fn left_margin(&self) -> LengthPercentageAuto {
        length_percentage_auto_from_slot(
            get_style_data_i8(self.data(), StyleKeys::MARGIN_LEFT_TYPE),
            get_style_data_f32(self.data(), StyleKeys::MARGIN_LEFT_VALUE),
            self.data(), StyleKeys::MARGIN_LEFT_CALC_LENGTH,
        )
    }

    pub fn set_right_margin(&mut self, value: LengthPercentageAuto) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::MARGIN_RIGHT_CALC_LENGTH, value.into_raw())]);
        self.stamp_physical(StyleKeys::MARGIN_ORDER, 8, 0b10);
        let right = length_percentage_auto_to_type_value(value);
        set_style_data_i8(self.data_mut(), StyleKeys::MARGIN_RIGHT_TYPE, right.0);
        set_style_data_f32(self.data_mut(), StyleKeys::MARGIN_RIGHT_VALUE, right.1);
    }

    pub fn right_margin(&self) -> LengthPercentageAuto {
        length_percentage_auto_from_slot(
            get_style_data_i8(self.data(), StyleKeys::MARGIN_RIGHT_TYPE),
            get_style_data_f32(self.data(), StyleKeys::MARGIN_RIGHT_VALUE),
            self.data(), StyleKeys::MARGIN_RIGHT_CALC_LENGTH,
        )
    }

    pub fn set_top_margin(&mut self, value: LengthPercentageAuto) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::MARGIN_TOP_CALC_LENGTH, value.into_raw())]);
        self.stamp_physical(StyleKeys::MARGIN_ORDER, 8, 0b1);
        let top = length_percentage_auto_to_type_value(value);
        set_style_data_i8(self.data_mut(), StyleKeys::MARGIN_TOP_TYPE, top.0);
        set_style_data_f32(self.data_mut(), StyleKeys::MARGIN_TOP_VALUE, top.1);
    }

    pub fn top_margin(&self) -> LengthPercentageAuto {
        length_percentage_auto_from_slot(
            get_style_data_i8(self.data(), StyleKeys::MARGIN_TOP_TYPE),
            get_style_data_f32(self.data(), StyleKeys::MARGIN_TOP_VALUE),
            self.data(), StyleKeys::MARGIN_TOP_CALC_LENGTH,
        )
    }

    pub fn set_bottom_margin(&mut self, value: LengthPercentageAuto) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::MARGIN_BOTTOM_CALC_LENGTH, value.into_raw())]);
        self.stamp_physical(StyleKeys::MARGIN_ORDER, 8, 0b100);
        let bottom = length_percentage_auto_to_type_value(value);
        set_style_data_i8(self.data_mut(), StyleKeys::MARGIN_BOTTOM_TYPE, bottom.0);
        set_style_data_f32(self.data_mut(), StyleKeys::MARGIN_BOTTOM_VALUE, bottom.1);
    }

    pub fn bottom_margin(&self) -> LengthPercentageAuto {
        length_percentage_auto_from_slot(
            get_style_data_i8(self.data(), StyleKeys::MARGIN_BOTTOM_TYPE),
            get_style_data_f32(self.data(), StyleKeys::MARGIN_BOTTOM_VALUE),
            self.data(), StyleKeys::MARGIN_BOTTOM_CALC_LENGTH,
        )
    }

    fn physical_padding(&self) -> Rect<LengthPercentage> {
        let data = self.data();
        unsafe {
            let mut padding_type = [0i8; 4];

            std::ptr::copy_nonoverlapping(
                data.as_ptr().add(StyleKeys::PADDING_LEFT_TYPE as usize) as *const i8,
                padding_type.as_mut_ptr(),
                4,
            );

            let ptr = data.as_ptr().add(StyleKeys::PADDING_LEFT_VALUE as usize) as *const u32;

            let values = [
                f32::from_bits(ptr.add(0).read_unaligned()),
                f32::from_bits(ptr.add(1).read_unaligned()),
                f32::from_bits(ptr.add(2).read_unaligned()),
                f32::from_bits(ptr.add(3).read_unaligned()),
            ];

            Rect {
                left: length_percentage_from_slot(padding_type[0], values[0], data, StyleKeys::PADDING_LEFT_CALC_LENGTH),
                right: length_percentage_from_slot(padding_type[1], values[1], data, StyleKeys::PADDING_RIGHT_CALC_LENGTH),
                top: length_percentage_from_slot(padding_type[2], values[2], data, StyleKeys::PADDING_TOP_CALC_LENGTH),
                bottom: length_percentage_from_slot(padding_type[3], values[3], data, StyleKeys::PADDING_BOTTOM_CALC_LENGTH),
            }
        }
    }

    pub fn set_padding(&mut self, value: Rect<LengthPercentage>) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::PADDING_LEFT_CALC_LENGTH, value.left.into_raw()), (StyleKeys::PADDING_RIGHT_CALC_LENGTH, value.right.into_raw()), (StyleKeys::PADDING_TOP_CALC_LENGTH, value.top.into_raw()), (StyleKeys::PADDING_BOTTOM_CALC_LENGTH, value.bottom.into_raw())]);
        self.stamp_physical(StyleKeys::PADDING_ORDER, 8, 0b1111);

        let (lt, lv) = length_percentage_to_type_value(value.left);
        let (rt, rv) = length_percentage_to_type_value(value.right);
        let (tt, tv) = length_percentage_to_type_value(value.top);
        let (bt, bv) = length_percentage_to_type_value(value.bottom);

        let padding_type = [lt, rt, tt, bt];
        let padding_value = [lv.to_bits(), rv.to_bits(), tv.to_bits(), bv.to_bits()];

        let data = self.data_mut();

        unsafe {
            std::ptr::copy_nonoverlapping(
                padding_type.as_ptr(),
                data.as_mut_ptr().add(StyleKeys::PADDING_LEFT_TYPE as usize) as *mut i8,
                4,
            );

            let ptr = data
                .as_mut_ptr()
                .add(StyleKeys::PADDING_LEFT_VALUE as usize) as *mut u32;

            ptr.add(0).write_unaligned(padding_value[0]);
            ptr.add(1).write_unaligned(padding_value[1]);
            ptr.add(2).write_unaligned(padding_value[2]);
            ptr.add(3).write_unaligned(padding_value[3]);
        }
    }

    pub fn get_border(&self) -> Rect<LengthPercentage> {
        let data = self.data();
        unsafe {
            let mut border_type = [0i8; 4];

            std::ptr::copy_nonoverlapping(
                data.as_ptr().add(StyleKeys::BORDER_LEFT_TYPE as usize) as *const i8,
                border_type.as_mut_ptr(),
                4,
            );

            let ptr = data.as_ptr().add(StyleKeys::BORDER_LEFT_VALUE as usize) as *const u32;

            let values = [
                f32::from_bits(ptr.add(0).read_unaligned()),
                f32::from_bits(ptr.add(1).read_unaligned()),
                f32::from_bits(ptr.add(2).read_unaligned()),
                f32::from_bits(ptr.add(3).read_unaligned()),
            ];

            Rect {
                left: length_percentage_from_type_value(border_type[0], values[0]),
                right: length_percentage_from_type_value(border_type[1], values[1]),
                top: length_percentage_from_type_value(border_type[2], values[2]),
                bottom: length_percentage_from_type_value(border_type[3], values[3]),
            }
        }
    }

    pub fn set_border(&mut self, value: Rect<LengthPercentage>) {
        self.prepare_mut();
        let (lt, lv) = length_percentage_to_type_value(value.left);
        let (rt, rv) = length_percentage_to_type_value(value.right);
        let (tt, tv) = length_percentage_to_type_value(value.top);
        let (bt, bv) = length_percentage_to_type_value(value.bottom);

        let border_type = [lt, rt, tt, bt];
        let border_value = [lv.to_bits(), rv.to_bits(), tv.to_bits(), bv.to_bits()];

        let data = self.data_mut();

        unsafe {
            std::ptr::copy_nonoverlapping(
                border_type.as_ptr(),
                data.as_mut_ptr().add(StyleKeys::BORDER_LEFT_TYPE as usize) as *mut i8,
                4,
            );

            let ptr = data.as_mut_ptr().add(StyleKeys::BORDER_LEFT_VALUE as usize) as *mut u32;

            ptr.add(0).write_unaligned(border_value[0]);
            ptr.add(1).write_unaligned(border_value[1]);
            ptr.add(2).write_unaligned(border_value[2]);
            ptr.add(3).write_unaligned(border_value[3]);
        }
    }

    fn physical_size(&self) -> Size<Dimension> {
        let data = self.data();
        unsafe {
            let mut size_type = [0i8; 2];

            std::ptr::copy_nonoverlapping(
                data.as_ptr().add(StyleKeys::WIDTH_TYPE as usize) as *const i8,
                size_type.as_mut_ptr(),
                2,
            );

            let ptr = data.as_ptr().add(StyleKeys::WIDTH_VALUE as usize) as *const u32;

            Size {
                width: dimension_from_slot(
                    size_type[0],
                    f32::from_bits(ptr.add(0).read_unaligned()),
                    data, StyleKeys::WIDTH_CALC_LENGTH,
                ),
                height: dimension_from_slot(
                    size_type[1],
                    f32::from_bits(ptr.add(1).read_unaligned()),
                    data, StyleKeys::HEIGHT_CALC_LENGTH,
                ),
            }
        }
    }

    pub fn set_size(&mut self, value: Size<Dimension>) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::WIDTH_CALC_LENGTH, value.width.into_raw()), (StyleKeys::HEIGHT_CALC_LENGTH, value.height.into_raw())]);
        self.stamp_physical(StyleKeys::SIZE_ORDER, 12, 0b11);
        let (wt, wv) = dimension_to_type_value(value.width);
        let (ht, hv) = dimension_to_type_value(value.height);

        let size_type = [wt, ht];
        let size_value = [wv.to_bits(), hv.to_bits()];

        let data = self.data_mut();

        unsafe {
            std::ptr::copy_nonoverlapping(
                size_type.as_ptr(),
                data.as_mut_ptr().add(StyleKeys::WIDTH_TYPE as usize) as *mut i8,
                2,
            );

            let ptr = data.as_mut_ptr().add(StyleKeys::WIDTH_VALUE as usize) as *mut u32;

            ptr.add(0).write_unaligned(size_value[0]);
            ptr.add(1).write_unaligned(size_value[1]);
        }
    }

    pub fn width(&self) -> Dimension {
        dimension_from_slot(
            get_style_data_i8(self.data(), StyleKeys::WIDTH_TYPE),
            get_style_data_f32(self.data(), StyleKeys::WIDTH_VALUE),
            self.data(), StyleKeys::WIDTH_CALC_LENGTH,
        )
    }

    pub fn height(&self) -> Dimension {
        dimension_from_slot(
            get_style_data_i8(self.data(), StyleKeys::HEIGHT_TYPE),
            get_style_data_f32(self.data(), StyleKeys::HEIGHT_VALUE),
            self.data(), StyleKeys::HEIGHT_CALC_LENGTH,
        )
    }

    pub fn set_width(&mut self, value: Dimension) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::WIDTH_CALC_LENGTH, value.into_raw())]);
        self.stamp_physical(StyleKeys::SIZE_ORDER, 12, 0b1);
        let data = self.data_mut();
        let width = dimension_to_type_value(value);
        set_style_data_i8(data, StyleKeys::WIDTH_TYPE, width.0);
        set_style_data_f32(data, StyleKeys::WIDTH_VALUE, width.1);
    }

    pub fn set_height(&mut self, value: Dimension) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::HEIGHT_CALC_LENGTH, value.into_raw())]);
        self.stamp_physical(StyleKeys::SIZE_ORDER, 12, 0b10);
        let data = self.data_mut();
        let height = dimension_to_type_value(value);
        set_style_data_i8(data, StyleKeys::HEIGHT_TYPE, height.0);
        set_style_data_f32(data, StyleKeys::HEIGHT_VALUE, height.1);
    }

    fn physical_min_size(&self) -> Size<Dimension> {
        let data = self.data();
        unsafe {
            let mut size_type = [0i8; 2];

            std::ptr::copy_nonoverlapping(
                data.as_ptr().add(StyleKeys::MIN_WIDTH_TYPE as usize) as *const i8,
                size_type.as_mut_ptr(),
                2,
            );

            let ptr = data.as_ptr().add(StyleKeys::MIN_WIDTH_VALUE as usize) as *const u32;

            Size {
                width: dimension_from_slot(
                    size_type[0],
                    f32::from_bits(ptr.add(0).read_unaligned()),
                    data, StyleKeys::MIN_WIDTH_CALC_LENGTH,
                ),
                height: dimension_from_slot(
                    size_type[1],
                    f32::from_bits(ptr.add(1).read_unaligned()),
                    data, StyleKeys::MIN_HEIGHT_CALC_LENGTH,
                ),
            }
        }
    }

    pub fn set_min_size(&mut self, value: Size<Dimension>) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::MIN_WIDTH_CALC_LENGTH, value.width.into_raw()), (StyleKeys::MIN_HEIGHT_CALC_LENGTH, value.height.into_raw())]);
        self.stamp_physical(StyleKeys::SIZE_ORDER, 12, 0b1100);
        let (wt, wv) = dimension_to_type_value(value.width);
        let (ht, hv) = dimension_to_type_value(value.height);

        let size_type = [wt, ht];
        let size_value = [wv.to_bits(), hv.to_bits()];

        let data = self.data_mut();

        unsafe {
            std::ptr::copy_nonoverlapping(
                size_type.as_ptr(),
                data.as_mut_ptr().add(StyleKeys::MIN_WIDTH_TYPE as usize) as *mut i8,
                2,
            );

            let ptr = data.as_mut_ptr().add(StyleKeys::MIN_WIDTH_VALUE as usize) as *mut u32;

            ptr.add(0).write_unaligned(size_value[0]);
            ptr.add(1).write_unaligned(size_value[1]);
        }
    }

    pub fn set_min_width(&mut self, value: Dimension) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::MIN_WIDTH_CALC_LENGTH, value.into_raw())]);
        self.stamp_physical(StyleKeys::SIZE_ORDER, 12, 0b100);
        let data = self.data_mut();
        let width = dimension_to_type_value(value);
        set_style_data_i8(data, StyleKeys::MIN_WIDTH_TYPE, width.0);
        set_style_data_f32(data, StyleKeys::MIN_WIDTH_VALUE, width.1);
    }

    pub fn set_min_height(&mut self, value: Dimension) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::MIN_HEIGHT_CALC_LENGTH, value.into_raw())]);
        self.stamp_physical(StyleKeys::SIZE_ORDER, 12, 0b1000);
        let data = self.data_mut();
        let height = dimension_to_type_value(value);
        set_style_data_i8(data, StyleKeys::MIN_HEIGHT_TYPE, height.0);
        set_style_data_f32(data, StyleKeys::MIN_HEIGHT_VALUE, height.1);
    }

    fn physical_max_size(&self) -> Size<Dimension> {
        let data = self.data();
        unsafe {
            let mut size_type = [0i8; 2];

            std::ptr::copy_nonoverlapping(
                data.as_ptr().add(StyleKeys::MAX_WIDTH_TYPE as usize) as *const i8,
                size_type.as_mut_ptr(),
                2,
            );

            let ptr = data.as_ptr().add(StyleKeys::MAX_WIDTH_VALUE as usize) as *const u32;

            Size {
                width: dimension_from_slot(
                    size_type[0],
                    f32::from_bits(ptr.add(0).read_unaligned()),
                    data, StyleKeys::MAX_WIDTH_CALC_LENGTH,
                ),
                height: dimension_from_slot(
                    size_type[1],
                    f32::from_bits(ptr.add(1).read_unaligned()),
                    data, StyleKeys::MAX_HEIGHT_CALC_LENGTH,
                ),
            }
        }
    }

    pub fn set_max_size(&mut self, value: Size<Dimension>) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::MAX_WIDTH_CALC_LENGTH, value.width.into_raw()), (StyleKeys::MAX_HEIGHT_CALC_LENGTH, value.height.into_raw())]);
        self.stamp_physical(StyleKeys::SIZE_ORDER, 12, 0b110000);
        let (wt, wv) = dimension_to_type_value(value.width);
        let (ht, hv) = dimension_to_type_value(value.height);

        let size_type = [wt, ht];
        let size_value = [wv.to_bits(), hv.to_bits()];

        let data = self.data_mut();

        unsafe {
            std::ptr::copy_nonoverlapping(
                size_type.as_ptr(),
                data.as_mut_ptr().add(StyleKeys::MAX_WIDTH_TYPE as usize) as *mut i8,
                2,
            );

            let ptr = data.as_mut_ptr().add(StyleKeys::MAX_WIDTH_VALUE as usize) as *mut u32;

            ptr.add(0).write_unaligned(size_value[0]);
            ptr.add(1).write_unaligned(size_value[1]);
        }
    }

    pub fn get_aspect_ratio(&self) -> Option<f32> {
        let ratio = get_style_data_f32(self.data(), StyleKeys::ASPECT_RATIO);
        if ratio.is_nan() {
            return None;
        }
        Some(ratio)
    }

    pub fn set_aspect_ratio(&mut self, ratio: Option<f32>) {
        self.prepare_mut();
        let ratio = ratio.unwrap_or(f32::NAN);
        set_style_data_f32(self.data_mut(), StyleKeys::ASPECT_RATIO, ratio);
    }

    pub fn get_gap(&self) -> Size<LengthPercentage> {
        let data = self.data();
        unsafe {
            let mut gap_type = [0i8; 2];

            std::ptr::copy_nonoverlapping(
                data.as_ptr().add(StyleKeys::GAP_ROW_TYPE as usize) as *const i8,
                gap_type.as_mut_ptr(),
                2,
            );

            let ptr = data.as_ptr().add(StyleKeys::GAP_ROW_VALUE as usize) as *const u32;

            // width = column-gap (slot 1), height = row-gap (slot 0)
            Size {
                width: length_percentage_from_slot(
                    gap_type[1],
                    f32::from_bits(ptr.add(1).read_unaligned()),
                    data, StyleKeys::GAP_COLUMN_CALC_LENGTH,
                ),
                height: length_percentage_from_slot(
                    gap_type[0],
                    f32::from_bits(ptr.add(0).read_unaligned()),
                    data, StyleKeys::GAP_ROW_CALC_LENGTH,
                ),
            }
        }
    }

    /// Whether a `subgrid` template applies: not to a grid that is laid out independently of its parent.
    pub(crate) fn can_be_subgrid(&self) -> bool {
        self.get_display() == Display::Grid
            && self.size_containment() == 0
            && !self.get_position().is_out_of_flow()
    }

    /// Whether each gap is `normal`, which a subgrid takes from its parent. A gap of zero set by the
    /// author is written as -0.
    pub fn gap_is_normal(&self) -> Size<bool> {
        let data = self.data();
        let is_normal = |type_, value| {
            get_style_data_i8(data, type_) == 0 && get_style_data_f32(data, value).to_bits() == 0
        };
        Size {
            width: is_normal(StyleKeys::GAP_COLUMN_TYPE, StyleKeys::GAP_COLUMN_VALUE),
            height: is_normal(StyleKeys::GAP_ROW_TYPE, StyleKeys::GAP_ROW_VALUE),
        }
    }

    pub fn set_gap(&mut self, value: Size<LengthPercentage>) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::GAP_ROW_CALC_LENGTH, value.height.into_raw()), (StyleKeys::GAP_COLUMN_CALC_LENGTH, value.width.into_raw())]);
        let (rt, rv) = length_percentage_to_type_value(value.height);
        let (ct, cv) = length_percentage_to_type_value(value.width);

        let gap_type = [rt, ct];
        let gap_value = [rv.to_bits(), cv.to_bits()];

        let data = self.data_mut();

        unsafe {
            std::ptr::copy_nonoverlapping(
                gap_type.as_ptr(),
                data.as_mut_ptr().add(StyleKeys::GAP_ROW_TYPE as usize) as *mut i8,
                2,
            );

            let ptr = data.as_mut_ptr().add(StyleKeys::GAP_ROW_VALUE as usize) as *mut u32;

            ptr.add(0).write_unaligned(gap_value[0]);
            ptr.add(1).write_unaligned(gap_value[1]);
        }
    }

    pub fn get_align_items(&self) -> Option<AlignItems> {
        let value = get_style_data_i8(self.data(), StyleKeys::ALIGN_ITEMS);
        align_items_from_enum(value)
    }

    pub fn set_align_items(&mut self, value: Option<AlignItems>) {
        self.prepare_mut();
        let align = match value {
            Some(value) => align_items_to_enum(value),
            None => -1,
        };
        set_style_data_i8(self.data_mut(), StyleKeys::ALIGN_ITEMS, align);
    }

    pub fn get_align_self(&self) -> Option<AlignSelf> {
        let value = get_style_data_i8(self.data(), StyleKeys::ALIGN_SELF);
        align_self_from_enum(value)
    }

    pub fn set_align_self(&mut self, value: Option<AlignSelf>) {
        self.prepare_mut();
        let align = match value {
            Some(value) => align_self_to_enum(value),
            None => -1,
        };
        set_style_data_i8(self.data_mut(), StyleKeys::ALIGN_SELF, align);
    }

    pub fn get_align_content(&self) -> Option<AlignContent> {
        let value = get_style_data_i8(self.data(), StyleKeys::ALIGN_CONTENT);
        align_content_from_enum(value)
    }

    pub fn set_align_content(&mut self, value: Option<AlignContent>) {
        self.prepare_mut();
        let align = match value {
            Some(value) => align_content_to_enum(value),
            None => -1,
        };
        set_style_data_i8(self.data_mut(), StyleKeys::ALIGN_CONTENT, align);
    }

    pub fn get_justify_items(&self) -> Option<JustifyItems> {
        let value = get_style_data_i8(self.data(), StyleKeys::JUSTIFY_ITEMS);
        align_items_from_enum(value)
    }

    pub fn set_justify_items(&mut self, value: Option<JustifyItems>) {
        self.prepare_mut();
        let align = match value {
            Some(value) => align_items_to_enum(value),
            None => -1,
        };
        set_style_data_i8(self.data_mut(), StyleKeys::JUSTIFY_ITEMS, align);
    }

    pub fn get_justify_self(&self) -> Option<JustifySelf> {
        let value = get_style_data_i8(self.data(), StyleKeys::JUSTIFY_SELF);
        align_self_from_enum(value)
    }

    pub fn set_justify_self(&mut self, value: Option<JustifySelf>) {
        self.prepare_mut();
        let align = match value {
            Some(value) => align_self_to_enum(value),
            None => -1,
        };
        set_style_data_i8(self.data_mut(), StyleKeys::JUSTIFY_SELF, align);
    }

    pub fn get_justify_content(&self) -> Option<JustifyContent> {
        let value = get_style_data_i8(self.data(), StyleKeys::JUSTIFY_CONTENT);
        align_content_from_enum(value)
    }

    pub fn set_justify_content(&mut self, value: Option<JustifyContent>) {
        self.prepare_mut();
        let align = match value {
            Some(value) => align_content_to_enum(value),
            None => -1,
        };
        set_style_data_i8(self.data_mut(), StyleKeys::JUSTIFY_CONTENT, align);
    }

    pub fn get_text_align(&self) -> TextAlign {
        text_align_from_enum(get_style_data_i8(self.data(), StyleKeys::ALIGN)).unwrap()
    }

    pub fn set_text_align(&mut self, value: TextAlign) {
        self.prepare_mut();
        set_style_data_i8(self.data_mut(), StyleKeys::ALIGN, text_align_to_enum(value))
    }

    /// The box's direction: its own, else the one inherited from its parent.
    pub fn get_direction(&self) -> Direction {
        self.own_direction().unwrap_or(self.inherited_direction)
    }

    /// The direction set on this node, or None when it inherits from its parent.
    pub fn own_direction(&self) -> Option<Direction> {
        direction_from_enum(get_style_data_i8(self.data(), StyleKeys::DIRECTION))
    }

    pub fn set_direction(&mut self, value: Direction) {
        self.prepare_mut();
        set_style_data_i8(
            self.data_mut(),
            StyleKeys::DIRECTION,
            direction_to_enum(value),
        )
    }

    /// The writing mode set on this node, or None when it inherits from its parent.
    pub fn get_writing_mode(&self) -> Option<WritingMode> {
        if get_style_data_u8(self.data(), StyleKeys::WRITING_MODE_STATE) == 0 {
            return None;
        }
        crate::utils::writing_mode_from_enum(
            get_style_data_u8(self.data(), StyleKeys::WRITING_MODE) as i8,
        )
    }

    pub fn get_text_orientation(&self) -> Option<u8> {
        if get_style_data_u8(self.data(), StyleKeys::TEXT_ORIENTATION_STATE) == 0 {
            return None;
        }
        Some(get_style_data_u8(self.data(), StyleKeys::TEXT_ORIENTATION).min(2))
    }

    /// text-combine-upright: 0 none, 1 all, 2-4 digits (that many); None when inherited.
    pub fn get_text_combine_upright(&self) -> Option<u8> {
        if get_style_data_u8(self.data(), StyleKeys::TEXT_COMBINE_UPRIGHT_STATE) == 0 {
            return None;
        }
        Some(get_style_data_u8(self.data(), StyleKeys::TEXT_COMBINE_UPRIGHT).min(4))
    }

    pub fn set_writing_mode(&mut self, value: WritingMode) {
        self.prepare_mut();
        let data = self.data_mut();
        set_style_data_u8(
            data,
            StyleKeys::WRITING_MODE,
            crate::utils::writing_mode_to_enum(value) as u8,
        );
        set_style_data_u8(data, StyleKeys::WRITING_MODE_STATE, 1);
    }

    pub fn get_flex_direction(&self) -> FlexDirection {
        flex_direction_from_enum(get_style_data_i8(self.data(), StyleKeys::FLEX_DIRECTION)).unwrap()
    }

    pub fn set_flex_direction(&mut self, value: FlexDirection) {
        self.prepare_mut();
        set_style_data_i8(
            self.data_mut(),
            StyleKeys::FLEX_DIRECTION,
            flex_direction_to_enum(value),
        )
    }

    pub fn get_flex_wrap(&self) -> FlexWrap {
        flex_wrap_from_enum(get_style_data_i8(self.data(), StyleKeys::FLEX_WRAP)).unwrap()
    }

    pub fn set_flex_wrap(&mut self, value: FlexWrap) {
        self.prepare_mut();
        set_style_data_i8(
            self.data_mut(),
            StyleKeys::FLEX_WRAP,
            flex_wrap_to_enum(value),
        )
    }

    pub fn get_flex_grow(&self) -> f32 {
        get_style_data_f32(self.data(), StyleKeys::FLEX_GROW)
    }

    pub fn set_flex_grow(&mut self, value: f32) {
        self.prepare_mut();
        set_style_data_f32(self.data_mut(), StyleKeys::FLEX_GROW, value)
    }

    pub fn get_flex_shrink(&self) -> f32 {
        get_style_data_f32(self.data(), StyleKeys::FLEX_SHRINK)
    }

    pub fn set_flex_shrink(&mut self, value: f32) {
        self.prepare_mut();
        set_style_data_f32(self.data_mut(), StyleKeys::FLEX_SHRINK, value)
    }

    pub fn get_flex_basis(&self) -> Dimension {
        dimension_from_slot(
            get_style_data_i8(self.data(), StyleKeys::FLEX_BASIS_TYPE),
            get_style_data_f32(self.data(), StyleKeys::FLEX_BASIS_VALUE),
            self.data(), StyleKeys::FLEX_BASIS_CALC_LENGTH,
        )
    }

    pub fn set_flex_basis(&mut self, value: Dimension) {
        self.prepare_mut();
        self.set_calc_lengths(&[(StyleKeys::FLEX_BASIS_CALC_LENGTH, value.into_raw())]);
        let basis = dimension_to_type_value(value);

        let data = self.data_mut();
        set_style_data_i8(data, StyleKeys::FLEX_BASIS_TYPE, basis.0);
        set_style_data_f32(data, StyleKeys::FLEX_BASIS_VALUE, basis.1);
    }

    pub fn get_grid_auto_flow(&self) -> GridAutoFlow {
        grid_auto_flow_from_enum(get_style_data_i8(self.data(), StyleKeys::GRID_AUTO_FLOW)).unwrap()
    }

    pub fn set_grid_auto_flow(&mut self, value: GridAutoFlow) {
        self.prepare_mut();
        set_style_data_i8(
            self.data_mut(),
            StyleKeys::GRID_AUTO_FLOW,
            grid_auto_flow_to_enum(value),
        )
    }

    pub fn get_grid_lanes_direction(&self) -> GridLanesDirection {
        grid_lanes_direction_from_enum(get_style_data_i8(self.data(), StyleKeys::GRID_LANES_DIRECTION))
            .unwrap_or(GridLanesDirection::Normal)
    }

    pub fn set_grid_lanes_direction(&mut self, value: GridLanesDirection) {
        self.prepare_mut();
        set_style_data_i8(
            self.data_mut(),
            StyleKeys::GRID_LANES_DIRECTION,
            grid_lanes_direction_to_enum(value),
        )
    }

    /// `fit-tolerance`, or `None` for `normal` (1em of the node's font size).
    pub fn get_fit_tolerance(&self) -> Option<FitTolerance> {
        let data = self.data();
        let value = get_style_data_f32(data, StyleKeys::FIT_TOLERANCE_VALUE);
        match get_style_data_i8(data, StyleKeys::FIT_TOLERANCE_TYPE) {
            1 => Some(FitTolerance::length(value)),
            2 => Some(FitTolerance::percent(value)),
            3 => Some(FitTolerance::INFINITE),
            _ => None,
        }
    }

    /// Lengths are device px, percents a fraction; `None` is `normal`.
    pub fn set_fit_tolerance(&mut self, value: Option<FitTolerance>) {
        self.prepare_mut();
        let (t, v) = match value {
            None => (0, 0.0),
            Some(t) if t == FitTolerance::INFINITE => (3, 0.0),
            Some(t) => {
                let raw = t.0.into_raw();
                if raw.tag() == CompactLength::PERCENT_TAG {
                    (2, raw.value())
                } else {
                    (1, raw.value())
                }
            }
        };
        let data = self.data_mut();
        set_style_data_i8(data, StyleKeys::FIT_TOLERANCE_TYPE, t);
        set_style_data_f32(data, StyleKeys::FIT_TOLERANCE_VALUE, v);
    }

    /// Whether layout needs this node's font size to resolve `fit-tolerance: normal`.
    #[inline(always)]
    pub fn has_em_fit_tolerance(&self) -> bool {
        let data = self.data();
        get_style_data_i8(data, StyleKeys::DISPLAY) == display_to_enum(Display::GridLanes)
            && get_style_data_i8(data, StyleKeys::FIT_TOLERANCE_TYPE) == 0
    }

    pub fn get_grid_name(&self) -> Option<&str> {
        self.grid().grid_area.as_deref()
    }

    pub fn set_grid_area<T>(&mut self, name: T)
    where
        T: Into<Atom>,
    {
        let area = name.into();
        let name = area.trim();
        if name.is_empty() {
            self.grid_mut().grid_row_start = GridPlacement::Auto;
            self.grid_mut().grid_row_end = GridPlacement::Auto;
            self.grid_mut().grid_column_start = GridPlacement::Auto;
            self.grid_mut().grid_column_end = GridPlacement::Auto;
            self.grid_mut().grid_area = None;
            return;
        }

        // A lone area name; `2` or `span 2` go through the full parser.
        let is_ident = name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '-')
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            && !name.eq_ignore_ascii_case("auto")
            && !name.eq_ignore_ascii_case("span");
        if is_ident {
            let name: Atom = name.into();
            let start = GridPlacement::NamedLine(name.clone(), 0);
            let end = GridPlacement::NamedLine(name, 0);
            self.grid_mut().grid_row_start = start.clone();
            self.grid_mut().grid_row_end = end.clone();
            self.grid_mut().grid_column_start = start;
            self.grid_mut().grid_column_end = end;
            self.grid_mut().grid_area = Some(area);
            return;
        }

        let value = crate::utils::parse_grid_area(area.as_ref());
        if let Ok(value) = value {
            self.grid_mut().grid_row_start = value.row_start;
            self.grid_mut().grid_row_end = value.row_end;
            self.grid_mut().grid_column_start = value.column_start;
            self.grid_mut().grid_column_end = value.column_end;

            self.grid_mut().grid_area = crate::utils::get_grid_area(
                Line {
                    start: self.grid().grid_row_start.clone(),
                    end: self.grid().grid_row_end.clone(),
                },
                Line {
                    start: self.grid().grid_column_start.clone(),
                    end: self.grid().grid_column_end.clone(),
                },
            )
            .map(Atom::from);
        }
    }

    pub fn get_grid_row(&self) -> Line<GridPlacement<Atom>> {
        Line {
            start: self.grid().grid_row_start.clone(),
            end: self.grid().grid_row_end.clone(),
        }
    }
    pub fn set_grid_row(&mut self, value: Line<GridPlacement<Atom>>) {
        self.grid_mut().grid_row_start = value.start;
        self.grid_mut().grid_row_end = value.end;
    }
    pub fn set_grid_row_start(&mut self, value: GridPlacement<Atom>) {
        self.grid_mut().grid_row_start = value;
    }
    pub fn get_grid_row_css(&self) -> Option<String> {
        crate::utils::to_line_css(&self.grid().grid_row_start, &self.grid().grid_row_end)
    }
    pub fn set_grid_row_css(&mut self, value: &str) {
        if value.is_empty() {
            self.grid_mut().grid_row_start = GridPlacement::Auto;
            self.grid_mut().grid_row_end = GridPlacement::Auto;
        } else if let Ok(row) = crate::utils::parse_grid_placement_shorthand(value) {
            self.grid_mut().grid_row_start = row.0;
            self.grid_mut().grid_row_end = row.1;
        }
    }
    pub fn get_grid_row_start_css(&self) -> String {
        crate::utils::grid_placement_to_string(&self.grid().grid_row_start)
    }
    pub fn set_grid_row_start_css(&mut self, value: &str) {
        if value.is_empty() {
            self.grid_mut().grid_row_start = GridPlacement::Auto;
        } else if let Ok(start) = crate::utils::parse_grid_placement(value) {
            self.grid_mut().grid_row_start = start;
        }
    }
    pub fn set_grid_row_end(&mut self, value: GridPlacement<Atom>) {
        self.grid_mut().grid_row_end = value;
    }
    pub fn set_grid_row_end_css(&mut self, value: &str) {
        if value.is_empty() {
            self.grid_mut().grid_row_end = GridPlacement::Auto;
        } else if let Ok(start) = crate::utils::parse_grid_placement(value) {
            self.grid_mut().grid_row_end = start;
        }
    }

    pub fn get_grid_row_end_css(&self) -> String {
        crate::utils::grid_placement_to_string(&self.grid().grid_row_end)
    }

    pub fn get_grid_column(&self) -> Line<GridPlacement<Atom>> {
        Line {
            start: self.grid().grid_column_start.clone(),
            end: self.grid().grid_column_end.clone(),
        }
    }

    pub fn get_grid_column_start_css(&self) -> String {
        crate::utils::grid_placement_to_string(&self.grid().grid_column_start)
    }
    pub fn get_grid_column_end_css(&self) -> String {
        crate::utils::grid_placement_to_string(&self.grid().grid_column_end)
    }

    pub fn get_grid_column_css(&self) -> Option<String> {
        crate::utils::to_line_css(&self.grid().grid_column_start, &self.grid().grid_column_end)
    }

    pub fn set_grid_column(&mut self, value: Line<GridPlacement<Atom>>) {
        self.grid_mut().grid_column_start = value.start;
        self.grid_mut().grid_column_end = value.end;
    }

    pub fn set_grid_column_css(&mut self, value: &str) {
        if value.is_empty() {
            self.grid_mut().grid_column_start = GridPlacement::Auto;
            self.grid_mut().grid_column_end = GridPlacement::Auto;
        } else if let Ok(col) = crate::utils::parse_grid_placement_shorthand(value) {
            self.grid_mut().grid_column_start = col.0;
            self.grid_mut().grid_column_end = col.1;
        }
    }

    pub fn set_grid_column_start(&mut self, value: GridPlacement<Atom>) {
        self.grid_mut().grid_column_start = value;
    }
    pub fn set_grid_column_start_css(&mut self, value: &str) {
        if value.is_empty() {
            self.grid_mut().grid_column_start = GridPlacement::Auto;
        } else if let Ok(start) = crate::utils::parse_grid_placement(value) {
            self.grid_mut().grid_column_start = start;
        }
    }

    pub fn set_grid_column_end(&mut self, value: GridPlacement<Atom>) {
        self.grid_mut().grid_column_end = value;
    }
    pub fn set_grid_column_end_css(&mut self, value: &str) {
        if value.is_empty() {
            self.grid_mut().grid_column_end = GridPlacement::Auto;
        } else if let Ok(start) = crate::utils::parse_grid_placement(value) {
            self.grid_mut().grid_column_end = start;
        }
    }

    pub fn set_grid_template_rows_css(&mut self, value: &str) {
        if crate::utils::is_subgrid_template(value) {
            if let Some(template) = crate::utils::parse_subgrid(value) {
                let grid = self.grid_mut();
                grid.grid_template_rows = vec![];
                grid.grid_template_row_names = vec![];
                grid.grid_template_rows_raw = Some(Atom::from(value));
                grid.subgrid_rows = Some(Box::new(template));
            }
            return;
        }
        if value.is_empty() || value.trim().eq_ignore_ascii_case("none") {
            self.grid_mut().grid_template_rows = vec![];
            self.grid_mut().grid_template_row_names = vec![];
            self.grid_mut().grid_template_rows_raw = None;
            self.grid_mut().subgrid_rows = None;
        } else if let Ok(template) =
            crate::utils::parse_grid_template(value, self.get_device_scale())
        {
            self.grid_mut().grid_template_rows = template.0;
            self.grid_mut().subgrid_rows = None;
            self.grid_mut().grid_template_row_names = template.1;
            self.grid_mut().grid_template_rows_raw = Some(Atom::from(value));
        }
    }
    pub fn set_grid_template_rows(&mut self, value: Option<Vec<GridTemplateComponent<Atom>>>) {
        self.grid_mut().grid_template_rows = value.unwrap_or_default()
    }

    pub fn set_grid_template_columns_css(&mut self, value: &str) {
        if crate::utils::is_subgrid_template(value) {
            if let Some(template) = crate::utils::parse_subgrid(value) {
                let grid = self.grid_mut();
                grid.grid_template_columns = vec![];
                grid.grid_template_column_names = vec![];
                grid.grid_template_columns_raw = Some(Atom::from(value));
                grid.subgrid_columns = Some(Box::new(template));
            }
            return;
        }
        if value.is_empty() || value.trim().eq_ignore_ascii_case("none") {
            self.grid_mut().grid_template_columns = vec![];
            self.grid_mut().grid_template_column_names = vec![];
            self.grid_mut().grid_template_columns_raw = None;
            self.grid_mut().subgrid_columns = None;
        } else if let Ok(template) =
            crate::utils::parse_grid_template(value, self.get_device_scale())
        {
            self.grid_mut().grid_template_columns = template.0;
            self.grid_mut().subgrid_columns = None;
            self.grid_mut().grid_template_column_names = template.1;
            self.grid_mut().grid_template_columns_raw = Some(Atom::from(value));
        }
    }
    pub fn set_grid_template_columns(&mut self, value: Option<Vec<GridTemplateComponent<Atom>>>) {
        self.grid_mut().grid_template_columns = value.unwrap_or_default()
    }

    pub fn set_grid_auto_rows_css(&mut self, value: &str) {
        if value.is_empty() {
            self.grid_mut().grid_auto_rows_raw = None;
            self.grid_mut().grid_auto_rows = vec![];
        } else if let Ok(tracks) =
            crate::utils::parse_grid_auto_tracks(value, self.get_device_scale())
        {
            self.grid_mut().grid_auto_rows_raw = Some(Atom::from(value));
            self.grid_mut().grid_auto_rows = tracks
        }
    }

    pub fn set_grid_auto_rows(&mut self, value: Vec<TrackSizingFunction>) {
        self.grid_mut().grid_auto_rows = value
    }

    pub fn set_grid_auto_columns_css(&mut self, value: &str) {
        if value.is_empty() {
            self.grid_mut().grid_auto_columns_raw = None;
            self.grid_mut().grid_auto_columns = vec![];
        } else if let Ok(tracks) =
            crate::utils::parse_grid_auto_tracks(value, self.get_device_scale())
        {
            self.grid_mut().grid_auto_columns_raw = Some(Atom::from(value));
            self.grid_mut().grid_auto_columns = tracks
        }
    }

    pub fn set_grid_auto_columns(&mut self, value: Vec<TrackSizingFunction>) {
        self.grid_mut().grid_auto_columns = value
    }

    pub fn get_grid_template_rows(&self) -> &[GridTemplateComponent<Atom>] {
        self.grid().grid_template_rows.as_slice()
    }

    pub fn get_grid_template_rows_css(&self) -> Option<&str> {
        self.grid().grid_template_rows_raw.as_deref()
    }

    #[inline(always)]
    pub fn grid_template_row_names(&self) -> &[Vec<Atom>] {
        self.grid().grid_template_row_names.deref()
    }

    #[inline(always)]
    pub fn get_grid_template_columns(&self) -> &[GridTemplateComponent<Atom>] {
        self.grid().grid_template_columns.as_slice()
    }

    #[inline(always)]
    pub fn get_grid_template_columns_css(&self) -> Option<&str> {
        self.grid().grid_template_columns_raw.as_deref()
    }

    #[inline(always)]
    pub fn grid_template_column_names(&self) -> &[Vec<Atom>] {
        self.grid().grid_template_column_names.deref()
    }

    #[inline(always)]
    pub fn get_grid_auto_rows(&self) -> &[TrackSizingFunction] {
        self.grid().grid_auto_rows.as_slice()
    }

    #[inline(always)]
    pub fn get_grid_auto_rows_css(&self) -> Option<&str> {
        self.grid().grid_auto_rows_raw.as_deref()
    }

    #[inline(always)]
    pub fn get_grid_auto_columns(&self) -> &[TrackSizingFunction] {
        self.grid().grid_auto_columns.as_slice()
    }

    #[inline(always)]
    pub fn get_grid_auto_columns_css(&self) -> Option<&str> {
        self.grid().grid_auto_columns_raw.as_deref()
    }

    pub fn get_grid_template_areas(&self) -> &[GridTemplateArea<Atom>] {
        self.grid().grid_template_areas.as_slice()
    }

    pub fn get_grid_template_areas_css(&self) -> &str {
        self.grid().grid_template_areas_raw.as_ref()
    }

    pub fn set_grid_template_areas(&mut self, value: Vec<GridTemplateArea<Atom>>) {
        self.grid_mut().grid_template_areas_raw = Atom::from(
            crate::utils::grid_template_areas_to_string(value.as_slice()),
        );
        self.grid_mut().grid_template_areas = value;
    }

    pub fn get_item_is_list(&self) -> bool {
        get_style_data_u8(self.data(), StyleKeys::ITEM_IS_LIST) != 0
    }
    pub fn set_item_is_list(&mut self, value: bool) {
        self.prepare_mut();
        set_style_data_u8(
            self.data_mut(),
            StyleKeys::ITEM_IS_LIST,
            if value { 1 } else { 0 },
        );
    }

    pub fn get_item_is_list_item(&self) -> bool {
        get_style_data_u8(self.data(), StyleKeys::ITEM_IS_LIST_ITEM) != 0
    }
    pub fn set_item_is_list_item(&mut self, value: bool) {
        self.prepare_mut();
        set_style_data_u8(
            self.data_mut(),
            StyleKeys::ITEM_IS_LIST_ITEM,
            if value { 1 } else { 0 },
        );
    }

    pub fn raw(&self) -> (*const u8, usize) {
        (self.raw, STYLE_BUFFER_SIZE)
    }

    /// The index of the arena slot holding this style's bytes.
    pub fn slot(&self) -> usize {
        self.handle.index()
    }

    pub fn raw_mut(&mut self) -> (*mut u8, usize) {
        (self.raw, STYLE_BUFFER_SIZE)
    }

    // -- Transform buffer helpers --

    #[inline]
    pub fn transform_count(&self) -> u8 {
        self.data()[StyleKeys::TRANSFORM_COUNT as usize]
    }

    #[inline]
    pub fn transform_flags(&self) -> u8 {
        self.data()[StyleKeys::TRANSFORM_FLAGS as usize]
    }

    #[inline]
    pub fn has_transform_matrix(&self) -> bool {
        (self.transform_flags() & TRANSFORM_FLAG_HAS_MATRIX) != 0
    }

    #[inline]
    pub fn is_transform_3d(&self) -> bool {
        (self.transform_flags() & TRANSFORM_FLAG_IS_3D) != 0
    }

    #[inline]
    pub fn set_transform_count(&mut self, count: u8) {
        self.data_mut()[StyleKeys::TRANSFORM_COUNT as usize] = count;
    }

    #[inline]
    pub fn set_transform_flags(&mut self, flags: u8) {
        self.data_mut()[StyleKeys::TRANSFORM_FLAGS as usize] = flags;
    }

    pub fn set_transform_op(&mut self, slot: usize, op_type: TransformOpType, a: f32, b: f32) {
        debug_assert!(slot < MAX_INLINE_TRANSFORM_OPS);
        let base = StyleKeys::TRANSFORM_OP_0 as usize + slot * TRANSFORM_OP_SIZE;
        let buf = self.data_mut();
        buf[base] = op_type as u8;
        buf[base + 1] = 0; // padding
        buf[base + 2] = 0;
        buf[base + 3] = 0;
        let a_bytes = if cfg!(target_endian = "little") {
            a.to_le_bytes()
        } else {
            a.to_be_bytes()
        };
        let b_bytes = if cfg!(target_endian = "little") {
            b.to_le_bytes()
        } else {
            b.to_be_bytes()
        };
        buf[base + 4..base + 8].copy_from_slice(&a_bytes);
        buf[base + 8..base + 12].copy_from_slice(&b_bytes);
    }

    pub fn get_transform_op(&self, slot: usize) -> (TransformOpType, f32, f32) {
        debug_assert!(slot < MAX_INLINE_TRANSFORM_OPS);
        let base = StyleKeys::TRANSFORM_OP_0 as usize + slot * TRANSFORM_OP_SIZE;
        let buf = self.data();
        let op_type = TransformOpType::from_u8(buf[base]);
        let a = if cfg!(target_endian = "little") {
            f32::from_le_bytes([buf[base + 4], buf[base + 5], buf[base + 6], buf[base + 7]])
        } else {
            f32::from_be_bytes([buf[base + 4], buf[base + 5], buf[base + 6], buf[base + 7]])
        };
        let b = if cfg!(target_endian = "little") {
            f32::from_le_bytes([buf[base + 8], buf[base + 9], buf[base + 10], buf[base + 11]])
        } else {
            f32::from_be_bytes([buf[base + 8], buf[base + 9], buf[base + 10], buf[base + 11]])
        };
        (op_type, a, b)
    }

    pub fn set_transform_matrix(&mut self, matrix: &[f32; 16]) {
        let base = StyleKeys::TRANSFORM_MATRIX as usize;
        let buf = self.data_mut();
        for (i, &val) in matrix.iter().enumerate() {
            let offset = base + i * 4;
            let bytes = if cfg!(target_endian = "little") {
                val.to_le_bytes()
            } else {
                val.to_be_bytes()
            };
            buf[offset..offset + 4].copy_from_slice(&bytes);
        }
    }

    pub fn get_transform_matrix(&self) -> [f32; 16] {
        let base = StyleKeys::TRANSFORM_MATRIX as usize;
        let buf = self.data();
        let mut matrix = [0f32; 16];
        for i in 0..16 {
            let offset = base + i * 4;
            matrix[i] = if cfg!(target_endian = "little") {
                f32::from_le_bytes([
                    buf[offset],
                    buf[offset + 1],
                    buf[offset + 2],
                    buf[offset + 3],
                ])
            } else {
                f32::from_be_bytes([
                    buf[offset],
                    buf[offset + 1],
                    buf[offset + 2],
                    buf[offset + 3],
                ])
            };
        }
        matrix
    }

    pub fn clear_transform(&mut self) {
        let buf = self.data_mut();
        // Zero the entire transform region (422-559)
        for i in StyleKeys::TRANSFORM_COUNT as usize..StyleKeys::TRANSFORM_MATRIX as usize + 64 {
            buf[i] = 0;
        }
    }
}

impl CoreStyle for Style {
    type CustomIdent = Atom;

    #[inline(always)]
    fn box_generation_mode(&self) -> BoxGenerationMode {
        match self.get_display() {
            Display::None => BoxGenerationMode::None,
            _ => BoxGenerationMode::Normal,
        }
    }
    #[inline(always)]
    fn is_block(&self) -> bool {
        matches!(self.get_display(), Display::Block)
    }

    #[inline(always)]
    fn is_compressible_replaced(&self) -> bool {
        self.get_item_is_replaced()
    }

    #[inline(always)]
    fn box_sizing(&self) -> BoxSizing {
        self.get_box_sizing()
    }

    #[inline(always)]
    fn overflow(&self) -> Point<taffy::Overflow> {
        let flow = self.get_overflow();
        Point {
            x: flow.x.into(),
            y: flow.y.into(),
        }
    }

    #[inline(always)]
    fn scrollbar_width(&self) -> f32 {
        self.get_scrollbar_width()
    }

    #[inline(always)]
    fn position(&self) -> Position {
        self.get_position()
    }
    #[inline(always)]
    fn inset(&self) -> Rect<LengthPercentageAuto> {
        self.get_inset()
    }

    #[inline(always)]
    fn size(&self) -> Size<Dimension> {
        self.get_size()
    }

    #[inline(always)]
    fn min_size(&self) -> Size<LengthPercentageAuto> {
        self.get_min_size().map(dimension_to_length_percentage_auto)
    }

    #[inline(always)]
    fn max_size(&self) -> Size<LengthPercentageAuto> {
        self.get_max_size().map(dimension_to_length_percentage_auto)
    }

    #[inline(always)]
    fn aspect_ratio(&self) -> Option<f32> {
        self.get_aspect_ratio()
    }

    #[inline(always)]
    fn margin(&self) -> Rect<LengthPercentageAuto> {
        self.get_margin()
    }

    #[inline(always)]
    fn padding(&self) -> Rect<LengthPercentage> {
        self.get_padding()
    }
    #[inline(always)]
    fn border(&self) -> Rect<LengthPercentage> {
        self.get_border()
    }
}

impl BlockContainerStyle for Style {
    #[inline(always)]
    fn text_align(&self) -> TextAlign {
        self.get_text_align()
    }
}

impl BlockItemStyle for Style {
    #[inline(always)]
    fn is_table(&self) -> bool {
        self.table_part() == TABLE_PART_TABLE
    }

    #[inline(always)]
    fn float(&self) -> Float {
        self.get_float()
    }

    #[inline(always)]
    fn clear(&self) -> Clear {
        self.get_clear()
    }
}

impl FlexboxContainerStyle for Style {
    #[inline(always)]
    fn flex_direction(&self) -> FlexDirection {
        self.get_flex_direction()
    }

    #[inline(always)]
    fn flex_wrap(&self) -> FlexWrap {
        self.get_flex_wrap()
    }

    #[inline(always)]
    fn gap(&self) -> Size<LengthPercentage> {
        self.get_gap()
    }

    #[inline(always)]
    fn align_content(&self) -> AlignContent {
        self.get_align_content().unwrap_or(AlignContent::NORMAL)
    }

    #[inline(always)]
    fn align_items(&self) -> AlignItems {
        self.get_align_items().unwrap_or(AlignItems::NORMAL)
    }

    #[inline(always)]
    fn justify_content(&self) -> JustifyContent {
        self.get_justify_content().unwrap_or(JustifyContent::NORMAL)
    }
}

impl FlexboxItemStyle for Style {
    #[inline(always)]
    fn flex_basis(&self) -> Dimension {
        self.get_flex_basis()
    }

    #[inline(always)]
    fn flex_grow(&self) -> f32 {
        self.get_flex_grow()
    }

    #[inline(always)]
    fn flex_shrink(&self) -> f32 {
        self.get_flex_shrink()
    }

    #[inline(always)]
    fn align_self(&self) -> Option<AlignSelf> {
        self.get_align_self()
    }
}

impl GridContainerStyle for Style {
    type Repetition<'a>
        = &'a GridTemplateRepetition<Atom>
    where
        Self: 'a;

    type TemplateTrackList<'a>
        = core::iter::Map<
        core::slice::Iter<'a, GridTemplateComponent<Atom>>,
        fn(
            &'a GridTemplateComponent<Atom>,
        ) -> GenericGridTemplateComponent<Atom, &'a GridTemplateRepetition<Atom>>,
    >
    where
        Self: 'a;

    type AutoTrackList<'a>
        = core::iter::Copied<core::slice::Iter<'a, TrackSizingFunction>>
    where
        Self: 'a;
    type TemplateLineNames<'a>
        = core::iter::Map<
        core::slice::Iter<'a, Vec<Atom>>,
        fn(&Vec<Atom>) -> core::slice::Iter<'_, Atom>,
    >
    where
        Self: 'a;

    type GridTemplateAreas<'a>
        = core::iter::Cloned<core::slice::Iter<'a, GridTemplateArea<Atom>>>
    where
        Self: 'a;

    #[inline(always)]
    fn grid_template_rows(&self) -> Option<Self::TemplateTrackList<'_>> {
        Some(
            self.grid()
                .grid_template_rows
                .iter()
                .map(|value| value.as_component_ref()),
        )
    }

    #[inline(always)]
    fn grid_template_columns(&self) -> Option<Self::TemplateTrackList<'_>> {
        Some(
            self.grid()
                .grid_template_columns
                .iter()
                .map(|value| value.as_component_ref()),
        )
    }

    #[inline(always)]
    fn grid_auto_rows(&self) -> Self::AutoTrackList<'_> {
        self.grid().grid_auto_rows.iter().copied()
    }

    #[inline(always)]
    fn grid_auto_columns(&self) -> Self::AutoTrackList<'_> {
        self.grid().grid_auto_columns.iter().copied()
    }

    #[inline(always)]
    fn grid_template_areas(&self) -> Option<Self::GridTemplateAreas<'_>> {
        Some(self.grid().grid_template_areas.iter().cloned())
    }

    #[inline(always)]
    fn grid_template_column_names(&self) -> Option<Self::TemplateLineNames<'_>> {
        Some(
            self.grid()
                .grid_template_column_names
                .iter()
                .map(|names| names.iter()),
        )
    }

    #[inline(always)]
    fn grid_template_row_names(&self) -> Option<Self::TemplateLineNames<'_>> {
        Some(
            self.grid()
                .grid_template_row_names
                .iter()
                .map(|names| names.iter()),
        )
    }

    #[inline(always)]
    fn grid_auto_flow(&self) -> GridAutoFlow {
        self.get_grid_auto_flow()
    }

    #[inline(always)]
    fn grid_lanes_direction(&self) -> GridLanesDirection {
        self.get_grid_lanes_direction()
    }

    #[inline(always)]
    fn fit_tolerance(&self) -> FitTolerance {
        self.get_fit_tolerance().unwrap_or_else(|| {
            FitTolerance::length(DEFAULT_FONT_SIZE * self.get_device_scale())
        })
    }

    #[inline(always)]
    fn gap(&self) -> Size<LengthPercentage> {
        self.get_gap()
    }

    #[inline(always)]
    fn align_content(&self) -> AlignContent {
        self.get_align_content().unwrap_or(AlignContent::NORMAL)
    }

    #[inline(always)]
    fn justify_content(&self) -> JustifyContent {
        self.get_justify_content().unwrap_or(JustifyContent::NORMAL)
    }

    #[inline(always)]
    fn align_items(&self) -> AlignItems {
        self.get_align_items().unwrap_or(AlignItems::NORMAL)
    }

    #[inline(always)]
    fn justify_items(&self) -> AlignItems {
        self.get_justify_items().unwrap_or(AlignItems::NORMAL)
    }

    #[inline(always)]
    fn grid_template_tracks(&self, axis: AbsoluteAxis) -> Option<Self::TemplateTrackList<'_>> {
        match axis {
            AbsoluteAxis::Horizontal => self.grid_template_columns(),
            AbsoluteAxis::Vertical => self.grid_template_rows(),
        }
    }
}

impl GridItemStyle for Style {
    #[inline(always)]
    fn grid_row(&self) -> Line<GridPlacement<Atom>> {
        self.get_grid_row()
    }

    #[inline(always)]
    fn grid_column(&self) -> Line<GridPlacement<Atom>> {
        self.get_grid_column()
    }

    #[inline(always)]
    fn align_self(&self) -> Option<AlignSelf> {
        self.get_align_self()
    }

    #[inline(always)]
    fn justify_self(&self) -> Option<AlignSelf> {
        self.get_justify_self()
    }

    #[inline(always)]
    fn grid_placement(&self, axis: AbsoluteAxis) -> Line<GridPlacement<Atom>> {
        match axis {
            AbsoluteAxis::Horizontal => self.grid_column(),
            AbsoluteAxis::Vertical => self.grid_row(),
        }
    }
}

// Logical sides, in the order of a group's logical slots.
const BLOCK_START: usize = 0;
const INLINE_END: usize = 1;
const BLOCK_END: usize = 2;
const INLINE_START: usize = 3;

fn set_rect_side<T>(rect: &mut Rect<T>, side: usize, value: T) {
    match side {
        0 => rect.top = value,
        1 => rect.right = value,
        2 => rect.bottom = value,
        _ => rect.left = value,
    }
}

impl Style {
    /// For each physical side (top, right, bottom, left), the logical side on it in this box's
    /// writing mode and direction.
    fn logical_sides_on(&self) -> [usize; 4] {
        let rtl = self.get_direction() == Direction::Rtl;
        let (start, end) = if rtl {
            (INLINE_END, INLINE_START)
        } else {
            (INLINE_START, INLINE_END)
        };
        match self.writing_mode {
            WritingMode::HorizontalTb => [BLOCK_START, end, BLOCK_END, start],
            WritingMode::VerticalRl => [start, BLOCK_START, end, BLOCK_END],
            WritingMode::VerticalLr => [start, BLOCK_END, end, BLOCK_START],
        }
    }

    /// For each physical side, the logical slot that wins it: one written after the side's own
    /// physical value. None when the group has no logical values.
    #[inline]
    fn logical_winners(&self, order: StyleKeys) -> Option<[Option<usize>; 4]> {
        let at = order as usize;
        let stamps = &self.data()[at..at + 8];
        if stamps[4..8] == [0; 4] {
            return None;
        }
        let on = self.logical_sides_on();
        Some(std::array::from_fn(|side| {
            let logical = on[side];
            (stamps[4 + logical] > stamps[side]).then_some(logical)
        }))
    }

    fn logical_type_value(&self, types: StyleKeys, values: StyleKeys, slot: usize) -> (i8, f32) {
        let data = self.data();
        (
            data[types as usize + slot] as i8,
            f32::from_le_bytes(
                data[values as usize + slot * 4..values as usize + slot * 4 + 4]
                    .try_into()
                    .unwrap(),
            ),
        )
    }

    fn with_logical_sides<T>(
        &self,
        mut rect: Rect<T>,
        order: StyleKeys,
        types: StyleKeys,
        values: StyleKeys,
        decode: impl Fn(i8, f32) -> T,
    ) -> Rect<T> {
        if let Some(winners) = self.logical_winners(order) {
            for (side, winner) in winners.into_iter().enumerate() {
                if let Some(slot) = winner {
                    let (t, v) = self.logical_type_value(types, values, slot);
                    set_rect_side(&mut rect, side, decode(t, v));
                }
            }
        }
        rect
    }

    /// Margins with an `em` logical side resolved at the default font size; layout
    /// passes the node's own through `get_margin_em`.
    pub fn get_margin(&self) -> Rect<LengthPercentageAuto> {
        self.get_margin_em(DEFAULT_FONT_SIZE)
    }

    /// Margins, with `MARGIN_EM_TYPE` sides resolved against `font_size` (CSS px).
    pub fn get_margin_em(&self, font_size: f32) -> Rect<LengthPercentageAuto> {
        self.with_logical_sides(
            self.physical_margin(),
            StyleKeys::MARGIN_ORDER,
            StyleKeys::MARGIN_BLOCK_START_TYPE,
            StyleKeys::MARGIN_BLOCK_START_VALUE,
            |t, v| {
                if t == MARGIN_EM_TYPE {
                    LengthPercentageAuto::length(v * font_size)
                } else {
                    length_percentage_auto_from_type_value(t, v)
                }
            },
        )
    }

    /// Whether a logical margin side is in `em` (a block text element's UA margins).
    #[inline(always)]
    pub fn has_em_margin(&self) -> bool {
        let start = StyleKeys::MARGIN_BLOCK_START_TYPE as usize;
        self.data()[start..start + 4]
            .iter()
            .any(|t| *t as i8 == MARGIN_EM_TYPE)
    }

    /// The font size (CSS px) set on this style: `Some(Ok(px))`, `Some(Err(fraction of the
    /// parent's))`, or `None` when it inherits.
    #[inline(always)]
    pub fn own_font_size(&self) -> Option<Result<f32, f32>> {
        let data = self.data();
        if get_style_data_i8(data, StyleKeys::FONT_SIZE_STATE) == 0 {
            return None;
        }
        let value = get_style_data_f32(data, StyleKeys::FONT_SIZE);
        if get_style_data_i8(data, StyleKeys::FONT_SIZE_TYPE) == 1 {
            Some(Err(value / 100.0))
        } else if value > 0.0 {
            Some(Ok(value))
        } else {
            None
        }
    }

    pub fn get_padding(&self) -> Rect<LengthPercentage> {
        self.with_logical_sides(
            self.physical_padding(),
            StyleKeys::PADDING_ORDER,
            StyleKeys::PADDING_BLOCK_START_TYPE,
            StyleKeys::PADDING_BLOCK_START_VALUE,
            length_percentage_from_type_value,
        )
    }

    pub fn get_inset(&self) -> Rect<LengthPercentageAuto> {
        self.with_logical_sides(
            self.physical_inset(),
            StyleKeys::INSET_ORDER,
            StyleKeys::INSET_BLOCK_START_TYPE,
            StyleKeys::INSET_BLOCK_START_VALUE,
            length_percentage_auto_from_type_value,
        )
    }

    /// `pair` 0 size, 1 min size, 2 max size: inline-size is the width in horizontal text and
    /// the height in vertical text.
    fn with_logical_size(&self, mut size: Size<Dimension>, pair: usize) -> Size<Dimension> {
        let at = StyleKeys::SIZE_ORDER as usize;
        let stamps = &self.data()[at..at + 12];
        if stamps[6..12] == [0; 6] {
            return size;
        }
        let vertical = self.writing_mode != WritingMode::HorizontalTb;
        for axis in 0..2 {
            // The logical slot (inline 0, block 1) on this physical axis (width 0, height 1).
            let logical = if vertical { 1 - axis } else { axis };
            let physical_stamp = stamps[pair * 2 + axis];
            let slot = pair * 2 + logical;
            if stamps[6 + slot] > physical_stamp {
                let (t, v) = self.logical_type_value(
                    StyleKeys::INLINE_SIZE_TYPE,
                    StyleKeys::INLINE_SIZE_VALUE,
                    slot,
                );
                let value = dimension_from_type_value(t, v);
                if axis == 0 {
                    size.width = value;
                } else {
                    size.height = value;
                }
            }
        }
        size
    }

    /// Marks the physical slots in `mask` (see `StyleKeys::LOGICAL_SEQ`) as written now, so they
    /// win over older logical values. Free while the group has none.
    fn stamp_physical(&mut self, order: StyleKeys, len: usize, mask: u32) {
        stamp_physical(self.data_mut(), order, len, mask);
    }

    fn next_logical_stamp(&mut self) -> u8 {
        next_logical_stamp(self.data_mut())
    }

    fn set_logical_side(
        &mut self,
        order: StyleKeys,
        types: StyleKeys,
        values: StyleKeys,
        slot: usize,
        half: usize,
        (t, v): (i8, f32),
    ) {
        self.prepare_mut();
        let stamp = self.next_logical_stamp();
        let data = self.data_mut();
        data[order as usize + half + slot] = stamp;
        data[types as usize + slot] = t as u8;
        data[values as usize + slot * 4..values as usize + slot * 4 + 4]
            .copy_from_slice(&v.to_le_bytes());
    }

    /// Sets a logical margin side: 0 block-start, 1 inline-end, 2 block-end, 3 inline-start.
    pub fn set_logical_margin(&mut self, side: usize, value: LengthPercentageAuto) {
        self.set_logical_side(
            StyleKeys::MARGIN_ORDER,
            StyleKeys::MARGIN_BLOCK_START_TYPE,
            StyleKeys::MARGIN_BLOCK_START_VALUE,
            side,
            4,
            length_percentage_auto_to_type_value(value),
        );
    }

    /// Sets a logical margin side to `em` of the node's own font size; `scale` is the device
    /// scale the margin's px are in.
    pub fn set_logical_margin_em(&mut self, side: usize, em: f32, scale: f32) {
        self.set_logical_side(
            StyleKeys::MARGIN_ORDER,
            StyleKeys::MARGIN_BLOCK_START_TYPE,
            StyleKeys::MARGIN_BLOCK_START_VALUE,
            side,
            4,
            (MARGIN_EM_TYPE, em * scale),
        );
    }

    /// Sets the font size in CSS px, or with `percent` as a percentage of the parent's.
    pub fn set_font_size(&mut self, value: f32, percent: bool) {
        self.prepare_mut();
        let data = self.data_mut();
        set_style_data_f32(data, StyleKeys::FONT_SIZE, value);
        set_style_data_i8(data, StyleKeys::FONT_SIZE_TYPE, percent as i8);
        set_style_data_i8(data, StyleKeys::FONT_SIZE_STATE, 1);
    }

    /// Sets a logical padding side, as `set_logical_margin`.
    pub fn set_logical_padding(&mut self, side: usize, value: LengthPercentage) {
        self.set_logical_side(
            StyleKeys::PADDING_ORDER,
            StyleKeys::PADDING_BLOCK_START_TYPE,
            StyleKeys::PADDING_BLOCK_START_VALUE,
            side,
            4,
            length_percentage_to_type_value(value),
        );
    }

    /// Sets a logical inset side, as `set_logical_margin`.
    pub fn set_logical_inset(&mut self, side: usize, value: LengthPercentageAuto) {
        self.set_logical_side(
            StyleKeys::INSET_ORDER,
            StyleKeys::INSET_BLOCK_START_TYPE,
            StyleKeys::INSET_BLOCK_START_VALUE,
            side,
            4,
            length_percentage_auto_to_type_value(value),
        );
    }

    /// Sets a logical size: 0 inline-size, 1 block-size, 2 min-inline-size, 3 min-block-size,
    /// 4 max-inline-size, 5 max-block-size.
    pub fn set_logical_size(&mut self, slot: usize, value: Dimension) {
        self.set_logical_side(
            StyleKeys::SIZE_ORDER,
            StyleKeys::INLINE_SIZE_TYPE,
            StyleKeys::INLINE_SIZE_VALUE,
            slot,
            6,
            dimension_to_type_value(value),
        );
    }

    pub fn get_size(&self) -> Size<Dimension> {
        self.with_logical_size(self.physical_size(), 0)
    }

    pub fn get_min_size(&self) -> Size<Dimension> {
        self.limit_keywords(self.declared_min_size(), 0)
    }

    pub fn get_max_size(&self) -> Size<Dimension> {
        self.limit_keywords(self.declared_max_size(), 2)
    }

    fn declared_min_size(&self) -> Size<Dimension> {
        self.with_logical_size(self.physical_min_size(), 1)
    }

    fn declared_max_size(&self) -> Size<Dimension> {
        self.with_logical_size(self.physical_max_size(), 2)
    }

    /// The min-width, min-height, max-width and max-height that are sizing keywords.
    pub(crate) fn keyword_limit_values(&self) -> [Option<Dimension>; 4] {
        let (min, max) = (self.declared_min_size(), self.declared_max_size());
        [min.width, min.height, max.width, max.height].map(|v| is_sizing_keyword(v).then_some(v))
    }

    pub(crate) fn has_keyword_limits(&self) -> bool {
        let limits = self.keyword_limit_values();
        limits.iter().any(Option::is_some)
    }

    #[inline(always)]
    fn limit_keywords(&self, size: Size<Dimension>, slot: usize) -> Size<Dimension> {
        let resolve = |value: Dimension, slot: usize| match self.keyword_limits[slot] {
            Some(length) if is_sizing_keyword(value) => Dimension::length(length),
            _ => value,
        };
        Size {
            width: resolve(size.width, slot),
            height: resolve(size.height, slot + 1),
        }
    }
}

/// Marks the physical slots in `mask` (see `StyleKeys::LOGICAL_SEQ`) of a style buffer as written
/// now, so they win over older logical values. Free while the group has none.
pub(crate) fn stamp_physical(data: &mut [u8], order: StyleKeys, len: usize, mask: u32) {
    let at = order as usize;
    let half = len / 2;
    if data[at + half..at + len].iter().all(|&s| s == 0) {
        return;
    }
    let stamp = next_logical_stamp(data);
    for slot in 0..half {
        if mask & (1 << slot) != 0 {
            data[at + slot] = stamp;
        }
    }
}

/// The next write stamp. At the counter's end the stamps are renumbered by rank, which
/// keeps their order.
fn next_logical_stamp(data: &mut [u8]) -> u8 {
    const GROUPS: [(StyleKeys, usize); 4] = [
        (StyleKeys::MARGIN_ORDER, 8),
        (StyleKeys::PADDING_ORDER, 8),
        (StyleKeys::INSET_ORDER, 8),
        (StyleKeys::SIZE_ORDER, 12),
    ];
    let mut seq = data[StyleKeys::LOGICAL_SEQ as usize];
    if seq == u8::MAX {
        let mut used = [false; 256];
        for (order, len) in GROUPS {
            for &stamp in &data[order as usize..order as usize + len] {
                used[stamp as usize] = true;
            }
        }
        let mut rank = [0u8; 256];
        let mut next = 0u8;
        for stamp in 1..256 {
            if used[stamp] {
                next += 1;
                rank[stamp] = next;
            }
        }
        for (order, len) in GROUPS {
            for stamp in &mut data[order as usize..order as usize + len] {
                *stamp = rank[*stamp as usize];
            }
        }
        seq = next;
    }
    seq += 1;
    data[StyleKeys::LOGICAL_SEQ as usize] = seq;
    seq
}
