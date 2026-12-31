//! CSS Custom Properties (`--*`) inheritance and `var(--name, fallback)` resolution
//! with cycle detection and DoS budgets.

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
    let mut expansions = 0usize;
    let mut output_bytes = 0usize;
    match resolve_vars_inner(raw, vars, &mut visited, 0, &mut expansions, &mut output_bytes) {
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
const MAX_VAR_EXPANSIONS: usize = 256;
const MAX_VAR_OUTPUT_BYTES: usize = 16_384;

fn push_checked(out: &mut String, s: &str, output_bytes: &mut usize) -> Option<()> {
    *output_bytes = output_bytes.checked_add(s.len())?;
    if *output_bytes > MAX_VAR_OUTPUT_BYTES || out.len().saturating_add(s.len()) > MAX_VAR_OUTPUT_BYTES {
        return None;
    }
    out.push_str(s);
    Some(())
}

fn resolve_vars_inner(
    input: &str,
    vars: &CustomProps,
    visited: &mut FxHashSet<String>,
    depth: usize,
    expansions: &mut usize,
    output_bytes: &mut usize,
) -> Option<String> {
    if depth > MAX_VAR_DEPTH {
        return None;
    }
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len().min(MAX_VAR_OUTPUT_BYTES));
    let mut i = 0;

    while i < bytes.len() {
        if i + 4 <= bytes.len()
            && (bytes[i] == b'v' || bytes[i] == b'V')
            && (bytes[i + 1] == b'a' || bytes[i + 1] == b'A')
            && (bytes[i + 2] == b'r' || bytes[i + 2] == b'R')
            && bytes[i + 3] == b'('
            && (i == 0 || !is_ident_char(bytes[i - 1]))
        {
            *expansions += 1;
            if *expansions > MAX_VAR_EXPANSIONS {
                return None;
            }
            // Find matching closing paren respecting nesting and strings.
            let content_start = i + 4;
            let Some(close_idx) = find_matching_paren(input, content_start) else {
                push_checked(&mut out, &input[i..], output_bytes)?;
                break;
            };
            let inner = &input[content_start..close_idx];
            let (name_raw, fallback) = split_var_args(inner);
            let name = name_raw.trim();

            if !name.starts_with("--") || visited.contains(name) {
                let fb = fallback?;
                let resolved_fb =
                    resolve_vars_inner(fb.trim(), vars, visited, depth + 1, expansions, output_bytes)?;
                push_checked(&mut out, &resolved_fb, output_bytes)?;
            } else if let Some(val) = vars.get(name) {
                visited.insert(name.to_string());
                let resolved =
                    resolve_vars_inner(val, vars, visited, depth + 1, expansions, output_bytes);
                visited.remove(name);
                match resolved {
                    Some(v) if !v.is_empty() => push_checked(&mut out, &v, output_bytes)?,
                    _ => {
                        if *expansions > MAX_VAR_EXPANSIONS || *output_bytes > MAX_VAR_OUTPUT_BYTES {
                            return None;
                        }
                        let fb = fallback?;
                        let resolved_fb = resolve_vars_inner(
                            fb.trim(),
                            vars,
                            visited,
                            depth + 1,
                            expansions,
                            output_bytes,
                        )?;
                        push_checked(&mut out, &resolved_fb, output_bytes)?;
                    }
                }
            } else {
                let fb = fallback?;
                let resolved_fb =
                    resolve_vars_inner(fb.trim(), vars, visited, depth + 1, expansions, output_bytes)?;
                push_checked(&mut out, &resolved_fb, output_bytes)?;
            }
            i = close_idx + 1;
        } else if let Some(ch) = input[i..].chars().next() {
            let len = ch.len_utf8();
            *output_bytes = output_bytes.checked_add(len)?;
            if *output_bytes > MAX_VAR_OUTPUT_BYTES || out.len().saturating_add(len) > MAX_VAR_OUTPUT_BYTES {
                return None;
            }
            out.push(ch);
            i += len;
        } else {
            break;
        }
    }
    Some(out)
}

#[inline]
fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

/// Scan `s` from `start` with initial parenthesis nesting `init_depth`, respecting
/// quoted strings and backslash escapes, returning the byte index where `stop_at(byte, depth)` fires.
fn scan_balanced(
    s: &str,
    start: usize,
    init_depth: usize,
    mut stop_at: impl FnMut(u8, usize) -> bool,
) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut depth = init_depth;
    let mut quote: Option<u8> = None;
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && i + 1 < bytes.len() {
                let next_len = s[i + 1..].chars().next().map_or(0, char::len_utf8);
                i += 1 + next_len;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else {
            if stop_at(b, depth) {
                return Some(i);
            }
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'(' => depth += 1,
                b')' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        i += s[i..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

fn find_matching_paren(s: &str, start: usize) -> Option<usize> {
    scan_balanced(s, start, 1, |b, d| b == b')' && d == 1)
}

fn split_var_args(inner: &str) -> (&str, Option<&str>) {
    match scan_balanced(inner, 0, 0, |b, d| b == b',' && d == 0) {
        Some(idx) => (&inner[..idx], Some(&inner[idx + 1..])),
        None => (inner, None),
    }
}
