//! What a snapshot or a drawing context records, and drawing it on a system canvas.

use crate::gdk::{Texture, RGBA};
use crate::graphene::{Matrix, Rect};
use crate::gsk::RoundedRect;
use crate::sys::*;
use std::ptr;
use std::rc::Rc;

macro_rules! handle {
    ($name:ident, $raw:ident, $destroy:ident) => {
        pub(crate) struct $name(pub(crate) *mut $raw);
        impl Drop for $name {
            fn drop(&mut self) {
                unsafe { $destroy(self.0) };
            }
        }
    };
}

handle!(Path, OH_Drawing_Path, OH_Drawing_PathDestroy);
handle!(
    Shader,
    OH_Drawing_ShaderEffect,
    OH_Drawing_ShaderEffectDestroy
);
handle!(Brush, OH_Drawing_Brush, OH_Drawing_BrushDestroy);
handle!(Pen, OH_Drawing_Pen, OH_Drawing_PenDestroy);
handle!(RawRect, OH_Drawing_Rect, OH_Drawing_RectDestroy);
handle!(RawRound, OH_Drawing_RoundRect, OH_Drawing_RoundRectDestroy);
handle!(RawMatrix, OH_Drawing_Matrix, OH_Drawing_MatrixDestroy);
handle!(
    Sampling,
    OH_Drawing_SamplingOptions,
    OH_Drawing_SamplingOptionsDestroy
);
handle!(Image, OH_Drawing_Image, OH_Drawing_ImageDestroy);
handle!(Filter, OH_Drawing_Filter, OH_Drawing_FilterDestroy);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlendMode {
    Default,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

impl BlendMode {
    pub(crate) fn raw(self) -> OH_Drawing_BlendMode {
        match self {
            BlendMode::Default => BLEND_MODE_SRC_OVER,
            BlendMode::Multiply => BLEND_MODE_MULTIPLY,
            BlendMode::Screen => BLEND_MODE_SCREEN,
            BlendMode::Overlay => BLEND_MODE_OVERLAY,
            BlendMode::Darken => BLEND_MODE_DARKEN,
            BlendMode::Lighten => BLEND_MODE_LIGHTEN,
            BlendMode::ColorDodge => BLEND_MODE_COLOR_DODGE,
            BlendMode::ColorBurn => BLEND_MODE_COLOR_BURN,
            BlendMode::HardLight => BLEND_MODE_HARD_LIGHT,
            BlendMode::SoftLight => BLEND_MODE_SOFT_LIGHT,
            BlendMode::Difference => BLEND_MODE_DIFFERENCE,
            BlendMode::Exclusion => BLEND_MODE_EXCLUSION,
            BlendMode::Hue => BLEND_MODE_HUE,
            BlendMode::Saturation => BLEND_MODE_SATURATION,
            BlendMode::Color => BLEND_MODE_COLOR,
            BlendMode::Luminosity => BLEND_MODE_LUMINOSITY,
        }
    }
}

pub(crate) fn raw_rect(r: &Rect) -> RawRect {
    RawRect(unsafe { OH_Drawing_RectCreate(r.x(), r.y(), r.right(), r.bottom()) })
}

pub(crate) fn raw_matrix(m: &[f32; 9]) -> RawMatrix {
    unsafe {
        let out = OH_Drawing_MatrixCreate();
        OH_Drawing_MatrixSetMatrix(out, m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8]);
        RawMatrix(out)
    }
}

fn raw_round(r: &RoundedRect) -> RawRound {
    unsafe {
        let out = OH_Drawing_RoundRectCreate(raw_rect(r.bounds()).0, 0.0, 0.0);
        let places = [
            CORNER_POS_TOP_LEFT,
            CORNER_POS_TOP_RIGHT,
            CORNER_POS_BOTTOM_RIGHT,
            CORNER_POS_BOTTOM_LEFT,
        ];
        for (place, corner) in places.into_iter().zip(r.corner()) {
            OH_Drawing_RoundRectSetCorner(
                out,
                place,
                OH_Drawing_Point2D {
                    x: corner.width(),
                    y: corner.height(),
                },
            );
        }
        RawRound(out)
    }
}

pub(crate) fn sampling() -> Sampling {
    Sampling(unsafe { OH_Drawing_SamplingOptionsCreate(FILTER_MODE_LINEAR, MIPMAP_MODE_LINEAR) })
}

impl Clone for Path {
    fn clone(&self) -> Self {
        Path(unsafe { OH_Drawing_PathCopy(self.0) })
    }
}

impl Path {
    pub fn new() -> Path {
        Path(unsafe { OH_Drawing_PathCreate() })
    }
    pub fn set_even_odd(&self, even_odd: bool) {
        let kind = if even_odd {
            PATH_FILL_TYPE_EVEN_ODD
        } else {
            PATH_FILL_TYPE_WINDING
        };
        unsafe { OH_Drawing_PathSetFillType(self.0, kind) };
    }
    pub fn add_rounded(&self, r: &RoundedRect) {
        unsafe { OH_Drawing_PathAddRoundRect(self.0, raw_round(r).0, PATH_DIRECTION_CW) };
    }
    pub fn transform(&self, m: &[f32; 9]) {
        unsafe { OH_Drawing_PathTransform(self.0, raw_matrix(m).0) };
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        unsafe { OH_Drawing_PathContains(self.0, x, y) }
    }
    pub fn ring(outer: &RoundedRect, inner: &RoundedRect) -> Path {
        let path = Path::new();
        path.set_even_odd(true);
        path.add_rounded(outer);
        path.add_rounded(inner);
        path
    }
}

#[derive(Clone)]
pub(crate) struct Paint {
    pub color: u32,
    pub shader: Option<Rc<Shader>>,
    pub blend: OH_Drawing_BlendMode,
    pub blur: f32,
}

impl Paint {
    pub fn color(color: &RGBA) -> Paint {
        Paint {
            color: color.argb(),
            shader: None,
            blend: BLEND_MODE_SRC_OVER,
            blur: 0.0,
        }
    }

    fn brush(&self) -> Brush {
        unsafe {
            let brush = OH_Drawing_BrushCreate();
            OH_Drawing_BrushSetAntiAlias(brush, true);
            OH_Drawing_BrushSetColor(brush, self.color);
            OH_Drawing_BrushSetBlendMode(brush, self.blend);
            if let Some(shader) = &self.shader {
                OH_Drawing_BrushSetShaderEffect(brush, shader.0);
            }
            if self.blur > 0.0 {
                let blur = OH_Drawing_MaskFilterCreateBlur(BLUR_NORMAL, self.blur, true);
                let filter = Filter(OH_Drawing_FilterCreate());
                OH_Drawing_FilterSetMaskFilter(filter.0, blur);
                OH_Drawing_BrushSetFilter(brush, filter.0);
                OH_Drawing_MaskFilterDestroy(blur);
            }
            Brush(brush)
        }
    }
}

#[derive(Clone)]
pub(crate) struct Stroke {
    pub width: f32,
    pub miter: f32,
    pub cap: OH_Drawing_PenLineCapStyle,
    pub join: OH_Drawing_PenLineJoinStyle,
    pub dashes: Vec<f32>,
    pub phase: f32,
}

impl Stroke {
    fn pen(&self, paint: &Paint) -> Pen {
        unsafe {
            let pen = OH_Drawing_PenCreate();
            OH_Drawing_PenSetAntiAlias(pen, true);
            OH_Drawing_PenSetColor(pen, paint.color);
            OH_Drawing_PenSetBlendMode(pen, paint.blend);
            OH_Drawing_PenSetWidth(pen, self.width);
            OH_Drawing_PenSetMiterLimit(pen, self.miter);
            OH_Drawing_PenSetCap(pen, self.cap);
            OH_Drawing_PenSetJoin(pen, self.join);
            if let Some(shader) = &paint.shader {
                OH_Drawing_PenSetShaderEffect(pen, shader.0);
            }
            if !self.dashes.is_empty() {
                let mut dashes = self.dashes.clone();
                let effect = OH_Drawing_CreateDashPathEffect(
                    dashes.as_mut_ptr(),
                    dashes.len() as i32,
                    self.phase,
                );
                OH_Drawing_PenSetPathEffect(pen, effect);
                OH_Drawing_PathEffectDestroy(effect);
            }
            Pen(pen)
        }
    }
}

/// How what follows is put together with what is under it.
#[derive(Clone, Default)]
pub(crate) struct Layer {
    pub alpha: Option<f32>,
    pub blend: Option<OH_Drawing_BlendMode>,
    /// Row-major, of red, green, blue and alpha.
    pub matrix: Option<[f32; 20]>,
    pub blur: f32,
}

impl Layer {
    fn brush(&self) -> Brush {
        unsafe {
            let brush = OH_Drawing_BrushCreate();
            if let Some(alpha) = self.alpha {
                OH_Drawing_BrushSetAlpha(brush, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            if let Some(blend) = self.blend {
                OH_Drawing_BrushSetBlendMode(brush, blend);
            }
            if self.matrix.is_some() || self.blur > 0.0 {
                let filter = Filter(OH_Drawing_FilterCreate());
                if let Some(matrix) = &self.matrix {
                    let color = OH_Drawing_ColorFilterCreateMatrix(matrix.as_ptr());
                    OH_Drawing_FilterSetColorFilter(filter.0, color);
                    OH_Drawing_ColorFilterDestroy(color);
                }
                if self.blur > 0.0 {
                    let blur = OH_Drawing_ImageFilterCreateBlur(
                        self.blur,
                        self.blur,
                        DECAL,
                        ptr::null_mut(),
                    );
                    OH_Drawing_FilterSetImageFilter(filter.0, blur);
                    OH_Drawing_ImageFilterDestroy(blur);
                }
                OH_Drawing_BrushSetFilter(brush, filter.0);
            }
            Brush(brush)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Backdrop {
    pub sigma: f32,
    pub corners: [f32; 4],
}

#[derive(Clone)]
pub(crate) enum Op {
    Save,
    Restore,
    Concat([f32; 9]),
    ClipRect(Rect),
    ClipRounded(RoundedRect),
    ClipOut(RoundedRect),
    ClipPath(Rc<Path>),
    Layer(Layer),
    Rect(Rect, Paint),
    Rounded(RoundedRect, Paint),
    Fill(Rc<Path>, Paint),
    Stroke(Rc<Path>, Stroke, Paint),
    Texture(Texture, Rect),
    List(Rc<Vec<Op>>),
    Draw(Rc<dyn Fn(&Canvas)>),
    /// Drawn by its own node.
    Child(crate::widget::Widget),
    Backdrop(Backdrop),
}

pub(crate) struct Canvas {
    pub raw: *mut OH_Drawing_Canvas,
    is_owned: bool,
}

impl Drop for Canvas {
    fn drop(&mut self) {
        if self.is_owned {
            unsafe { OH_Drawing_CanvasDestroy(self.raw) };
        }
    }
}

impl Canvas {
    pub fn borrowed(raw: *mut OH_Drawing_Canvas) -> Canvas {
        Canvas {
            raw,
            is_owned: false,
        }
    }
    pub fn save(&self) {
        unsafe { OH_Drawing_CanvasSave(self.raw) };
    }
    pub fn restore(&self) {
        unsafe { OH_Drawing_CanvasRestore(self.raw) };
    }
    pub fn translate(&self, x: f32, y: f32) {
        unsafe { OH_Drawing_CanvasTranslate(self.raw, x, y) };
    }
    pub fn scale(&self, x: f32, y: f32) {
        unsafe { OH_Drawing_CanvasScale(self.raw, x, y) };
    }
    fn concat(&self, m: &[f32; 9]) {
        match *m {
            [1.0, 0.0, x, 0.0, 1.0, y, 0.0, 0.0, 1.0] => self.translate(x, y),
            _ => unsafe { OH_Drawing_CanvasConcatMatrix(self.raw, raw_matrix(m).0) },
        }
    }
    fn with_brush(&self, brush: &Brush, draw: impl FnOnce()) {
        unsafe { OH_Drawing_CanvasAttachBrush(self.raw, brush.0) };
        draw();
        unsafe { OH_Drawing_CanvasDetachBrush(self.raw) };
    }
}

pub(crate) fn draw(ops: &[Op], canvas: &Canvas) {
    let raw = canvas.raw;
    for op in ops {
        unsafe {
            match op {
                Op::Save => canvas.save(),
                Op::Restore => canvas.restore(),
                Op::Concat(m) => canvas.concat(m),
                Op::ClipRect(r) => OH_Drawing_CanvasClipRect(raw, raw_rect(r).0, INTERSECT, true),
                Op::ClipRounded(r) => {
                    OH_Drawing_CanvasClipRoundRect(raw, raw_round(r).0, INTERSECT, true)
                }
                Op::ClipOut(r) => {
                    OH_Drawing_CanvasClipRoundRect(raw, raw_round(r).0, DIFFERENCE, true)
                }
                Op::ClipPath(p) => OH_Drawing_CanvasClipPath(raw, p.0, INTERSECT, true),
                Op::Layer(l) => OH_Drawing_CanvasSaveLayer(raw, ptr::null(), l.brush().0),
                Op::Rect(r, p) => {
                    canvas.with_brush(&p.brush(), || OH_Drawing_CanvasDrawRect(raw, raw_rect(r).0))
                }
                Op::Rounded(r, p) => canvas.with_brush(&p.brush(), || {
                    OH_Drawing_CanvasDrawRoundRect(raw, raw_round(r).0)
                }),
                Op::Fill(path, p) => {
                    canvas.with_brush(&p.brush(), || OH_Drawing_CanvasDrawPath(raw, path.0))
                }
                Op::Stroke(path, s, p) => {
                    let pen = s.pen(p);
                    OH_Drawing_CanvasAttachPen(raw, pen.0);
                    OH_Drawing_CanvasDrawPath(raw, path.0);
                    OH_Drawing_CanvasDetachPen(raw);
                }
                Op::Texture(t, r) => t.draw(canvas, r),
                Op::List(ops) => draw(ops, canvas),
                Op::Draw(f) => f(canvas),
                Op::Child(_) | Op::Backdrop(_) => {}
            }
        }
    }
}

pub(crate) struct Bitmap {
    pub raw: *mut OH_Drawing_Bitmap,
    pub width: i32,
    pub height: i32,
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe { OH_Drawing_BitmapDestroy(self.raw) };
    }
}

impl Bitmap {
    pub fn new(width: i32, height: i32) -> Rc<Bitmap> {
        unsafe {
            let raw = OH_Drawing_BitmapCreate();
            let format = OH_Drawing_BitmapFormat {
                colorFormat: COLOR_FORMAT_BGRA_8888,
                alphaFormat: ALPHA_FORMAT_PREMUL,
            };
            OH_Drawing_BitmapBuild(raw, width.max(1) as u32, height.max(1) as u32, &format);
            let out = Bitmap {
                raw,
                width: width.max(1),
                height: height.max(1),
            };
            ptr::write_bytes(OH_Drawing_BitmapGetPixels(raw) as *mut u8, 0, out.len());
            Rc::new(out)
        }
    }

    pub fn stride(&self) -> usize {
        self.width as usize * 4
    }

    pub fn len(&self) -> usize {
        self.stride() * self.height as usize
    }

    pub fn pixels(&self) -> *mut u8 {
        unsafe { OH_Drawing_BitmapGetPixels(self.raw) as *mut u8 }
    }

    pub fn canvas(&self) -> Canvas {
        unsafe {
            let raw = OH_Drawing_CanvasCreate();
            OH_Drawing_CanvasBind(raw, self.raw);
            Canvas {
                raw,
                is_owned: true,
            }
        }
    }

    pub fn shader(&self, tile: OH_Drawing_TileMode, m: &Matrix) -> Rc<Shader> {
        unsafe {
            let image = Image(OH_Drawing_ImageCreate());
            OH_Drawing_ImageBuildFromBitmap(image.0, self.raw);
            Rc::new(Shader(OH_Drawing_ShaderEffectCreateImageShader(
                image.0,
                tile,
                tile,
                sampling().0,
                raw_matrix(&m.flat()).0,
            )))
        }
    }
}

/// Steps between two stops of different opacity, whose colours are to blend as if premultiplied.
const FADE_STEPS: usize = 8;

/// Gradient stops ready for the system: argb colours and their places.
pub(crate) fn stops(given: impl Iterator<Item = (f32, RGBA)>) -> (Vec<u32>, Vec<f32>) {
    let given: Vec<(f32, RGBA)> = given.collect();
    let (mut colors, mut places) = (Vec::new(), Vec::new());
    for (i, (at, color)) in given.iter().enumerate() {
        if i > 0 {
            let (from, before) = &given[i - 1];
            if before.alpha() != color.alpha() && at > from {
                for step in 1..FADE_STEPS {
                    let t = step as f32 / FADE_STEPS as f32;
                    places.push(from + (at - from) * t);
                    colors.push(before.mix(color, t).argb());
                }
            }
        }
        places.push(*at);
        colors.push(color.argb());
    }
    (colors, places)
}

pub(crate) fn linear_shader(
    from: (f32, f32),
    to: (f32, f32),
    stops: &(Vec<u32>, Vec<f32>),
    tile: OH_Drawing_TileMode,
    m: &Matrix,
) -> Rc<Shader> {
    let point = |p: (f32, f32)| OH_Drawing_Point2D { x: p.0, y: p.1 };
    Rc::new(Shader(unsafe {
        OH_Drawing_ShaderEffectCreateLinearGradientWithLocalMatrix(
            &point(from),
            &point(to),
            stops.0.as_ptr(),
            stops.1.as_ptr(),
            stops.0.len() as u32,
            tile,
            raw_matrix(&m.flat()).0,
        )
    }))
}

/// Between two circles, each a centre and a radius.
pub(crate) fn radial_shader(
    from: (f32, f32, f32),
    to: (f32, f32, f32),
    stops: &(Vec<u32>, Vec<f32>),
    tile: OH_Drawing_TileMode,
    m: &Matrix,
) -> Rc<Shader> {
    let point = |p: (f32, f32, f32)| OH_Drawing_Point2D { x: p.0, y: p.1 };
    Rc::new(Shader(unsafe {
        OH_Drawing_ShaderEffectCreateTwoPointConicalGradient(
            &point(from),
            from.2,
            &point(to),
            to.2,
            stops.0.as_ptr(),
            stops.1.as_ptr(),
            stops.0.len() as u32,
            tile,
            raw_matrix(&m.flat()).0,
        )
    }))
}

/// Around the origin, from the right and clockwise.
pub(crate) fn sweep_shader(stops: &(Vec<u32>, Vec<f32>)) -> Rc<Shader> {
    unsafe {
        let center = OH_Drawing_PointCreate(0.0, 0.0);
        let shader = OH_Drawing_ShaderEffectCreateSweepGradient(
            center,
            stops.0.as_ptr(),
            stops.1.as_ptr(),
            stops.0.len() as u32,
            CLAMP,
        );
        OH_Drawing_PointDestroy(center);
        Rc::new(Shader(shader))
    }
}
