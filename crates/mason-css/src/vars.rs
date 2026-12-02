//! CSS Custom Properties (`--*`) inheritance, `var(--name, fallback)` resolution
//! with cycle detection, and `calc(...)` arithmetic evaluation.

use rustc_hash::{FxHashMap, FxHashSet};
use std::borrow::Cow;
use std::sync::Arc;

/// Inherited map of CSS custom properties (`--vscode-*`, etc.).
///
/// Wrapped in `Arc` on DOM nodes so elements that declare no new `--*`
/// properties (e.g. 1,000 `.view-line > span.mtk*` token spans) share their
/// parent's map with zero allocations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CustomProps {
    map: FxHashMap<String, String>,
}

impl CustomProps {
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.map.get(name).map(|s| s.as_str())
    }

    #[inline]
    pub fn insert(&mut self, name: String, value: String) {
        self.map.insert(name, value);
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Extend a parent's `Arc<CustomProps>` with local overrides, cloning only
    /// when `overrides` is non-empty.
    pub fn inherit_with(
        parent: &Arc<CustomProps>,
        overrides: impl Iterator<Item = (String, String)>,
    ) -> Arc<CustomProps> {
        let mut iter = overrides.peekable();
        if iter.peek().is_none() {
            return Arc::clone(parent);
        }
        let mut next = (**parent).clone();
        for (k, v) in iter {
            let trimmed = v.trim();
            if trimmed.eq_ignore_ascii_case("initial") || trimmed.is_empty() {
                next.map.remove(&k);
            } else {
                next.map.insert(k, trimmed.to_string());
            }
        }
        Arc::new(next)
    }
}

/// Resolve all `var(--name[, fallback])` references in `raw` against `vars`.
///
/// Fast path: returns `Cow::Borrowed(raw)` with zero allocations when `raw`
/// does not contain `"var("` (true for >85% of CSS declarations).
pub fn resolve_vars<'a>(raw: &'a str, vars: &CustomProps) -> Cow<'a, str> {
    if !contains_var_ignore_case(raw) {
        return Cow::Borrowed(raw);
    }
    let mut visited = FxHashSet::default();
    match resolve_vars_inner(raw, vars, &mut visited, 0) {
        Some(s) => Cow::Owned(s),
        None => Cow::Owned(String::new()),
    }
}

#[inline]
fn contains_var_ignore_case(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() < 4 {
        return false;
    }
    for w in bytes.windows(4) {
        if (w[0] == b'v' || w[0] == b'V')
            && (w[1] == b'a' || w[1] == b'A')
            && (w[2] == b'r' || w[2] == b'R')
            && w[3] == b'('
        {
            return true;
        }
    }
    false
}

const MAX_VAR_DEPTH: usize = 32;

fn resolve_vars_inner(
    input: &str,
    vars: &CustomProps,
    visited: &mut FxHashSet<String>,
    depth: usize,
) -> Option<String> {
    if depth > MAX_VAR_DEPTH {
        return None;
    }
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        if i + 4 <= bytes.len()
            && (bytes[i] == b'v' || bytes[i] == b'V')
            && (bytes[i + 1] == b'a' || bytes[i + 1] == b'A')
            && (bytes[i + 2] == b'r' || bytes[i + 2] == b'R')
            && bytes[i + 3] == b'('
            && (i == 0 || !is_ident_char(bytes[i - 1]))
        {
            // Find matching closing paren respecting nesting and strings.
            let content_start = i + 4;
            let Some(close_idx) = find_matching_paren(input, content_start) else {
                out.push_str(&input[i..]);
                break;
            };
            let inner = &input[content_start..close_idx];
            let (name_raw, fallback) = split_var_args(inner);
            let name = name_raw.trim();

            if !name.starts_with("--") || visited.contains(name) {
                if let Some(fb) = fallback {
                    let resolved_fb = resolve_vars_inner(fb.trim(), vars, visited, depth + 1)?;
                    out.push_str(&resolved_fb);
                } else {
                    return None;
                }
            } else if let Some(val) = vars.get(name) {
                visited.insert(name.to_string());
                let resolved = resolve_vars_inner(val, vars, visited, depth + 1);
                visited.remove(name);
                match resolved {
                    Some(v) if !v.is_empty() => out.push_str(&v),
                    _ => {
                        if let Some(fb) = fallback {
                            let resolved_fb =
                                resolve_vars_inner(fb.trim(), vars, visited, depth + 1)?;
                            out.push_str(&resolved_fb);
                        } else {
                            return None;
                        }
                    }
                }
            } else if let Some(fb) = fallback {
                let resolved_fb = resolve_vars_inner(fb.trim(), vars, visited, depth + 1)?;
                out.push_str(&resolved_fb);
            } else {
                return None;
            }
            i = close_idx + 1;
        } else {
            let ch = input[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    Some(out)
}

#[inline]
fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

fn find_matching_paren(s: &str, start: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut depth = 1usize;
    let mut i = start;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn split_var_args(inner: &str) -> (&str, Option<&str>) {
    let bytes = inner.as_bytes();
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'(' => depth += 1,
                b')' => depth = depth.saturating_sub(1),
                b',' if depth == 0 => return (&inner[..i], Some(&inner[i + 1..])),
                _ => {}
            }
        }
        i += 1;
    }
    (inner, None)
}

/// Evaluate a simple CSS `calc(...)` expression to `(value, is_percent)` in px / %.
///
/// Supports `+`, `-`, `*`, `/`, nested parentheses, `px`, `em`, `rem`, `%`, and unitless numbers.
pub fn eval_calc(raw: &str, font_size: f32, root_font_size: f32) -> Option<(f32, bool)> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let expr = if lower.starts_with("calc(") && trimmed.ends_with(')') {
        &trimmed[5..trimmed.len() - 1]
    } else {
        return None;
    };
    let tokens = tokenize_calc(expr, font_size, root_font_size)?;
    let mut pos = 0;
    let val = parse_calc_add(&tokens, &mut pos)?;
    if pos == tokens.len() {
        Some(val)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy)]
enum CalcTok {
    Val(f32, bool),
    Plus,
    Minus,
    Mul,
    Div,
    LParen,
    RParen,
}

fn tokenize_calc(s: &str, font_size: f32, root_font_size: f32) -> Option<Vec<CalcTok>> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        match bytes[i] {
            b'(' => {
                out.push(CalcTok::LParen);
                i += 1;
            }
            b')' => {
                out.push(CalcTok::RParen);
                i += 1;
            }
            b'*' => {
                out.push(CalcTok::Mul);
                i += 1;
            }
            b'/' => {
                out.push(CalcTok::Div);
                i += 1;
            }
            b'+' if !matches!(out.last(), None | Some(CalcTok::LParen | CalcTok::Plus | CalcTok::Minus | CalcTok::Mul | CalcTok::Div)) => {
                out.push(CalcTok::Plus);
                i += 1;
            }
            b'-' if !matches!(out.last(), None | Some(CalcTok::LParen | CalcTok::Plus | CalcTok::Minus | CalcTok::Mul | CalcTok::Div))
                && (i + 1 >= bytes.len() || bytes[i + 1].is_ascii_whitespace()) =>
            {
                out.push(CalcTok::Minus);
                i += 1;
            }
            _ => {
                let start = i;
                if bytes[i] == b'+' || bytes[i] == b'-' {
                    i += 1;
                }
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    i += 1;
                }
                if i == start || (i == start + 1 && (bytes[start] == b'+' || bytes[start] == b'-')) {
                    return None;
                }
                let num: f32 = s[start..i].parse().ok()?;
                let ustart = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'%') {
                    i += 1;
                }
                let unit = &s[ustart..i];
                let (v, pct) = match unit.to_ascii_lowercase().as_str() {
                    "" | "px" => (num, false),
                    "%" => (num / 100.0, true),
                    "em" => (num * font_size, false),
                    "rem" => (num * root_font_size, false),
                    "ch" => (num * font_size * 0.6, false),
                    _ => return None,
                };
                out.push(CalcTok::Val(v, pct));
            }
        }
    }
    Some(out)
}

fn parse_calc_add(toks: &[CalcTok], pos: &mut usize) -> Option<(f32, bool)> {
    let mut lhs = parse_calc_mul(toks, pos)?;
    while *pos < toks.len() {
        match toks[*pos] {
            CalcTok::Plus => {
                *pos += 1;
                let rhs = parse_calc_mul(toks, pos)?;
                if lhs.1 != rhs.1 && lhs.0 != 0.0 && rhs.0 != 0.0 {
                    // Mixed px + % cannot be statically reduced without containing block width;
                    // preserve px-dominant fallback.
                    return None;
                }
                lhs = (lhs.0 + rhs.0, lhs.1 || rhs.1);
            }
            CalcTok::Minus => {
                *pos += 1;
                let rhs = parse_calc_mul(toks, pos)?;
                if lhs.1 != rhs.1 && lhs.0 != 0.0 && rhs.0 != 0.0 {
                    return None;
                }
                lhs = (lhs.0 - rhs.0, lhs.1 || rhs.1);
            }
            _ => break,
        }
    }
    Some(lhs)
}

fn parse_calc_mul(toks: &[CalcTok], pos: &mut usize) -> Option<(f32, bool)> {
    let mut lhs = parse_calc_atom(toks, pos)?;
    while *pos < toks.len() {
        match toks[*pos] {
            CalcTok::Mul => {
                *pos += 1;
                let rhs = parse_calc_atom(toks, pos)?;
                lhs = (lhs.0 * rhs.0, lhs.1 || rhs.1);
            }
            CalcTok::Div => {
                *pos += 1;
                let rhs = parse_calc_atom(toks, pos)?;
                if rhs.0 == 0.0 {
                    return None;
                }
                lhs = (lhs.0 / rhs.0, lhs.1);
            }
            _ => break,
        }
    }
    Some(lhs)
}

fn parse_calc_atom(toks: &[CalcTok], pos: &mut usize) -> Option<(f32, bool)> {
    match toks.get(*pos)? {
        CalcTok::Val(v, pct) => {
            *pos += 1;
            Some((*v, *pct))
        }
        CalcTok::LParen => {
            *pos += 1;
            let v = parse_calc_add(toks, pos)?;
            if !matches!(toks.get(*pos), Some(CalcTok::RParen)) {
                return None;
            }
            *pos += 1;
            Some(v)
        }
        _ => None,
    }
}
