//! Visual CSS resolved in TS (Windows' Css class), painted by paint.rs.

use mason_core::css::filter::LengthBasis;
use mason_core::css::transform::{affine, TransformFn};
use gtk::{graphene, gsk};
use serde_json::Value;

#[derive(Clone, Debug, Default)]
pub struct Stop {
    pub offset: f32,
    pub argb: u32,
}

#[derive(Clone, Debug)]
pub enum Image {
    /// CSS angle in degrees; `corner` is a `to <corner>` direction (sign per axis).
    Linear {
        angle: f32,
        corner: Option<(f32, f32)>,
        stops: Vec<Stop>,
        lengths: StopLengths,
        repeating: bool,
    },
    /// Center and radii as fractions of the box.
    Radial {
        center: (f32, f32),
        radius: (f32, f32),
        stops: Vec<Stop>,
        lengths: StopLengths,
        repeating: bool,
    },
    Conic {
        angle: f32,
        center: (f32, f32),
        stops: Vec<Stop>,
    },
    Url {
        src: String,
    },
    Gradient(Box<mason_core::css::background::Gradient>),
}

/// px plus a percentage of what it resolves against.
#[derive(Clone, Copy, Debug, Default)]
pub struct Len {
    pub px: f32,
    pub pct: f32,
}

impl Len {
    pub fn resolve(self, basis: f32) -> f32 {
        self.px + self.pct / 100.0 * basis
    }
}

#[derive(Clone, Debug, Default)]
pub enum LayerSize {
    #[default]
    Auto,
    Cover,
    Contain,
    Explicit(Option<Len>, Option<Len>),
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub image: Option<Image>,
    pub size: LayerSize,
    pub position: (Len, Len),
    /// 0 repeat, 1 no-repeat, 2 space, 3 round, per axis.
    pub repeat: (u8, u8),
    /// 0 border-box, 1 padding-box, 2 content-box.
    pub origin: u8,
    /// as origin, 4 text.
    pub clip: u8,
    /// Index into the core's `BLEND_MODES`.
    pub blend: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct Shadow {
    pub inset: bool,
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub spread: f32,
    pub argb: u32,
}

#[derive(Clone, Debug)]
pub enum Filter {
    /// 4x5 row-major color matrix (SVG feColorMatrix).
    Matrix([f32; 20]),
    Blur(f32),
    DropShadow {
        dx: f32,
        dy: f32,
        sigma: f32,
        argb: u32,
    },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Transforms {
    pub scale: (f64, f64),
    pub angle: f64,
    pub translate: (f64, f64),
    /// Origin as fractions of the box.
    pub origin: (f64, f64),
}

#[derive(Default)]
pub struct CssState {
    /// A single brush painted over the background color (ApplyLinearGradient & co).
    pub brush: Option<Image>,
    pub brush_fit: i32,
    pub brush_align: (i32, i32),
    pub layers: Vec<Layer>,
    pub shadows: Vec<Shadow>,
    /// None takes the nearest ancestor's.
    pub text_shadows: Option<Vec<Shadow>>,
    pub filters: Vec<Filter>,
    pub backdrop: Vec<Filter>,
    #[cfg(target_env = "ohos")]
    pub system_backdrop: bool,
    #[cfg(target_env = "ohos")]
    pub drawn_backdrop: bool,
    /// 2D affine matrix [a, b, c, d, tx, ty].
    pub matrix: Option<[f64; 6]>,
    /// What `matrix` is made of: its percentages are of the box.
    pub functions: Vec<TransformFn>,
    pub basis: Option<LengthBasis>,
    pub matrix_origin: (f64, f64),
    pub transforms: Option<Transforms>,
    pub mask: Option<crate::mask::MaskSpec>,
    pub border_image: Option<crate::mask::NineSlice>,
}

impl CssState {
    /// The transform a parent applies when it allocates this element, around its origin.
    pub fn transform(&self, width: f32, height: f32) -> Option<gsk::Transform> {
        if let Some(mut m) = self.matrix {
            if let Some(basis) = &self.basis {
                m = affine(&self.functions, basis, (width, height)).map(f64::from);
            }
            let (ox, oy) = (
                self.matrix_origin.0 as f32 * width,
                self.matrix_origin.1 as f32 * height,
            );
            let t = gsk::Transform::new()
                .translate(&graphene::Point::new(ox, oy))
                .transform(transform_2d(&m).as_ref())
                .translate(&graphene::Point::new(-ox, -oy));
            return Some(t);
        }
        let t = self.transforms?;
        if t.angle == 0.0 && t.scale == (1.0, 1.0) && t.translate == (0.0, 0.0) {
            return None;
        }
        let (ox, oy) = (t.origin.0 as f32 * width, t.origin.1 as f32 * height);
        let mut out = gsk::Transform::new().translate(&graphene::Point::new(
            t.translate.0 as f32 + ox,
            t.translate.1 as f32 + oy,
        ));
        if t.angle != 0.0 {
            out = out.rotate(t.angle as f32);
        }
        if t.scale != (1.0, 1.0) {
            out = out.scale(t.scale.0 as f32, t.scale.1 as f32);
        }
        Some(out.translate(&graphene::Point::new(-ox, -oy)))
    }
}

/// A transform made from a matrix counts as 3D, which GTK's software renderer doesn't draw. One
/// that is parsed doesn't.
pub fn transform_2d(m: &[f64; 6]) -> Option<gsk::Transform> {
    let [a, b, c, d, x, y] = m;
    gsk::Transform::parse(&format!("matrix({a:.9}, {b:.9}, {c:.9}, {d:.9}, {x:.9}, {y:.9})")).ok()
}

/// `offset:argb,offset:argb` (offsets 0-1).
pub fn parse_stops(spec: &str) -> Vec<Stop> {
    spec.split(',')
        .filter_map(|pair| {
            let (o, c) = pair.split_once(':')?;
            Some(Stop {
                offset: o.trim().parse().ok()?,
                argb: c.trim().parse::<f64>().ok()? as u32,
            })
        })
        .collect()
}

fn f(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.0) as f32
}

#[allow(dead_code)]
fn len_of(v: &Value) -> Option<Len> {
    let a = v.as_array()?;
    Some(Len {
        px: f(a.first()?),
        pct: a.get(1).map_or(0.0, f),
    })
}

/// Stop positions as given (`p`: fraction, `l`: px; NaN for neither), resolved against the
/// gradient's length when drawn. Empty when every stop came as a fraction.
#[derive(Clone, Debug, Default)]
pub struct StopLengths {
    pub pct: Vec<f32>,
    pub px: Vec<f32>,
}

/// The stops on a gradient line `length` px long, as a ramp over `from..to` of it (fractions):
/// the repeated period for a repeating gradient, else at least 0..1.
pub fn ramp(
    stops: &[Stop],
    lengths: &StopLengths,
    length: f32,
    repeating: bool,
) -> (f32, f32, Vec<Stop>) {
    let n = stops.len();
    let mut at: Vec<f32> = stops.iter().map(|s| s.offset).collect();
    if !lengths.px.is_empty() {
        let mut anchor: Option<usize> = None;
        for i in 0..n {
            let mut given = if !lengths.px[i].is_nan() {
                if length > 0.0 {
                    lengths.px[i] / length
                } else {
                    0.0
                }
            } else {
                lengths.pct[i]
            };
            if given.is_nan() {
                if i == 0 {
                    given = 0.0;
                } else if i + 1 == n {
                    given = 1.0;
                } else {
                    continue;
                }
            }
            let pos = anchor.map_or(given, |a| given.max(at[a]));
            at[i] = pos;
            if let Some(a) = anchor {
                for k in a + 1..i {
                    at[k] = at[a] + (pos - at[a]) * (k - a) as f32 / (i - a) as f32;
                }
            }
            anchor = Some(i);
        }
    }
    let (first, last) = (
        at.first().copied().unwrap_or(0.0),
        at.last().copied().unwrap_or(1.0),
    );
    let wrap = repeating && last - first > 1e-4;
    let (from, to) = if wrap {
        (first, last)
    } else {
        (first.min(0.0), last.max(1.0))
    };
    let span = to - from;
    let out = stops
        .iter()
        .zip(at)
        .map(|(s, p)| Stop {
            offset: (p - from) / span,
            argb: s.argb,
        })
        .collect();
    (from, to, out)
}

