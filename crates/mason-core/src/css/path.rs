//! SVG path data as absolute commands: M x y, L x y, C x1 y1 x2 y2 x y, Q x1 y1 x y, Z.
//! Arcs become cubics (SVG 2, appendix B.2.4).

pub const PATH_MOVE: f32 = 0.0;
pub const PATH_LINE: f32 = 1.0;
pub const PATH_CUBIC: f32 = 2.0;
pub const PATH_QUAD: f32 = 3.0;
pub const PATH_CLOSE: f32 = 4.0;

#[allow(clippy::too_many_arguments)]
fn arc_to_cubics(out: &mut Vec<f32>, x1: f64, y1: f64, rx: f64, ry: f64, rotation: f64, large: bool, sweep: bool, x2: f64, y2: f64) {
    if x1 == x2 && y1 == y2 {
        return;
    }
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 {
        out.extend([PATH_LINE, x2 as f32, y2 as f32]);
        return;
    }
    let (sin, cos) = rotation.to_radians().sin_cos();
    let dx = (x1 - x2) / 2.0;
    let dy = (y1 - y2) / 2.0;
    let x1p = cos * dx + sin * dy;
    let y1p = -sin * dx + cos * dy;
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let coef = if large == sweep { -1.0 } else { 1.0 } * (num / den).max(0.0).sqrt();
    let cxp = coef * rx * y1p / ry;
    let cyp = -coef * ry * x1p / rx;
    let cx = cos * cxp - sin * cyp + (x1 + x2) / 2.0;
    let cy = sin * cxp + cos * cyp + (y1 + y2) / 2.0;
    let angle = |ux: f64, uy: f64, vx: f64, vy: f64| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let theta = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut delta = angle((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry);
    if !sweep && delta > 0.0 {
        delta -= std::f64::consts::TAU;
    } else if sweep && delta < 0.0 {
        delta += std::f64::consts::TAU;
    }
    let segments = ((delta.abs() / std::f64::consts::FRAC_PI_2 - 1e-9).ceil() as usize).max(1);
    let step = delta / segments as f64;
    let t = 4.0 / 3.0 * (step / 4.0).tan();
    let map = |ux: f64, uy: f64| (cx + rx * cos * ux - ry * sin * uy, cy + rx * sin * ux + ry * cos * uy);
    for i in 0..segments {
        let a = theta + i as f64 * step;
        let b = a + step;
        let c1 = map(a.cos() - t * a.sin(), a.sin() + t * a.cos());
        let c2 = map(b.cos() + t * b.sin(), b.sin() - t * b.cos());
        let end = if i == segments - 1 { (x2, y2) } else { map(b.cos(), b.sin()) };
        out.extend([PATH_CUBIC, c1.0 as f32, c1.1 as f32, c2.0 as f32, c2.1 as f32, end.0 as f32, end.1 as f32]);
    }
}

struct Scanner<'a> {
    d: &'a [u8],
    i: usize,
}

impl Scanner<'_> {
    fn skip(&mut self) {
        while self.i < self.d.len() && matches!(self.d[self.i], b' ' | b'\t' | b'\n' | b'\r' | b'\x0c' | b',') {
            self.i += 1;
        }
    }

    fn number(&mut self) -> Option<f64> {
        self.skip();
        let d = self.d;
        let start = self.i;
        let mut j = start;
        if j < d.len() && matches!(d[j], b'+' | b'-') {
            j += 1;
        }
        let int_start = j;
        while j < d.len() && d[j].is_ascii_digit() {
            j += 1;
        }
        let mut digits = j > int_start;
        if j < d.len() && d[j] == b'.' {
            let frac = j + 1;
            let mut k = frac;
            while k < d.len() && d[k].is_ascii_digit() {
                k += 1;
            }
            if k > frac || digits {
                digits |= k > frac;
                j = k;
            }
        }
        if !digits {
            return None;
        }
        if j < d.len() && matches!(d[j], b'e' | b'E') {
            let mut k = j + 1;
            if k < d.len() && matches!(d[k], b'+' | b'-') {
                k += 1;
            }
            let exp = k;
            while k < d.len() && d[k].is_ascii_digit() {
                k += 1;
            }
            if k > exp {
                j = k;
            }
        }
        self.i = j;
        std::str::from_utf8(&d[start..j]).ok()?.parse().ok()
    }

    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.d.get(self.i)?;
        if c != b'0' && c != b'1' {
            return None;
        }
        self.i += 1;
        Some(c == b'1')
    }
}

/// Path data as flat absolute commands, up to the first error; empty without a leading moveto.
pub fn path_commands(d: &str) -> Vec<f32> {
    let mut out = Vec::new();
    let mut s = Scanner { d: d.as_bytes(), i: 0 };
    let mut cmd = 0u8;
    let (mut x, mut y, mut start_x, mut start_y) = (0f64, 0f64, 0f64, 0f64);
    // The previous segment's second control point, for S (cubic) and T (quadratic).
    let mut cubic_ctrl: Option<(f64, f64)> = None;
    let mut quad_ctrl: Option<(f64, f64)> = None;

    loop {
        s.skip();
        let Some(&c) = s.d.get(s.i) else { break };
        if c.is_ascii_alphabetic() {
            if !b"MmLlHhVvCcSsQqTtAaZz".contains(&c) {
                break;
            }
            cmd = c;
            s.i += 1;
        } else if cmd == 0 || cmd == b'z' || cmd == b'Z' {
            break;
        }
        if out.is_empty() && cmd != b'M' && cmd != b'm' {
            break;
        }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
        let upper = cmd.to_ascii_uppercase();
        let mut next_cubic = None;
        let mut next_quad = None;

        match upper {
            b'Z' => {
                out.push(PATH_CLOSE);
                x = start_x;
                y = start_y;
                cubic_ctrl = None;
                quad_ctrl = None;
                continue;
            }
            b'M' | b'L' | b'T' => {
                let Some(px) = s.number() else { break };
                let Some(py) = s.number() else { break };
                let (tx, ty) = (px + ox, py + oy);
                match upper {
                    b'M' => {
                        out.extend([PATH_MOVE, tx as f32, ty as f32]);
                        start_x = tx;
                        start_y = ty;
                        // Further pairs after a moveto are linetos.
                        cmd = if rel { b'l' } else { b'L' };
                    }
                    b'L' => out.extend([PATH_LINE, tx as f32, ty as f32]),
                    _ => {
                        let ctrl = quad_ctrl.map_or((x, y), |q| (2.0 * x - q.0, 2.0 * y - q.1));
                        out.extend([PATH_QUAD, ctrl.0 as f32, ctrl.1 as f32, tx as f32, ty as f32]);
                        next_quad = Some(ctrl);
                    }
                }
                x = tx;
                y = ty;
            }
            b'H' | b'V' => {
                let Some(v) = s.number() else { break };
                if upper == b'H' {
                    x = v + ox;
                } else {
                    y = v + oy;
                }
                out.extend([PATH_LINE, x as f32, y as f32]);
            }
            b'C' | b'S' | b'Q' => {
                let count = if upper == b'C' { 6 } else { 4 };
                let mut args = [0f64; 6];
                let mut ok = true;
                for (k, arg) in args.iter_mut().enumerate().take(count) {
                    match s.number() {
                        Some(v) => *arg = v + if k % 2 == 0 { ox } else { oy },
                        None => {
                            ok = false;
                            break;
                        }
                    }
                }
                if !ok {
                    break;
                }
                let a = |k: usize| args[k] as f32;
                match upper {
                    b'C' => {
                        out.extend([PATH_CUBIC, a(0), a(1), a(2), a(3), a(4), a(5)]);
                        next_cubic = Some((args[2], args[3]));
                    }
                    b'S' => {
                        let c1 = cubic_ctrl.map_or((x, y), |c| (2.0 * x - c.0, 2.0 * y - c.1));
                        out.extend([PATH_CUBIC, c1.0 as f32, c1.1 as f32, a(0), a(1), a(2), a(3)]);
                        next_cubic = Some((args[0], args[1]));
                    }
                    _ => {
                        out.extend([PATH_QUAD, a(0), a(1), a(2), a(3)]);
                        next_quad = Some((args[0], args[1]));
                    }
                }
                x = args[count - 2];
                y = args[count - 1];
            }
            _ => {
                let parsed = (|| {
                    let rx = s.number()?;
                    let ry = s.number()?;
                    let rotation = s.number()?;
                    let large = s.flag()?;
                    let sweep = s.flag()?;
                    let px = s.number()?;
                    let py = s.number()?;
                    Some((rx, ry, rotation, large, sweep, px, py))
                })();
                let Some((rx, ry, rotation, large, sweep, px, py)) = parsed else { break };
                let (tx, ty) = (px + ox, py + oy);
                arc_to_cubics(&mut out, x, y, rx, ry, rotation, large, sweep, tx, ty);
                x = tx;
                y = ty;
            }
        }
        cubic_ctrl = next_cubic;
        quad_ctrl = next_quad;
    }
    out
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
    }

    #[test]
    fn stops_at_errors() {
        assert!(path_commands("L 1 1").is_empty());
        assert_eq!(path_commands("M1 1 L 2"), vec![PATH_MOVE, 1.0, 1.0]);
        assert_eq!(path_commands("M1 1 X 2 2"), vec![PATH_MOVE, 1.0, 1.0]);
    }
}
