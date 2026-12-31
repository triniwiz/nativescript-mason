use crate::cairo;
use crate::gdk::{Texture, RGBA};
use crate::graphene::{Matrix, Point, Rect, Vec4};
use crate::gsk::{BlendMode, ColorStop, RenderNode, RoundedRect, Shadow};
use crate::ops::{self, Backdrop, Layer, Op, Paint, Path};
use crate::pango::Layout;
use crate::picture;
use crate::sys::*;
use std::cell::RefCell;
use std::rc::Rc;

enum Group {
    Base,
    Save,
    /// Ops that open the group, and how many saves they made.
    Wrap(Vec<Op>, usize),
    Shadow(Vec<Shadow>),
    BlendBottom(BlendMode),
    BlendTop(BlendMode, Vec<Op>),
    Mask,
    Masked(Vec<Op>),
}

fn node_of(ops: Vec<Op>) -> Option<RenderNode> {
    (!ops.is_empty()).then(|| RenderNode(Rc::new(ops)))
}

/// Records drawing. Whatever is pushed holds what is drawn until it is popped.
#[derive(Clone)]
pub struct Snapshot(Rc<RefCell<Vec<(Group, Vec<Op>)>>>);

impl Default for Snapshot {
    fn default() -> Self {
        Self::new()
    }
}

impl Snapshot {
    pub fn new() -> Snapshot {
        Snapshot(Rc::new(RefCell::new(vec![(Group::Base, Vec::new())])))
    }

    pub(crate) fn add(&self, op: Op) {
        if let Some((_, ops)) = self.0.borrow_mut().last_mut() {
            ops.push(op);
        }
    }

    fn open(&self, group: Group) {
        self.0.borrow_mut().push((group, Vec::new()));
    }

    pub(crate) fn into_ops(self) -> Vec<Op> {
        self.0
            .borrow_mut()
            .first_mut()
            .map(|base| std::mem::take(&mut base.1))
            .unwrap_or_default()
    }

    /// Widgets in it are drawn as part of it from now on.
    pub fn to_node(self) -> Option<RenderNode> {
        node_of(picture::expand(self.into_ops(), true))
    }

    /// With widgets as they are now, which go on drawing themselves too.
    pub fn to_copy(self) -> Option<RenderNode> {
        node_of(picture::expand(self.into_ops(), false))
    }

    pub fn append_backdrop(&self, sigma: f32, corners: [f32; 4]) {
        self.add(Op::Backdrop(Backdrop { sigma, corners }));
    }

    pub fn save(&self) {
        self.open(Group::Save);
    }

    pub fn restore(&self) {
        self.pop();
    }

    pub fn translate(&self, p: &Point) {
        self.transform_matrix(&Matrix::translate(p.x(), p.y()));
    }

    pub fn scale(&self, x: f32, y: f32) {
        self.transform_matrix(&Matrix::affine(x, 0.0, 0.0, y, 0.0, 0.0));
    }

    pub fn rotate(&self, degrees: f32) {
        self.transform_matrix(&crate::gsk::Transform::new().rotate(degrees).to_matrix());
    }

    pub fn transform_matrix(&self, m: &Matrix) {
        self.add(Op::Concat(m.flat()));
    }

    pub fn push_clip(&self, r: &Rect) {
        self.open(Group::Wrap(vec![Op::Save, Op::ClipRect(*r)], 1));
    }

    pub fn push_rounded_clip(&self, r: &RoundedRect) {
        if r.is_rectilinear() {
            return self.push_clip(r.bounds());
        }
        self.open(Group::Wrap(vec![Op::Save, Op::ClipRounded(*r)], 1));
    }

    fn push_layer(&self, layer: Layer) {
        self.open(Group::Wrap(vec![Op::Layer(layer)], 1));
    }

    pub fn push_opacity(&self, opacity: f64) {
        self.push_layer(Layer {
            alpha: Some(opacity as f32),
            ..Layer::default()
        });
    }

    pub fn push_blur(&self, radius: f64) {
        self.push_layer(Layer {
            blur: radius as f32 / 2.0,
            ..Layer::default()
        });
    }

    pub fn push_color_matrix(&self, m: &Matrix, offset: &Vec4) {
        let matrix = std::array::from_fn(|i| match i % 5 {
            4 => offset.0[i / 5],
            from => m.0[from * 4 + i / 5],
        });
        self.push_layer(Layer {
            matrix: Some(matrix),
            ..Layer::default()
        });
    }

    pub fn push_shadow(&self, shadows: &[Shadow]) {
        self.open(Group::Shadow(shadows.to_vec()));
    }

    pub fn push_blend(&self, mode: BlendMode) {
        self.open(Group::BlendBottom(mode));
    }

    /// What is drawn until the next [`Snapshot::pop`] is the mask of what is drawn until the one after.
    pub fn push_mask(&self) {
        self.open(Group::Mask);
    }

    pub fn pop(&self) {
        let Some((group, ops)) = self.0.borrow_mut().pop() else {
            return;
        };
        let out = match group {
            Group::Base => return self.0.borrow_mut().push((Group::Base, ops)),
            Group::BlendBottom(mode) => return self.open(Group::BlendTop(mode, ops)),
            Group::Mask => return self.open(Group::Masked(ops)),
            _ if ops.is_empty() && !matches!(group, Group::BlendTop(..)) => return,
            Group::Save => wrapped(vec![Op::Save], ops, 1),
            Group::Wrap(open, saves) => wrapped(open, ops, saves),
            Group::Shadow(shadows) => {
                let mut out = Vec::new();
                for shadow in &shadows {
                    let c = &shadow.color;
                    let mut tint = [0.0; 20];
                    (tint[4], tint[9], tint[14], tint[18]) =
                        (c.red(), c.green(), c.blue(), c.alpha());
                    let layer = Layer {
                        matrix: Some(tint),
                        blur: shadow.radius / 2.0,
                        ..Layer::default()
                    };
                    out.extend([
                        Op::Save,
                        Op::Concat(Matrix::translate(shadow.dx, shadow.dy).flat()),
                        Op::Layer(layer),
                    ]);
                    out.extend(ops.iter().cloned());
                    out.extend([Op::Restore, Op::Restore]);
                }
                out.extend(ops);
                out
            }
            Group::BlendTop(mode, bottom) => {
                let mut out = wrapped(vec![Op::Layer(Layer::default())], bottom, 0);
                out.push(Op::Layer(Layer {
                    blend: Some(mode.raw()),
                    ..Layer::default()
                }));
                wrapped(out, ops, 2)
            }
            Group::Masked(mask) => {
                let mut out = wrapped(vec![Op::Layer(Layer::default())], ops, 0);
                out.push(Op::Layer(Layer {
                    blend: Some(BLEND_MODE_DST_IN),
                    ..Layer::default()
                }));
                wrapped(out, mask, 2)
            }
        };
        if let Some((_, ops)) = self.0.borrow_mut().last_mut() {
            ops.extend(out);
        }
    }

    pub fn append_node(&self, node: &RenderNode) {
        self.add(Op::List(node.0.clone()));
    }

    pub fn append_layout(&self, layout: &Layout, color: &RGBA) {
        self.add(Op::Draw(layout.drawing(color)));
    }

    pub fn append_color(&self, color: &RGBA, r: &Rect) {
        if color.alpha() > 0.0 {
            self.add(Op::Rect(*r, Paint::color(color)));
        }
    }

    pub fn append_texture(&self, texture: &Texture, r: &Rect) {
        self.add(Op::Texture(texture.clone(), *r));
    }

    fn append_shader(&self, r: &Rect, shader: Rc<ops::Shader>) {
        self.add(Op::Rect(
            *r,
            Paint {
                shader: Some(shader),
                ..Paint::color(&RGBA::BLACK)
            },
        ));
    }

    fn linear(
        &self,
        r: &Rect,
        from: &Point,
        to: &Point,
        stops: &[ColorStop],
        tile: OH_Drawing_TileMode,
    ) {
        let stops = ops::stops(stops.iter().map(|s| (s.offset, s.color)));
        self.append_shader(
            r,
            ops::linear_shader(
                (from.x(), from.y()),
                (to.x(), to.y()),
                &stops,
                tile,
                &Matrix::IDENTITY,
            ),
        );
    }

    pub fn append_linear_gradient(&self, r: &Rect, from: &Point, to: &Point, stops: &[ColorStop]) {
        self.linear(r, from, to, stops, CLAMP);
    }

    pub fn append_repeating_linear_gradient(
        &self,
        r: &Rect,
        from: &Point,
        to: &Point,
        stops: &[ColorStop],
    ) {
        self.linear(r, from, to, stops, REPEAT);
    }

    #[allow(clippy::too_many_arguments)]
    fn radial(
        &self,
        r: &Rect,
        c: &Point,
        rx: f32,
        ry: f32,
        from: f32,
        to: f32,
        stops: &[ColorStop],
        tile: OH_Drawing_TileMode,
    ) {
        let stops = ops::stops(stops.iter().map(|s| (s.offset, s.color)));
        let m = Matrix::affine(1.0, 0.0, 0.0, ry / rx, c.x(), c.y());
        self.append_shader(
            r,
            ops::radial_shader((0.0, 0.0, rx * from), (0.0, 0.0, rx * to), &stops, tile, &m),
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn append_radial_gradient(
        &self,
        r: &Rect,
        c: &Point,
        rx: f32,
        ry: f32,
        from: f32,
        to: f32,
        stops: &[ColorStop],
    ) {
        self.radial(r, c, rx, ry, from, to, stops, CLAMP);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn append_repeating_radial_gradient(
        &self,
        r: &Rect,
        c: &Point,
        rx: f32,
        ry: f32,
        from: f32,
        to: f32,
        stops: &[ColorStop],
    ) {
        self.radial(r, c, rx, ry, from, to, stops, REPEAT);
    }

    pub fn append_conic_gradient(&self, r: &Rect, c: &Point, rotation: f32, stops: &[ColorStop]) {
        let stops = ops::stops(stops.iter().map(|s| (s.offset, s.color)));
        let (sin, cos) = (rotation - 90.0).to_radians().sin_cos();
        let reach = r
            .corners()
            .iter()
            .map(|p| (p.x() - c.x()).hypot(p.y() - c.y()))
            .fold(0.0, f32::max);
        self.push_clip(r);
        self.transform_matrix(&Matrix::affine(cos, sin, -sin, cos, c.x(), c.y()));
        self.append_shader(
            &Rect::new(-reach, -reach, reach * 2.0, reach * 2.0),
            ops::sweep_shader(&stops),
        );
        self.pop();
    }

    pub fn append_border(&self, outline: &RoundedRect, widths: &[f32; 4], colors: &[RGBA; 4]) {
        let [t, r, b, l] = *widths;
        let mut inner = *outline;
        inner.shrink(t, r, b, l);
        let ring = Rc::new(Path::ring(outline, &inner));
        let drawn: Vec<usize> = (0..4).filter(|&i| widths[i] > 0.0).collect();
        let Some(&first) = drawn.first() else { return };
        if drawn.iter().all(|&i| colors[i] == colors[first]) {
            return self.add(Op::Fill(ring, Paint::color(&colors[first])));
        }
        // Two sides meet on the line through the corners of the box and of its inside.
        let outer = outline.bounds().corners();
        let meet: [Point; 4] = std::array::from_fn(|c| {
            let (from, to, round) = (outer[c], inner.bounds().corners()[c], inner.corner()[c]);
            let (dx, dy) = (to.x() - from.x(), to.y() - from.y());
            let reach = |length: f32, step: f32| {
                if step == 0.0 {
                    f32::INFINITY
                } else {
                    length / step.abs()
                }
            };
            let further = reach(round.width(), dx).min(reach(round.height(), dy));
            let further = if further.is_finite() { further } else { 0.0 };
            Point::new(to.x() + dx * further, to.y() + dy * further)
        });
        for side in drawn {
            if colors[side].alpha() <= 0.0 {
                continue;
            }
            let next = (side + 1) % 4;
            let wedge = Path::new();
            unsafe {
                OH_Drawing_PathMoveTo(wedge.0, outer[side].x(), outer[side].y());
                for p in [outer[next], meet[next], meet[side]] {
                    OH_Drawing_PathLineTo(wedge.0, p.x(), p.y());
                }
                OH_Drawing_PathClose(wedge.0);
            }
            self.add(Op::Save);
            self.add(Op::ClipPath(Rc::new(wedge)));
            self.add(Op::Fill(ring.clone(), Paint::color(&colors[side])));
            self.add(Op::Restore);
        }
    }

    pub fn append_outset_shadow(
        &self,
        outline: &RoundedRect,
        color: &RGBA,
        dx: f32,
        dy: f32,
        spread: f32,
        blur: f32,
    ) {
        let mut shape = *outline;
        shape.shrink(-spread, -spread, -spread, -spread);
        shape.offset(dx, dy);
        self.add(Op::Save);
        self.add(Op::ClipOut(*outline));
        self.add(Op::Rounded(
            shape,
            Paint {
                blur: blur / 2.0,
                ..Paint::color(color)
            },
        ));
        self.add(Op::Restore);
    }

    pub fn append_inset_shadow(
        &self,
        outline: &RoundedRect,
        color: &RGBA,
        dx: f32,
        dy: f32,
        spread: f32,
        blur: f32,
    ) {
        let mut hole = *outline;
        hole.shrink(spread, spread, spread, spread);
        hole.offset(dx, dy);
        let reach = blur * 2.0 + spread.abs() + dx.abs() + dy.abs() + 1.0;
        let mut around = *outline.bounds();
        around.offset(-reach, -reach);
        let around = Rect::new(
            around.x(),
            around.y(),
            around.width() + reach * 2.0,
            around.height() + reach * 2.0,
        );
        let frame = Path::ring(&RoundedRect::from_rect(around, 0.0), &hole);
        self.add(Op::Save);
        self.add(Op::ClipRounded(*outline));
        self.add(Op::Fill(
            Rc::new(frame),
            Paint {
                blur: blur / 2.0,
                ..Paint::color(color)
            },
        ));
        self.add(Op::Restore);
    }

    /// Draws into this snapshot, where it is now, until the context is dropped.
    pub fn append_cairo(&self, _bounds: &Rect) -> cairo::Context {
        cairo::Context::on_snapshot(self.clone())
    }
}

fn wrapped(mut open: Vec<Op>, ops: Vec<Op>, saves: usize) -> Vec<Op> {
    open.extend(ops);
    open.extend(std::iter::repeat_n(Op::Restore, saves));
    open
}
