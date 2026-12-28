//! 3D transforms. A box is a plane, so whatever perspective and the 3D space of its ancestors do
//! to it is one projective map of that plane. Platforms draw a box inside its parent, which is
//! mapped itself: the matrix handed out is what is left to do there.

use crate::css::filter::LengthBasis;
use crate::css::transform::{has_3d, list_matrix, parse_transform, TransformFn};
use crate::style::{Overflow, StyleKeys, SPACE_HIDDEN_BACK, SPACE_ORIGIN, SPACE_PRESERVE};
use crate::tree::{Id, TreeInner};
use crate::Mason;

/// Column-major 4x4, f64 as nested spaces are inverted.
type M4 = [f64; 16];
/// Row-major 3x3: (x, y, 1) of a plane to homogeneous (x, y, w).
type M3 = [f64; 9];

const IDENTITY: M4 = [
    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
];
/// A space seen edge-on is turned this far, as its children couldn't be mapped back from a line.
const EDGE_ON: f64 = 0.0009;

/// A node's `transform`, kept for the boxes it takes part in placing.
#[derive(Clone, Debug)]
pub(crate) struct Transform {
    fns: Vec<TransformFn>,
    basis: LengthBasis,
    /// Layout pixels in a px of `basis`.
    scale: f32,
    is_3d: bool,
}

/// How a box is drawn in its parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Row-major, (x, y, 1) from its top left corner to homogeneous coordinates from the same
    /// corner, in layout pixels.
    pub matrix: [f32; 9],
    /// The matrix isn't what its own 2D transform comes to.
    pub is_3d: bool,
    /// It shows its hidden back, or is behind the viewer.
    pub hidden: bool,
    /// Where it is among its siblings when its parent keeps them in 3D: higher is nearer.
    pub depth: Option<f32>,
}

fn mul(a: &M4, b: &M4) -> M4 {
    let mut out = [0.; 16];
    for col in 0..4 {
        for row in 0..4 {
            out[col * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[col * 4 + k]).sum();
        }
    }
    out
}

fn translation(x: f64, y: f64, z: f64) -> M4 {
    let mut m = IDENTITY;
    (m[12], m[13], m[14]) = (x, y, z);
    m
}

fn about(m: &M4, (x, y, z): (f64, f64, f64)) -> M4 {
    mul(&mul(&translation(x, y, z), m), &translation(-x, -y, -z))
}

/// What the map does to the plane z = 0, seen from the front.
fn plane(m: &M4) -> M3 {
    [m[0], m[4], m[12], m[1], m[5], m[13], m[3], m[7], m[15]]
}

fn det3(m: &M3) -> f64 {
    m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6])
        + m[2] * (m[3] * m[7] - m[4] * m[6])
}

fn det4(m: &M4) -> f64 {
    (0..4)
        .map(|col| {
            let mut minor = [0.; 9];
            let mut at = 0;
            for row in 1..4 {
                for c in (0..4).filter(|c| *c != col) {
                    minor[at] = m[c * 4 + row];
                    at += 1;
                }
            }
            let sign = if col % 2 == 0 { 1. } else { -1. };
            sign * m[col * 4] * det3(&minor)
        })
        .sum()
}

fn invert3(m: &M3) -> Option<M3> {
    let det = det3(m);
    if det == 0. || !det.is_finite() {
        return None;
    }
    let c = |a: usize, b: usize, c: usize, d: usize| (m[a] * m[d] - m[b] * m[c]) / det;
    Some([
        c(4, 5, 7, 8),
        c(2, 1, 8, 7),
        c(1, 2, 4, 5),
        c(5, 3, 8, 6),
        c(0, 2, 6, 8),
        c(2, 0, 5, 3),
        c(3, 4, 6, 7),
        c(1, 0, 7, 6),
        c(0, 1, 3, 4),
    ])
}

fn mul3(a: &M3, b: &M3) -> M3 {
    std::array::from_fn(|i| (0..3).map(|k| a[i / 3 * 3 + k] * b[k * 3 + i % 3]).sum())
}

fn w_at(m: &M3, x: f64, y: f64) -> f64 {
    m[6] * x + m[7] * y + m[8]
}

/// How squarely a `size` plane faces the viewer: the area it covers as a part of its own.
fn facing(m: &M3, (w, h): (f64, f64)) -> f64 {
    let at = w_at(m, w / 2., h / 2.);
    if at == 0. {
        0.
    } else {
        det3(m) / at.powi(3)
    }
}

struct Frame {
    /// From the corner of the box it is drawn in.
    location: (f64, f64),
    size: (f64, f64),
    /// Its parent, `None` when it is placed in a box further out.
    parent: Option<Id>,
}

impl TreeInner {
    fn frame(&self, id: Id) -> Frame {
        let layout = self.placed_layout(id, self.use_rounding);
        let mut location = (layout.location.x as f64, layout.location.y as f64);
        let mut parent = match self.containing_block.contains_key(id) {
            true => None,
            false => self.box_parent(id),
        };
        while let Some(at) = parent.filter(|at| self.nodes[*at].is_anonymous) {
            let l = self.placed_layout(at, self.use_rounding).location;
            location = (location.0 + l.x as f64, location.1 + l.y as f64);
            parent = self.box_parent(at);
        }
        Frame {
            location,
            size: (layout.size.width as f64, layout.size.height as f64),
            parent,
        }
    }

    fn space_bit(&self, id: Id, bit: i8) -> bool {
        self.nodes[id].style().data()[StyleKeys::SPACE_3D as usize] & bit as u8 != 0
    }

    /// Whether the box's children share its 3D space. What clips or is drawn as one group is flat.
    fn keeps_3d(&self, id: Id) -> bool {
        let style = self.nodes[id].style();
        let overflow = style.get_overflow();
        self.space_bit(id, SPACE_PRESERVE)
            && overflow.x == Overflow::Visible
            && overflow.y == Overflow::Visible
            && style.data()[StyleKeys::MIX_BLEND_MODE as usize] == 0
    }

    fn own_transform(&self, id: Id, (w, h): (f64, f64)) -> M4 {
        let Some(t) = self.transforms.get(id) else {
            return IDENTITY;
        };
        let effective_scale = if (w as f32 / t.scale).is_finite()
            && (h as f32 / t.scale).is_finite()
            && (1.0 / t.scale).is_finite()
        {
            t.scale
        } else {
            1.0
        };
        let scale = effective_scale as f64;
        let size = (w as f32 / effective_scale, h as f32 / effective_scale);
        let mut m = list_matrix(&t.fns, &t.basis, size).map(f64::from);
        for i in 0..3 {
            m[12 + i] *= scale;
            m[i * 4 + 3] /= scale;
        }
        if !m.iter().all(|v| v.is_finite()) {
            return IDENTITY;
        }
        let data = self.nodes[id].style().data();
        let f = |key: StyleKeys| {
            let at = key as usize;
            f32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) as f64
        };
        let side = |kind: StyleKeys, value: StyleKeys, length: f64| {
            if data[StyleKeys::TRANSFORM_ORIGIN_STATE as usize] == 0 {
                length / 2.
            } else if data[kind as usize] == 1 {
                length * f(value) / 100.
            } else {
                f(value)
            }
        };
        let x = side(StyleKeys::TRANSFORM_ORIGIN_X_TYPE, StyleKeys::TRANSFORM_ORIGIN_X_VALUE, w);
        let y = side(StyleKeys::TRANSFORM_ORIGIN_Y_TYPE, StyleKeys::TRANSFORM_ORIGIN_Y_VALUE, h);
        about(&m, (x, y, f(StyleKeys::TRANSFORM_ORIGIN_Z)))
    }

    /// The box's `perspective`, which its children are seen through.
    fn perspective(&self, id: Id) -> Option<M4> {
        let data = self.nodes[id].style().data();
        let f = |key: StyleKeys| {
            let at = key as usize;
            f32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) as f64
        };
        let distance = f(StyleKeys::PERSPECTIVE);
        if distance <= 0. {
            return None;
        }
        let size = self.placed_layout(id, self.use_rounding).size;
        let side = |kind: StyleKeys, value: StyleKeys, length: f32| {
            if !self.space_bit(id, SPACE_ORIGIN) {
                length as f64 / 2.
            } else if data[kind as usize] == 1 {
                length as f64 * f(value) / 100.
            } else {
                f(value)
            }
        };
        let x = side(StyleKeys::PERSPECTIVE_ORIGIN_X_TYPE, StyleKeys::PERSPECTIVE_ORIGIN_X_VALUE, size.width);
        let y = side(StyleKeys::PERSPECTIVE_ORIGIN_Y_TYPE, StyleKeys::PERSPECTIVE_ORIGIN_Y_VALUE, size.height);
        let mut m = IDENTITY;
        m[11] = -1. / distance;
        Some(about(&m, (x, y, 0.)))
    }

    /// From the box's corner to the plane its 3D space is drawn on: that of the nearest ancestor
    /// that flattens it.
    fn in_space(&self, id: Id, frame: &Frame) -> M4 {
        let mut m = mul(
            &translation(frame.location.0, frame.location.1, 0.),
            &self.own_transform(id, frame.size),
        );
        if let Some(parent) = frame.parent {
            if let Some(perspective) = self.perspective(parent) {
                m = mul(&perspective, &m);
            }
            if self.keeps_3d(parent) {
                m = mul(&self.in_space(parent, &self.frame(parent)), &m);
            }
        }
        if self.keeps_3d(id) && facing(&plane(&m), frame.size).abs() < EDGE_ON {
            let (s, c) = EDGE_ON.sin_cos();
            let mut turn = IDENTITY;
            (turn[0], turn[2], turn[8], turn[10]) = (c, -s, s, c);
            let mut tilt = IDENTITY;
            (tilt[5], tilt[6], tilt[9], tilt[10]) = (c, s, -s, c);
            let center = (frame.size.0 / 2., frame.size.1 / 2., 0.);
            m = mul(&m, &about(&mul(&turn, &tilt), center));
        }
        m
    }
}

impl Placed {
    pub const IS_3D: u32 = 1;
    pub const HIDDEN: u32 = 2;
    pub const IN_3D: u32 = 4;

    /// For the bindings: the flags above, the depth and the matrix.
    pub fn to_array(&self) -> [f32; 11] {
        let mut out = [0.0; 11];
        let mut flags = if self.hidden { Self::HIDDEN } else { 0 };
        if let Some(depth) = self.depth {
            flags |= Self::IN_3D;
            out[1] = depth;
        }
        if self.is_3d {
            flags |= Self::IS_3D;
        }
        out[2..].copy_from_slice(&self.matrix);
        out[0] = flags as f32;
        out
    }
}

impl Mason {
    /// Keeps the node's `transform` for [`Mason::placed_in_3d`]; `basis` is in units of `scale`
    /// layout pixels. Whether it is a 3D one. An invalid or empty value removes it.
    pub fn set_transform(&mut self, id: Id, css: &str, basis: LengthBasis, scale: f32) -> bool {
        let mut tree = self.0.inner_mut();
        if !tree.nodes.contains_key(id) {
            return false;
        }
        let fns = parse_transform(css).unwrap_or_default();
        if fns.is_empty() {
            tree.transforms.remove(id);
            return false;
        }
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        let is_3d = has_3d(&fns);
        tree.transforms.insert(
            id,
            Transform {
                fns,
                basis,
                scale,
                is_3d,
            },
        );
        is_3d
    }

    /// How the box is drawn when it or what is around it is in 3D, `None` when nothing is.
    /// Transforms of the ancestors that keep their children in 3D have to be known.
    pub fn placed_in_3d(&self, id: Id) -> Option<Placed> {
        let tree = self.0.inner();
        if !tree.nodes.contains_key(id) {
            return None;
        }
        let frame = tree.frame(id);
        let in_3d = frame.parent.is_some_and(|parent| tree.keeps_3d(parent));
        let is_3d = tree.transforms.get(id).is_some_and(|t| t.is_3d);
        if !in_3d && !is_3d {
            return None;
        }
        let m = tree.in_space(id, &frame);
        let seen = plane(&m);
        let (w, h) = frame.size;
        let behind = [(0., 0.), (w, 0.), (0., h), (w, h)]
            .iter()
            .all(|(x, y)| w_at(&seen, *x, *y) <= 0.);
        let back = tree.space_bit(id, SPACE_HIDDEN_BACK)
            && det3(&seen) * det4(&m) < 0.;
        let flat = facing(&seen, frame.size).abs() < 1e-9;
        let depth = in_3d.then(|| {
            let z = m[2] * w / 2. + m[6] * h / 2. + m[14];
            let at = w_at(&seen, w / 2., h / 2.);
            if at == 0. {
                0.0
            } else {
                let d = (z / at) as f32;
                if d.is_finite() { d } else { 0.0 }
            }
        });
        let parent = frame.parent.filter(|_| in_3d);
        let outer = parent.map(|parent| plane(&tree.in_space(parent, &tree.frame(parent))));
        let mut own = match outer.and_then(|outer| invert3(&outer)) {
            Some(outer) => mul3(&outer, &seen),
            None => seen,
        };
        // From the corner it is laid out at.
        for col in 0..3 {
            own[col] -= frame.location.0 * own[6 + col];
            own[3 + col] -= frame.location.1 * own[6 + col];
        }
        let size = w_at(&own, w / 2., h / 2.).abs();
        let size = if size.is_finite() && size > 0. { size } else { 1. };
        let matrix = own.map(|v| (v / size) as f32);
        let matrix = if matrix.iter().all(|v| v.is_finite()) {
            matrix
        } else {
            [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
        };
        Some(Placed {
            matrix,
            is_3d,
            hidden: !tree.keeps_3d(id) && (behind || back || (is_3d && flat && w * h > 0.)),
            depth,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::box_values::BoxBasis;
    use crate::css::declarations::apply_block;

    const LENGTHS: LengthBasis = LengthBasis {
        em: 16.0,
        rem: 16.0,
        viewport: (0.0, 0.0),
    };

    #[test]
    fn non_positive_or_non_finite_scale_and_camera_plane_depth_stay_finite() {
        let basis = BoxBasis {
            lengths: LENGTHS,
            scale: 1.0,
        };
        for bad_scale in [0.0, -2.0, f32::NAN, f32::INFINITY, 1e-38, 1e-45, f32::MAX] {
            let mut mason = Mason::new();
            let root = mason.create_node();
            let child = mason.create_node();
            mason.with_style_mut(root.id(), |s| {
                apply_block("width:200px;height:200px;perspective:200px;transform-style:preserve-3d", &basis, 0, s.data_mut());
            });
            mason.with_style_mut(child.id(), |s| {
                apply_block("width:100px;height:100px", &basis, 0, s.data_mut());
            });
            mason.append(root.id(), child.id());
            mason.compute(root.id());
            assert!(mason.set_transform(child.id(), "translateX(50%) translateZ(50px)", LENGTHS, bad_scale));
            let placed = mason.placed_in_3d(child.id()).unwrap();
            assert!(placed.matrix.iter().all(|v| v.is_finite()), "scale={bad_scale}");
            assert!(placed.depth.unwrap().is_finite(), "scale={bad_scale}");
        }

        let mut mason = Mason::new();
        let root = mason.create_node();
        let child = mason.create_node();
        mason.with_style_mut(root.id(), |s| {
            apply_block("width:200px;height:200px;perspective:200px;transform-style:preserve-3d", &basis, 0, s.data_mut());
        });
        mason.with_style_mut(child.id(), |s| {
            apply_block("width:100px;height:100px", &basis, 0, s.data_mut());
        });
        mason.append(root.id(), child.id());
        mason.compute(root.id());
        assert!(mason.set_transform(child.id(), "translateZ(200px)", LENGTHS, 1.0));
        let placed = mason.placed_in_3d(child.id()).unwrap();
        assert_eq!(placed.depth, Some(0.0));
        assert!(placed.matrix.iter().all(|v| v.is_finite()));
    }
}
