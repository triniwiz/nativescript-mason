//! `perspective`, `perspective-origin`, `transform-style` and `backface-visibility`, written into
//! the style buffer.

use super::background::parse_with;
use super::box_values::{encode_calc, value_calc, BoxBasis, LPA_LENGTH};
use super::declarations::position;
use super::style_write::{put_f32, put_u8};
use super::style_write_keys::property;
use crate::style::{StyleKeys as K, SPACE_HIDDEN_BACK, SPACE_ORIGIN, SPACE_PRESERVE};

pub(super) fn property_of(name: &str) -> Option<u8> {
    Some(match name.strip_prefix("-webkit-").unwrap_or(name) {
        "perspective" => property::PERSPECTIVE,
        "perspective-origin" => property::PERSPECTIVE_ORIGIN,
        "transform-style" => property::TRANSFORM_STYLE,
        "backface-visibility" => property::BACKFACE_VISIBILITY,
        _ => return None,
    })
}

/// An empty value or a CSS-wide keyword resets.
pub fn apply(prop: u8, css: &str, basis: &BoxBasis, buf: &mut [u8]) -> bool {
    let css = css.trim().to_ascii_lowercase();
    let css = match css.as_str() {
        "" | "initial" | "unset" | "revert" | "inherit" => None,
        css => Some(css),
    };
    let (off, on, bit) = match prop {
        property::PERSPECTIVE => {
            let distance = match css {
                None | Some("none") => 0.0,
                Some(css) => match parse_with(css, |i| value_calc(i, false)).map(|v| encode_calc(v, basis)) {
                    // Closer than a pixel counts as one.
                    Some((LPA_LENGTH, v, _)) if v >= 0.0 => v.max(basis.scale),
                    _ => return false,
                },
            };
            put_f32(buf, K::PERSPECTIVE, distance);
            return true;
        }
        property::PERSPECTIVE_ORIGIN => {
            let value = match css {
                None => None,
                Some(css) => match position(css, basis, false) {
                    None => return false,
                    value => value,
                },
            };
            set(buf, SPACE_ORIGIN, value.is_some());
            let ((xt, x), (yt, y), _) = value.unwrap_or_default();
            put_u8(buf, K::PERSPECTIVE_ORIGIN_X_TYPE, xt);
            put_u8(buf, K::PERSPECTIVE_ORIGIN_Y_TYPE, yt);
            put_f32(buf, K::PERSPECTIVE_ORIGIN_X_VALUE, x);
            put_f32(buf, K::PERSPECTIVE_ORIGIN_Y_VALUE, y);
            return true;
        }
        property::TRANSFORM_STYLE => ("flat", "preserve-3d", SPACE_PRESERVE),
        property::BACKFACE_VISIBILITY => ("visible", "hidden", SPACE_HIDDEN_BACK),
        _ => return false,
    };
    let css = css.unwrap_or(off);
    if css != off && css != on {
        return false;
    }
    set(buf, bit, css == on);
    true
}

fn set(buf: &mut [u8], bit: i8, on: bool) {
    let bits = &mut buf[K::SPACE_3D as usize];
    *bits = *bits & !(bit as u8) | if on { bit as u8 } else { 0 };
}

#[cfg(test)]
mod tests {
    use super::super::filter::LengthBasis;
    use super::*;
    use crate::style::arena::STYLE_BUFFER_SIZE;

    #[test]
    fn values_reach_the_buffer_and_bad_ones_do_not() {
        let basis = BoxBasis {
            lengths: LengthBasis {
                em: 20.0,
                rem: 16.0,
                viewport: (400.0, 800.0),
            },
            scale: 2.0,
        };
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        let f = |buf: &[u8], k: K| f32::from_le_bytes(buf[k as usize..k as usize + 4].try_into().unwrap());
        for (css, ok, distance) in [
            ("800px", true, 1600.0),
            ("10em", true, 400.0),
            ("0", true, 2.0),
            ("-5px", false, 2.0),
            ("50%", false, 2.0),
            ("none", true, 0.0),
        ] {
            assert_eq!(apply(property::PERSPECTIVE, css, &basis, &mut buf), ok, "{css}");
            assert_eq!(f(&buf, K::PERSPECTIVE), distance, "{css}");
        }
        assert!(apply(property::TRANSFORM_STYLE, "preserve-3d", &basis, &mut buf));
        assert!(apply(property::BACKFACE_VISIBILITY, "Hidden", &basis, &mut buf));
        assert!(!apply(property::BACKFACE_VISIBILITY, "none", &basis, &mut buf));
        assert!(apply(property::PERSPECTIVE_ORIGIN, "right 10px", &basis, &mut buf));
        assert_eq!(buf[K::SPACE_3D as usize], 7);
        assert_eq!(buf[K::PERSPECTIVE_ORIGIN_X_TYPE as usize], 1);
        assert_eq!(f(&buf, K::PERSPECTIVE_ORIGIN_X_VALUE), 100.0);
        assert_eq!(f(&buf, K::PERSPECTIVE_ORIGIN_Y_VALUE), 20.0);
        assert!(apply(property::TRANSFORM_STYLE, "", &basis, &mut buf));
        assert!(apply(property::PERSPECTIVE_ORIGIN, "initial", &basis, &mut buf));
        assert_eq!(buf[K::SPACE_3D as usize], SPACE_HIDDEN_BACK as u8);
    }
}
