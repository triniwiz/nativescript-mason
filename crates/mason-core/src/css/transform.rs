use super::background::parse_with;
use super::buffer_keys::unit;
use super::filter::LengthBasis;
use super::length::{len_from_dimension, parse_angle, Len, LenUnit};
use super::transform_keys::{func, header, kind};
use crate::style::{
    StyleKeys, TransformOpType, MAX_INLINE_TRANSFORM_OPS, TRANSFORM_FLAG_HAS_MATRIX, TRANSFORM_FLAG_IS_3D,
    TRANSFORM_OP_SIZE,
};
use cssparser::{ParseError, Parser, Token};

type PResult<'i, T> = Result<T, ParseError<'i, ()>>;

/// Column-major 4x4.
pub type Mat4 = [f32; 16];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransformFn {
    Translate(Len, Len, Len),
    Scale(f32, f32, f32),
    /// Rotation about (x, y, z) by degrees; a 2D rotate is about z.
    Rotate(f32, f32, f32, f32),
    /// Degrees.
    Skew(f32, f32),
    Matrix(Mat4),
    /// `None` is `perspective(none)`.
    Perspective(Option<Len>),
}

/// A length-percentage; a bare number is px, as elsewhere in Mason.
fn length<'i>(input: &mut Parser<'i, '_>, percent: bool) -> PResult<'i, Len> {
    let location = input.current_source_location();
    match *input.next()? {
        Token::Dimension { value, ref unit, .. } => len_from_dimension(value, unit),
        Token::Percentage { unit_value, .. } if percent => Some(Len::percent(unit_value)),
        Token::Number { value, .. } => Some(Len::px(value)),
        _ => None,
    }
    .ok_or_else(|| location.new_custom_error(()))
}

fn number<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, f32> {
    Ok(input.expect_number()?)
}

/// `scale()` takes numbers or percentages.
fn scale<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, f32> {
    let location = input.current_source_location();
    match *input.next()? {
        Token::Number { value, .. } => Ok(value),
        Token::Percentage { unit_value, .. } => Ok(unit_value),
        _ => Err(location.new_custom_error(())),
    }
}

/// An `<angle>`; a bare number is degrees, as Mason has always read it.
fn angle<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, f32> {
    if let Ok(v) = input.try_parse(|i| i.expect_number()) {
        return Ok(v);
    }
    parse_angle(input, true)
}

fn comma<'i>(input: &mut Parser<'i, '_>) {
    let _ = input.try_parse(|i| i.expect_comma());
}

/// 1 or 2 comma-separated values.
fn one_or_two<'i, T: Copy>(input: &mut Parser<'i, '_>, f: impl Fn(&mut Parser<'i, '_>) -> PResult<'i, T>) -> PResult<'i, (T, Option<T>)> {
    let a = f(input)?;
    if input.is_exhausted() {
        return Ok((a, None));
    }
    comma(input);
    Ok((a, Some(f(input)?)))
}

fn exactly<'i, const N: usize>(input: &mut Parser<'i, '_>, f: impl Fn(&mut Parser<'i, '_>) -> PResult<'i, f32>) -> PResult<'i, [f32; N]> {
    let mut out = [0f32; N];
    for (i, v) in out.iter_mut().enumerate() {
        if i > 0 {
            comma(input);
        }
        *v = f(input)?;
    }
    Ok(out)
}

fn transform_fn<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, TransformFn> {
    let location = input.current_source_location();
    let name = input.expect_function()?.clone();
    input.parse_nested_block(|i| {
        Ok(cssparser::match_ignore_ascii_case! { &name,
            "translate" => {
                let (x, y) = one_or_two(i, |i| length(i, true))?;
                TransformFn::Translate(x, y.unwrap_or(Len::ZERO), Len::ZERO)
            },
            "translatex" => TransformFn::Translate(length(i, true)?, Len::ZERO, Len::ZERO),
            "translatey" => TransformFn::Translate(Len::ZERO, length(i, true)?, Len::ZERO),
            "translatez" => TransformFn::Translate(Len::ZERO, Len::ZERO, length(i, false)?),
            "translate3d" => {
                let x = length(i, true)?;
                comma(i);
                let y = length(i, true)?;
                comma(i);
                TransformFn::Translate(x, y, length(i, false)?)
            },
            "scale" => {
                let (x, y) = one_or_two(i, scale)?;
                TransformFn::Scale(x, y.unwrap_or(x), 1.0)
            },
            "scalex" => TransformFn::Scale(scale(i)?, 1.0, 1.0),
            "scaley" => TransformFn::Scale(1.0, scale(i)?, 1.0),
            "scalez" => TransformFn::Scale(1.0, 1.0, scale(i)?),
            "scale3d" => {
                let [x, y, z] = exactly::<3>(i, scale)?;
                TransformFn::Scale(x, y, z)
            },
            "rotate" | "rotatez" => TransformFn::Rotate(0.0, 0.0, 1.0, angle(i)?),
            "rotatex" => TransformFn::Rotate(1.0, 0.0, 0.0, angle(i)?),
            "rotatey" => TransformFn::Rotate(0.0, 1.0, 0.0, angle(i)?),
            "rotate3d" => {
                let [x, y, z] = exactly::<3>(i, number)?;
                comma(i);
                TransformFn::Rotate(x, y, z, angle(i)?)
            },
            "skew" => {
                let (x, y) = one_or_two(i, angle)?;
                TransformFn::Skew(x, y.unwrap_or(0.0))
            },
            "skewx" => TransformFn::Skew(angle(i)?, 0.0),
            "skewy" => TransformFn::Skew(0.0, angle(i)?),
            "matrix" => {
                let [a, b, c, d, e, f] = exactly::<6>(i, number)?;
                TransformFn::Matrix([a, b, 0., 0., c, d, 0., 0., 0., 0., 1., 0., e, f, 0., 1.])
            },
            "matrix3d" => TransformFn::Matrix(exactly::<16>(i, number)?),
            "perspective" => {
                if i.try_parse(|i| i.expect_ident_matching("none")).is_ok() {
                    TransformFn::Perspective(None)
                } else {
                    let l = length(i, false)?;
                    if l.value < 0.0 {
                        return Err(i.new_custom_error(()));
                    }
                    TransformFn::Perspective(Some(l))
                }
            },
            _ => return Err(location.new_custom_error(())),
        })
    })
}

/// `none` is an empty list; `None` when the value is invalid.
pub fn parse_transform(css: &str) -> Option<Vec<TransformFn>> {
    let t = css.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("none") || t.eq_ignore_ascii_case("initial") {
        return Some(Vec::new());
    }
    parse_with(t, |i| {
        let mut out = Vec::new();
        while !i.is_exhausted() {
            out.push(transform_fn(i)?);
        }
        Ok(out)
    })
}

// Matrices

const IDENTITY: Mat4 = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];

/// `m` then `n` applied to a point: m * n.
pub fn multiply(m: &Mat4, n: &Mat4) -> Mat4 {
    let mut out = [0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            out[col * 4 + row] = (0..4).map(|k| m[k * 4 + row] * n[col * 4 + k]).sum();
        }
    }
    out
}

fn rotation(x: f32, y: f32, z: f32, degrees: f32) -> Mat4 {
    let len = (x * x + y * y + z * z).sqrt();
    if len == 0.0 {
        return IDENTITY;
    }
    let (x, y, z) = (x / len, y / len, z / len);
    let (s, c) = degrees.to_radians().sin_cos();
    let t = 1.0 - c;
    [
        t * x * x + c, t * x * y + s * z, t * x * z - s * y, 0.,
        t * x * y - s * z, t * y * y + c, t * y * z + s * x, 0.,
        t * x * z + s * y, t * y * z - s * x, t * z * z + c, 0.,
        0., 0., 0., 1.,
    ]
}

/// The function as a matrix; percentages of translate resolve against `size`.
pub fn fn_matrix(f: &TransformFn, basis: &LengthBasis, size: (f32, f32)) -> Mat4 {
    let len = |l: Len, axis: f32| if l.unit == LenUnit::Percent { l.value * axis } else { basis.px(l) };
    match *f {
        TransformFn::Translate(x, y, z) => {
            let mut m = IDENTITY;
            m[12] = len(x, size.0);
            m[13] = len(y, size.1);
            m[14] = len(z, 0.0);
            m
        }
        TransformFn::Scale(x, y, z) => [x, 0., 0., 0., 0., y, 0., 0., 0., 0., z, 0., 0., 0., 0., 1.],
        TransformFn::Rotate(x, y, z, d) => rotation(x, y, z, d),
        TransformFn::Skew(ax, ay) => {
            let mut m = IDENTITY;
            m[4] = ax.to_radians().tan();
            m[1] = ay.to_radians().tan();
            m
        }
        TransformFn::Matrix(m) => m,
        TransformFn::Perspective(Some(l)) => {
            let d = basis.px(l).max(1.0);
            let mut m = IDENTITY;
            m[11] = -1.0 / d;
            m
        }
        TransformFn::Perspective(None) => IDENTITY,
    }
}

pub fn list_matrix(fns: &[TransformFn], basis: &LengthBasis, size: (f32, f32)) -> Mat4 {
    fns.iter().fold(IDENTITY, |m, f| multiply(&m, &fn_matrix(f, basis, size)))
}

/// The 2D affine part `[a, b, c, d, e, f]` of a list, for platforms that draw flat.
pub fn affine(fns: &[TransformFn], basis: &LengthBasis, size: (f32, f32)) -> [f32; 6] {
    let m = list_matrix(fns, basis, size);
    [m[0], m[1], m[4], m[5], m[12], m[13]]
}

/// Whether the list leaves the plane of the box.
pub fn has_3d(fns: &[TransformFn]) -> bool {
    fns.iter().any(is_3d)
}

fn is_3d(f: &TransformFn) -> bool {
    match *f {
        TransformFn::Translate(_, _, z) => z.value != 0.0,
        TransformFn::Scale(_, _, z) => z != 1.0,
        TransformFn::Rotate(x, y, _, _) => x != 0.0 || y != 0.0,
        TransformFn::Matrix(m) => m[2] != 0. || m[3] != 0. || m[6] != 0. || m[7] != 0. || m[8] != 0. || m[9] != 0. || m[10] != 1. || m[11] != 0. || m[14] != 0. || m[15] != 1.,
        TransformFn::Perspective(p) => p.is_some(),
        TransformFn::Skew(..) => false,
    }
}

// The style buffer's transform region: count, flags, six inline ops, a matrix.

pub const TRANSFORM_FLAG_HAS_PERCENT: u8 = 0x04;
pub const TRANSFORM_OP_A_PERCENT: u8 = 0x01;
pub const TRANSFORM_OP_B_PERCENT: u8 = 0x02;

/// Bytes for the style buffer from `TRANSFORM_COUNT` to the end of `TRANSFORM_MATRIX`.
/// 2D functions stay inline ops (percent translations keep their percentages for the box);
/// anything else, or more than six ops, becomes the matrix.
pub fn style_region(fns: &[TransformFn], basis: &LengthBasis) -> Vec<u8> {
    let start = StyleKeys::TRANSFORM_COUNT as usize;
    let matrix_at = StyleKeys::TRANSFORM_MATRIX as usize - start;
    let mut b = vec![0u8; matrix_at + 64];
    if fns.is_empty() {
        return b;
    }
    let ops_at = StyleKeys::TRANSFORM_OP_0 as usize - start;
    let mut ops: Vec<(TransformOpType, u8, f32, f32)> = Vec::new();
    let mut inline = !fns.iter().any(is_3d);
    let mut percent = false;
    for f in fns {
        let len = |l: Len| -> (f32, bool) {
            if l.unit == LenUnit::Percent { (l.value * 100.0, true) } else { (basis.px(l), false) }
        };
        match *f {
            TransformFn::Translate(x, y, _) => {
                let ((a, ap), (bv, bp)) = (len(x), len(y));
                percent |= ap || bp;
                let flags = if ap { TRANSFORM_OP_A_PERCENT } else { 0 } | if bp { TRANSFORM_OP_B_PERCENT } else { 0 };
                ops.push((TransformOpType::Translate, flags, a, bv));
            }
            TransformFn::Scale(x, y, _) => ops.push((TransformOpType::Scale, 0, x, y)),
            TransformFn::Rotate(_, _, _, d) => ops.push((TransformOpType::Rotate, 0, d, 0.0)),
            TransformFn::Skew(ax, ay) => {
                if ay == 0.0 {
                    ops.push((TransformOpType::SkewX, 0, ax, 0.0));
                } else if ax == 0.0 {
                    ops.push((TransformOpType::SkewY, 0, ay, 0.0));
                } else {
                    inline = false;
                }
            }
            TransformFn::Matrix(_) | TransformFn::Perspective(_) => inline = false,
        }
    }
    // Percentages need the box size, so a long list keeps only its first inline ops.
    if inline && (ops.len() <= MAX_INLINE_TRANSFORM_OPS || percent) {
        ops.truncate(MAX_INLINE_TRANSFORM_OPS);
        b[0] = ops.len() as u8;
        b[1] = if percent { TRANSFORM_FLAG_HAS_PERCENT } else { 0 };
        for (i, (t, flags, a, bv)) in ops.iter().enumerate() {
            let at = ops_at + i * TRANSFORM_OP_SIZE;
            b[at] = *t as u8;
            b[at + 1] = *flags;
            b[at + 4..at + 8].copy_from_slice(&a.to_le_bytes());
            b[at + 8..at + 12].copy_from_slice(&bv.to_le_bytes());
        }
        return b;
    }
    let m = list_matrix(fns, basis, (0.0, 0.0));
    b[1] = TRANSFORM_FLAG_HAS_MATRIX | if fns.iter().any(is_3d) { TRANSFORM_FLAG_IS_3D } else { 0 };
    for (i, v) in m.iter().enumerate() {
        b[matrix_at + i * 4..matrix_at + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    b
}

// The function list, for platforms that keep their own transform model.

pub fn encode_transform(fns: &[TransformFn]) -> Vec<u8> {
    let matrices: usize = fns.iter().filter(|f| matches!(f, TransformFn::Matrix(_))).count();
    let matrices_at = header::STRIDE + fns.len() * func::STRIDE;
    let mut b = vec![0u8; matrices_at + matrices * 64];
    b[header::COUNT..header::COUNT + 4].copy_from_slice(&(fns.len() as u32).to_le_bytes());
    let mut next_matrix = 0u32;
    for (i, f) in fns.iter().enumerate() {
        let r = &mut b[header::STRIDE + i * func::STRIDE..header::STRIDE + (i + 1) * func::STRIDE];
        r[func::UNIT_0] = unit::ABSENT;
        r[func::UNIT_1] = unit::ABSENT;
        r[func::UNIT_2] = unit::ABSENT;
        let mut put = |at: usize, v: f32| r[at..at + 4].copy_from_slice(&v.to_le_bytes());
        let k = match *f {
            TransformFn::Translate(x, y, z) => {
                put(func::VALUE_0, x.value);
                put(func::VALUE_1, y.value);
                put(func::VALUE_2, z.value);
                r[func::UNIT_0] = x.unit as u8;
                r[func::UNIT_1] = y.unit as u8;
                r[func::UNIT_2] = z.unit as u8;
                kind::TRANSLATE
            }
            TransformFn::Scale(x, y, z) => {
                put(func::VALUE_0, x);
                put(func::VALUE_1, y);
                put(func::VALUE_2, z);
                kind::SCALE
            }
            TransformFn::Rotate(x, y, z, d) => {
                put(func::VALUE_0, x);
                put(func::VALUE_1, y);
                put(func::VALUE_2, z);
                put(func::VALUE_3, d);
                kind::ROTATE
            }
            TransformFn::Skew(ax, ay) => {
                put(func::VALUE_0, ax);
                put(func::VALUE_1, ay);
                kind::SKEW
            }
            TransformFn::Matrix(_) => {
                r[func::MATRIX..func::MATRIX + 4].copy_from_slice(&next_matrix.to_le_bytes());
                next_matrix += 1;
                kind::MATRIX
            }
            TransformFn::Perspective(p) => {
                if let Some(l) = p {
                    put(func::VALUE_0, l.value);
                    r[func::UNIT_0] = l.unit as u8;
                }
                kind::PERSPECTIVE
            }
        };
        r[func::KIND] = k;
    }
    let mut at = matrices_at;
    for f in fns {
        if let TransformFn::Matrix(m) = f {
            for v in m {
                b[at..at + 4].copy_from_slice(&v.to_le_bytes());
                at += 4;
            }
        }
    }
    b
}

/// The transform buffer; `None` when the value is invalid (an empty list is `none`).
pub fn transform_buffer(css: &str) -> Option<Vec<u8>> {
    parse_transform(css).map(|f| encode_transform(&f))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(css: &str) -> Vec<TransformFn> {
        parse_transform(css).unwrap()
    }

    const BASIS: LengthBasis = LengthBasis { em: 10.0, rem: 16.0, viewport: (400.0, 800.0) };

    #[test]
    fn functions() {
        assert_eq!(t("none"), vec![]);
        assert_eq!(t("translate(10px, 50%)"), vec![TransformFn::Translate(Len::px(10.0), Len::percent(0.5), Len::ZERO)]);
        assert_eq!(t("translate(5)")[0], TransformFn::Translate(Len::px(5.0), Len::ZERO, Len::ZERO), "bare numbers are px");
        assert_eq!(t("scale(150%) rotate(0.25turn) skew(10deg)"), vec![TransformFn::Scale(1.5, 1.5, 1.0), TransformFn::Rotate(0.0, 0.0, 1.0, 90.0), TransformFn::Skew(10.0, 0.0)]);
        assert_eq!(t("rotate(45)")[0], TransformFn::Rotate(0.0, 0.0, 1.0, 45.0), "bare angles are degrees");
        assert_eq!(t("rotate3d(1, 0, 0, 90deg)")[0], TransformFn::Rotate(1.0, 0.0, 0.0, 90.0));
        assert_eq!(t("translate3d(1px, 2px, 3em)")[0], TransformFn::Translate(Len::px(1.0), Len::px(2.0), Len { unit: LenUnit::Em, value: 3.0 }));
        assert!(matches!(t("matrix(1, 0, 0, 1, 5, 6)")[0], TransformFn::Matrix(m) if m[12] == 5.0 && m[13] == 6.0));
        assert_eq!(t("perspective(none)")[0], TransformFn::Perspective(None));
    }

    #[test]
    fn invalid() {
        for css in ["translate()", "scale(1, 2, 3)", "rotate(1px)", "translatez(10%)", "bogus(1)", "matrix(1, 2, 3)", "translate(1px) 3", "perspective(-1px)"] {
            assert_eq!(parse_transform(css), None, "{css}");
        }
    }

    #[test]
    fn affine_matches_css() {
        let m = affine(&t("translate(10px, 20px) rotate(90deg)"), &BASIS, (100.0, 50.0));
        let close = |a: [f32; 6], b: [f32; 6]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5);
        assert!(close(m, [0.0, 1.0, -1.0, 0.0, 10.0, 20.0]), "{m:?}");
        assert!(close(affine(&t("translateX(50%) scale(2)"), &BASIS, (100.0, 50.0)), [2.0, 0.0, 0.0, 2.0, 50.0, 0.0]));
        assert!(close(affine(&t("translate(1em)"), &BASIS, (0.0, 0.0)), [1.0, 0.0, 0.0, 1.0, 10.0, 0.0]));
    }

    #[test]
    fn style_region_ops_and_matrix() {
        let b = style_region(&t("translate(50%, 2em) rotate(30deg)"), &BASIS);
        assert_eq!(b[0], 2);
        assert_eq!(b[1], TRANSFORM_FLAG_HAS_PERCENT);
        let ops_at = StyleKeys::TRANSFORM_OP_0 as usize - StyleKeys::TRANSFORM_COUNT as usize;
        assert_eq!(b[ops_at], TransformOpType::Translate as u8);
        assert_eq!(b[ops_at + 1], TRANSFORM_OP_A_PERCENT);
        assert_eq!(f32::from_le_bytes(b[ops_at + 4..ops_at + 8].try_into().unwrap()), 50.0);
        assert_eq!(f32::from_le_bytes(b[ops_at + 8..ops_at + 12].try_into().unwrap()), 20.0);
        let r = style_region(&t("rotateX(45deg)"), &BASIS);
        assert_eq!(r[0], 0);
        assert_eq!(r[1], TRANSFORM_FLAG_HAS_MATRIX | TRANSFORM_FLAG_IS_3D);
        let r = style_region(&t("skew(10deg, 20deg)"), &BASIS);
        assert_eq!(r[1], TRANSFORM_FLAG_HAS_MATRIX);
        assert!(style_region(&[], &BASIS).iter().all(|b| *b == 0));
    }

    #[test]
    fn function_buffer() {
        let b = transform_buffer("translate(1px, 50%) matrix(1, 0, 0, 1, 7, 8) rotate3d(0, 1, 0, 30deg)").unwrap();
        let r = |i: usize| &b[header::STRIDE + i * func::STRIDE..];
        assert_eq!(r(0)[func::KIND], kind::TRANSLATE);
        assert_eq!(r(0)[func::UNIT_1], unit::PERCENT);
        assert_eq!(r(1)[func::KIND], kind::MATRIX);
        assert_eq!(r(2)[func::KIND], kind::ROTATE);
        let m_at = header::STRIDE + 3 * func::STRIDE;
        assert_eq!(f32::from_le_bytes(b[m_at + 48..m_at + 52].try_into().unwrap()), 7.0);
    }
}
