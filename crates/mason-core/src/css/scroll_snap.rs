//! `scroll-snap-*`, `scroll-padding` and `scroll-margin`, written into the style buffer.

use super::background::parse_with;
use super::box_values::{encode_calc, sides, value_calc, BoxBasis, EncodedCalc, SidesKind};
use super::box_values::{LPA_AUTO, LPA_LENGTH, LPA_PERCENT};
use super::style_write::{put_f32, put_u8};
use super::style_write_keys::property;
use crate::style::StyleKeys as K;
use crate::style::{
    SCROLL_SNAP_BLOCK, SCROLL_SNAP_BOTH, SCROLL_SNAP_INLINE, SCROLL_SNAP_MANDATORY, SCROLL_SNAP_X,
    SCROLL_SNAP_Y,
};
use cssparser::{ParseError, Parser};

type PResult<'i, T> = Result<T, ParseError<'i, ()>>;

pub(crate) const STOP_ALWAYS: u8 = 0x10;
const ALIGNS: [&str; 4] = ["none", "start", "center", "end"];
const PADDING: [K; 4] = [
    K::SCROLL_PADDING_TOP,
    K::SCROLL_PADDING_RIGHT,
    K::SCROLL_PADDING_BOTTOM,
    K::SCROLL_PADDING_LEFT,
];
const MARGIN: [K; 4] = [
    K::SCROLL_MARGIN_TOP,
    K::SCROLL_MARGIN_RIGHT,
    K::SCROLL_MARGIN_BOTTOM,
    K::SCROLL_MARGIN_LEFT,
];

pub(super) fn property_of(name: &str) -> Option<u8> {
    Some(match name {
        "scroll-snap-type" => property::SCROLL_SNAP_TYPE,
        "scroll-snap-align" => property::SCROLL_SNAP_ALIGN,
        "scroll-snap-stop" => property::SCROLL_SNAP_STOP,
        "scroll-padding" => property::SCROLL_PADDING,
        "scroll-padding-top" => property::SCROLL_PADDING_TOP,
        "scroll-padding-right" => property::SCROLL_PADDING_RIGHT,
        "scroll-padding-bottom" => property::SCROLL_PADDING_BOTTOM,
        "scroll-padding-left" => property::SCROLL_PADDING_LEFT,
        "scroll-margin" => property::SCROLL_MARGIN,
        "scroll-margin-top" => property::SCROLL_MARGIN_TOP,
        "scroll-margin-right" => property::SCROLL_MARGIN_RIGHT,
        "scroll-margin-bottom" => property::SCROLL_MARGIN_BOTTOM,
        "scroll-margin-left" => property::SCROLL_MARGIN_LEFT,
        _ => return None,
    })
}

fn keyword<'i>(i: &mut Parser<'i, '_>, words: &[&str]) -> PResult<'i, usize> {
    let location = i.current_source_location();
    let ident = i.expect_ident()?;
    words
        .iter()
        .position(|w| ident.eq_ignore_ascii_case(w))
        .ok_or_else(|| location.new_custom_error(()))
}

fn snap_type<'i>(i: &mut Parser<'i, '_>) -> PResult<'i, u8> {
    const AXES: [(&str, i8); 6] = [
        ("none", 0),
        ("x", SCROLL_SNAP_X),
        ("y", SCROLL_SNAP_Y),
        ("both", SCROLL_SNAP_BOTH),
        ("block", SCROLL_SNAP_BLOCK),
        ("inline", SCROLL_SNAP_INLINE),
    ];
    let axis = AXES[keyword(i, &AXES.map(|a| a.0))?].1 as u8;
    if axis == 0 || i.is_exhausted() {
        return Ok(axis);
    }
    let mandatory = keyword(i, &["proximity", "mandatory"])? == 1;
    Ok(axis
        | if mandatory {
            SCROLL_SNAP_MANDATORY as u8
        } else {
            0
        })
}

/// Block, then inline.
fn snap_align<'i>(i: &mut Parser<'i, '_>) -> PResult<'i, u8> {
    let block = keyword(i, &ALIGNS)?;
    let inline = if i.is_exhausted() {
        block
    } else {
        keyword(i, &ALIGNS)?
    };
    Ok((block | inline << 2) as u8)
}

fn one_side(css: &str, auto: bool, basis: &BoxBasis) -> Option<EncodedCalc> {
    parse_with(css, |i| value_calc(i, auto)).map(|v| encode_calc(v, basis))
}

/// An empty value or a CSS-wide keyword resets.
pub fn apply(prop: u8, css: &str, basis: &BoxBasis, buf: &mut [u8]) -> bool {
    let css = css.trim();
    let reset = css.is_empty()
        || ["initial", "unset", "revert", "inherit"]
            .iter()
            .any(|k| css.eq_ignore_ascii_case(k));
    let at = K::SCROLL_SNAP_ALIGN as usize;
    match prop {
        property::SCROLL_SNAP_TYPE => {
            let css = if reset { "none" } else { css };
            let Some(v) = parse_with(css, snap_type) else {
                return false;
            };
            put_u8(buf, K::SCROLL_SNAP_TYPE, v);
        }
        property::SCROLL_SNAP_ALIGN => {
            let css = if reset { "none" } else { css };
            let Some(v) = parse_with(css, snap_align) else {
                return false;
            };
            put_u8(buf, K::SCROLL_SNAP_ALIGN, buf[at] & STOP_ALWAYS | v);
        }
        property::SCROLL_SNAP_STOP => {
            let css = if reset { "normal" } else { css };
            let Some(v) = parse_with(css, |i| keyword(i, &["normal", "always"])) else {
                return false;
            };
            let stop = if v == 1 { STOP_ALWAYS } else { 0 };
            put_u8(buf, K::SCROLL_SNAP_ALIGN, buf[at] & !STOP_ALWAYS | stop);
        }
        _ => return apply_sides(prop, if reset { "0" } else { css }, basis, buf),
    }
    true
}

fn apply_sides(prop: u8, css: &str, basis: &BoxBasis, buf: &mut [u8]) -> bool {
    let padding = prop < property::SCROLL_MARGIN;
    let (first, keys) = if padding {
        (property::SCROLL_PADDING, PADDING)
    } else {
        (property::SCROLL_MARGIN, MARGIN)
    };
    let values = if prop == first {
        sides(css, SidesKind::Margin, basis).map(|[l, r, t, b]| [t, r, b, l].map(Some))
    } else {
        one_side(css, padding, basis).map(|v| {
            let mut values = [None; 4];
            values[(prop - first - 1) as usize] = Some(v);
            values
        })
    };
    let Some(values) = values else {
        return false;
    };
    let valid = values.iter().flatten().all(|v| match v.0 {
        LPA_AUTO => padding,
        LPA_LENGTH => !padding || v.1 >= 0.0,
        LPA_PERCENT => padding && v.1 >= 0.0,
        _ => false,
    });
    if !valid {
        return false;
    }
    for (side, v) in values.iter().enumerate() {
        let Some((kind, v, _)) = *v else { continue };
        put_f32(buf, keys[side], v);
        if padding {
            let bits = buf[K::SCROLL_PADDING_PERCENT as usize] & !(1 << side);
            let percent = ((kind == LPA_PERCENT) as u8) << side;
            put_u8(buf, K::SCROLL_PADDING_PERCENT, bits | percent);
        }
    }
    true
}

fn float(buf: &[u8], at: K) -> f32 {
    let at = at as usize;
    f32::from_le_bytes([buf[at], buf[at + 1], buf[at + 2], buf[at + 3]])
}

/// Top, right, bottom, left, for a scrollport of `width` by `height`.
pub(crate) fn padding(buf: &[u8], width: f32, height: f32) -> [f32; 4] {
    let percent = buf[K::SCROLL_PADDING_PERCENT as usize];
    let mut out = PADDING.map(|k| float(buf, k));
    for (side, v) in out.iter_mut().enumerate() {
        if percent & 1 << side != 0 {
            *v *= if side % 2 == 0 { height } else { width };
        }
    }
    out
}

/// Top, right, bottom, left.
pub(crate) fn margin(buf: &[u8]) -> [f32; 4] {
    MARGIN.map(|k| float(buf, k))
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

    #[test]
    fn parses_types_and_alignments() {
        let mut buf = vec![0u8; crate::style::arena::STYLE_BUFFER_SIZE];
        let kind = K::SCROLL_SNAP_TYPE as usize;
        for (css, code) in [("x mandatory", 17), ("Y", 2), ("both proximity", 3), ("none", 0)] {
            assert!(apply(property::SCROLL_SNAP_TYPE, css, &BASIS, &mut buf));
            assert_eq!(buf[kind], code, "{css}");
        }
        for bad in ["mandatory", "none mandatory", "x y", "x mandatory x"] {
            assert!(!apply(property::SCROLL_SNAP_TYPE, bad, &BASIS, &mut buf));
        }
        let align = K::SCROLL_SNAP_ALIGN as usize;
        assert!(apply(property::SCROLL_SNAP_STOP, "always", &BASIS, &mut buf));
        assert!(apply(property::SCROLL_SNAP_ALIGN, "start end", &BASIS, &mut buf));
        assert_eq!(buf[align], 0x10 | 1 | 3 << 2);
        assert!(apply(property::SCROLL_SNAP_STOP, "", &BASIS, &mut buf));
        assert!(apply(property::SCROLL_SNAP_ALIGN, "center", &BASIS, &mut buf));
        assert_eq!(buf[align], 2 | 2 << 2);
    }

    #[test]
    fn parses_padding_and_margin() {
        let mut buf = vec![0u8; crate::style::arena::STYLE_BUFFER_SIZE];
        assert!(apply(property::SCROLL_PADDING, "10% auto 1em", &BASIS, &mut buf));
        assert!(apply(property::SCROLL_PADDING_LEFT, "3px", &BASIS, &mut buf));
        assert_eq!(padding(&buf, 100.0, 300.0), [30.0, 0.0, 20.0, 6.0]);
        assert!(apply(property::SCROLL_PADDING_TOP, "1px", &BASIS, &mut buf));
        assert_eq!(padding(&buf, 100.0, 300.0)[0], 2.0);
        assert!(apply(property::SCROLL_MARGIN, "1px -2px", &BASIS, &mut buf));
        assert_eq!(margin(&buf), [2.0, -4.0, 2.0, -4.0]);
        for (prop, bad) in [
            (property::SCROLL_PADDING, "-1px"),
            (property::SCROLL_MARGIN, "10%"),
            (property::SCROLL_MARGIN_TOP, "auto"),
        ] {
            assert!(!apply(prop, bad, &BASIS, &mut buf), "{bad}");
        }
    }
}
