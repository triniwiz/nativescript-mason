//! Rounded rectangles, transforms and recorded drawings.

use crate::gdk::{Texture, RGBA};
use crate::graphene::{Matrix, Point, Rect, Size};
use crate::ops::Op;
use std::rc::Rc;

pub use crate::ops::BlendMode;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundedRect {
    bounds: Rect,
    corner: [Size; 4],
}

impl RoundedRect {
    pub fn new(bounds: Rect, tl: Size, tr: Size, br: Size, bl: Size) -> RoundedRect {
        RoundedRect {
            bounds,
            corner: [tl, tr, br, bl],
        }
    }
    pub fn from_rect(bounds: Rect, radius: f32) -> RoundedRect {
        RoundedRect {
            bounds,
            corner: [Size::new(radius, radius); 4],
        }
    }
    pub fn bounds(&self) -> &Rect {
        &self.bounds
    }
    pub fn corner(&self) -> &[Size; 4] {
        &self.corner
    }
    pub fn offset(&mut self, dx: f32, dy: f32) {
        self.bounds.offset(dx, dy);
    }
    pub fn shrink(&mut self, top: f32, right: f32, bottom: f32, left: f32) {
        let b = self.bounds;
        self.bounds = Rect::new(
            b.x() + left,
            b.y() + top,
            (b.width() - left - right).max(0.0),
            (b.height() - top - bottom).max(0.0),
        );
        let less = |s: Size, dx: f32, dy: f32| match s.width() > 0.0 && s.height() > 0.0 {
            true => Size::new((s.width() - dx).max(0.0), (s.height() - dy).max(0.0)),
            false => s,
        };
        let [tl, tr, br, bl] = self.corner;
        self.corner = [
            less(tl, left, top),
            less(tr, right, top),
            less(br, right, bottom),
            less(bl, left, bottom),
        ];
    }
    pub fn is_rectilinear(&self) -> bool {
        self.corner
            .iter()
            .all(|c| c.width() <= 0.0 || c.height() <= 0.0)
    }
    pub fn contains_point(&self, p: Point) -> bool {
        if !self.bounds.contains_point(&p) {
            return false;
        }
        let b = &self.bounds;
        let [tl, tr, br, bl] = &self.corner;
        let outside = |c: &Size, dx: f32, dy: f32| {
            dx < c.width()
                && dy < c.height()
                && (1.0 - dx / c.width()).hypot(1.0 - dy / c.height()) > 1.0
        };
        let (l, t, r, bt) = (
            p.x() - b.x(),
            p.y() - b.y(),
            b.right() - p.x(),
            b.bottom() - p.y(),
        );
        !(outside(tl, l, t) || outside(tr, r, t) || outside(br, r, bt) || outside(bl, l, bt))
    }
}

/// Each step is applied before those already there, as nested coordinate systems are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform(pub(crate) Matrix);

impl Default for Transform {
    fn default() -> Self {
        Self::new()
    }
}

impl Transform {
    pub fn new() -> Transform {
        Transform(Matrix::IDENTITY)
    }
    pub fn translate(self, p: &Point) -> Transform {
        self.matrix(&Matrix::translate(p.x(), p.y()))
    }
    pub fn scale(self, x: f32, y: f32) -> Transform {
        self.matrix(&Matrix::affine(x, 0.0, 0.0, y, 0.0, 0.0))
    }
    pub fn rotate(self, degrees: f32) -> Transform {
        let (sin, cos) = degrees.to_radians().sin_cos();
        self.matrix(&Matrix::affine(cos, sin, -sin, cos, 0.0, 0.0))
    }
    pub fn matrix(self, m: &Matrix) -> Transform {
        Transform(m.then(&self.0))
    }
    pub fn transform(self, other: Option<&Transform>) -> Transform {
        match other {
            Some(other) => self.matrix(&other.0),
            None => self,
        }
    }
    pub fn to_matrix(&self) -> Matrix {
        self.0
    }
    /// `matrix(a, b, c, d, x, y)` only.
    pub fn parse(text: &str) -> Result<Transform, ()> {
        let inner = text
            .strip_prefix("matrix(")
            .and_then(|t| t.strip_suffix(')'))
            .ok_or(())?;
        let values: Vec<f32> = inner
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
        let [a, b, c, d, x, y] = values[..] else {
            return Err(());
        };
        Ok(Transform(Matrix::affine(a, b, c, d, x, y)))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ColorStop {
    pub(crate) offset: f32,
    pub(crate) color: RGBA,
}

impl ColorStop {
    pub fn new(offset: f32, color: RGBA) -> ColorStop {
        ColorStop { offset, color }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Shadow {
    pub(crate) color: RGBA,
    pub(crate) dx: f32,
    pub(crate) dy: f32,
    pub(crate) radius: f32,
}

impl Shadow {
    pub fn new(color: RGBA, dx: f32, dy: f32, radius: f32) -> Shadow {
        Shadow {
            color,
            dx,
            dy,
            radius,
        }
    }
}

#[derive(Clone)]
pub struct RenderNode(pub(crate) Rc<Vec<Op>>);

impl RenderNode {
    /// Draws `viewport` of the recording into a texture, a pixel for each unit.
    pub fn render(&self, viewport: &Rect) -> Texture {
        let (w, h) = (
            viewport.width().ceil().max(1.0) as i32,
            viewport.height().ceil().max(1.0) as i32,
        );
        let bitmap = crate::ops::Bitmap::new(w, h);
        let canvas = bitmap.canvas();
        canvas.translate(-viewport.x(), -viewport.y());
        crate::ops::draw(&self.0, &canvas);
        Texture::from_bitmap(bitmap)
    }
}
