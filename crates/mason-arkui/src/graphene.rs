//! Points, rectangles and 4x4 matrices for row vectors.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point(f32, f32);

impl Point {
    pub fn new(x: f32, y: f32) -> Point {
        Point(x, y)
    }
    pub fn zero() -> Point {
        Point(0.0, 0.0)
    }
    pub fn x(&self) -> f32 {
        self.0
    }
    pub fn y(&self) -> f32 {
        self.1
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size(f32, f32);

impl Size {
    pub fn new(width: f32, height: f32) -> Size {
        Size(width, height)
    }
    pub fn width(&self) -> f32 {
        self.0
    }
    pub fn height(&self) -> f32 {
        self.1
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec4(pub(crate) [f32; 4]);

impl Vec4 {
    pub fn new(x: f32, y: f32, z: f32, w: f32) -> Vec4 {
        Vec4([x, y, z, w])
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        let (x, w) = if w < 0.0 { (x + w, -w) } else { (x, w) };
        let (y, h) = if h < 0.0 { (y + h, -h) } else { (y, h) };
        Rect { x, y, w, h }
    }
    pub fn zero() -> Rect {
        Rect::default()
    }
    pub fn x(&self) -> f32 {
        self.x
    }
    pub fn y(&self) -> f32 {
        self.y
    }
    pub fn width(&self) -> f32 {
        self.w
    }
    pub fn height(&self) -> f32 {
        self.h
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn top_left(&self) -> Point {
        Point(self.x, self.y)
    }
    pub fn offset_r(&self, dx: f32, dy: f32) -> Rect {
        Rect {
            x: self.x + dx,
            y: self.y + dy,
            ..*self
        }
    }
    pub fn intersection(&self, b: &Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(b.x), self.y.max(b.y));
        let (right, bottom) = (self.right().min(b.right()), self.bottom().min(b.bottom()));
        (right > x && bottom > y).then(|| Rect::new(x, y, right - x, bottom - y))
    }
    pub fn union(&self, b: &Rect) -> Rect {
        let (x, y) = (self.x.min(b.x), self.y.min(b.y));
        Rect::new(
            x,
            y,
            self.right().max(b.right()) - x,
            self.bottom().max(b.bottom()) - y,
        )
    }
    pub fn contains_point(&self, p: &Point) -> bool {
        p.0 >= self.x && p.0 <= self.right() && p.1 >= self.y && p.1 <= self.bottom()
    }
    pub fn inset(&mut self, dx: f32, dy: f32) {
        *self = Rect::new(
            self.x + dx,
            self.y + dy,
            (self.w - dx * 2.0).max(0.0),
            (self.h - dy * 2.0).max(0.0),
        );
    }
    pub fn offset(&mut self, dx: f32, dy: f32) {
        self.x += dx;
        self.y += dy;
    }
    pub(crate) fn corners(&self) -> [Point; 4] {
        [
            Point(self.x, self.y),
            Point(self.right(), self.y),
            Point(self.right(), self.bottom()),
            Point(self.x, self.bottom()),
        ]
    }
}

/// `m[row * 4 + column]`; a point is multiplied from the left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix(pub(crate) [f32; 16]);

impl Matrix {
    pub const IDENTITY: Matrix = Matrix([
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]);

    pub fn from_float(m: [f32; 16]) -> Matrix {
        Matrix(m)
    }

    pub(crate) fn translate(x: f32, y: f32) -> Matrix {
        let mut m = Matrix::IDENTITY;
        m.0[12] = x;
        m.0[13] = y;
        m
    }

    pub(crate) fn affine(a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) -> Matrix {
        let mut m = Matrix::translate(x, y);
        (m.0[0], m.0[1], m.0[4], m.0[5]) = (a, b, c, d);
        m
    }

    pub(crate) fn then(&self, next: &Matrix) -> Matrix {
        let (a, b) = (&self.0, &next.0);
        Matrix(std::array::from_fn(|i| {
            (0..4).map(|k| a[i / 4 * 4 + k] * b[k * 4 + i % 4]).sum()
        }))
    }

    pub(crate) fn map(&self, x: f32, y: f32) -> Point {
        let m = &self.0;
        let w = x * m[3] + y * m[7] + m[15];
        let w = if w == 0.0 { 1.0 } else { w };
        Point(
            (x * m[0] + y * m[4] + m[12]) / w,
            (x * m[1] + y * m[5] + m[13]) / w,
        )
    }

    pub fn transform_point(&self, p: &Point) -> Point {
        self.map(p.0, p.1)
    }

    pub fn transform_bounds(&self, r: &Rect) -> Rect {
        let points = r.corners().map(|p| self.map(p.0, p.1));
        let fold = |pick: fn(&Point) -> f32, by: fn(f32, f32) -> f32| {
            points.iter().map(pick).reduce(by).unwrap_or(0.0)
        };
        let (x, y) = (fold(Point::x, f32::min), fold(Point::y, f32::min));
        Rect::new(
            x,
            y,
            fold(Point::x, f32::max) - x,
            fold(Point::y, f32::max) - y,
        )
    }

    /// The part that maps points of the plane: column vectors, row-major.
    pub(crate) fn flat(&self) -> [f32; 9] {
        let m = &self.0;
        [m[0], m[4], m[12], m[1], m[5], m[13], m[3], m[7], m[15]]
    }

    pub(crate) fn from_flat(m: [f32; 9]) -> Matrix {
        let mut out = Matrix::IDENTITY;
        for (at, v) in [0, 4, 12, 1, 5, 13, 3, 7, 15].into_iter().zip(m) {
            out.0[at] = v;
        }
        out
    }

    pub fn inverse(&self) -> Option<Matrix> {
        let m = self.flat().map(f64::from);
        let minor = |a: usize, b: usize, c: usize, d: usize| m[a] * m[d] - m[b] * m[c];
        let det = m[0] * minor(4, 5, 7, 8) - m[1] * minor(3, 5, 6, 8) + m[2] * minor(3, 4, 6, 7);
        if det.abs() < 1e-12 {
            return None;
        }
        let out = [
            minor(4, 5, 7, 8),
            minor(2, 1, 8, 7),
            minor(1, 2, 4, 5),
            minor(5, 3, 8, 6),
            minor(0, 2, 6, 8),
            minor(2, 0, 5, 3),
            minor(3, 4, 6, 7),
            minor(1, 0, 7, 6),
            minor(0, 1, 3, 4),
        ];
        Some(Matrix::from_flat(out.map(|v| (v / det) as f32)))
    }

    pub(crate) fn is_translation(&self) -> bool {
        Matrix::translate(self.0[12], self.0[13]) == *self
    }
}
