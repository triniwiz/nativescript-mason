//! `<style>` sheets, the property cascade and inherited presentation state.

use super::geometry::{parse_length, parse_number_list};
use super::lexical::{is_java_space, is_jvm_space, jvm_trim, to_double, to_float};
use super::model::{SvgBaseline, SvgLineCap, SvgLineJoin, SvgTextAnchor};
use super::paint::{parse_color, parse_opacity, parse_paint, url_fragment, Paint};
use super::text::SvgFont;
use crate::css::path::Scanner;
use std::collections::HashMap;
use std::rc::Rc;

/// An element's cascaded properties: attributes, then sheet rules, then its `style` attribute.
pub(super) type Props = HashMap<String, String>;

const FONT_SIZE_KEYWORDS: [(&str, f32); 8] = [
    ("xx-small", 9.0),
    ("x-small", 10.0),
    ("small", 13.0),
    ("medium", 16.0),
    ("large", 18.0),
    ("x-large", 24.0),
    ("xx-large", 32.0),
    ("xxx-large", 48.0),
];

const FONT_STRETCH_KEYWORDS: [&str; 10] = [
    "normal",
    "small-caps",
    "ultra-condensed",
    "extra-condensed",
    "condensed",
    "semi-condensed",
    "semi-expanded",
    "expanded",
    "extra-expanded",
    "ultra-expanded",
];

/// Shorthands and the longhands they reset when set.
const SHORTHANDS: [(&str, &[&str]); 2] = [
    ("font", &["font-family", "font-size", "font-weight", "font-style", "font-variant", "font-stretch", "line-height"]),
    ("marker", &["marker-start", "marker-mid", "marker-end"]),
];

// MARK: style sheets

pub(super) struct Declaration {
    pub name: String,
    pub value: String,
    pub important: bool,
}

/// A compound selector: optional type, then ids and classes.
pub(super) struct Selector {
    ty: Option<String>,
    ids: Vec<String>,
    classes: Vec<String>,
}

impl Selector {
    pub fn specificity(&self) -> usize {
        self.ids.len() * 1_000_000 + self.classes.len() * 1_000 + usize::from(self.ty.is_some())
    }

    pub fn matches(&self, name: &str, id: Option<&str>, classes: &[&str]) -> bool {
        self.ty.as_deref().is_none_or(|t| t == name)
            && self.ids.iter().all(|i| Some(i.as_str()) == id)
            && self.classes.iter().all(|c| classes.contains(&c.as_str()))
    }
}

pub(super) struct Rule {
    pub selector: Selector,
    pub declarations: Rc<[Declaration]>,
    pub order: usize,
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '-' || c == '_' || c as u32 > 0x7F
}

/// One compound selector; `None` for anything else (combinators, attributes, pseudo-classes).
pub(super) fn parse_selector(raw: &str) -> Option<Selector> {
    let s = jvm_trim(raw);
    let first = s.chars().next()?;
    let ident_end = |from: usize| s[from..].find(|c: char| !is_ident_char(c)).map_or(s.len(), |k| from + k);
    let mut i = 0;
    let mut ty = None;
    if first == '*' {
        i = 1;
    } else if is_ident_char(first) {
        i = ident_end(0);
        ty = Some(s[..i].to_string());
    }
    let mut ids = Vec::new();
    let mut classes = Vec::new();
    while i < s.len() {
        let c = s.as_bytes()[i];
        if c != b'.' && c != b'#' {
            return None;
        }
        let start = i + 1;
        i = ident_end(start);
        if i == start {
            return None;
        }
        let name = s[start..i].to_string();
        if c == b'.' {
            classes.push(name);
        } else {
            ids.push(name);
        }
    }
    Some(Selector { ty, ids, classes })
}

/// Splits a trailing `!important` off a declaration value.
fn strip_important(value: &str) -> Option<&str> {
    let v = value.trim_end_matches(is_java_space);
    let n = v.len().checked_sub("important".len())?;
    if !v.is_char_boundary(n) || !v[n..].eq_ignore_ascii_case("important") {
        return None;
    }
    v[..n].trim_end_matches(is_java_space).strip_suffix('!')
}

/// `name: value` pairs split on `;` outside quotes and parentheses.
pub(super) fn parse_declarations(text: &str) -> Vec<Declaration> {
    let mut out = Vec::new();
    let mut take = |decl: &str| {
        let Some(colon) = decl.find(':') else { return };
        if colon == 0 {
            return;
        }
        let name = jvm_trim(&decl[..colon]).to_lowercase();
        let mut value = jvm_trim(&decl[colon + 1..]);
        let important = match strip_important(value) {
            Some(v) => {
                value = jvm_trim(v);
                true
            }
            None => false,
        };
        if !name.is_empty() && !value.is_empty() {
            out.push(Declaration { name, value: value.to_string(), important });
        }
    };
    let mut depth = 0;
    let mut quote = None;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if c == '(' {
            depth += 1;
        } else if c == ')' {
            if depth > 0 {
                depth -= 1;
            }
        } else if c == ';' && depth == 0 {
            take(&text[start..i]);
            start = i + 1;
        }
    }
    take(&text[start..]);
    out
}

/// `raw` with `/* ... */` comments replaced by a space; an unclosed comment stays.
fn strip_comments(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(open) = rest.find("/*") {
        let Some(close) = rest[open + 2..].find("*/") else { break };
        out.push_str(&rest[..open]);
        out.push(' ');
        rest = &rest[open + 2 + close + 2..];
    }
    out.push_str(rest);
    out
}

/// Rules of a `<style>` sheet; at-rules are skipped.
pub(super) fn parse_stylesheet(raw: &str) -> Vec<Rule> {
    let css = strip_comments(raw);
    let b = css.as_bytes();
    let n = css.len();
    let find = |c: char, from: usize| css[from..].find(c).map(|k| from + k);
    let mut rules = Vec::new();
    let mut order = 0;
    let mut i = 0;
    while i < n {
        match css[i..].find(|c: char| !is_jvm_space(c)) {
            Some(k) => i += k,
            None => break,
        }
        if b[i] == b'@' {
            let semi = find(';', i).unwrap_or(n);
            let brace = find('{', i).unwrap_or(n);
            if semi < brace {
                i = semi + 1;
                continue;
            }
            let mut depth = 0;
            let mut j = brace;
            while j < n {
                if b[j] == b'{' {
                    depth += 1;
                } else if b[j] == b'}' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                j += 1;
            }
            i = j + 1;
            continue;
        }
        let Some(open) = find('{', i) else { break };
        let close = find('}', open).unwrap_or(n);
        let declarations: Rc<[Declaration]> = parse_declarations(&css[open + 1..close]).into();
        for sel in css[i..open].split(',') {
            if let Some(selector) = parse_selector(sel) {
                rules.push(Rule { selector, declarations: declarations.clone(), order });
                order += 1;
            }
        }
        i = close + 1;
    }
    rules
}

/// Sets `d` in `out`; a shorthand first drops the longhands set before it.
pub(super) fn put_declaration(out: &mut Props, d: &Declaration) {
    if let Some((_, longhands)) = SHORTHANDS.iter().find(|(s, _)| *s == d.name) {
        for k in longhands.iter() {
            out.remove(*k);
        }
    }
    out.insert(d.name.clone(), d.value.clone());
}

// MARK: fonts and angles

/// The families of a `font-family` list, unquoted.
pub fn parse_font_families(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut flush = |current: &mut String| {
        let t = jvm_trim(current);
        if !t.is_empty() {
            out.push(t.to_string());
        }
        current.clear();
    };
    for c in raw.chars() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                current.push(c);
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if c == ',' {
            flush(&mut current);
        } else {
            current.push(c);
        }
    }
    flush(&mut current);
    out
}

/// A length where `em` is `font_size` and `%` is a fraction of `percent_basis`.
fn parse_font_relative_length(raw: &str, font_size: f32, percent_basis: f32) -> Option<f32> {
    let v = jvm_trim(raw).to_lowercase();
    let mut sc = Scanner::new(&v);
    let n = sc.number()? as f32;
    match jvm_trim(&v[sc.i..]) {
        "em" => Some(n * font_size),
        "ex" => Some(n * font_size / 2.0),
        "rem" => Some(n * 16.0),
        _ => parse_length(Some(&v), percent_basis),
    }
}

/// A `font-size`; `em` and `%` are relative to the parent's size.
pub fn parse_font_size(raw: &str, parent: f32) -> Option<f32> {
    let v = jvm_trim(raw).to_lowercase();
    if let Some((_, size)) = FONT_SIZE_KEYWORDS.iter().find(|(k, _)| *k == v) {
        return Some(*size);
    }
    match v.as_str() {
        "larger" => Some(parent * 1.2),
        "smaller" => Some(parent / 1.2),
        _ => parse_font_relative_length(&v, parent, parent).filter(|s| *s >= 0.0),
    }
}

/// A `font-weight` as a number; `bolder`/`lighter` step from the parent's.
pub fn parse_font_weight(raw: &str, parent: i32) -> Option<i32> {
    match jvm_trim(raw).to_lowercase().as_str() {
        "normal" => Some(400),
        "bold" => Some(700),
        "bolder" => Some(if parent < 350 {
            400
        } else if parent < 550 {
            700
        } else {
            900
        }),
        "lighter" => Some(if parent < 550 {
            100
        } else if parent < 750 {
            400
        } else {
            700
        }),
        v => to_double(v).filter(|w| (1.0..=1000.0).contains(w)).map(|w| w as i32),
    }
}

/// An angle in degrees: plain, or with `deg`, `rad`, `grad` or `turn`.
pub fn parse_angle(raw: &str) -> Option<f32> {
    let v = jvm_trim(raw);
    let mut sc = Scanner::new(v);
    let n = sc.number()?;
    match jvm_trim(&v[sc.i..]).to_lowercase().as_str() {
        "" | "deg" => Some(n as f32),
        "rad" => Some(n.to_degrees() as f32),
        "grad" => Some((n * 0.9) as f32),
        "turn" => Some((n * 360.0) as f32),
        _ => None,
    }
}

// MARK: presentation state

/// Inherited presentation state.
#[derive(Clone, Debug)]
pub(super) struct StyleState {
    pub fill: Paint,
    pub fill_opacity: f32,
    pub even_odd: bool,
    pub stroke: Paint,
    pub stroke_opacity: f32,
    pub stroke_width: f32,
    pub line_cap: SvgLineCap,
    pub line_join: SvgLineJoin,
    pub miter_limit: f32,
    pub dash_array: Option<Rc<[f32]>>,
    pub dash_offset: f32,
    /// The SVG's own `color`, which `currentColor` resolves to before the element's CSS color.
    pub color: Option<u32>,
    pub visible: bool,
    pub clip_even_odd: bool,
    pub font_families: Rc<[String]>,
    pub font_size: f32,
    pub font_weight: i32,
    pub italic: bool,
    pub text_anchor: SvgTextAnchor,
    pub baseline: SvgBaseline,
    pub letter_spacing: f32,
    pub word_spacing: f32,
    /// `xml:space="preserve"` / `white-space: pre`: keep every space.
    pub preserve_space: bool,
    /// Marker ids, `None` for none.
    pub marker_start: Option<Rc<str>>,
    pub marker_mid: Option<Rc<str>>,
    pub marker_end: Option<Rc<str>>,
}

impl StyleState {
    /// The initial state, with `families` as the default font list.
    pub fn initial(families: Rc<[String]>) -> Self {
        StyleState {
            fill: Paint::Color(0xFF000000),
            fill_opacity: 1.0,
            even_odd: false,
            stroke: Paint::None,
            stroke_opacity: 1.0,
            stroke_width: 1.0,
            line_cap: SvgLineCap::Butt,
            line_join: SvgLineJoin::Miter,
            miter_limit: 4.0,
            dash_array: None,
            dash_offset: 0.0,
            color: None,
            visible: true,
            clip_even_odd: false,
            font_families: families,
            font_size: 16.0,
            font_weight: 400,
            italic: false,
            text_anchor: SvgTextAnchor::Start,
            baseline: SvgBaseline::Alphabetic,
            letter_spacing: 0.0,
            word_spacing: 0.0,
            preserve_space: false,
            marker_start: None,
            marker_mid: None,
            marker_end: None,
        }
    }

    pub fn font(&self) -> SvgFont<'_> {
        SvgFont { families: &self.font_families, size: self.font_size, weight: self.font_weight, italic: self.italic }
    }

    pub fn has_markers(&self) -> bool {
        self.marker_start.is_some() || self.marker_mid.is_some() || self.marker_end.is_some()
    }
}

/// The `font` shorthand: [style || weight || variant || stretch] size[/line-height] family.
fn apply_font_shorthand(raw: &str, s: &mut StyleState, parent_size: f32, parent_weight: i32) {
    let mut rest = jvm_trim(raw);
    let mut italic = false;
    let mut weight = 400;
    while !rest.is_empty() {
        let end = rest.find(is_jvm_space).unwrap_or(rest.len());
        let lower = rest[..end].to_lowercase();
        let after = rest[end..].trim_start_matches(is_jvm_space);
        let w = parse_font_weight(&lower, parent_weight);
        if lower == "italic" || lower == "oblique" {
            italic = true;
        } else if FONT_STRETCH_KEYWORDS.contains(&lower.as_str()) {
            // Nothing to apply.
        } else if let Some(w) = w {
            weight = w;
        } else {
            let size_text = lower.split('/').next().unwrap_or("");
            let Some(size) = parse_font_size(size_text, parent_size) else { return };
            let families = parse_font_families(after);
            if families.is_empty() {
                return;
            }
            s.italic = italic;
            s.font_weight = weight;
            s.font_size = size;
            s.font_families = families.into();
            return;
        }
        rest = after;
    }
}

/// A marker property: `Some(None)` for `none`, `Some(id)` for a local url, `None` when invalid.
fn parse_marker_ref(raw: &str) -> Option<Option<Rc<str>>> {
    let v = jvm_trim(raw);
    if v == "none" {
        return Some(None);
    }
    url_fragment(v).map(|id| Some(Rc::from(id)))
}

/// `parent` with `props` applied.
pub(super) fn apply_style(parent: &StyleState, props: &Props) -> StyleState {
    let mut s = parent.clone();
    let prop = |name: &str| props.get(name).map(|v| jvm_trim(v)).filter(|v| !v.is_empty() && *v != "inherit");
    if let Some(v) = prop("color") {
        if !v.eq_ignore_ascii_case("currentcolor") {
            if let Some(c) = parse_color(v) {
                s.color = Some(c);
            }
        }
    }
    if let Some(p) = prop("fill").and_then(parse_paint) {
        s.fill = p;
    }
    if let Some(o) = prop("fill-opacity").and_then(parse_opacity) {
        s.fill_opacity = o;
    }
    match prop("fill-rule") {
        Some("evenodd") => s.even_odd = true,
        Some("nonzero") => s.even_odd = false,
        _ => {}
    }
    match prop("clip-rule") {
        Some("evenodd") => s.clip_even_odd = true,
        Some("nonzero") => s.clip_even_odd = false,
        _ => {}
    }
    if let Some(p) = prop("stroke").and_then(parse_paint) {
        s.stroke = p;
    }
    if let Some(o) = prop("stroke-opacity").and_then(parse_opacity) {
        s.stroke_opacity = o;
    }
    if let Some(w) = prop("stroke-width").and_then(|v| parse_length(Some(v), 16.0)).filter(|w| *w >= 0.0) {
        s.stroke_width = w;
    }
    match prop("stroke-linecap") {
        Some("butt") => s.line_cap = SvgLineCap::Butt,
        Some("round") => s.line_cap = SvgLineCap::Round,
        Some("square") => s.line_cap = SvgLineCap::Square,
        _ => {}
    }
    match prop("stroke-linejoin") {
        Some("miter" | "miter-clip" | "arcs") => s.line_join = SvgLineJoin::Miter,
        Some("round") => s.line_join = SvgLineJoin::Round,
        Some("bevel") => s.line_join = SvgLineJoin::Bevel,
        _ => {}
    }
    if let Some(m) = prop("stroke-miterlimit").and_then(to_float).filter(|m| *m >= 1.0) {
        s.miter_limit = m;
    }
    if let Some(v) = prop("stroke-dasharray") {
        if v == "none" {
            s.dash_array = None;
        } else {
            let nums: Vec<f32> = parse_number_list(v).into_iter().map(|n| n as f32).collect();
            s.dash_array = if nums.is_empty() || nums.iter().any(|n| *n < 0.0) || nums.iter().all(|n| *n == 0.0) {
                None
            } else if nums.len() % 2 == 1 {
                Some(nums.iter().chain(&nums).copied().collect())
            } else {
                Some(nums.into())
            };
        }
    }
    if let Some(o) = prop("stroke-dashoffset").and_then(|v| parse_length(Some(v), 16.0)) {
        s.dash_offset = o;
    }
    if let Some(v) = prop("visibility") {
        s.visible = v == "visible";
    }

    if let Some(v) = prop("font") {
        apply_font_shorthand(v, &mut s, parent.font_size, parent.font_weight);
    }
    if let Some(v) = prop("font-family") {
        let families = parse_font_families(v);
        if !families.is_empty() {
            s.font_families = families.into();
        }
    }
    if let Some(size) = prop("font-size").and_then(|v| parse_font_size(v, parent.font_size)) {
        s.font_size = size;
    }
    if let Some(w) = prop("font-weight").and_then(|v| parse_font_weight(v, parent.font_weight)) {
        s.font_weight = w;
    }
    match prop("font-style") {
        Some("italic" | "oblique") => s.italic = true,
        Some("normal") => s.italic = false,
        _ => {}
    }
    match prop("text-anchor") {
        Some("start") => s.text_anchor = SvgTextAnchor::Start,
        Some("middle") => s.text_anchor = SvgTextAnchor::Middle,
        Some("end") => s.text_anchor = SvgTextAnchor::End,
        _ => {}
    }
    s.baseline = match prop("dominant-baseline") {
        Some("auto" | "alphabetic" | "use-script" | "no-change" | "reset-size") => SvgBaseline::Alphabetic,
        Some("middle") => SvgBaseline::Middle,
        Some("central") => SvgBaseline::Central,
        Some("hanging") => SvgBaseline::Hanging,
        Some("text-top" | "text-before-edge") => SvgBaseline::TextTop,
        Some("text-bottom" | "text-after-edge" | "ideographic") => SvgBaseline::TextBottom,
        Some("mathematical") => SvgBaseline::Mathematical,
        _ => s.baseline,
    };
    if let Some(v) = prop("letter-spacing") {
        if v == "normal" {
            s.letter_spacing = 0.0;
        } else if let Some(l) = parse_font_relative_length(v, s.font_size, s.font_size) {
            s.letter_spacing = l;
        }
    }
    if let Some(v) = prop("word-spacing") {
        if v == "normal" {
            s.word_spacing = 0.0;
        } else if let Some(l) = parse_font_relative_length(v, s.font_size, s.font_size) {
            s.word_spacing = l;
        }
    }
    match prop("xml:space") {
        Some("preserve") => s.preserve_space = true,
        Some("default") => s.preserve_space = false,
        _ => {}
    }
    match prop("white-space") {
        Some("pre" | "pre-wrap" | "break-spaces") => s.preserve_space = true,
        Some("normal" | "nowrap" | "pre-line") => s.preserve_space = false,
        _ => {}
    }
    if let Some(m) = prop("marker").and_then(parse_marker_ref) {
        s.marker_start = m.clone();
        s.marker_mid = m.clone();
        s.marker_end = m;
    }
    if let Some(m) = prop("marker-start").and_then(parse_marker_ref) {
        s.marker_start = m;
    }
    if let Some(m) = prop("marker-mid").and_then(parse_marker_ref) {
        s.marker_mid = m;
    }
    if let Some(m) = prop("marker-end").and_then(parse_marker_ref) {
        s.marker_end = m;
    }
    s
}
