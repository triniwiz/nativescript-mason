//! Walks the element tree into draw ops: cascade, containers, shapes, images and text.

use super::geometry::{
    ellipse_commands, multiply, parse_length, parse_preserve_aspect_ratio, parse_transform, path_bounds, poly_commands, rect_commands,
    transform_bounds, translation, union_bounds, IDENTITY,
};
use super::lexical::{is_java_space, jvm_trim};
use super::model::{Affine, Bounds, SvgImage, SvgOp, SvgPaint, SvgShape};
use super::paint::parse_opacity;
use super::style::{apply_style, parse_declarations, parse_stylesheet, put_declaration, Props, Rule, StyleState};
use super::text::{text_bounds, TextShaper};
use super::xml::Tree;
use crate::css::path::{command_count, path_commands, PATH_LINE, PATH_MOVE};
use std::collections::HashSet;
use std::rc::Rc;

pub(super) const MAX_DEPTH: usize = 128;
const MAX_VISITS: usize = 100_000;
const MAX_OPS: usize = 50_000;

const DEFAULT_FONT_FAMILY: &str = "serif";

pub(super) const CONTAINER_TAGS: [&str; 4] = ["svg", "g", "a", "switch"];
pub(super) const SHAPE_TAGS: [&str; 7] = ["path", "rect", "circle", "ellipse", "line", "polyline", "polygon"];
/// Shapes that take markers.
const MARKER_TAGS: [&str; 4] = ["path", "line", "polyline", "polygon"];

/// Where an element's bounding box comes from; measured on first use.
pub(super) struct LazyBounds {
    source: BoundsSource,
    value: Option<Option<Bounds>>,
}

enum BoundsSource {
    /// An element's geometry in its own user space.
    Node(usize),
    /// The union of these paths.
    Paths(Vec<Vec<f32>>),
    Fixed(Option<Bounds>),
}

impl LazyBounds {
    pub fn node(node: usize) -> Self {
        LazyBounds { source: BoundsSource::Node(node), value: None }
    }

    pub fn paths(paths: Vec<Vec<f32>>) -> Self {
        LazyBounds { source: BoundsSource::Paths(paths), value: None }
    }

    pub fn fixed(b: Option<Bounds>) -> Self {
        LazyBounds { source: BoundsSource::Fixed(b), value: None }
    }

    /// Moves the paths out; only valid after the last bounds use.
    fn take_paths(&mut self) -> Vec<Vec<f32>> {
        match &mut self.source {
            BoundsSource::Paths(p) => std::mem::take(p),
            _ => Vec::new(),
        }
    }
}

pub(super) struct Builder<'a> {
    pub tree: &'a Tree,
    pub shaper: &'a mut dyn TextShaper,
    pub vb_w: f32,
    pub vb_h: f32,
    pub diag: f32,
    pub ops: Vec<SvgOp>,
    pub uses_current_color: bool,
    rules: Vec<Rule>,
    props: Vec<Option<Rc<Props>>>,
    /// Elements being walked, for cycle checks.
    pub on_stack: Vec<bool>,
    visits: usize,
    /// Ops already moved into nested lists (pattern tiles, masks), counted against the budget.
    nested_ops: usize,
    families: Rc<[String]>,
}

impl<'a> Builder<'a> {
    pub fn new(tree: &'a Tree, shaper: &'a mut dyn TextShaper, vb_w: f32, vb_h: f32) -> Self {
        let rules = if jvm_trim(&tree.css).is_empty() { Vec::new() } else { parse_stylesheet(&tree.css) };
        Builder {
            tree,
            shaper,
            vb_w,
            vb_h,
            diag: ((vb_w * vb_w + vb_h * vb_h) / 2.0).sqrt(),
            ops: Vec::new(),
            uses_current_color: false,
            rules,
            props: vec![None; tree.nodes.len()],
            on_stack: vec![false; tree.nodes.len()],
            visits: 0,
            nested_ops: 0,
            families: Rc::from([DEFAULT_FONT_FAMILY.to_string()]),
        }
    }

    pub fn initial_style(&self) -> StyleState {
        StyleState::initial(self.families.clone())
    }

    /// Presentation attributes < style sheet < `style` attribute, with !important on top.
    pub fn cascade(&mut self, node: usize) -> Rc<Props> {
        if let Some(p) = &self.props[node] {
            return p.clone();
        }
        let n = self.tree.node(node);
        let mut out = n.attrs.clone();
        let mut matched: Vec<&Rule> = Vec::new();
        if !self.rules.is_empty() {
            let id = n.attr("id").map(jvm_trim);
            let classes: Vec<&str> =
                n.attr("class").map(|c| c.split(is_java_space).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
            matched = self.rules.iter().filter(|r| r.selector.matches(&n.name, id, &classes)).collect();
            matched.sort_by_key(|r| (r.selector.specificity(), r.order));
        }
        let inline = n.attr("style").map(parse_declarations).unwrap_or_default();
        for important in [false, true] {
            for r in &matched {
                for d in r.declarations.iter().filter(|d| d.important == important) {
                    put_declaration(&mut out, d);
                }
            }
            for d in inline.iter().filter(|d| d.important == important) {
                put_declaration(&mut out, d);
            }
        }
        let out = Rc::new(out);
        self.props[node] = Some(out.clone());
        out
    }

    /// The inherited style at `node` in document order (for stops, clip paths, patterns, masks and markers).
    pub fn document_style(&mut self, node: usize) -> StyleState {
        let mut chain = vec![node];
        while let Some(p) = self.tree.node(*chain.last().unwrap()).parent {
            chain.push(p);
        }
        let mut s = self.initial_style();
        for &n in chain.iter().rev() {
            let props = self.cascade(n);
            s = apply_style(&s, &props);
        }
        s
    }

    pub fn compose(&self, ctm: &Affine, node: usize) -> Affine {
        match self.tree.node(node).attr("transform").and_then(parse_transform) {
            Some(t) => multiply(ctm, &t),
            None => *ctm,
        }
    }

    pub fn is_hidden(&mut self, node: usize) -> bool {
        self.cascade(node).get("display").is_some_and(|d| jvm_trim(d) == "none")
    }

    pub fn opacity_of(props: &Props) -> f32 {
        props.get("opacity").and_then(|o| parse_opacity(o)).unwrap_or(1.0)
    }

    pub fn lx(&self, node: usize, k: &str) -> Option<f32> {
        parse_length(self.tree.node(node).attr(k), self.vb_w)
    }

    pub fn ly(&self, node: usize, k: &str) -> Option<f32> {
        parse_length(self.tree.node(node).attr(k), self.vb_h)
    }

    /// The ops `body` appends, as their own list.
    pub fn capture(&mut self, body: impl FnOnce(&mut Self)) -> Vec<SvgOp> {
        let saved = std::mem::take(&mut self.ops);
        body(self);
        let out = std::mem::replace(&mut self.ops, saved);
        self.nested_ops += out.len();
        out
    }

    pub fn shape_commands(&self, node: usize) -> Vec<f32> {
        let n = self.tree.node(node);
        match n.name.as_str() {
            "path" => path_commands(n.attr("d").unwrap_or("")),
            "rect" => rect_commands(
                self.lx(node, "x").unwrap_or(0.0),
                self.ly(node, "y").unwrap_or(0.0),
                self.lx(node, "width").unwrap_or(0.0),
                self.ly(node, "height").unwrap_or(0.0),
                self.lx(node, "rx"),
                self.ly(node, "ry"),
            ),
            "circle" => {
                let r = parse_length(n.attr("r"), self.diag).unwrap_or(0.0);
                ellipse_commands(self.lx(node, "cx").unwrap_or(0.0), self.ly(node, "cy").unwrap_or(0.0), r, r)
            }
            "ellipse" => {
                let rx = self.lx(node, "rx");
                let ry = self.ly(node, "ry");
                ellipse_commands(
                    self.lx(node, "cx").unwrap_or(0.0),
                    self.ly(node, "cy").unwrap_or(0.0),
                    rx.or(ry).unwrap_or(0.0),
                    ry.or(rx).unwrap_or(0.0),
                )
            }
            "line" => vec![
                PATH_MOVE,
                self.lx(node, "x1").unwrap_or(0.0),
                self.ly(node, "y1").unwrap_or(0.0),
                PATH_LINE,
                self.lx(node, "x2").unwrap_or(0.0),
                self.ly(node, "y2").unwrap_or(0.0),
            ],
            "polyline" => poly_commands(n.attr("points").unwrap_or(""), false),
            "polygon" => poly_commands(n.attr("points").unwrap_or(""), true),
            _ => Vec::new(),
        }
    }

    // MARK: bounds

    pub fn use_target(&self, node: usize) -> Option<usize> {
        self.tree.by_id(self.tree.node(node).href()?.strip_prefix('#')?)
    }

    /// Bounds of `node`'s geometry in its own user space (inside its transform).
    fn local_bounds(&mut self, node: usize, depth: usize, seen: &mut HashSet<usize>) -> Option<Bounds> {
        if depth > MAX_DEPTH || !seen.insert(node) {
            return None;
        }
        let b = self.local_bounds_inner(node, depth, seen);
        seen.remove(&node);
        b
    }

    fn local_bounds_inner(&mut self, node: usize, depth: usize, seen: &mut HashSet<usize>) -> Option<Bounds> {
        let tree = self.tree;
        let name = tree.node(node).name.as_str();
        if SHAPE_TAGS.contains(&name) {
            return path_bounds(&self.shape_commands(node));
        }
        if CONTAINER_TAGS.contains(&name) {
            let mut b = None;
            for &c in &tree.node(node).children {
                let cb = self.child_bounds(c, depth + 1, seen);
                b = union_bounds(b, cb);
            }
            return b;
        }
        match name {
            "image" => {
                let w = self.lx(node, "width")?;
                let h = self.ly(node, "height")?;
                let x = self.lx(node, "x").unwrap_or(0.0);
                let y = self.ly(node, "y").unwrap_or(0.0);
                Some([x, y, x + w, y + h])
            }
            "text" => {
                let style = self.document_style(node);
                text_bounds(&self.layout_text(node, style))
            }
            "use" => {
                let target = self.use_target(node)?;
                let t = translation(self.lx(node, "x").unwrap_or(0.0), self.ly(node, "y").unwrap_or(0.0));
                if tree.node(target).name == "symbol" {
                    let w = self.lx(node, "width").unwrap_or(self.vb_w);
                    let h = self.ly(node, "height").unwrap_or(self.vb_h);
                    Some(transform_bounds(&t, &[0.0, 0.0, w, h]))
                } else {
                    self.child_bounds(target, depth + 1, seen).map(|b| transform_bounds(&t, &b))
                }
            }
            _ => None,
        }
    }

    /// Bounds of `node` in its parent's user space.
    fn child_bounds(&mut self, node: usize, depth: usize, seen: &mut HashSet<usize>) -> Option<Bounds> {
        if self.is_hidden(node) {
            return None;
        }
        let b = self.local_bounds(node, depth, seen)?;
        Some(transform_bounds(&self.compose(&IDENTITY, node), &b))
    }

    /// Measures `b` once.
    pub fn bounds(&mut self, b: &mut LazyBounds) -> Option<Bounds> {
        if let Some(v) = b.value {
            return v;
        }
        let v = match &b.source {
            BoundsSource::Node(n) => self.local_bounds(*n, 0, &mut HashSet::new()),
            BoundsSource::Paths(p) => p.iter().fold(None, |acc, c| union_bounds(acc, path_bounds(c))),
            BoundsSource::Fixed(f) => *f,
        };
        b.value = Some(v);
        v
    }

    // MARK: walk

    pub fn walk(&mut self, node: usize, parent: &StyleState, ctm: &Affine, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        self.visits += 1;
        if self.visits > MAX_VISITS || self.ops.len() + self.nested_ops >= MAX_OPS {
            return;
        }
        if self.is_hidden(node) || self.on_stack[node] {
            return;
        }
        self.on_stack[node] = true;
        let name = self.tree.node(node).name.as_str();
        if CONTAINER_TAGS.contains(&name) {
            self.walk_container(node, parent, ctm, depth);
        } else if SHAPE_TAGS.contains(&name) {
            self.walk_shape(node, parent, ctm, depth);
        } else {
            match name {
                "use" => self.walk_use(node, parent, ctm, depth),
                "image" => self.walk_image(node, parent, ctm, depth),
                "text" => self.walk_text(node, parent, ctm, depth),
                _ => {}
            }
        }
        self.on_stack[node] = false;
    }

    fn walk_container(&mut self, node: usize, parent: &StyleState, parent_ctm: &Affine, depth: usize) {
        let props = self.cascade(node);
        let style = apply_style(parent, &props);
        // The root's own transform is ignored (as in SVG 1.1); nested elements compose theirs.
        let ctm = if node == Tree::ROOT { *parent_ctm } else { self.compose(parent_ctm, node) };
        let opacity = Self::opacity_of(&props);
        let mut bounds = LazyBounds::node(node);
        let tree = self.tree;
        self.with_mask(&props, &ctm, &mut bounds, depth, |b, bounds| {
            b.with_clip(&props, &ctm, bounds, |b, _| {
                let group = opacity < 1.0;
                if group {
                    b.ops.push(SvgOp::BeginGroup(opacity));
                }
                for &child in &tree.node(node).children {
                    b.walk(child, &style, &ctm, depth + 1);
                }
                if group {
                    b.ops.push(SvgOp::EndGroup);
                }
            })
        });
    }

    fn walk_shape(&mut self, node: usize, parent: &StyleState, parent_ctm: &Affine, depth: usize) {
        let props = self.cascade(node);
        let style = apply_style(parent, &props);
        let ctm = self.compose(parent_ctm, node);
        let opacity = Self::opacity_of(&props);
        if !style.visible || opacity <= 0.0 {
            return;
        }
        let commands = self.shape_commands(node);
        if command_count(&commands) < 2 {
            return;
        }
        let name = self.tree.node(node).name.as_str();
        let mut bounds = LazyBounds::paths(vec![commands]);
        let fill = if name == "line" { SvgPaint::None } else { self.resolve_paint(&style.fill, &style, &mut bounds) };
        let stroke = self.resolve_paint(&style.stroke, &style, &mut bounds);
        let mut shape = SvgShape {
            commands: Vec::new(),
            transform: ctm,
            fill,
            fill_opacity: style.fill_opacity,
            even_odd: style.even_odd,
            stroke,
            stroke_opacity: style.stroke_opacity,
            stroke_width: style.stroke_width,
            line_cap: style.line_cap,
            line_join: style.line_join,
            miter_limit: style.miter_limit,
            dash_array: style.dash_array.as_ref().map(|d| d.to_vec()),
            dash_offset: style.dash_offset,
        };
        let markers = style.has_markers() && MARKER_TAGS.contains(&name);
        let painted = shape.has_fill() || shape.has_stroke();
        if !painted && !markers {
            return;
        }
        self.with_mask(&props, &ctm, &mut bounds, depth, |b, bounds| {
            b.with_clip(&props, &ctm, bounds, |b, bounds| {
                let commands = bounds.take_paths().pop().unwrap_or_default();
                let vertices = if markers { b.marker_vertices_of(node, &commands) } else { Vec::new() };
                // Fill, stroke and markers overlap, so at partial opacity they composite together.
                let group = opacity < 1.0 && ((shape.has_fill() && shape.has_stroke()) || markers);
                if group {
                    b.ops.push(SvgOp::BeginGroup(opacity));
                } else if opacity < 1.0 {
                    shape.fill_opacity *= opacity;
                    shape.stroke_opacity *= opacity;
                }
                if painted {
                    shape.commands = commands;
                    b.ops.push(SvgOp::Shape(shape));
                }
                if markers {
                    b.walk_markers(&vertices, &style, &ctm, depth);
                }
                if group {
                    b.ops.push(SvgOp::EndGroup);
                }
            })
        });
    }

    fn walk_image(&mut self, node: usize, parent: &StyleState, parent_ctm: &Affine, depth: usize) {
        let props = self.cascade(node);
        let style = apply_style(parent, &props);
        let ctm = self.compose(parent_ctm, node);
        let opacity = Self::opacity_of(&props);
        if !style.visible || opacity <= 0.0 {
            return;
        }
        let Some(href) = self.tree.node(node).href() else { return };
        // Raster data: URLs only; an SVG inside an SVG is not drawn.
        let starts_with = |p: &str| href.get(..p.len()).is_some_and(|h| h.eq_ignore_ascii_case(p));
        if !starts_with("data:") || starts_with("data:image/svg") {
            return;
        }
        let w = self.lx(node, "width");
        let h = self.ly(node, "height");
        if w.is_some_and(|w| w <= 0.0) || h.is_some_and(|h| h <= 0.0) {
            return;
        }
        let x = self.lx(node, "x").unwrap_or(0.0);
        let y = self.ly(node, "y").unwrap_or(0.0);
        let (align_x, align_y, slice) = parse_preserve_aspect_ratio(self.tree.node(node).attr("preserveAspectRatio"));
        let fixed = match (w, h) {
            (Some(w), Some(h)) => Some([x, y, x + w, y + h]),
            _ => None,
        };
        let mut bounds = LazyBounds::fixed(fixed);
        let image = SvgImage { href: href.to_string(), x, y, width: w, height: h, align_x, align_y, slice, transform: ctm, opacity };
        self.with_mask(&props, &ctm, &mut bounds, depth, |b, bounds| {
            b.with_clip(&props, &ctm, bounds, |b, _| b.ops.push(SvgOp::Image(image)));
        });
    }

    fn walk_text(&mut self, node: usize, parent: &StyleState, parent_ctm: &Affine, depth: usize) {
        let props = self.cascade(node);
        let style = apply_style(parent, &props);
        let ctm = self.compose(parent_ctm, node);
        let opacity = Self::opacity_of(&props);
        if opacity <= 0.0 {
            return;
        }
        let pieces = self.layout_text(node, style);
        if pieces.is_empty() {
            return;
        }
        let styles: Vec<Rc<StyleState>> = pieces.iter().map(|p| p.style.clone()).collect();
        let mut bounds = LazyBounds::paths(pieces.into_iter().map(|p| p.commands).collect());
        // Paint servers in bounding-box units use the whole text's box.
        let mut shapes: Vec<(usize, SvgShape)> = Vec::new();
        for (i, s) in styles.iter().enumerate() {
            if !s.visible {
                continue;
            }
            let fill = self.resolve_paint(&s.fill, s, &mut bounds);
            let stroke = self.resolve_paint(&s.stroke, s, &mut bounds);
            let shape = SvgShape {
                commands: Vec::new(),
                transform: ctm,
                fill,
                fill_opacity: s.fill_opacity,
                even_odd: false,
                stroke,
                stroke_opacity: s.stroke_opacity,
                stroke_width: s.stroke_width,
                line_cap: s.line_cap,
                line_join: s.line_join,
                miter_limit: s.miter_limit,
                dash_array: s.dash_array.as_ref().map(|d| d.to_vec()),
                dash_offset: s.dash_offset,
            };
            if shape.has_fill() || shape.has_stroke() {
                shapes.push((i, shape));
            }
        }
        if shapes.is_empty() {
            return;
        }
        self.with_mask(&props, &ctm, &mut bounds, depth, |b, bounds| {
            b.with_clip(&props, &ctm, bounds, |b, bounds| {
                let mut paths = bounds.take_paths();
                if opacity < 1.0 {
                    b.ops.push(SvgOp::BeginGroup(opacity));
                }
                for (i, mut shape) in shapes {
                    shape.commands = std::mem::take(&mut paths[i]);
                    b.ops.push(SvgOp::Shape(shape));
                }
                if opacity < 1.0 {
                    b.ops.push(SvgOp::EndGroup);
                }
            })
        });
    }
}
