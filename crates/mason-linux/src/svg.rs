//! SVG documents parsed by mason-core and drawn with Cairo; `<text>` outlines come from Pango.

use crate::mask::{luminance_to_alpha, new_surface, surface_texture, texture_surface};
use gtk::{cairo, gdk, pango};
use mason_core::css::path::{segments, PathSegment};
use mason_core::svg::{
    self, multiply, view_box_transform, Affine, SvgClip, SvgDocument, SvgFont, SvgGradient,
    SvgImage, SvgLineCap, SvgLineJoin, SvgMask, SvgOp, SvgPaint, SvgPattern, SvgShape, SvgSpread,
    SvgTextRun, TextShaper,
};
use pango::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;

/// Outlines are taken at this size and scaled, so tiny viewBox units keep their shape.
const SHAPE_SIZE: f32 = 100.0;
/// Largest pattern tile edge, in device px.
const MAX_PATTERN_TILE: f32 = 2048.0;
/// `currentColor` where no element supplies one: the initial CSS color.
pub const DEFAULT_COLOR: u32 = 0xff00_0000;
/// How far into the bytes the root `<svg>` tag is looked for.
const SNIFF_BYTES: usize = 4096;
const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";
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

thread_local! {
    static SHAPER: RefCell<PangoShaper> = RefCell::new(PangoShaper::new());
}

/// Whether `bytes` hold an SVG document: markup with a `<svg` tag near the start.
pub fn is_svg(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(UTF8_BOM).unwrap_or(bytes);
    let head = &bytes[..bytes.len().min(SNIFF_BYTES)];
    let Some(start) = head.iter().position(|b| !b.is_ascii_whitespace()) else {
        return false;
    };
    head[start] == b'<' && head.windows(4).any(|w| w == b"<svg")
}

/// Parses an SVG document, shaping `<text>` with Pango.
pub fn parse(bytes: &[u8]) -> Option<SvgDocument> {
    let bytes = bytes.strip_prefix(UTF8_BOM).unwrap_or(bytes);
    let text = String::from_utf8_lossy(bytes);
    SHAPER.with(|s| svg::parse_document(&text, &mut *s.borrow_mut()))
}

/// The document's size in whole px, rounded as image loaders round it.
pub fn pixel_size(doc: &SvgDocument) -> (i32, i32) {
    let px = |v: f32| v.round().clamp(1.0, i32::MAX as f32) as i32;
    (px(doc.width), px(doc.height))
}

/// Draws `doc` filling a `w` x `h` px surface; `currentColor` paints use `current_color`.
pub fn rasterize(
    doc: &SvgDocument,
    w: i32,
    h: i32,
    current_color: u32,
) -> Option<cairo::ImageSurface> {
    let surface = new_surface(w, h)?;
    {
        let cr = cairo::Context::new(&surface).ok()?;
        let root = doc.viewport_transform(w as f32, h as f32);
        Renderer {
            cr: &cr,
            root,
            width: w,
            height: h,
            current: current_color,
        }
        .draw(&doc.ops);
    }
    surface.flush();
    Some(surface)
}

/// A `w` x `h` px texture of `doc`; `currentColor` paints use `current_color`.
pub fn texture(doc: &SvgDocument, w: i32, h: i32, current_color: u32) -> Option<gdk::Texture> {
    surface_texture(rasterize(doc, w, h, current_color)?)
}

// ---- Drawing ----

fn matrix(m: &Affine) -> Option<cairo::Matrix> {
    let det = m[0] as f64 * m[3] as f64 - m[1] as f64 * m[2] as f64;
    (det.is_finite() && det.abs() > 1e-12 && m.iter().all(|v| v.is_finite())).then(|| {
        cairo::Matrix::new(
            m[0] as f64,
            m[1] as f64,
            m[2] as f64,
            m[3] as f64,
            m[4] as f64,
            m[5] as f64,
        )
    })
}

/// The inverse of `m` as a pattern matrix (user space to pattern space).
fn pattern_matrix(m: &Affine) -> Option<cairo::Matrix> {
    matrix(m)?.try_invert().ok()
}

fn add_path(cr: &cairo::Context, commands: &[f32]) {
    let (mut cx, mut cy, mut sx, mut sy) = (0f64, 0f64, 0f64, 0f64);
    for seg in segments(commands) {
        match seg {
            PathSegment::Move(x, y) => {
                (cx, cy, sx, sy) = (x as f64, y as f64, x as f64, y as f64);
                cr.move_to(cx, cy);
            }
            PathSegment::Line(x, y) => {
                (cx, cy) = (x as f64, y as f64);
                cr.line_to(cx, cy);
            }
            PathSegment::Cubic(x1, y1, x2, y2, x, y) => {
                cr.curve_to(
                    x1 as f64, y1 as f64, x2 as f64, y2 as f64, x as f64, y as f64,
                );
                (cx, cy) = (x as f64, y as f64);
            }
            PathSegment::Quad(x1, y1, x, y) => {
                let (qx, qy, x, y) = (x1 as f64, y1 as f64, x as f64, y as f64);
                cr.curve_to(
                    cx + (qx - cx) * 2.0 / 3.0,
                    cy + (qy - cy) * 2.0 / 3.0,
                    x + (qx - x) * 2.0 / 3.0,
                    y + (qy - y) * 2.0 / 3.0,
                    x,
                    y,
                );
                (cx, cy) = (x, y);
            }
            PathSegment::Close => {
                cr.close_path();
                (cx, cy) = (sx, sy);
            }
        }
    }
}

fn fill_rule(even_odd: bool) -> cairo::FillRule {
    if even_odd {
        cairo::FillRule::EvenOdd
    } else {
        cairo::FillRule::Winding
    }
}

fn set_argb(cr: &cairo::Context, argb: u32, opacity: f32) {
    let c = |shift: u32| ((argb >> shift) & 0xff) as f64 / 255.0;
    cr.set_source_rgba(c(16), c(8), c(0), c(24) * opacity.clamp(0.0, 1.0) as f64);
}

/// Decoded `<image>` pixels: raster `data:` URLs only, as on the other platforms.
fn image_surface(href: &str) -> Option<cairo::ImageSurface> {
    let bytes = crate::image::decode_data_uri(href)?;
    if is_svg(&bytes) {
        return None;
    }
    crate::image::decode(&bytes).and_then(|l| texture_surface(&l.texture))
}

/// An open layer: group opacity, a clip on the cairo state, or content waiting for a multi-path clip.
enum Layer<'a> {
    Group(f64),
    Clip,
    Union(&'a SvgClip),
}

struct Renderer<'a> {
    cr: &'a cairo::Context,
    /// Root user space to the target's px.
    root: Affine,
    width: i32,
    height: i32,
    current: u32,
}

impl Renderer<'_> {
    fn draw(&self, ops: &[SvgOp]) {
        let mut layers: Vec<Layer> = Vec::new();
        for op in ops {
            match op {
                SvgOp::Shape(s) => self.shape(s),
                SvgOp::BeginGroup(opacity) => {
                    self.cr.identity_matrix();
                    self.cr.push_group();
                    layers.push(Layer::Group(opacity.clamp(0.0, 1.0) as f64));
                }
                SvgOp::BeginClip(clip) => layers.push(self.begin_clip(clip)),
                SvgOp::EndGroup | SvgOp::EndClip => {
                    if let Some(layer) = layers.pop() {
                        self.end(layer);
                    }
                }
                SvgOp::Image(image) => self.image(image),
                SvgOp::Masked { mask, content } => self.masked(mask, content),
            }
        }
        while let Some(layer) = layers.pop() {
            self.end(layer);
        }
    }

    fn begin_clip<'c>(&self, clip: &'c SvgClip) -> Layer<'c> {
        let cr = self.cr;
        if clip.paths.len() > 1 {
            cr.identity_matrix();
            cr.push_group();
            return Layer::Union(clip);
        }
        cr.save().ok();
        cr.new_path();
        if let Some(path) = clip.paths.first() {
            if let Some(m) = matrix(&multiply(&self.root, &path.transform)) {
                cr.set_matrix(m);
                add_path(cr, &path.commands);
            }
            cr.set_fill_rule(fill_rule(path.even_odd));
        }
        cr.clip();
        Layer::Clip
    }

    fn end(&self, layer: Layer) {
        let cr = self.cr;
        match layer {
            Layer::Group(opacity) => {
                cr.identity_matrix();
                cr.pop_group_to_source().ok();
                cr.paint_with_alpha(opacity).ok();
            }
            Layer::Clip => {
                cr.restore().ok();
            }
            Layer::Union(clip) => {
                cr.identity_matrix();
                cr.pop_group_to_source().ok();
                if let Some(coverage) = self.coverage(clip) {
                    cr.mask_surface(&coverage, 0.0, 0.0).ok();
                }
            }
        }
    }

    /// The union of `clip`'s paths, each with its own rule, as an A8 surface over the target.
    fn coverage(&self, clip: &SvgClip) -> Option<cairo::ImageSurface> {
        let surface =
            cairo::ImageSurface::create(cairo::Format::A8, self.width.max(1), self.height.max(1))
                .ok()?;
        {
            let cr = cairo::Context::new(&surface).ok()?;
            for path in &clip.paths {
                let Some(m) = matrix(&multiply(&self.root, &path.transform)) else {
                    continue;
                };
                cr.set_matrix(m);
                cr.new_path();
                add_path(&cr, &path.commands);
                cr.set_fill_rule(fill_rule(path.even_odd));
                cr.fill().ok();
            }
        }
        Some(surface)
    }

    fn shape(&self, s: &SvgShape) {
        let (fill, stroke) = (s.has_fill(), s.has_stroke());
        if !fill && !stroke {
            return;
        }
        let ctm = multiply(&self.root, &s.transform);
        let Some(m) = matrix(&ctm) else { return };
        let cr = self.cr;
        cr.set_matrix(m);
        cr.new_path();
        add_path(cr, &s.commands);
        if fill && self.set_source(&s.fill, s.fill_opacity, &ctm) {
            cr.set_fill_rule(fill_rule(s.even_odd));
            cr.fill_preserve().ok();
        }
        if stroke && self.set_source(&s.stroke, s.stroke_opacity, &ctm) {
            cr.set_line_width(s.stroke_width as f64);
            cr.set_line_cap(match s.line_cap {
                SvgLineCap::Butt => cairo::LineCap::Butt,
                SvgLineCap::Round => cairo::LineCap::Round,
                SvgLineCap::Square => cairo::LineCap::Square,
            });
            cr.set_line_join(match s.line_join {
                SvgLineJoin::Miter => cairo::LineJoin::Miter,
                SvgLineJoin::Round => cairo::LineJoin::Round,
                SvgLineJoin::Bevel => cairo::LineJoin::Bevel,
            });
            cr.set_miter_limit(s.miter_limit as f64);
            match &s.dash_array {
                Some(dashes) => {
                    let dashes: Vec<f64> = dashes.iter().map(|d| *d as f64).collect();
                    cr.set_dash(&dashes, s.dash_offset as f64);
                }
                None => cr.set_dash(&[], 0.0),
            }
            cr.stroke_preserve().ok();
        }
        cr.new_path();
    }

    /// Sets `paint` at `opacity` as the source for a shape drawn under `ctm`; false when it paints nothing.
    fn set_source(&self, paint: &SvgPaint, opacity: f32, ctm: &Affine) -> bool {
        match paint {
            SvgPaint::None => false,
            SvgPaint::Color(argb) => {
                set_argb(self.cr, *argb, opacity);
                true
            }
            SvgPaint::CurrentColor => {
                set_argb(self.cr, self.current, opacity);
                true
            }
            SvgPaint::Gradient(g) => self.set_gradient(g, opacity),
            SvgPaint::Pattern(p) => self.set_pattern(p, opacity, ctm),
        }
    }

    fn stop_color(&self, argb: u32, current_color: bool) -> u32 {
        if !current_color {
            return argb;
        }
        let alpha = ((self.current >> 24) & 0xff) * ((argb >> 24) & 0xff) / 255;
        (alpha << 24) | (self.current & 0xff_ffff)
    }

    fn set_gradient(&self, g: &SvgGradient, opacity: f32) -> bool {
        let Some(last) = g.stops.last() else {
            return false;
        };
        if g.stops.len() == 1 || (g.radial && g.r <= 0.0) {
            set_argb(
                self.cr,
                self.stop_color(last.argb, last.current_color),
                opacity,
            );
            return true;
        }
        let Some(m) = pattern_matrix(&g.transform) else {
            return false;
        };
        let pattern: cairo::Gradient = if g.radial {
            (*cairo::RadialGradient::new(
                g.fx as f64,
                g.fy as f64,
                0.0,
                g.cx as f64,
                g.cy as f64,
                g.r as f64,
            ))
            .clone()
        } else {
            (*cairo::LinearGradient::new(g.x1 as f64, g.y1 as f64, g.x2 as f64, g.y2 as f64))
                .clone()
        };
        let opacity = opacity.clamp(0.0, 1.0) as f64;
        for stop in &g.stops {
            let argb = self.stop_color(stop.argb, stop.current_color);
            let c = |shift: u32| ((argb >> shift) & 0xff) as f64 / 255.0;
            pattern.add_color_stop_rgba(stop.offset as f64, c(16), c(8), c(0), c(24) * opacity);
        }
        pattern.set_extend(match g.spread {
            SvgSpread::Pad => cairo::Extend::Pad,
            SvgSpread::Reflect => cairo::Extend::Reflect,
            SvgSpread::Repeat => cairo::Extend::Repeat,
        });
        pattern.set_matrix(m);
        self.cr.set_source(&pattern).is_ok()
    }

    /// A repeating source for `pattern`, its tile rasterized at the scale it lands at under `ctm`.
    fn set_pattern(&self, pattern: &SvgPattern, opacity: f32, ctm: &Affine) -> bool {
        if pattern.width <= 0.0 || pattern.height <= 0.0 {
            return false;
        }
        let m = multiply(ctm, &pattern.transform);
        let edge = |v: f32| v.ceil().clamp(1.0, MAX_PATTERN_TILE) as i32;
        let pw = edge(pattern.width * m[0].hypot(m[1]));
        let ph = edge(pattern.height * m[2].hypot(m[3]));
        let (sx, sy) = (pw as f32 / pattern.width, ph as f32 / pattern.height);
        let Some(user_to_tile) = pattern_matrix(&multiply(
            &pattern.transform,
            &[1.0 / sx, 0.0, 0.0, 1.0 / sy, 0.0, 0.0],
        )) else {
            return false;
        };
        let Some(tile) = new_surface(pw, ph) else {
            return false;
        };
        {
            let Ok(cr) = cairo::Context::new(&tile) else {
                return false;
            };
            let opacity = opacity.clamp(0.0, 1.0) as f64;
            if opacity < 1.0 {
                cr.push_group();
            }
            Renderer {
                cr: &cr,
                root: [sx, 0.0, 0.0, sy, 0.0, 0.0],
                width: pw,
                height: ph,
                current: self.current,
            }
            .draw(&pattern.ops);
            if opacity < 1.0 {
                cr.pop_group_to_source().ok();
                cr.paint_with_alpha(opacity).ok();
            }
        }
        let source = cairo::SurfacePattern::create(&tile);
        source.set_extend(cairo::Extend::Repeat);
        source.set_filter(cairo::Filter::Good);
        source.set_matrix(user_to_tile);
        self.cr.set_source(&source).is_ok()
    }

    fn image(&self, image: &SvgImage) {
        let Some(surface) = image_surface(&image.href) else {
            return;
        };
        let (iw, ih) = (surface.width() as f32, surface.height() as f32);
        // An auto side keeps the image's aspect ratio.
        let w = image
            .width
            .unwrap_or_else(|| image.height.map_or(iw, |h| h * iw / ih));
        let h = image
            .height
            .unwrap_or_else(|| image.width.map_or(ih, |w| w * ih / iw));
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let placed = multiply(
            &multiply(&self.root, &image.transform),
            &[1.0, 0.0, 0.0, 1.0, image.x, image.y],
        );
        let fit = view_box_transform(
            &[0.0, 0.0, iw, ih],
            image.align_x,
            image.align_y,
            image.slice,
            w,
            h,
        );
        let (Some(placed_m), Some(m)) = (matrix(&placed), matrix(&multiply(&placed, &fit))) else {
            return;
        };
        let cr = self.cr;
        cr.save().ok();
        cr.set_matrix(placed_m);
        if image.slice {
            cr.rectangle(0.0, 0.0, w as f64, h as f64);
            cr.clip();
        }
        cr.set_matrix(m);
        cr.rectangle(0.0, 0.0, iw as f64, ih as f64);
        cr.clip();
        if cr.set_source_surface(&surface, 0.0, 0.0).is_ok() {
            let source = cr.source();
            source.set_extend(cairo::Extend::Pad);
            source.set_filter(cairo::Filter::Good);
            cr.paint_with_alpha(image.opacity.clamp(0.0, 1.0) as f64)
                .ok();
        }
        cr.restore().ok();
    }

    /// Draws `content` through `mask`, rendered over the whole target and read as luminance or alpha.
    fn masked(&self, mask: &SvgMask, content: &[SvgOp]) {
        if mask.region.paths.is_empty() {
            return;
        }
        let Some(mut coverage) = new_surface(self.width, self.height) else {
            return;
        };
        {
            let Ok(cr) = cairo::Context::new(&coverage) else {
                return;
            };
            let r = Renderer {
                cr: &cr,
                root: self.root,
                width: self.width,
                height: self.height,
                current: self.current,
            };
            let region = r.begin_clip(&mask.region);
            r.draw(&mask.ops);
            r.end(region);
        }
        if mask.luminance {
            luminance_to_alpha(&mut coverage);
        }
        let cr = self.cr;
        cr.identity_matrix();
        cr.push_group();
        self.draw(content);
        cr.identity_matrix();
        cr.pop_group_to_source().ok();
        cr.mask_surface(&coverage, 0.0, 0.0).ok();
    }
}

// ---- Text ----

/// Shapes `<text>` runs with Pango and returns their glyph outlines.
struct PangoShaper {
    context: pango::Context,
    /// Collects outlines on an unbounded surface, so glyphs far from the origin aren't culled.
    path: Option<cairo::Context>,
    /// Ascent, descent and x-height per font at `SHAPE_SIZE`.
    metrics: HashMap<(String, i32, bool), (f32, f32, f32)>,
}

impl PangoShaper {
    fn new() -> Self {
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
        desc.set_weight(crate::text_style::pango_weight(font.weight));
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

impl TextShaper for PangoShaper {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Renders `svg` at its intrinsic size.
    fn render(svg: &str) -> cairo::ImageSurface {
        let doc = parse(svg.as_bytes()).expect("parses");
        let (w, h) = pixel_size(&doc);
        rasterize(&doc, w, h, 0xff00_80ff).expect("rasterizes")
    }

    /// Unpremultiplied (r, g, b, a) at a pixel.
    fn px(surface: &mut cairo::ImageSurface, x: usize, y: usize) -> [u8; 4] {
        let stride = surface.stride() as usize;
        let data = surface.data().unwrap();
        let p = &data[y * stride + x * 4..][..4];
        let a = p[3];
        let un = |c: u8| {
            if a == 0 {
                0
            } else {
                ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8
            }
        };
        [un(p[2]), un(p[1]), un(p[0]), a]
    }

    #[track_caller]
    fn assert_px(s: &mut cairo::ImageSurface, x: usize, y: usize, want: [u8; 4], tolerance: u8) {
        let got = px(s, x, y);
        assert!(
            got.iter()
                .zip(want)
                .all(|(g, w)| g.abs_diff(w) <= tolerance),
            "({x}, {y}): got {got:?}, want {want:?}"
        );
    }

    const CLEAR: [u8; 4] = [0, 0, 0, 0];
    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    #[test]
    fn sniffs_svg() {
        assert!(is_svg(b"<svg xmlns='http://www.w3.org/2000/svg'/>"));
        assert!(is_svg(
            b"\xEF\xBB\xBF  <?xml version='1.0'?>\n<!-- c --><svg/>"
        ));
        assert!(!is_svg(b"\x89PNG\r\n\x1a\n<svg"));
        assert!(!is_svg(b"<html><body></body></html>"));
        assert!(!is_svg(b""));
    }

    #[test]
    fn intrinsic_size() {
        let doc =
            parse(b"<svg xmlns='http://www.w3.org/2000/svg' width='10.5' height='7.2'/>").unwrap();
        assert_eq!(pixel_size(&doc), (11, 7));
        let doc =
            parse(b"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 30 20' width='50%'/>")
                .unwrap();
        assert_eq!(pixel_size(&doc), (30, 20));
        assert!(parse(b"<svg xmlns='http://www.w3.org/2000/svg'/>").is_none());
    }

    #[test]
    fn fills_paths_and_current_color() {
        let mut s = render(
            "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'>\
             <path d='M0 0H10V10H0Z' fill='red'/><path d='M10 10h10v10h-10z' fill='currentColor'/>\
             <path d='M0 10Q5 20 10 10Z' fill='blue' fill-rule='evenodd'/></svg>",
        );
        assert_px(&mut s, 5, 5, RED, 0);
        assert_px(&mut s, 15, 15, [0, 128, 255, 255], 0);
        assert_px(&mut s, 15, 5, CLEAR, 0);
        assert_px(&mut s, 5, 12, BLUE, 0);
    }

    #[test]
    fn view_box_meets() {
        let mut s = render(
            "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='10' viewBox='0 0 10 10'>\
             <rect width='10' height='10' fill='red'/></svg>",
        );
        assert_px(&mut s, 2, 5, CLEAR, 0);
        assert_px(&mut s, 10, 5, RED, 0);
        assert_px(&mut s, 17, 5, CLEAR, 0);
    }

    #[test]
    fn linear_and_radial_gradients() {
        let mut s = render(
            "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='20'>\
             <linearGradient id='g'><stop offset='0' stop-color='red'/><stop offset='1' stop-color='blue'/></linearGradient>\
             <radialGradient id='r' spreadMethod='repeat' gradientUnits='userSpaceOnUse' cx='50.5' cy='15.5' r='20'><stop offset='0' stop-color='red'/><stop offset='1' stop-color='blue'/></radialGradient>\
             <rect width='100' height='10' fill='url(#g)'/><rect y='10' width='100' height='10' fill='url(#r)' fill-opacity='0.5'/></svg>",
        );
        assert_px(&mut s, 0, 5, [253, 0, 2, 255], 3);
        assert_px(&mut s, 99, 5, [2, 0, 253, 255], 3);
        assert_px(&mut s, 50, 5, [128, 0, 128, 255], 3);
        // Repeating rings: red at the centre, red again a radius out.
        assert_px(&mut s, 50, 15, [255, 0, 0, 128], 6);
        assert_px(&mut s, 71, 15, [249, 0, 6, 128], 8);
        assert_px(&mut s, 60, 15, [128, 0, 128, 128], 8);
    }

    #[test]
    fn strokes_with_caps_and_dashes() {
        let mut s = render(
            "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='20'>\
             <path d='M4 5H36' stroke='red' stroke-width='4' stroke-linecap='square'/>\
             <path d='M0 15H40' stroke='blue' stroke-width='4' stroke-dasharray='10'/></svg>",
        );
        assert_px(&mut s, 20, 5, RED, 0);
        assert_px(&mut s, 3, 5, RED, 0);
        assert_px(&mut s, 20, 9, CLEAR, 0);
        assert_px(&mut s, 5, 15, BLUE, 0);
        assert_px(&mut s, 15, 15, CLEAR, 0);
        assert_px(&mut s, 25, 15, BLUE, 0);
    }

    #[test]
    fn group_opacity_composites_once() {
        let mut s = render(
            "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='10'>\
             <g opacity='0.5'><rect width='15' height='10' fill='red'/><rect x='5' width='15' height='10' fill='red'/></g></svg>",
        );
        assert_px(&mut s, 10, 5, [255, 0, 0, 128], 1);
        assert_px(&mut s, 2, 5, [255, 0, 0, 128], 1);
    }

    #[test]
    fn clip_paths_and_unions() {
        let mut s = render(
            "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='20'>\
             <clipPath id='c'><circle cx='10' cy='10' r='8'/></clipPath>\
             <clipPath id='u'><path d='M20 0h12v12h-12z'/><path d='M28 8v12h12v-12z'/></clipPath>\
             <rect width='20' height='20' fill='red' clip-path='url(#c)'/>\
             <rect x='20' width='20' height='20' fill='blue' clip-path='url(#u)'/></svg>",
        );
        assert_px(&mut s, 10, 10, RED, 0);
        assert_px(&mut s, 1, 1, CLEAR, 0);
        // Opposite windings overlap at (30, 10); the union still covers it.
        assert_px(&mut s, 30, 10, BLUE, 0);
        assert_px(&mut s, 22, 2, BLUE, 0);
        assert_px(&mut s, 38, 18, BLUE, 0);
        assert_px(&mut s, 38, 2, CLEAR, 0);
        assert_px(&mut s, 22, 18, CLEAR, 0);
    }

    #[test]
    fn luminance_and_alpha_masks() {
        let mut s = render(
            "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='20'>\
             <linearGradient id='g'><stop offset='0' stop-color='white'/><stop offset='1' stop-color='black'/></linearGradient>\
             <mask id='m'><rect width='100' height='10' fill='url(#g)'/></mask>\
             <mask id='a' style='mask-type:alpha'><rect x='50' y='10' width='50' height='10' fill='black' fill-opacity='0.5'/></mask>\
             <rect width='100' height='10' fill='red' mask='url(#m)'/>\
             <rect y='10' width='100' height='10' fill='blue' mask='url(#a)'/></svg>",
        );
        assert_px(&mut s, 0, 5, [255, 0, 0, 253], 3);
        assert_px(&mut s, 50, 5, [255, 0, 0, 128], 4);
        assert_px(&mut s, 99, 5, [255, 0, 0, 2], 3);
        assert_px(&mut s, 25, 15, CLEAR, 0);
        assert_px(&mut s, 75, 15, [0, 0, 255, 128], 1);
    }

    #[test]
    fn pattern_tiles() {
        let mut s = render(
            "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='40'>\
             <pattern id='p' width='20' height='20' patternUnits='userSpaceOnUse'>\
             <rect width='10' height='10' fill='red'/><rect x='10' y='10' width='10' height='10' fill='blue'/></pattern>\
             <rect width='40' height='40' fill='url(#p)'/></svg>",
        );
        for (x, y, want) in [
            (5, 5, RED),
            (15, 15, BLUE),
            (25, 5, RED),
            (35, 35, BLUE),
            (15, 5, CLEAR),
            (5, 35, CLEAR),
        ] {
            assert_px(&mut s, x, y, want, 2);
        }
    }

    #[test]
    fn embedded_images() {
        // A 1x1 red PNG stretched over the left half.
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==";
        let mut s = render(&format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='10'>\
             <image width='10' height='10' preserveAspectRatio='none' href='data:image/png;base64,{png}'/></svg>"
        ));
        assert_px(&mut s, 5, 5, RED, 2);
        assert_px(&mut s, 15, 5, CLEAR, 0);
    }

    #[test]
    fn text_has_ink_and_spacing() {
        let mut shaper = PangoShaper::new();
        let families = ["sans-serif".to_string()];
        let font = SvgFont {
            families: &families,
            size: 20.0,
            weight: 400,
            italic: false,
        };
        let run = shaper.shape("Hello", &font, 0.0, 0.0);
        assert!(
            run.advance > 20.0 && run.ascent > 10.0 && run.descent > 0.0 && run.x_height > 5.0,
            "{run:?}"
        );
        let bounds = svg::path_bounds(&run.commands).expect("outlines");
        assert!(
            bounds[1] < -10.0 && bounds[3] <= run.descent && bounds[0] >= -1.0,
            "baseline at y 0: {bounds:?}"
        );
        let spaced = shaper.shape("Hello", &font, 2.0, 0.0);
        assert!(
            (spaced.advance - run.advance - 10.0).abs() < 0.05,
            "{} vs {}",
            spaced.advance,
            run.advance
        );
        let words = shaper.shape("a b c", &font, 0.0, 3.0);
        let plain = shaper.shape("a b c", &font, 0.0, 0.0);
        assert!((words.advance - plain.advance - 6.0).abs() < 0.05);

        let mut s = render(
            "<svg xmlns='http://www.w3.org/2000/svg' width='80' height='30'>\
             <text x='40' y='22' font-size='20' text-anchor='middle' fill='red'>Ink</text></svg>",
        );
        let (mut ink, mut left, mut right) = (0, 80, 0);
        for y in 0..30 {
            for x in 0..80 {
                if px(&mut s, x, y)[3] > 128 {
                    ink += 1;
                    left = left.min(x);
                    right = right.max(x);
                }
            }
        }
        assert!(ink > 50, "{ink} inked pixels");
        assert!((left + right).abs_diff(80) <= 4, "centred: {left}..{right}");
    }
}
