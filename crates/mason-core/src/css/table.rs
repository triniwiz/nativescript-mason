//! `border-collapse`, `border-spacing`, `caption-side` and `table-layout`, written into the style buffer.

use super::background::parse_with;
use super::box_values::{encode_calc, value_calc, BoxBasis, LPA_LENGTH};
use super::style_write::put_f32;
use super::style_write_keys::property;
use crate::style::{StyleKeys as K, TABLE_CAPTION_BOTTOM, TABLE_COLLAPSE, TABLE_FIXED};

pub(super) fn property_of(name: &str) -> Option<u8> {
    Some(match name {
        "border-collapse" => property::BORDER_COLLAPSE,
        "border-spacing" => property::BORDER_SPACING,
        "caption-side" => property::CAPTION_SIDE,
        "table-layout" => property::TABLE_LAYOUT,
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
        property::BORDER_SPACING => {
            let Some([x, y]) = spacing(css.unwrap_or("0"), basis) else {
                return false;
            };
            put_f32(buf, K::BORDER_SPACING_X, x);
            put_f32(buf, K::BORDER_SPACING_Y, y);
            return true;
        }
        property::BORDER_COLLAPSE => ("separate", "collapse", TABLE_COLLAPSE),
        property::CAPTION_SIDE => ("top", "bottom", TABLE_CAPTION_BOTTOM),
        property::TABLE_LAYOUT => ("auto", "fixed", TABLE_FIXED),
        _ => return false,
    };
    let css = css.unwrap_or(off);
    if css != off && css != on {
        return false;
    }
    let flags = &mut buf[K::TABLE_FLAGS as usize];
    *flags = *flags & !(bit as u8) | if css == on { bit as u8 } else { 0 };
    true
}

/// Between columns, then rows.
fn spacing(css: &str, basis: &BoxBasis) -> Option<[f32; 2]> {
    let (x, y) = parse_with(css, |i| {
        let x = value_calc(i, false)?;
        let y = if i.is_exhausted() {
            None
        } else {
            Some(value_calc(i, false)?)
        };
        Ok((x, y))
    })?;
    let length = |v| match encode_calc(v, basis) {
        (LPA_LENGTH, v, _) if v >= 0.0 => Some(v),
        _ => None,
    };
    let x = length(x)?;
    Some([x, y.map_or(Some(x), length)?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::filter::LengthBasis;

    #[test]
    fn writes_flags_and_spacing() {
        let basis = BoxBasis {
            lengths: LengthBasis {
                em: 10.0,
                rem: 16.0,
                viewport: (400.0, 800.0),
            },
            scale: 2.0,
        };
        let mut buf = vec![0u8; crate::style::arena::STYLE_BUFFER_SIZE];
        let mut set = |prop, css: &str| {
            let done = apply(prop, css, &basis, &mut buf);
            let at = K::BORDER_SPACING_X as usize;
            let float = |at| f32::from_le_bytes([buf[at], buf[at + 1], buf[at + 2], buf[at + 3]]);
            let spacing = [float(at), float(at + 4)];
            (done, buf[K::TABLE_FLAGS as usize], spacing)
        };
        assert_eq!(set(property::BORDER_COLLAPSE, "Collapse"), (true, 1, [0.0; 2]));
        assert_eq!(set(property::CAPTION_SIDE, "bottom"), (true, 3, [0.0; 2]));
        assert_eq!(set(property::TABLE_LAYOUT, "none"), (false, 3, [0.0; 2]));
        assert_eq!(set(property::BORDER_COLLAPSE, ""), (true, 2, [0.0; 2]));
        assert_eq!(set(property::BORDER_SPACING, "3px 1em"), (true, 2, [6.0, 20.0]));
        assert_eq!(set(property::BORDER_SPACING, "-1px"), (false, 2, [6.0, 20.0]));
        assert_eq!(set(property::BORDER_SPACING, "10%"), (false, 2, [6.0, 20.0]));
        assert_eq!(set(property::BORDER_SPACING, "calc(1px + 1px)"), (true, 2, [4.0, 4.0]));
    }
}
