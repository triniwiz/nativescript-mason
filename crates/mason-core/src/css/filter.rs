use super::background::parse_with;
use super::color::{parse_color, CssColor};
use super::filter_keys::{flag, func, header, kind};
use super::buffer_keys::unit;
use super::length::{len_from_dimension, parse_angle, Len, LenUnit};
use cssparser::{ParseError, Parser, Token};

type PResult<'i, T> = Result<T, ParseError<'i, ()>>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FilterFn {
    Blur(Len),
    Brightness(f32),
    Contrast(f32),
    Grayscale(f32),
    /// Degrees.
    HueRotate(f32),
    Invert(f32),
    Opacity(f32),
    Saturate(f32),
    Sepia(f32),
    /// `None` is `currentColor`.
    DropShadow { color: Option<CssColor>, x: Len, y: Len, blur: Len },
}

/// A length; a bare number is px, as elsewhere in Mason.
fn length<'i>(input: &mut Parser<'i, '_>, non_negative: bool) -> PResult<'i, Len> {
    let location = input.current_source_location();
    let len = match *input.next()? {
        Token::Dimension { value, ref unit, .. } => len_from_dimension(value, unit),
        Token::Number { value, .. } => Some(Len::px(value)),
        _ => None,
    };
    match len {
        Some(l) if !non_negative || l.value >= 0.0 => Ok(l),
        _ => Err(location.new_custom_error(())),
    }
}

/// `<number [0,∞]> | <percentage [0,∞]>`, or `default` when omitted.
fn amount<'i>(input: &mut Parser<'i, '_>, default: f32) -> PResult<'i, f32> {
    if input.is_exhausted() {
        return Ok(default);
    }
    let location = input.current_source_location();
    let v = match *input.next()? {
        Token::Number { value, .. } => value,
        Token::Percentage { unit_value, .. } => unit_value,
        _ => return Err(location.new_custom_error(())),
    };
    if v < 0.0 {
        return Err(location.new_custom_error(()));
    }
    Ok(v)
}

fn drop_shadow<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, FilterFn> {
    let mut color = input.try_parse(parse_color).ok();
    let x = length(input, false)?;
    let y = length(input, false)?;
    let blur = input.try_parse(|i| length(i, true)).unwrap_or(Len::ZERO);
    if color.is_none() {
        color = input.try_parse(parse_color).ok();
    }
    let color = color.filter(|c| *c != CssColor::CurrentColor);
    Ok(FilterFn::DropShadow { color, x, y, blur })
}

fn filter_fn<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, Option<FilterFn>> {
    let location = input.current_source_location();
    if input.try_parse(|i| i.expect_url().map(|_| ())).is_ok() {
        // No SVG <filter> to point at; the reference is skipped.
        return Ok(None);
    }
    let name = input.expect_function()?.clone();
    input.parse_nested_block(|i| {
        Ok(Some(cssparser::match_ignore_ascii_case! { &name,
            "blur" => FilterFn::Blur(if i.is_exhausted() { Len::ZERO } else { length(i, true)? }),
            // Over 100% clamps for these four.
            "grayscale" => FilterFn::Grayscale(amount(i, 1.0)?.min(1.0)),
            "invert" => FilterFn::Invert(amount(i, 1.0)?.min(1.0)),
            "opacity" => FilterFn::Opacity(amount(i, 1.0)?.min(1.0)),
            "sepia" => FilterFn::Sepia(amount(i, 1.0)?.min(1.0)),
            "brightness" => FilterFn::Brightness(amount(i, 1.0)?),
            "contrast" => FilterFn::Contrast(amount(i, 1.0)?),
            "saturate" => FilterFn::Saturate(amount(i, 1.0)?),
            "hue-rotate" => FilterFn::HueRotate(if i.is_exhausted() { 0.0 } else { parse_angle(i, true)? }),
            "drop-shadow" => drop_shadow(i)?,
            "url" => return Ok(None),
            _ => return Err(location.new_custom_error(())),
        }))
    })
}

/// `none` is an empty list; `None` when the value is invalid.
pub fn parse_filter(css: &str) -> Option<Vec<FilterFn>> {
    let t = css.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("none") || t.eq_ignore_ascii_case("initial") {
        return Some(Vec::new());
    }
    parse_with(t, |input| {
        let mut out = Vec::new();
        while !input.is_exhausted() {
            if let Some(f) = filter_fn(input)? {
                out.push(f);
            }
        }
        Ok(out)
    })
}

fn put_f32(b: &mut [u8], at: usize, v: f32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_len(b: &mut [u8], unit_at: usize, value_at: usize, l: Len) {
    b[unit_at] = l.unit as u8;
    put_f32(b, value_at, l.value);
}

pub fn encode_filter(fns: &[FilterFn]) -> Vec<u8> {
    let mut b = vec![0u8; header::STRIDE + fns.len() * func::STRIDE];
    b[header::COUNT..header::COUNT + 4].copy_from_slice(&(fns.len() as u32).to_le_bytes());
    for (i, f) in fns.iter().enumerate() {
        let r = &mut b[header::STRIDE + i * func::STRIDE..header::STRIDE + (i + 1) * func::STRIDE];
        r[func::UNIT_0] = unit::ABSENT;
        r[func::UNIT_1] = unit::ABSENT;
        r[func::UNIT_2] = unit::ABSENT;
        let (k, v) = match *f {
            FilterFn::Blur(l) => {
                put_len(r, func::UNIT_0, func::VALUE_0, l);
                (kind::BLUR, None)
            }
            FilterFn::Brightness(a) => (kind::BRIGHTNESS, Some(a)),
            FilterFn::Contrast(a) => (kind::CONTRAST, Some(a)),
            FilterFn::Grayscale(a) => (kind::GRAYSCALE, Some(a)),
            FilterFn::HueRotate(a) => (kind::HUE_ROTATE, Some(a)),
            FilterFn::Invert(a) => (kind::INVERT, Some(a)),
            FilterFn::Opacity(a) => (kind::OPACITY, Some(a)),
            FilterFn::Saturate(a) => (kind::SATURATE, Some(a)),
            FilterFn::Sepia(a) => (kind::SEPIA, Some(a)),
            FilterFn::DropShadow { color, x, y, blur } => {
                put_len(r, func::UNIT_0, func::VALUE_0, x);
                put_len(r, func::UNIT_1, func::VALUE_1, y);
                put_len(r, func::UNIT_2, func::VALUE_2, blur);
                match color {
                    Some(c) => r[func::ARGB..func::ARGB + 4].copy_from_slice(&c.argb().to_le_bytes()),
                    None => r[func::FLAGS] |= flag::CURRENT_COLOR,
                }
                (kind::DROP_SHADOW, None)
            }
        };
        r[func::KIND] = k;
        if let Some(a) = v {
            put_f32(r, func::VALUE_0, a);
        }
    }
    b
}

/// The filter buffer; `None` when the value is invalid (an empty list is `none`).
pub fn filter_buffer(css: &str) -> Option<Vec<u8>> {
    parse_filter(css).map(|f| encode_filter(&f))
}

// The plan Windows and Linux draw: adjacent colour functions folded into one 4x5 matrix.

pub type ColorMatrix = [f32; 20];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FilterStep {
    Matrix(ColorMatrix),
    Blur(f32),
    Shadow { dx: f32, dy: f32, sigma: f32, argb: u32 },
}

const IDENTITY: ColorMatrix = [1., 0., 0., 0., 0., 0., 1., 0., 0., 0., 0., 0., 1., 0., 0., 0., 0., 0., 1., 0.];

fn rgb(r: [[f32; 3]; 3]) -> ColorMatrix {
    [
        r[0][0], r[0][1], r[0][2], 0., 0., r[1][0], r[1][1], r[1][2], 0., 0., r[2][0], r[2][1], r[2][2], 0., 0., 0., 0., 0., 1., 0.,
    ]
}

fn grayscale(a: f32) -> ColorMatrix {
    let k = 1.0 - a.clamp(0.0, 1.0);
    rgb([
        [0.2126 + 0.7874 * k, 0.7152 - 0.7152 * k, 0.0722 - 0.0722 * k],
        [0.2126 - 0.2126 * k, 0.7152 + 0.2848 * k, 0.0722 - 0.0722 * k],
        [0.2126 - 0.2126 * k, 0.7152 - 0.7152 * k, 0.0722 + 0.9278 * k],
    ])
}

fn sepia(a: f32) -> ColorMatrix {
    let k = 1.0 - a.clamp(0.0, 1.0);
    rgb([
        [0.393 + 0.607 * k, 0.769 - 0.769 * k, 0.189 - 0.189 * k],
        [0.349 - 0.349 * k, 0.686 + 0.314 * k, 0.168 - 0.168 * k],
        [0.272 - 0.272 * k, 0.534 - 0.534 * k, 0.131 + 0.869 * k],
    ])
}

fn saturate(s: f32) -> ColorMatrix {
    rgb([
        [0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s],
        [0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s],
        [0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s],
    ])
}

fn hue_rotate(degrees: f32) -> ColorMatrix {
    let (s, c) = degrees.to_radians().sin_cos();
    rgb([
        [0.213 + c * 0.787 - s * 0.213, 0.715 - c * 0.715 - s * 0.715, 0.072 - c * 0.072 + s * 0.928],
        [0.213 - c * 0.213 + s * 0.143, 0.715 + c * 0.285 + s * 0.14, 0.072 - c * 0.072 - s * 0.283],
        [0.213 - c * 0.213 - s * 0.787, 0.715 - c * 0.715 + s * 0.715, 0.072 + c * 0.928 + s * 0.072],
    ])
}

fn linear(slope: f32, intercept: f32) -> ColorMatrix {
    [slope, 0., 0., 0., intercept, 0., slope, 0., 0., intercept, 0., 0., slope, 0., intercept, 0., 0., 0., 1., 0.]
}

fn alpha(a: f32) -> ColorMatrix {
    let mut m = IDENTITY;
    m[18] = a.clamp(0.0, 1.0);
    m
}

/// `second` applied after `first`.
pub fn compose(first: &ColorMatrix, second: &ColorMatrix) -> ColorMatrix {
    let mut out = [0f32; 20];
    for row in 0..4 {
        for col in 0..5 {
            let mut v = if col == 4 { second[row * 5 + 4] } else { 0.0 };
            for k in 0..4 {
                v += second[row * 5 + k] * first[k * 5 + col];
            }
            out[row * 5 + col] = v;
        }
    }
    out
}

/// What lengths resolve against, in the platform's px.
#[derive(Clone, Copy, Debug)]
pub struct LengthBasis {
    pub em: f32,
    pub rem: f32,
    pub viewport: (f32, f32),
}

impl LengthBasis {
    pub fn px(&self, l: Len) -> f32 {
        let (vw, vh) = self.viewport;
        match l.unit {
            LenUnit::Px | LenUnit::Dppx | LenUnit::Percent => l.value,
            LenUnit::Em => l.value * self.em,
            LenUnit::Rem => l.value * self.rem,
            LenUnit::Vw => l.value / 100.0 * vw,
            LenUnit::Vh => l.value / 100.0 * vh,
            LenUnit::Vmin => l.value / 100.0 * vw.min(vh),
            LenUnit::Vmax => l.value / 100.0 * vw.max(vh),
        }
    }
}

pub fn filter_steps(fns: &[FilterFn], basis: &LengthBasis, current_argb: u32) -> Vec<FilterStep> {
    let mut steps: Vec<FilterStep> = Vec::new();
    let push = |steps: &mut Vec<FilterStep>, m: ColorMatrix| match steps.last_mut() {
        Some(FilterStep::Matrix(last)) => *last = compose(last, &m),
        _ => steps.push(FilterStep::Matrix(m)),
    };
    for f in fns {
        match *f {
            FilterFn::Blur(l) => {
                let sigma = basis.px(l);
                if sigma > 0.0 {
                    steps.push(FilterStep::Blur(sigma));
                }
            }
            FilterFn::Grayscale(a) => push(&mut steps, grayscale(a)),
            FilterFn::Sepia(a) => push(&mut steps, sepia(a)),
            FilterFn::Saturate(a) => push(&mut steps, saturate(a)),
            FilterFn::HueRotate(d) => push(&mut steps, hue_rotate(d)),
            FilterFn::Invert(a) => push(&mut steps, linear(1.0 - 2.0 * a, a)),
            FilterFn::Opacity(a) => push(&mut steps, alpha(a)),
            FilterFn::Brightness(a) => push(&mut steps, linear(a, 0.0)),
            FilterFn::Contrast(a) => push(&mut steps, linear(a, 0.5 - 0.5 * a)),
            FilterFn::DropShadow { color, x, y, blur } => steps.push(FilterStep::Shadow {
                dx: basis.px(x),
                dy: basis.px(y),
                // A shadow's blur is a radius, twice the deviation.
                sigma: basis.px(blur) / 2.0,
                argb: color.map_or(current_argb, |c| c.argb()),
            }),
        }
    }
    steps.retain(|s| !matches!(s, FilterStep::Matrix(m) if m.iter().zip(IDENTITY).all(|(a, b)| (a - b).abs() <= 1e-6)));
    steps
}

pub const STEP_MATRIX: f32 = 0.0;
pub const STEP_BLUR: f32 = 1.0;
pub const STEP_SHADOW: f32 = 2.0;

/// The plan as little-endian f32s, each step a tag then its values: `STEP_MATRIX` and 20
/// numbers, `STEP_BLUR` and the deviation, `STEP_SHADOW` and dx, dy, deviation, ARGB bits.
pub fn steps_to_bytes(steps: &[FilterStep]) -> Vec<u8> {
    let mut out: Vec<f32> = Vec::new();
    for s in steps {
        match s {
            FilterStep::Matrix(m) => {
                out.push(STEP_MATRIX);
                out.extend_from_slice(m);
            }
            FilterStep::Blur(sigma) => out.extend([STEP_BLUR, *sigma]),
            FilterStep::Shadow { dx, dy, sigma, argb } => out.extend([STEP_SHADOW, *dx, *dy, *sigma, f32::from_bits(*argb)]),
        }
    }
    out.iter().flat_map(|v| v.to_le_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(css: &str) -> Vec<FilterFn> {
        parse_filter(css).unwrap()
    }

    #[test]
    fn functions_and_defaults() {
        assert_eq!(f("none"), vec![]);
        assert_eq!(
            f("grayscale() sepia() invert() opacity() brightness() contrast() saturate() hue-rotate() blur()"),
            vec![
                FilterFn::Grayscale(1.0),
                FilterFn::Sepia(1.0),
                FilterFn::Invert(1.0),
                FilterFn::Opacity(1.0),
                FilterFn::Brightness(1.0),
                FilterFn::Contrast(1.0),
                FilterFn::Saturate(1.0),
                FilterFn::HueRotate(0.0),
                FilterFn::Blur(Len::ZERO),
            ]
        );
        assert_eq!(f("brightness(150%) grayscale(2) hue-rotate(0.5turn)"), vec![FilterFn::Brightness(1.5), FilterFn::Grayscale(1.0), FilterFn::HueRotate(180.0)]);
        assert_eq!(f("blur(2em)"), vec![FilterFn::Blur(Len { unit: LenUnit::Em, value: 2.0 })]);
        assert_eq!(f("blur(3)"), vec![FilterFn::Blur(Len::px(3.0))], "bare numbers are px");
    }

    #[test]
    fn drop_shadow_color_either_side() {
        let a = f("drop-shadow(red 2px 3px 4px)");
        let b = f("drop-shadow(2px 3px 4px red)");
        assert_eq!(a, b);
        assert_eq!(f("drop-shadow(1px 1px)"), vec![FilterFn::DropShadow { color: None, x: Len::px(1.0), y: Len::px(1.0), blur: Len::ZERO }]);
        assert_eq!(f("drop-shadow(currentColor 1px 1px)"), f("drop-shadow(1px 1px)"));
        let FilterFn::DropShadow { color, .. } = f("drop-shadow(hsl(0 100% 50% / 50%) 1px 1px)")[0] else { panic!() };
        assert_eq!(color.unwrap().argb(), 0x80ff0000);
    }

    #[test]
    fn invalid_values() {
        for css in ["blur(-1px)", "brightness(-1)", "blur(10%)", "bogus(1)", "drop-shadow(1px)", "drop-shadow(1px 1px -2px)", "grayscale(1 2)", "blur(1px) 3"] {
            assert_eq!(parse_filter(css), None, "{css}");
        }
        assert_eq!(f("url(#f) blur(1px)"), vec![FilterFn::Blur(Len::px(1.0))]);
    }

    #[test]
    fn plan_folds_matrices() {
        let basis = LengthBasis { em: 10.0, rem: 16.0, viewport: (400.0, 800.0) };
        let steps = filter_steps(&f("grayscale(1) brightness(0.5) blur(1em) drop-shadow(2px 3px 4px)"), &basis, 0xff00ff00);
        assert_eq!(steps.len(), 3);
        assert!(matches!(steps[0], FilterStep::Matrix(_)));
        assert_eq!(steps[1], FilterStep::Blur(10.0));
        assert_eq!(steps[2], FilterStep::Shadow { dx: 2.0, dy: 3.0, sigma: 2.0, argb: 0xff00ff00 });
        assert!(filter_steps(&f("brightness(1) saturate(1)"), &basis, 0).is_empty());
        let FilterStep::Matrix(m) = filter_steps(&f("brightness(0.5)"), &basis, 0)[0] else { panic!() };
        assert_eq!(m[0], 0.5);
        let bytes = steps_to_bytes(&filter_steps(&f("blur(2px) drop-shadow(red 1px 2px)"), &basis, 0));
        let v: Vec<f32> = bytes.chunks(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        assert_eq!(&v[..2], &[STEP_BLUR, 2.0]);
        assert_eq!(&v[2..6], &[STEP_SHADOW, 1.0, 2.0, 0.0]);
        assert_eq!(v[6].to_bits(), 0xffff0000);
    }

    #[test]
    fn buffer_layout() {
        let b = filter_buffer("blur(2rem) drop-shadow(1px 2px) sepia(30%)").unwrap();
        assert_eq!(u32::from_le_bytes(b[header::COUNT..header::COUNT + 4].try_into().unwrap()), 3);
        let r = |i: usize| &b[header::STRIDE + i * func::STRIDE..];
        assert_eq!(r(0)[func::KIND], kind::BLUR);
        assert_eq!(r(0)[func::UNIT_0], unit::REM);
        assert_eq!(r(1)[func::KIND], kind::DROP_SHADOW);
        assert_eq!(r(1)[func::FLAGS] & flag::CURRENT_COLOR, flag::CURRENT_COLOR);
        assert_eq!(r(1)[func::UNIT_2], unit::PX);
        assert_eq!(r(2)[func::KIND], kind::SEPIA);
        assert_eq!(f32::from_le_bytes(r(2)[func::VALUE_0..func::VALUE_0 + 4].try_into().unwrap()), 0.3);
        assert!(filter_buffer("bogus()").is_none());
    }
}
