//! `<text>` layout over a platform [`TextShaper`].

use super::builder::{Builder, MAX_DEPTH};
use super::geometry::{parse_length_list, path_bounds, translate_commands, union_bounds};
use super::model::{Bounds, SvgBaseline, SvgTextAnchor};
use super::style::{apply_style, StyleState};
use super::xml::TEXT_NODE;
use std::rc::Rc;

/// The font a run of SVG text asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvgFont<'a> {
    pub families: &'a [String],
    pub size: f32,
    pub weight: i32,
    pub italic: bool,
}

/// One shaped run: outlines (flat path commands) with the pen at (0, 0) on the alphabetic baseline, y down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SvgTextRun {
    pub commands: Vec<f32>,
    pub advance: f32,
    pub ascent: f32,
    /// Positive, below the baseline.
    pub descent: f32,
    pub x_height: f32,
}

/// Turns text into glyph outlines and metrics; supplied by the platform.
pub trait TextShaper {
    fn shape(&mut self, text: &str, font: &SvgFont<'_>, letter_spacing: f32, word_spacing: f32) -> SvgTextRun;
}

/// A [`TextShaper`] that shapes each distinct (text, font, spacing) once per document.
pub(super) struct CachedShaper<'a> {
    inner: &'a mut dyn TextShaper,
    runs: std::collections::HashMap<(String, Vec<String>, u32, i32, bool, u32, u32), SvgTextRun>,
}

impl<'a> CachedShaper<'a> {
    pub fn new(inner: &'a mut dyn TextShaper) -> Self {
        Self { inner, runs: std::collections::HashMap::new() }
    }
}

impl TextShaper for CachedShaper<'_> {
    fn shape(&mut self, text: &str, font: &SvgFont<'_>, letter_spacing: f32, word_spacing: f32) -> SvgTextRun {
        let key = (
            text.to_owned(),
            font.families.to_vec(),
            font.size.to_bits(),
            font.weight,
            font.italic,
            letter_spacing.to_bits(),
            word_spacing.to_bits(),
        );
        if let Some(run) = self.runs.get(&key) {
            return run.clone();
        }
        let run = self.inner.shape(text, font, letter_spacing, word_spacing);
        self.runs.insert(key, run.clone());
        run
    }
}

/// One shaped run of a `<text>`: glyph outlines in the text's user space, with the style of the element they came from.
pub(super) struct TextPiece {
    pub commands: Vec<f32>,
    pub style: Rc<StyleState>,
}

struct TextChar {
    ch: char,
    /// The innermost text content element holding the character.
    owner: usize,
    style: Rc<StyleState>,
    x: Option<f32>,
    y: Option<f32>,
    dx: f32,
    dy: f32,
}

struct TextChunk {
    first: usize,
    start_x: f32,
    end_x: f32,
    anchor: SvgTextAnchor,
}

struct TextRange {
    node: usize,
    start: usize,
    end: usize,
}

/// How far below `y` the alphabetic baseline sits for `baseline`.
fn baseline_shift(baseline: SvgBaseline, run: &SvgTextRun) -> f32 {
    match baseline {
        SvgBaseline::Alphabetic => 0.0,
        SvgBaseline::Middle => run.x_height / 2.0,
        SvgBaseline::Central => (run.ascent - run.descent) / 2.0,
        SvgBaseline::Hanging => run.ascent * 0.8,
        SvgBaseline::TextTop => run.ascent,
        SvgBaseline::TextBottom => -run.descent,
        SvgBaseline::Mathematical => run.ascent / 2.0,
    }
}

/// The union of the pieces' path bounds.
pub(super) fn text_bounds(pieces: &[TextPiece]) -> Option<Bounds> {
    pieces.iter().fold(None, |b, p| union_bounds(b, path_bounds(&p.commands)))
}

impl Builder<'_> {
    /// The text's characters after white space handling, with the range each text content element covers (outermost first).
    fn collect_text(
        &mut self,
        node: usize,
        style: &Rc<StyleState>,
        out: &mut Vec<TextChar>,
        ranges: &mut Vec<TextRange>,
        last_space: &mut bool,
        depth: usize,
    ) {
        if depth > MAX_DEPTH {
            return;
        }
        let tree = self.tree;
        let range = ranges.len();
        ranges.push(TextRange { node, start: out.len(), end: out.len() });
        for &child in &tree.node(node).children {
            let c = tree.node(child);
            if c.name == TEXT_NODE {
                for ch in c.text.chars() {
                    let ws = matches!(ch, ' ' | '\t' | '\n' | '\r');
                    let mut push =
                        |ch: char| out.push(TextChar { ch, owner: node, style: style.clone(), x: None, y: None, dx: 0.0, dy: 0.0 });
                    if style.preserve_space {
                        push(if ws { ' ' } else { ch });
                        *last_space = false;
                    } else if ws {
                        if *last_space {
                            continue;
                        }
                        push(' ');
                        *last_space = true;
                    } else {
                        push(ch);
                        *last_space = false;
                    }
                }
            } else if c.name == "tspan" || c.name == "a" {
                if self.is_hidden(child) {
                    continue;
                }
                let props = self.cascade(child);
                let child_style = Rc::new(apply_style(style, &props));
                self.collect_text(child, &child_style, out, ranges, last_space, depth + 1);
            }
        }
        ranges[range].end = out.len();
    }

    /// Glyph outlines of a `<text>` with `style`, laid out in its user space.
    pub(super) fn layout_text(&mut self, node: usize, style: StyleState) -> Vec<TextPiece> {
        let mut chars = Vec::new();
        let mut ranges = Vec::new();
        self.collect_text(node, &Rc::new(style), &mut chars, &mut ranges, &mut true, 0);
        if chars.last().is_some_and(|c| c.ch == ' ' && !c.style.preserve_space) {
            chars.pop();
        }
        if chars.is_empty() {
            return Vec::new();
        }
        // Each element's positions go to its own characters in order; inner elements win.
        let tree = self.tree;
        for r in &ranges {
            let stop = r.end.min(chars.len());
            if r.start >= stop {
                continue;
            }
            let n = tree.node(r.node);
            let xs = parse_length_list(n.attr("x"), self.vb_w);
            let ys = parse_length_list(n.attr("y"), self.vb_h);
            let dxs = parse_length_list(n.attr("dx"), self.vb_w);
            let dys = parse_length_list(n.attr("dy"), self.vb_h);
            for (k, c) in chars[r.start..stop].iter_mut().enumerate() {
                if let Some(&v) = xs.get(k) {
                    c.x = Some(v);
                }
                if let Some(&v) = ys.get(k) {
                    c.y = Some(v);
                }
                if let Some(&v) = dxs.get(k) {
                    c.dx = v;
                }
                if let Some(&v) = dys.get(k) {
                    c.dy = v;
                }
            }
        }

        let mut pieces: Vec<TextPiece> = Vec::new();
        // Anchored chunks: each ends where the next starts.
        let mut chunks: Vec<TextChunk> = Vec::new();
        let (mut px, mut py) = (0f32, 0f32);
        let mut text = String::new();
        let mut i = 0;
        while i < chars.len() {
            let c = &chars[i];
            let pen_x = px;
            if let Some(x) = c.x {
                px = x;
            }
            if let Some(y) = c.y {
                py = y;
            }
            px += c.dx;
            py += c.dy;
            if i == 0 || c.x.is_some() || c.y.is_some() {
                if let Some(last) = chunks.last_mut() {
                    last.end_x = pen_x;
                }
                chunks.push(TextChunk { first: pieces.len(), start_x: px, end_x: px, anchor: c.style.text_anchor });
            }
            // One run: same element, no positioning after its first character.
            let mut j = i + 1;
            while j < chars.len() {
                let n = &chars[j];
                if n.owner != c.owner || n.x.is_some() || n.y.is_some() || n.dx != 0.0 || n.dy != 0.0 {
                    break;
                }
                j += 1;
            }
            text.clear();
            text.extend(chars[i..j].iter().map(|c| c.ch));
            let style = &c.style;
            let run = self.shaper.shape(&text, &style.font(), style.letter_spacing, style.word_spacing);
            let shift = baseline_shift(style.baseline, &run);
            let advance = run.advance;
            if !run.commands.is_empty() {
                let mut commands = run.commands;
                translate_commands(&mut commands, px, py + shift);
                pieces.push(TextPiece { commands, style: style.clone() });
            }
            px += advance;
            i = j;
        }
        if let Some(last) = chunks.last_mut() {
            last.end_x = px;
        }
        for (n, chunk) in chunks.iter().enumerate() {
            if chunk.anchor == SvgTextAnchor::Start {
                continue;
            }
            let width = chunk.end_x - chunk.start_x;
            let dx = if chunk.anchor == SvgTextAnchor::Middle { -width / 2.0 } else { -width };
            let end = chunks.get(n + 1).map_or(pieces.len(), |c| c.first);
            for p in &mut pieces[chunk.first..end] {
                translate_commands(&mut p.commands, dx, 0.0);
            }
        }
        pieces
    }
}
