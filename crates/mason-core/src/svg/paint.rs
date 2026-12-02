//! Paint values, gradients and patterns.

use super::builder::{Builder, LazyBounds};
use super::geometry::{
    java_max, multiply, parse_length, parse_number_list, parse_preserve_aspect_ratio, parse_transform, translation, IDENTITY,
};
use super::lexical::{jvm_trim, to_float};
use super::model::{view_box_transform, SvgGradient, SvgGradientStop, SvgPaint, SvgPattern, SvgSpread};
use super::style::StyleState;
use super::xml::TEXT_NODE;
use crate::css::color::{parse_color_str, CssColor};
use std::rc::Rc;

const GRADIENT_TAGS: [&str; 2] = ["linearGradient", "radialGradient"];

/// Longest `href` chain followed for gradients and patterns.
const MAX_HREF_CHAIN: usize = 16;

const BLACK: u32 = 0xFF000000;

/// A `fill`/`stroke` value as written; references resolve per shape.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Paint {
    None,
    CurrentColor,
    Color(u32),
    /// `url(#id)` with its fallback paint.
    Ref(Rc<str>, Option<Rc<Paint>>),
}

/// `fill`/`stroke` value; `None` when it is not a valid paint (the property is then ignored).
pub(super) fn parse_paint(raw: &str) -> Option<Paint> {
    let v = jvm_trim(raw);
    if v.is_empty() {
        return None;
    }
    let lower = v.to_lowercase();
    match lower.as_str() {
        "none" => Some(Paint::None),
        "currentcolor" => Some(Paint::CurrentColor),
        "transparent" => Some(Paint::Color(0)),
        _ if lower.starts_with("url(") => {
            let Some(close) = v.find(')') else { return Some(Paint::None) };
            let rest = jvm_trim(&v[close + 1..]);
            let fallback = if rest.is_empty() { None } else { parse_paint(rest).map(Rc::new) };
            Some(Paint::Ref(Rc::from(url_fragment(&v[..=close]).unwrap_or("")), fallback))
        }
        _ => parse_color(v).map(Paint::Color),
    }
}

/// The id in a local `url(#id)` (quotes allowed), else `None`.
pub(super) fn url_fragment(value: &str) -> Option<&str> {
    let v = jvm_trim(value);
    if !v.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("url(")) {
        return None;
    }
    let close = v.find(')')?;
    let inner = jvm_trim(jvm_trim(&v[4..close]).trim_matches(['"', '\'']));
    inner.strip_prefix('#').filter(|id| !id.is_empty())
}

/// A CSS color as ARGB; `currentColor` and invalid values are `None`.
pub(super) fn parse_color(value: &str) -> Option<u32> {
    match parse_color_str(value.trim_end_matches(';').trim())? {
        CssColor::Argb(argb) => Some(argb),
        CssColor::CurrentColor => None,
    }
}

/// An opacity, plain or a percentage, clamped to 0..1.
pub(super) fn parse_opacity(raw: &str) -> Option<f32> {
    let v = jvm_trim(raw);
    let n = match v.strip_suffix('%') {
        Some(p) => to_float(jvm_trim(p))? / 100.0,
        None => to_float(v)?,
    };
    Some(n.clamp(0.0, 1.0))
}

impl Builder<'_> {
    /// `node` and the elements its `href` chain reaches while they are one of `tags`.
    fn href_chain(&self, node: usize, tags: &[&str]) -> Vec<usize> {
        let tree = self.tree;
        let mut chain = Vec::new();
        let mut g = Some(node);
        while let Some(n) = g {
            if !tags.contains(&tree.node(n).name.as_str()) || chain.len() >= MAX_HREF_CHAIN || chain.contains(&n) {
                break;
            }
            chain.push(n);
            g = tree.node(n).href().and_then(|h| h.strip_prefix('#')).and_then(|id| tree.by_id(id));
        }
        chain
    }

    pub(super) fn resolve_paint(&mut self, p: &Paint, style: &StyleState, bounds: &mut LazyBounds) -> SvgPaint {
        match p {
            Paint::None => SvgPaint::None,
            Paint::Color(c) => SvgPaint::Color(*c),
            Paint::CurrentColor => match style.color {
                Some(c) => SvgPaint::Color(c),
                None => {
                    self.uses_current_color = true;
                    SvgPaint::CurrentColor
                }
            },
            Paint::Ref(id, fallback) => {
                let tree = self.tree;
                let node = tree.by_id(id);
                let name = node.map(|n| tree.node(n).name.as_str());
                if let (Some(n), Some(name)) = (node, name) {
                    if GRADIENT_TAGS.contains(&name) {
                        return self.gradient_paint(n, bounds);
                    }
                }
                let pattern = match (node, name) {
                    (Some(n), Some("pattern")) => self.pattern_paint(n, bounds),
                    _ => None,
                };
                pattern.or_else(|| fallback.as_ref().map(|f| self.resolve_paint(f, style, bounds))).unwrap_or(SvgPaint::None)
            }
        }
    }

    fn gradient_paint(&mut self, node: usize, bounds: &mut LazyBounds) -> SvgPaint {
        let tree = self.tree;
        let chain = self.href_chain(node, &GRADIENT_TAGS);
        let node_name = tree.node(node).name.as_str();
        let attr = |k: &str, same_type: bool| -> Option<&str> {
            chain.iter().find_map(|&c| {
                let n = tree.node(c);
                if same_type && n.name != node_name {
                    return None;
                }
                n.attr(k).map(jvm_trim).filter(|v| !v.is_empty())
            })
        };

        let stop_nodes: Vec<usize> = chain
            .iter()
            .find(|&&c| tree.node(c).children.iter().any(|&s| tree.node(s).name == "stop"))
            .map(|&c| tree.node(c).children.iter().copied().filter(|&s| tree.node(s).name == "stop").collect())
            .unwrap_or_default();
        let mut stops = Vec::with_capacity(stop_nodes.len());
        let mut last = 0f32;
        for stop in stop_nodes {
            let props = self.cascade(stop);
            let offset = tree
                .node(stop)
                .attr("offset")
                .map(jvm_trim)
                .and_then(|o| match o.strip_suffix('%') {
                    Some(p) => to_float(jvm_trim(p)).map(|v| v / 100.0),
                    None => to_float(o),
                })
                .unwrap_or(0.0);
            last = java_max(last, offset.clamp(0.0, 1.0));
            let opacity = props.get("stop-opacity").and_then(|o| parse_opacity(o)).unwrap_or(1.0);
            let raw = props.get("stop-color").map(|c| jvm_trim(c)).filter(|c| !c.is_empty() && *c != "inherit").unwrap_or("black");
            let mut argb = BLACK;
            let mut current = false;
            if raw.eq_ignore_ascii_case("currentcolor") {
                match self.document_style(stop).color {
                    Some(c) => argb = c,
                    None => {
                        current = true;
                        self.uses_current_color = true;
                    }
                }
            } else {
                argb = parse_color(raw).unwrap_or(BLACK);
            }
            let alpha = ((((argb >> 24) & 0xFF) as f32 * opacity) as i32).clamp(0, 255) as u32;
            stops.push(SvgGradientStop { offset: last, argb: (alpha << 24) | (argb & 0xFFFFFF), current_color: current });
        }
        if stops.is_empty() {
            return SvgPaint::None;
        }

        let obb = attr("gradientUnits", false) != Some("userSpaceOnUse");
        let spread = match attr("spreadMethod", false) {
            Some("reflect") => SvgSpread::Reflect,
            Some("repeat") => SvgSpread::Repeat,
            _ => SvgSpread::Pad,
        };
        let mut transform = attr("gradientTransform", false).and_then(parse_transform).unwrap_or(IDENTITY);
        if obb {
            let Some(b) = self.bounds(bounds) else { return SvgPaint::None };
            let (w, h) = (b[2] - b[0], b[3] - b[1]);
            if w <= 0.0 || h <= 0.0 {
                return SvgPaint::None;
            }
            transform = multiply(&[w, 0.0, 0.0, h, b[0], b[1]], &transform);
        }
        let len = |k: &str, def: &str, basis: f32| -> f32 {
            let b = if obb { 1.0 } else { basis };
            parse_length(Some(attr(k, true).unwrap_or(def)), b).or_else(|| parse_length(Some(def), b)).unwrap_or(0.0)
        };
        let solid = |stops: &[SvgGradientStop]| -> SvgPaint {
            let s = *stops.last().unwrap();
            if !s.current_color {
                return SvgPaint::Color(s.argb);
            }
            SvgPaint::Gradient(Box::new(SvgGradient {
                radial: false,
                x1: 0.0,
                y1: 0.0,
                x2: 1.0,
                y2: 0.0,
                cx: 0.0,
                cy: 0.0,
                r: 0.0,
                fx: 0.0,
                fy: 0.0,
                stops: vec![SvgGradientStop { offset: 0.0, ..s }, SvgGradientStop { offset: 1.0, ..s }],
                spread: SvgSpread::Pad,
                transform,
            }))
        };
        if stops.len() == 1 {
            return solid(&stops);
        }

        let (vb_w, vb_h, diag) = (self.vb_w, self.vb_h, self.diag);
        let mut g = SvgGradient {
            radial: false,
            x1: 0.0,
            y1: 0.0,
            x2: 0.0,
            y2: 0.0,
            cx: 0.0,
            cy: 0.0,
            r: 0.0,
            fx: 0.0,
            fy: 0.0,
            stops: Vec::new(),
            spread,
            transform,
        };
        if node_name == "linearGradient" {
            g.x1 = len("x1", "0%", vb_w);
            g.y1 = len("y1", "0%", vb_h);
            g.x2 = len("x2", "100%", vb_w);
            g.y2 = len("y2", "0%", vb_h);
            if g.x1 == g.x2 && g.y1 == g.y2 {
                return solid(&stops);
            }
        } else {
            g.radial = true;
            g.cx = len("cx", "50%", vb_w);
            g.cy = len("cy", "50%", vb_h);
            g.r = len("r", "50%", diag);
            if g.r < 0.0 {
                return SvgPaint::None;
            }
            if g.r == 0.0 {
                return solid(&stops);
            }
            g.fx = attr("fx", true).and_then(|v| parse_length(Some(v), if obb { 1.0 } else { vb_w })).unwrap_or(g.cx);
            g.fy = attr("fy", true).and_then(|v| parse_length(Some(v), if obb { 1.0 } else { vb_h })).unwrap_or(g.cy);
            // A focal point outside the end circle moves onto it, as in SVG 1.1.
            let d = ((g.fx - g.cx) as f64).hypot((g.fy - g.cy) as f64) as f32;
            if d > g.r * 0.999 {
                let k = g.r * 0.999 / d;
                g.fx = g.cx + (g.fx - g.cx) * k;
                g.fy = g.cy + (g.fy - g.cy) * k;
            }
        }
        g.stops = stops;
        SvgPaint::Gradient(Box::new(g))
    }

    /// `<pattern>` with its `href` chain: attributes from the first pattern that sets them, children
    /// from the first that has any. `None` when it can't paint, which takes the paint's fallback.
    fn pattern_paint(&mut self, node: usize, bounds: &mut LazyBounds) -> Option<SvgPaint> {
        let tree = self.tree;
        let chain = self.href_chain(node, &["pattern"]);
        let attr = |k: &str| chain.iter().find_map(|&c| tree.node(c).attr(k).map(jvm_trim).filter(|v| !v.is_empty()));
        let content = *chain.iter().find(|&&c| tree.node(c).children.iter().any(|&ch| tree.node(ch).name != TEXT_NODE))?;
        if self.on_stack[content] {
            return None;
        }

        let mut view_box = None;
        if let Some(v) = attr("viewBox") {
            let nums = parse_number_list(v);
            if nums.len() == 4 {
                // A zero-sized viewBox disables the pattern.
                if nums[2] <= 0.0 || nums[3] <= 0.0 {
                    return None;
                }
                view_box = Some([nums[0] as f32, nums[1] as f32, nums[2] as f32, nums[3] as f32]);
            }
        }
        let obb_units = attr("patternUnits") != Some("userSpaceOnUse");
        // A viewBox overrides patternContentUnits.
        let obb_content = view_box.is_none() && attr("patternContentUnits") == Some("objectBoundingBox");
        let mut bx = [0f32; 4];
        if obb_units || obb_content {
            let b = self.bounds(bounds)?;
            if b[2] - b[0] <= 0.0 || b[3] - b[1] <= 0.0 {
                return None;
            }
            bx = b;
        }
        let len = |k: &str, basis: f32| parse_length(attr(k), if obb_units { 1.0 } else { basis }).unwrap_or(0.0);
        let mut x = len("x", self.vb_w);
        let mut y = len("y", self.vb_h);
        let mut w = len("width", self.vb_w);
        let mut h = len("height", self.vb_h);
        if obb_units {
            let (bw, bh) = (bx[2] - bx[0], bx[3] - bx[1]);
            x = bx[0] + x * bw;
            y = bx[1] + y * bh;
            w *= bw;
            h *= bh;
        }
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        let tile = if let Some(vb) = view_box {
            let (ax, ay, slice) = parse_preserve_aspect_ratio(attr("preserveAspectRatio"));
            view_box_transform(&vb, ax, ay, slice, w, h)
        } else if obb_content {
            [bx[2] - bx[0], 0.0, 0.0, bx[3] - bx[1], 0.0, 0.0]
        } else {
            IDENTITY
        };
        let transform = multiply(&attr("patternTransform").and_then(parse_transform).unwrap_or(IDENTITY), &translation(x, y));
        // Contents inherit from the pattern, not from the shape that uses it.
        let style = self.document_style(content);
        self.on_stack[content] = true;
        let ops = self.capture(|b| {
            for &child in &tree.node(content).children {
                b.walk(child, &style, &tile, 1);
            }
        });
        self.on_stack[content] = false;
        if ops.is_empty() {
            return None;
        }
        Some(SvgPaint::Pattern(Box::new(SvgPattern { width: w, height: h, transform, ops })))
    }
}
