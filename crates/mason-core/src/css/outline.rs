//! `outline` and its longhands, written into the style buffer.

use super::background::parse_with;
use super::box_values::{encode, style_of, value, width_of, BoxBasis, Value};
use super::decoration::{color, UNSET_COLOR};
use super::length::LenUnit;
use super::style_write::{put_f32, put_u32, put_u8};
use super::style_write_keys::property;
use crate::style::{StyleKeys as K, OUTLINE_STYLE_AUTO, OUTLINE_STYLE_NONE};
use cssparser::{ParseError, Parser};

type PResult<'i, T> = Result<T, ParseError<'i, ()>>;

const AUTO: u8 = OUTLINE_STYLE_AUTO as u8;
const NONE: u8 = OUTLINE_STYLE_NONE as u8;
const MEDIUM: f32 = 3.0;

/// The border codes, with `auto` in the place of `hidden`, which outlines don't take.
fn style<'i>(i: &mut Parser<'i, '_>) -> PResult<'i, u8> {
    if i.try_parse(|i| i.expect_ident_matching("auto")).is_ok() {
        return Ok(AUTO);
    }
    let location = i.current_source_location();
    match style_of(i)? {
        AUTO => Err(location.new_custom_error(())),
        0 => Ok(NONE),
        s => Ok(s),
    }
}

fn offset<'i>(i: &mut Parser<'i, '_>, basis: &BoxBasis) -> PResult<'i, f32> {
    let location = i.current_source_location();
    match value(i, false)? {
        v @ Value::Len(l) if l.unit != LenUnit::Percent => Ok(encode(v, basis).1),
        _ => Err(location.new_custom_error(())),
    }
}

/// Width (platform pixels), style and color; omitted parts are their initial values.
pub fn shorthand(css: &str, basis: &BoxBasis) -> Option<(f32, u8, u32)> {
    parse_with(css.trim(), |i| {
        let (mut w, mut s, mut c) = (None, None, None);
        while !i.is_exhausted() {
            if w.is_none() {
                w = i.try_parse(|i| width_of(i, basis)).ok();
                if w.is_some() {
                    continue;
                }
            }
            if s.is_none() {
                s = i.try_parse(style).ok();
                if s.is_some() {
                    continue;
                }
            }
            if c.is_none() {
                c = i.try_parse(color).ok();
                if c.is_some() {
                    continue;
                }
            }
            return Err(i.new_custom_error(()));
        }
        Ok((
            w.unwrap_or(MEDIUM * basis.scale),
            s.unwrap_or(NONE),
            c.unwrap_or(UNSET_COLOR),
        ))
    })
}

/// `outline` and its longhands. An empty value or a CSS-wide keyword resets.
pub fn apply(prop: u8, css: &str, basis: &BoxBasis, buf: &mut [u8]) -> bool {
    let css = css.trim();
    let reset = css.is_empty()
        || ["initial", "unset", "revert", "inherit"]
            .iter()
            .any(|k| css.eq_ignore_ascii_case(k));
    let css = match (reset, prop) {
        (false, _) => css,
        (_, property::OUTLINE_WIDTH) => "medium",
        (_, property::OUTLINE_COLOR) => "currentcolor",
        (_, property::OUTLINE_OFFSET) => "0",
        _ => "none",
    };
    match prop {
        property::OUTLINE => {
            let Some((width, style, color)) = shorthand(css, basis) else {
                return false;
            };
            put_f32(buf, K::OUTLINE_WIDTH, width);
            put_u8(buf, K::OUTLINE_STYLE, if reset { 0 } else { style });
            put_u32(buf, K::OUTLINE_COLOR, color);
        }
        property::OUTLINE_WIDTH => {
            let Some(w) = parse_with(css, |i| width_of(i, basis)) else {
                return false;
            };
            put_f32(buf, K::OUTLINE_WIDTH, w);
        }
        property::OUTLINE_STYLE => {
            let Some(s) = parse_with(css, style) else {
                return false;
            };
            put_u8(buf, K::OUTLINE_STYLE, if reset { 0 } else { s });
            let at = K::OUTLINE_WIDTH as usize;
            // still at its default, which is medium at a scale the buffer didn't know
            if f32::from_le_bytes([buf[at], buf[at + 1], buf[at + 2], buf[at + 3]]) < 0.0 {
                put_f32(buf, K::OUTLINE_WIDTH, MEDIUM * basis.scale);
            }
        }
        property::OUTLINE_COLOR => {
            let Some(c) = parse_with(css, color) else {
                return false;
            };
            put_u32(buf, K::OUTLINE_COLOR, c);
        }
        property::OUTLINE_OFFSET => {
            let Some(o) = parse_with(css, |i| offset(i, basis)) else {
                return false;
            };
            put_f32(buf, K::OUTLINE_OFFSET, o);
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::filter::LengthBasis;

    const BASIS: BoxBasis = BoxBasis {
        lengths: LengthBasis {
            em: 10.0,
            rem: 16.0,
            viewport: (400.0, 800.0),
        },
        scale: 2.0,
    };

    fn read(buf: &[u8]) -> (f32, u8, u32, f32) {
        let word = |k: K| <[u8; 4]>::try_from(&buf[k as usize..][..4]).unwrap();
        (
            f32::from_le_bytes(word(K::OUTLINE_WIDTH)),
            buf[K::OUTLINE_STYLE as usize],
            u32::from_le_bytes(word(K::OUTLINE_COLOR)),
            f32::from_le_bytes(word(K::OUTLINE_OFFSET)),
        )
    }

    #[test]
    fn shorthand_and_longhands() {
        let mut buf = vec![0u8; crate::style::arena::STYLE_BUFFER_SIZE];
        put_f32(&mut buf, K::OUTLINE_WIDTH, -1.0);
        assert!(apply(property::OUTLINE_STYLE, "solid", &BASIS, &mut buf));
        assert_eq!(read(&buf).0, 6.0, "a style alone draws the medium width");
        assert!(apply(property::OUTLINE, "red dashed 1em", &BASIS, &mut buf));
        assert!(apply(property::OUTLINE_OFFSET, "-2px", &BASIS, &mut buf));
        assert_eq!(read(&buf), (20.0, 3, 0xffff0000, -4.0));
        assert!(apply(property::OUTLINE, "auto", &BASIS, &mut buf));
        assert_eq!(
            read(&buf),
            (6.0, AUTO, UNSET_COLOR, -4.0),
            "the shorthand leaves the offset"
        );
        let before = buf.clone();
        for bad in ["hidden", "2px 3px", "10%", "-1px solid", "solid bogus"] {
            assert!(!apply(property::OUTLINE, bad, &BASIS, &mut buf), "{bad}");
        }
        assert!(!apply(property::OUTLINE_OFFSET, "10%", &BASIS, &mut buf));
        assert_eq!(buf, before);
        assert!(apply(property::OUTLINE, "none", &BASIS, &mut buf));
        assert_eq!(read(&buf).1, NONE);
        assert!(apply(property::OUTLINE_STYLE, "", &BASIS, &mut buf));
        assert_eq!(read(&buf).1, 0);
    }
}
