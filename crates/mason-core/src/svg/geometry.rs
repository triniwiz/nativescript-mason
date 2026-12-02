//! Numbers, lengths, transforms, basic shapes, bounds and marker vertices.

use super::lexical::{is_java_space, jvm_trim};
use super::model::{Affine, Bounds};
use crate::css::path::{command_arity, is_wsp, segments, PathSegment, Scanner, PATH_CLOSE};

pub const IDENTITY: Affine = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

const KAPPA: f64 = 0.5522847498307936;

/// Length units in user units per unit; `%` is handled by the caller.
const LENGTH_UNITS: [(&str, f64); 9] = [
    ("", 1.0),
    ("px", 1.0),
    ("pt", 4.0 / 3.0),
    ("pc", 16.0),
    ("in", 96.0),
    ("cm", 96.0 / 2.54),
    ("mm", 96.0 / 25.4),
    ("em", 16.0),
    ("ex", 8.0),
];

/// `Math.min`: NaN wins.
pub(super) fn java_min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else {
        a.min(b)
    }
}

/// `Math.max`: NaN wins.
pub(super) fn java_max(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else {
        a.max(b)
    }
}

/// Every number in a list such as `points`, `viewBox` or `stroke-dasharray`, up to the first non-number.
pub fn parse_number_list(value: &str) -> Vec<f64> {
    let mut sc = Scanner::new(value);
    let mut out = Vec::new();
    sc.skip_wsp();
    while !sc.at_end() {
        let Some(v) = sc.number() else { break };
        out.push(v);
        sc.skip_comma_wsp();
    }
    out
}

/// A length in user units: plain, px, the absolute units, em/ex at 16px, % of `percent_basis`.
pub fn parse_length(raw: Option<&str>, percent_basis: f32) -> Option<f32> {
    let v = jvm_trim(raw?);
    if v.is_empty() {
        return None;
    }
    let mut sc = Scanner::new(v);
    let n = sc.number()?;
    let unit = jvm_trim(&v[sc.i..]).to_lowercase();
    let scale = if unit == "%" { percent_basis as f64 / 100.0 } else { LENGTH_UNITS.iter().find(|(u, _)| *u == unit)?.1 };
    Some((n * scale) as f32)
}

/// Lengths in a list attribute such as a text's `x` or `dx`, up to the first invalid one.
pub(super) fn parse_length_list(raw: Option<&str>, percent_basis: f32) -> Vec<f32> {
    let mut out = Vec::new();
    let Some(raw) = raw else { return out };
    for token in raw.split([',', ' ', '\t', '\n', '\r']) {
        if token.is_empty() {
            continue;
        }
        match parse_length(Some(token), percent_basis) {
            Some(v) => out.push(v),
            None => break,
        }
    }
    out
}

/// `preserveAspectRatio` as (align x, align y, slice); `None` alignment means `none`.
pub fn parse_preserve_aspect_ratio(raw: Option<&str>) -> (Option<i8>, Option<i8>, bool) {
    let Some(raw) = raw else { return (Some(0), Some(0), false) };
    let mut parts = jvm_trim(raw).split(is_java_space).filter(|p| !p.is_empty());
    let align = parts.next().unwrap_or("");
    let slice = parts.next() == Some("slice");
    if align == "none" {
        return (None, None, slice);
    }
    if align.len() == 8 && align.is_ascii() && align.starts_with('x') {
        let part = |s: &str| match s {
            "Min" => -1,
            "Max" => 1,
            _ => 0,
        };
        return (Some(part(&align[1..4])), Some(part(&align[5..8])), slice);
    }
    (Some(0), Some(0), slice)
}

// MARK: transforms

/// `m * n`: apply n first, then m.
pub fn multiply(m: &Affine, n: &Affine) -> Affine {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}

pub(super) fn translation(x: f32, y: f32) -> Affine {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

/// The unit square onto bounds `b`.
pub(super) fn box_transform(b: &Bounds) -> Affine {
    [b[2] - b[0], 0.0, 0.0, b[3] - b[1], b[0], b[1]]
}

/// A `transform` list (matrix, translate, scale, rotate, skewX, skewY); `None` if malformed.
pub fn parse_transform(value: &str) -> Option<Affine> {
    let mut result = IDENTITY;
    let s = value.as_bytes();
    let mut i = 0;
    while i < s.len() {
        while i < s.len() && (is_wsp(s[i]) || s[i] == b',') {
            i += 1;
        }
        if i >= s.len() {
            break;
        }
        let name_start = i;
        while i < s.len() && s[i].is_ascii_alphabetic() {
            i += 1;
        }
        let name = &value[name_start..i];
        while i < s.len() && is_wsp(s[i]) {
            i += 1;
        }
        if name.is_empty() || i >= s.len() || s[i] != b'(' {
            return None;
        }
        let close = i + value[i..].find(')')?;
        let args: Vec<f32> = parse_number_list(&value[i + 1..close]).into_iter().map(|v| v as f32).collect();
        i = close + 1;
        let t = match (name, args.len()) {
            ("matrix", 6) => [args[0], args[1], args[2], args[3], args[4], args[5]],
            ("translate", 1) => translation(args[0], 0.0),
            ("translate", 2) => translation(args[0], args[1]),
            ("scale", 1) => [args[0], 0.0, 0.0, args[0], 0.0, 0.0],
            ("scale", 2) => [args[0], 0.0, 0.0, args[1], 0.0, 0.0],
            ("rotate", 1 | 3) => {
                let a = (args[0] as f64).to_radians();
                let (c, sn) = (a.cos() as f32, a.sin() as f32);
                let r = [c, sn, -sn, c, 0.0, 0.0];
                if args.len() == 3 {
                    multiply(&multiply(&translation(args[1], args[2]), &r), &translation(-args[1], -args[2]))
                } else {
                    r
                }
            }
            ("skewX", 1) => [1.0, 0.0, (args[0] as f64).to_radians().tan() as f32, 1.0, 0.0, 0.0],
            ("skewY", 1) => [1.0, (args[0] as f64).to_radians().tan() as f32, 0.0, 1.0, 0.0, 0.0],
            _ => return None,
        };
        result = multiply(&result, &t);
    }
    Some(result)
}

// MARK: basic shapes

pub fn ellipse_commands(cx: f32, cy: f32, rx: f32, ry: f32) -> Vec<f32> {
    if rx <= 0.0 || ry <= 0.0 {
        return Vec::new();
    }
    let kx = (KAPPA * rx as f64) as f32;
    let ky = (KAPPA * ry as f64) as f32;
    let mut out = Vec::with_capacity(32);
    for s in [
        PathSegment::Move(cx + rx, cy),
        PathSegment::Cubic(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry),
        PathSegment::Cubic(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy),
        PathSegment::Cubic(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry),
        PathSegment::Cubic(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy),
        PathSegment::Close,
    ] {
        s.push_to(&mut out);
    }
    out
}

/// A rect, rounded when rx/ry are given; a missing one copies the other, both clamp to half.
pub fn rect_commands(x: f32, y: f32, w: f32, h: f32, rx: Option<f32>, ry: Option<f32>) -> Vec<f32> {
    if w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    let rx_in = rx.filter(|v| *v >= 0.0);
    let ry_in = ry.filter(|v| *v >= 0.0);
    let rx = rx_in.or(ry_in).unwrap_or(0.0);
    let ry = ry_in.unwrap_or(rx);
    let rx = java_min(rx, w / 2.0);
    let ry = java_min(ry, h / 2.0);
    let mut out = Vec::new();
    if rx <= 0.0 || ry <= 0.0 {
        for s in [
            PathSegment::Move(x, y),
            PathSegment::Line(x + w, y),
            PathSegment::Line(x + w, y + h),
            PathSegment::Line(x, y + h),
            PathSegment::Close,
        ] {
            s.push_to(&mut out);
        }
        return out;
    }
    let kx = (KAPPA * rx as f64) as f32;
    let ky = (KAPPA * ry as f64) as f32;
    let r = x + w;
    let b = y + h;
    for s in [
        PathSegment::Move(x + rx, y),
        PathSegment::Line(r - rx, y),
        PathSegment::Cubic(r - rx + kx, y, r, y + ry - ky, r, y + ry),
        PathSegment::Line(r, b - ry),
        PathSegment::Cubic(r, b - ry + ky, r - rx + kx, b, r - rx, b),
        PathSegment::Line(x + rx, b),
        PathSegment::Cubic(x + rx - kx, b, x, b - ry + ky, x, b - ry),
        PathSegment::Line(x, y + ry),
        PathSegment::Cubic(x, y + ry - ky, x + rx - kx, y, x + rx, y),
        PathSegment::Close,
    ] {
        s.push_to(&mut out);
    }
    out
}

/// A polyline or polygon from `points`; an odd trailing coordinate is dropped.
pub fn poly_commands(points: &str, close: bool) -> Vec<f32> {
    let nums = parse_number_list(points);
    let count = nums.len() / 2;
    if count < 2 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(count * 3 + 1);
    for i in 0..count {
        let (x, y) = (nums[i * 2] as f32, nums[i * 2 + 1] as f32);
        let s = if i == 0 { PathSegment::Move(x, y) } else { PathSegment::Line(x, y) };
        s.push_to(&mut out);
    }
    if close {
        out.push(PATH_CLOSE);
    }
    out
}

/// Moves every point of `commands` by (dx, dy).
pub(super) fn translate_commands(commands: &mut [f32], dx: f32, dy: f32) {
    if dx == 0.0 && dy == 0.0 {
        return;
    }
    let mut i = 0;
    while i < commands.len() {
        let Some(n) = command_arity(commands[i]) else { return };
        if i + n >= commands.len() {
            return;
        }
        for k in 0..n {
            commands[i + 1 + k] += if k % 2 == 0 { dx } else { dy };
        }
        i += 1 + n;
    }
}

// MARK: bounds

/// Roots in (0, 1) of a t^2 + b t + c.
fn unit_roots(a: f64, b: f64, c: f64) -> ([f64; 2], usize) {
    let mut out = [0.0; 2];
    let mut n = 0;
    let mut add = |t: f64| {
        if t > 0.0 && t < 1.0 {
            out[n] = t;
            n += 1;
        }
    };
    if a.abs() < 1e-12 {
        if b.abs() > 1e-12 {
            add(-c / b);
        }
    } else {
        let disc = b * b - 4.0 * a * c;
        if disc >= 0.0 {
            let sq = disc.sqrt();
            add((-b + sq) / (2.0 * a));
            add((-b - sq) / (2.0 * a));
        }
    }
    (out, n)
}

/// Exact bounds of a path's geometry, or `None` when it has no points.
pub fn path_bounds(commands: &[f32]) -> Option<Bounds> {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f32::MAX, f32::MAX, -f32::MAX, -f32::MAX);
    let mut any = false;
    let mut add = |x: f32, y: f32| {
        any = true;
        min_x = java_min(min_x, x);
        min_y = java_min(min_y, y);
        max_x = java_max(max_x, x);
        max_y = java_max(max_y, y);
    };
    let (mut px, mut py) = (0f32, 0f32);
    for s in segments(commands) {
        match s {
            PathSegment::Move(x, y) | PathSegment::Line(x, y) => {
                add(x, y);
                px = x;
                py = y;
            }
            PathSegment::Cubic(x1, y1, x2, y2, x, y) => {
                add(x, y);
                let axis = |p0: f32, p1: f32, p2: f32, p3: f32| {
                    unit_roots((-p0 + 3.0 * p1 - 3.0 * p2 + p3) as f64, (2.0 * (p0 - 2.0 * p1 + p2)) as f64, (p1 - p0) as f64)
                };
                let (tx, nx) = axis(px, x1, x2, x);
                let (ty, ny) = axis(py, y1, y2, y);
                for &t in tx[..nx].iter().chain(&ty[..ny]) {
                    let u = 1.0 - t;
                    let at = |p0: f32, p1: f32, p2: f32, p3: f32| {
                        (u * u * u * p0 as f64 + 3.0 * u * u * t * p1 as f64 + 3.0 * u * t * t * p2 as f64 + t * t * t * p3 as f64) as f32
                    };
                    add(at(px, x1, x2, x), at(py, y1, y2, y));
                }
                px = x;
                py = y;
            }
            PathSegment::Quad(x1, y1, x, y) => {
                add(x, y);
                let axis = |p0: f32, p1: f32, p2: f32| unit_roots(0.0, (2.0 * (p0 - 2.0 * p1 + p2)) as f64, (2.0 * (p1 - p0)) as f64);
                let (tx, nx) = axis(px, x1, x);
                let (ty, ny) = axis(py, y1, y);
                for &t in tx[..nx].iter().chain(&ty[..ny]) {
                    let u = 1.0 - t;
                    let at = |p0: f32, p1: f32, p2: f32| (u * u * p0 as f64 + 2.0 * u * t * p1 as f64 + t * t * p2 as f64) as f32;
                    add(at(px, x1, x), at(py, y1, y));
                }
                px = x;
                py = y;
            }
            PathSegment::Close => {}
        }
    }
    any.then_some([min_x, min_y, max_x, max_y])
}

/// Bounds of `b` after affine `m`.
pub(super) fn transform_bounds(m: &Affine, b: &Bounds) -> Bounds {
    let mut xs = [0f32; 4];
    let mut ys = [0f32; 4];
    let mut k = 0;
    for x in [b[0], b[2]] {
        for y in [b[1], b[3]] {
            xs[k] = m[0] * x + m[2] * y + m[4];
            ys[k] = m[1] * x + m[3] * y + m[5];
            k += 1;
        }
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (xs[0], ys[0], xs[0], ys[0]);
    for q in 1..4 {
        min_x = java_min(min_x, xs[q]);
        min_y = java_min(min_y, ys[q]);
        max_x = java_max(max_x, xs[q]);
        max_y = java_max(max_y, ys[q]);
    }
    [min_x, min_y, max_x, max_y]
}

pub(super) fn union_bounds(a: Option<Bounds>, b: Option<Bounds>) -> Option<Bounds> {
    match (a, b) {
        (None, b) => b,
        (a, None) => a,
        (Some(a), Some(b)) => Some([java_min(a[0], b[0]), java_min(a[1], b[1]), java_max(a[2], b[2]), java_max(a[3], b[3])]),
    }
}

// MARK: marker vertices

/// A vertex markers sit on, with the directions (degrees) of the segments into and out of it;
/// `None` where there is none or it has no length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkerVertex {
    pub x: f32,
    pub y: f32,
    pub in_angle: Option<f32>,
    pub out_angle: Option<f32>,
}

impl MarkerVertex {
    fn new(x: f32, y: f32, in_angle: Option<f32>, out_angle: Option<f32>) -> Self {
        MarkerVertex { x, y, in_angle, out_angle }
    }

    /// The `orient="auto"` angle: the bisector where the path turns.
    pub fn auto_angle(&self) -> f32 {
        let Some(mut i) = self.in_angle else { return self.out_angle.unwrap_or(0.0) };
        let Some(o) = self.out_angle else { return i };
        if (i - o).abs() > 180.0 {
            i += 360.0;
        }
        (i + o) / 2.0
    }
}

fn direction(x0: f32, y0: f32, x1: f32, y1: f32) -> Option<f32> {
    if x0 == x1 && y0 == y1 {
        return None;
    }
    Some(((y1 - y0) as f64).atan2((x1 - x0) as f64).to_degrees() as f32)
}

/// The vertices of a path in order. `vertex_ends` (from path parsing) marks commands that end inside
/// an arc. A closed subpath ends at its start, and both its ends take the turn there.
pub fn marker_vertices(commands: &[f32], vertex_ends: Option<&[bool]>) -> Vec<MarkerVertex> {
    let mut out: Vec<MarkerVertex> = Vec::new();
    let (mut cx, mut cy, mut sx, mut sy) = (0f32, 0f32, 0f32, 0f32);
    let mut start: Option<usize> = None;
    for (i, c) in segments(commands).enumerate() {
        let (d0, d1, ex, ey) = match c {
            PathSegment::Move(x, y) => {
                out.push(MarkerVertex::new(x, y, None, None));
                start = Some(out.len() - 1);
                (cx, cy, sx, sy) = (x, y, x, y);
                continue;
            }
            PathSegment::Close => {
                let Some(st) = start else { continue };
                let d = direction(cx, cy, sx, sy);
                let last = out.len() - 1;
                if d.is_some() && out[last].out_angle.is_none() {
                    out[last].out_angle = d;
                }
                let in_angle = d.or(out[last].in_angle);
                out[st].in_angle = in_angle;
                let st_out = out[st].out_angle;
                out.push(MarkerVertex::new(sx, sy, in_angle, st_out));
                cx = sx;
                cy = sy;
                continue;
            }
            PathSegment::Line(x, y) => {
                let d = direction(cx, cy, x, y);
                (d, d, x, y)
            }
            PathSegment::Quad(x1, y1, x, y) => (
                direction(cx, cy, x1, y1).or_else(|| direction(cx, cy, x, y)),
                direction(x1, y1, x, y).or_else(|| direction(cx, cy, x, y)),
                x,
                y,
            ),
            PathSegment::Cubic(x1, y1, x2, y2, x, y) => (
                direction(cx, cy, x1, y1).or_else(|| direction(cx, cy, x2, y2)).or_else(|| direction(cx, cy, x, y)),
                direction(x2, y2, x, y).or_else(|| direction(x1, y1, x, y)).or_else(|| direction(cx, cy, x, y)),
                x,
                y,
            ),
        };
        if start.is_none() {
            continue;
        }
        let last = out.len() - 1;
        if out[last].out_angle.is_none() {
            out[last].out_angle = d0;
        }
        if vertex_ends.and_then(|e| e.get(i)) != Some(&false) {
            out.push(MarkerVertex::new(ex, ey, d1, None));
        }
        cx = ex;
        cy = ey;
    }
    out
}
