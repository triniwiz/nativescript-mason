//! CSS value & shorthand parsers + direct writer into `mason_core::Style`'s
//! 744-byte `StyleArena` buffer and `StateKeys` dirty bitmask.

use crate::vars::eval_calc;
use mason_core::style::{DisplayMode, Overflow, StateKeys, StyleKeys};
use mason_core::Style;
use rustc_hash::FxHashMap;
use serde::Serialize;
use taffy::{
    AlignContent, AlignItems, AlignSelf, BoxSizing, Clear, Dimension, Direction, Display,
    FlexDirection, FlexWrap, Float, JustifyContent, JustifyItems, JustifySelf, LengthPercentage,
    LengthPercentageAuto, Position, Rect, Size, TextAlign,
};

const STYLE_STATE_SET: u8 = 1;

/// Non-buffer / high-level computed properties kept alongside Mason's 744-byte
/// style buffer for platform view layers (Swift/UIKit & Kotlin/Android).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ExtraComputedStyle {
    pub opacity: Option<f32>,
    pub font_family: Option<String>,
    pub box_shadow: Option<String>,
    pub cursor: Option<String>,
    pub pointer_events: Option<String>,
    pub user_select: Option<String>,
    pub animation_name: Option<String>,
    pub animation_duration: Option<String>,
    pub animation_timing_function: Option<String>,
    pub animation_iteration_count: Option<String>,
    pub transition: Option<String>,
    pub content: Option<String>,
    pub background_raw: Option<String>,
    pub outline: Option<String>,
    pub transform_raw: Option<String>,
}

/// Resolved computed style produced for a single element after cascade & `var()` expansion.
#[derive(Debug, Clone)]
pub struct ComputedStyle {
    /// Final resolved `(property -> value)` map (after specificity, order, `!important`, and `var()` expansion).
    pub properties: FxHashMap<String, String>,
    /// Extra platform-layer properties not encoded in the 744-byte buffer.
    pub extra: ExtraComputedStyle,
    /// Resolved `color` (`0xAARRGGBB`) for `currentColor` inheritance.
    pub color: Option<u32>,
    /// Resolved `background-color` (`0xAARRGGBB`).
    pub background_color: Option<u32>,
    /// Resolved `font-size` in CSS px (inherited by children for `em` resolution).
    pub font_size: f32,
    /// Dirty `StateKeys` mask produced when applying to a `mason_core::Style`.
    pub dirty_state: StateKeys,
}

impl Default for ComputedStyle {
    fn default() -> Self {
        Self::with_inherited(16.0, None)
    }
}

impl ComputedStyle {
    pub fn with_inherited(parent_font_size: f32, parent_color: Option<u32>) -> Self {
        Self {
            properties: FxHashMap::default(),
            extra: ExtraComputedStyle::default(),
            color: parent_color,
            background_color: None,
            font_size: parent_font_size,
            dirty_state: StateKeys::empty(),
        }
    }

    /// Apply all resolved CSS declarations directly into a `mason_core::Style`
    /// buffer (zero FFI string marshaling) and populate `self.extra` & `self.dirty_state`.
    pub fn apply_to_mason_style(
        &mut self,
        style: Option<&mut Style>,
        root_font_size: f32,
        device_scale: f32,
    ) -> StateKeys {
        let mut dirty = StateKeys::empty();

        // 1. Resolve `font-size` and `color` first so `em` and `currentColor` see final values.
        if let Some(fs_raw) = self.properties.get("font-size").cloned() {
            if let Some(px) = parse_font_size(&fs_raw, self.font_size, root_font_size) {
                self.font_size = px;
            }
        }
        if let Some(col_raw) = self.properties.get("color").cloned() {
            if let Some(c) = parse_color(&col_raw, self.color) {
                self.color = Some(c);
            }
        }
        let current_color = self.color;
        let em = self.font_size;
        let scale = if device_scale > 0.0 { device_scale } else { 1.0 };

        // Order: apply shorthands before longhands so longhands always override shorthands cleanly.
        let mut shorthands = Vec::new();
        let mut longhands = Vec::new();
        for (k, v) in &self.properties {
            if is_shorthand(k) {
                shorthands.push((k.as_str(), v.as_str()));
            } else {
                longhands.push((k.as_str(), v.as_str()));
            }
        }

        let mut style = style;
        for (prop, val) in shorthands.into_iter().chain(longhands.into_iter()) {
            dirty |= apply_single_property(
                prop,
                val,
                style.as_deref_mut(),
                &mut self.extra,
                &mut self.background_color,
                current_color,
                em,
                root_font_size,
                scale,
            );
        }

        self.dirty_state = dirty;
        dirty
    }
}

fn is_shorthand(prop: &str) -> bool {
    matches!(
        prop,
        "margin"
            | "padding"
            | "inset"
            | "border"
            | "border-width"
            | "border-style"
            | "border-color"
            | "border-top"
            | "border-right"
            | "border-bottom"
            | "border-left"
            | "border-radius"
            | "flex"
            | "gap"
            | "overflow"
            | "background"
            | "text-decoration"
            | "font"
            | "animation"
    )
}

#[allow(clippy::too_many_arguments)]
fn apply_single_property(
    prop: &str,
    val: &str,
    mut style: Option<&mut Style>,
    extra: &mut ExtraComputedStyle,
    out_bg: &mut Option<u32>,
    current_color: Option<u32>,
    em: f32,
    rem: f32,
    scale: f32,
) -> StateKeys {
    let v = val.trim();
    if v.is_empty() {
        return StateKeys::empty();
    }
    let lower = v.to_ascii_lowercase();

    match prop {
        "display" => {
            if let Some(s) = style.as_deref_mut() {
                match lower.as_str() {
                    "none" => {
                        s.set_display(Display::None);
                        s.set_display_mode(DisplayMode::None);
                    }
                    "block" | "flow-root" => {
                        s.set_display(Display::Block);
                        s.set_display_mode(DisplayMode::Box);
                    }
                    "flex" => {
                        s.set_display(Display::Flex);
                        s.set_display_mode(DisplayMode::Box);
                    }
                    "inline-flex" => {
                        s.set_display(Display::Flex);
                        s.set_display_mode(DisplayMode::Inline);
                    }
                    "grid" => {
                        s.set_display(Display::Grid);
                        s.set_display_mode(DisplayMode::Box);
                    }
                    "inline-grid" => {
                        s.set_display(Display::Grid);
                        s.set_display_mode(DisplayMode::Inline);
                    }
                    "inline" => {
                        s.set_display(Display::Block);
                        s.set_display_mode(DisplayMode::Inline);
                    }
                    "inline-block" => {
                        s.set_display(Display::Block);
                        s.set_display_mode(DisplayMode::Inline);
                    }
                    "list-item" => {
                        s.set_display(Display::Block);
                        s.set_display_mode(DisplayMode::ListItem);
                    }
                    _ => return StateKeys::empty(),
                }
            }
            StateKeys::DISPLAY | StateKeys::DISPLAY_MODE
        }
        "position" => {
            let pos = match lower.as_str() {
                "relative" | "static" | "sticky" => Position::Relative,
                "absolute" | "fixed" => Position::Absolute,
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                s.set_position(pos);
            }
            StateKeys::POSITION
        }
        "box-sizing" => {
            let bs = match lower.as_str() {
                "border-box" => BoxSizing::BorderBox,
                "content-box" => BoxSizing::ContentBox,
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                s.set_box_sizing(bs);
            }
            StateKeys::BOX_SIZING
        }
        "direction" => {
            let dir = match lower.as_str() {
                "ltr" => Direction::Ltr,
                "rtl" => Direction::Rtl,
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                s.set_direction(dir);
            }
            StateKeys::DIRECTION
        }
        "flex-direction" => {
            let fd = match lower.as_str() {
                "row" => FlexDirection::Row,
                "row-reverse" => FlexDirection::RowReverse,
                "column" => FlexDirection::Column,
                "column-reverse" => FlexDirection::ColumnReverse,
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                s.set_flex_direction(fd);
            }
            StateKeys::FLEX_DIRECTION
        }
        "flex-wrap" => {
            let fw = match lower.as_str() {
                "nowrap" => FlexWrap::NoWrap,
                "wrap" => FlexWrap::Wrap,
                "wrap-reverse" => FlexWrap::WrapReverse,
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                s.set_flex_wrap(fw);
            }
            StateKeys::FLEX_WRAP
        }
        "flex-grow" => {
            if let Ok(n) = lower.parse::<f32>() {
                if let Some(s) = style.as_deref_mut() {
                    s.set_flex_grow(n);
                }
                return StateKeys::FLEX_GROW;
            }
            StateKeys::empty()
        }
        "flex-shrink" => {
            if let Ok(n) = lower.parse::<f32>() {
                if let Some(s) = style.as_deref_mut() {
                    s.set_flex_shrink(n);
                }
                return StateKeys::FLEX_SHRINK;
            }
            StateKeys::empty()
        }
        "flex-basis" => {
            if let Some(d) = parse_dimension(v, em, rem, scale) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_flex_basis(d);
                }
                return StateKeys::FLEX_BASIS;
            }
            StateKeys::empty()
        }
        "flex" => {
            let mut k = StateKeys::empty();
            let parts: Vec<&str> = v.split_ascii_whitespace().collect();
            match parts.as_slice() {
                ["none"] => {
                    if let Some(s) = style.as_deref_mut() {
                        s.set_flex_grow(0.0);
                        s.set_flex_shrink(0.0);
                        s.set_flex_basis(Dimension::auto());
                    }
                    k |= StateKeys::FLEX_GROW | StateKeys::FLEX_SHRINK | StateKeys::FLEX_BASIS;
                }
                ["auto"] => {
                    if let Some(s) = style.as_deref_mut() {
                        s.set_flex_grow(1.0);
                        s.set_flex_shrink(1.0);
                        s.set_flex_basis(Dimension::auto());
                    }
                    k |= StateKeys::FLEX_GROW | StateKeys::FLEX_SHRINK | StateKeys::FLEX_BASIS;
                }
                [a] => {
                    if let Ok(grow) = a.parse::<f32>() {
                        if let Some(s) = style.as_deref_mut() {
                            s.set_flex_grow(grow);
                            s.set_flex_shrink(1.0);
                            s.set_flex_basis(Dimension::length(0.0));
                        }
                        k |= StateKeys::FLEX_GROW | StateKeys::FLEX_SHRINK | StateKeys::FLEX_BASIS;
                    } else if let Some(d) = parse_dimension(a, em, rem, scale) {
                        if let Some(s) = style.as_deref_mut() {
                            s.set_flex_basis(d);
                        }
                        k |= StateKeys::FLEX_BASIS;
                    }
                }
                [a, b] => {
                    if let Ok(grow) = a.parse::<f32>() {
                        if let Some(s) = style.as_deref_mut() {
                            s.set_flex_grow(grow);
                        }
                        k |= StateKeys::FLEX_GROW;
                        if let Ok(shrink) = b.parse::<f32>() {
                            if let Some(s) = style.as_deref_mut() {
                                s.set_flex_shrink(shrink);
                            }
                            k |= StateKeys::FLEX_SHRINK;
                        } else if let Some(d) = parse_dimension(b, em, rem, scale) {
                            if let Some(s) = style.as_deref_mut() {
                                s.set_flex_basis(d);
                            }
                            k |= StateKeys::FLEX_BASIS;
                        }
                    }
                }
                [a, b, c] => {
                    if let (Ok(grow), Ok(shrink)) = (a.parse::<f32>(), b.parse::<f32>()) {
                        if let Some(s) = style.as_deref_mut() {
                            s.set_flex_grow(grow);
                            s.set_flex_shrink(shrink);
                            if let Some(d) = parse_dimension(c, em, rem, scale) {
                                s.set_flex_basis(d);
                            }
                        }
                        k |= StateKeys::FLEX_GROW | StateKeys::FLEX_SHRINK | StateKeys::FLEX_BASIS;
                    }
                }
                _ => {}
            }
            k
        }
        "align-items" => {
            if let Some(ai) = parse_align_items(&lower) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_align_items(ai);
                }
                return StateKeys::ALIGN_ITEMS;
            }
            StateKeys::empty()
        }
        "align-self" => {
            if let Some(a) = parse_align_self(&lower) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_align_self(a);
                }
                return StateKeys::ALIGN_SELF;
            }
            StateKeys::empty()
        }
        "align-content" => {
            if let Some(a) = parse_align_content(&lower) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_align_content(a);
                }
                return StateKeys::ALIGN_CONTENT;
            }
            StateKeys::empty()
        }
        "justify-content" => {
            if let Some(j) = parse_justify_content(&lower) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_justify_content(j);
                }
                return StateKeys::JUSTIFY_CONTENT;
            }
            StateKeys::empty()
        }
        "justify-items" => {
            if let Some(j) = parse_align_items(&lower) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_justify_items(j as Option<JustifyItems>);
                }
                return StateKeys::JUSTIFY_ITEMS;
            }
            StateKeys::empty()
        }
        "justify-self" => {
            if let Some(j) = parse_align_self(&lower) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_justify_self(j as Option<JustifySelf>);
                }
                return StateKeys::JUSTIFY_SELF;
            }
            StateKeys::empty()
        }
        "width" => {
            if let Some(d) = parse_dimension(v, em, rem, scale) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_width(d);
                }
                return StateKeys::SIZE;
            }
            StateKeys::empty()
        }
        "height" => {
            if let Some(d) = parse_dimension(v, em, rem, scale) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_height(d);
                }
                return StateKeys::SIZE;
            }
            StateKeys::empty()
        }
        "min-width" => {
            if let Some(d) = parse_dimension(v, em, rem, scale) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_min_width(d);
                }
                return StateKeys::MIN_SIZE;
            }
            StateKeys::empty()
        }
        "min-height" => {
            if let Some(d) = parse_dimension(v, em, rem, scale) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_min_height(d);
                }
                return StateKeys::MIN_SIZE;
            }
            StateKeys::empty()
        }
        "max-width" => {
            let d = if lower == "none" {
                Some(Dimension::auto())
            } else {
                parse_dimension(v, em, rem, scale)
            };
            if let Some(d) = d {
                if let Some(s) = style.as_deref_mut() {
                    let cur = s.get_max_size();
                    s.set_max_size(Size {
                        width: d,
                        height: cur.height,
                    });
                }
                return StateKeys::MAX_SIZE;
            }
            StateKeys::empty()
        }
        "max-height" => {
            let d = if lower == "none" {
                Some(Dimension::auto())
            } else {
                parse_dimension(v, em, rem, scale)
            };
            if let Some(d) = d {
                if let Some(s) = style.as_deref_mut() {
                    let cur = s.get_max_size();
                    s.set_max_size(Size {
                        width: cur.width,
                        height: d,
                    });
                }
                return StateKeys::MAX_SIZE;
            }
            StateKeys::empty()
        }
        "top" => set_inset_side(style, v, em, rem, scale, 0),
        "right" => set_inset_side(style, v, em, rem, scale, 1),
        "bottom" => set_inset_side(style, v, em, rem, scale, 2),
        "left" => set_inset_side(style, v, em, rem, scale, 3),
        "inset" => {
            if let Some(rect) = parse_4_lpa(v, em, rem, scale) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_inset(rect);
                }
                return StateKeys::INSET;
            }
            StateKeys::empty()
        }
        "margin" => {
            if let Some(rect) = parse_4_lpa(v, em, rem, scale) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_margin(rect);
                }
                return StateKeys::MARGIN;
            }
            StateKeys::empty()
        }
        "margin-top" => set_margin_side(style, v, em, rem, scale, 0),
        "margin-right" => set_margin_side(style, v, em, rem, scale, 1),
        "margin-bottom" => set_margin_side(style, v, em, rem, scale, 2),
        "margin-left" => set_margin_side(style, v, em, rem, scale, 3),
        "padding" => {
            if let Some(rect) = parse_4_lp(v, em, rem, scale) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_padding(rect);
                }
                return StateKeys::PADDING;
            }
            StateKeys::empty()
        }
        "padding-top" => set_padding_side(style, v, em, rem, scale, 0),
        "padding-right" => set_padding_side(style, v, em, rem, scale, 1),
        "padding-bottom" => set_padding_side(style, v, em, rem, scale, 2),
        "padding-left" => set_padding_side(style, v, em, rem, scale, 3),
        "gap" => {
            let parts: Vec<&str> = v.split_ascii_whitespace().collect();
            let (row, col) = match parts.as_slice() {
                [a] => {
                    let lp = parse_lp(a, em, rem, scale);
                    (lp, lp)
                }
                [a, b] => (parse_lp(a, em, rem, scale), parse_lp(b, em, rem, scale)),
                _ => (None, None),
            };
            if let (Some(r), Some(c)) = (row, col) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_gap(Size {
                        width: c,
                        height: r,
                    });
                }
                return StateKeys::GAP;
            }
            StateKeys::empty()
        }
        "row-gap" => {
            if let Some(r) = parse_lp(v, em, rem, scale) {
                if let Some(s) = style.as_deref_mut() {
                    let cur = s.get_gap();
                    s.set_gap(Size {
                        width: cur.width,
                        height: r,
                    });
                }
                return StateKeys::GAP;
            }
            StateKeys::empty()
        }
        "column-gap" => {
            if let Some(c) = parse_lp(v, em, rem, scale) {
                if let Some(s) = style.as_deref_mut() {
                    let cur = s.get_gap();
                    s.set_gap(Size {
                        width: c,
                        height: cur.height,
                    });
                }
                return StateKeys::GAP;
            }
            StateKeys::empty()
        }
        "overflow" => {
            let parts: Vec<&str> = lower.split_ascii_whitespace().collect();
            let (ox, oy) = match parts.as_slice() {
                [a] => {
                    let o = parse_overflow(a);
                    (o, o)
                }
                [a, b] => (parse_overflow(a), parse_overflow(b)),
                _ => (None, None),
            };
            if let (Some(x), Some(y)) = (ox, oy) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_overflow(taffy::Point { x, y });
                }
                return StateKeys::OVERFLOW | StateKeys::OVERFLOW_X | StateKeys::OVERFLOW_Y;
            }
            StateKeys::empty()
        }
        "overflow-x" => {
            if let Some(x) = parse_overflow(&lower) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_overflow_x(x);
                }
                return StateKeys::OVERFLOW_X;
            }
            StateKeys::empty()
        }
        "overflow-y" => {
            if let Some(y) = parse_overflow(&lower) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_overflow_y(y);
                }
                return StateKeys::OVERFLOW_Y;
            }
            StateKeys::empty()
        }
        "visibility" => {
            let byte = match lower.as_str() {
                "visible" => 0u8,
                "hidden" => 1u8,
                "collapse" => 2u8,
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                write_u8(s, StyleKeys::VISIBILITY, byte);
            }
            StateKeys::VISIBILITY
        }
        "z-index" => {
            let z = if lower == "auto" {
                Some(0i32)
            } else {
                lower.parse::<i32>().ok()
            };
            if let Some(z) = z {
                if let Some(s) = style.as_deref_mut() {
                    write_i32(s, StyleKeys::Z_INDEX, z);
                }
                return StateKeys::Z_INDEX;
            }
            StateKeys::empty()
        }
        "float" => {
            let f = match lower.as_str() {
                "none" => Float::None,
                "left" => Float::Left,
                "right" => Float::Right,
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                s.set_float(f);
            }
            StateKeys::FLOAT
        }
        "clear" => {
            let c = match lower.as_str() {
                "none" => Clear::None,
                "left" => Clear::Left,
                "right" => Clear::Right,
                "both" => Clear::Both,
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                s.set_clear(c);
            }
            StateKeys::CLEAR
        }
        "color" => {
            if let Some(argb) = parse_color(v, current_color) {
                if let Some(s) = style.as_deref_mut() {
                    write_u32(s, StyleKeys::FONT_COLOR, argb);
                    write_u8(s, StyleKeys::FONT_COLOR_STATE, STYLE_STATE_SET);
                }
                return StateKeys::FONT_COLOR;
            }
            StateKeys::empty()
        }
        "caret-color" => {
            if let Some(argb) = parse_color(v, current_color) {
                if let Some(s) = style.as_deref_mut() {
                    write_u32(s, StyleKeys::CARET_COLOR, argb);
                    write_u8(s, StyleKeys::CARET_COLOR_STATE, STYLE_STATE_SET);
                }
                return StateKeys::CARET_COLOR;
            }
            StateKeys::empty()
        }
        "background-color" => {
            if let Some(argb) = parse_color(v, current_color) {
                *out_bg = Some(argb);
                if let Some(s) = style.as_deref_mut() {
                    write_u32(s, StyleKeys::BACKGROUND_COLOR, argb);
                    write_u8(s, StyleKeys::BACKGROUND_COLOR_STATE, STYLE_STATE_SET);
                    write_u8(s, StyleKeys::BACKGROUND_COLOR_TYPE, 0);
                }
                return StateKeys::BACKGROUND_COLOR;
            }
            StateKeys::empty()
        }
        "background" => {
            extra.background_raw = Some(v.to_string());
            if let Some(argb) = parse_color(v, current_color) {
                *out_bg = Some(argb);
                if let Some(s) = style.as_deref_mut() {
                    write_u32(s, StyleKeys::BACKGROUND_COLOR, argb);
                    write_u8(s, StyleKeys::BACKGROUND_COLOR_STATE, STYLE_STATE_SET);
                    write_u8(s, StyleKeys::BACKGROUND_COLOR_TYPE, 0);
                }
                return StateKeys::BACKGROUND_COLOR;
            } else if lower == "none" {
                *out_bg = Some(0x0000_0000);
                if let Some(s) = style.as_deref_mut() {
                    write_u32(s, StyleKeys::BACKGROUND_COLOR, 0x0000_0000);
                    write_u8(s, StyleKeys::BACKGROUND_COLOR_STATE, STYLE_STATE_SET);
                }
                return StateKeys::BACKGROUND_COLOR;
            }
            StateKeys::empty()
        }
        "font-size" => {
            if let Some(px) = parse_font_size(v, em, rem) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_font_size(px * scale, false);
                    write_u8(s, StyleKeys::FONT_SIZE_STATE, STYLE_STATE_SET);
                }
                return StateKeys::FONT_SIZE;
            }
            StateKeys::empty()
        }
        "font-weight" => {
            let weight = match lower.as_str() {
                "normal" => Some(400),
                "bold" => Some(700),
                "bolder" => Some(700),
                "lighter" => Some(300),
                _ => lower.parse::<i32>().ok().map(|n| n.clamp(100, 900)),
            };
            if let Some(w) = weight {
                if let Some(s) = style.as_deref_mut() {
                    write_i32(s, StyleKeys::FONT_WEIGHT, w);
                    write_u8(s, StyleKeys::FONT_WEIGHT_STATE, STYLE_STATE_SET);
                }
                return StateKeys::FONT_WEIGHT;
            }
            StateKeys::empty()
        }
        "font-style" => {
            let fst = match lower.as_str() {
                "normal" => 0u8,
                "italic" => 1u8,
                s if s.starts_with("oblique") => 2u8,
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                write_u8(s, StyleKeys::FONT_STYLE_TYPE, fst);
                write_u8(s, StyleKeys::FONT_STYLE_STATE, STYLE_STATE_SET);
            }
            StateKeys::FONT_STYLE
        }
        "font-family" => {
            extra.font_family = Some(v.to_string());
            if let Some(s) = style.as_deref_mut() {
                write_u8(s, StyleKeys::FONT_FAMILY_STATE, STYLE_STATE_SET);
                write_u8(s, StyleKeys::FONT_RESOLVED_DIRTY, 1);
            }
            StateKeys::FONT_FAMILY
        }
        "line-height" => {
            if lower == "normal" {
                if let Some(s) = style.as_deref_mut() {
                    write_f32(s, StyleKeys::LINE_HEIGHT, 0.0);
                    write_u8(s, StyleKeys::LINE_HEIGHT_TYPE, 0);
                    write_u8(s, StyleKeys::LINE_HEIGHT_STATE, STYLE_STATE_SET);
                }
                return StateKeys::LINE_HEIGHT;
            }
            if let Ok(mult) = lower.parse::<f32>() {
                if let Some(s) = style.as_deref_mut() {
                    write_f32(s, StyleKeys::LINE_HEIGHT, mult);
                    write_u8(s, StyleKeys::LINE_HEIGHT_TYPE, 0);
                    write_u8(s, StyleKeys::LINE_HEIGHT_STATE, STYLE_STATE_SET);
                }
                return StateKeys::LINE_HEIGHT;
            }
            if let Some(px) = parse_px_length(v, em, rem) {
                if let Some(s) = style.as_deref_mut() {
                    write_f32(s, StyleKeys::LINE_HEIGHT, px * scale);
                    write_u8(s, StyleKeys::LINE_HEIGHT_TYPE, 1);
                    write_u8(s, StyleKeys::LINE_HEIGHT_STATE, STYLE_STATE_SET);
                }
                return StateKeys::LINE_HEIGHT;
            }
            StateKeys::empty()
        }
        "letter-spacing" => {
            let px = if lower == "normal" {
                Some(0.0)
            } else {
                parse_px_length(v, em, rem)
            };
            if let Some(px) = px {
                if let Some(s) = style.as_deref_mut() {
                    write_f32(s, StyleKeys::LETTER_SPACING, px * scale);
                    write_u8(s, StyleKeys::LETTER_SPACING_STATE, STYLE_STATE_SET);
                }
                return StateKeys::LETTER_SPACING;
            }
            StateKeys::empty()
        }
        "white-space" => {
            let ws = match lower.as_str() {
                "normal" => 0u8,
                "pre" => 1u8,
                "pre-wrap" => 2u8,
                "pre-line" => 3u8,
                "nowrap" => 4u8,
                "break-spaces" => 5u8,
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                write_u8(s, StyleKeys::WHITE_SPACE, ws);
                write_u8(s, StyleKeys::WHITE_SPACE_STATE, STYLE_STATE_SET);
            }
            StateKeys::WHITE_SPACE
        }
        "text-align" => {
            let (ta_taffy, ta_byte) = match lower.as_str() {
                "left" | "start" => (TextAlign::LegacyLeft, 1u8),
                "right" | "end" => (TextAlign::LegacyRight, 2u8),
                "center" => (TextAlign::LegacyCenter, 3u8),
                "justify" => (TextAlign::Auto, 4u8),
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                s.set_text_align(ta_taffy);
                write_u8(s, StyleKeys::TEXT_ALIGN, ta_byte);
                write_u8(s, StyleKeys::TEXT_ALIGN_STATE, STYLE_STATE_SET);
            }
            StateKeys::TEXT_ALIGN
        }
        "text-overflow" => {
            let to = match lower.as_str() {
                "clip" => 0u8,
                "ellipsis" => 1u8,
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                write_u8(s, StyleKeys::TEXT_OVERFLOW, to);
                write_u8(s, StyleKeys::TEXT_OVERFLOW_STATE, STYLE_STATE_SET);
            }
            StateKeys::TEXT_OVERFLOW
        }
        "text-transform" => {
            let tt = match lower.as_str() {
                "none" => 0u8,
                "capitalize" => 1u8,
                "uppercase" => 2u8,
                "lowercase" => 3u8,
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                write_u8(s, StyleKeys::TEXT_TRANSFORM, tt);
                write_u8(s, StyleKeys::TEXT_TRANSFORM_STATE, STYLE_STATE_SET);
            }
            StateKeys::TEXT_TRANSFORM
        }
        "text-decoration" | "text-decoration-line" => {
            let mut has_under = false;
            let mut has_over = false;
            let mut has_through = false;
            let mut has_none = false;
            let mut dec_style = None;
            let mut dec_color = None;
            for tok in v.split_ascii_whitespace() {
                match tok.to_ascii_lowercase().as_str() {
                    "none" => has_none = true,
                    "underline" => has_under = true,
                    "overline" => has_over = true,
                    "line-through" => has_through = true,
                    "solid" => dec_style = Some(0u8),
                    "double" => dec_style = Some(1u8),
                    "dotted" => dec_style = Some(2u8),
                    "dashed" => dec_style = Some(3u8),
                    "wavy" => dec_style = Some(4u8),
                    _ => {
                        if let Some(c) = parse_color(tok, current_color) {
                            dec_color = Some(c);
                        }
                    }
                }
            }
            let mut k = StateKeys::empty();
            let line_byte = if has_none {
                Some(0u8)
            } else {
                match (has_under, has_over, has_through) {
                    (true, false, false) => Some(1),
                    (false, true, false) => Some(2),
                    (true, true, false) => Some(3),
                    (false, false, true) => Some(4),
                    (true, false, true) => Some(5),
                    (false, true, true) => Some(6),
                    (true, true, true) => Some(7),
                    (false, false, false) => None,
                }
            };
            if let Some(lb) = line_byte {
                if let Some(s) = style.as_deref_mut() {
                    write_u8(s, StyleKeys::DECORATION_LINE, lb);
                    write_u8(s, StyleKeys::DECORATION_LINE_STATE, STYLE_STATE_SET);
                }
                k |= StateKeys::DECORATION_LINE;
            }
            if let Some(ds) = dec_style {
                if let Some(s) = style.as_deref_mut() {
                    write_u8(s, StyleKeys::DECORATION_STYLE, ds);
                    write_u8(s, StyleKeys::DECORATION_STYLE_STATE, STYLE_STATE_SET);
                }
                k |= StateKeys::DECORATION_STYLE;
            }
            if let Some(dc) = dec_color {
                if let Some(s) = style.as_deref_mut() {
                    write_u32(s, StyleKeys::DECORATION_COLOR, dc);
                    write_u8(s, StyleKeys::DECORATION_COLOR_STATE, STYLE_STATE_SET);
                }
                k |= StateKeys::DECORATION_COLOR;
            }
            k
        }
        "text-decoration-color" => {
            if let Some(c) = parse_color(v, current_color) {
                if let Some(s) = style.as_deref_mut() {
                    write_u32(s, StyleKeys::DECORATION_COLOR, c);
                    write_u8(s, StyleKeys::DECORATION_COLOR_STATE, STYLE_STATE_SET);
                }
                return StateKeys::DECORATION_COLOR;
            }
            StateKeys::empty()
        }
        "text-decoration-style" => {
            let ds = match lower.as_str() {
                "solid" => 0u8,
                "double" => 1u8,
                "dotted" => 2u8,
                "dashed" => 3u8,
                "wavy" => 4u8,
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                write_u8(s, StyleKeys::DECORATION_STYLE, ds);
                write_u8(s, StyleKeys::DECORATION_STYLE_STATE, STYLE_STATE_SET);
            }
            StateKeys::DECORATION_STYLE
        }
        "border" => apply_border_shorthand(style, v, current_color, em, rem, scale, None),
        "border-top" => apply_border_shorthand(style, v, current_color, em, rem, scale, Some(0)),
        "border-right" => apply_border_shorthand(style, v, current_color, em, rem, scale, Some(1)),
        "border-bottom" => apply_border_shorthand(style, v, current_color, em, rem, scale, Some(2)),
        "border-left" => apply_border_shorthand(style, v, current_color, em, rem, scale, Some(3)),
        "border-width" => {
            if let Some(rect) = parse_4_lp(v, em, rem, scale) {
                if let Some(s) = style.as_deref_mut() {
                    s.set_border(rect);
                }
                return StateKeys::BORDER;
            }
            StateKeys::empty()
        }
        "border-top-width" => set_border_width_side(style, v, em, rem, scale, 0),
        "border-right-width" => set_border_width_side(style, v, em, rem, scale, 1),
        "border-bottom-width" => set_border_width_side(style, v, em, rem, scale, 2),
        "border-left-width" => set_border_width_side(style, v, em, rem, scale, 3),
        "border-style" => {
            if let Some(bs) = parse_border_style_byte(&lower) {
                if let Some(s) = style.as_deref_mut() {
                    write_u8(s, StyleKeys::BORDER_TOP_STYLE, bs);
                    write_u8(s, StyleKeys::BORDER_RIGHT_STYLE, bs);
                    write_u8(s, StyleKeys::BORDER_BOTTOM_STYLE, bs);
                    write_u8(s, StyleKeys::BORDER_LEFT_STYLE, bs);
                }
                return StateKeys::BORDER_STYLE;
            }
            StateKeys::empty()
        }
        "border-color" => {
            if let Some(c) = parse_color(v, current_color) {
                if let Some(s) = style.as_deref_mut() {
                    write_u32(s, StyleKeys::BORDER_TOP_COLOR, c);
                    write_u32(s, StyleKeys::BORDER_RIGHT_COLOR, c);
                    write_u32(s, StyleKeys::BORDER_BOTTOM_COLOR, c);
                    write_u32(s, StyleKeys::BORDER_LEFT_COLOR, c);
                }
                return StateKeys::BORDER_COLOR;
            }
            StateKeys::empty()
        }
        "border-top-color" => set_border_color_side(style, v, current_color, StyleKeys::BORDER_TOP_COLOR),
        "border-right-color" => set_border_color_side(style, v, current_color, StyleKeys::BORDER_RIGHT_COLOR),
        "border-bottom-color" => set_border_color_side(style, v, current_color, StyleKeys::BORDER_BOTTOM_COLOR),
        "border-left-color" => set_border_color_side(style, v, current_color, StyleKeys::BORDER_LEFT_COLOR),
        "border-radius" => {
            let parts: Vec<&str> = v.split_ascii_whitespace().collect();
            let parsed: Vec<(u8, f32)> = parts
                .iter()
                .filter_map(|p| parse_radius_value(p, em, rem, scale))
                .collect();
            if parsed.is_empty() {
                return StateKeys::empty();
            }
            let (tl, tr, br, bl) = match parsed.as_slice() {
                [a] => (*a, *a, *a, *a),
                [a, b] => (*a, *b, *a, *b),
                [a, b, c] => (*a, *b, *c, *b),
                [a, b, c, d, ..] => (*a, *b, *c, *d),
                _ => return StateKeys::empty(),
            };
            if let Some(s) = style.as_deref_mut() {
                write_corner_radius(s, tl, StyleKeys::BORDER_RADIUS_TOP_LEFT_X_TYPE, StyleKeys::BORDER_RADIUS_TOP_LEFT_Y_TYPE, StyleKeys::BORDER_RADIUS_TOP_LEFT_X_VALUE, StyleKeys::BORDER_RADIUS_TOP_LEFT_Y_VALUE);
                write_corner_radius(s, tr, StyleKeys::BORDER_RADIUS_TOP_RIGHT_X_TYPE, StyleKeys::BORDER_RADIUS_TOP_RIGHT_Y_TYPE, StyleKeys::BORDER_RADIUS_TOP_RIGHT_X_VALUE, StyleKeys::BORDER_RADIUS_TOP_RIGHT_Y_VALUE);
                write_corner_radius(s, br, StyleKeys::BORDER_RADIUS_BOTTOM_RIGHT_X_TYPE, StyleKeys::BORDER_RADIUS_BOTTOM_RIGHT_Y_TYPE, StyleKeys::BORDER_RADIUS_BOTTOM_RIGHT_X_VALUE, StyleKeys::BORDER_RADIUS_BOTTOM_RIGHT_Y_VALUE);
                write_corner_radius(s, bl, StyleKeys::BORDER_RADIUS_BOTTOM_LEFT_X_TYPE, StyleKeys::BORDER_RADIUS_BOTTOM_LEFT_Y_TYPE, StyleKeys::BORDER_RADIUS_BOTTOM_LEFT_X_VALUE, StyleKeys::BORDER_RADIUS_BOTTOM_LEFT_Y_VALUE);
            }
            StateKeys::BORDER_RADIUS
        }
        "opacity" => {
            if let Ok(op) = lower.parse::<f32>() {
                extra.opacity = Some(op.clamp(0.0, 1.0));
            }
            StateKeys::empty()
        }
        "box-shadow" => {
            extra.box_shadow = Some(v.to_string());
            StateKeys::empty()
        }
        "cursor" => {
            extra.cursor = Some(lower);
            StateKeys::empty()
        }
        "pointer-events" => {
            extra.pointer_events = Some(lower);
            StateKeys::empty()
        }
        "user-select" | "-webkit-user-select" => {
            extra.user_select = Some(lower);
            StateKeys::empty()
        }
        "outline" => {
            extra.outline = Some(v.to_string());
            StateKeys::empty()
        }
        "transform" => {
            extra.transform_raw = Some(v.to_string());
            StateKeys::empty()
        }
        "content" => {
            extra.content = Some(v.to_string());
            StateKeys::empty()
        }
        "transition" => {
            extra.transition = Some(v.to_string());
            StateKeys::empty()
        }
        "animation" => {
            let toks: Vec<&str> = v.split_ascii_whitespace().collect();
            if let Some(first) = toks.first() {
                if first.eq_ignore_ascii_case("none") {
                    extra.animation_name = Some("none".to_string());
                } else {
                    // Heuristic: first non-time/non-timing/non-keyword token is animation-name
                    for t in &toks {
                        let tl = t.to_ascii_lowercase();
                        if tl.ends_with("ms") || tl.ends_with('s') && tl[..tl.len() - 1].parse::<f32>().is_ok() {
                            if extra.animation_duration.is_none() {
                                extra.animation_duration = Some(tl);
                            }
                        } else if matches!(tl.as_str(), "infinite" | "alternate" | "reverse" | "forwards" | "backwards" | "both" | "running" | "paused") {
                            if tl == "infinite" {
                                extra.animation_iteration_count = Some(tl);
                            }
                        } else if matches!(tl.as_str(), "linear" | "ease" | "ease-in" | "ease-out" | "ease-in-out" | "step-start" | "step-end") || tl.starts_with("steps(") || tl.starts_with("cubic-bezier(") {
                            extra.animation_timing_function = Some(tl);
                        } else if extra.animation_name.is_none() {
                            extra.animation_name = Some((*t).to_string());
                        }
                    }
                }
            }
            StateKeys::empty()
        }
        "animation-name" => {
            extra.animation_name = Some(v.to_string());
            StateKeys::empty()
        }
        "animation-duration" => {
            extra.animation_duration = Some(v.to_string());
            StateKeys::empty()
        }
        "animation-timing-function" => {
            extra.animation_timing_function = Some(v.to_string());
            StateKeys::empty()
        }
        "animation-iteration-count" => {
            extra.animation_iteration_count = Some(v.to_string());
            StateKeys::empty()
        }
        _ => StateKeys::empty(),
    }
}

// ---------------------------------------------------------------------------
// Direct Mason StyleArena byte helpers
// ---------------------------------------------------------------------------

#[inline]
fn write_u8(style: &mut Style, key: StyleKeys, val: u8) {
    style.data_mut()[key as usize] = val;
}

#[inline]
fn write_u32(style: &mut Style, key: StyleKeys, val: u32) {
    let off = key as usize;
    style.data_mut()[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

#[inline]
fn write_i32(style: &mut Style, key: StyleKeys, val: i32) {
    let off = key as usize;
    style.data_mut()[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

#[inline]
fn write_f32(style: &mut Style, key: StyleKeys, val: f32) {
    let off = key as usize;
    style.data_mut()[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

fn write_corner_radius(
    style: &mut Style,
    (ty, val): (u8, f32),
    xt: StyleKeys,
    yt: StyleKeys,
    xv: StyleKeys,
    yv: StyleKeys,
) {
    write_u8(style, xt, ty);
    write_u8(style, yt, ty);
    write_f32(style, xv, val);
    write_f32(style, yv, val);
}

fn set_inset_side(
    mut style: Option<&mut Style>,
    v: &str,
    em: f32,
    rem: f32,
    scale: f32,
    side: u8,
) -> StateKeys {
    let Some(lpa) = parse_lpa(v, em, rem, scale) else {
        return StateKeys::empty();
    };
    if let Some(s) = style.as_deref_mut() {
        match side {
            0 => s.set_top_inset(lpa),
            1 => s.set_right_inset(lpa),
            2 => s.set_bottom_inset(lpa),
            _ => s.set_left_inset(lpa),
        }
    }
    StateKeys::INSET
}

fn set_margin_side(
    mut style: Option<&mut Style>,
    v: &str,
    em: f32,
    rem: f32,
    scale: f32,
    side: u8,
) -> StateKeys {
    let Some(lpa) = parse_lpa(v, em, rem, scale) else {
        return StateKeys::empty();
    };
    if let Some(s) = style.as_deref_mut() {
        match side {
            0 => s.set_top_margin(lpa),
            1 => s.set_right_margin(lpa),
            2 => s.set_bottom_margin(lpa),
            _ => s.set_left_margin(lpa),
        }
    }
    StateKeys::MARGIN
}

fn set_padding_side(
    mut style: Option<&mut Style>,
    v: &str,
    em: f32,
    rem: f32,
    scale: f32,
    side: u8,
) -> StateKeys {
    let Some(lp) = parse_lp(v, em, rem, scale) else {
        return StateKeys::empty();
    };
    if let Some(s) = style.as_deref_mut() {
        let mut r = s.get_padding();
        match side {
            0 => r.top = lp,
            1 => r.right = lp,
            2 => r.bottom = lp,
            _ => r.left = lp,
        }
        s.set_padding(r);
    }
    StateKeys::PADDING
}

fn set_border_width_side(
    mut style: Option<&mut Style>,
    v: &str,
    em: f32,
    rem: f32,
    scale: f32,
    side: u8,
) -> StateKeys {
    let Some(lp) = parse_border_width_lp(v, em, rem, scale) else {
        return StateKeys::empty();
    };
    if let Some(s) = style.as_deref_mut() {
        let mut r = s.get_border();
        match side {
            0 => r.top = lp,
            1 => r.right = lp,
            2 => r.bottom = lp,
            _ => r.left = lp,
        }
        s.set_border(r);
    }
    StateKeys::BORDER
}

fn set_border_color_side(
    mut style: Option<&mut Style>,
    v: &str,
    current_color: Option<u32>,
    key: StyleKeys,
) -> StateKeys {
    if let Some(c) = parse_color(v, current_color) {
        if let Some(s) = style.as_deref_mut() {
            write_u32(s, key, c);
        }
        return StateKeys::BORDER_COLOR;
    }
    StateKeys::empty()
}

fn apply_border_shorthand(
    mut style: Option<&mut Style>,
    v: &str,
    current_color: Option<u32>,
    em: f32,
    rem: f32,
    scale: f32,
    side: Option<u8>,
) -> StateKeys {
    let lower = v.to_ascii_lowercase();
    if lower == "none" || lower == "0" {
        let lp = LengthPercentage::length(0.0);
        if let Some(s) = style.as_deref_mut() {
            match side {
                None => {
                    s.set_border(Rect {
                        left: lp,
                        right: lp,
                        top: lp,
                        bottom: lp,
                    });
                    write_u8(s, StyleKeys::BORDER_TOP_STYLE, 0);
                    write_u8(s, StyleKeys::BORDER_RIGHT_STYLE, 0);
                    write_u8(s, StyleKeys::BORDER_BOTTOM_STYLE, 0);
                    write_u8(s, StyleKeys::BORDER_LEFT_STYLE, 0);
                }
                Some(sd) => {
                    let mut r = s.get_border();
                    match sd {
                        0 => {
                            r.top = lp;
                            write_u8(s, StyleKeys::BORDER_TOP_STYLE, 0);
                        }
                        1 => {
                            r.right = lp;
                            write_u8(s, StyleKeys::BORDER_RIGHT_STYLE, 0);
                        }
                        2 => {
                            r.bottom = lp;
                            write_u8(s, StyleKeys::BORDER_BOTTOM_STYLE, 0);
                        }
                        _ => {
                            r.left = lp;
                            write_u8(s, StyleKeys::BORDER_LEFT_STYLE, 0);
                        }
                    }
                    s.set_border(r);
                }
            }
        }
        return StateKeys::BORDER | StateKeys::BORDER_STYLE;
    }

    let mut width: Option<LengthPercentage> = None;
    let mut bstyle: Option<u8> = None;
    let mut bcolor: Option<u32> = None;
    for tok in split_css_tokens(v) {
        let tl = tok.to_ascii_lowercase();
        if bstyle.is_none() {
            if let Some(bs) = parse_border_style_byte(&tl) {
                bstyle = Some(bs);
                continue;
            }
        }
        if width.is_none() {
            if let Some(lp) = parse_border_width_lp(tok, em, rem, scale) {
                width = Some(lp);
                continue;
            }
        }
        if bcolor.is_none() {
            if let Some(c) = parse_color(tok, current_color) {
                bcolor = Some(c);
            }
        }
    }

    let mut k = StateKeys::empty();
    if let Some(lp) = width {
        if let Some(s) = style.as_deref_mut() {
            match side {
                None => s.set_border(Rect {
                    left: lp,
                    right: lp,
                    top: lp,
                    bottom: lp,
                }),
                Some(sd) => {
                    let mut r = s.get_border();
                    match sd {
                        0 => r.top = lp,
                        1 => r.right = lp,
                        2 => r.bottom = lp,
                        _ => r.left = lp,
                    }
                    s.set_border(r);
                }
            }
        }
        k |= StateKeys::BORDER;
    }
    if let Some(bs) = bstyle {
        if let Some(s) = style.as_deref_mut() {
            match side {
                None => {
                    write_u8(s, StyleKeys::BORDER_TOP_STYLE, bs);
                    write_u8(s, StyleKeys::BORDER_RIGHT_STYLE, bs);
                    write_u8(s, StyleKeys::BORDER_BOTTOM_STYLE, bs);
                    write_u8(s, StyleKeys::BORDER_LEFT_STYLE, bs);
                }
                Some(0) => write_u8(s, StyleKeys::BORDER_TOP_STYLE, bs),
                Some(1) => write_u8(s, StyleKeys::BORDER_RIGHT_STYLE, bs),
                Some(2) => write_u8(s, StyleKeys::BORDER_BOTTOM_STYLE, bs),
                Some(_) => write_u8(s, StyleKeys::BORDER_LEFT_STYLE, bs),
            }
        }
        k |= StateKeys::BORDER_STYLE;
    }
    if let Some(c) = bcolor {
        if let Some(s) = style.as_deref_mut() {
            match side {
                None => {
                    write_u32(s, StyleKeys::BORDER_TOP_COLOR, c);
                    write_u32(s, StyleKeys::BORDER_RIGHT_COLOR, c);
                    write_u32(s, StyleKeys::BORDER_BOTTOM_COLOR, c);
                    write_u32(s, StyleKeys::BORDER_LEFT_COLOR, c);
                }
                Some(0) => write_u32(s, StyleKeys::BORDER_TOP_COLOR, c),
                Some(1) => write_u32(s, StyleKeys::BORDER_RIGHT_COLOR, c),
                Some(2) => write_u32(s, StyleKeys::BORDER_BOTTOM_COLOR, c),
                Some(_) => write_u32(s, StyleKeys::BORDER_LEFT_COLOR, c),
            }
        }
        k |= StateKeys::BORDER_COLOR;
    }
    k
}

// ---------------------------------------------------------------------------
// Primitive value parsers
// ---------------------------------------------------------------------------

/// Split whitespace-separated CSS tokens while keeping function calls like `rgba(1, 2, 3, 0.5)` intact.
fn split_css_tokens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        let mut depth = 0usize;
        while i < bytes.len() {
            match bytes[i] {
                b'(' => depth += 1,
                b')' => depth = depth.saturating_sub(1),
                b if b.is_ascii_whitespace() && depth == 0 => break,
                _ => {}
            }
            i += 1;
        }
        out.push(&s[start..i]);
    }
    out
}

pub fn parse_border_style_byte(s: &str) -> Option<u8> {
    Some(match s {
        "none" => 0,
        "hidden" => 1,
        "dotted" => 2,
        "dashed" => 3,
        "solid" => 4,
        "double" => 5,
        "groove" => 6,
        "ridge" => 7,
        "inset" => 8,
        "outset" => 9,
        _ => return None,
    })
}

fn parse_border_width_lp(s: &str, em: f32, rem: f32, scale: f32) -> Option<LengthPercentage> {
    match s.to_ascii_lowercase().as_str() {
        "thin" => Some(LengthPercentage::length(1.0 * scale)),
        "medium" => Some(LengthPercentage::length(3.0 * scale)),
        "thick" => Some(LengthPercentage::length(5.0 * scale)),
        _ => parse_lp(s, em, rem, scale),
    }
}

fn parse_radius_value(s: &str, em: f32, rem: f32, scale: f32) -> Option<(u8, f32)> {
    let t = s.trim();
    if let Some(p) = t.strip_suffix('%') {
        let n: f32 = p.parse().ok()?;
        return Some((1, n / 100.0));
    }
    let px = parse_px_length(t, em, rem)?;
    Some((0, px * scale))
}

pub fn parse_px_length(s: &str, em: f32, rem: f32) -> Option<f32> {
    let t = s.trim();
    if t == "0" {
        return Some(0.0);
    }
    if let Some((val, false)) = eval_calc(t, em, rem) {
        return Some(val);
    }
    let lower = t.to_ascii_lowercase();
    if let Some(n) = lower.strip_suffix("px") {
        n.parse::<f32>().ok()
    } else if let Some(n) = lower.strip_suffix("rem") {
        n.parse::<f32>().ok().map(|v| v * rem)
    } else if let Some(n) = lower.strip_suffix("em") {
        n.parse::<f32>().ok().map(|v| v * em)
    } else if let Some(n) = lower.strip_suffix("ch") {
        n.parse::<f32>().ok().map(|v| v * em * 0.6)
    } else if let Some(n) = lower.strip_suffix("pt") {
        n.parse::<f32>().ok().map(|v| v * (4.0 / 3.0))
    } else {
        None
    }
}

pub fn parse_font_size(s: &str, parent_em: f32, rem: f32) -> Option<f32> {
    let t = s.trim();
    if let Some(pct) = t.strip_suffix('%') {
        return pct.parse::<f32>().ok().map(|v| parent_em * (v / 100.0));
    }
    match t.to_ascii_lowercase().as_str() {
        "xx-small" => Some(9.0),
        "x-small" => Some(10.0),
        "small" => Some(13.0),
        "medium" => Some(16.0),
        "large" => Some(18.0),
        "x-large" => Some(24.0),
        "xx-large" => Some(32.0),
        "smaller" => Some(parent_em * 0.833),
        "larger" => Some(parent_em * 1.2),
        _ => parse_px_length(t, parent_em, rem),
    }
}

pub fn parse_dimension(s: &str, em: f32, rem: f32, scale: f32) -> Option<Dimension> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("auto") {
        return Some(Dimension::auto());
    }
    if t == "0" {
        return Some(Dimension::length(0.0));
    }
    if let Some((val, is_pct)) = eval_calc(t, em, rem) {
        return Some(if is_pct {
            Dimension::percent(val)
        } else {
            Dimension::length(val * scale)
        });
    }
    if let Some(p) = t.strip_suffix('%') {
        return p.parse::<f32>().ok().map(|v| Dimension::percent(v / 100.0));
    }
    parse_px_length(t, em, rem).map(|px| Dimension::length(px * scale))
}

pub fn parse_lpa(s: &str, em: f32, rem: f32, scale: f32) -> Option<LengthPercentageAuto> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("auto") {
        return Some(LengthPercentageAuto::auto());
    }
    if t == "0" {
        return Some(LengthPercentageAuto::length(0.0));
    }
    if let Some((val, is_pct)) = eval_calc(t, em, rem) {
        return Some(if is_pct {
            LengthPercentageAuto::percent(val)
        } else {
            LengthPercentageAuto::length(val * scale)
        });
    }
    if let Some(p) = t.strip_suffix('%') {
        return p
            .parse::<f32>()
            .ok()
            .map(|v| LengthPercentageAuto::percent(v / 100.0));
    }
    parse_px_length(t, em, rem).map(|px| LengthPercentageAuto::length(px * scale))
}

pub fn parse_lp(s: &str, em: f32, rem: f32, scale: f32) -> Option<LengthPercentage> {
    let t = s.trim();
    if t == "0" {
        return Some(LengthPercentage::length(0.0));
    }
    if let Some((val, is_pct)) = eval_calc(t, em, rem) {
        return Some(if is_pct {
            LengthPercentage::percent(val)
        } else {
            LengthPercentage::length(val * scale)
        });
    }
    if let Some(p) = t.strip_suffix('%') {
        return p
            .parse::<f32>()
            .ok()
            .map(|v| LengthPercentage::percent(v / 100.0));
    }
    parse_px_length(t, em, rem).map(|px| LengthPercentage::length(px * scale))
}

fn parse_4_lpa(s: &str, em: f32, rem: f32, scale: f32) -> Option<Rect<LengthPercentageAuto>> {
    let toks = split_css_tokens(s);
    let vals: Vec<LengthPercentageAuto> = toks
        .iter()
        .filter_map(|t| parse_lpa(t, em, rem, scale))
        .collect();
    if vals.len() != toks.len() || vals.is_empty() {
        return None;
    }
    Some(match vals.as_slice() {
        [a] => Rect { top: *a, right: *a, bottom: *a, left: *a },
        [v, h] => Rect { top: *v, right: *h, bottom: *v, left: *h },
        [t, h, b] => Rect { top: *t, right: *h, bottom: *b, left: *h },
        [t, r, b, l] => Rect { top: *t, right: *r, bottom: *b, left: *l },
        _ => return None,
    })
}

fn parse_4_lp(s: &str, em: f32, rem: f32, scale: f32) -> Option<Rect<LengthPercentage>> {
    let toks = split_css_tokens(s);
    let vals: Vec<LengthPercentage> = toks
        .iter()
        .filter_map(|t| parse_lp(t, em, rem, scale))
        .collect();
    if vals.len() != toks.len() || vals.is_empty() {
        return None;
    }
    Some(match vals.as_slice() {
        [a] => Rect { top: *a, right: *a, bottom: *a, left: *a },
        [v, h] => Rect { top: *v, right: *h, bottom: *v, left: *h },
        [t, h, b] => Rect { top: *t, right: *h, bottom: *b, left: *h },
        [t, r, b, l] => Rect { top: *t, right: *r, bottom: *b, left: *l },
        _ => return None,
    })
}

fn parse_overflow(s: &str) -> Option<Overflow> {
    Some(match s {
        "visible" => Overflow::Visible,
        "clip" => Overflow::Clip,
        "hidden" => Overflow::Hidden,
        "scroll" => Overflow::Scroll,
        "auto" => Overflow::Auto,
        _ => return None,
    })
}

fn parse_align_items(s: &str) -> Option<Option<AlignItems>> {
    Some(match s {
        "normal" | "auto" => None,
        "start" => Some(AlignItems::START),
        "end" => Some(AlignItems::END),
        "flex-start" => Some(AlignItems::FLEX_START),
        "flex-end" => Some(AlignItems::FLEX_END),
        "center" => Some(AlignItems::CENTER),
        "baseline" => Some(AlignItems::BASELINE),
        "stretch" => Some(AlignItems::STRETCH),
        _ => return None,
    })
}

fn parse_align_self(s: &str) -> Option<Option<AlignSelf>> {
    parse_align_items(s)
}

fn parse_align_content(s: &str) -> Option<Option<AlignContent>> {
    Some(match s {
        "normal" => None,
        "start" => Some(AlignContent::START),
        "end" => Some(AlignContent::END),
        "flex-start" => Some(AlignContent::FLEX_START),
        "flex-end" => Some(AlignContent::FLEX_END),
        "center" => Some(AlignContent::CENTER),
        "stretch" => Some(AlignContent::STRETCH),
        "space-between" => Some(AlignContent::SPACE_BETWEEN),
        "space-evenly" => Some(AlignContent::SPACE_EVENLY),
        "space-around" => Some(AlignContent::SPACE_AROUND),
        _ => return None,
    })
}

fn parse_justify_content(s: &str) -> Option<Option<JustifyContent>> {
    parse_align_content(s)
}

/// Parse a CSS color string into packed ARGB `0xAARRGGBB`.
pub fn parse_color(raw: &str, current_color: Option<u32>) -> Option<u32> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(hex) = t.strip_prefix('#') {
        return parse_hex_color(hex);
    }
    let lower = t.to_ascii_lowercase();
    if lower == "transparent" {
        return Some(0x0000_0000);
    }
    if lower == "currentcolor" {
        return current_color.or(Some(0xFF00_0000));
    }
    if let Some(inner) = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))
        .and_then(|s| s.strip_suffix(')'))
    {
        return parse_rgb_fn(inner);
    }
    if let Some(inner) = lower
        .strip_prefix("hsla(")
        .or_else(|| lower.strip_prefix("hsl("))
        .and_then(|s| s.strip_suffix(')'))
    {
        return parse_hsl_fn(inner);
    }
    named_color(&lower)
}

fn parse_hex_color(hex: &str) -> Option<u32> {
    let b = hex.as_bytes();
    let d = |c: u8| -> Option<u32> {
        match c {
            b'0'..=b'9' => Some((c - b'0') as u32),
            b'a'..=b'f' => Some((c - b'a' + 10) as u32),
            b'A'..=b'F' => Some((c - b'A' + 10) as u32),
            _ => None,
        }
    };
    match b.len() {
        3 => {
            let r = d(b[0])? * 17;
            let g = d(b[1])? * 17;
            let bl = d(b[2])? * 17;
            Some((0xFF << 24) | (r << 16) | (g << 8) | bl)
        }
        4 => {
            let r = d(b[0])? * 17;
            let g = d(b[1])? * 17;
            let bl = d(b[2])? * 17;
            let a = d(b[3])? * 17;
            Some((a << 24) | (r << 16) | (g << 8) | bl)
        }
        6 => {
            let r = (d(b[0])? << 4) | d(b[1])?;
            let g = (d(b[2])? << 4) | d(b[3])?;
            let bl = (d(b[4])? << 4) | d(b[5])?;
            Some((0xFF << 24) | (r << 16) | (g << 8) | bl)
        }
        8 => {
            let r = (d(b[0])? << 4) | d(b[1])?;
            let g = (d(b[2])? << 4) | d(b[3])?;
            let bl = (d(b[4])? << 4) | d(b[5])?;
            let a = (d(b[6])? << 4) | d(b[7])?;
            Some((a << 24) | (r << 16) | (g << 8) | bl)
        }
        _ => None,
    }
}

fn parse_rgb_fn(inner: &str) -> Option<u32> {
    let parts: Vec<&str> = inner
        .split(|c: char| c == ',' || c == '/' || c.is_ascii_whitespace())
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() < 3 || parts.len() > 4 {
        return None;
    }
    let ch = |s: &str| -> Option<u32> {
        if let Some(p) = s.strip_suffix('%') {
            let v: f32 = p.parse().ok()?;
            Some((v.clamp(0.0, 100.0) * 2.55).round() as u32)
        } else {
            let v: f32 = s.parse().ok()?;
            Some(v.clamp(0.0, 255.0).round() as u32)
        }
    };
    let r = ch(parts[0])?;
    let g = ch(parts[1])?;
    let b = ch(parts[2])?;
    let a = if let Some(ap) = parts.get(3) {
        if let Some(p) = ap.strip_suffix('%') {
            (p.parse::<f32>().ok()?.clamp(0.0, 100.0) * 2.55).round() as u32
        } else {
            (ap.parse::<f32>().ok()?.clamp(0.0, 1.0) * 255.0).round() as u32
        }
    } else {
        255
    };
    Some((a << 24) | (r << 16) | (g << 8) | b)
}

fn parse_hsl_fn(inner: &str) -> Option<u32> {
    let parts: Vec<&str> = inner
        .split(|c: char| c == ',' || c == '/' || c.is_ascii_whitespace())
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() < 3 || parts.len() > 4 {
        return None;
    }
    let h_str = parts[0].strip_suffix("deg").unwrap_or(parts[0]);
    let h = (h_str.parse::<f32>().ok()?.rem_euclid(360.0)) / 360.0;
    let s = parts[1].strip_suffix('%')?.parse::<f32>().ok()?.clamp(0.0, 100.0) / 100.0;
    let l = parts[2].strip_suffix('%')?.parse::<f32>().ok()?.clamp(0.0, 100.0) / 100.0;
    let a = if let Some(ap) = parts.get(3) {
        if let Some(p) = ap.strip_suffix('%') {
            (p.parse::<f32>().ok()?.clamp(0.0, 100.0) * 2.55).round() as u32
        } else {
            (ap.parse::<f32>().ok()?.clamp(0.0, 1.0) * 255.0).round() as u32
        }
    } else {
        255
    };
    let (r, g, b) = hsl_to_rgb(h, s, l);
    Some((a << 24) | (r << 16) | (g << 8) | b)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u32, u32, u32) {
    if s == 0.0 {
        let v = (l * 255.0).round() as u32;
        return (v, v, v);
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let hue2rgb = |mut t: f32| -> f32 {
        if t < 0.0 { t += 1.0; }
        if t > 1.0 { t -= 1.0; }
        if t < 1.0 / 6.0 { return p + (q - p) * 6.0 * t; }
        if t < 0.5 { return q; }
        if t < 2.0 / 3.0 { return p + (q - p) * (2.0 / 3.0 - t) * 6.0; }
        p
    };
    (
        (hue2rgb(h + 1.0 / 3.0) * 255.0).round() as u32,
        (hue2rgb(h) * 255.0).round() as u32,
        (hue2rgb(h - 1.0 / 3.0) * 255.0).round() as u32,
    )
}

fn named_color(name: &str) -> Option<u32> {
    Some(match name {
        "black" => 0xFF00_0000,
        "white" => 0xFFFF_FFFF,
        "red" => 0xFFFF_0000,
        "green" => 0xFF00_8000,
        "blue" => 0xFF00_00FF,
        "yellow" => 0xFFFF_FF00,
        "cyan" | "aqua" => 0xFF00_FFFF,
        "magenta" | "fuchsia" => 0xFFFF_00FF,
        "gray" | "grey" => 0xFF80_8080,
        "darkgray" | "darkgrey" => 0xFFA9_A9A9,
        "lightgray" | "lightgrey" => 0xFFD3_D3D3,
        "silver" => 0xFFC0_C0C0,
        "maroon" => 0xFF80_0000,
        "olive" => 0xFF80_8000,
        "lime" => 0xFF00_FF00,
        "teal" => 0xFF00_8080,
        "navy" => 0xFF00_0080,
        "purple" => 0xFF80_0080,
        "orange" => 0xFFFF_A500,
        "orangered" => 0xFFFF_4500,
        "gold" => 0xFFFF_D700,
        "pink" => 0xFFFF_C0CB,
        "brown" => 0xFFA5_2A2A,
        "coral" => 0xFFFF_7F50,
        "crimson" => 0xFFDC_143C,
        "darkblue" => 0xFF00_008B,
        "darkgreen" => 0xFF00_6400,
        "darkred" => 0xFF8B_0000,
        "deepskyblue" => 0xFF00_BFFF,
        "dimgray" | "dimgrey" => 0xFF69_6969,
        "dodgerblue" => 0xFF1E_90FF,
        "firebrick" => 0xFFB2_2222,
        "forestgreen" => 0xFF22_8B22,
        "indigo" => 0xFF4B_0082,
        "khaki" => 0xFFF0_E68C,
        "lightblue" => 0xFFAD_D8E6,
        "lightgreen" => 0xFF90_EE90,
        "midnightblue" => 0xFF19_1970,
        "rebeccapurple" => 0xFF66_3399,
        "royalblue" => 0xFF41_69E1,
        "salmon" => 0xFFFA_8072,
        "seagreen" => 0xFF2E_8B57,
        "skyblue" => 0xFF87_CEEB,
        "slateblue" => 0xFF6A_5ACD,
        "slategray" | "slategrey" => 0xFF70_8090,
        "steelblue" => 0xFF46_82B4,
        "tomato" => 0xFFFF_6347,
        "turquoise" => 0xFF40_E0D0,
        "violet" => 0xFFEE_82EE,
        "wheat" => 0xFFF5_DEB3,
        "whitesmoke" => 0xFFF5_F5F5,
        "yellowgreen" => 0xFF9A_CD32,
        _ => return None,
    })
}
