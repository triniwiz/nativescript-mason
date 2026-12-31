//! CSS Cascading and Inheritance Level 5 `@layer` registry and post-order
//! cascade rank computation.
//!
//! Supports:
//! - Layer statements (`@layer base, theme, utilities;`)
//! - Named and dot-nested layer blocks (`@layer framework.theme { ... }`)
//! - Nested `@layer` blocks (`@layer framework { @layer base { ... } }`)
//! - Anonymous layer blocks (`@layer { ... }`)
//! - Post-order rank computation where sub-layers precede their parent layer's
//!   direct rules, unlayered rules rank above all layered normal rules, and
//!   `!important` rules invert layer priority.

use cssparser::{Parser, ParserInput, Token};
use rustc_hash::FxHashMap;

/// Full path of a cascade layer from the root, e.g. `["framework", "base"]`.
/// Empty paths represent unlayered styles.
pub type LayerPath = Vec<String>;

/// Cascade rank assigned to unlayered styles (highest normal rank, lowest `!important` rank).
pub const UNLAYERED_RANK: u32 = u32::MAX;

/// Prefix used to synthesize unique, unreferenceable names for anonymous `@layer { ... }` blocks.
const ANON_PREFIX: &str = "\0anon:";

/// Build a unique anonymous layer segment scoped by a counter (and optionally sheet order).
pub fn anon_segment(counter: usize) -> String {
    format!("{ANON_PREFIX}{counter}")
}

/// Scope a sheet-local layer path with `sheet_order` so anonymous segments from
/// distinct stylesheets never collide when merged into a document-wide registry.
pub fn scope_layer_path(sheet_order: u32, path: &[String]) -> LayerPath {
    path.iter()
        .map(|seg| {
            if let Some(rest) = seg.strip_prefix(ANON_PREFIX) {
                format!("{ANON_PREFIX}{sheet_order}:{rest}")
            } else {
                seg.clone()
            }
        })
        .collect()
}

/// Parsed prelude of an `@layer` at-rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayerPrelude {
    /// `@layer { ... }` (anonymous block only).
    Anonymous,
    /// `@layer a.b { ... }` or `@layer a.b;` (single name: valid for block or statement).
    Single(LayerPath),
    /// `@layer a, b, c.d;` (multiple comma-separated names: valid for statement only).
    List(Vec<LayerPath>),
    /// Invalid syntax (ignored safely).
    Invalid,
}

/// Parse the prelude of an `@layer` rule using `cssparser`.
///
/// Never panics on malformed input; returns `LayerPrelude::Invalid` instead.
pub fn parse_layer_prelude(raw: &str) -> LayerPrelude {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return LayerPrelude::Anonymous;
    }

    let mut pi = ParserInput::new(trimmed);
    let mut parser = Parser::new(&mut pi);
    let mut names: Vec<LayerPath> = Vec::new();

    loop {
        let Some(path) = parse_single_layer_name(&mut parser) else {
            return LayerPrelude::Invalid;
        };
        names.push(path);
        if parser.is_exhausted() {
            break;
        }
        if parser.try_parse(Parser::expect_comma).is_err() {
            return LayerPrelude::Invalid;
        }
        if parser.is_exhausted() {
            return LayerPrelude::Invalid;
        }
    }

    match names.len() {
        0 => LayerPrelude::Invalid,
        1 => LayerPrelude::Single(names.into_iter().next().unwrap_or_default()),
        _ => LayerPrelude::List(names),
    }
}

fn parse_single_layer_name<'i, 't>(parser: &mut Parser<'i, 't>) -> Option<LayerPath> {
    parser.skip_whitespace();
    let first = match parser.next_including_whitespace() {
        Ok(Token::Ident(s)) => s.to_string(),
        _ => return None,
    };
    if is_reserved_layer_keyword(&first) {
        return None;
    }
    let mut path = vec![first];

    loop {
        let state = parser.state();
        match parser.next_including_whitespace() {
            Ok(Token::Delim('.')) => {
                // Per spec, no whitespace is allowed around `.` in `<layer-name>`.
                match parser.next_including_whitespace() {
                    Ok(Token::Ident(seg)) => {
                        let s = seg.to_string();
                        if is_reserved_layer_keyword(&s) {
                            return None;
                        }
                        path.push(s);
                    }
                    _ => return None,
                }
            }
            Ok(Token::WhiteSpace(_)) => {
                // Whitespace terminates this `<layer-name>`.
                break;
            }
            Ok(Token::Comma) => {
                parser.reset(&state);
                break;
            }
            Err(_) => break,
            Ok(_) => return None,
        }
    }

    Some(path)
}

#[inline]
fn is_reserved_layer_keyword(ident: &str) -> bool {
    ident.eq_ignore_ascii_case("initial")
        || ident.eq_ignore_ascii_case("inherit")
        || ident.eq_ignore_ascii_case("unset")
        || ident.eq_ignore_ascii_case("revert")
        || ident.eq_ignore_ascii_case("revert-layer")
        || ident.eq_ignore_ascii_case("default")
}

#[derive(Debug, Default, Clone)]
struct LayerNode {
    children_order: Vec<String>,
    children: FxHashMap<String, LayerNode>,
}

/// Tree of declared cascade layers that computes Cascade Level 5 post-order ranks.
#[derive(Debug, Default, Clone)]
pub struct LayerRegistry {
    root: LayerNode,
}

impl LayerRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a layer path (e.g. `["framework", "base"]`) in declaration order.
    /// Re-registering an existing layer preserves its original order.
    pub fn register(&mut self, path: &[String]) {
        if path.is_empty() {
            return;
        }
        let mut node = &mut self.root;
        for seg in path {
            if !node.children.contains_key(seg) {
                node.children_order.push(seg.clone());
                node.children.insert(seg.clone(), LayerNode::default());
            }
            if let Some(next) = node.children.get_mut(seg) {
                node = next;
            } else {
                return;
            }
        }
    }

    /// Compute post-order cascade ranks for all registered layers.
    ///
    /// - Sub-layers receive lower ranks than their parent layer's direct styles.
    /// - Earlier layers receive lower ranks than later layers.
    /// - Unlayered styles always use [`UNLAYERED_RANK`] (`u32::MAX`).
    ///
    /// For normal declarations, higher rank wins.
    /// For `!important` declarations, lower rank wins (via `u32::MAX - rank`).
    pub fn compute_ranks(&self) -> FxHashMap<LayerPath, u32> {
        let mut ranks = FxHashMap::default();
        let mut cursor = 0u32;
        let mut prefix = Vec::new();
        assign_post_order(&self.root, &mut prefix, &mut cursor, &mut ranks);
        ranks
    }
}

fn assign_post_order(
    node: &LayerNode,
    prefix: &mut Vec<String>,
    cursor: &mut u32,
    out: &mut FxHashMap<LayerPath, u32>,
) {
    for name in &node.children_order {
        if let Some(child) = node.children.get(name) {
            prefix.push(name.clone());
            assign_post_order(child, prefix, cursor, out);
            out.insert(prefix.clone(), *cursor);
            *cursor = cursor.saturating_add(1);
            prefix.pop();
        }
    }
}

/// Convert a layer rank into an ascending sort key component where bigger wins.
///
/// - Normal declarations (`important == false`): `rank` (unlayered `u32::MAX` > later > earlier).
/// - Important declarations (`important == true`): `u32::MAX - rank` (earlier > later > unlayered `0`).
#[inline]
pub const fn cascade_layer_key(rank: u32, important: bool) -> u32 {
    if important {
        u32::MAX - rank
    } else {
        rank
    }
}
