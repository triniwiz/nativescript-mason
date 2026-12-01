use super::background::parse_with;
use super::color::{parse_color, CssColor};
use super::filter::LengthBasis;
use super::length::{len_from_dimension, Len};
use super::shadow_keys::{flag, header, shadow};
use cssparser::{ParseError, Parser, Token};

type PResult<'i, T> = Result<T, ParseError<'i, ()>>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub inset: bool,
    pub x: Len,
    pub y: Len,
    pub blur: Len,
    pub spread: Len,
    /// `None` is `currentColor`.
    pub color: Option<CssColor>,
}

/// A length; a bare number is px, as elsewhere in Mason.
fn length<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, Len> {
    let location = input.current_source_location();
    match *input.next()? {
        Token::Dimension { value, ref unit, .. } => len_from_dimension(value, unit),
        Token::Number { value, .. } => Some(Len::px(value)),
        _ => None,
    }
    .ok_or_else(|| location.new_custom_error(()))
}

/// One shadow: `inset? && <length>{2,4} && <color>?`; text shadows take no inset or spread.
fn parse_shadow<'i>(input: &mut Parser<'i, '_>, text: bool) -> PResult<'i, Shadow> {
    let mut inset = false;
    let mut color = None;
    let mut lengths: Option<[Len; 4]> = None;
    while !input.is_exhausted() {
        if !text && !inset && input.try_parse(|i| i.expect_ident_matching("inset")).is_ok() {
            inset = true;
            continue;
        }
        if lengths.is_none() {
            if let Ok(x) = input.try_parse(length) {
                let y = length(input)?;
                let mut l = [x, y, Len::ZERO, Len::ZERO];
                if let Ok(blur) = input.try_parse(length) {
                    if blur.value < 0.0 {
                        return Err(input.new_custom_error(()));
                    }
                    l[2] = blur;
                    if !text {
                        if let Ok(spread) = input.try_parse(length) {
                            l[3] = spread;
                        }
                    }
                }
                lengths = Some(l);
                continue;
            }
        }
        if color.is_none() {
            if let Ok(c) = input.try_parse(parse_color) {
                color = Some(c);
                continue;
            }
        }
        return Err(input.new_custom_error(()));
    }
    let [x, y, blur, spread] = lengths.ok_or_else(|| input.new_custom_error(()))?;
    Ok(Shadow { inset, x, y, blur, spread, color: color.filter(|c| *c != CssColor::CurrentColor) })
}

/// `box-shadow` (or with `text`, `text-shadow`): `none` is empty, `None` when invalid.
pub fn parse_shadows(css: &str, text: bool) -> Option<Vec<Shadow>> {
    let t = css.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("none") || t.eq_ignore_ascii_case("initial") {
        return Some(Vec::new());
    }
    parse_with(t, |i| i.parse_comma_separated(|i| parse_shadow(i, text)))
}

pub fn encode_shadows(shadows: &[Shadow]) -> Vec<u8> {
    let mut b = vec![0u8; header::STRIDE + shadows.len() * shadow::STRIDE];
    b[header::COUNT..header::COUNT + 4].copy_from_slice(&(shadows.len() as u32).to_le_bytes());
    for (i, s) in shadows.iter().enumerate() {
        let r = &mut b[header::STRIDE + i * shadow::STRIDE..header::STRIDE + (i + 1) * shadow::STRIDE];
        let mut put = |unit_at: usize, value_at: usize, l: Len| {
            r[unit_at] = l.unit as u8;
            r[value_at..value_at + 4].copy_from_slice(&l.value.to_le_bytes());
        };
        put(shadow::X_UNIT, shadow::X, s.x);
        put(shadow::Y_UNIT, shadow::Y, s.y);
        put(shadow::BLUR_UNIT, shadow::BLUR, s.blur);
        put(shadow::SPREAD_UNIT, shadow::SPREAD, s.spread);
        let mut flags = 0;
        if s.inset {
            flags |= flag::INSET;
        }
        match s.color {
            Some(c) => r[shadow::ARGB..shadow::ARGB + 4].copy_from_slice(&c.argb().to_le_bytes()),
            None => flags |= flag::CURRENT_COLOR,
        }
        r[shadow::FLAGS] = flags;
    }
    b
}

/// The shadow buffer; `None` when the value is invalid (an empty list is `none`).
pub fn shadow_buffer(css: &str, text: bool) -> Option<Vec<u8>> {
    parse_shadows(css, text).map(|s| encode_shadows(&s))
}

/// A shadow with its lengths resolved, in the platform's px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResolvedShadow {
    pub inset: bool,
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub argb: u32,
}

pub fn resolve_shadows(shadows: &[Shadow], basis: &LengthBasis, current_argb: u32) -> Vec<ResolvedShadow> {
    shadows
        .iter()
        .map(|s| ResolvedShadow {
            inset: s.inset,
            x: basis.px(s.x),
            y: basis.px(s.y),
            blur: basis.px(s.blur),
            spread: basis.px(s.spread),
            argb: s.color.map_or(current_argb, |c| c.argb()),
        })
        .collect()
}

/// Resolved shadows as little-endian f32s, six per shadow: inset (0 or 1), x, y, blur, spread, ARGB bits.
pub fn resolved_to_bytes(shadows: &[ResolvedShadow]) -> Vec<u8> {
    shadows
        .iter()
        .flat_map(|s| [if s.inset { 1.0 } else { 0.0 }, s.x, s.y, s.blur, s.spread, f32::from_bits(s.argb)])
        .flat_map(|v: f32| v.to_le_bytes())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::buffer_keys::unit;
    use super::super::length::LenUnit;
    use super::*;

    fn box_(css: &str) -> Vec<Shadow> {
        parse_shadows(css, false).unwrap()
    }

    #[test]
    fn box_shadows() {
        assert_eq!(box_("none"), vec![]);
        let s = box_("inset 2px 3px 4px 5px red, 0 0 1em blue");
        assert_eq!(s.len(), 2);
        assert!(s[0].inset);
        assert_eq!((s[0].x, s[0].y, s[0].blur, s[0].spread), (Len::px(2.0), Len::px(3.0), Len::px(4.0), Len::px(5.0)));
        assert_eq!(s[0].color.unwrap().argb(), 0xffff0000);
        assert_eq!(s[1].blur, Len { unit: LenUnit::Em, value: 1.0 });
        assert_eq!(box_("red 1px 1px inset"), box_("inset 1px 1px red"));
        assert_eq!(box_("1px 1px").first().unwrap().color, None, "the colour defaults to currentColor");
        assert_eq!(box_("1px 1px currentColor"), box_("1px 1px"));
        assert_eq!(box_("1px 1px rgb(0 0 0 / 50%)")[0].color.unwrap().argb(), 0x80000000);
    }

    #[test]
    fn text_shadows_take_no_inset_or_spread() {
        assert_eq!(parse_shadows("1px 2px 3px red", true).unwrap()[0].blur, Len::px(3.0));
        assert!(parse_shadows("inset 1px 2px", true).is_none());
        assert!(parse_shadows("1px 2px 3px 4px", true).is_none());
    }

    #[test]
    fn invalid() {
        assert_eq!(box_("6 10 4 6 red")[0].spread, Len::px(6.0), "bare numbers are px");
        for css in ["1px", "1px 1px -2px", "1px 1px red blue", "1px red 1px", "1px 1px, ", "bogus 1px 1px", "inset inset 1px 1px"] {
            assert_eq!(parse_shadows(css, false), None, "{css}");
        }
    }

    #[test]
    fn resolved() {
        let basis = LengthBasis { em: 10.0, rem: 16.0, viewport: (0.0, 0.0) };
        let r = resolve_shadows(&box_("inset 1em 2px 1rem 3 red, 1px 1px"), &basis, 0xff00ff00);
        assert_eq!(r[0], ResolvedShadow { inset: true, x: 10.0, y: 2.0, blur: 16.0, spread: 3.0, argb: 0xffff0000 });
        assert_eq!(r[1].argb, 0xff00ff00);
        let v: Vec<f32> = resolved_to_bytes(&r).chunks(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        assert_eq!(v.len(), 12);
        assert_eq!(&v[..5], &[1.0, 10.0, 2.0, 16.0, 3.0]);
        assert_eq!(v[5].to_bits(), 0xffff0000);
    }

    #[test]
    fn buffer_layout() {
        let b = shadow_buffer("inset 1px 2rem 3px -4px, 0 0 2px #0f0", false).unwrap();
        assert_eq!(u32::from_le_bytes(b[header::COUNT..header::COUNT + 4].try_into().unwrap()), 2);
        let r = |i: usize| &b[header::STRIDE + i * shadow::STRIDE..];
        assert_eq!(r(0)[shadow::FLAGS], flag::INSET | flag::CURRENT_COLOR);
        assert_eq!(r(0)[shadow::Y_UNIT], unit::REM);
        assert_eq!(f32::from_le_bytes(r(0)[shadow::SPREAD..shadow::SPREAD + 4].try_into().unwrap()), -4.0);
        assert_eq!(r(1)[shadow::FLAGS], 0);
        assert_eq!(u32::from_le_bytes(r(1)[shadow::ARGB..shadow::ARGB + 4].try_into().unwrap()), 0xff00ff00);
        assert!(shadow_buffer("1px", false).is_none());
    }
}
