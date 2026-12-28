//! SVG path data as absolute commands: M x y, L x y, C x1 y1 x2 y2 x y, Q x1 y1 x y, Z.
//! Arcs become cubics (SVG 1.1, F.6.5 and F.6.6).

pub const PATH_MOVE: f32 = 0.0;
pub const PATH_LINE: f32 = 1.0;
pub const PATH_CUBIC: f32 = 2.0;
pub const PATH_QUAD: f32 = 3.0;
pub const PATH_CLOSE: f32 = 4.0;

const PATH_COMMAND_LETTERS: &[u8] = b"MmLlHhVvCcSsQqTtAaZz";

/// One decoded command of the flat encoding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathSegment {
    Move(f32, f32),
    Line(f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Quad(f32, f32, f32, f32),
    Close,
}

impl PathSegment {
    /// The end point; `None` for a close.
    pub fn end(&self) -> Option<(f32, f32)> {
        match *self {
            PathSegment::Move(x, y) | PathSegment::Line(x, y) => Some((x, y)),
            PathSegment::Cubic(_, _, _, _, x, y) | PathSegment::Quad(_, _, x, y) => Some((x, y)),
            PathSegment::Close => None,
        }
    }

    /// Appends this command to a flat command list.
    pub fn push_to(&self, out: &mut Vec<f32>) {
        match *self {
            PathSegment::Move(x, y) => out.extend([PATH_MOVE, x, y]),
            PathSegment::Line(x, y) => out.extend([PATH_LINE, x, y]),
            PathSegment::Cubic(x1, y1, x2, y2, x, y) => out.extend([PATH_CUBIC, x1, y1, x2, y2, x, y]),
            PathSegment::Quad(x1, y1, x, y) => out.extend([PATH_QUAD, x1, y1, x, y]),
            PathSegment::Close => out.push(PATH_CLOSE),
        }
    }
}

/// Number of coordinates after a command tag; `None` for an unknown tag.
pub fn command_arity(tag: f32) -> Option<usize> {
    if tag == PATH_MOVE || tag == PATH_LINE {
        Some(2)
    } else if tag == PATH_CUBIC {
        Some(6)
    } else if tag == PATH_QUAD {
        Some(4)
    } else if tag == PATH_CLOSE {
        Some(0)
    } else {
        None
    }
}

/// Iterates a flat command list; stops at a malformed tail.
pub fn segments(commands: &[f32]) -> Segments<'_> {
    Segments { c: commands, i: 0 }
}

pub struct Segments<'a> {
    c: &'a [f32],
    i: usize,
}

impl Iterator for Segments<'_> {
    type Item = PathSegment;

    fn next(&mut self) -> Option<PathSegment> {
        let tag = *self.c.get(self.i)?;
        let n = command_arity(tag)?;
        let a = self.c.get(self.i + 1..self.i + 1 + n)?;
        self.i += 1 + n;
        Some(match n {
            0 => PathSegment::Close,
            2 if tag == PATH_MOVE => PathSegment::Move(a[0], a[1]),
            2 => PathSegment::Line(a[0], a[1]),
            4 => PathSegment::Quad(a[0], a[1], a[2], a[3]),
            _ => PathSegment::Cubic(a[0], a[1], a[2], a[3], a[4], a[5]),
        })
    }
}

/// Number of commands in a flat command list.
pub fn command_count(commands: &[f32]) -> usize {
    segments(commands).count()
}

pub(crate) fn is_wsp(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c')
}

/// SVG number and separator scanner shared by path data and SVG attribute lists.
pub(crate) struct Scanner<'a> {
    pub d: &'a [u8],
    pub i: usize,
}

impl<'a> Scanner<'a> {
    pub fn new(s: &'a str) -> Self {
        Scanner { d: s.as_bytes(), i: 0 }
    }

    pub fn at_end(&self) -> bool {
        self.i >= self.d.len()
    }

    pub fn skip_wsp(&mut self) {
        while self.i < self.d.len() && is_wsp(self.d[self.i]) {
            self.i += 1;
        }
    }

    /// White space with at most one comma.
    pub fn skip_comma_wsp(&mut self) {
        self.skip_wsp();
        if self.i < self.d.len() && self.d[self.i] == b',' {
            self.i += 1;
            self.skip_wsp();
        }
    }

    /// An SVG number: `-1`, `.5`, `1.5` (so `1.5.5` is two numbers), `1e-3`.
    pub fn number(&mut self) -> Option<f64> {
        let d = self.d;
        let n = d.len();
        let start = self.i;
        let mut j = start;
        if j < n && matches!(d[j], b'+' | b'-') {
            j += 1;
        }
        let mut digits = 0;
        while j < n && d[j].is_ascii_digit() {
            j += 1;
            digits += 1;
        }
        if j < n && d[j] == b'.' {
            j += 1;
            while j < n && d[j].is_ascii_digit() {
                j += 1;
                digits += 1;
            }
        }
        if digits == 0 {
            return None;
        }
        if j < n && matches!(d[j], b'e' | b'E') {
            let mut k = j + 1;
            if k < n && matches!(d[k], b'+' | b'-') {
                k += 1;
            }
            if k < n && d[k].is_ascii_digit() {
                while k < n && d[k].is_ascii_digit() {
                    k += 1;
                }
                j = k;
            }
        }
        let v: f64 = std::str::from_utf8(&d[start..j]).ok()?.parse().ok()?;
        if !v.is_finite() {
            return None;
        }
        self.i = j;
        Some(v)
    }

    /// An arc flag: a single `0` or `1`, which needs no separator from what follows.
    pub fn flag(&mut self) -> Option<bool> {
        let c = *self.d.get(self.i)?;
        if c != b'0' && c != b'1' {
            return None;
        }
        self.i += 1;
        Some(c == b'1')
    }
}

fn finite_f32(v: f64) -> Option<f32> {
    let f = v as f32;
    f.is_finite().then_some(f)
}

#[derive(Default)]
struct Out {
    data: Vec<f32>,
    count: usize,
}

impl Out {
    fn push(&mut self, seg: PathSegment) {
        seg.push_to(&mut self.data);
        self.count += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn append_arc(out: &mut Out, x1: f64, y1: f64, rx: f64, ry: f64, angle: f64, large: bool, sweep: bool, x2: f64, y2: f64) {
    if x1 == x2 && y1 == y2 {
        return;
    }
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 {
        out.push(PathSegment::Line(x2 as f32, y2 as f32));
        return;
    }
    let phi = (angle % 360.0).to_radians();
    let (sin_phi, cos_phi) = (phi.sin(), phi.cos());
    let dx2 = (x1 - x2) / 2.0;
    let dy2 = (y1 - y2) / 2.0;
    let x1p = cos_phi * dx2 + sin_phi * dy2;
    let y1p = -sin_phi * dx2 + cos_phi * dy2;
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }
    if !rx.is_finite() || !ry.is_finite() {
        out.push(PathSegment::Line(x2 as f32, y2 as f32));
        return;
    }
    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let num = rx2 * ry2 - rx2 * y1p * y1p - ry2 * x1p * x1p;
    let den = rx2 * y1p * y1p + ry2 * x1p * x1p;
    let mut coef = if den == 0.0 { 0.0 } else { 0f64.max(num / den).sqrt() };
    if large == sweep {
        coef = -coef;
    }
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * -(ry * x1p / rx);
    let cx = cos_phi * cxp - sin_phi * cyp + (x1 + x2) / 2.0;
    let cy = sin_phi * cxp + cos_phi * cyp + (y1 + y2) / 2.0;
    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let theta1 = uy.atan2(ux);
    let mut d_theta = (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    if !cx.is_finite() || !cy.is_finite() || !theta1.is_finite() || !d_theta.is_finite() {
        out.push(PathSegment::Line(x2 as f32, y2 as f32));
        return;
    }
    if !sweep && d_theta > 0.0 {
        d_theta -= 2.0 * std::f64::consts::PI;
    } else if sweep && d_theta < 0.0 {
        d_theta += 2.0 * std::f64::consts::PI;
    }

    let segments = ((d_theta.abs() / (std::f64::consts::PI / 2.0) - 1e-7).ceil() as i64).max(1);
    let delta = d_theta / segments as f64;
    let t = 4.0 / 3.0 * (delta / 4.0).tan();
    let map_x = |u: f64, v: f64| cx + rx * cos_phi * u - ry * sin_phi * v;
    let map_y = |u: f64, v: f64| cy + rx * sin_phi * u + ry * cos_phi * v;
    let start_len = out.data.len();
    let start_count = out.count;
    let mut a1 = theta1;
    for i in 0..segments {
        let a2 = a1 + delta;
        let (c1, s1, c2, s2) = (a1.cos(), a1.sin(), a2.cos(), a2.sin());
        let last = i == segments - 1;
        let coords = [
            map_x(c1 - t * s1, s1 + t * c1) as f32,
            map_y(c1 - t * s1, s1 + t * c1) as f32,
            map_x(c2 + t * s2, s2 - t * c2) as f32,
            map_y(c2 + t * s2, s2 - t * c2) as f32,
            (if last { x2 } else { map_x(c2, s2) }) as f32,
            (if last { y2 } else { map_y(c2, s2) }) as f32,
        ];
        if !coords.iter().all(|v| v.is_finite()) {
            out.data.truncate(start_len);
            out.count = start_count;
            out.push(PathSegment::Line(x2 as f32, y2 as f32));
            return;
        }
        out.push(PathSegment::Cubic(
            coords[0], coords[1], coords[2], coords[3], coords[4], coords[5],
        ));
        a1 = a2;
    }
}

/// Path data as flat absolute commands, up to the last complete segment; empty without a leading moveto.
pub fn path_commands(d: &str) -> Vec<f32> {
    parse(d, None)
}

/// As [`path_commands`]; fills `vertex_ends` per command with false where it ends inside an arc (not a path vertex).
pub fn path_commands_with_vertex_ends(d: &str, vertex_ends: &mut Vec<bool>) -> Vec<f32> {
    parse(d, Some(vertex_ends))
}

fn parse(d: &str, vertex_ends: Option<&mut Vec<bool>>) -> Vec<f32> {
    let mut out = Out::default();
    let mut arc_inner = Vec::new();
    let mut sc = Scanner::new(d);
    let mut cmd = b' ';
    let (mut cx, mut cy, mut sx, mut sy) = (0f64, 0f64, 0f64, 0f64);
    // The last cubic second control point or quadratic control point, for S and T.
    let (mut last_cubic, mut last_quad) = (false, false);
    let (mut ctrl_x, mut ctrl_y) = (0f64, 0f64);
    // A drawing command straight after Z starts at the subpath start.
    let mut need_move = false;

    macro_rules! num {
        () => {
            match sc.number() {
                Some(v) => v,
                None => break,
            }
        };
    }
    macro_rules! coord {
        ($v:expr) => {
            match finite_f32($v) {
                Some(f) => f,
                None => break,
            }
        };
    }
    macro_rules! ensure_move {
        () => {
            if need_move {
                out.push(PathSegment::Move(cx as f32, cy as f32));
                need_move = false;
            }
        };
    }

    sc.skip_wsp();
    while !sc.at_end() {
        let c = sc.d[sc.i];
        if PATH_COMMAND_LETTERS.contains(&c) {
            cmd = c;
            sc.i += 1;
            sc.skip_wsp();
        } else if cmd == b' ' || cmd == b'Z' || cmd == b'z' {
            break;
        }
        if out.count == 0 && cmd != b'M' && cmd != b'm' {
            break;
        }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { (cx, cy) } else { (0.0, 0.0) };
        match cmd {
            b'M' | b'm' => {
                let x = num!();
                sc.skip_comma_wsp();
                let y = num!();
                let (nx, ny) = (ox + x, oy + y);
                let (fx, fy) = (coord!(nx), coord!(ny));
                cx = nx;
                cy = ny;
                sx = cx;
                sy = cy;
                out.push(PathSegment::Move(fx, fy));
                need_move = false;
                last_cubic = false;
                last_quad = false;
                // Further pairs are implicit linetos.
                cmd = if rel { b'l' } else { b'L' };
            }
            b'L' | b'l' => {
                let x = num!();
                sc.skip_comma_wsp();
                let y = num!();
                let (nx, ny) = (ox + x, oy + y);
                let (fx, fy) = (coord!(nx), coord!(ny));
                ensure_move!();
                cx = nx;
                cy = ny;
                out.push(PathSegment::Line(fx, fy));
                last_cubic = false;
                last_quad = false;
            }
            b'H' | b'h' => {
                let x = num!();
                let nx = ox + x;
                let (fx, fy) = (coord!(nx), coord!(cy));
                ensure_move!();
                cx = nx;
                out.push(PathSegment::Line(fx, fy));
                last_cubic = false;
                last_quad = false;
            }
            b'V' | b'v' => {
                let y = num!();
                let ny = oy + y;
                let (fx, fy) = (coord!(cx), coord!(ny));
                ensure_move!();
                cy = ny;
                out.push(PathSegment::Line(fx, fy));
                last_cubic = false;
                last_quad = false;
            }
            b'C' | b'c' | b'S' | b's' => {
                let (x1, y1) = if cmd == b'S' || cmd == b's' {
                    if last_cubic {
                        (2.0 * cx - ctrl_x, 2.0 * cy - ctrl_y)
                    } else {
                        (cx, cy)
                    }
                } else {
                    let x1 = ox + num!();
                    sc.skip_comma_wsp();
                    let y1 = oy + num!();
                    sc.skip_comma_wsp();
                    (x1, y1)
                };
                let x2 = ox + num!();
                sc.skip_comma_wsp();
                let y2 = oy + num!();
                sc.skip_comma_wsp();
                let x = ox + num!();
                sc.skip_comma_wsp();
                let y = oy + num!();
                let (fx1, fy1, fx2, fy2, fx, fy) = (
                    coord!(x1),
                    coord!(y1),
                    coord!(x2),
                    coord!(y2),
                    coord!(x),
                    coord!(y),
                );
                ensure_move!();
                out.push(PathSegment::Cubic(fx1, fy1, fx2, fy2, fx, fy));
                ctrl_x = x2;
                ctrl_y = y2;
                cx = x;
                cy = y;
                last_cubic = true;
                last_quad = false;
            }
            b'Q' | b'q' | b'T' | b't' => {
                let (x1, y1) = if cmd == b'T' || cmd == b't' {
                    if last_quad {
                        (2.0 * cx - ctrl_x, 2.0 * cy - ctrl_y)
                    } else {
                        (cx, cy)
                    }
                } else {
                    let x1 = ox + num!();
                    sc.skip_comma_wsp();
                    let y1 = oy + num!();
                    sc.skip_comma_wsp();
                    (x1, y1)
                };
                let x = ox + num!();
                sc.skip_comma_wsp();
                let y = oy + num!();
                let (fx1, fy1, fx, fy) = (coord!(x1), coord!(y1), coord!(x), coord!(y));
                ensure_move!();
                out.push(PathSegment::Quad(fx1, fy1, fx, fy));
                ctrl_x = x1;
                ctrl_y = y1;
                cx = x;
                cy = y;
                last_cubic = false;
                last_quad = true;
            }
            b'A' | b'a' => {
                let rx = num!();
                sc.skip_comma_wsp();
                let ry = num!();
                sc.skip_comma_wsp();
                let rot = num!();
                sc.skip_comma_wsp();
                let Some(large) = sc.flag() else { break };
                sc.skip_comma_wsp();
                let Some(sweep) = sc.flag() else { break };
                sc.skip_comma_wsp();
                let x = ox + num!();
                sc.skip_comma_wsp();
                let y = oy + num!();
                let _ = (coord!(x), coord!(y));
                ensure_move!();
                let before = out.count;
                append_arc(&mut out, cx, cy, rx, ry, rot, large, sweep, x, y);
                if out.count - before > 1 {
                    arc_inner.extend(before..out.count - 1);
                }
                cx = x;
                cy = y;
                last_cubic = false;
                last_quad = false;
            }
            b'Z' | b'z' => {
                out.push(PathSegment::Close);
                cx = sx;
                cy = sy;
                need_move = true;
                last_cubic = false;
                last_quad = false;
            }
            _ => break,
        }
        sc.skip_comma_wsp();
    }
    if let Some(ends) = vertex_ends {
        ends.clear();
        ends.resize(out.count, true);
        for k in arc_inner {
            ends[k] = false;
        }
    }
    out.data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_and_relative() {
        assert_eq!(
            path_commands("M10 10 h 20 v20 H10 z"),
            vec![PATH_MOVE, 10.0, 10.0, PATH_LINE, 30.0, 10.0, PATH_LINE, 30.0, 30.0, PATH_LINE, 10.0, 30.0, PATH_CLOSE]
        );
        assert_eq!(path_commands("m5,5 10,0"), vec![PATH_MOVE, 5.0, 5.0, PATH_LINE, 15.0, 5.0]);
    }

    #[test]
    fn packed_numbers() {
        assert_eq!(path_commands("M.5.5L1e1-2"), vec![PATH_MOVE, 0.5, 0.5, PATH_LINE, 10.0, -2.0]);
    }

    #[test]
    fn smooth_curves_reflect() {
        let c = path_commands("M0 0 C 0 10 10 10 10 0 S 20 -10 20 0");
        assert_eq!(&c[10..], &[PATH_CUBIC, 10.0, -10.0, 20.0, -10.0, 20.0, 0.0]);
        let q = path_commands("M0 0 Q 5 10 10 0 T 20 0");
        assert_eq!(&q[8..], &[PATH_QUAD, 15.0, -10.0, 20.0, 0.0]);
    }

    #[test]
    fn arcs_become_cubics() {
        let c = path_commands("M0 0 A 10 10 0 0 1 20 0");
        assert_eq!(c[3], PATH_CUBIC);
        assert_eq!(c.len(), 3 + 2 * 7);
        assert_eq!(&c[c.len() - 2..], &[20.0, 0.0]);
        let mut ends = Vec::new();
        path_commands_with_vertex_ends("M0 0 A 10 10 0 0 1 20 0 L 30 0", &mut ends);
        assert_eq!(ends, vec![true, false, true, true]);
    }

    #[test]
    fn stops_at_errors() {
        assert!(path_commands("L 1 1").is_empty());
        assert_eq!(path_commands("M1 1 L 2"), vec![PATH_MOVE, 1.0, 1.0]);
        assert_eq!(path_commands("M1 1 X 2 2"), vec![PATH_MOVE, 1.0, 1.0]);
        assert_eq!(path_commands("M1 1 L,2 2"), vec![PATH_MOVE, 1.0, 1.0]);
        assert_eq!(path_commands("M1,,1"), Vec::<f32>::new());
    }

    #[test]
    fn segment_after_close_starts_at_subpath_start() {
        assert_eq!(
            path_commands("M1 1 h1 z l0 1"),
            vec![PATH_MOVE, 1.0, 1.0, PATH_LINE, 2.0, 1.0, PATH_CLOSE, PATH_MOVE, 1.0, 1.0, PATH_LINE, 1.0, 2.0]
        );
    }

    #[test]
    fn segments_round_trip() {
        let c = path_commands("M0 0 L1 2 C1 2 3 4 5 6 Q7 8 9 10 Z");
        let mut back = Vec::new();
        for s in segments(&c) {
            s.push_to(&mut back);
        }
        assert_eq!(back, c);
        assert_eq!(command_count(&c), 5);
    }

    #[test]
    fn non_finite_numbers_and_extreme_arcs_stay_finite() {
        assert_eq!(path_commands("M 0 0 L 1e500 0"), vec![PATH_MOVE, 0.0, 0.0]);
        assert_eq!(path_commands("M 0 0 L 1e50 0"), vec![PATH_MOVE, 0.0, 0.0]);
        assert!(path_commands("M 1e50 0 L 10 0").is_empty());
        assert_eq!(path_commands("M 3e38 0 l 3e38 0"), vec![PATH_MOVE, 3e38, 0.0]);
        assert_eq!(path_commands("M 0 0 A 10 10 0 0 1 1e50 0"), vec![PATH_MOVE, 0.0, 0.0]);
        assert_eq!(path_commands("M 0 0 A 1e200 10 0 0 1 1e50 0"), vec![PATH_MOVE, 0.0, 0.0]);
        assert_eq!(path_commands("M 0 0 C 1e50 0 0 0 10 0"), vec![PATH_MOVE, 0.0, 0.0]);
        assert_eq!(
            path_commands("M 0 0 A 1e200 10 0 0 1 10 0"),
            vec![PATH_MOVE, 0.0, 0.0, PATH_LINE, 10.0, 0.0]
        );
        assert_eq!(
            path_commands("M 0 0 A 1e-200 10 0 0 1 10 0"),
            vec![PATH_MOVE, 0.0, 0.0, PATH_LINE, 10.0, 0.0]
        );
        let huge = path_commands("M 0 0 A 1e50 10 0 0 1 10 0");
        assert!(huge.iter().all(|v| v.is_finite()));
        assert_eq!(&huge[huge.len() - 2..], &[10.0, 0.0]);
    }
}
