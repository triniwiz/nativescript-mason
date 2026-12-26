//! `text-decoration` and its longhands, written into the style buffer with their state bytes.

use super::background::parse_with;
use super::box_values::BoxBasis;
use super::color::{parse_color, CssColor};
use super::length::{len_from_dimension, Len, LenUnit};
use super::style_write::{put_f32, put_u32, put_u8};
use super::style_write_keys::property;
use crate::style::StyleKeys as K;
use cssparser::{ParseError, Parser, Token};

type PResult<'i, T> = Result<T, ParseError<'i, ()>>;

/// The color a decoration stores for `currentColor`: it then follows the text color.
pub const UNSET_COLOR: u32 = 0xdead_beef;

pub const UNDERLINE: u8 = 1;
pub const OVERLINE: u8 = 2;
pub const LINE_THROUGH: u8 = 4;
pub const SPELLING_ERROR: u8 = 8;
pub const GRAMMAR_ERROR: u8 = 16;

/// The buffer's decoration style codes.
const STYLES: [&str; 5] = ["solid", "double", "dotted", "dashed", "wavy"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decoration {
    pub line: u8,
    pub style: u8,
    pub color: u32,
    /// Platform pixels; 0 is auto.
    pub thickness: f32,
}

fn line_bit(ident: &str) -> Option<u8> {
    cssparser::match_ignore_ascii_case! { ident,
        "underline" => Some(UNDERLINE),
        "overline" => Some(OVERLINE),
        "line-through" => Some(LINE_THROUGH),
        _ => None,
    }
}

fn solo_line(ident: &str) -> Option<u8> {
    cssparser::match_ignore_ascii_case! { ident,
        "spelling-error" => Some(SPELLING_ERROR),
        "grammar-error" => Some(GRAMMAR_ERROR),
        _ => None,
    }
}

fn style_code(ident: &str) -> Option<u8> {
    STYLES.iter().position(|s| ident.eq_ignore_ascii_case(s)).map(|p| p as u8)
}

pub(super) fn color<'i>(i: &mut Parser<'i, '_>) -> PResult<'i, u32> {
    Ok(match parse_color(i)? {
        CssColor::Argb(argb) => argb,
        CssColor::CurrentColor => UNSET_COLOR,
    })
}

/// `auto` / `from-font` (0), a length, or a percentage of the font size.
fn thickness<'i>(i: &mut Parser<'i, '_>, basis: &BoxBasis) -> PResult<'i, f32> {
    let location = i.current_source_location();
    let len = match *i.next()? {
        Token::Ident(ref id) if id.eq_ignore_ascii_case("auto") || id.eq_ignore_ascii_case("from-font") => return Ok(0.0),
        Token::Dimension { value, ref unit, .. } => len_from_dimension(value, unit),
        Token::Percentage { unit_value, .. } => Some(Len::percent(unit_value)),
        Token::Number { value, .. } => Some(Len::px(value)),
        _ => None,
    }
    .ok_or_else(|| location.new_custom_error(()))?;
    let px = match len.unit {
        LenUnit::Percent => len.value * basis.lengths.em,
        LenUnit::Dppx => return Ok(len.value.max(0.0)),
        _ => basis.lengths.px(len),
    };
    Ok(px.max(0.0) * basis.scale)
}

/// `none | [underline || overline || line-through] | spelling-error | grammar-error`.
fn line<'i>(i: &mut Parser<'i, '_>) -> PResult<'i, u8> {
    if i.try_parse(|i| i.expect_ident_matching("none")).is_ok() {
        return Ok(0);
    }
    if let Ok(solo) = i.try_parse(|i| {
        let location = i.current_source_location();
        let id = i.expect_ident()?.clone();
        solo_line(&id).ok_or_else(|| location.new_custom_error::<(), ()>(()))
    }) {
        return Ok(solo);
    }
    let mut mask = 0u8;
    while let Ok(bit) = i.try_parse(|i| {
        let location = i.current_source_location();
        let id = i.expect_ident()?.clone();
        line_bit(&id).filter(|b| mask & b == 0).ok_or_else(|| location.new_custom_error::<(), ()>(()))
    }) {
        mask |= bit;
    }
    if mask == 0 {
        return Err(i.new_custom_error(()));
    }
    Ok(mask)
}

/// The shorthand: each part at most once, any order; omitted parts reset.
pub fn shorthand(css: &str, basis: &BoxBasis) -> Option<Decoration> {
    parse_with(css.trim(), |i| {
        let mut d = Decoration { line: 0, style: 0, color: UNSET_COLOR, thickness: 0.0 };
        let (mut has_line, mut has_style, mut has_color, mut has_thickness) = (false, false, false, false);
        while !i.is_exhausted() {
            if !has_line {
                if let Ok(l) = i.try_parse(line) {
                    d.line = l;
                    has_line = true;
                    continue;
                }
            }
            if !has_style {
                if let Ok(s) = i.try_parse(|i| {
                    let location = i.current_source_location();
                    let id = i.expect_ident()?.clone();
                    style_code(&id).ok_or_else(|| location.new_custom_error::<(), ()>(()))
                }) {
                    d.style = s;
                    has_style = true;
                    continue;
                }
            }
            if !has_thickness {
                if let Ok(t) = i.try_parse(|i| thickness(i, basis)) {
                    d.thickness = t;
                    has_thickness = true;
                    continue;
                }
            }
            if !has_color {
                if let Ok(c) = i.try_parse(color) {
                    d.color = c;
                    has_color = true;
                    continue;
                }
            }
            return Err(i.new_custom_error(()));
        }
        Ok(d)
    })
}

pub(super) fn apply(prop: u8, css: &str, basis: &BoxBasis, buf: &mut [u8]) -> bool {
    let set_line = |buf: &mut [u8], v: u8| {
        put_u8(buf, K::DECORATION_LINE, v);
        put_u8(buf, K::DECORATION_LINE_STATE, 1);
    };
    let set_style = |buf: &mut [u8], v: u8| {
        put_u8(buf, K::DECORATION_STYLE, v);
        put_u8(buf, K::DECORATION_STYLE_STATE, 1);
    };
    let set_color = |buf: &mut [u8], v: u32| {
        put_u32(buf, K::DECORATION_COLOR, v);
        put_u8(buf, K::DECORATION_COLOR_STATE, 1);
    };
    let set_thickness = |buf: &mut [u8], v: f32| {
        put_f32(buf, K::DECORATION_THICKNESS, v);
        put_u8(buf, K::DECORATION_THICKNESS_STATE, 1);
    };
    let css = css.trim();
    match prop {
        property::TEXT_DECORATION => {
            let d = if css.is_empty() {
                Decoration { line: 0, style: 0, color: UNSET_COLOR, thickness: 0.0 }
            } else {
                let Some(d) = shorthand(css, basis) else { return false };
                d
            };
            set_line(buf, d.line);
            set_style(buf, d.style);
            set_color(buf, d.color);
            set_thickness(buf, d.thickness);
        }
        property::TEXT_DECORATION_LINE => {
            let Some(l) = parse_with(css, line) else { return false };
            set_line(buf, l);
        }
        property::TEXT_DECORATION_STYLE => {
            let Some(s) = style_code(css) else { return false };
            set_style(buf, s);
        }
        property::TEXT_DECORATION_COLOR => {
            let Some(c) = parse_with(css, color) else { return false };
            set_color(buf, c);
        }
        property::TEXT_DECORATION_THICKNESS => {
            let Some(t) = parse_with(css, |i| thickness(i, basis)) else { return false };
            set_thickness(buf, t);
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::filter::LengthBasis;

    const BASIS: BoxBasis = BoxBasis { lengths: LengthBasis { em: 10.0, rem: 16.0, viewport: (400.0, 800.0) }, scale: 2.0 };

    #[test]
    fn shorthand_parts_in_any_order() {
        let d = shorthand("underline line-through wavy red 2px", &BASIS).unwrap();
        assert_eq!(d, Decoration { line: UNDERLINE | LINE_THROUGH, style: 4, color: 0xffff0000, thickness: 4.0 });
        let d = shorthand("dotted overline", &BASIS).unwrap();
        assert_eq!((d.line, d.style, d.color, d.thickness), (OVERLINE, 2, UNSET_COLOR, 0.0), "omitted parts reset");
        assert_eq!(shorthand("spelling-error", &BASIS).unwrap().line, SPELLING_ERROR);
        assert_eq!(shorthand("underline currentColor", &BASIS).unwrap().color, UNSET_COLOR);
        assert_eq!(shorthand("underline 10%", &BASIS).unwrap().thickness, 2.0, "a percentage is of the font size");
        assert_eq!(shorthand("underline from-font", &BASIS).unwrap().thickness, 0.0);
        assert_eq!(shorthand("none", &BASIS).unwrap().line, 0);
        for bad in ["underline bogus", "red blue", "wavy dotted", "underline underline", "spelling-error underline"] {
            assert!(shorthand(bad, &BASIS).is_none(), "{bad}");
        }
    }

    fn at(buf: &[u8], k: K) -> u8 {
        buf[k as usize]
    }

    #[test]
    fn writes_values_and_states() {
        let mut buf = vec![0u8; crate::style::arena::STYLE_BUFFER_SIZE];
        assert!(apply(property::TEXT_DECORATION_LINE, "overline underline", &BASIS, &mut buf));
        assert_eq!((at(&buf, K::DECORATION_LINE), at(&buf, K::DECORATION_LINE_STATE)), (OVERLINE | UNDERLINE, 1));
        assert_eq!(at(&buf, K::DECORATION_STYLE_STATE), 0, "a longhand writes only itself");
        assert!(apply(property::TEXT_DECORATION_STYLE, "Dashed", &BASIS, &mut buf));
        assert_eq!(at(&buf, K::DECORATION_STYLE), 3);
        assert!(apply(property::TEXT_DECORATION_COLOR, "currentcolor", &BASIS, &mut buf));
        assert_eq!(u32::from_le_bytes(buf[K::DECORATION_COLOR as usize..][..4].try_into().unwrap()), UNSET_COLOR);
        assert!(apply(property::TEXT_DECORATION_THICKNESS, "1.5em", &BASIS, &mut buf));
        assert_eq!(f32::from_le_bytes(buf[K::DECORATION_THICKNESS as usize..][..4].try_into().unwrap()), 30.0);
        let before = buf.clone();
        assert!(!apply(property::TEXT_DECORATION_STYLE, "squiggly", &BASIS, &mut buf));
        assert!(!apply(property::TEXT_DECORATION_LINE, "underline none", &BASIS, &mut buf));
        assert_eq!(buf, before);
        assert!(apply(property::TEXT_DECORATION, "", &BASIS, &mut buf));
        assert_eq!(at(&buf, K::DECORATION_LINE), 0);
    }
}
