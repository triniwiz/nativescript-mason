//! Path drawing into pixels, or into a snapshot.

use crate::graphene::{Matrix as Matrix4, Rect};
use crate::ops::{self, Bitmap, Layer, Op, Paint, Path, Shader, Stroke};
use crate::snapshot::Snapshot;
use crate::sys::*;
use std::cell::{Cell, RefCell};
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

type Result<T> = std::result::Result<T, ()>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillRule {
    Winding,
    EvenOdd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineCap {
    Butt,
    Round,
    Square,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineJoin {
    Miter,
    Round,
    Bevel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Over,
    In,
    Out,
    DestIn,
    Xor,
}

impl Operator {
    fn raw(self) -> OH_Drawing_BlendMode {
        match self {
            Operator::Over => BLEND_MODE_SRC_OVER,
            Operator::In => BLEND_MODE_SRC_IN,
            Operator::Out => BLEND_MODE_SRC_OUT,
            Operator::DestIn => BLEND_MODE_DST_IN,
            Operator::Xor => BLEND_MODE_XOR,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extend {
    None,
    Pad,
    Repeat,
    Reflect,
}

impl Extend {
    fn raw(self) -> OH_Drawing_TileMode {
        match self {
            Extend::None => DECAL,
            Extend::Pad => CLAMP,
            Extend::Repeat => REPEAT,
            Extend::Reflect => MIRROR,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Good,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(non_camel_case_types)]
pub enum Format {
    ARgb32,
    A8,
}

impl Format {
    pub fn stride_for_width(self, width: u32) -> Result<i32> {
        Ok(width as i32 * 4)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix([f64; 6]);

impl Matrix {
    pub fn new(xx: f64, yx: f64, xy: f64, yy: f64, x0: f64, y0: f64) -> Matrix {
        Matrix([xx, yx, xy, yy, x0, y0])
    }
    pub fn identity() -> Matrix {
        Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0])
    }
    pub fn xx(&self) -> f64 {
        self.0[0]
    }
    pub fn yx(&self) -> f64 {
        self.0[1]
    }
    pub fn xy(&self) -> f64 {
        self.0[2]
    }
    pub fn yy(&self) -> f64 {
        self.0[3]
    }
    pub fn x0(&self) -> f64 {
        self.0[4]
    }
    pub fn y0(&self) -> f64 {
        self.0[5]
    }
    pub fn try_invert(&self) -> Result<Matrix> {
        let [a, b, c, d, x, y] = self.0;
        let det = a * d - b * c;
        if det == 0.0 || !det.is_finite() {
            return Err(());
        }
        Ok(Matrix([
            d / det,
            -b / det,
            -c / det,
            a / det,
            (c * y - d * x) / det,
            (b * x - a * y) / det,
        ]))
    }
    fn then(&self, next: &Matrix) -> Matrix {
        let ([a, b, c, d, x, y], [e, f, g, h, i, j]) = (self.0, next.0);
        Matrix([
            a * e + b * g,
            a * f + b * h,
            c * e + d * g,
            c * f + d * h,
            x * e + y * g + i,
            x * f + y * h + j,
        ])
    }
    pub fn transform_point(&self, x: f64, y: f64) -> (f64, f64) {
        let [a, b, c, d, tx, ty] = self.0;
        (a * x + c * y + tx, b * x + d * y + ty)
    }
    fn wide(&self) -> Matrix4 {
        let [a, b, c, d, x, y] = self.0.map(|v| v as f32);
        Matrix4::affine(a, b, c, d, x, y)
    }
}

#[derive(Clone)]
pub struct ImageSurface(Rc<Bitmap>);

impl ImageSurface {
    pub fn create(_format: Format, width: i32, height: i32) -> Result<ImageSurface> {
        Ok(ImageSurface(Bitmap::new(width, height)))
    }

    pub fn create_for_data(
        data: Vec<u8>,
        _format: Format,
        width: i32,
        height: i32,
        stride: i32,
    ) -> Result<ImageSurface> {
        let surface = ImageSurface(Bitmap::new(width, height));
        let row = surface.0.stride();
        for (y, line) in data
            .chunks(stride as usize)
            .take(height as usize)
            .enumerate()
        {
            unsafe {
                std::ptr::copy_nonoverlapping(
                    line.as_ptr(),
                    surface.0.pixels().add(y * row),
                    row.min(line.len()),
                )
            };
        }
        Ok(surface)
    }

    pub fn width(&self) -> i32 {
        self.0.width
    }
    pub fn height(&self) -> i32 {
        self.0.height
    }
    pub fn stride(&self) -> i32 {
        self.0.stride() as i32
    }
    pub fn flush(&self) {}
    pub fn mark_dirty(&self) {}
    pub fn data(&mut self) -> Result<SurfaceData<'_>> {
        Ok(SurfaceData(unsafe {
            std::slice::from_raw_parts_mut(self.0.pixels(), self.0.len())
        }))
    }
}

pub struct SurfaceData<'a>(&'a mut [u8]);

impl Deref for SurfaceData<'_> {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        self.0
    }
}

impl DerefMut for SurfaceData<'_> {
    fn deref_mut(&mut self) -> &mut [u8] {
        self.0
    }
}

#[derive(Clone)]
enum Kind {
    Color([f64; 4]),
    Linear([f32; 4]),
    Radial([f32; 6]),
    Surface(ImageSurface),
    /// Recorded where the target's own coordinates are.
    Group(Rc<Vec<Op>>),
}

struct PatternData {
    kind: Kind,
    stops: RefCell<Vec<(f32, crate::gdk::RGBA)>>,
    extend: Cell<Extend>,
    matrix: Cell<Matrix>,
}

#[derive(Clone)]
pub struct Pattern(Rc<PatternData>);

impl Pattern {
    fn new(kind: Kind) -> Pattern {
        let extend = if matches!(kind, Kind::Linear(_) | Kind::Radial(_)) {
            Extend::Pad
        } else {
            Extend::None
        };
        Pattern(Rc::new(PatternData {
            kind,
            stops: RefCell::default(),
            extend: Cell::new(extend),
            matrix: Cell::new(Matrix::identity()),
        }))
    }
    pub fn set_extend(&self, extend: Extend) {
        self.0.extend.set(extend);
    }
    pub fn set_filter(&self, _filter: Filter) {}
    /// From the drawing's coordinates to the pattern's.
    pub fn set_matrix(&self, matrix: Matrix) {
        self.0.matrix.set(matrix);
    }

    fn shader(&self, ctm: &Matrix) -> Option<Rc<Shader>> {
        let data = &self.0;
        let m = data.matrix.get().try_invert().ok()?.then(ctm).wide();
        let tile = data.extend.get().raw();
        let stops = || ops::stops(data.stops.borrow().iter().copied());
        match &data.kind {
            Kind::Linear([x0, y0, x1, y1]) => Some(ops::linear_shader(
                (*x0, *y0),
                (*x1, *y1),
                &stops(),
                tile,
                &m,
            )),
            Kind::Radial([x0, y0, r0, x1, y1, r1]) => Some(ops::radial_shader(
                (*x0, *y0, *r0),
                (*x1, *y1, *r1),
                &stops(),
                tile,
                &m,
            )),
            Kind::Surface(surface) => Some(surface.0.shader(tile, &m)),
            _ => None,
        }
    }
}

macro_rules! pattern {
    ($name:ident -> $base:ident) => {
        #[derive(Clone)]
        pub struct $name($base);
        impl Deref for $name {
            type Target = $base;
            fn deref(&self) -> &$base {
                &self.0
            }
        }
    };
}

pattern!(Gradient -> Pattern);
pattern!(LinearGradient -> Gradient);
pattern!(RadialGradient -> Gradient);
pattern!(SurfacePattern -> Pattern);

impl Gradient {
    pub fn add_color_stop_rgba(&self, offset: f64, r: f64, g: f64, b: f64, a: f64) {
        let color = crate::gdk::RGBA::new(r as f32, g as f32, b as f32, a as f32);
        (self.0).0.stops.borrow_mut().push((offset as f32, color));
    }
}

impl LinearGradient {
    pub fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> LinearGradient {
        LinearGradient(Gradient(Pattern::new(Kind::Linear(
            [x0, y0, x1, y1].map(|v| v as f32),
        ))))
    }
}

impl RadialGradient {
    pub fn new(x0: f64, y0: f64, r0: f64, x1: f64, y1: f64, r1: f64) -> RadialGradient {
        RadialGradient(Gradient(Pattern::new(Kind::Radial(
            [x0, y0, r0, x1, y1, r1].map(|v| v as f32),
        ))))
    }
}

impl SurfacePattern {
    pub fn create(surface: &ImageSurface) -> SurfacePattern {
        SurfacePattern(Pattern::new(Kind::Surface(surface.clone())))
    }
}

impl AsRef<Pattern> for Pattern {
    fn as_ref(&self) -> &Pattern {
        self
    }
}
impl AsRef<Pattern> for Gradient {
    fn as_ref(&self) -> &Pattern {
        &self.0
    }
}
impl AsRef<Pattern> for LinearGradient {
    fn as_ref(&self) -> &Pattern {
        &self.0 .0
    }
}
impl AsRef<Pattern> for RadialGradient {
    fn as_ref(&self) -> &Pattern {
        &self.0 .0
    }
}
impl AsRef<Pattern> for SurfacePattern {
    fn as_ref(&self) -> &Pattern {
        &self.0
    }
}

#[derive(Clone)]
struct State {
    ctm: Matrix,
    source: Pattern,
    /// The transform when the source was set, which it stays with.
    source_ctm: Matrix,
    operator: Operator,
    fill_rule: FillRule,
    stroke: Stroke,
}

enum Target {
    Surface(ImageSurface),
    Snapshot(Snapshot),
}

struct Inner {
    target: Target,
    state: State,
    saved: Vec<State>,
    path: Path,
    layers: Vec<Vec<Op>>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        let ops = std::mem::take(&mut self.layers)
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        match &self.target {
            Target::Surface(surface) => ops::draw(&ops, &surface.0.canvas()),
            Target::Snapshot(snapshot) => {
                snapshot.add(Op::Save);
                snapshot.add(Op::List(Rc::new(ops)));
                snapshot.add(Op::Restore);
            }
        }
    }
}

/// Draws when it is dropped.
pub struct Context(RefCell<Inner>);

impl Context {
    pub fn new(surface: &ImageSurface) -> Result<Context> {
        Ok(Context::on(Target::Surface(surface.clone())))
    }

    pub(crate) fn on_snapshot(snapshot: Snapshot) -> Context {
        Context::on(Target::Snapshot(snapshot))
    }

    fn on(target: Target) -> Context {
        let stroke = Stroke {
            width: 2.0,
            miter: 10.0,
            cap: LINE_FLAT_CAP,
            join: LINE_MITER_JOIN,
            dashes: Vec::new(),
            phase: 0.0,
        };
        let state = State {
            ctm: Matrix::identity(),
            source: Pattern::new(Kind::Color([0.0, 0.0, 0.0, 1.0])),
            source_ctm: Matrix::identity(),
            operator: Operator::Over,
            fill_rule: FillRule::Winding,
            stroke,
        };
        Context(RefCell::new(Inner {
            target,
            state,
            saved: Vec::new(),
            path: Path::new(),
            layers: vec![Vec::new()],
        }))
    }

    fn emit(&self, op: Op) {
        if let Some(ops) = self.0.borrow_mut().layers.last_mut() {
            ops.push(op);
        }
    }

    fn state<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        change(&mut self.0.borrow_mut().state)
    }

    pub fn save(&self) -> Result<()> {
        let mut inner = self.0.borrow_mut();
        let state = inner.state.clone();
        inner.saved.push(state);
        drop(inner);
        self.emit(Op::Save);
        Ok(())
    }

    pub fn restore(&self) -> Result<()> {
        let mut inner = self.0.borrow_mut();
        inner.state = inner.saved.pop().ok_or(())?;
        drop(inner);
        self.emit(Op::Restore);
        Ok(())
    }

    pub fn matrix(&self) -> Matrix {
        self.0.borrow().state.ctm
    }
    pub fn set_matrix(&self, m: Matrix) {
        self.state(|s| s.ctm = m);
    }
    pub fn identity_matrix(&self) {
        self.set_matrix(Matrix::identity());
    }
    pub fn transform(&self, m: Matrix) {
        self.state(|s| s.ctm = m.then(&s.ctm));
    }
    pub fn translate(&self, x: f64, y: f64) {
        self.transform(Matrix::new(1.0, 0.0, 0.0, 1.0, x, y));
    }
    pub fn scale(&self, x: f64, y: f64) {
        self.transform(Matrix::new(x, 0.0, 0.0, y, 0.0, 0.0));
    }

    pub fn set_operator(&self, operator: Operator) {
        self.state(|s| s.operator = operator);
    }
    pub fn set_fill_rule(&self, rule: FillRule) {
        self.state(|s| s.fill_rule = rule);
    }
    pub fn set_line_width(&self, width: f64) {
        self.state(|s| s.stroke.width = width as f32);
    }
    pub fn set_miter_limit(&self, limit: f64) {
        self.state(|s| s.stroke.miter = limit as f32);
    }
    pub fn set_line_cap(&self, cap: LineCap) {
        self.state(|s| {
            s.stroke.cap = match cap {
                LineCap::Butt => LINE_FLAT_CAP,
                LineCap::Round => LINE_ROUND_CAP,
                LineCap::Square => LINE_SQUARE_CAP,
            }
        });
    }
    pub fn set_line_join(&self, join: LineJoin) {
        self.state(|s| {
            s.stroke.join = match join {
                LineJoin::Miter => LINE_MITER_JOIN,
                LineJoin::Round => LINE_ROUND_JOIN,
                LineJoin::Bevel => LINE_BEVEL_JOIN,
            }
        });
    }
    pub fn set_dash(&self, dashes: &[f64], phase: f64) {
        let mut dashes: Vec<f32> = dashes.iter().map(|d| *d as f32).collect();
        if dashes.len() % 2 == 1 {
            dashes.extend_from_within(..);
        }
        self.state(|s| (s.stroke.dashes, s.stroke.phase) = (dashes, phase as f32));
    }

    pub fn set_source_rgba(&self, r: f64, g: f64, b: f64, a: f64) {
        self.state(|s| s.source = Pattern::new(Kind::Color([r, g, b, a])));
    }
    pub fn set_source(&self, pattern: impl AsRef<Pattern>) -> Result<()> {
        let pattern = pattern.as_ref().clone();
        self.state(|s| (s.source, s.source_ctm) = (pattern, s.ctm));
        Ok(())
    }
    pub fn set_source_surface(&self, surface: &ImageSurface, x: f64, y: f64) -> Result<()> {
        let pattern = Pattern::new(Kind::Surface(surface.clone()));
        pattern.set_matrix(Matrix::new(1.0, 0.0, 0.0, 1.0, -x, -y));
        self.set_source(&pattern)
    }
    pub fn source(&self) -> Pattern {
        self.0.borrow().state.source.clone()
    }

    pub fn new_path(&self) {
        self.0.borrow_mut().path = Path::new();
    }
    pub fn new_sub_path(&self) {}

    fn draw_to(&self, x: f64, y: f64, add: impl FnOnce(*mut OH_Drawing_Path, f32, f32)) {
        let inner = self.0.borrow();
        let (x, y) = inner.state.ctm.transform_point(x, y);
        add(inner.path.0, x as f32, y as f32);
    }

    pub fn move_to(&self, x: f64, y: f64) {
        self.draw_to(x, y, |p, x, y| unsafe { OH_Drawing_PathMoveTo(p, x, y) });
    }
    pub fn line_to(&self, x: f64, y: f64) {
        self.draw_to(x, y, |p, x, y| unsafe { OH_Drawing_PathLineTo(p, x, y) });
    }
    pub fn curve_to(&self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) {
        let ctm = self.matrix();
        let ((x1, y1), (x2, y2)) = (ctm.transform_point(x1, y1), ctm.transform_point(x2, y2));
        self.draw_to(x, y, |p, x, y| unsafe {
            OH_Drawing_PathCubicTo(p, x1 as f32, y1 as f32, x2 as f32, y2 as f32, x, y)
        });
    }
    pub fn close_path(&self) {
        unsafe { OH_Drawing_PathClose(self.0.borrow().path.0) };
    }
    pub fn rectangle(&self, x: f64, y: f64, w: f64, h: f64) {
        self.move_to(x, y);
        self.line_to(x + w, y);
        self.line_to(x + w, y + h);
        self.line_to(x, y + h);
        self.close_path();
    }

    /// Clockwise from the angle `from` to `to`, joined to the path by a line.
    pub fn arc(&self, cx: f64, cy: f64, r: f64, from: f64, to: f64) {
        let pieces = ((to - from).abs() / std::f64::consts::FRAC_PI_2)
            .ceil()
            .max(1.0) as usize;
        let step = (to - from) / pieces as f64;
        let k = 4.0 / 3.0 * (step / 4.0).tan() * r;
        let at = |a: f64| (cx + r * a.cos(), cy + r * a.sin());
        let start = at(from);
        self.line_to(start.0, start.1);
        for i in 0..pieces {
            let (a, b) = (from + step * i as f64, from + step * (i + 1) as f64);
            let ((x0, y0), (x1, y1)) = (at(a), at(b));
            self.curve_to(
                x0 - k * a.sin(),
                y0 + k * a.cos(),
                x1 + k * b.sin(),
                y1 - k * b.cos(),
                x1,
                y1,
            );
        }
    }

    fn shape(&self) -> Rc<Path> {
        let inner = self.0.borrow();
        let path = inner.path.clone();
        path.set_even_odd(inner.state.fill_rule == FillRule::EvenOdd);
        Rc::new(path)
    }

    pub fn clip(&self) {
        self.emit(Op::ClipPath(self.shape()));
        self.new_path();
    }

    pub fn in_fill(&self, x: f64, y: f64) -> Result<bool> {
        let (x, y) = self.matrix().transform_point(x, y);
        Ok(self.shape().contains(x as f32, y as f32))
    }

    fn paint_of(&self) -> std::result::Result<Paint, Rc<Vec<Op>>> {
        let inner = self.0.borrow();
        let state = &inner.state;
        let mut paint = Paint::color(&crate::gdk::RGBA::BLACK);
        paint.blend = state.operator.raw();
        match &state.source.0.kind {
            Kind::Color([r, g, b, a]) => {
                paint.color =
                    crate::gdk::RGBA::new(*r as f32, *g as f32, *b as f32, *a as f32).argb()
            }
            Kind::Group(ops) => return Err(ops.clone()),
            _ => match state.source.shader(&state.source_ctm) {
                Some(shader) => paint.shader = Some(shader),
                None => paint.color = 0,
            },
        }
        Ok(paint)
    }

    fn fill_shape(&self, shape: Rc<Path>) {
        match self.paint_of() {
            Ok(paint) => self.emit(Op::Fill(shape, paint)),
            Err(group) => {
                self.emit(Op::Save);
                self.emit(Op::ClipPath(shape));
                self.emit(Op::List(group));
                self.emit(Op::Restore);
            }
        }
    }

    pub fn fill_preserve(&self) -> Result<()> {
        self.fill_shape(self.shape());
        Ok(())
    }

    pub fn fill(&self) -> Result<()> {
        self.fill_preserve()?;
        self.new_path();
        Ok(())
    }

    pub fn stroke_preserve(&self) -> Result<()> {
        let Ok(paint) = self.paint_of() else {
            return Err(());
        };
        let (ctm, stroke, path) = {
            let inner = self.0.borrow();
            (
                inner.state.ctm,
                inner.state.stroke.clone(),
                inner.path.clone(),
            )
        };
        let back = ctm.try_invert()?;
        path.transform(&back.wide().flat());
        let paint = match &paint.shader {
            Some(_) => {
                let inner = self.0.borrow();
                let shader = inner
                    .state
                    .source
                    .shader(&inner.state.source_ctm.then(&back));
                Paint { shader, ..paint }
            }
            None => paint,
        };
        self.emit(Op::Save);
        self.emit(Op::Concat(ctm.wide().flat()));
        self.emit(Op::Stroke(Rc::new(path), stroke, paint));
        self.emit(Op::Restore);
        Ok(())
    }

    pub fn stroke(&self) -> Result<()> {
        self.stroke_preserve()?;
        self.new_path();
        Ok(())
    }

    pub fn paint(&self) -> Result<()> {
        match self.paint_of() {
            Ok(paint) => self.emit(Op::Rect(everywhere(), paint)),
            Err(group) => self.emit(Op::List(group)),
        }
        Ok(())
    }

    pub fn paint_with_alpha(&self, alpha: f64) -> Result<()> {
        self.emit(Op::Layer(Layer {
            alpha: Some(alpha as f32),
            ..Layer::default()
        }));
        self.paint()?;
        self.emit(Op::Restore);
        Ok(())
    }

    pub fn mask_surface(&self, mask: &ImageSurface, x: f64, y: f64) -> Result<()> {
        let m = Matrix::new(1.0, 0.0, 0.0, 1.0, x, y)
            .then(&self.matrix())
            .wide();
        let shader = mask.0.shader(DECAL, &m);
        self.emit(Op::Layer(Layer::default()));
        self.paint()?;
        let through = Paint {
            shader: Some(shader),
            blend: BLEND_MODE_DST_IN,
            ..Paint::color(&crate::gdk::RGBA::BLACK)
        };
        self.emit(Op::Rect(everywhere(), through));
        self.emit(Op::Restore);
        Ok(())
    }

    pub fn push_group(&self) {
        self.save().ok();
        self.0.borrow_mut().layers.push(Vec::new());
    }

    pub fn pop_group_to_source(&self) -> Result<()> {
        let ops = {
            let mut inner = self.0.borrow_mut();
            if inner.layers.len() < 2 {
                return Err(());
            }
            inner.layers.pop().unwrap_or_default()
        };
        self.restore()?;
        self.state(|s| s.source = Pattern::new(Kind::Group(Rc::new(ops))));
        Ok(())
    }
}

/// More than any picture, and still exact in single precision.
fn everywhere() -> Rect {
    const REACH: f32 = 1e6;
    Rect::new(-REACH, -REACH, REACH * 2.0, REACH * 2.0)
}
