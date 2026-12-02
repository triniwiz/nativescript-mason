//! `<use>`, `<symbol>`, `<clipPath>`, `<mask>` and `<marker>`.

use super::builder::{Builder, LazyBounds, MAX_DEPTH, SHAPE_TAGS};
use super::geometry::{
    box_transform, marker_vertices, multiply, parse_length, parse_number_list, parse_preserve_aspect_ratio, rect_commands, translation,
    MarkerVertex, IDENTITY,
};
use super::lexical::jvm_trim;
use super::model::{view_box_transform, Affine, SvgClip, SvgClipPath, SvgMask, SvgOp};
use super::paint::url_fragment;
use super::style::{apply_style, parse_angle, Props, StyleState};
use crate::css::path::{command_count, path_commands_with_vertex_ends};

/// A resolved `clip-path` or `mask` reference.
enum Resolved<T> {
    /// No (usable) reference: draw normally.
    None,
    /// Nothing shows: skip the element.
    Empty,
    Some(T),
}

/// A clip to the rect (x, y, w, h) at `transform`.
fn rect_clip(x: f32, y: f32, w: f32, h: f32, transform: Affine) -> SvgClip {
    SvgClip { paths: vec![SvgClipPath { commands: rect_commands(x, y, w, h, None, None), transform, even_odd: false }] }
}

impl Builder<'_> {
    // MARK: clipping

    /// The clip for `props`' `clip-path` at `ctm`.
    fn resolve_clip(&mut self, props: &Props, ctm: &Affine, bounds: &mut LazyBounds) -> Resolved<SvgClip> {
        let tree = self.tree;
        let Some(clip_node) =
            props.get("clip-path").and_then(|v| url_fragment(v)).and_then(|id| tree.by_id(id)).filter(|n| tree.node(*n).name == "clipPath")
        else {
            return Resolved::None;
        };
        let mut base = *ctm;
        if tree.node(clip_node).attr("clipPathUnits").map(jvm_trim) == Some("objectBoundingBox") {
            let Some(b) = self.bounds(bounds) else { return Resolved::Empty };
            let (w, h) = (b[2] - b[0], b[3] - b[1]);
            if w <= 0.0 || h <= 0.0 {
                return Resolved::Empty;
            }
            base = multiply(&base, &[w, 0.0, 0.0, h, b[0], b[1]]);
        }
        base = self.compose(&base, clip_node);
        let style = self.document_style(clip_node);
        let mut paths = Vec::new();
        for &child in &tree.node(clip_node).children {
            self.collect_clip(child, &style, &base, &mut paths, true);
        }
        if paths.is_empty() {
            Resolved::Empty
        } else {
            Resolved::Some(SvgClip { paths })
        }
    }

    fn collect_clip(&mut self, node: usize, parent: &StyleState, base: &Affine, out: &mut Vec<SvgClipPath>, allow_use: bool) {
        if self.is_hidden(node) {
            return;
        }
        let tree = self.tree;
        let props = self.cascade(node);
        let style = apply_style(parent, &props);
        let m = self.compose(base, node);
        let name = tree.node(node).name.as_str();
        if name == "text" {
            for piece in self.layout_text(node, style) {
                if piece.style.visible && command_count(&piece.commands) >= 2 {
                    out.push(SvgClipPath { commands: piece.commands, transform: m, even_odd: false });
                }
            }
            return;
        }
        if !style.visible {
            return;
        }
        if SHAPE_TAGS.contains(&name) {
            let commands = self.shape_commands(node);
            if command_count(&commands) >= 2 {
                out.push(SvgClipPath { commands, transform: m, even_odd: style.clip_even_odd });
            }
        } else if name == "use" && allow_use {
            let Some(target) = self.use_target(node) else { return };
            let target_name = tree.node(target).name.as_str();
            if !SHAPE_TAGS.contains(&target_name) && target_name != "text" {
                return;
            }
            let t = multiply(&m, &translation(self.lx(node, "x").unwrap_or(0.0), self.ly(node, "y").unwrap_or(0.0)));
            self.collect_clip(target, &style, &t, out, false);
        }
    }

    /// Runs `body` inside `props`' clip; skips it when the clip shows nothing.
    pub(super) fn with_clip(
        &mut self,
        props: &Props,
        ctm: &Affine,
        bounds: &mut LazyBounds,
        body: impl FnOnce(&mut Self, &mut LazyBounds),
    ) {
        match self.resolve_clip(props, ctm, bounds) {
            Resolved::Empty => {}
            Resolved::None => body(self, bounds),
            Resolved::Some(clip) => {
                self.ops.push(SvgOp::BeginClip(clip));
                let start = self.ops.len();
                body(self, bounds);
                if self.ops.len() == start {
                    self.ops.pop();
                } else {
                    self.ops.push(SvgOp::EndClip);
                }
            }
        }
    }

    // MARK: masking

    /// The mask for `props`' `mask`.
    fn resolve_mask(&mut self, props: &Props, ctm: &Affine, bounds: &mut LazyBounds, depth: usize) -> Resolved<SvgMask> {
        let tree = self.tree;
        let Some(mask_node) =
            props.get("mask").and_then(|v| url_fragment(v)).and_then(|id| tree.by_id(id)).filter(|n| tree.node(*n).name == "mask")
        else {
            return Resolved::None;
        };
        // A mask used inside its own content is an error: nothing renders.
        if self.on_stack[mask_node] {
            return Resolved::Empty;
        }
        let n = tree.node(mask_node);
        let len = |k: &str, def: &str, basis: f32| parse_length(Some(n.attr(k).unwrap_or(def)), basis).unwrap_or(0.0);
        let mut region_t = *ctm;
        let (x, y, w, h);
        if n.attr("maskUnits").map(jvm_trim) == Some("userSpaceOnUse") {
            x = len("x", "-10%", self.vb_w);
            y = len("y", "-10%", self.vb_h);
            w = len("width", "120%", self.vb_w);
            h = len("height", "120%", self.vb_h);
        } else {
            let Some(b) = self.bounds(bounds) else { return Resolved::Empty };
            if b[2] - b[0] <= 0.0 || b[3] - b[1] <= 0.0 {
                return Resolved::Empty;
            }
            region_t = multiply(ctm, &box_transform(&b));
            x = len("x", "-10%", 1.0);
            y = len("y", "-10%", 1.0);
            w = len("width", "120%", 1.0);
            h = len("height", "120%", 1.0);
        }
        if w <= 0.0 || h <= 0.0 {
            return Resolved::Empty;
        }
        let mut content_t = *ctm;
        if n.attr("maskContentUnits").map(jvm_trim) == Some("objectBoundingBox") {
            let Some(b) = self.bounds(bounds) else { return Resolved::Empty };
            if b[2] - b[0] <= 0.0 || b[3] - b[1] <= 0.0 {
                return Resolved::Empty;
            }
            content_t = multiply(ctm, &box_transform(&b));
        }
        // Contents inherit from the mask, not from the element it masks.
        let style = self.document_style(mask_node);
        self.on_stack[mask_node] = true;
        let ops = self.capture(|b| {
            for &child in &n.children {
                b.walk(child, &style, &content_t, depth + 1);
            }
        });
        self.on_stack[mask_node] = false;
        if ops.is_empty() {
            return Resolved::Empty;
        }
        let alpha = self.cascade(mask_node).get("mask-type").is_some_and(|t| jvm_trim(t) == "alpha");
        Resolved::Some(SvgMask { ops, region: rect_clip(x, y, w, h, region_t), luminance: !alpha })
    }

    /// Runs `body` through `props`' mask; skips it when the mask shows nothing.
    pub(super) fn with_mask(
        &mut self,
        props: &Props,
        ctm: &Affine,
        bounds: &mut LazyBounds,
        depth: usize,
        body: impl FnOnce(&mut Self, &mut LazyBounds),
    ) {
        match self.resolve_mask(props, ctm, bounds, depth) {
            Resolved::Empty => {}
            Resolved::None => body(self, bounds),
            Resolved::Some(mask) => {
                let content = self.capture(|b| body(b, bounds));
                if !content.is_empty() {
                    self.ops.push(SvgOp::Masked { mask, content });
                }
            }
        }
    }

    // MARK: use and symbol

    pub(super) fn walk_use(&mut self, node: usize, parent: &StyleState, parent_ctm: &Affine, depth: usize) {
        let Some(target) = self.use_target(node) else { return };
        let props = self.cascade(node);
        let style = apply_style(parent, &props);
        // x/y translate the referenced content; the use's own clip is in its user space.
        let own = self.compose(parent_ctm, node);
        let ctm = multiply(&own, &translation(self.lx(node, "x").unwrap_or(0.0), self.ly(node, "y").unwrap_or(0.0)));
        let opacity = Self::opacity_of(&props);
        let mut bounds = LazyBounds::node(node);
        let symbol = self.tree.node(target).name == "symbol";
        self.with_mask(&props, &own, &mut bounds, depth, |b, bounds| {
            b.with_clip(&props, &own, bounds, |b, _| {
                let group = opacity < 1.0;
                if group {
                    b.ops.push(SvgOp::BeginGroup(opacity));
                }
                if symbol {
                    b.walk_symbol(target, node, &style, &ctm, depth + 1);
                } else {
                    b.walk(target, &style, &ctm, depth + 1);
                }
                if group {
                    b.ops.push(SvgOp::EndGroup);
                }
            })
        });
    }

    fn walk_symbol(&mut self, symbol: usize, use_node: usize, parent: &StyleState, ctm: &Affine, depth: usize) {
        if depth > MAX_DEPTH || self.is_hidden(symbol) || self.on_stack[symbol] {
            return;
        }
        self.on_stack[symbol] = true;
        self.walk_symbol_inner(symbol, use_node, parent, ctm, depth);
        self.on_stack[symbol] = false;
    }

    fn walk_symbol_inner(&mut self, symbol: usize, use_node: usize, parent: &StyleState, ctm: &Affine, depth: usize) {
        let w = self.lx(use_node, "width").unwrap_or(self.vb_w);
        let h = self.ly(use_node, "height").unwrap_or(self.vb_h);
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let tree = self.tree;
        let n = tree.node(symbol);
        let props = self.cascade(symbol);
        let style = apply_style(parent, &props);
        let vb = n.attr("viewBox").map(parse_number_list).filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0);
        let (ax, ay, slice) = parse_preserve_aspect_ratio(n.attr("preserveAspectRatio"));
        let inner = match vb {
            Some(v) => multiply(ctm, &view_box_transform(&[v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32], ax, ay, slice, w, h)),
            None => *ctm,
        };
        let overflow = props.get("overflow").map(|o| jvm_trim(o));
        let clip = !matches!(overflow, Some("visible" | "auto"));
        let opacity = Self::opacity_of(&props);
        if clip {
            self.ops.push(SvgOp::BeginClip(rect_clip(0.0, 0.0, w, h, *ctm)));
        }
        if opacity < 1.0 {
            self.ops.push(SvgOp::BeginGroup(opacity));
        }
        for &child in &n.children {
            self.walk(child, &style, &inner, depth + 1);
        }
        if opacity < 1.0 {
            self.ops.push(SvgOp::EndGroup);
        }
        if clip {
            self.ops.push(SvgOp::EndClip);
        }
    }

    // MARK: markers

    /// The vertices markers sit on; a `<path>` is re-read so arc pieces don't count as vertices.
    pub(super) fn marker_vertices_of(&self, node: usize, commands: &[f32]) -> Vec<MarkerVertex> {
        let n = self.tree.node(node);
        if n.name == "path" {
            let mut ends = Vec::new();
            let cmds = path_commands_with_vertex_ends(n.attr("d").unwrap_or(""), &mut ends);
            return marker_vertices(&cmds, Some(&ends));
        }
        marker_vertices(commands, None)
    }

    /// The markers on a path, line, polyline or polygon, after the shape itself.
    pub(super) fn walk_markers(&mut self, vertices: &[MarkerVertex], style: &StyleState, ctm: &Affine, depth: usize) {
        let Some(last) = vertices.len().checked_sub(1) else { return };
        for (i, v) in vertices.iter().enumerate() {
            if i == 0 {
                if let Some(id) = &style.marker_start {
                    self.draw_marker(id, v, true, style.stroke_width, ctm, depth);
                }
            }
            if i >= 1 && i < last {
                if let Some(id) = &style.marker_mid {
                    self.draw_marker(id, v, false, style.stroke_width, ctm, depth);
                }
            }
            if i == last {
                if let Some(id) = &style.marker_end {
                    self.draw_marker(id, v, false, style.stroke_width, ctm, depth);
                }
            }
        }
    }

    fn draw_marker(&mut self, id: &str, v: &MarkerVertex, start: bool, stroke_width: f32, ctm: &Affine, depth: usize) {
        let tree = self.tree;
        let Some(marker) = tree.by_id(id).filter(|n| tree.node(*n).name == "marker") else { return };
        if depth > MAX_DEPTH || self.on_stack[marker] {
            return;
        }
        let n = tree.node(marker);
        let mw = parse_length(Some(n.attr("markerWidth").unwrap_or("3")), self.vb_w).unwrap_or(0.0);
        let mh = parse_length(Some(n.attr("markerHeight").unwrap_or("3")), self.vb_h).unwrap_or(0.0);
        if mw <= 0.0 || mh <= 0.0 {
            return;
        }
        let mut vb_t = IDENTITY;
        let mut vb = [0.0, 0.0, mw, mh];
        if let Some(raw) = n.attr("viewBox") {
            let nums = parse_number_list(raw);
            if nums.len() == 4 {
                if nums[2] <= 0.0 || nums[3] <= 0.0 {
                    return;
                }
                vb = [nums[0] as f32, nums[1] as f32, nums[2] as f32, nums[3] as f32];
                let (ax, ay, slice) = parse_preserve_aspect_ratio(n.attr("preserveAspectRatio"));
                vb_t = view_box_transform(&vb, ax, ay, slice, mw, mh);
            }
        }
        // refX/refY: viewBox units, or the SVG 2 keywords.
        let reference = |raw: Option<&str>, lo: f32, size: f32, low: &str, high: &str| -> f32 {
            let Some(r) = raw.map(jvm_trim) else { return 0.0 };
            if r == low {
                lo
            } else if r == "center" {
                lo + size / 2.0
            } else if r == high {
                lo + size
            } else {
                parse_length(Some(r), size).unwrap_or(0.0)
            }
        };
        let rx = reference(n.attr("refX"), vb[0], vb[2], "left", "right");
        let ry = reference(n.attr("refY"), vb[1], vb[3], "top", "bottom");
        let ref_x = vb_t[0] * rx + vb_t[2] * ry + vb_t[4];
        let ref_y = vb_t[1] * rx + vb_t[3] * ry + vb_t[5];
        let scale = if n.attr("markerUnits").map(jvm_trim) == Some("userSpaceOnUse") { 1.0 } else { stroke_width };
        if scale <= 0.0 {
            return;
        }
        let angle = match n.attr("orient").map(jvm_trim) {
            None => 0.0,
            Some("auto") => v.auto_angle(),
            Some("auto-start-reverse") => v.auto_angle() + if start { 180.0 } else { 0.0 },
            Some(o) => parse_angle(o).unwrap_or(0.0),
        };
        let rad = (angle as f64).to_radians();
        let c = (rad.cos() * scale as f64) as f32;
        let sn = (rad.sin() * scale as f64) as f32;
        let viewport = multiply(&multiply(ctm, &[c, sn, -sn, c, v.x, v.y]), &translation(-ref_x, -ref_y));
        let props = self.cascade(marker);
        let style = self.document_style(marker);
        let overflow = props.get("overflow").map(|o| jvm_trim(o));
        let clip = (!matches!(overflow, Some("visible" | "auto"))).then(|| rect_clip(0.0, 0.0, mw, mh, viewport));
        self.on_stack[marker] = true;
        let clipped = clip.is_some();
        if let Some(clip) = clip {
            self.ops.push(SvgOp::BeginClip(clip));
        }
        let first = self.ops.len();
        let content = multiply(&viewport, &vb_t);
        for &child in &n.children {
            self.walk(child, &style, &content, depth + 1);
        }
        if clipped {
            if self.ops.len() == first {
                self.ops.pop();
            } else {
                self.ops.push(SvgOp::EndClip);
            }
        }
        self.on_stack[marker] = false;
    }
}
