use cssparser::color::PredefinedColorSpace;
use cssparser::{ParseError, Parser, ParserInput};
use cssparser_color::Color;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CssColor {
    Argb(u32),
    CurrentColor,
}

impl CssColor {
    pub const TRANSPARENT: CssColor = CssColor::Argb(0);

    pub fn argb(self) -> u32 {
        match self {
            CssColor::Argb(v) => v,
            CssColor::CurrentColor => 0,
        }
    }
}

const MAX_COLOR_MIX_DEPTH: usize = 32;

pub fn parse_color<'i>(input: &mut Parser<'i, '_>) -> Result<CssColor, ParseError<'i, ()>> {
    if let Ok(mixed) = input.try_parse(|i| parse_color_mix(i, 0)) {
        return Ok(CssColor::Argb(mixed.pack()));
    }
    let color = Color::parse(input)?;
    Ok(to_css_color(&color))
}

/// A color as gamma-encoded sRGB floats (unclamped) and alpha, for mixing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Srgba {
    rgb: [f32; 3],
    alpha: f32,
}

impl Srgba {
    fn pack(self) -> u32 {
        pack_f32(self.rgb[0], self.rgb[1], self.rgb[2], self.alpha)
    }
}

/// One mixing operand: a color function (possibly another `color-mix()`), never `currentColor`.
fn parse_srgba<'i>(input: &mut Parser<'i, '_>, depth: usize) -> Result<Srgba, ParseError<'i, ()>> {
    if let Ok(mixed) = input.try_parse(|i| parse_color_mix(i, depth)) {
        return Ok(mixed);
    }
    let location = input.current_source_location();
    let color = Color::parse(input)?;
    srgba(&color).ok_or_else(|| location.new_custom_error(()))
}

pub fn parse_color_str(value: &str) -> Option<CssColor> {
    let mut input = ParserInput::new(value);
    let mut parser = Parser::new(&mut input);
    parser
        .parse_entirely(|p| parse_color(p))
        .ok()
}

fn to_css_color(color: &Color) -> CssColor {
    match color {
        Color::CurrentColor => CssColor::CurrentColor,
        // Exact bytes: no float round trip.
        Color::Rgba(c) => CssColor::Argb(pack_u8(c.red, c.green, c.blue, c.alpha)),
        _ => srgba(color).map_or(CssColor::TRANSPARENT, |c| CssColor::Argb(c.pack())),
    }
}

fn srgba(color: &Color) -> Option<Srgba> {
    let (r, g, b, a) = match color {
        Color::CurrentColor => return None,
        Color::Rgba(c) => (c.red as f32 / 255.0, c.green as f32 / 255.0, c.blue as f32 / 255.0, Some(c.alpha)),
        Color::Hsl(c) => {
            let (r, g, b) = cssparser_color::hsl_to_rgb(
                hue_turns(c.hue),
                c.saturation.unwrap_or(0.0),
                c.lightness.unwrap_or(0.0),
            );
            (r, g, b, c.alpha)
        }
        Color::Hwb(c) => {
            let (r, g, b) = cssparser_color::hwb_to_rgb(
                hue_turns(c.hue),
                c.whiteness.unwrap_or(0.0),
                c.blackness.unwrap_or(0.0),
            );
            (r, g, b, c.alpha)
        }
        Color::Lab(c) => {
            let lin = lab_to_linear_srgb(
                c.lightness.unwrap_or(0.0),
                c.a.unwrap_or(0.0),
                c.b.unwrap_or(0.0),
            );
            gamma(lin, c.alpha)
        }
        Color::Lch(c) => {
            let (a, b) = polar(c.chroma.unwrap_or(0.0), c.hue.unwrap_or(0.0));
            gamma(lab_to_linear_srgb(c.lightness.unwrap_or(0.0), a, b), c.alpha)
        }
        Color::Oklab(c) => {
            let lin = oklab_to_linear_srgb(
                c.lightness.unwrap_or(0.0),
                c.a.unwrap_or(0.0),
                c.b.unwrap_or(0.0),
            );
            gamma(lin, c.alpha)
        }
        Color::Oklch(c) => {
            let (a, b) = polar(c.chroma.unwrap_or(0.0), c.hue.unwrap_or(0.0));
            gamma(oklab_to_linear_srgb(c.lightness.unwrap_or(0.0), a, b), c.alpha)
        }
        Color::ColorFunction(c) => {
            let v = [
                c.c1.unwrap_or(0.0),
                c.c2.unwrap_or(0.0),
                c.c3.unwrap_or(0.0),
            ];
            if matches!(c.color_space, PredefinedColorSpace::Srgb) {
                (v[0], v[1], v[2], c.alpha)
            } else {
                gamma(predefined_to_linear_srgb(c.color_space, v), c.alpha)
            }
        }
    };
    Some(Srgba { rgb: [r, g, b], alpha: a.unwrap_or(1.0) })
}

fn hue_turns(hue: Option<f32>) -> f32 {
    let h = hue.unwrap_or(0.0) % 360.0;
    let h = if h < 0.0 { h + 360.0 } else { h };
    (h / 360.0).min(1.0)
}

fn polar(chroma: f32, hue_deg: f32) -> (f32, f32) {
    let h = hue_deg.to_radians();
    (chroma * h.cos(), chroma * h.sin())
}

fn pack_u8(r: u8, g: u8, b: u8, a: f32) -> u32 {
    let a = (a.clamp(0.0, 1.0) * 255.0).round() as u32;
    (a << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

fn pack_f32(r: f32, g: f32, b: f32, a: f32) -> u32 {
    let ch = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (ch(a) << 24) | (ch(r) << 16) | (ch(g) << 8) | ch(b)
}

type Mat3 = [[f32; 3]; 3];

fn mul(m: &Mat3, v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

const D50_TO_D65: Mat3 = [
    [0.955_473_4, -0.023_098_455, 0.063_259_24],
    [-0.028_369_709, 1.009_995_4, 0.021_041_441],
    [0.012_314_015, -0.020_507_65, 1.330_365_9],
];

const XYZ_D65_TO_LINEAR_SRGB: Mat3 = [
    [3.240_97, -1.537_383_2, -0.498_610_76],
    [-0.969_243_65, 1.875_967_5, 0.041_555_06],
    [0.055_630_08, -0.203_976_96, 1.056_971_5],
];

const LINEAR_P3_TO_XYZ: Mat3 = [
    [0.486_570_95, 0.265_667_7, 0.198_217_29],
    [0.228_974_56, 0.691_738_5, 0.079_286_91],
    [0.0, 0.045_113_38, 1.043_944_4],
];

const LINEAR_A98_TO_XYZ: Mat3 = [
    [0.576_669, 0.185_558_24, 0.188_228_65],
    [0.297_344_98, 0.627_363_57, 0.075_291_46],
    [0.027_031_36, 0.070_688_85, 0.991_337_5],
];

const LINEAR_PROPHOTO_TO_XYZ_D50: Mat3 = [
    [0.797_760_5, 0.135_185_84, 0.031_349_35],
    [0.288_071_13, 0.711_843_2, 0.000_085_653_96],
    [0.0, 0.0, 0.825_104_6],
];

const LINEAR_REC2020_TO_XYZ: Mat3 = [
    [0.636_958_05, 0.144_616_9, 0.168_880_98],
    [0.262_700_2, 0.677_998_07, 0.059_301_716],
    [0.0, 0.028_072_693, 1.060_985_1],
];

fn lab_to_linear_srgb(l: f32, a: f32, b: f32) -> [f32; 3] {
    const EPS: f32 = 216.0 / 24389.0;
    const KAPPA: f32 = 24389.0 / 27.0;
    let fy = (l + 16.0) / 116.0;
    let fx = fy + a / 500.0;
    let fz = fy - b / 200.0;
    let x = if fx.powi(3) > EPS { fx.powi(3) } else { (116.0 * fx - 16.0) / KAPPA };
    let y = if l > KAPPA * EPS { fy.powi(3) } else { l / KAPPA };
    let z = if fz.powi(3) > EPS { fz.powi(3) } else { (116.0 * fz - 16.0) / KAPPA };
    let xyz_d50 = [x * 0.964_22, y, z * 0.825_21];
    mul(&XYZ_D65_TO_LINEAR_SRGB, mul(&D50_TO_D65, xyz_d50))
}

fn oklab_to_linear_srgb(l: f32, a: f32, b: f32) -> [f32; 3] {
    let l_ = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m_ = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s_ = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_,
        -1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_38 * s_,
        -0.004_196_086 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_,
    ]
}

fn srgb_to_linear(v: f32) -> f32 {
    let a = v.abs();
    let out = if a <= 0.040_45 { a / 12.92 } else { ((a + 0.055) / 1.055).powf(2.4) };
    out.copysign(v)
}

fn predefined_to_linear_srgb(space: PredefinedColorSpace, v: [f32; 3]) -> [f32; 3] {
    use PredefinedColorSpace::*;
    let map = |f: fn(f32) -> f32| [f(v[0]), f(v[1]), f(v[2])];
    match space {
        Srgb => map(srgb_to_linear),
        SrgbLinear => v,
        DisplayP3 => mul(&XYZ_D65_TO_LINEAR_SRGB, mul(&LINEAR_P3_TO_XYZ, map(srgb_to_linear))),
        DisplayP3Linear => mul(&XYZ_D65_TO_LINEAR_SRGB, mul(&LINEAR_P3_TO_XYZ, v)),
        A98Rgb => {
            let lin = map(|c| c.abs().powf(563.0 / 256.0).copysign(c));
            mul(&XYZ_D65_TO_LINEAR_SRGB, mul(&LINEAR_A98_TO_XYZ, lin))
        }
        ProphotoRgb => {
            let lin = map(|c| {
                let a = c.abs();
                if a <= 16.0 / 512.0 { c / 16.0 } else { a.powf(1.8).copysign(c) }
            });
            let d50 = mul(&LINEAR_PROPHOTO_TO_XYZ_D50, lin);
            mul(&XYZ_D65_TO_LINEAR_SRGB, mul(&D50_TO_D65, d50))
        }
        Rec2020 => {
            const ALPHA: f32 = 1.099_296_8;
            const BETA: f32 = 0.018_053_97;
            let lin = map(|c| {
                let a = c.abs();
                let out = if a < BETA * 4.5 { a / 4.5 } else { ((a + ALPHA - 1.0) / ALPHA).powf(1.0 / 0.45) };
                out.copysign(c)
            });
            mul(&XYZ_D65_TO_LINEAR_SRGB, mul(&LINEAR_REC2020_TO_XYZ, lin))
        }
        XyzD50 => mul(&XYZ_D65_TO_LINEAR_SRGB, mul(&D50_TO_D65, v)),
        XyzD65 => mul(&XYZ_D65_TO_LINEAR_SRGB, v),
    }
}

fn gamma(lin: [f32; 3], alpha: Option<f32>) -> (f32, f32, f32, Option<f32>) {
    let enc = |v: f32| {
        let a = v.abs();
        let out = if a <= 0.003_130_8 { 12.92 * a } else { 1.055 * a.powf(1.0 / 2.4) - 0.055 };
        out.copysign(v)
    };
    (enc(lin[0]), enc(lin[1]), enc(lin[2]), alpha)
}

// color-mix() (CSS Color 5): mixed premultiplied in the named space, hue by the hue method.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MixSpace {
    Srgb,
    SrgbLinear,
    XyzD65,
    XyzD50,
    Lab,
    Lch,
    Oklab,
    Oklch,
    Hsl,
    Hwb,
}

impl MixSpace {
    /// Index of the hue channel in a polar space.
    fn hue(self) -> Option<usize> {
        match self {
            MixSpace::Hsl | MixSpace::Hwb => Some(0),
            MixSpace::Lch | MixSpace::Oklch => Some(2),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HueMethod {
    Shorter,
    Longer,
    Increasing,
    Decreasing,
}

fn parse_color_mix<'i>(input: &mut Parser<'i, '_>, depth: usize) -> Result<Srgba, ParseError<'i, ()>> {
    let location = input.current_source_location();
    if depth >= MAX_COLOR_MIX_DEPTH {
        return Err(location.new_custom_error(()));
    }
    input.expect_function_matching("color-mix")?;
    let next = depth + 1;
    input.parse_nested_block(|i| {
        i.expect_ident_matching("in")?;
        let location = i.current_source_location();
        let space = cssparser::match_ignore_ascii_case! { &*i.expect_ident()?.clone(),
            "srgb" => MixSpace::Srgb,
            "srgb-linear" => MixSpace::SrgbLinear,
            "xyz" | "xyz-d65" => MixSpace::XyzD65,
            "xyz-d50" => MixSpace::XyzD50,
            "lab" => MixSpace::Lab,
            "lch" => MixSpace::Lch,
            "oklab" => MixSpace::Oklab,
            "oklch" => MixSpace::Oklch,
            "hsl" => MixSpace::Hsl,
            "hwb" => MixSpace::Hwb,
            _ => return Err(location.new_custom_error(())),
        };
        let mut method = HueMethod::Shorter;
        if space.hue().is_some() {
            if let Ok(m) = i.try_parse(|i| {
                let location = i.current_source_location();
                let m = cssparser::match_ignore_ascii_case! { &*i.expect_ident()?.clone(),
                    "shorter" => HueMethod::Shorter,
                    "longer" => HueMethod::Longer,
                    "increasing" => HueMethod::Increasing,
                    "decreasing" => HueMethod::Decreasing,
                    _ => return Err(location.new_custom_error(())),
                };
                i.expect_ident_matching("hue")?;
                Ok::<_, ParseError<'i, ()>>(m)
            }) {
                method = m;
            }
        }
        i.expect_comma()?;
        let (c1, p1) = mix_operand(i, next)?;
        i.expect_comma()?;
        let (c2, p2) = mix_operand(i, next)?;
        let (p1, p2) = match (p1, p2) {
            (None, None) => (0.5, 0.5),
            (Some(a), None) => (a, 1.0 - a),
            (None, Some(b)) => (1.0 - b, b),
            (Some(a), Some(b)) => (a, b),
        };
        let sum = p1 + p2;
        if sum <= 0.0 {
            return Err(i.new_custom_error(()));
        }
        Ok(mix(space, method, c1, p1 / sum, c2, p2 / sum, sum.min(1.0)))
    })
}

/// A color and its optional percentage (0-100%), in either order.
fn mix_operand<'i>(input: &mut Parser<'i, '_>, depth: usize) -> Result<(Srgba, Option<f32>), ParseError<'i, ()>> {
    let percent = |i: &mut Parser<'i, '_>| -> Result<f32, ParseError<'i, ()>> {
        let location = i.current_source_location();
        let p = i.expect_percentage()?;
        if (0.0..=1.0).contains(&p) { Ok(p) } else { Err(location.new_custom_error(())) }
    };
    let before = input.try_parse(percent).ok();
    let color = parse_srgba(input, depth)?;
    let after = if before.is_none() { input.try_parse(percent).ok() } else { None };
    Ok((color, before.or(after)))
}

fn mix(space: MixSpace, method: HueMethod, c1: Srgba, p1: f32, c2: Srgba, p2: f32, alpha_scale: f32) -> Srgba {
    let mut a = to_space(space, c1.rgb);
    let mut b = to_space(space, c2.rgb);
    if let Some(h) = space.hue() {
        // A powerless hue (a grey, or transparent) takes the other color's.
        match (a[h].is_nan(), b[h].is_nan()) {
            (true, true) => (a[h], b[h]) = (0.0, 0.0),
            (true, false) => a[h] = b[h],
            (false, true) => b[h] = a[h],
            _ => {}
        }
        let d = b[h] - a[h];
        match method {
            HueMethod::Shorter if d > 180.0 => a[h] += 360.0,
            HueMethod::Shorter if d < -180.0 => b[h] += 360.0,
            HueMethod::Longer if d > 0.0 && d < 180.0 => a[h] += 360.0,
            HueMethod::Longer if d > -180.0 && d <= 0.0 => b[h] += 360.0,
            HueMethod::Increasing if d < 0.0 => b[h] += 360.0,
            HueMethod::Decreasing if d > 0.0 => a[h] += 360.0,
            _ => {}
        }
    }
    let alpha = c1.alpha * p1 + c2.alpha * p2;
    let mut out = [0.0f32; 3];
    for k in 0..3 {
        out[k] = if Some(k) == space.hue() {
            a[k] * p1 + b[k] * p2
        } else if alpha > 0.0 {
            // Premultiplied.
            (a[k] * c1.alpha * p1 + b[k] * c2.alpha * p2) / alpha
        } else {
            a[k] * p1 + b[k] * p2
        };
    }
    Srgba { rgb: from_space(space, out), alpha: alpha * alpha_scale }
}

const LINEAR_SRGB_TO_XYZ_D65: Mat3 = [
    [0.412_390_8, 0.357_584_33, 0.180_480_79],
    [0.212_639, 0.715_168_7, 0.072_192_32],
    [0.019_330_818, 0.119_194_78, 0.950_532_14],
];

const D65_TO_D50: Mat3 = [
    [1.047_929_8, 0.022_946_793, -0.050_192_23],
    [0.029_627_815, 0.990_434_5, -0.017_073_825],
    [-0.009_243_058, 0.015_055_145, 0.751_874_3],
];

const D50_WHITE: [f32; 3] = [0.964_22, 1.0, 0.825_21];

fn linear_to_srgb(v: f32) -> f32 {
    let a = v.abs();
    let out = if a <= 0.003_130_8 { 12.92 * a } else { 1.055 * a.powf(1.0 / 2.4) - 0.055 };
    out.copysign(v)
}

fn linear(rgb: [f32; 3]) -> [f32; 3] {
    rgb.map(srgb_to_linear)
}

fn encoded(lin: [f32; 3]) -> [f32; 3] {
    lin.map(linear_to_srgb)
}

fn to_polar(l: f32, a: f32, b: f32, powerless: f32) -> [f32; 3] {
    let c = (a * a + b * b).sqrt();
    let h = if c < powerless { f32::NAN } else { b.atan2(a).to_degrees().rem_euclid(360.0) };
    [l, c, h]
}

fn from_polar(v: [f32; 3]) -> (f32, f32, f32) {
    let (a, b) = polar(v[1], v[2]);
    (v[0], a, b)
}

fn xyz_d50_to_lab(xyz: [f32; 3]) -> [f32; 3] {
    const EPS: f32 = 216.0 / 24389.0;
    const KAPPA: f32 = 24389.0 / 27.0;
    let f = |i: usize| {
        let v = xyz[i] / D50_WHITE[i];
        if v > EPS { v.cbrt() } else { (KAPPA * v + 16.0) / 116.0 }
    };
    let (fx, fy, fz) = (f(0), f(1), f(2));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

fn linear_srgb_to_oklab(c: [f32; 3]) -> [f32; 3] {
    let l = (0.412_221_47 * c[0] + 0.536_332_54 * c[1] + 0.051_445_995 * c[2]).cbrt();
    let m = (0.211_903_5 * c[0] + 0.680_699_5 * c[1] + 0.107_396_96 * c[2]).cbrt();
    let s = (0.088_302_46 * c[0] + 0.281_718_85 * c[1] + 0.629_978_7 * c[2]).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn rgb_to_hsl(rgb: [f32; 3]) -> [f32; 3] {
    let (max, min) = (rgb[0].max(rgb[1]).max(rgb[2]), rgb[0].min(rgb[1]).min(rgb[2]));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d.abs() < 1e-6 {
        return [f32::NAN, 0.0, l];
    }
    let s = if l == 0.0 || l == 1.0 { 0.0 } else { (max - l) / l.min(1.0 - l) };
    [rgb_hue(rgb, max, d), s, l]
}

fn rgb_to_hwb(rgb: [f32; 3]) -> [f32; 3] {
    let (max, min) = (rgb[0].max(rgb[1]).max(rgb[2]), rgb[0].min(rgb[1]).min(rgb[2]));
    let d = max - min;
    let h = if d.abs() < 1e-6 { f32::NAN } else { rgb_hue(rgb, max, d) };
    [h, min, 1.0 - max]
}

fn rgb_hue(rgb: [f32; 3], max: f32, d: f32) -> f32 {
    let [r, g, b] = rgb;
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h * 60.0
}

/// Gamma-encoded sRGB into `space`; a powerless hue is NaN.
fn to_space(space: MixSpace, rgb: [f32; 3]) -> [f32; 3] {
    let xyz65 = || mul(&LINEAR_SRGB_TO_XYZ_D65, linear(rgb));
    match space {
        MixSpace::Srgb => rgb,
        MixSpace::SrgbLinear => linear(rgb),
        MixSpace::XyzD65 => xyz65(),
        MixSpace::XyzD50 => mul(&D65_TO_D50, xyz65()),
        MixSpace::Lab => xyz_d50_to_lab(mul(&D65_TO_D50, xyz65())),
        MixSpace::Lch => {
            let [l, a, b] = xyz_d50_to_lab(mul(&D65_TO_D50, xyz65()));
            // f32 leaves white at chroma ~0.016 through the D50 conversion.
            to_polar(l, a, b, 0.05)
        }
        MixSpace::Oklab => linear_srgb_to_oklab(linear(rgb)),
        MixSpace::Oklch => {
            let [l, a, b] = linear_srgb_to_oklab(linear(rgb));
            to_polar(l, a, b, 0.000_04)
        }
        MixSpace::Hsl => rgb_to_hsl(rgb),
        MixSpace::Hwb => rgb_to_hwb(rgb),
    }
}

/// `space` back to gamma-encoded sRGB.
fn from_space(space: MixSpace, v: [f32; 3]) -> [f32; 3] {
    match space {
        MixSpace::Srgb => v,
        MixSpace::SrgbLinear => encoded(v),
        MixSpace::XyzD65 => encoded(mul(&XYZ_D65_TO_LINEAR_SRGB, v)),
        MixSpace::XyzD50 => encoded(mul(&XYZ_D65_TO_LINEAR_SRGB, mul(&D50_TO_D65, v))),
        MixSpace::Lab => encoded(lab_to_linear_srgb(v[0], v[1], v[2])),
        MixSpace::Lch => {
            let (l, a, b) = from_polar(v);
            encoded(lab_to_linear_srgb(l, a, b))
        }
        MixSpace::Oklab => encoded(oklab_to_linear_srgb(v[0], v[1], v[2])),
        MixSpace::Oklch => {
            let (l, a, b) = from_polar(v);
            encoded(oklab_to_linear_srgb(l, a, b))
        }
        MixSpace::Hsl => {
            let (r, g, b) = cssparser_color::hsl_to_rgb((v[0].rem_euclid(360.0)) / 360.0, v[1], v[2]);
            [r, g, b]
        }
        MixSpace::Hwb => {
            let (r, g, b) = cssparser_color::hwb_to_rgb((v[0].rem_euclid(360.0)) / 360.0, v[1], v[2]);
            [r, g, b]
        }
    }
}

pub fn argb_to_css(argb: u32) -> String {
    let a = argb >> 24;
    let (r, g, b) = ((argb >> 16) & 0xff, (argb >> 8) & 0xff, argb & 0xff);
    if a == 255 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        let alpha = (a as f32 / 255.0 * 1000.0).round() / 1000.0;
        format!("rgba({r}, {g}, {b}, {alpha})")
    }
}

pub fn color_to_css(color: CssColor) -> String {
    match color {
        CssColor::Argb(v) => argb_to_css(v),
        CssColor::CurrentColor => "currentcolor".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argb(s: &str) -> u32 {
        parse_color_str(s).expect(s).argb()
    }

    #[test]
    fn legacy_and_named() {
        assert_eq!(argb("red"), 0xffff0000);
        assert_eq!(argb("rebeccapurple"), 0xff663399);
        assert_eq!(argb("#0f08"), 0x8800ff00);
        assert_eq!(argb("rgb(10 20 30 / 50%)"), 0x800a141e);
        assert_eq!(argb("rgba(10, 20, 30, 0.5)"), 0x800a141e);
        assert_eq!(argb("transparent"), 0);
        assert_eq!(parse_color_str("currentColor"), Some(CssColor::CurrentColor));
        assert_eq!(parse_color_str("nope"), None);
        assert_eq!(parse_color_str("red blue"), None);
    }

    #[test]
    fn hsl_hwb() {
        assert_eq!(argb("hsl(120 100% 50%)"), 0xff00ff00);
        assert_eq!(argb("hsl(-120deg, 100%, 50%)"), 0xff0000ff);
        assert_eq!(argb("hwb(0 0% 0%)"), 0xffff0000);
        assert_eq!(argb("hwb(0 20% 30%)"), 0xffb33333);
    }

    #[test]
    fn modern_spaces_match_chrome() {
        assert_eq!(argb("oklch(62.8% 0.2577 29.23)"), 0xffff0000);
        assert_eq!(argb("oklab(0 0 0)"), 0xff000000);
        assert_eq!(argb("lab(100 0 0)"), 0xffffffff);
        assert_eq!(argb("lch(54.29 106.84 40.85)"), 0xffff0000);
        assert_eq!(argb("color(srgb 1 0 0 / 0.5)"), 0x80ff0000);
        assert_eq!(argb("color(srgb-linear 0.2159 0.2159 0.2159)"), 0xff808080);
        assert_eq!(argb("color(display-p3 1 0 0)") & 0x00ff0000, 0x00ff0000);
        assert_eq!(argb("color(xyz 0.9505 1 1.089)"), 0xffffffff);
    }

    #[test]
    fn color_mix() {
        // Chrome's canvas fill of the same values.
        assert_eq!(argb("color-mix(in srgb, red, blue)"), 0xff800080);
        assert_eq!(argb("color-mix(in srgb, red 30%, blue)"), 0xff4d00b3);
        assert_eq!(argb("color-mix(in srgb, 30% red, blue)"), 0xff4d00b3);
        assert_eq!(argb("color-mix(in srgb, red 20%, blue 20%)"), 0x66800080, "a sum under 100% scales alpha");
        assert_eq!(argb("color-mix(in oklch, #000 4%, transparent)"), 0x0a000000, "transparent mixes premultiplied");
        assert_eq!(argb("color-mix(in srgb-linear, red, blue)"), 0xffbc00bc);
        assert_eq!(argb("color-mix(in hsl, red, blue)"), 0xffff00ff, "shorter hue goes through magenta");
        assert_eq!(argb("color-mix(in hsl longer hue, red, blue)"), 0xff00ff00);
        assert_eq!(argb("color-mix(in srgb, color-mix(in srgb, red, blue), white)"), 0xffbf80bf, "nested");
        for (css, chrome) in [
            ("color-mix(in oklch, red, blue)", 0xffba00c2u32),
            ("color-mix(in oklab, red 25%, white)", 0xffffd1c8),
            ("color-mix(in lch, red, white)", 0xffff9f80),
            ("color-mix(in lab, red, blue)", 0xffc10088),
            ("color-mix(in hwb, red, lime)", 0xffffff00),
            ("color-mix(in xyz, red, blue)", 0xffbc00bc),
            ("color-mix(in xyz-d50, red, blue)", 0xffbc00bc),
            ("color-mix(in oklch, white, black)", 0xff636363),
        ] {
            let got = argb(css);
            let near = (0..4).all(|k| ((got >> (k * 8)) & 0xff).abs_diff((chrome >> (k * 8)) & 0xff) <= 1);
            assert!(near, "{css}: {got:08x} vs Chrome {chrome:08x}");
        }
        assert_eq!(argb("COLOR-MIX(in SRGB, red, blue)"), 0xff800080);
        assert!(parse_color_str("color-mix(in srgb, red 0%, blue 0%)").is_none());
        assert!(parse_color_str("color-mix(in srgb, red 120%, blue)").is_none());
        assert!(parse_color_str("color-mix(in srgb, currentColor, blue)").is_none());
        assert!(parse_color_str("color-mix(in nowhere, red, blue)").is_none());
        assert!(parse_color_str("color-mix(red, blue)").is_none());
        let deep = format!("{}red{}", "color-mix(in srgb, ".repeat(40), ", white)".repeat(40));
        assert!(parse_color_str(&deep).is_none());
        let ok = format!("{}red{}", "color-mix(in srgb, ".repeat(10), ", red)".repeat(10));
        assert_eq!(argb(&ok), 0xffff0000);
    }

    #[test]
    fn serialize() {
        assert_eq!(argb_to_css(0xff0a141e), "#0a141e");
        assert_eq!(argb_to_css(0x800a141e), "rgba(10, 20, 30, 0.502)");
    }
}
