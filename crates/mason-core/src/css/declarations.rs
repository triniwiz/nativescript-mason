//! A `style` attribute's declarations in one call: the properties stored in the style buffer are
//! written into it, with the encodings the TS `Style` setters use; the rest come back for the
//! platform's own setters (backgrounds, masks, shadows, filters, transforms, fonts, grid).

use super::background::{parse_with, BLEND_MODES};
use super::box_values::{self, encode, encode_calc, lp_codes_calc, value, value_calc, BoxBasis, CalcValue, EncodedCalc, Value, LPA_AUTO};
use crate::style::utils::{CALC_TYPE, DISPLAY_MODE_CONTENTS, STACKING_ISOLATE, STACKING_Z_INDEX};
use super::color::{parse_color, CssColor};
use super::length::{len_from_dimension, Len, LenUnit};
use super::scroll_snap;
use super::space;
use super::style_write::{self, put_f32, put_i8, put_u32, put_u8};
use super::style_write_keys::property;
use super::table;
use crate::style::{
    stamp_physical, StateKeys, StyleKeys as K, TABLE_PART_CAPTION, TABLE_PART_CELL, TABLE_PART_COLUMN, TABLE_PART_COLUMN_GROUP,
    TABLE_PART_FOOTER_GROUP, TABLE_PART_HEADER_GROUP, TABLE_PART_ROW, TABLE_PART_ROW_GROUP,
    TABLE_PART_TABLE,
};
use cssparser::{ParseError, Parser, Token};

type PResult<'i, T> = Result<T, ParseError<'i, ()>>;

/// What a block wrote: the state bits to commit, and the declarations left for the platform.
#[derive(Debug, Default, PartialEq)]
pub struct Applied {
    pub state: u128,
    pub rest: Vec<(String, String)>,
}

/// `name: value` pairs split on top-level `;`, names lowercased; trailing `!important` is dropped.
pub fn split(block: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let bytes = block.as_bytes();
    let (mut depth, mut quote, mut i) = (0i32, None::<u8>, 0usize);
    let mut cur = String::new();
    let mut flush = |part: &mut String| {
        if let Some((name, value)) = part.split_once(':') {
            let name = name.trim().to_ascii_lowercase();
            let value = strip_trailing_important(value.trim());
            if !name.is_empty() {
                out.push((name, value.to_string()));
            }
        }
        part.clear();
    };
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && i + 1 < bytes.len() {
                let next_len = block[i + 1..].chars().next().map_or(0, char::len_utf8);
                cur.push_str(&block[i..i + 1 + next_len]);
                i += 1 + next_len;
                continue;
            }
            if b == q {
                quote = None;
            }
            let ch_len = block[i..].chars().next().map_or(1, char::len_utf8);
            cur.push_str(&block[i..i + ch_len]);
            i += ch_len;
            continue;
        }
        if b == b'\\' && i + 1 < bytes.len() && !matches!(bytes[i + 1], b'\n' | b'\r' | 0x0c) {
            let next_len = block[i + 1..].chars().next().map_or(0, char::len_utf8);
            cur.push_str(&block[i..i + 1 + next_len]);
            i += 1 + next_len;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = if i + 1 < bytes.len() { i + 2 } else { bytes.len() };
            if cur.chars().last().is_some_and(|c| !c.is_whitespace())
                && i < bytes.len()
                && !bytes[i].is_ascii_whitespace()
                && bytes[i] != b';'
            {
                cur.push(' ');
            }
            continue;
        }
        match b {
            b'"' | b'\'' => {
                quote = Some(b);
                cur.push(b as char);
                i += 1;
            }
            b'(' if is_unquoted_url_open(&cur, &block[i + 1..]) => {
                let end = scan_unquoted_url_end(block, i + 1);
                cur.push_str(&block[i..end]);
                i = end;
            }
            b'(' => {
                depth += 1;
                cur.push('(');
                i += 1;
            }
            b')' => {
                depth = (depth - 1).max(0);
                cur.push(')');
                i += 1;
            }
            b';' if depth == 0 => {
                flush(&mut cur);
                i += 1;
            }
            _ => {
                let ch_len = block[i..].chars().next().map_or(1, char::len_utf8);
                cur.push_str(&block[i..i + ch_len]);
                i += ch_len;
            }
        }
    }
    flush(&mut cur);
    out
}

fn is_unquoted_url_open(before_paren: &str, after_paren: &str) -> bool {
    let bytes = before_paren.as_bytes();
    if bytes.len() < 3 || !bytes[bytes.len() - 3..].eq_ignore_ascii_case(b"url") {
        return false;
    }
    if bytes.len() > 3 {
        let prev = bytes[bytes.len() - 4];
        if prev.is_ascii_alphanumeric() || prev == b'-' || prev == b'_' || prev >= 0x80 {
            return false;
        }
    }
    !matches!(
        after_paren
            .trim_start_matches(|c: char| c.is_ascii_whitespace())
            .as_bytes()
            .first(),
        Some(b'"' | b'\'')
    )
}

fn scan_unquoted_url_end(s: &str, mut i: usize) -> usize {
    let bytes = s.as_bytes();
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' && i + 1 < bytes.len() && !matches!(bytes[i + 1], b'\n' | b'\r' | 0x0c) {
            i += 1 + s[i + 1..].chars().next().map_or(0, char::len_utf8);
            continue;
        }
        i += s[i..].chars().next().map_or(1, char::len_utf8);
        if b == b')' {
            break;
        }
    }
    i
}

fn strip_trailing_important(value: &str) -> &str {
    let bytes = value.as_bytes();
    let (mut depth, mut quote, mut last_bang, mut i) = (0i32, None::<u8>, None::<usize>, 0usize);
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && i + 1 < bytes.len() {
                let next_len = value[i + 1..].chars().next().map_or(0, char::len_utf8);
                i += 1 + next_len;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'\\' && i + 1 < bytes.len() && !matches!(bytes[i + 1], b'\n' | b'\r' | 0x0c) {
            i += 1 + value[i + 1..].chars().next().map_or(0, char::len_utf8);
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'(' if is_unquoted_url_open(&value[..i], &value[i + 1..]) => {
                i = scan_unquoted_url_end(value, i + 1);
                continue;
            }
            b'(' => depth += 1,
            b')' => depth = (depth - 1).max(0),
            b'!' if depth == 0 => last_bang = Some(i),
            _ => {}
        }
        i += 1;
    }
    if let Some(bang) = last_bang {
        let rest = value[bang + 1..].trim_start_matches(|c: char| c.is_ascii_whitespace());
        if rest.eq_ignore_ascii_case("important") {
            return value[..bang].trim_end();
        }
    }
    value
}

/// Declarations for the platform as `name 0x1F value 0x1E ...`: no CSS left to parse.
pub fn join(declarations: &[(String, String)]) -> String {
    let mut out = String::new();
    for (i, (name, value)) in declarations.iter().enumerate() {
        if i > 0 {
            out.push('\u{1e}');
        }
        out.push_str(name);
        out.push('\u{1f}');
        out.push_str(value);
    }
    out
}

/// One declaration, for the StyleWrite properties served here; false when invalid or unknown.
pub(super) fn apply_property(name: &str, css: &str, basis: &BoxBasis, current_argb: u32, buf: &mut [u8]) -> bool {
    matches!(apply_one(name, css, basis, current_argb, None, buf), Some(bits) if bits != 0)
}

/// Apply pre-parsed `(property, value)` pairs without splitting on `;`.
pub fn apply_entries<'a>(
    entries: impl IntoIterator<Item = (&'a str, &'a str)>,
    basis: &BoxBasis,
    current_argb: u32,
    buf: &mut [u8],
) -> Applied {
    let mut applied = Applied::default();
    let declarations: Vec<(&'a str, &'a str)> = entries.into_iter().collect();
    // `currentColor` anywhere in the block is the block's last valid `color` when it sets one.
    let current = declarations
        .iter()
        .rev()
        .filter(|(name, _)| name.eq_ignore_ascii_case("color"))
        .find_map(|(_, value)| match parse_with(value.trim(), parse_color) {
            Some(CssColor::Argb(argb)) => Some(argb),
            Some(CssColor::CurrentColor) => Some(current_argb),
            None => None,
        })
        .unwrap_or(current_argb);
    // The block's own absolute font size, which a percentage line-height is of.
    let own_size = declarations
        .iter()
        .rev()
        .filter(|(name, _)| name.eq_ignore_ascii_case("font-size"))
        .find_map(|(_, value)| font_size(value.trim(), basis))
        .and_then(|(size, percent)| (!percent).then_some(size));
    let mut has_deferred_background = false;
    let mut border_style_hidden = [false; 4];
    for (raw_name, raw_value) in declarations {
        let lower: std::borrow::Cow<'_, str> = if raw_name.bytes().any(|b| b.is_ascii_uppercase()) {
            std::borrow::Cow::Owned(raw_name.to_ascii_lowercase())
        } else {
            std::borrow::Cow::Borrowed(raw_name)
        };
        let name = lower.as_ref();
        let value = raw_value.trim();
        match apply_one(name, value, basis, current, own_size, buf) {
            Some(bits) => {
                if let Some((order, len, mask)) = physical_slots(name) {
                    stamp_physical(buf, order, len, mask);
                }
                applied.state |= bits;
                if bits != 0 {
                    if name == "background-color" && has_deferred_background {
                        applied.rest.push((name.to_string(), value.to_string()));
                    } else if bits & StateKeys::BORDER_STYLE.bits() != 0 {
                        // Track sides whose border-style was explicitly set to `none`/`hidden` (<= 1).
                        for (idx, (_, _, style_key, _)) in box_values::BORDER_KEYS.iter().enumerate() {
                            if name == "border"
                                || name == "border-style"
                                || border_side_index(name) == Some(idx)
                            {
                                border_style_hidden[idx] = buf[*style_key as usize] <= 1;
                            }
                        }
                    }
                }
            }
            None => {
                if name == "background" {
                    has_deferred_background = true;
                }
                applied.rest.push((name.to_string(), value.to_string()));
            }
        }
    }
    for (idx, hidden) in border_style_hidden.into_iter().enumerate() {
        if hidden {
            let (ty_key, val_key, _, _) = box_values::BORDER_KEYS[idx];
            put_i8(buf, ty_key, 0);
            put_f32(buf, val_key, 0.0);
            applied.state |= StateKeys::BORDER.bits();
        }
    }
    applied
}

pub fn apply_block(block: &str, basis: &BoxBasis, current_argb: u32, buf: &mut [u8]) -> Applied {
    let declarations = split(block);
    apply_entries(
        declarations.iter().map(|(name, value)| (name.as_str(), value.as_str())),
        basis,
        current_argb,
        buf,
    )
}

/// The logical group and physical slots a declaration writes, so it wins over older logical values.
fn physical_slots(name: &str) -> Option<(K, usize, u32)> {
    let side = |side: &str| match side {
        "" => Some(0b1111),
        "-top" => Some(0b1),
        "-right" => Some(0b10),
        "-bottom" => Some(0b100),
        "-left" => Some(0b1000),
        _ => None,
    };
    if let Some(rest) = name.strip_prefix("margin") {
        return side(rest).map(|mask| (K::MARGIN_ORDER, 8, mask));
    }
    if let Some(rest) = name.strip_prefix("padding") {
        return side(rest).map(|mask| (K::PADDING_ORDER, 8, mask));
    }
    Some(match name {
        "inset" => (K::INSET_ORDER, 8, 0b1111),
        "top" => (K::INSET_ORDER, 8, 0b1),
        "right" => (K::INSET_ORDER, 8, 0b10),
        "bottom" => (K::INSET_ORDER, 8, 0b100),
        "left" => (K::INSET_ORDER, 8, 0b1000),
        "width" => (K::SIZE_ORDER, 12, 0b1),
        "height" => (K::SIZE_ORDER, 12, 0b10),
        "min-width" => (K::SIZE_ORDER, 12, 0b100),
        "min-height" => (K::SIZE_ORDER, 12, 0b1000),
        "max-width" => (K::SIZE_ORDER, 12, 0b10000),
        "max-height" => (K::SIZE_ORDER, 12, 0b100000),
        _ => return None,
    })
}

/// The StyleWrite property behind a box or decoration declaration, and the state it touches.
fn style_write_of(name: &str) -> Option<(u8, StateKeys)> {
    let border = StateKeys::BORDER | StateKeys::BORDER_STYLE | StateKeys::BORDER_COLOR;
    let decoration = StateKeys::DECORATION_LINE | StateKeys::DECORATION_STYLE | StateKeys::DECORATION_COLOR | StateKeys::DECORATION_THICKNESS;
    Some(match name {
        "padding" => (property::PADDING, StateKeys::PADDING),
        "margin" => (property::MARGIN, StateKeys::MARGIN),
        "inset" => (property::INSET, StateKeys::INSET),
        "border" => (property::BORDER, border),
        "border-left" => (property::BORDER_LEFT, border),
        "border-right" => (property::BORDER_RIGHT, border),
        "border-top" => (property::BORDER_TOP, border),
        "border-bottom" => (property::BORDER_BOTTOM, border),
        "border-radius" => (property::BORDER_RADIUS, StateKeys::BORDER_RADIUS),
        "corner-shape" => (property::CORNER_SHAPE, StateKeys::BORDER_RADIUS),
        "border-color" => (property::BORDER_COLOR, StateKeys::BORDER_COLOR),
        "border-style" => (property::BORDER_STYLE, StateKeys::BORDER_STYLE | StateKeys::BORDER),
        "border-width" => (property::BORDER_WIDTH, StateKeys::BORDER),
        "text-decoration" => (property::TEXT_DECORATION, decoration),
        "text-decoration-line" => (property::TEXT_DECORATION_LINE, StateKeys::DECORATION_LINE),
        "text-decoration-style" => (property::TEXT_DECORATION_STYLE, StateKeys::DECORATION_STYLE),
        "text-decoration-color" => (property::TEXT_DECORATION_COLOR, StateKeys::DECORATION_COLOR),
        "text-decoration-thickness" => (property::TEXT_DECORATION_THICKNESS, StateKeys::DECORATION_THICKNESS),
        "outline" => (property::OUTLINE, StateKeys::OUTLINE),
        "outline-width" => (property::OUTLINE_WIDTH, StateKeys::OUTLINE),
        "outline-style" => (property::OUTLINE_STYLE, StateKeys::OUTLINE),
        "outline-color" => (property::OUTLINE_COLOR, StateKeys::OUTLINE),
        "outline-offset" => (property::OUTLINE_OFFSET, StateKeys::OUTLINE),
        _ => match table::property_of(name) {
            Some(property) => (property, StateKeys::TABLE_PART),
            None => match space::property_of(name) {
                Some(property) => (property, StateKeys::SPACE_3D),
                None => (scroll_snap::property_of(name)?, StateKeys::SCROLL_SNAP),
            },
        },
    })
}

fn set_stacking(buf: &mut [u8], bit: i8, on: bool) {
    set_bit(buf, K::STACKING, bit, on);
}

fn set_bit(buf: &mut [u8], key: K, bit: i8, on: bool) {
    let bits = &mut buf[key as usize];
    *bits = if on { *bits | bit as u8 } else { *bits & !(bit as u8) };
}

fn keyword<T: Copy>(value: &str, table: &[(&str, T)]) -> Option<T> {
    table.iter().find(|(k, _)| value.eq_ignore_ascii_case(k)).map(|(_, v)| *v)
}

const DISPLAY: [(&str, (i8, i8, i8)); 21] = [
    ("none", (0, 0, 0)),
    ("flex", (1, 0, 0)),
    ("grid", (2, 0, 0)),
    ("block", (3, 0, 0)),
    ("inline", (1, 1, 0)),
    ("inline-block", (3, 2, 0)),
    ("inline-flex", (1, 2, 0)),
    ("inline-grid", (2, 2, 0)),
    ("grid-lanes", (8, 0, 0)),
    ("inline-grid-lanes", (8, 2, 0)),
    ("contents", (3, DISPLAY_MODE_CONTENTS, 0)),
    ("table", (3, 0, TABLE_PART_TABLE)),
    ("inline-table", (3, 2, TABLE_PART_TABLE)),
    ("table-header-group", (3, 0, TABLE_PART_HEADER_GROUP)),
    ("table-row-group", (3, 0, TABLE_PART_ROW_GROUP)),
    ("table-footer-group", (3, 0, TABLE_PART_FOOTER_GROUP)),
    ("table-row", (3, 0, TABLE_PART_ROW)),
    ("table-cell", (3, 0, TABLE_PART_CELL)),
    ("table-caption", (3, 0, TABLE_PART_CAPTION)),
    ("table-column", (3, 0, TABLE_PART_COLUMN)),
    ("table-column-group", (3, 0, TABLE_PART_COLUMN_GROUP)),
];
const POSITION: [(&str, i8); 5] = [("static", 0), ("relative", 1), ("absolute", 2), ("fixed", 3), ("sticky", 4)];
const OVERFLOW: [(&str, i8); 5] = [("visible", 0), ("hidden", 1), ("scroll", 2), ("clip", 3), ("auto", 4)];
const FLEX_DIRECTION: [(&str, i8); 4] = [("row", 0), ("column", 1), ("row-reverse", 2), ("column-reverse", 3)];
const FLEX_WRAP: [(&str, i8); 3] = [("nowrap", 0), ("wrap", 1), ("wrap-reverse", 2)];
const ALIGN_ITEMS: [(&str, i8); 12] = [
    ("start", 0),
    ("end", 1),
    ("center", 2),
    ("baseline", 3),
    ("stretch", 4),
    ("flex-start", 5),
    ("flex-end", 6),
    ("self-start", 7),
    ("self-end", 8),
    ("normal", -1),
    ("auto", -1),
    ("left", 0),
];
const ALIGN_CONTENT: [(&str, i8); 10] = [
    ("start", 0),
    ("end", 1),
    ("center", 2),
    ("stretch", 3),
    ("space-between", 4),
    ("space-around", 5),
    ("space-evenly", 6),
    ("flex-start", 7),
    ("flex-end", 8),
    ("normal", -1),
];
const WHITE_SPACE: [(&str, u8); 6] = [("normal", 0), ("pre", 1), ("pre-wrap", 2), ("pre-line", 3), ("nowrap", 4), ("break-spaces", 5)];
const TEXT_TRANSFORM: [(&str, i8); 7] = [
    ("none", 0),
    ("capitalize", 1),
    ("uppercase", 2),
    ("lowercase", 3),
    ("full-width", 4),
    ("full-size-kana", 5),
    ("math-auto", 6),
];
const TEXT_WRAP: [(&str, u8); 5] = [("wrap", 0), ("stable", 0), ("nowrap", 1), ("balance", 2), ("pretty", 3)];
const TEXT_JUSTIFY: [(&str, i8); 5] = [("none", -1), ("auto", 0), ("inter-word", 1), ("inter-character", 2), ("distribute", 3)];
const TEXT_ALIGN: [(&str, i8); 6] = [("left", 1), ("right", 2), ("center", 3), ("justify", 4), ("start", 5), ("end", 6)];
const OBJECT_FIT: [(&str, u8); 5] = [("contain", 0), ("cover", 1), ("fill", 2), ("none", 3), ("scale-down", 4)];
const FONT_WEIGHT: [(&str, i32); 2] = [("normal", 400), ("bold", 700)];
const FONT_STYLE: [(&str, i8); 3] = [("normal", 0), ("italic", 1), ("oblique", 2)];
const FONT_STRETCH: [(&str, i32); 9] = [
    ("ultra-condensed", 5000),
    ("extra-condensed", 6250),
    ("condensed", 7500),
    ("semi-condensed", 8750),
    ("normal", 10000),
    ("semi-expanded", 11250),
    ("expanded", 12500),
    ("extra-expanded", 15000),
    ("ultra-expanded", 20000),
];
/// The buffer's bit per `font-variant-numeric` keyword.
const FONT_VARIANT_NUMERIC: [(&str, u8); 8] = [
    ("lining-nums", 1),
    ("oldstyle-nums", 2),
    ("proportional-nums", 4),
    ("tabular-nums", 8),
    ("diagonal-fractions", 16),
    ("stacked-fractions", 32),
    ("ordinal", 64),
    ("slashed-zero", 128),
];

fn number(css: &str) -> Option<f32> {
    css.trim().parse::<f32>().ok().filter(|v| v.is_finite())
}

/// A length, percentage or `auto` in the buffer's length-percentage-auto encoding.
fn lpa(css: &str, basis: &BoxBasis, auto: bool) -> Option<EncodedCalc> {
    let css = css.trim();
    parse_with(css, |i| value(i, auto))
        .map(CalcValue::Plain)
        .or_else(|| parse_with(css, |i| value_calc(i, auto)))
        .map(|v| encode_calc(v, basis))
}

/// A width or height: `auto`, a length, a percentage or a content keyword (`max-*` take `none`).
fn dimension(css: &str, basis: &BoxBasis, none_is_auto: bool) -> Option<EncodedCalc> {
    let t = css.trim();
    match t.to_ascii_lowercase().as_str() {
        "none" if none_is_auto => return Some((LPA_AUTO, 0.0, 0.0)),
        "min-content" => return Some((3, 0.0, 0.0)),
        "max-content" => return Some((4, 0.0, 0.0)),
        "fit-content" => return Some((5, 0.0, 0.0)),
        _ => {}
    }
    lpa(t, basis, true)
}

/// A length-percentage (`padding`, gaps): types 0 length, 1 percent.
fn lp(css: &str, basis: &BoxBasis) -> Option<EncodedCalc> {
    lpa(css, basis, false).map(lp_codes_calc)
}

/// A length in CSS px, resolved against the basis but not scaled.
fn css_px<'i>(i: &mut Parser<'i, '_>, basis: &BoxBasis) -> PResult<'i, Len> {
    let location = i.current_source_location();
    match *i.next()? {
        Token::Dimension { value, ref unit, .. } => len_from_dimension(value, unit),
        Token::Percentage { unit_value, .. } => Some(Len::percent(unit_value)),
        Token::Number { value, .. } => Some(Len::px(value)),
        _ => None,
    }
    .map(|l| match l.unit {
        LenUnit::Dppx => Len::px(l.value / basis.scale.max(f32::MIN_POSITIVE)),
        LenUnit::Percent => l,
        _ => Len::px(basis.lengths.px(l)),
    })
    .ok_or_else(|| location.new_custom_error(()))
}

/// One or two gap values, `None` for `normal`; `calc` also takes calc() sums.
fn gap_pair<'i>(
    i: &mut Parser<'i, '_>,
    calc: bool,
) -> Result<(Option<CalcValue>, Option<Option<CalcValue>>), ParseError<'i, ()>> {
    let one = |i: &mut Parser<'i, '_>| {
        if i.try_parse(|i| i.expect_ident_matching("normal")).is_ok() {
            Ok(None)
        } else if calc {
            value_calc(i, false).map(Some)
        } else {
            value(i, false).map(|v| Some(CalcValue::Plain(v)))
        }
    };
    let first = one(i)?;
    let second = i.try_parse(one).ok();
    Ok((first, second))
}

/// Writes a slot's type and value, and a calc() value's length to `keys.2` (only read for those).
fn put_lpa(buf: &mut [u8], (ty, v, length): EncodedCalc, keys: (K, K, K)) {
    put_i8(buf, keys.0, ty);
    put_f32(buf, keys.1, v);
    if length != 0.0 {
        put_f32(buf, keys.2, length);
    }
}

/// Writes one declaration; `None` when the property isn't stored in the buffer. A known
/// property with an invalid value is ignored, as in CSS (no state).
fn apply_one(
    name: &str,
    css: &str,
    basis: &BoxBasis,
    current_argb: u32,
    own_size: Option<f32>,
    buf: &mut [u8],
) -> Option<u128> {
    if let Some((prop, state)) = style_write_of(name) {
        return Some(if style_write::apply(prop, css, basis, current_argb, buf) { state.bits() } else { 0 });
    }
    let v = css.trim();
    let done = |state: StateKeys| Some(state.bits());
    macro_rules! or_ignore {
        ($e:expr) => {
            match $e {
                Some(x) => x,
                None => return Some(0),
            }
        };
    }
    match name {
        "display" => {
            let (display, mode, part) = or_ignore!(keyword(v, &DISPLAY));
            put_i8(buf, K::DISPLAY, display);
            put_i8(buf, K::DISPLAY_MODE, mode);
            put_i8(buf, K::TABLE_PART, part);
            done(StateKeys::DISPLAY | StateKeys::DISPLAY_MODE)
        }
        "visibility" => {
            put_u8(buf, K::VISIBILITY, or_ignore!(keyword(v, &[("visible", 0u8), ("hidden", 1), ("collapse", 2)])));
            done(StateKeys::VISIBILITY)
        }
        "position" => {
            put_i8(buf, K::POSITION, or_ignore!(keyword(v, &POSITION)));
            done(StateKeys::POSITION)
        }
        "box-sizing" => {
            put_i8(buf, K::BOX_SIZING, or_ignore!(keyword(v, &[("border-box", 0), ("content-box", 1)])));
            done(StateKeys::BOX_SIZING)
        }
        "overflow" => {
            let mut parts = v.split_whitespace();
            let x = or_ignore!(parts.next().and_then(|p| keyword(p, &OVERFLOW)));
            let y = match parts.next() {
                Some(p) => or_ignore!(keyword(p, &OVERFLOW)),
                None => x,
            };
            if parts.next().is_some() {
                return Some(0);
            }
            put_i8(buf, K::OVERFLOW_X, x);
            put_i8(buf, K::OVERFLOW_Y, y);
            done(StateKeys::OVERFLOW_X | StateKeys::OVERFLOW_Y | StateKeys::OVERFLOW)
        }
        "overflow-x" => {
            put_i8(buf, K::OVERFLOW_X, or_ignore!(keyword(v, &OVERFLOW)));
            done(StateKeys::OVERFLOW_X | StateKeys::OVERFLOW)
        }
        "overflow-y" => {
            put_i8(buf, K::OVERFLOW_Y, or_ignore!(keyword(v, &OVERFLOW)));
            done(StateKeys::OVERFLOW_Y | StateKeys::OVERFLOW)
        }
        "float" => {
            put_i8(buf, K::FLOAT, or_ignore!(keyword(v, &[("none", 0), ("left", 1), ("right", 2)])));
            done(StateKeys::FLOAT)
        }
        "clear" => {
            put_i8(buf, K::CLEAR, or_ignore!(keyword(v, &[("none", 0), ("left", 1), ("right", 2), ("both", 3)])));
            done(StateKeys::CLEAR)
        }
        "direction" => {
            put_i8(buf, K::DIRECTION, or_ignore!(keyword(v, &[("ltr", 1), ("rtl", 2)])));
            done(StateKeys::DIRECTION)
        }
        "flex-direction" => {
            put_i8(buf, K::FLEX_DIRECTION, or_ignore!(keyword(v, &FLEX_DIRECTION)));
            done(StateKeys::FLEX_DIRECTION)
        }
        "flex-wrap" => {
            put_i8(buf, K::FLEX_WRAP, or_ignore!(keyword(v, &FLEX_WRAP)));
            done(StateKeys::FLEX_WRAP)
        }
        "flex-grow" => {
            put_f32(buf, K::FLEX_GROW, or_ignore!(number(v).filter(|n| *n >= 0.0)));
            done(StateKeys::FLEX_GROW)
        }
        "flex-shrink" => {
            put_f32(buf, K::FLEX_SHRINK, or_ignore!(number(v).filter(|n| *n >= 0.0)));
            done(StateKeys::FLEX_SHRINK)
        }
        "flex-basis" => {
            let basis_value = if v.eq_ignore_ascii_case("content") { (9, 0.0, 0.0) } else { or_ignore!(dimension(v, basis, false)) };
            put_lpa(buf, basis_value, (K::FLEX_BASIS_TYPE, K::FLEX_BASIS_VALUE, K::FLEX_BASIS_CALC_LENGTH));
            done(StateKeys::FLEX_BASIS)
        }
        "flex" => {
            let (grow, shrink, flex_basis) = or_ignore!(flex(v, basis));
            put_f32(buf, K::FLEX_GROW, grow);
            put_f32(buf, K::FLEX_SHRINK, shrink);
            put_lpa(buf, flex_basis, (K::FLEX_BASIS_TYPE, K::FLEX_BASIS_VALUE, K::FLEX_BASIS_CALC_LENGTH));
            done(StateKeys::FLEX_GROW | StateKeys::FLEX_SHRINK | StateKeys::FLEX_BASIS)
        }
        "grid-lanes-direction" => {
            put_i8(buf, K::GRID_LANES_DIRECTION, or_ignore!(keyword(v, &[("normal", 0), ("row", 1), ("column", 2)])));
            done(StateKeys::GRID_LANES_DIRECTION)
        }
        "fit-tolerance" => {
            let (ty, tolerance) = if v.eq_ignore_ascii_case("normal") {
                (0, 0.0)
            } else if v.eq_ignore_ascii_case("infinite") {
                (3, 0.0)
            } else {
                let (t, x, _) = or_ignore!(lp(v, basis).filter(|(t, x, _)| *t != CALC_TYPE && *x >= 0.0));
                (t + 1, x)
            };
            put_i8(buf, K::FIT_TOLERANCE_TYPE, ty);
            put_f32(buf, K::FIT_TOLERANCE_VALUE, tolerance);
            done(StateKeys::FIT_TOLERANCE)
        }
        "align-items" | "align-self" | "justify-items" | "justify-self" => {
            let code = or_ignore!(keyword(v, &ALIGN_ITEMS));
            let (key, state) = match name {
                "align-items" => (K::ALIGN_ITEMS, StateKeys::ALIGN_ITEMS),
                "align-self" => (K::ALIGN_SELF, StateKeys::ALIGN_SELF),
                "justify-items" => (K::JUSTIFY_ITEMS, StateKeys::JUSTIFY_ITEMS),
                _ => (K::JUSTIFY_SELF, StateKeys::JUSTIFY_SELF),
            };
            put_i8(buf, key, code);
            done(state)
        }
        "align-content" | "justify-content" => {
            let code = or_ignore!(keyword(v, &ALIGN_CONTENT));
            let (key, state) = if name == "align-content" {
                (K::ALIGN_CONTENT, StateKeys::ALIGN_CONTENT)
            } else {
                (K::JUSTIFY_CONTENT, StateKeys::JUSTIFY_CONTENT)
            };
            put_i8(buf, key, code);
            done(state)
        }
        "gap" | "row-gap" | "column-gap" => {
            let parts = or_ignore!(parse_with(v, |i| gap_pair(i, false)).or_else(|| parse_with(v, |i| gap_pair(i, true))));
            if name != "gap" && parts.1.is_some() {
                return Some(0);
            }
            // -0 is a zero the author wrote, see `Style::gap_is_normal`.
            let encode = |v: Option<CalcValue>| match v.map(|v| lp_codes_calc(encode_calc(v, basis))) {
                None => (0, 0.0, 0.0),
                Some((0, 0.0, _)) => (0, -0.0, 0.0),
                Some(code) => code,
            };
            let first = encode(parts.0);
            let second = parts.1.map_or(first, encode);
            if name != "column-gap" {
                put_lpa(buf, first, (K::GAP_ROW_TYPE, K::GAP_ROW_VALUE, K::GAP_ROW_CALC_LENGTH));
            }
            if name != "row-gap" {
                put_lpa(buf, second, (K::GAP_COLUMN_TYPE, K::GAP_COLUMN_VALUE, K::GAP_COLUMN_CALC_LENGTH));
            }
            done(StateKeys::GAP)
        }
        "width" | "height" | "min-width" | "min-height" | "max-width" | "max-height" => {
            let size = or_ignore!(dimension(v, basis, name.starts_with("max-")));
            let (keys, state) = match name {
                "width" => ((K::WIDTH_TYPE, K::WIDTH_VALUE, K::WIDTH_CALC_LENGTH), StateKeys::SIZE),
                "height" => ((K::HEIGHT_TYPE, K::HEIGHT_VALUE, K::HEIGHT_CALC_LENGTH), StateKeys::SIZE),
                "min-width" => ((K::MIN_WIDTH_TYPE, K::MIN_WIDTH_VALUE, K::MIN_WIDTH_CALC_LENGTH), StateKeys::MIN_SIZE),
                "min-height" => ((K::MIN_HEIGHT_TYPE, K::MIN_HEIGHT_VALUE, K::MIN_HEIGHT_CALC_LENGTH), StateKeys::MIN_SIZE),
                "max-width" => ((K::MAX_WIDTH_TYPE, K::MAX_WIDTH_VALUE, K::MAX_WIDTH_CALC_LENGTH), StateKeys::MAX_SIZE),
                _ => ((K::MAX_HEIGHT_TYPE, K::MAX_HEIGHT_VALUE, K::MAX_HEIGHT_CALC_LENGTH), StateKeys::MAX_SIZE),
            };
            put_lpa(buf, size, keys);
            done(state)
        }
        "top" | "right" | "bottom" | "left" => {
            let side = or_ignore!(lpa(v, basis, true));
            let keys = match name {
                "top" => (K::INSET_TOP_TYPE, K::INSET_TOP_VALUE, K::INSET_TOP_CALC_LENGTH),
                "right" => (K::INSET_RIGHT_TYPE, K::INSET_RIGHT_VALUE, K::INSET_RIGHT_CALC_LENGTH),
                "bottom" => (K::INSET_BOTTOM_TYPE, K::INSET_BOTTOM_VALUE, K::INSET_BOTTOM_CALC_LENGTH),
                _ => (K::INSET_LEFT_TYPE, K::INSET_LEFT_VALUE, K::INSET_LEFT_CALC_LENGTH),
            };
            put_lpa(buf, side, keys);
            done(StateKeys::INSET)
        }
        "margin-top" | "margin-right" | "margin-bottom" | "margin-left" => {
            let side = or_ignore!(lpa(v, basis, true));
            let keys = match name {
                "margin-top" => (K::MARGIN_TOP_TYPE, K::MARGIN_TOP_VALUE, K::MARGIN_TOP_CALC_LENGTH),
                "margin-right" => (K::MARGIN_RIGHT_TYPE, K::MARGIN_RIGHT_VALUE, K::MARGIN_RIGHT_CALC_LENGTH),
                "margin-bottom" => (K::MARGIN_BOTTOM_TYPE, K::MARGIN_BOTTOM_VALUE, K::MARGIN_BOTTOM_CALC_LENGTH),
                _ => (K::MARGIN_LEFT_TYPE, K::MARGIN_LEFT_VALUE, K::MARGIN_LEFT_CALC_LENGTH),
            };
            put_lpa(buf, side, keys);
            done(StateKeys::MARGIN)
        }
        "padding-top" | "padding-right" | "padding-bottom" | "padding-left" => {
            let side = or_ignore!(lp(v, basis).filter(|(t, x, _)| *t == CALC_TYPE || *x >= 0.0));
            let keys = match name {
                "padding-top" => (K::PADDING_TOP_TYPE, K::PADDING_TOP_VALUE, K::PADDING_TOP_CALC_LENGTH),
                "padding-right" => (K::PADDING_RIGHT_TYPE, K::PADDING_RIGHT_VALUE, K::PADDING_RIGHT_CALC_LENGTH),
                "padding-bottom" => (K::PADDING_BOTTOM_TYPE, K::PADDING_BOTTOM_VALUE, K::PADDING_BOTTOM_CALC_LENGTH),
                _ => (K::PADDING_LEFT_TYPE, K::PADDING_LEFT_VALUE, K::PADDING_LEFT_CALC_LENGTH),
            };
            put_lpa(buf, side, keys);
            done(StateKeys::PADDING)
        }
        "aspect-ratio" => {
            let ratio = if v.eq_ignore_ascii_case("auto") {
                f32::NAN
            } else if let Some((w, h)) = v.split_once('/') {
                let (w, h) = (or_ignore!(number(w)), or_ignore!(number(h)));
                if w <= 0.0 || h <= 0.0 {
                    return Some(0);
                }
                let ratio = w / h;
                if !ratio.is_finite() || ratio <= 0.0 {
                    return Some(0);
                }
                ratio
            } else {
                or_ignore!(number(v).filter(|n| *n > 0.0))
            };
            put_f32(buf, K::ASPECT_RATIO, ratio);
            done(StateKeys::ASPECT_RATIO)
        }
        "z-index" => {
            let z = if v.eq_ignore_ascii_case("auto") { None } else { Some(or_ignore!(v.parse::<i32>().ok())) };
            put_u32(buf, K::Z_INDEX, z.unwrap_or(0) as u32);
            set_stacking(buf, STACKING_Z_INDEX, z.is_some());
            done(StateKeys::Z_INDEX)
        }
        "mix-blend-mode" => {
            let mode = BLEND_MODES.iter().position(|m| m.eq_ignore_ascii_case(v));
            buf[K::MIX_BLEND_MODE as usize] = or_ignore!(mode) as u8;
            done(StateKeys::Z_INDEX)
        }
        "isolation" => {
            let isolate = or_ignore!(keyword(v, &[("auto", 0), ("isolate", 1)]));
            set_stacking(buf, STACKING_ISOLATE, isolate != 0);
            done(StateKeys::Z_INDEX)
        }
        "order" => {
            let order = or_ignore!(v.parse::<i32>().ok());
            put_u32(buf, K::ORDER, order as u32);
            done(StateKeys::ORDER)
        }
        "color" => {
            match or_ignore!(parse_with(v, parse_color)) {
                CssColor::Argb(argb) => {
                    put_u32(buf, K::FONT_COLOR, argb);
                    put_i8(buf, K::FONT_COLOR_STATE, 1);
                }
                // Follows the parent's color.
                CssColor::CurrentColor => put_i8(buf, K::FONT_COLOR_STATE, 0),
            }
            done(StateKeys::FONT_COLOR)
        }
        "background-color" => {
            let argb = match or_ignore!(parse_with(v, parse_color)) {
                CssColor::Argb(argb) => argb,
                CssColor::CurrentColor => current_argb,
            };
            put_u32(buf, K::BACKGROUND_COLOR, argb);
            put_u8(buf, K::BACKGROUND_COLOR_STATE, 1);
            put_i8(buf, K::BACKGROUND_COLOR_TYPE, 0);
            done(StateKeys::BACKGROUND_COLOR)
        }
        "border-top-width" | "border-right-width" | "border-bottom-width" | "border-left-width" => {
            let side = or_ignore!(border_side_index(name));
            let w = or_ignore!(parse_with(v, |i| box_values::width_of(i, basis)));
            let (ty_key, val_key, _, _) = box_values::BORDER_KEYS[side];
            put_i8(buf, ty_key, 0);
            put_f32(buf, val_key, w);
            done(StateKeys::BORDER)
        }
        "border-top-style" | "border-right-style" | "border-bottom-style" | "border-left-style" => {
            let side = or_ignore!(border_side_index(name));
            let st = or_ignore!(parse_with(v, box_values::style_of));
            let (ty_key, val_key, style_key, _) = box_values::BORDER_KEYS[side];
            put_u8(buf, style_key, st);
            if st <= 1 {
                put_i8(buf, ty_key, 0);
                put_f32(buf, val_key, 0.0);
            }
            done(StateKeys::BORDER_STYLE | StateKeys::BORDER)
        }
        "border-top-color" | "border-right-color" | "border-bottom-color" | "border-left-color" => {
            let side = or_ignore!(border_side_index(name));
            let argb = match or_ignore!(parse_with(v, parse_color)) {
                CssColor::Argb(argb) => argb,
                CssColor::CurrentColor => current_argb,
            };
            let (_, _, _, color_key) = box_values::BORDER_KEYS[side];
            put_u32(buf, color_key, argb);
            done(StateKeys::BORDER_COLOR)
        }
        "font-size" => {
            let (size, percent) = or_ignore!(font_size(v, basis));
            put_f32(buf, K::FONT_SIZE, size);
            put_i8(buf, K::FONT_SIZE_TYPE, percent as i8);
            put_i8(buf, K::FONT_SIZE_STATE, 1);
            done(StateKeys::FONT_SIZE)
        }
        "font-weight" => {
            let weight = or_ignore!(keyword(v, &FONT_WEIGHT).or_else(|| v.parse::<i32>().ok().filter(|w| (1..=1000).contains(w))));
            put_u32(buf, K::FONT_WEIGHT, weight as u32);
            put_i8(buf, K::FONT_WEIGHT_STATE, 1);
            done(StateKeys::FONT_WEIGHT)
        }
        "font-style" => {
            let first = v.split_whitespace().next().unwrap_or("");
            put_i8(buf, K::FONT_STYLE_TYPE, or_ignore!(keyword(first, &FONT_STYLE)));
            put_i8(buf, K::FONT_STYLE_STATE, 1);
            done(StateKeys::FONT_STYLE)
        }
        "line-height" => {
            if v.eq_ignore_ascii_case("normal") {
                put_u8(buf, K::LINE_HEIGHT_STATE, 0);
            } else if let Some(n) = number(v) {
                put_f32(buf, K::LINE_HEIGHT, n.max(0.0));
                put_u8(buf, K::LINE_HEIGHT_TYPE, 0);
                put_u8(buf, K::LINE_HEIGHT_STATE, 1);
            } else {
                let len = or_ignore!(parse_with(v, |i| css_px(i, basis)));
                // Descendants inherit a percentage as a length. Without an absolute font size in the
                // block that length isn't known yet, and it is stored as a number is.
                let (value, ty) = match (len.unit, own_size) {
                    (LenUnit::Percent, Some(size)) => (len.value * size, 1),
                    (LenUnit::Percent, None) => (len.value, 0),
                    _ => (len.value, 1),
                };
                put_f32(buf, K::LINE_HEIGHT, value.max(0.0));
                put_u8(buf, K::LINE_HEIGHT_TYPE, ty);
                put_u8(buf, K::LINE_HEIGHT_STATE, 1);
            }
            done(StateKeys::LINE_HEIGHT)
        }
        "letter-spacing" => {
            let spacing = if v.eq_ignore_ascii_case("normal") {
                0.0
            } else {
                match or_ignore!(parse_with(v, |i| value(i, false))) {
                    Value::Len(l) if l.unit != LenUnit::Percent => encode(Value::Len(l), basis).1,
                    _ => return Some(0),
                }
            };
            put_f32(buf, K::LETTER_SPACING, spacing);
            put_u8(buf, K::LETTER_SPACING_STATE, 1);
            done(StateKeys::LETTER_SPACING)
        }
        "white-space" => {
            put_u8(buf, K::WHITE_SPACE, or_ignore!(keyword(v, &WHITE_SPACE)));
            put_i8(buf, K::WHITE_SPACE_STATE, 1);
            done(StateKeys::WHITE_SPACE)
        }
        "text-transform" => {
            put_i8(buf, K::TEXT_TRANSFORM, or_ignore!(keyword(v, &TEXT_TRANSFORM)));
            put_i8(buf, K::TEXT_TRANSFORM_STATE, 1);
            done(StateKeys::TEXT_TRANSFORM)
        }
        "text-overflow" => {
            put_u8(buf, K::TEXT_OVERFLOW, or_ignore!(keyword(v, &[("clip", 0u8), ("ellipsis", 1)])));
            put_i8(buf, K::TEXT_OVERFLOW_STATE, 1);
            done(StateKeys::TEXT_OVERFLOW)
        }
        "text-wrap" => {
            put_u8(buf, K::TEXT_WRAP, or_ignore!(keyword(v, &TEXT_WRAP)));
            put_i8(buf, K::TEXT_WRAP_STATE, 1);
            done(StateKeys::TEXT_WRAP)
        }
        "text-justify" => {
            put_i8(buf, K::TEXT_JUSTIFY, or_ignore!(keyword(v, &TEXT_JUSTIFY)));
            put_i8(buf, K::TEXT_JUSTIFY_STATE, 1);
            done(StateKeys::TEXT_JUSTIFY)
        }
        "text-align" => {
            put_i8(buf, K::TEXT_ALIGN, or_ignore!(keyword(v, &TEXT_ALIGN)));
            put_i8(buf, K::TEXT_ALIGN_STATE, 1);
            done(StateKeys::TEXT_ALIGN)
        }
        "list-style-type" => {
            put_u8(buf, K::LIST_STYLE_TYPE, or_ignore!(keyword(v, &super::list_marker::TYPES)));
            put_i8(buf, K::LIST_STYLE_TYPE_STATE, 1);
            done(StateKeys::LIST_STYLE_TYPE)
        }
        "list-style-position" => {
            put_u8(buf, K::LIST_STYLE_POSITION, or_ignore!(keyword(v, &[("outside", 0u8), ("inside", 1)])));
            put_i8(buf, K::LIST_STYLE_POSITION_STATE, 1);
            done(StateKeys::LIST_STYLE_POSITION)
        }
        "object-fit" => {
            put_u8(buf, K::OBJECT_FIT, or_ignore!(keyword(v, &OBJECT_FIT)));
            done(StateKeys::OBJECT_FIT)
        }
        "transform-origin" | "object-position" => {
            let ((xt, x), (yt, y), z) = or_ignore!(position(v, basis, name == "transform-origin"));
            let keys = if name == "transform-origin" {
                (K::TRANSFORM_ORIGIN_X_TYPE, K::TRANSFORM_ORIGIN_X_VALUE, K::TRANSFORM_ORIGIN_Y_TYPE, K::TRANSFORM_ORIGIN_Y_VALUE, K::TRANSFORM_ORIGIN_STATE)
            } else {
                (K::OBJECT_POSITION_X_TYPE, K::OBJECT_POSITION_X_VALUE, K::OBJECT_POSITION_Y_TYPE, K::OBJECT_POSITION_Y_VALUE, K::OBJECT_POSITION_STATE)
            };
            put_u8(buf, keys.0, xt);
            put_f32(buf, keys.1, x);
            put_u8(buf, keys.2, yt);
            put_f32(buf, keys.3, y);
            put_u8(buf, keys.4, 1);
            if name == "transform-origin" {
                put_f32(buf, K::TRANSFORM_ORIGIN_Z, z);
            }
            done(if name == "transform-origin" {
                StateKeys::TRANSFORM_ORIGIN
            } else {
                StateKeys::OBJECT_POSITION
            })
        }
        "text-indent" => {
            // `hanging` and `each-line` are accepted and not modelled.
            let mut tokens = v.split_whitespace().filter(|t| !t.eq_ignore_ascii_case("hanging") && !t.eq_ignore_ascii_case("each-line"));
            let token = or_ignore!(tokens.next());
            if tokens.next().is_some() {
                return Some(0);
            }
            let (ty, indent) = or_ignore!(percent_or_length(token, basis));
            put_f32(buf, K::TEXT_INDENT, indent);
            put_u8(buf, K::TEXT_INDENT_TYPE, ty);
            put_u8(buf, K::TEXT_INDENT_STATE, 1);
            done(StateKeys::TEXT_INDENT)
        }
        "word-spacing" => {
            let (ty, spacing) = if v.eq_ignore_ascii_case("normal") { (2, 0.0) } else { or_ignore!(percent_or_length(v, basis)) };
            put_u8(buf, K::WORD_SPACING_TYPE, ty);
            put_f32(buf, K::WORD_SPACING, spacing);
            put_u8(buf, K::WORD_SPACING_STATE, 1);
            done(StateKeys::WORD_SPACING)
        }
        "font-stretch" => {
            let stretch = match keyword(v, &FONT_STRETCH) {
                Some(k) => k,
                None => match or_ignore!(parse_with(v, |i| i.expect_percentage().map_err(Into::into))) {
                    p if p >= 0.0 => (p * 10000.0).round() as i32,
                    _ => return Some(0),
                },
            };
            put_u32(buf, K::FONT_STRETCH, stretch as u32);
            put_u8(buf, K::FONT_STRETCH_STATE, 1);
            done(StateKeys::FONT_STRETCH)
        }
        "font-variant-numeric" => {
            let mut mask = 0u8;
            if !v.eq_ignore_ascii_case("normal") {
                for token in v.split_whitespace() {
                    let bit = or_ignore!(keyword(token, &FONT_VARIANT_NUMERIC));
                    // One keyword per group: figures, spacing, fractions, ordinal, slashed-zero.
                    let group = match bit {
                        1 | 2 => 3,
                        4 | 8 => 12,
                        16 | 32 => 48,
                        b => b,
                    };
                    if mask & group != 0 {
                        return Some(0);
                    }
                    mask |= bit;
                }
                if mask == 0 {
                    return Some(0);
                }
            }
            put_u8(buf, K::FONT_VARIANT_NUMERIC, mask);
            put_u8(buf, K::FONT_VARIANT_NUMERIC_STATE, 1);
            done(StateKeys::FONT_VARIANT_NUMERIC)
        }
        _ => None,
    }
}

/// A percentage (type 1, its number as written) or a length (type 0, platform pixels).
fn percent_or_length(css: &str, basis: &BoxBasis) -> Option<(u8, f32)> {
    match parse_with(css.trim(), |i| value(i, false))? {
        Value::Len(l) if l.unit == LenUnit::Percent => Some((1, l.value * 100.0)),
        len => Some((0, encode(len, basis).1)),
    }
}

/// `transform-origin` (x y z) or `object-position` (x y): keywords in either order, a missing
/// axis centred; percentages as written (type 1), lengths in platform pixels (type 0).
pub(super) fn position(
    css: &str,
    basis: &BoxBasis,
    allow_z: bool,
) -> Option<((u8, f32), (u8, f32), f32)> {
    let parts: Vec<&str> = css.split_whitespace().collect();
    if parts.is_empty() || parts.len() > if allow_z { 3 } else { 2 } {
        return None;
    }
    let z = match parts.get(2) {
        Some(z) => percent_or_length(z, basis).filter(|(t, _)| *t == 0)?.1,
        None => 0.0,
    };
    let x_kw = |t: &str| keyword(t, &[("left", 0.0), ("center", 50.0), ("right", 100.0)]);
    let y_kw = |t: &str| keyword(t, &[("top", 0.0), ("center", 50.0), ("bottom", 100.0)]);
    let (mut first, mut second) = (parts[0], parts.get(1).copied().unwrap_or("center"));
    if y_kw(first).is_some() && x_kw(second).is_some() {
        std::mem::swap(&mut first, &mut second);
    }
    let x = match x_kw(first) {
        Some(p) => (1, p),
        None => percent_or_length(first, basis)?,
    };
    let y = match y_kw(second) {
        Some(p) => (1, p),
        None => percent_or_length(second, basis)?,
    };
    Some((x, y, z))
}

fn split_top_level_whitespace(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, None::<usize>);
    for (i, c) in s.char_indices() {
        match c {
            '(' => {
                start.get_or_insert(i);
                depth += 1;
            }
            ')' => {
                start.get_or_insert(i);
                depth = (depth - 1).max(0);
            }
            c if c.is_whitespace() && depth == 0 => {
                if let Some(st) = start.take() {
                    out.push(&s[st..i]);
                }
            }
            _ => {
                start.get_or_insert(i);
            }
        }
    }
    if let Some(st) = start {
        out.push(&s[st..]);
    }
    out
}

/// `none | auto | initial | <grow> <shrink>? <basis>? | <basis> [<grow> <shrink>?]`, as grow, shrink and basis.
fn flex(css: &str, basis: &BoxBasis) -> Option<(f32, f32, EncodedCalc)> {
    let auto = (LPA_AUTO, 0.0, 0.0);
    match css.to_ascii_lowercase().as_str() {
        "none" => return Some((0.0, 0.0, auto)),
        "auto" => return Some((1.0, 1.0, auto)),
        "initial" => return Some((0.0, 1.0, auto)),
        _ => {}
    }
    let parts = split_top_level_whitespace(css);
    if parts.is_empty() {
        return None;
    }
    let mut numbers: Vec<f32> = parts.iter().map_while(|p| number(p)).collect();
    let basis_parts = if numbers.len() == 3 && numbers[2] == 0.0 {
        // After two factors, a unitless 0 is the basis.
        numbers.pop();
        &["0px"][..]
    } else if !numbers.is_empty() {
        &parts[numbers.len()..]
    } else {
        numbers = parts.iter().rev().map_while(|p| number(p)).collect();
        numbers.reverse();
        &parts[..parts.len() - numbers.len()]
    };
    if numbers.len() > 2 || numbers.iter().any(|n| *n < 0.0) {
        return None;
    }
    let flex_basis = match basis_parts {
        // A unitless shorthand's basis is 0%.
        [] => (2, 0.0, 0.0),
        [one] => dimension(one, basis, false)?,
        _ => return None,
    };
    match numbers.as_slice() {
        [] => Some((1.0, 1.0, flex_basis)),
        [grow] => Some((*grow, 1.0, flex_basis)),
        [grow, shrink] => Some((*grow, *shrink, flex_basis)),
        _ => None,
    }
}

/// Index into `box_values::BORDER_KEYS` (`[left, right, top, bottom]`).
fn border_side_index(name: &str) -> Option<usize> {
    let rest = name.strip_prefix("border-")?;
    if rest.starts_with("left-") {
        Some(0)
    } else if rest.starts_with("right-") {
        Some(1)
    } else if rest.starts_with("top-") {
        Some(2)
    } else if rest.starts_with("bottom-") {
        Some(3)
    } else {
        None
    }
}

/// The font size in CSS px, or a percentage of the parent's (`em` too), as the TS setter stores it.
fn font_size(css: &str, basis: &BoxBasis) -> Option<(f32, bool)> {
    const KEYWORDS: [(&str, (f32, bool)); 9] = [
        ("xx-small", (9.0, false)),
        ("x-small", (10.0, false)),
        ("small", (13.0, false)),
        ("medium", (16.0, false)),
        ("large", (18.0, false)),
        ("x-large", (24.0, false)),
        ("xx-large", (32.0, false)),
        ("smaller", (83.3, true)),
        ("larger", (120.0, true)),
    ];
    if let Some(kw) = keyword(css.trim(), &KEYWORDS) {
        return Some(kw);
    }
    let len = parse_with(css, |i| {
        let location = i.current_source_location();
        match *i.next()? {
            Token::Dimension { value, ref unit, .. } if unit.eq_ignore_ascii_case("em") => Some(Len::percent(value)),
            Token::Dimension { value, ref unit, .. } => len_from_dimension(value, unit),
            Token::Percentage { unit_value, .. } => Some(Len::percent(unit_value)),
            Token::Number { value, .. } => Some(Len::px(value)),
            _ => None,
        }
        .ok_or_else(|| location.new_custom_error::<(), ()>(()))
    })?;
    if len.value < 0.0 {
        return None;
    }
    Some(match len.unit {
        LenUnit::Percent => (len.value * 100.0, true),
        LenUnit::Dppx => (len.value / basis.scale.max(f32::MIN_POSITIVE), false),
        _ => (basis.lengths.px(len), false),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::filter::LengthBasis;
    use crate::style::arena::STYLE_BUFFER_SIZE;

    const BASIS: BoxBasis = BoxBasis { lengths: LengthBasis { em: 10.0, rem: 16.0, viewport: (400.0, 800.0) }, scale: 2.0 };

    fn f32_at(buf: &[u8], k: K) -> f32 {
        f32::from_le_bytes(buf[k as usize..][..4].try_into().unwrap())
    }

    #[test]
    fn splits_on_top_level_semicolons() {
        let d = split("Color: red; background: url(\"a;b.png\") ; width:10px !important;; bad");
        assert_eq!(d, vec![
            ("color".into(), "red".into()),
            ("background".into(), "url(\"a;b.png\")".into()),
            ("width".into(), "10px".into()),
        ]);
    }

    #[test]
    fn split_handles_escapes_comments_and_trailing_important() {
        let d = split(
            r#"/* a: b; */ content: "a\";b"; background: url("https://example.com/!important.png"); padding: 10px/*c*/20px; width: 10px ! important /* trailing */; height: 20px !/*c*/IMPORTANT"#,
        );
        assert_eq!(
            d,
            vec![
                ("content".into(), r#""a\";b""#.into()),
                ("background".into(), r#"url("https://example.com/!important.png")"#.into()),
                ("padding".into(), "10px 20px".into()),
                ("width".into(), "10px".into()),
                ("height".into(), "20px".into()),
            ]
        );
        let d = split(
            r#"content: "a !important b"; a: 'x\';y'; b: "end\\"; c: "/* keep */" !important; d: url(https://example.com/!important); e: 10px !important foo; f: 10px !importantly; g: red /* unclosed"#,
        );
        assert_eq!(
            d,
            vec![
                ("content".into(), r#""a !important b""#.into()),
                ("a".into(), r#"'x\';y'"#.into()),
                ("b".into(), r#""end\\""#.into()),
                ("c".into(), r#""/* keep */""#.into()),
                ("d".into(), "url(https://example.com/!important)".into()),
                ("e".into(), "10px !important foo".into()),
                ("f".into(), "10px !importantly".into()),
                ("g".into(), "red".into()),
            ]
        );
        let d = split(
            r#"font-family: Foo\'s; background: url(https://example.com/a/*b*/c.png); mask-image: url(https://example.com/a/*unclosed); content: a\!important; color: red"#,
        );
        assert_eq!(
            d,
            vec![
                ("font-family".into(), r#"Foo\'s"#.into()),
                ("background".into(), "url(https://example.com/a/*b*/c.png)".into()),
                ("mask-image".into(), "url(https://example.com/a/*unclosed)".into()),
                ("content".into(), r#"a\!important"#.into()),
                ("color".into(), "red".into()),
            ]
        );
    }

    #[test]
    fn line_height_percentage() {
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        let a = apply_block("line-height: 120%", &BASIS, 0, &mut buf);
        assert_eq!(a.state, StateKeys::LINE_HEIGHT.bits());
        assert_eq!(
            (f32_at(&buf, K::LINE_HEIGHT), buf[K::LINE_HEIGHT_TYPE as usize], buf[K::LINE_HEIGHT_STATE as usize]),
            (1.2, 0, 1)
        );

        let mut read = |css: &str| {
            apply_block(css, &BASIS, 0, &mut buf);
            (f32_at(&buf, K::LINE_HEIGHT), buf[K::LINE_HEIGHT_TYPE as usize])
        };
        assert_eq!(read("font-size: 20px; line-height: 150%"), (30.0, 1));
        assert_eq!(read("line-height: 150%; font-size: 10px; font-size: 2rem"), (48.0, 1));
        assert_eq!(read("line-height: 150%; font-size: 10px; font-size: bad"), (15.0, 1));
        assert_eq!(read("font-size: 20px; line-height: 1.5"), (1.5, 0));
        assert_eq!(read("font-size: 2em; line-height: 150%"), (1.5, 0));
        assert_eq!(read("font-size: 10px; font-size: 80%; line-height: 150%"), (1.5, 0));
    }

    #[test]
    fn aspect_ratio_rejects_overflow_and_underflow() {
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        apply_block("aspect-ratio: 16 / 9", &BASIS, 0, &mut buf);
        let before = buf.clone();
        for css in ["aspect-ratio: 1e38 / 1e-38", "aspect-ratio: 1e-38 / 1e38"] {
            let a = apply_block(css, &BASIS, 0, &mut buf);
            assert_eq!(a.state, 0, "{css}");
            assert_eq!(buf, before, "{css}");
        }
    }

    #[test]
    fn flex_basis_before_grow_and_shrink() {
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        let read = |buf: &[u8]| {
            (
                f32_at(buf, K::FLEX_GROW),
                f32_at(buf, K::FLEX_SHRINK),
                buf[K::FLEX_BASIS_TYPE as usize] as i8,
                f32_at(buf, K::FLEX_BASIS_VALUE),
                f32_at(buf, K::FLEX_BASIS_CALC_LENGTH),
            )
        };
        apply_block("flex: 100px 1", &BASIS, 0, &mut buf);
        assert_eq!(read(&buf), (1.0, 1.0, 1, 200.0, 0.0));
        apply_block("flex: 50% 2 0", &BASIS, 0, &mut buf);
        assert_eq!(read(&buf), (2.0, 0.0, 2, 0.5, 0.0));
        apply_block("flex: calc(50% - 4px) 1", &BASIS, 0, &mut buf);
        assert_eq!(read(&buf), (1.0, 1.0, CALC_TYPE, 0.5, -8.0));
        apply_block("flex: calc(50% - 4px) 2 0", &BASIS, 0, &mut buf);
        assert_eq!(read(&buf), (2.0, 0.0, CALC_TYPE, 0.5, -8.0));
        for (css, grow, shrink) in [("flex: 3 2 0", 3.0, 2.0), ("flex: 0 0 0", 0.0, 0.0)] {
            let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
            apply_block(css, &BASIS, 0, &mut buf);
            assert_eq!(read(&buf), (grow, shrink, 1, 0.0, 0.0), "{css}");
        }

        let before = buf.clone();
        for bad in [
            "flex: 1 100px 2",
            "flex: 1 2 3",
            "flex: 0 1 1",
            "flex: 1 1 0 0",
            "flex: 1 2 3 4",
            "flex: 100px -1",
            "flex: 100px 1 -2",
            "flex: -1 100px",
            "flex: 100px NaN",
            "flex: 100px inf",
            "flex: 100px 1 2 3",
        ] {
            let a = apply_block(bad, &BASIS, 0, &mut buf);
            assert_eq!(a.state, 0, "{bad}");
            assert_eq!(buf, before, "{bad}");
        }
    }

    #[test]
    fn writes_blend_modes() {
        let write = |block: &str| {
            let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
            let applied = apply_block(block, &BASIS, 0, &mut buf);
            assert!(applied.rest.is_empty(), "{block}");
            (buf[K::MIX_BLEND_MODE as usize], applied.state)
        };
        assert_eq!(write("mix-blend-mode: Multiply"), (1, StateKeys::Z_INDEX.bits()));
        assert_eq!(write("mix-blend-mode: plus-lighter"), (0, 0));
        assert_eq!(write("mix-blend-mode: luminosity"), (15, StateKeys::Z_INDEX.bits()));
        assert_eq!(write("mix-blend-mode: normal"), (0, StateKeys::Z_INDEX.bits()));
    }

    #[test]
    fn writes_grid_lanes() {
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        let a = apply_block("display: grid-lanes; grid-lanes-direction: row; fit-tolerance: 4px", &BASIS, 0, &mut buf);
        assert_eq!((buf[K::DISPLAY as usize], buf[K::DISPLAY_MODE as usize]), (8, 0));
        assert_eq!(buf[K::GRID_LANES_DIRECTION as usize], 1);
        assert_eq!((buf[K::FIT_TOLERANCE_TYPE as usize], f32_at(&buf, K::FIT_TOLERANCE_VALUE)), (1, 8.0));
        assert_eq!(a.state, (StateKeys::DISPLAY | StateKeys::DISPLAY_MODE | StateKeys::GRID_LANES_DIRECTION | StateKeys::FIT_TOLERANCE).bits());

        apply_block("display: inline-grid-lanes; fit-tolerance: 25%", &BASIS, 0, &mut buf);
        assert_eq!((buf[K::DISPLAY as usize], buf[K::DISPLAY_MODE as usize]), (8, 2));
        assert_eq!((buf[K::FIT_TOLERANCE_TYPE as usize], f32_at(&buf, K::FIT_TOLERANCE_VALUE)), (2, 0.25));
        apply_block("fit-tolerance: infinite", &BASIS, 0, &mut buf);
        assert_eq!(buf[K::FIT_TOLERANCE_TYPE as usize], 3);
        apply_block("fit-tolerance: normal", &BASIS, 0, &mut buf);
        assert_eq!(buf[K::FIT_TOLERANCE_TYPE as usize], 0);

        let ignored = apply_block("grid-lanes-direction: diagonal; fit-tolerance: -1px", &BASIS, 0, &mut buf);
        assert_eq!(ignored.state, 0);
        assert_eq!(buf[K::GRID_LANES_DIRECTION as usize], 1);
    }

    #[test]
    fn writes_calc_lengths() {
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        apply_block(
            "left: calc(50% - 8px); width: calc(100% - 2rem); padding-top: calc(10% + 1px); gap: calc(5% + 1px) 3px; flex: 1 1 calc(50% - 4px)",
            &BASIS,
            0,
            &mut buf,
        );
        let slot = |t: K, v: K, c: K| (buf[t as usize] as i8, f32_at(&buf, v), f32_at(&buf, c));
        assert_eq!(slot(K::INSET_LEFT_TYPE, K::INSET_LEFT_VALUE, K::INSET_LEFT_CALC_LENGTH), (CALC_TYPE, 0.5, -16.0));
        assert_eq!(slot(K::WIDTH_TYPE, K::WIDTH_VALUE, K::WIDTH_CALC_LENGTH), (CALC_TYPE, 1.0, -64.0));
        assert_eq!(slot(K::PADDING_TOP_TYPE, K::PADDING_TOP_VALUE, K::PADDING_TOP_CALC_LENGTH), (CALC_TYPE, 0.1, 2.0));
        assert_eq!(slot(K::GAP_ROW_TYPE, K::GAP_ROW_VALUE, K::GAP_ROW_CALC_LENGTH), (CALC_TYPE, 0.05, 2.0));
        assert_eq!(slot(K::GAP_COLUMN_TYPE, K::GAP_COLUMN_VALUE, K::GAP_COLUMN_CALC_LENGTH), (0, 6.0, 0.0));
        assert_eq!(slot(K::FLEX_BASIS_TYPE, K::FLEX_BASIS_VALUE, K::FLEX_BASIS_CALC_LENGTH), (CALC_TYPE, 0.5, -8.0));
    }

    #[test]
    fn writes_buffer_properties_and_returns_the_rest() {
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        let a = apply_block(
            "display: inline-flex; flex: 2; gap: 4px 10%; width: 50%; max-width: none; padding: 1px 2px; \
             color: #ff0000; font-size: 1.5em; font-weight: bold; line-height: 1.4; text-align: center; \
             background: red; font-family: serif; z-index: 3",
            &BASIS,
            0,
            &mut buf,
        );
        assert_eq!((buf[K::DISPLAY as usize], buf[K::DISPLAY_MODE as usize]), (1, 2));
        assert_eq!((f32_at(&buf, K::FLEX_GROW), f32_at(&buf, K::FLEX_SHRINK)), (2.0, 1.0));
        assert_eq!((buf[K::FLEX_BASIS_TYPE as usize], f32_at(&buf, K::FLEX_BASIS_VALUE)), (2, 0.0), "flex: 2 has a 0% basis");
        assert_eq!((buf[K::GAP_ROW_TYPE as usize], f32_at(&buf, K::GAP_ROW_VALUE)), (0, 8.0));
        assert_eq!((buf[K::GAP_COLUMN_TYPE as usize], f32_at(&buf, K::GAP_COLUMN_VALUE)), (1, 0.1));
        assert_eq!((buf[K::WIDTH_TYPE as usize], f32_at(&buf, K::WIDTH_VALUE)), (2, 0.5));
        assert_eq!(buf[K::MAX_WIDTH_TYPE as usize], 0);
        assert_eq!(f32_at(&buf, K::PADDING_LEFT_VALUE), 4.0);
        assert_eq!(u32::from_le_bytes(buf[K::FONT_COLOR as usize..][..4].try_into().unwrap()), 0xffff0000);
        assert_eq!((f32_at(&buf, K::FONT_SIZE), buf[K::FONT_SIZE_TYPE as usize]), (150.0, 1));
        assert_eq!(u32::from_le_bytes(buf[K::FONT_WEIGHT as usize..][..4].try_into().unwrap()), 700);
        assert_eq!((f32_at(&buf, K::LINE_HEIGHT), buf[K::LINE_HEIGHT_TYPE as usize]), (1.4, 0));
        assert_eq!(buf[K::TEXT_ALIGN as usize], 3);
        assert_eq!(u32::from_le_bytes(buf[K::Z_INDEX as usize..][..4].try_into().unwrap()), 3);
        assert_eq!(buf[K::STACKING as usize], STACKING_Z_INDEX as u8);
        assert_eq!(a.rest, vec![("background".to_string(), "red".to_string()), ("font-family".to_string(), "serif".to_string())]);
        let expected = StateKeys::DISPLAY | StateKeys::DISPLAY_MODE | StateKeys::FLEX_GROW | StateKeys::GAP | StateKeys::SIZE | StateKeys::MAX_SIZE
            | StateKeys::PADDING | StateKeys::FONT_COLOR | StateKeys::FONT_SIZE | StateKeys::FONT_WEIGHT | StateKeys::LINE_HEIGHT | StateKeys::TEXT_ALIGN | StateKeys::Z_INDEX;
        assert_eq!(a.state & expected.bits(), expected.bits());
    }

    #[test]
    fn current_color_is_the_block_color() {
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        apply_block("border-left: 1px solid currentColor; color: rgb(0 0 255)", &BASIS, 0xff00_0000, &mut buf);
        let at = K::BORDER_LEFT_COLOR as usize;
        assert_eq!(u32::from_le_bytes(buf[at..at + 4].try_into().unwrap()), 0xff00_00ff, "in either order");
        apply_block("border-left: 1px solid currentColor", &BASIS, 0xff11_2233, &mut buf);
        assert_eq!(u32::from_le_bytes(buf[at..at + 4].try_into().unwrap()), 0xff11_2233, "else the element's color");
    }

    #[test]
    fn physical_sides_win_over_older_logical_ones() {
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        let order = K::MARGIN_ORDER as usize;
        // A UA margin-block-start written before the attribute.
        buf[order + 4] = 1;
        buf[K::LOGICAL_SEQ as usize] = 1;
        apply_block("margin: 4px 8px; width: 10px", &BASIS, 0, &mut buf);
        assert_eq!(&buf[order..order + 4], &[2, 2, 2, 2]);
        assert_eq!(buf[K::SIZE_ORDER as usize], 0, "a group without logical values isn't stamped");
        apply_block("margin-left: 1px", &BASIS, 0, &mut buf);
        assert_eq!(&buf[order..order + 4], &[2, 2, 2, 3]);
    }

    #[test]
    fn invalid_values_are_ignored() {
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        apply_block("display: flex; width: 10px", &BASIS, 0, &mut buf);
        let before = buf.clone();
        let a = apply_block("display: wobbly; width: red; flex: 1 2 3 4; aspect-ratio: 0/1; padding-left: -2px", &BASIS, 0, &mut buf);
        assert_eq!(buf, before);
        assert_eq!(a, Applied::default());
    }

    #[test]
    fn units() {
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        apply_block("font-size: 1rem; line-height: 20px; letter-spacing: 1px; height: 10vh", &BASIS, 0, &mut buf);
        assert_eq!((f32_at(&buf, K::FONT_SIZE), buf[K::FONT_SIZE_TYPE as usize]), (16.0, 0), "font sizes are CSS px");
        assert_eq!((f32_at(&buf, K::LINE_HEIGHT), buf[K::LINE_HEIGHT_TYPE as usize]), (20.0, 1), "line heights are CSS px");
        assert_eq!(f32_at(&buf, K::LETTER_SPACING), 2.0, "letter spacing is device px");
        assert_eq!(f32_at(&buf, K::HEIGHT_VALUE), 160.0);
    }

    #[test]
    fn background_color_visibility_and_per_side_border_longhands() {
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        let a = apply_block(
            "background-color: #13141a; visibility: collapse; border-top-width: 1px; border-top-style: solid; border-top-color: #7c74ff;",
            &BASIS,
            0xff00_0000,
            &mut buf,
        );
        assert!(a.rest.is_empty(), "expected all declarations handled in-buffer, got rest={:?}", a.rest);
        assert_eq!(u32::from_le_bytes(buf[K::BACKGROUND_COLOR as usize..][..4].try_into().unwrap()), 0xff13_141a);
        assert_eq!(buf[K::BACKGROUND_COLOR_STATE as usize], 1);
        assert_eq!(buf[K::VISIBILITY as usize], 2);
        assert_eq!(f32_at(&buf, K::BORDER_TOP_VALUE), 2.0);
        assert_eq!(buf[K::BORDER_TOP_STYLE as usize], 4);
        assert_eq!(u32::from_le_bytes(buf[K::BORDER_TOP_COLOR as usize..][..4].try_into().unwrap()), 0xff7c_74ff);
        assert!(a.state & StateKeys::BACKGROUND_COLOR.bits() != 0);
        assert!(a.state & StateKeys::VISIBILITY.bits() != 0);
        assert!(a.state & StateKeys::BORDER.bits() != 0);
        assert!(a.state & StateKeys::BORDER_STYLE.bits() != 0);
        assert!(a.state & StateKeys::BORDER_COLOR.bits() != 0);
    }

    #[test]
    fn position_keywords_and_lengths() {
        for (css, want) in [
            ("center", ((1, 50.0), (1, 50.0), 0.0)),
            ("top left", ((1, 0.0), (1, 0.0), 0.0)),
            ("left top", ((1, 0.0), (1, 0.0), 0.0)),
            ("top", ((1, 50.0), (1, 0.0), 0.0)),
            ("right", ((1, 100.0), (1, 50.0), 0.0)),
            ("bottom center", ((1, 50.0), (1, 100.0), 0.0)),
            ("center left", ((1, 0.0), (1, 50.0), 0.0)),
            ("center right", ((1, 100.0), (1, 50.0), 0.0)),
            ("center left 10px", ((1, 0.0), (1, 50.0), 20.0)),
            ("center center", ((1, 50.0), (1, 50.0), 0.0)),
            ("10px 20%", ((0, 20.0), (1, 20.0), 0.0)),
            ("25% 75% 10px", ((1, 25.0), (1, 75.0), 20.0)),
        ] {
            assert_eq!(position(css, &BASIS, true), Some(want), "{css}");
        }
        for css in ["", "left right", "bottom 10px", "a b c d", "1px 2px 3%"] {
            assert_eq!(position(css, &BASIS, true), None, "{css}");
        }
        assert_eq!(position("1px 2px 3px", &BASIS, false), None, "object-position has no z");
    }

    #[test]
    fn positions_and_text_values() {
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        let u8_at = |buf: &[u8], k: K| buf[k as usize];
        apply_block("transform-origin: top left; object-position: 10px bottom; text-indent: 2em hanging; word-spacing: 1rem; \
                     font-stretch: 75%; font-variant-numeric: tabular-nums slashed-zero", &BASIS, 0, &mut buf);
        assert_eq!((u8_at(&buf, K::TRANSFORM_ORIGIN_X_TYPE), f32_at(&buf, K::TRANSFORM_ORIGIN_X_VALUE)), (1, 0.0));
        assert_eq!((u8_at(&buf, K::TRANSFORM_ORIGIN_Y_TYPE), f32_at(&buf, K::TRANSFORM_ORIGIN_Y_VALUE)), (1, 0.0));
        assert_eq!((u8_at(&buf, K::OBJECT_POSITION_X_TYPE), f32_at(&buf, K::OBJECT_POSITION_X_VALUE)), (0, 20.0), "device px");
        assert_eq!((u8_at(&buf, K::OBJECT_POSITION_Y_TYPE), f32_at(&buf, K::OBJECT_POSITION_Y_VALUE)), (1, 100.0));
        assert_eq!((u8_at(&buf, K::TEXT_INDENT_TYPE), f32_at(&buf, K::TEXT_INDENT)), (0, 40.0));
        assert_eq!((u8_at(&buf, K::WORD_SPACING_TYPE), f32_at(&buf, K::WORD_SPACING)), (0, 32.0), "em and rem resolve");
        assert_eq!(u32::from_le_bytes(buf[K::FONT_STRETCH as usize..][..4].try_into().unwrap()), 7500);
        assert_eq!(u8_at(&buf, K::FONT_VARIANT_NUMERIC), 8 | 128);
        apply_block("object-position: right; transform-origin: 50% 10px 3px", &BASIS, 0, &mut buf);
        assert_eq!((f32_at(&buf, K::OBJECT_POSITION_X_VALUE), f32_at(&buf, K::OBJECT_POSITION_Y_VALUE)), (100.0, 50.0), "a missing axis is centred");
        assert_eq!((u8_at(&buf, K::TRANSFORM_ORIGIN_Y_TYPE), f32_at(&buf, K::TRANSFORM_ORIGIN_Y_VALUE)), (0, 20.0));
        let before = buf.clone();
        let a = apply_block("transform-origin: 1px 2px 3%; font-variant-numeric: tabular-nums bogus; font-stretch: -5%; word-spacing: red", &BASIS, 0, &mut buf);
        assert_eq!((buf == before, a.state), (true, 0));
        for css in ["ordinal ordinal", "lining-nums oldstyle-nums", "tabular-nums proportional-nums", "diagonal-fractions stacked-fractions"] {
            let a = apply_block(&format!("font-variant-numeric: {css}"), &BASIS, 0, &mut buf);
            assert_eq!((buf == before, a.state), (true, 0), "{css}");
        }
    }

    #[test]
    fn regression_current_color_bg_order_border_calc_and_font_keywords() {
        // 1. Invalid trailing color must not break currentColor.
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        apply_block(
            "color: #ff0000; color: not-a-color; background-color: currentColor; border-top-color: currentColor",
            &BASIS,
            0xff00_0000,
            &mut buf,
        );
        let u32_at = |b: &[u8], k: K| u32::from_le_bytes(b[k as usize..k as usize + 4].try_into().unwrap());
        assert_eq!(u32_at(&buf, K::FONT_COLOR), 0xffff_0000);
        assert_eq!(u32_at(&buf, K::BACKGROUND_COLOR), 0xffff_0000);
        assert_eq!(u32_at(&buf, K::BORDER_TOP_COLOR), 0xffff_0000);

        // 2. background shorthand followed by background-color keeps declaration order in rest.
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        let a = apply_block("background: #ff0000; background-color: #0000ff", &BASIS, 0xff00_0000, &mut buf);
        assert_eq!(u32_at(&buf, K::BACKGROUND_COLOR), 0xff00_00ff);
        assert_eq!(
            a.rest,
            vec![
                ("background".to_string(), "#ff0000".to_string()),
                ("background-color".to_string(), "#0000ff".to_string()),
            ]
        );

        // 3. border-top-width with calc() and border-top: none zero width.
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        apply_block("border-top-width: calc(2px + 3px); border-top-style: solid", &BASIS, 0, &mut buf);
        assert_eq!(f32_at(&buf, K::BORDER_TOP_VALUE), 10.0); // BASIS.scale = 2.0
        apply_block("border-top: none", &BASIS, 0, &mut buf);
        assert_eq!(f32_at(&buf, K::BORDER_TOP_VALUE), 0.0);
        assert_eq!(buf[K::BORDER_TOP_STYLE as usize], 0);

        // 4. font-size keywords write CSS px or percentage.
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        apply_block("font-size: xx-large", &BASIS, 0, &mut buf);
        assert_eq!((f32_at(&buf, K::FONT_SIZE), buf[K::FONT_SIZE_TYPE as usize], buf[K::FONT_SIZE_STATE as usize]), (32.0, 0, 1));
        apply_block("font-size: larger", &BASIS, 0, &mut buf);
        assert_eq!((f32_at(&buf, K::FONT_SIZE), buf[K::FONT_SIZE_TYPE as usize]), (120.0, 1));

        // 5. apply_entries does not split on `;` or swallow subsequent declarations on unclosed `(` or `"`.
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        let a = apply_entries(
            [
                ("a-prop", "("),
                ("b-prop", "\""),
                ("c-prop", "x; background-color: #00ff00"),
                ("background-color", "#ff0000"),
                ("padding-top", "10px"),
            ],
            &BASIS,
            0xff00_0000,
            &mut buf,
        );
        assert_eq!(u32_at(&buf, K::BACKGROUND_COLOR), 0xffff_0000);
        assert_eq!(f32_at(&buf, K::PADDING_TOP_VALUE), 20.0);
        assert_eq!(a.rest.len(), 3);
    }
}
