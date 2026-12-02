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

pub fn parse_color<'i>(input: &mut Parser<'i, '_>) -> Result<CssColor, ParseError<'i, ()>> {
    let color = Color::parse(input)?;
    Ok(to_css_color(&color))
}

pub fn parse_color_str(value: &str) -> Option<CssColor> {
    let mut input = ParserInput::new(value);
    let mut parser = Parser::new(&mut input);
    parser
        .parse_entirely(|p| parse_color(p))
        .ok()
}

fn to_css_color(color: &Color) -> CssColor {
    let (r, g, b, a) = match color {
        Color::CurrentColor => return CssColor::CurrentColor,
        Color::Rgba(c) => {
            return CssColor::Argb(pack_u8(c.red, c.green, c.blue, c.alpha));
        }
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
    CssColor::Argb(pack_f32(r, g, b, a.unwrap_or(1.0)))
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
    fn serialize() {
        assert_eq!(argb_to_css(0xff0a141e), "#0a141e");
        assert_eq!(argb_to_css(0x800a141e), "rgba(10, 20, 30, 0.502)");
    }
}
