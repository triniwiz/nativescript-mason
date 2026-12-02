use super::background::{image_to_css, parse_image_or_none, parse_with, Image};
use super::buffer::encode_images;
use super::buffer_keys::unit;
use super::length::{len_from_dimension, trim_float, Len};
use super::nine_slice_keys::{header, kind, repeat as repeat_code, value};
use cssparser::{ParseError, Parser, Token};

type PResult<'i, T> = Result<T, ParseError<'i, ()>>;

/// One side of a slice, width or outset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SideValue {
    /// Slice: image units. Width and outset: a multiple of the border width.
    Number(f32),
    Length(Len),
    Auto,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NineRepeat {
    #[default]
    Stretch = 0,
    Repeat = 1,
    Round = 2,
    Space = 3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NineSlice {
    pub image: Image,
    /// Sides are top, right, bottom, left.
    pub slice: [SideValue; 4],
    pub fill: bool,
    pub width: [SideValue; 4],
    pub outset: [SideValue; 4],
    pub repeat: (NineRepeat, NineRepeat),
    pub luminance: bool,
}

/// `border-image-*` or `mask-border-*` longhands as set; empty strings are initial values.
#[derive(Clone, Copy, Debug, Default)]
pub struct NineSliceLonghands<'a> {
    pub source: &'a str,
    pub slice: &'a str,
    pub width: &'a str,
    pub outset: &'a str,
    pub repeat: &'a str,
    pub mode: &'a str,
}

const BORDER_IMAGE_INITIAL: [&str; 6] = ["none", "100%", "1", "0", "stretch", ""];
const MASK_BORDER_INITIAL: [&str; 6] = ["none", "0", "auto", "0", "stretch", "alpha"];

fn is_initial(css: &str) -> bool {
    let t = css.trim();
    t.is_empty() || t.eq_ignore_ascii_case("initial") || t.eq_ignore_ascii_case("unset") || t.eq_ignore_ascii_case("revert")
}

fn expand(list: &[SideValue]) -> Option<[SideValue; 4]> {
    Some(match *list {
        [a] => [a, a, a, a],
        [a, b] => [a, b, a, b],
        [a, b, c] => [a, b, c, b],
        [a, b, c, d] => [a, b, c, d],
        _ => return None,
    })
}

fn side<'i>(input: &mut Parser<'i, '_>, percent: bool, length: bool, auto: bool) -> PResult<'i, SideValue> {
    let location = input.current_source_location();
    let v = match *input.next()? {
        Token::Number { value, .. } if value >= 0.0 => Some(SideValue::Number(value)),
        Token::Percentage { unit_value, .. } if percent && unit_value >= 0.0 => Some(SideValue::Length(Len::percent(unit_value))),
        Token::Dimension { value, ref unit, .. } if length && value >= 0.0 => len_from_dimension(value, unit).map(SideValue::Length),
        Token::Ident(ref i) if auto && i.eq_ignore_ascii_case("auto") => Some(SideValue::Auto),
        _ => None,
    };
    v.ok_or_else(|| location.new_custom_error(()))
}

fn sides<'i>(input: &mut Parser<'i, '_>, percent: bool, length: bool, auto: bool) -> PResult<'i, [SideValue; 4]> {
    let mut list = vec![side(input, percent, length, auto)?];
    while list.len() < 4 {
        match input.try_parse(|i| side(i, percent, length, auto)) {
            Ok(v) => list.push(v),
            Err(_) => break,
        }
    }
    expand(&list).ok_or_else(|| input.new_custom_error(()))
}

fn is_fill<'i>(input: &mut Parser<'i, '_>) -> bool {
    input.try_parse(|i| i.expect_ident_matching("fill")).is_ok()
}

/// `<number [0,∞]> | <percentage [0,∞]>`{1,4} && fill?
fn parse_slice<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, ([SideValue; 4], bool)> {
    let before = is_fill(input);
    let values = sides(input, true, false, false)?;
    let fill = before || is_fill(input);
    Ok((values, fill))
}

fn parse_width<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, [SideValue; 4]> {
    sides(input, true, true, true)
}

fn parse_outset<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, [SideValue; 4]> {
    sides(input, false, true, false)
}

fn repeat_keyword<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, NineRepeat> {
    let location = input.current_source_location();
    let ident = input.expect_ident()?;
    Ok(cssparser::match_ignore_ascii_case! { ident,
        "stretch" => NineRepeat::Stretch,
        "repeat" => NineRepeat::Repeat,
        "round" => NineRepeat::Round,
        "space" => NineRepeat::Space,
        _ => return Err(location.new_custom_error(())),
    })
}

fn parse_repeat<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, (NineRepeat, NineRepeat)> {
    let x = repeat_keyword(input)?;
    let y = input.try_parse(repeat_keyword).unwrap_or(x);
    Ok((x, y))
}

fn parse_mode<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, bool> {
    let location = input.current_source_location();
    let ident = input.expect_ident()?;
    Ok(cssparser::match_ignore_ascii_case! { ident,
        "luminance" => true,
        "alpha" => false,
        _ => return Err(location.new_custom_error(())),
    })
}

fn longhand<T>(css: &str, initial: &str, f: impl for<'i, 't> Fn(&mut Parser<'i, 't>) -> PResult<'i, T>) -> Option<T> {
    parse_with(if is_initial(css) { initial } else { css }, f)
}

/// The longhands as a 9-slice, or `None` when nothing is drawn: no image, or an invalid longhand.
pub fn nine_slice_longhands(l: &NineSliceLonghands, mask: bool) -> Option<NineSlice> {
    let initial = if mask { MASK_BORDER_INITIAL } else { BORDER_IMAGE_INITIAL };
    let image = longhand(l.source, initial[0], parse_image_or_none)?;
    if matches!(image, Image::None) {
        return None;
    }
    let (slice, fill) = longhand(l.slice, initial[1], parse_slice)?;
    let width = longhand(l.width, initial[2], parse_width)?;
    let outset = longhand(l.outset, initial[3], parse_outset)?;
    let repeat = longhand(l.repeat, initial[4], parse_repeat)?;
    let luminance = mask && !is_initial(l.mode) && parse_with(l.mode, parse_mode)?;
    Some(NineSlice { image, slice, fill, width, outset, repeat, luminance })
}

/// `border-image` or `mask-border`:
/// `<source> || <slice> [ / <width>? [ / <outset> ]? ]? || <repeat>`, plus `|| <mode>` for masks.
pub fn nine_slice_shorthand(css: &str, mask: bool) -> Option<NineSlice> {
    let initial = if mask { MASK_BORDER_INITIAL } else { BORDER_IMAGE_INITIAL };
    if is_initial(css) {
        return None;
    }
    parse_with(css, |input| {
        let mut image = None;
        let mut slice = None;
        let mut width = None;
        let mut outset = None;
        let mut repeat = None;
        let mut mode = None;
        while !input.is_exhausted() {
            if image.is_none() {
                if let Ok(i) = input.try_parse(parse_image_or_none) {
                    image = Some(i);
                    continue;
                }
            }
            if slice.is_none() {
                if let Ok(s) = input.try_parse(parse_slice) {
                    slice = Some(s);
                    if input.try_parse(|i| i.expect_delim('/')).is_ok() {
                        width = input.try_parse(parse_width).ok();
                        if input.try_parse(|i| i.expect_delim('/')).is_ok() {
                            outset = Some(parse_outset(input)?);
                        } else if width.is_none() {
                            return Err(input.new_custom_error(()));
                        }
                    }
                    continue;
                }
            }
            if repeat.is_none() {
                if let Ok(r) = input.try_parse(parse_repeat) {
                    repeat = Some(r);
                    continue;
                }
            }
            if mask && mode.is_none() {
                if let Ok(m) = input.try_parse(parse_mode) {
                    mode = Some(m);
                    continue;
                }
            }
            return Err(input.new_custom_error(()));
        }
        let (slice, fill) = match slice {
            Some(s) => s,
            None => parse_with(initial[1], parse_slice).unwrap_or(([SideValue::Number(0.0); 4], false)),
        };
        Ok(Some(NineSlice {
            image: image.unwrap_or(Image::None),
            slice,
            fill,
            width: width.or_else(|| parse_with(initial[2], parse_width)).unwrap_or([SideValue::Auto; 4]),
            outset: outset.or_else(|| parse_with(initial[3], parse_outset)).unwrap_or([SideValue::Number(0.0); 4]),
            repeat: repeat.unwrap_or_default(),
            luminance: mask && mode.unwrap_or(false),
        }))
    })
    .flatten()
    .filter(|n| !matches!(n.image, Image::None))
}

fn side_css(v: &SideValue) -> String {
    match v {
        SideValue::Number(n) => trim_float(*n),
        SideValue::Length(l) => l.to_css(),
        SideValue::Auto => "auto".into(),
    }
}

fn sides_css(v: &[SideValue; 4]) -> String {
    v.iter().map(side_css).collect::<Vec<_>>().join(" ")
}

fn repeat_css(r: NineRepeat) -> &'static str {
    match r {
        NineRepeat::Stretch => "stretch",
        NineRepeat::Repeat => "repeat",
        NineRepeat::Round => "round",
        NineRepeat::Space => "space",
    }
}

/// A shorthand split into its longhands (source, slice, width, outset, repeat, mode),
/// or `None` when it draws nothing. The mode is empty for `border-image`.
pub fn nine_slice_shorthand_longhands(css: &str, mask: bool) -> Option<[String; 6]> {
    let n = nine_slice_shorthand(css, mask)?;
    let slice = if n.fill { format!("{} fill", sides_css(&n.slice)) } else { sides_css(&n.slice) };
    Some([
        image_to_css(&n.image),
        slice,
        sides_css(&n.width),
        sides_css(&n.outset),
        format!("{} {}", repeat_css(n.repeat.0), repeat_css(n.repeat.1)),
        if !mask { String::new() } else if n.luminance { "luminance".into() } else { "alpha".into() },
    ])
}

fn put_value(b: &mut [u8], at: usize, v: SideValue) {
    let (k, u, x) = match v {
        SideValue::Number(n) => (kind::NUMBER, unit::ABSENT, n),
        SideValue::Length(l) => (kind::LENGTH, l.unit as u8, l.value),
        SideValue::Auto => (kind::AUTO, unit::ABSENT, 0.0),
    };
    b[at + value::KIND] = k;
    b[at + value::UNIT] = u;
    b[at + value::VALUE..at + value::VALUE + 4].copy_from_slice(&x.to_le_bytes());
}

fn repeat_byte(r: NineRepeat) -> u8 {
    match r {
        NineRepeat::Stretch => repeat_code::STRETCH,
        NineRepeat::Repeat => repeat_code::REPEAT,
        NineRepeat::Round => repeat_code::ROUND,
        NineRepeat::Space => repeat_code::SPACE,
    }
}

pub fn encode_nine_slice(n: &NineSlice) -> Vec<u8> {
    let image = encode_images(std::slice::from_ref(&n.image));
    let source = image_to_css(&n.image);
    let values_at = header::STRIDE;
    let image_at = values_at + 12 * value::STRIDE;
    let source_at = image_at + image.len();
    let mut b = vec![0u8; source_at + source.len()];
    b[header::FILL] = n.fill as u8;
    b[header::REPEAT_X] = repeat_byte(n.repeat.0);
    b[header::REPEAT_Y] = repeat_byte(n.repeat.1);
    b[header::LUMINANCE] = n.luminance as u8;
    b[header::IMAGE_BYTES..header::IMAGE_BYTES + 4].copy_from_slice(&(image.len() as u32).to_le_bytes());
    b[header::SOURCE_BYTES..header::SOURCE_BYTES + 4].copy_from_slice(&(source.len() as u32).to_le_bytes());
    for (i, v) in n.slice.iter().chain(&n.width).chain(&n.outset).enumerate() {
        put_value(&mut b, values_at + i * value::STRIDE, *v);
    }
    b[image_at..source_at].copy_from_slice(&image);
    b[source_at..].copy_from_slice(source.as_bytes());
    b
}

/// The 9-slice buffer for longhands; empty when nothing is drawn.
pub fn nine_slice_buffer(l: &NineSliceLonghands, mask: bool) -> Vec<u8> {
    nine_slice_longhands(l, mask).map(|n| encode_nine_slice(&n)).unwrap_or_default()
}

/// The 9-slice buffer for a shorthand; empty when nothing is drawn.
pub fn nine_slice_shorthand_buffer(css: &str, mask: bool) -> Vec<u8> {
    nine_slice_shorthand(css, mask).map(|n| encode_nine_slice(&n)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::super::length::LenUnit;
    use super::*;

    const URL: &str = "url(a.svg)";

    fn longhands(source: &'static str) -> NineSliceLonghands<'static> {
        NineSliceLonghands { source, ..Default::default() }
    }

    #[test]
    fn border_image_initial_values() {
        let n = nine_slice_longhands(&longhands(URL), false).unwrap();
        assert_eq!(n.slice, [SideValue::Length(Len::percent(1.0)); 4]);
        assert!(!n.fill);
        assert_eq!(n.width, [SideValue::Number(1.0); 4]);
        assert_eq!(n.outset, [SideValue::Number(0.0); 4]);
        assert_eq!(n.repeat, (NineRepeat::Stretch, NineRepeat::Stretch));
    }

    #[test]
    fn mask_border_initial_values() {
        let n = nine_slice_longhands(&longhands(URL), true).unwrap();
        assert_eq!(n.slice, [SideValue::Number(0.0); 4]);
        assert_eq!(n.width, [SideValue::Auto; 4]);
        assert!(!n.luminance);
    }

    #[test]
    fn nothing_to_draw() {
        assert!(nine_slice_longhands(&longhands(""), false).is_none());
        assert!(nine_slice_longhands(&longhands("none"), false).is_none());
        assert!(nine_slice_longhands(&longhands("bogus(1)"), false).is_none());
        assert!(nine_slice_shorthand("none", false).is_none());
        assert!(nine_slice_shorthand("10 round", false).is_none());
    }

    #[test]
    fn longhand_grammar() {
        let l = NineSliceLonghands { source: URL, slice: "fill 10 20%", width: "auto 2 3px", outset: "1 2em", repeat: "round space", mode: "luminance" };
        let n = nine_slice_longhands(&l, true).unwrap();
        assert!(n.fill);
        assert_eq!(n.slice, [SideValue::Number(10.0), SideValue::Length(Len::percent(0.2)), SideValue::Number(10.0), SideValue::Length(Len::percent(0.2))]);
        assert_eq!(n.width, [SideValue::Auto, SideValue::Number(2.0), SideValue::Length(Len::px(3.0)), SideValue::Number(2.0)]);
        assert_eq!(n.outset[1], SideValue::Length(Len { unit: LenUnit::Em, value: 2.0 }));
        assert_eq!(n.repeat, (NineRepeat::Round, NineRepeat::Space));
        assert!(n.luminance);
        // mode only applies to mask-border
        assert!(!nine_slice_longhands(&l, false).unwrap().luminance);
    }

    #[test]
    fn invalid_longhands_reject_the_whole_value() {
        for l in [
            NineSliceLonghands { slice: "10 fill 20", ..longhands(URL) },
            NineSliceLonghands { slice: "-1", ..longhands(URL) },
            NineSliceLonghands { slice: "10px", ..longhands(URL) },
            NineSliceLonghands { width: "1 2 3 4 5", ..longhands(URL) },
            NineSliceLonghands { outset: "10%", ..longhands(URL) },
            NineSliceLonghands { repeat: "repeat repeat repeat", ..longhands(URL) },
            NineSliceLonghands { mode: "bogus", ..longhands(URL) },
        ] {
            assert!(nine_slice_longhands(&l, true).is_none(), "{l:?}");
        }
    }

    #[test]
    fn shorthand() {
        let n = nine_slice_shorthand("url(a.svg) 30 fill / 10px / 2 round", false).unwrap();
        assert_eq!(n.slice, [SideValue::Number(30.0); 4]);
        assert!(n.fill);
        assert_eq!(n.width, [SideValue::Length(Len::px(10.0)); 4]);
        assert_eq!(n.outset, [SideValue::Number(2.0); 4]);
        assert_eq!(n.repeat, (NineRepeat::Round, NineRepeat::Round));

        let n = nine_slice_shorthand("repeat linear-gradient(red, blue) 10% / / 4px", false).unwrap();
        assert_eq!(n.width, [SideValue::Number(1.0); 4]);
        assert_eq!(n.outset, [SideValue::Length(Len::px(4.0)); 4]);
        assert!(matches!(n.image, Image::Gradient(_)));

        let n = nine_slice_shorthand("url(a.svg) luminance 6", true).unwrap();
        assert!(n.luminance);
        assert_eq!(n.width, [SideValue::Auto; 4]);
        assert!(nine_slice_shorthand("url(a.svg) luminance 6", false).is_none());
        assert!(nine_slice_shorthand("url(a.svg) 10 /", false).is_none());
        assert!(nine_slice_shorthand("url(a.svg) url(b.svg)", false).is_none());
    }

    #[test]
    fn shorthand_splits_into_longhands() {
        let l = nine_slice_shorthand_longhands("url(a.svg) 30 luminance", true).unwrap();
        assert_eq!(l, ["url(\"a.svg\")", "30 30 30 30", "auto auto auto auto", "0 0 0 0", "stretch stretch", "luminance"].map(String::from));
        let l = nine_slice_shorthand_longhands("url(a.svg) 10% fill / 2px", false).unwrap();
        assert_eq!(l[1], "10% 10% 10% 10% fill");
        assert_eq!(l[2], "2px 2px 2px 2px");
        assert_eq!(l[5], "");
        let back = nine_slice_longhands(&NineSliceLonghands { source: &l[0], slice: &l[1], width: &l[2], outset: &l[3], repeat: &l[4], mode: &l[5] }, false);
        assert_eq!(back, nine_slice_shorthand("url(a.svg) 10% fill / 2px", false));
        assert!(nine_slice_shorthand_longhands("url(a.svg) alpha luminance", true).is_none());
    }

    #[test]
    fn buffer_layout() {
        let b = nine_slice_shorthand_buffer("url(a.svg) 6 fill / 12px round", true);
        assert_eq!(b[header::FILL], 1);
        assert_eq!(b[header::REPEAT_X], repeat_code::ROUND);
        let at = |i: usize| header::STRIDE + i * value::STRIDE;
        assert_eq!(b[at(0) + value::KIND], kind::NUMBER);
        assert_eq!(f32::from_le_bytes(b[at(0)..at(0) + 4].try_into().unwrap()), 6.0);
        assert_eq!(b[at(4) + value::KIND], kind::LENGTH);
        assert_eq!(b[at(4) + value::UNIT], unit::PX);
        assert_eq!(b[at(8) + value::KIND], kind::NUMBER);
        let image = u32::from_le_bytes(b[header::IMAGE_BYTES..header::IMAGE_BYTES + 4].try_into().unwrap()) as usize;
        let source = u32::from_le_bytes(b[header::SOURCE_BYTES..header::SOURCE_BYTES + 4].try_into().unwrap()) as usize;
        assert_eq!(b.len(), header::STRIDE + 12 * value::STRIDE + image + source);
        assert_eq!(&b[b.len() - source..], b"url(\"a.svg\")");
        assert!(nine_slice_shorthand_buffer("none", false).is_empty());
    }
}
