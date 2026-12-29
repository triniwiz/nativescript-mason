//! Outlines of an SVG's `<text>` from Pango.

use gtk::{cairo, pango};
use mason_core::css::path::PathSegment;
use mason_core::svg::{SvgFont, SvgTextRun, TextShaper};
use pango::prelude::*;
use std::collections::HashMap;

/// Outlines are taken at this size and scaled, so tiny viewBox units keep their shape.
const SHAPE_SIZE: f32 = 100.0;
/// Generic families fontconfig doesn't know, as the ones it does.
const GENERIC_ALIASES: &[(&str, &str)] = &[
    ("ui-serif", "serif"),
    ("ui-sans-serif", "sans-serif"),
    ("ui-rounded", "sans-serif"),
    ("-apple-system", "system-ui"),
    ("ui-monospace", "monospace"),
];
/// The SVG font fallback, as browsers use.
const FALLBACK_FAMILY: &str = "serif";

/// Shapes `<text>` runs with Pango and returns their glyph outlines.
pub struct Shaper {
    context: pango::Context,
    /// Collects outlines on an unbounded surface, so glyphs far from the origin aren't culled.
    path: Option<cairo::Context>,
    /// Ascent, descent and x-height per font at `SHAPE_SIZE`.
    metrics: HashMap<(String, i32, bool), (f32, f32, f32)>,
}

impl Shaper {
    pub fn new() -> Self {
        let context = pangocairo::FontMap::default().create_context();
        let mut options = cairo::FontOptions::new().ok();
        if let Some(o) = &mut options {
            o.set_hint_style(cairo::HintStyle::None);
            o.set_hint_metrics(cairo::HintMetrics::Off);
        }
        pangocairo::functions::context_set_font_options(&context, options.as_ref());
        context.set_round_glyph_positions(false);
        let path = cairo::RecordingSurface::create(cairo::Content::Alpha, None)
            .ok()
            .and_then(|s| cairo::Context::new(&s).ok());
        Self {
            context,
            path,
            metrics: HashMap::new(),
        }
    }

    fn description(family: &str, font: &SvgFont<'_>) -> pango::FontDescription {
        let mut desc = pango::FontDescription::new();
        desc.set_family(family);
        desc.set_absolute_size(SHAPE_SIZE as f64 * pango::SCALE as f64);
        desc.set_weight(crate::text::pango_weight(font.weight));
        desc.set_style(if font.italic {
            pango::Style::Italic
        } else {
            pango::Style::Normal
        });
        desc
    }

    fn font_metrics(
        &mut self,
        family: &str,
        font: &SvgFont<'_>,
        desc: &pango::FontDescription,
    ) -> (f32, f32, f32) {
        let key = (family.to_owned(), font.weight, font.italic);
        if let Some(m) = self.metrics.get(&key) {
            return *m;
        }
        let unit = pango::SCALE as f32;
        let metrics = self.context.metrics(Some(desc), None);
        let layout = pango::Layout::new(&self.context);
        layout.set_font_description(Some(desc));
        layout.set_text("x");
        let x_height = layout
            .line_readonly(0)
            .map_or(SHAPE_SIZE / 2.0, |l| -(l.extents().0.y() as f32) / unit);
        let m = (
            metrics.ascent() as f32 / unit,
            metrics.descent() as f32 / unit,
            x_height,
        );
        self.metrics.insert(key, m);
        m
    }
}

/// A CSS family list fontconfig reads, generic names it lacks mapped to ones it has.
fn family_list(families: &[String]) -> String {
    let mut out = String::new();
    for f in families.iter().map(String::as_str).chain([FALLBACK_FAMILY]) {
        let lower = f.to_ascii_lowercase();
        let name = GENERIC_ALIASES
            .iter()
            .find(|(k, _)| *k == lower)
            .map_or(f, |(_, v)| v);
        if !out.is_empty() {
            out.push(',');
        }
        out.push_str(name);
    }
    out
}

impl TextShaper for Shaper {
    fn shape(
        &mut self,
        text: &str,
        font: &SvgFont<'_>,
        letter_spacing: f32,
        word_spacing: f32,
    ) -> SvgTextRun {
        if font.size <= 0.0 || text.is_empty() {
            return SvgTextRun::default();
        }
        let k = font.size / SHAPE_SIZE;
        let unit = pango::SCALE as f32;
        let family = crate::fonts::resolve(&family_list(font.families), font.weight, font.italic);
        let desc = Self::description(&family, font);
        let (ascent, descent, x_height) = self.font_metrics(&family, font, &desc);
        let layout = pango::Layout::new(&self.context);
        layout.set_font_description(Some(&desc));
        layout.set_text(text);
        let Some(cr) = &self.path else {
            return SvgTextRun::default();
        };
        cr.new_path();
        // Spacing goes after each cluster, so the run's advance includes it as browsers do.
        let letter = (letter_spacing / k * unit).round() as i32;
        let word = (word_spacing / k * unit).round() as i32;
        let mut x = 0i32;
        let mut iter = layout.iter();
        loop {
            if let Some(run) = iter.run_readonly() {
                let item = run.item();
                let start = item.offset() as usize;
                let item_text = text
                    .get(start..start + item.length() as usize)
                    .unwrap_or("");
                let mut glyphs = run.glyph_string();
                if letter != 0 || word != 0 {
                    let clusters = glyphs.log_clusters().to_vec();
                    for (i, info) in glyphs.glyph_info_mut().iter_mut().enumerate() {
                        if clusters.get(i + 1).is_some_and(|c| *c == clusters[i]) {
                            continue;
                        }
                        let ch = item_text
                            .get(clusters[i] as usize..)
                            .and_then(|s| s.chars().next());
                        let extra = letter
                            + if matches!(ch, Some(' ' | '\u{a0}')) {
                                word
                            } else {
                                0
                            };
                        let geometry = info.geometry_mut();
                        geometry.set_width(geometry.width() + extra);
                    }
                }
                cr.move_to(x as f64 / unit as f64, 0.0);
                pangocairo::functions::glyph_string_path(cr, &item.analysis().font(), &mut glyphs);
                x += glyphs.width();
            }
            if !iter.next_run() {
                break;
            }
        }
        let mut commands = Vec::new();
        if let Ok(path) = cr.copy_path() {
            let s = k as f64;
            let p = |(x, y): (f64, f64)| [(x * s) as f32, (y * s) as f32];
            let mut moved: Option<[f32; 2]> = None;
            for seg in path.iter() {
                let flush = |moved: &mut Option<[f32; 2]>, out: &mut Vec<f32>| {
                    if let Some([x, y]) = moved.take() {
                        PathSegment::Move(x, y).push_to(out);
                    }
                };
                match seg {
                    // A move only counts once something follows it.
                    cairo::PathSegment::MoveTo(a) => moved = Some(p(a)),
                    cairo::PathSegment::LineTo(a) => {
                        flush(&mut moved, &mut commands);
                        let [x, y] = p(a);
                        PathSegment::Line(x, y).push_to(&mut commands);
                    }
                    cairo::PathSegment::CurveTo(a, b, c) => {
                        flush(&mut moved, &mut commands);
                        let ([x1, y1], [x2, y2], [x, y]) = (p(a), p(b), p(c));
                        PathSegment::Cubic(x1, y1, x2, y2, x, y).push_to(&mut commands);
                    }
                    cairo::PathSegment::ClosePath => {
                        moved = None;
                        PathSegment::Close.push_to(&mut commands);
                    }
                }
            }
        }
        cr.new_path();
        SvgTextRun {
            commands,
            advance: x as f32 / unit * k,
            ascent: ascent * k,
            descent: descent * k,
            x_height: x_height * k,
        }
    }
}
