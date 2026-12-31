//! `padding`, `margin`, `inset`, `border`, `border-radius` and `corner-shape`, parsed and written
//! straight into a node's style buffer.

use super::background::parse_with;
use super::color::{parse_color, CssColor};
use super::filter::LengthBasis;
use super::style_write_keys::property;
use super::length::{len_from_dimension, Len, LenUnit};
use super::math::{evaluate, intern, Op};
use super::style_write::{put_f32, put_i8, put_u32, put_u8};
use crate::style::utils::CALC_TYPE;
use crate::style::StyleKeys;
use cssparser::{ParseError, Parser, Token};

type PResult<'i, T> = Result<T, ParseError<'i, ()>>;

/// Lengths resolve to the platform's pixels: CSS px times `scale` (a `dppx` length is as is).
#[derive(Clone, Copy, Debug)]
pub struct BoxBasis {
    pub lengths: LengthBasis,
    pub scale: f32,
}

/// A length-percentage-auto in the buffer's encoding: (type, value), with types
/// `AUTO` 0, `LENGTH` 1 and `PERCENT` 2. `padding` and radii use length-percentage types
/// (`LENGTH` 0, `PERCENT` 1); [`lp_codes`] converts.
pub type Encoded = (i8, f32);

pub const LPA_AUTO: i8 = 0;
pub const LPA_LENGTH: i8 = 1;
pub const LPA_PERCENT: i8 = 2;

/// An [`Encoded`] value with its calc() length: (type, value, length). The length is 0 unless
/// the type is [`CALC_TYPE`], where the value is the percentage and the length the rest.
pub type EncodedCalc = (i8, f32, f32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Value {
    Auto,
    Len(Len),
}

/// A [`Value`] or a math function. Kept apart from `Value` so the common parse stays small.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum CalcValue {
    Plain(Value),
    Math(Expr),
}

/// A math expression: a plain number (in the first slot) or a sum of units (each unit's
/// coefficient, indexed by [`LenUnit`]), and what can't be folded into one before layout.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Expr {
    Number(f32),
    Sum([f32; UNITS]),
    Pick(bool, Vec<Expr>),
    Add(Vec<Expr>),
    Scale(f32, Box<Expr>),
}

const UNITS: usize = LenUnit::Dppx as usize + 1;

/// A length-percentage; a bare number is px, as elsewhere in Mason.
pub(super) fn value<'i>(input: &mut Parser<'i, '_>, auto: bool) -> PResult<'i, Value> {
    let location = input.current_source_location();
    match *input.next()? {
        Token::Dimension { value, ref unit, .. } => len_from_dimension(value, unit).map(Value::Len),
        Token::Percentage { unit_value, .. } => Some(Value::Len(Len::percent(unit_value))),
        Token::Number { value, .. } => Some(Value::Len(Len::px(value))),
        Token::Ident(ref i) if auto && i.eq_ignore_ascii_case("auto") => Some(Value::Auto),
        _ => None,
    }
    .ok_or_else(|| location.new_custom_error(()))
}

/// A length-percentage that may also be a `calc()`, `min()`, `max()` or `clamp()`.
pub(super) fn value_calc<'i>(input: &mut Parser<'i, '_>, auto: bool) -> PResult<'i, CalcValue> {
    if let Ok(v) = input.try_parse(|i| value(i, auto)) {
        return Ok(CalcValue::Plain(v));
    }
    math_value(input)
}

const MAX_MATH_DEPTH: usize = 32;

/// A `calc()`, `min()`, `max()` or `clamp()`.
pub(crate) fn math_value<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, CalcValue> {
    let name = input.expect_function()?.clone();
    Ok(match math_function(&name, input, 0)? {
        Expr::Number(n) => CalcValue::Plain(Value::Len(Len::px(n))),
        expr => CalcValue::Math(expr),
    })
}

/// The arguments of a function whose name was just read.
fn math_function<'i>(name: &str, i: &mut Parser<'i, '_>, depth: usize) -> PResult<'i, Expr> {
    let location = i.current_source_location();
    let error = || location.new_custom_error(());
    if depth >= MAX_MATH_DEPTH {
        return Err(error());
    }
    let next = depth + 1;
    if name.eq_ignore_ascii_case("calc") {
        return i.parse_nested_block(|i| calc_sum(i, next));
    }
    let max = name.eq_ignore_ascii_case("max");
    let clamp = name.eq_ignore_ascii_case("clamp");
    if !max && !clamp && !name.eq_ignore_ascii_case("min") {
        return Err(error());
    }
    let mut args = i.parse_nested_block(|i| i.parse_comma_separated(|i| calc_sum(i, next)))?;
    let numbers = args.iter().filter(|a| a.is_number()).count();
    if (clamp && args.len() != 3) || (numbers != 0 && numbers != args.len()) {
        return Err(error());
    }
    if !clamp {
        return Ok(pick(max, args));
    }
    let upper = pick(false, args.split_off(1));
    args.push(upper);
    Ok(pick(true, args))
}

fn pick(max: bool, args: Vec<Expr>) -> Expr {
    let choose = if max { f32::max } else { f32::min };
    let numbers = args.iter().map(|a| if let Expr::Number(n) = a { Some(*n) } else { None });
    match numbers.collect::<Option<Vec<_>>>().and_then(|n| n.into_iter().reduce(choose)) {
        Some(n) => Expr::Number(n),
        None => Expr::Pick(max, args),
    }
}

impl Expr {
    fn is_number(&self) -> bool {
        matches!(self, Expr::Number(_))
    }

    fn scaled(self, by: f32) -> Expr {
        match self {
            Expr::Number(n) => Expr::Number(n * by),
            Expr::Sum(c) => Expr::Sum(c.map(|x| x * by)),
            Expr::Scale(prev, inner) => Expr::Scale(prev * by, inner),
            other => Expr::Scale(by, Box::new(other)),
        }
    }

    fn plus(self, other: Expr) -> Expr {
        match (self, other) {
            (Expr::Number(a), Expr::Number(b)) => Expr::Number(a + b),
            (Expr::Sum(a), Expr::Sum(b)) => Expr::Sum(std::array::from_fn(|k| a[k] + b[k])),
            (Expr::Add(mut terms), Expr::Add(more)) => {
                terms.extend(more);
                Expr::Add(terms)
            }
            (Expr::Add(mut terms), rhs) => {
                terms.push(rhs);
                Expr::Add(terms)
            }
            (lhs, Expr::Add(mut terms)) => {
                terms.insert(0, lhs);
                Expr::Add(terms)
            }
            (lhs, rhs) => Expr::Add(vec![lhs, rhs]),
        }
    }

    /// Postfix steps with every length in platform pixels.
    fn steps(&self, basis: &BoxBasis, out: &mut Vec<Op>) {
        match self {
            Expr::Number(n) => out.push(Op::Linear(0.0, *n)),
            Expr::Sum(c) => {
                let (percent, length) = percent_and_length(c, basis);
                out.push(Op::Linear(percent, length));
            }
            Expr::Pick(max, args) => {
                let from = out.len();
                for arg in args {
                    arg.steps(basis, out);
                }
                // Lengths compare now; so do percentages, whose basis isn't negative.
                let alike = out[from..].iter().all(|op| matches!(op, Op::Linear(p, _) if *p == 0.0))
                    || out[from..].iter().all(|op| matches!(op, Op::Linear(_, l) if *l == 0.0));
                let n = args.len() as u32;
                out.push(if *max { Op::Max(n) } else { Op::Min(n) });
                if alike {
                    let picked = Op::Linear(evaluate(&percents(&out[from..]), 0.0), evaluate(&out[from..], 0.0));
                    out.truncate(from);
                    out.push(picked);
                }
            }
            Expr::Add(terms) => {
                for (idx, term) in terms.iter().enumerate() {
                    term.steps(basis, out);
                    if idx > 0 {
                        if let [.., Op::Linear(p, l), Op::Linear(q, m)] = out[..] {
                            out.truncate(out.len() - 2);
                            out.push(Op::Linear(p + q, l + m));
                        } else {
                            out.push(Op::Add);
                        }
                    }
                }
            }
            Expr::Scale(by, inner) => {
                inner.steps(basis, out);
                if let Some(Op::Linear(p, l)) = out.last_mut() {
                    *p *= by;
                    *l *= by;
                } else {
                    out.push(Op::Scale(*by));
                }
            }
        }
    }
}

/// The same steps over the percentages alone.
fn percents(steps: &[Op]) -> Vec<Op> {
    steps.iter().map(|op| if let Op::Linear(p, _) = op { Op::Linear(0.0, *p) } else { *op }).collect()
}

fn calc_sum<'i>(i: &mut Parser<'i, '_>, depth: usize) -> PResult<'i, Expr> {
    let mut acc = calc_product(i, depth)?;
    loop {
        let sign = i.try_parse(|i| {
            let location = i.current_source_location();
            match *i.next()? {
                Token::Delim('+') => Ok(1.0),
                Token::Delim('-') => Ok(-1.0),
                _ => Err(location.new_custom_error::<_, ()>(())),
            }
        });
        let Ok(sign) = sign else { break };
        let location = i.current_source_location();
        let rhs = calc_product(i, depth)?;
        if rhs.is_number() != acc.is_number() {
            return Err(location.new_custom_error(()));
        }
        acc = acc.plus(if sign < 0.0 { rhs.scaled(-1.0) } else { rhs });
    }
    Ok(acc)
}

fn calc_product<'i>(i: &mut Parser<'i, '_>, depth: usize) -> PResult<'i, Expr> {
    let mut acc = calc_operand(i, depth)?;
    loop {
        let op = i.try_parse(|i| {
            let location = i.current_source_location();
            match *i.next()? {
                Token::Delim('*') => Ok(true),
                Token::Delim('/') => Ok(false),
                _ => Err(location.new_custom_error::<_, ()>(())),
            }
        });
        let Ok(multiply) = op else { break };
        let location = i.current_source_location();
        let (expr, by) = match (multiply, acc, calc_operand(i, depth)?) {
            (true, Expr::Number(by), rhs) => (rhs, by),
            (true, lhs, Expr::Number(by)) => (lhs, by),
            (false, lhs, Expr::Number(by)) => (lhs, 1.0 / by),
            _ => return Err(location.new_custom_error(())),
        };
        if !by.is_finite() {
            return Err(location.new_custom_error(()));
        }
        acc = expr.scaled(by);
    }
    Ok(acc)
}

fn calc_operand<'i>(i: &mut Parser<'i, '_>, depth: usize) -> PResult<'i, Expr> {
    let location = i.current_source_location();
    let mut c = [0.0; UNITS];
    match *i.next()? {
        Token::Number { value, .. } => return Ok(Expr::Number(value)),
        Token::Percentage { unit_value, .. } => c[LenUnit::Percent as usize] = unit_value,
        Token::Dimension { value, ref unit, .. } => {
            let l = len_from_dimension(value, unit).ok_or_else(|| location.new_custom_error(()))?;
            c[l.unit as usize] = l.value;
        }
        Token::ParenthesisBlock => {
            if depth >= MAX_MATH_DEPTH {
                return Err(location.new_custom_error(()));
            }
            return i.parse_nested_block(|i| calc_sum(i, depth + 1));
        }
        Token::Function(ref name) => {
            let name = name.clone();
            return math_function(&name, i, depth);
        }
        _ => return Err(location.new_custom_error(())),
    }
    Ok(Expr::Sum(c))
}

/// Lengths past this many CSS px are clamped (`calc(infinity * 1px)` arrives as f32::MAX).
const MAX_PX: f32 = 9999.0;

pub(super) fn encode(v: Value, basis: &BoxBasis) -> Encoded {
    match v {
        Value::Auto => (LPA_AUTO, 0.0),
        Value::Len(l) if l.unit == LenUnit::Percent => (LPA_PERCENT, l.value),
        Value::Len(l) if l.unit == LenUnit::Dppx => (LPA_LENGTH, l.value.clamp(-MAX_PX, MAX_PX)),
        Value::Len(l) => (LPA_LENGTH, basis.lengths.px(l).clamp(-MAX_PX, MAX_PX) * basis.scale),
    }
}

/// A sum's percentage and its lengths in platform pixels.
fn percent_and_length(c: &[f32; UNITS], basis: &BoxBasis) -> (f32, f32) {
    let mut length = c[LenUnit::Dppx as usize];
    for (k, coefficient) in c.iter().enumerate() {
        if coefficient.abs() > 0.0 && k != LenUnit::Percent as usize && k != LenUnit::Dppx as usize {
            let unit = UNIT_ORDER[k];
            length += basis.lengths.px(Len { unit, value: *coefficient }) * basis.scale;
        }
    }
    (c[LenUnit::Percent as usize], length.clamp(-MAX_PX * basis.scale, MAX_PX * basis.scale))
}

/// As [`encode`], keeping a calc() of a percentage and a length as both. A `min()` or `max()`
/// layout has to decide is a number in the math table, with NaN for the length.
pub(crate) fn encode_calc(v: CalcValue, basis: &BoxBasis) -> EncodedCalc {
    let (percent, length) = match v {
        CalcValue::Plain(v) => {
            let (t, value) = encode(v, basis);
            return (t, value, 0.0);
        }
        CalcValue::Math(Expr::Sum(c)) => percent_and_length(&c, basis),
        CalcValue::Math(expr) => {
            let mut steps = Vec::new();
            expr.steps(basis, &mut steps);
            let constant = steps.iter().all(|op| !matches!(op, Op::Linear(p, _) if *p != 0.0));
            match steps[..] {
                [Op::Linear(p, l)] => (p, l),
                _ if constant => (0.0, evaluate(&steps, 0.0)),
                _ => match intern(&steps) {
                    Some(id) => return (CALC_TYPE, id as f32, f32::NAN),
                    None => return (LPA_LENGTH, 0.0, 0.0),
                },
            }
        }
    };
    if !percent.is_finite() || !length.is_finite() {
        return (LPA_LENGTH, 0.0, 0.0);
    }
    if percent == 0.0 {
        (LPA_LENGTH, length, 0.0)
    } else if length == 0.0 {
        (LPA_PERCENT, percent, 0.0)
    } else {
        (CALC_TYPE, percent, length)
    }
}

const UNIT_ORDER: [LenUnit; UNITS] = [
    LenUnit::Px,
    LenUnit::Percent,
    LenUnit::Em,
    LenUnit::Rem,
    LenUnit::Vw,
    LenUnit::Vh,
    LenUnit::Vmin,
    LenUnit::Vmax,
    LenUnit::Dppx,
];

/// Length-percentage codes for an [`EncodedCalc`].
pub fn lp_codes_calc((t, v, l): EncodedCalc) -> EncodedCalc {
    match t {
        LPA_PERCENT => (1, v, l),
        CALC_TYPE => (CALC_TYPE, v, l),
        _ => (0, v, l),
    }
}

/// Length-percentage codes for an encoded value (`auto` is never produced where they apply).
pub fn lp_codes(v: Encoded) -> Encoded {
    (if v.0 == LPA_PERCENT { 1 } else { 0 }, v.1)
}

fn expand<T: Clone>(list: Vec<T>) -> Option<[T; 4]> {
    Some(match list.as_slice() {
        [a] => [a, a, a, a],
        [a, b] => [a, b, a, b],
        [a, b, c] => [a, b, c, b],
        [a, b, c, d] => [a, b, c, d],
        _ => return None,
    }
    .map(T::clone))
}

fn list<'i, T: Clone>(input: &mut Parser<'i, '_>, f: impl Fn(&mut Parser<'i, '_>) -> PResult<'i, T>) -> PResult<'i, [T; 4]> {
    let mut out = vec![f(input)?];
    while out.len() < 4 {
        match input.try_parse(|i| f(i)) {
            Ok(v) => out.push(v),
            Err(_) => break,
        }
    }
    expand(out).ok_or_else(|| input.new_custom_error(()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidesKind {
    Padding,
    Margin,
    Inset,
}

/// Sides in the buffer's order: left, right, top, bottom; length-percentage-auto codes.
/// `padding` takes no `auto` and no negative values.
pub fn sides(css: &str, kind: SidesKind, basis: &BoxBasis) -> Option<[EncodedCalc; 4]> {
    let auto = kind != SidesKind::Padding;
    let css = css.trim();
    let [t, r, b, l] = match parse_with(css, |i| list(i, |i| value(i, auto))) {
        Some(plain) => plain.map(CalcValue::Plain),
        None => parse_with(css, |i| list(i, |i| value_calc(i, auto)))?,
    };
    if kind == SidesKind::Padding && [&t, &r, &b, &l].iter().any(|v| matches!(v, CalcValue::Plain(Value::Len(l)) if l.value < 0.0)) {
        return None;
    }
    let e = |v: CalcValue| encode_calc(v, basis);
    Some([e(l), e(r), e(t), e(b)])
}

fn non_negative<'i>(i: &mut Parser<'i, '_>) -> PResult<'i, Value> {
    let location = i.current_source_location();
    match value(i, false)? {
        Value::Len(l) if l.value >= 0.0 => Ok(Value::Len(l)),
        _ => Err(location.new_custom_error(())),
    }
}

/// Corners top-left x y, top-right x y, bottom-right x y, bottom-left x y; length-percentage-auto codes.
pub fn radius(css: &str, basis: &BoxBasis) -> Option<[Encoded; 8]> {
    let (h, v) = parse_with(css.trim(), |i| {
        let h = list(i, non_negative)?;
        let v = if i.try_parse(|i| i.expect_delim('/')).is_ok() { list(i, non_negative)? } else { h };
        Ok((h, v))
    })?;
    let e = |x: Value| encode(x, basis);
    Some([e(h[0]), e(v[0]), e(h[1]), e(v[1]), e(h[2]), e(v[2]), e(h[3]), e(v[3])])
}

fn corner<'i>(i: &mut Parser<'i, '_>) -> PResult<'i, f32> {
    let location = i.current_source_location();
    if let Ok(k) = i.try_parse(|i| {
        let location = i.current_source_location();
        let ident = i.expect_ident()?;
        Ok::<_, ParseError<'i, ()>>(cssparser::match_ignore_ascii_case! { ident,
            "round" => 1.0,
            "squircle" => 2.0,
            "bevel" => 0.0,
            "scoop" => -1.0,
            "notch" => f32::NEG_INFINITY,
            "square" => f32::INFINITY,
            _ => return Err(location.new_custom_error(())),
        })
    }) {
        return Ok(k);
    }
    let name = i.expect_function()?.clone();
    if !name.eq_ignore_ascii_case("superellipse") {
        return Err(location.new_custom_error(()));
    }
    i.parse_nested_block(|i| {
        if let Ok(v) = i.try_parse(|i| i.expect_number()) {
            return Ok(v);
        }
        let location = i.current_source_location();
        let ident = i.expect_ident()?;
        if ident.eq_ignore_ascii_case("infinity") {
            Ok(f32::INFINITY)
        } else if ident.eq_ignore_ascii_case("-infinity") {
            Ok(f32::NEG_INFINITY)
        } else {
            Err(location.new_custom_error(()))
        }
    })
}

/// Each corner's superellipse parameter, top-left, top-right, bottom-right, bottom-left.
pub fn corner_shape(css: &str) -> Option<[f32; 4]> {
    let t = css.trim();
    if t.is_empty() || ["initial", "unset", "revert", "none"].iter().any(|k| t.eq_ignore_ascii_case(k)) {
        return Some([1.0; 4]);
    }
    parse_with(t, |i| list(i, corner))
}

/// The buffer's border-style codes.
const BORDER_STYLES: [&str; 10] = ["none", "hidden", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset"];

/// `border` / `border-<side>`: each part is `None` when the value leaves it out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderParts {
    /// Platform pixels.
    pub width: Option<f32>,
    pub style: Option<u8>,
    /// `Some(None)` is `currentColor`.
    pub color: Option<Option<CssColor>>,
}

pub(super) fn width_of<'i>(i: &mut Parser<'i, '_>, basis: &BoxBasis) -> PResult<'i, f32> {
    let location = i.current_source_location();
    if let Ok(w) = i.try_parse(|i| {
        let location = i.current_source_location();
        let ident = i.expect_ident()?;
        Ok::<_, ParseError<'i, ()>>(cssparser::match_ignore_ascii_case! { ident,
            "thin" => 1.0,
            "medium" => 3.0,
            "thick" => 5.0,
            _ => return Err(location.new_custom_error(())),
        })
    }) {
        return Ok(w * basis.scale);
    }
    match value_calc(i, false)? {
        CalcValue::Plain(Value::Len(l)) if l.unit != LenUnit::Percent && l.value >= 0.0 => {
            Ok(encode(Value::Len(l), basis).1)
        }
        CalcValue::Math(expr) => {
            let (ty, val, _) = encode_calc(CalcValue::Math(expr), basis);
            if ty == LPA_LENGTH && val.is_finite() {
                Ok(val.max(0.0))
            } else {
                Err(location.new_custom_error(()))
            }
        }
        _ => Err(location.new_custom_error(())),
    }
}
pub(super) fn style_of<'i>(i: &mut Parser<'i, '_>) -> PResult<'i, u8> {
    let location = i.current_source_location();
    let ident = i.expect_ident()?;
    BORDER_STYLES
        .iter()
        .position(|s| ident.eq_ignore_ascii_case(s))
        .map(|p| p as u8)
        .ok_or_else(|| location.new_custom_error(()))
}

pub fn border(css: &str, basis: &BoxBasis) -> Option<BorderParts> {
    parse_with(css.trim(), |i| {
        let mut parts = BorderParts { width: None, style: None, color: None };
        while !i.is_exhausted() {
            if parts.width.is_none() {
                if let Ok(w) = i.try_parse(|i| width_of(i, basis)) {
                    parts.width = Some(w);
                    continue;
                }
            }
            if parts.style.is_none() {
                if let Ok(s) = i.try_parse(style_of) {
                    parts.style = Some(s);
                    continue;
                }
            }
            if parts.color.is_none() {
                if let Ok(c) = i.try_parse(parse_color) {
                    parts.color = Some(Some(c).filter(|c| *c != CssColor::CurrentColor));
                    continue;
                }
            }
            return Err(i.new_custom_error(()));
        }
        Ok(parts)
    })
}

const MEDIUM: f32 = 3.0;
const SOLID: u8 = 4;
const BLACK: u32 = 0xff00_0000;

fn put(buf: &mut [u8], (ty, value): Encoded, keys: (StyleKeys, StyleKeys)) {
    put_i8(buf, keys.0, ty);
    put_f32(buf, keys.1, value);
}

use StyleKeys as K;

const PADDING_KEYS: [(K, K); 4] = [
    (K::PADDING_LEFT_TYPE, K::PADDING_LEFT_VALUE),
    (K::PADDING_RIGHT_TYPE, K::PADDING_RIGHT_VALUE),
    (K::PADDING_TOP_TYPE, K::PADDING_TOP_VALUE),
    (K::PADDING_BOTTOM_TYPE, K::PADDING_BOTTOM_VALUE),
];
const MARGIN_KEYS: [(K, K); 4] = [
    (K::MARGIN_LEFT_TYPE, K::MARGIN_LEFT_VALUE),
    (K::MARGIN_RIGHT_TYPE, K::MARGIN_RIGHT_VALUE),
    (K::MARGIN_TOP_TYPE, K::MARGIN_TOP_VALUE),
    (K::MARGIN_BOTTOM_TYPE, K::MARGIN_BOTTOM_VALUE),
];
const INSET_KEYS: [(K, K); 4] = [
    (K::INSET_LEFT_TYPE, K::INSET_LEFT_VALUE),
    (K::INSET_RIGHT_TYPE, K::INSET_RIGHT_VALUE),
    (K::INSET_TOP_TYPE, K::INSET_TOP_VALUE),
    (K::INSET_BOTTOM_TYPE, K::INSET_BOTTOM_VALUE),
];
const PADDING_CALC_KEYS: [K; 4] =
    [K::PADDING_LEFT_CALC_LENGTH, K::PADDING_RIGHT_CALC_LENGTH, K::PADDING_TOP_CALC_LENGTH, K::PADDING_BOTTOM_CALC_LENGTH];
const MARGIN_CALC_KEYS: [K; 4] =
    [K::MARGIN_LEFT_CALC_LENGTH, K::MARGIN_RIGHT_CALC_LENGTH, K::MARGIN_TOP_CALC_LENGTH, K::MARGIN_BOTTOM_CALC_LENGTH];
const INSET_CALC_KEYS: [K; 4] =
    [K::INSET_LEFT_CALC_LENGTH, K::INSET_RIGHT_CALC_LENGTH, K::INSET_TOP_CALC_LENGTH, K::INSET_BOTTOM_CALC_LENGTH];
/// Per side, left, right, top, bottom: width type, width value, style, color.
pub(super) const BORDER_KEYS: [(K, K, K, K); 4] = [
    (K::BORDER_LEFT_TYPE, K::BORDER_LEFT_VALUE, K::BORDER_LEFT_STYLE, K::BORDER_LEFT_COLOR),
    (K::BORDER_RIGHT_TYPE, K::BORDER_RIGHT_VALUE, K::BORDER_RIGHT_STYLE, K::BORDER_RIGHT_COLOR),
    (K::BORDER_TOP_TYPE, K::BORDER_TOP_VALUE, K::BORDER_TOP_STYLE, K::BORDER_TOP_COLOR),
    (K::BORDER_BOTTOM_TYPE, K::BORDER_BOTTOM_VALUE, K::BORDER_BOTTOM_STYLE, K::BORDER_BOTTOM_COLOR),
];
/// In `radius` order: top-left x y, top-right x y, bottom-right x y, bottom-left x y.
const RADIUS_KEYS: [(K, K); 8] = [
    (K::BORDER_RADIUS_TOP_LEFT_X_TYPE, K::BORDER_RADIUS_TOP_LEFT_X_VALUE),
    (K::BORDER_RADIUS_TOP_LEFT_Y_TYPE, K::BORDER_RADIUS_TOP_LEFT_Y_VALUE),
    (K::BORDER_RADIUS_TOP_RIGHT_X_TYPE, K::BORDER_RADIUS_TOP_RIGHT_X_VALUE),
    (K::BORDER_RADIUS_TOP_RIGHT_Y_TYPE, K::BORDER_RADIUS_TOP_RIGHT_Y_VALUE),
    (K::BORDER_RADIUS_BOTTOM_RIGHT_X_TYPE, K::BORDER_RADIUS_BOTTOM_RIGHT_X_VALUE),
    (K::BORDER_RADIUS_BOTTOM_RIGHT_Y_TYPE, K::BORDER_RADIUS_BOTTOM_RIGHT_Y_VALUE),
    (K::BORDER_RADIUS_BOTTOM_LEFT_X_TYPE, K::BORDER_RADIUS_BOTTOM_LEFT_X_VALUE),
    (K::BORDER_RADIUS_BOTTOM_LEFT_Y_TYPE, K::BORDER_RADIUS_BOTTOM_LEFT_Y_VALUE),
];
const EXPONENT_KEYS: [K; 4] = [
    K::BORDER_RADIUS_TOP_LEFT_EXPONENT,
    K::BORDER_RADIUS_TOP_RIGHT_EXPONENT,
    K::BORDER_RADIUS_BOTTOM_RIGHT_EXPONENT,
    K::BORDER_RADIUS_BOTTOM_LEFT_EXPONENT,
];

/// Parses `css` for the [`property`] code and writes it into `buf`, a node's style buffer.
/// An empty value resets the property; an invalid one leaves `buf` untouched and returns false.
/// A `border` leaves out parts as medium, solid and black; `currentColor` is `current_argb`.
pub fn apply(prop: u8, css: &str, basis: &BoxBasis, current_argb: u32, buf: &mut [u8]) -> bool {
    let empty = css.trim().is_empty();
    match prop {
        property::PADDING | property::MARGIN | property::INSET => {
            let (kind, keys) = match prop {
                property::PADDING => (SidesKind::Padding, &PADDING_KEYS),
                property::MARGIN => (SidesKind::Margin, &MARGIN_KEYS),
                _ => (SidesKind::Inset, &INSET_KEYS),
            };
            let calc_keys = match prop {
                property::PADDING => &PADDING_CALC_KEYS,
                property::MARGIN => &MARGIN_CALC_KEYS,
                _ => &INSET_CALC_KEYS,
            };
            let Some(values) = (if empty { Some([(LPA_LENGTH, 0.0, 0.0); 4]) } else { sides(css, kind, basis) }) else {
                return false;
            };
            for ((v, k), c) in values.into_iter().zip(keys).zip(calc_keys) {
                let (t, value, length) = if kind == SidesKind::Padding { lp_codes_calc(v) } else { v };
                put(buf, (t, value), *k);
                if length != 0.0 {
                    put_f32(buf, *c, length);
                }
            }
        }
        property::BORDER..=property::BORDER_BOTTOM => {
            let (width, style, argb) = if empty {
                (0.0, 0, 0)
            } else {
                let Some(p) = border(css, basis) else { return false };
                let argb = match p.color {
                    None => BLACK,
                    Some(None) => current_argb,
                    Some(Some(c)) => c.argb(),
                };
                let style = p.style.unwrap_or(SOLID);
                let width = if style <= 1 { 0.0 } else { p.width.unwrap_or(MEDIUM * basis.scale) };
                (width, style, argb)
            };
            let sides = match prop {
                property::BORDER => 0..4,
                property::BORDER_LEFT => 0..1,
                property::BORDER_RIGHT => 1..2,
                property::BORDER_TOP => 2..3,
                _ => 3..4,
            };
            for (t, v, s, c) in &BORDER_KEYS[sides] {
                put_i8(buf, *t, 0);
                put_f32(buf, *v, width);
                put_u8(buf, *s, style);
                put_u32(buf, *c, argb);
            }
        }
        property::BORDER_RADIUS => {
            let Some(values) = (if empty { Some([(LPA_LENGTH, 0.0); 8]) } else { radius(css, basis) }) else {
                return false;
            };
            for (v, k) in values.into_iter().zip(&RADIUS_KEYS) {
                put(buf, lp_codes(v), *k);
            }
        }
        property::CORNER_SHAPE => {
            let Some(e) = corner_shape(css) else { return false };
            for (v, k) in e.into_iter().zip(EXPONENT_KEYS) {
                put_f32(buf, k, v);
            }
        }
        property::CORNER_SHAPE_TOP_LEFT..=property::CORNER_SHAPE_BOTTOM_LEFT => {
            let Some(e) = (if empty { Some(1.0) } else { parse_with(css.trim(), corner) }) else { return false };
            put_f32(buf, EXPONENT_KEYS[(prop - property::CORNER_SHAPE_TOP_LEFT) as usize], e);
        }
        property::BORDER_COLOR => {
            let Some(c) = parse_with(css.trim(), |i| {
                list(i, |i| {
                    Ok(match parse_color(i)? {
                        CssColor::Argb(argb) => argb,
                        CssColor::CurrentColor => current_argb,
                    })
                })
            }) else {
                return false;
            };
            for ((_, _, _, key), v) in BORDER_KEYS.iter().zip(sides_lrtb(c)) {
                put_u32(buf, *key, v);
            }
        }
        property::BORDER_STYLE => {
            let Some(st) = parse_with(css.trim(), |i| list(i, style_of)) else { return false };
            for ((t, val_key, key, _), v) in BORDER_KEYS.iter().zip(sides_lrtb(st)) {
                put_u8(buf, *key, v);
                if v <= 1 {
                    put_i8(buf, *t, 0);
                    put_f32(buf, *val_key, 0.0);
                }
            }
        }
        property::BORDER_WIDTH => {
            let Some(w) = parse_with(css.trim(), |i| list(i, |i| width_of(i, basis))) else { return false };
            for ((t, v, _, _), w) in BORDER_KEYS.iter().zip(sides_lrtb(w)) {
                put_i8(buf, *t, 0);
                put_f32(buf, *v, w);
            }
        }
        _ => return false,
    }
    true
}

/// Top, right, bottom, left (CSS order) into the buffer's left, right, top, bottom.
fn sides_lrtb<T: Copy>([t, r, b, l]: [T; 4]) -> [T; 4] {
    [l, r, t, b]
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASIS: BoxBasis = BoxBasis { lengths: LengthBasis { em: 10.0, rem: 16.0, viewport: (400.0, 800.0) }, scale: 2.0 };

    #[test]
    fn padding_margin_inset() {
        assert_eq!(sides("1px 2em", SidesKind::Padding, &BASIS), Some([(1, 40.0, 0.0), (1, 40.0, 0.0), (1, 2.0, 0.0), (1, 2.0, 0.0)]));
        assert_eq!(sides("10% 3", SidesKind::Margin, &BASIS), Some([(1, 6.0, 0.0), (1, 6.0, 0.0), (2, 0.1, 0.0), (2, 0.1, 0.0)]));
        assert_eq!(sides("auto 1px 2px", SidesKind::Margin, &BASIS).unwrap()[2], (LPA_AUTO, 0.0, 0.0));
        assert_eq!(sides("-1px", SidesKind::Margin, &BASIS).unwrap()[0], (1, -2.0, 0.0));
        assert_eq!(sides("4dppx", SidesKind::Inset, &BASIS).unwrap()[0], (1, 4.0, 0.0));
        assert!(sides("-1px", SidesKind::Padding, &BASIS).is_none());
        assert!(sides("auto", SidesKind::Padding, &BASIS).is_none());
        assert!(sides("1px 2px 3px 4px 5px", SidesKind::Margin, &BASIS).is_none());
        assert!(sides("red", SidesKind::Margin, &BASIS).is_none());
        assert_eq!(lp_codes((LPA_PERCENT, 0.5)), (1, 0.5));
        assert_eq!(lp_codes((LPA_LENGTH, 3.0)), (0, 3.0));
    }

    #[test]
    fn radius_with_slash() {
        let r = radius("10px 20% / 5px", &BASIS).unwrap();
        assert_eq!(r[0], (1, 20.0));
        assert_eq!(r[1], (1, 10.0));
        assert_eq!(r[2], (2, 0.2));
        assert_eq!(r[7], (1, 10.0));
        assert!(radius("-1px", &BASIS).is_none());
        assert!(radius("1px / ", &BASIS).is_none());
    }

    #[test]
    fn corner_shapes() {
        assert_eq!(corner_shape("squircle bevel"), Some([2.0, 0.0, 2.0, 0.0]));
        assert_eq!(corner_shape("superellipse(3) notch"), Some([3.0, f32::NEG_INFINITY, 3.0, f32::NEG_INFINITY]));
        assert_eq!(corner_shape("superellipse(infinity)"), Some([f32::INFINITY; 4]));
        assert_eq!(corner_shape("none"), Some([1.0; 4]));
        assert_eq!(corner_shape("superellipse(1.5) superellipse(-2)"), Some([1.5, -2.0, 1.5, -2.0]));
        assert_eq!(corner_shape("superellipse(-infinity)"), Some([f32::NEG_INFINITY; 4]));
        assert_eq!(corner_shape("round bevel scoop squircle"), Some([1.0, 0.0, -1.0, 2.0]));
        assert!(corner_shape("blob").is_none());
        assert!(corner_shape("superellipse").is_none());
        assert!(corner_shape("round round round round round").is_none());
    }

    #[test]
    fn border_parts() {
        assert_eq!(border("1px solid red", &BASIS), Some(BorderParts { width: Some(2.0), style: Some(4), color: Some(Some(CssColor::Argb(0xffff0000))) }));
        assert_eq!(border("dashed thick", &BASIS), Some(BorderParts { width: Some(10.0), style: Some(3), color: None }));
        assert_eq!(border("1em currentColor", &BASIS).unwrap().color, Some(None));
        assert_eq!(border("2 rgb(0 0 0 / 50%)", &BASIS).unwrap().width, Some(4.0), "bare numbers are px");
        assert!(border("1px 2px", &BASIS).is_none());
        assert!(border("solid solid", &BASIS).is_none());
        assert!(border("10%", &BASIS).is_none());
    }

    fn f32_at(buf: &[u8], k: StyleKeys) -> f32 {
        f32::from_le_bytes(buf[k as usize..k as usize + 4].try_into().unwrap())
    }

    #[test]
    fn calc_sums() {
        let one = |css: &str| sides(css, SidesKind::Inset, &BASIS).map(|s| s[0]);
        assert_eq!(one("calc(50% - 8px)"), Some((CALC_TYPE, 0.5, -16.0)));
        assert_eq!(one("calc(1rem + 2em - 25% * 2)"), Some((CALC_TYPE, -0.5, 72.0)));
        assert_eq!(one("calc((100% - 4px) / 2)"), Some((CALC_TYPE, 0.5, -4.0)));
        assert_eq!(one("calc(2 * 3px + 1dppx)"), Some((LPA_LENGTH, 13.0, 0.0)));
        assert_eq!(one("calc(25% + 25%)"), Some((LPA_PERCENT, 0.5, 0.0)));
        assert_eq!(one("calc(10vw - calc(10% + 1px))"), Some((CALC_TYPE, -0.1, 78.0)));
        assert!(one("calc(50% * 2px)").is_none());
        assert!(one("calc(1px + 2)").is_none());
        assert!(one("min(50%, 10)").is_none());
        assert!(one("clamp(1px, 50%)").is_none());
        assert!(one("max()").is_none());
        assert_eq!(one("min(4px, 1rem)"), Some((LPA_LENGTH, 8.0, 0.0)));
        assert_eq!(one("max(40%, 60%)"), Some((LPA_PERCENT, 0.6, 0.0)));
        assert_eq!(one("calc(min(4px, 1rem) + 50%)"), one("calc(4px + 50%)"));
        assert_eq!(
            sides("calc(10% + 1px) 0", SidesKind::Padding, &BASIS).map(|s| lp_codes_calc(s[2])),
            Some((CALC_TYPE, 0.1, 2.0))
        );
    }

    #[test]
    fn math_functions_resolve_against_the_basis() {
        use crate::style::utils::{calc_handle, resolve_calc};
        let at = |css: &str, basis: f32| {
            let (ty, value, length) = sides(css, SidesKind::Inset, &BASIS).unwrap()[0];
            assert_eq!(ty, CALC_TYPE, "{css}");
            assert!(length.is_nan(), "{css}");
            resolve_calc(calc_handle(value, length), basis)
        };
        assert_eq!(at("min(100% - 32px, 600px)", 500.0), 436.0);
        assert_eq!(at("min(100% - 32px, 600px)", 5000.0), 1200.0);
        assert_eq!([100.0, 1000.0, 9000.0].map(|b| at("clamp(1rem, 5%, 64px)", b)), [32.0, 50.0, 128.0]);
        assert_eq!(at("calc(max(10%, 20px) * -2 + 1px)", 1000.0), -198.0);
        assert_eq!(at("calc(100% - min(50%, 10px))", 100.0), 80.0);
        assert_eq!(at("MAX(50%, min(10px, 1em), 1vw)", 100.0), 50.0);
        let sides = sides("0 min(50%, 10px)", SidesKind::Padding, &BASIS).unwrap();
        assert_eq!(sides[0].1, sides[1].1, "the same expression is stored once");
    }

    #[test]
    fn apply_writes_calc_lengths() {
        let mut buf = vec![0u8; crate::style::arena::STYLE_BUFFER_SIZE];
        assert!(apply(property::INSET, "calc(50% - 8px) 0", &BASIS, 0, &mut buf));
        assert_eq!(buf[K::INSET_TOP_TYPE as usize] as i8, CALC_TYPE);
        assert_eq!(f32_at(&buf, K::INSET_TOP_VALUE), 0.5);
        assert_eq!(f32_at(&buf, K::INSET_TOP_CALC_LENGTH), -16.0);
        assert_eq!(buf[K::INSET_LEFT_TYPE as usize] as i8, LPA_LENGTH);
        assert_eq!(f32_at(&buf, K::INSET_LEFT_CALC_LENGTH), 0.0);
        assert!(apply(property::INSET, "1px", &BASIS, 0, &mut buf));
        assert_eq!(buf[K::INSET_TOP_TYPE as usize] as i8, LPA_LENGTH, "a plain value replaces the calc type");
    }

    #[test]
    fn apply_writes_the_buffer() {
        let mut buf = vec![0u8; crate::style::arena::STYLE_BUFFER_SIZE];
        assert!(apply(property::PADDING, "1px 10%", &BASIS, 0, &mut buf));
        assert_eq!(buf[K::PADDING_LEFT_TYPE as usize], 1);
        assert_eq!(f32_at(&buf, K::PADDING_LEFT_VALUE), 0.1);
        assert_eq!(buf[K::PADDING_TOP_TYPE as usize], 0);
        assert_eq!(f32_at(&buf, K::PADDING_TOP_VALUE), 2.0);

        assert!(apply(property::MARGIN, "auto 3px", &BASIS, 0, &mut buf));
        assert_eq!(buf[K::MARGIN_TOP_TYPE as usize], 0);
        assert_eq!(buf[K::MARGIN_LEFT_TYPE as usize], 1);
        assert_eq!(f32_at(&buf, K::MARGIN_LEFT_VALUE), 6.0);

        let before = buf.clone();
        assert!(!apply(property::MARGIN, "1px red", &BASIS, 0, &mut buf));
        assert_eq!(buf, before, "an invalid value leaves the buffer alone");

        assert!(apply(property::BORDER_TOP, "dashed currentColor", &BASIS, 0xff123456, &mut buf));
        assert_eq!(f32_at(&buf, K::BORDER_TOP_VALUE), 6.0, "medium");
        assert_eq!(buf[K::BORDER_TOP_STYLE as usize], 3);
        assert_eq!(u32::from_le_bytes(buf[K::BORDER_TOP_COLOR as usize..][..4].try_into().unwrap()), 0xff123456);
        assert_eq!(buf[K::BORDER_LEFT_STYLE as usize], 0, "other sides untouched");

        assert!(apply(property::BORDER, "1px", &BASIS, 0, &mut buf));
        assert_eq!(buf[K::BORDER_LEFT_STYLE as usize], SOLID);
        assert_eq!(u32::from_le_bytes(buf[K::BORDER_LEFT_COLOR as usize..][..4].try_into().unwrap()), BLACK);
        assert!(apply(property::BORDER, "", &BASIS, 0, &mut buf));
        assert_eq!((f32_at(&buf, K::BORDER_BOTTOM_VALUE), buf[K::BORDER_BOTTOM_STYLE as usize]), (0.0, 0));

        assert!(apply(property::CORNER_SHAPE, "squircle", &BASIS, 0, &mut buf));
        assert!(apply(property::BORDER_RADIUS, "4px / 50%", &BASIS, 0, &mut buf));
        assert_eq!(f32_at(&buf, K::BORDER_RADIUS_TOP_LEFT_EXPONENT), 2.0, "border-radius keeps corner-shape");
        assert_eq!(buf[K::BORDER_RADIUS_BOTTOM_LEFT_Y_TYPE as usize], 1);
        assert_eq!(f32_at(&buf, K::BORDER_RADIUS_BOTTOM_LEFT_X_VALUE), 8.0);

        assert!(apply(property::CORNER_SHAPE_BOTTOM_RIGHT, "superellipse( 3 )", &BASIS, 0, &mut buf));
        assert_eq!(f32_at(&buf, K::BORDER_RADIUS_BOTTOM_RIGHT_EXPONENT), 3.0);
        assert!(!apply(property::CORNER_SHAPE_BOTTOM_RIGHT, "round round", &BASIS, 0, &mut buf));
        assert!(apply(property::INSET, "3.4e38px", &BASIS, 0, &mut buf));
        assert_eq!(f32_at(&buf, K::INSET_LEFT_VALUE), 9999.0 * 2.0, "huge lengths clamp");
    }

    #[test]
    fn border_side_lists() {
        let mut buf = vec![0u8; crate::style::arena::STYLE_BUFFER_SIZE];
        let u32_at = |buf: &[u8], k: K| u32::from_le_bytes(buf[k as usize..][..4].try_into().unwrap());
        assert!(apply(property::BORDER_COLOR, "red currentColor", &BASIS, 0xff123456, &mut buf));
        assert_eq!(u32_at(&buf, K::BORDER_TOP_COLOR), 0xffff0000);
        assert_eq!(u32_at(&buf, K::BORDER_LEFT_COLOR), 0xff123456);
        assert!(apply(property::BORDER_STYLE, "solid dashed dotted", &BASIS, 0, &mut buf));
        assert_eq!([buf[K::BORDER_TOP_STYLE as usize], buf[K::BORDER_RIGHT_STYLE as usize], buf[K::BORDER_BOTTOM_STYLE as usize], buf[K::BORDER_LEFT_STYLE as usize]], [4, 3, 2, 3]);
        assert!(apply(property::BORDER_WIDTH, "thin 2px", &BASIS, 0, &mut buf));
        assert_eq!(f32_at(&buf, K::BORDER_TOP_VALUE), 2.0);
        assert_eq!(f32_at(&buf, K::BORDER_LEFT_VALUE), 4.0);
        let before = buf.clone();
        for (prop, bad) in [(property::BORDER_COLOR, "red nope"), (property::BORDER_STYLE, "solid wiggly"), (property::BORDER_WIDTH, "10%"), (property::BORDER_WIDTH, "-1px"), (property::BORDER_COLOR, "")] {
            assert!(!apply(prop, bad, &BASIS, 0, &mut buf), "{bad}");
        }
        assert_eq!(buf, before);
    }

    #[test]
    fn deeply_nested_math_is_rejected_without_stack_overflow() {
        let mut buf = vec![0u8; crate::style::arena::STYLE_BUFFER_SIZE];
        let deep_calc = format!("{}10px{}", "calc(".repeat(40), ")".repeat(40));
        let deep_parens = format!("calc({}10px{})", "(".repeat(40), ")".repeat(40));
        let deep_min = format!("{}10px{}", "min(20px, ".repeat(40), ")".repeat(40));
        assert!(!apply(property::PADDING, &deep_calc, &BASIS, 0, &mut buf));
        assert!(!apply(property::PADDING, &deep_parens, &BASIS, 0, &mut buf));
        assert!(!apply(property::PADDING, &deep_min, &BASIS, 0, &mut buf));
        let ok_calc = format!("{}10px{}", "calc(".repeat(10), ")".repeat(10));
        assert!(apply(property::PADDING, &ok_calc, &BASIS, 0, &mut buf));
        assert_eq!(f32_at(&buf, K::PADDING_TOP_VALUE), 20.0);
        let flat_add = format!("calc({})", vec!["min(1px, 2%)"; 15_000].join(" + "));
        assert!(apply(property::PADDING, &flat_add, &BASIS, 0, &mut buf));
        let flat_scale = format!("calc(min(1px, 2%){})", " * 1".repeat(15_000));
        assert!(apply(property::PADDING, &flat_scale, &BASIS, 0, &mut buf));
    }
}
