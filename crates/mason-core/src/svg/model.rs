//! The parsed document: draw ops in the root's user space. Path commands use the flat encoding of
//! [`crate::css::path`].

use super::geometry::{java_max, java_min};

/// Affine `[a, b, c, d, e, f]`: x' = a x + c y + e, y' = b x + d y + f.
pub type Affine = [f32; 6];

/// Bounds as (min x, min y, max x, max y).
pub type Bounds = [f32; 4];

#[derive(Clone, Debug, PartialEq)]
pub enum SvgPaint {
    None,
    /// The element's CSS `color`, supplied when rendering.
    CurrentColor,
    Color(u32),
    /// A gradient in the shape's own user space.
    Gradient(Box<SvgGradient>),
    /// A `<pattern>` tile in the shape's own user space.
    Pattern(Box<SvgPattern>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgSpread {
    Pad,
    Reflect,
    Repeat,
}

/// `offset` in 0..1; `argb` includes stop-opacity. With `current_color` only its alpha is used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvgGradientStop {
    pub offset: f32,
    pub argb: u32,
    pub current_color: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SvgGradient {
    pub radial: bool,
    /// Linear: the gradient vector.
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    /// Radial: the end circle and the focal point.
    pub cx: f32,
    pub cy: f32,
    pub r: f32,
    pub fx: f32,
    pub fy: f32,
    pub stops: Vec<SvgGradientStop>,
    pub spread: SvgSpread,
    /// Gradient space to the shape's user space (bounding-box units and gradientTransform).
    pub transform: Affine,
}

/// A `<pattern>` resolved for one shape: `ops` draw one `width` x `height` tile, and `transform`
/// maps tile space (origin at a tile corner) to the shape's user space.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgPattern {
    pub width: f32,
    pub height: f32,
    pub transform: Affine,
    pub ops: Vec<SvgOp>,
}

/// A `<mask>` resolved for one element: `ops` (root user space) inside `region`, read as luminance or alpha.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgMask {
    pub ops: Vec<SvgOp>,
    pub region: SvgClip,
    pub luminance: bool,
}

/// One clip shape, with the transform to root user space.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgClipPath {
    pub commands: Vec<f32>,
    pub transform: Affine,
    pub even_odd: bool,
}

/// A clip region: the union of its paths.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgClip {
    pub paths: Vec<SvgClipPath>,
}

/// An `<image>`; `width`/`height` `None` means the image's own size.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgImage {
    pub href: String,
    pub x: f32,
    pub y: f32,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub align_x: Option<i8>,
    pub align_y: Option<i8>,
    pub slice: bool,
    pub transform: Affine,
    pub opacity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgLineCap {
    Butt,
    Round,
    Square,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgLineJoin {
    Miter,
    Round,
    Bevel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgTextAnchor {
    Start,
    Middle,
    End,
}

/// The `dominant-baseline` a text's y positions refer to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgBaseline {
    Alphabetic,
    Middle,
    Central,
    Hanging,
    TextTop,
    TextBottom,
    Mathematical,
}

/// A paintable shape in the root's user space (`transform` maps it there).
#[derive(Clone, Debug, PartialEq)]
pub struct SvgShape {
    pub commands: Vec<f32>,
    pub transform: Affine,
    pub fill: SvgPaint,
    pub fill_opacity: f32,
    pub even_odd: bool,
    pub stroke: SvgPaint,
    pub stroke_opacity: f32,
    pub stroke_width: f32,
    pub line_cap: SvgLineCap,
    pub line_join: SvgLineJoin,
    pub miter_limit: f32,
    pub dash_array: Option<Vec<f32>>,
    pub dash_offset: f32,
}

impl SvgShape {
    pub fn has_fill(&self) -> bool {
        self.fill != SvgPaint::None && self.fill_opacity > 0.0
    }

    pub fn has_stroke(&self) -> bool {
        self.stroke != SvgPaint::None && self.stroke_opacity > 0.0 && self.stroke_width > 0.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SvgOp {
    Shape(SvgShape),
    /// Ops until the matching `EndGroup` composite as one layer at this opacity.
    BeginGroup(f32),
    EndGroup,
    /// Ops until the matching `EndClip` are clipped to this region.
    BeginClip(SvgClip),
    EndClip,
    Image(SvgImage),
    /// `content` drawn through `mask`.
    Masked {
        mask: SvgMask,
        content: Vec<SvgOp>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct SvgDocument {
    /// Intrinsic size in CSS px.
    pub width: f32,
    pub height: f32,
    /// x, y, width, height; `None` without a (valid) viewBox.
    pub view_box: Option<[f32; 4]>,
    /// `None` = `none`, else xMin/xMid/xMax for x and y as -1/0/1 fractions of the slack.
    pub align_x: Option<i8>,
    pub align_y: Option<i8>,
    pub slice: bool,
    pub ops: Vec<SvgOp>,
    /// Some paint still needs the element's CSS `color`.
    pub uses_current_color: bool,
}

impl SvgDocument {
    /// The top-level shapes, in order.
    pub fn shapes(&self) -> impl Iterator<Item = &SvgShape> {
        self.ops.iter().filter_map(|op| match op {
            SvgOp::Shape(s) => Some(s),
            _ => None,
        })
    }

    /// The affine that maps root user space onto an `out_w` x `out_h` viewport.
    pub fn viewport_transform(&self, out_w: f32, out_h: f32) -> Affine {
        match &self.view_box {
            None => [out_w / self.width, 0.0, 0.0, out_h / self.height, 0.0, 0.0],
            Some(vb) => view_box_transform(vb, self.align_x, self.align_y, self.slice, out_w, out_h),
        }
    }
}

/// Maps viewBox `vb` (x, y, w, h) onto an `out_w` x `out_h` viewport per preserveAspectRatio.
pub fn view_box_transform(vb: &[f32; 4], align_x: Option<i8>, align_y: Option<i8>, slice: bool, out_w: f32, out_h: f32) -> Affine {
    let sx = out_w / vb[2];
    let sy = out_h / vb[3];
    let (Some(ax), Some(ay)) = (align_x, align_y) else {
        return [sx, 0.0, 0.0, sy, 0.0 - vb[0] * sx, 0.0 - vb[1] * sy];
    };
    let s = if slice { java_max(sx, sy) } else { java_min(sx, sy) };
    let mut tx = 0.0 - vb[0] * s;
    let mut ty = 0.0 - vb[1] * s;
    tx += (out_w - vb[2] * s) * (ax as i32 + 1) as f32 / 2.0;
    ty += (out_h - vb[3] * s) * (ay as i32 + 1) as f32 / 2.0;
    [s, 0.0, 0.0, s, tx, ty]
}
