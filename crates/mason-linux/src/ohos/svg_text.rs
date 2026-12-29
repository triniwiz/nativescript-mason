//! Outlines of an SVG's `<text>`, read from font files: ArkUI hands them out from API 18 only.

use mason_core::css::path::PathSegment;
use mason_core::svg::{SvgFont, SvgTextRun, TextShaper};
use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder, Tag};
use rustybuzz::{Face, UnicodeBuffer};
use std::collections::HashMap;
use std::os::fd::AsRawFd;

const SERIF: &str = "/system/fonts/NotoSerif[wdth,wght].ttf";
const SANS: &str = "/system/fonts/HarmonyOS_Sans.ttf";
const SANS_ITALIC: &str = "/system/fonts/HarmonyOS_Sans_Italic.ttf";
const MONOSPACE: &str = "/system/fonts/NotoSansMono[wdth,wght].ttf";
/// Tried in turn for characters the first font lacks.
const FALLBACKS: [&str; 5] = [
    SANS,
    "/system/fonts/HarmonyOS_Sans_SC.ttf",
    "/system/fonts/HarmonyOS_Sans_Naskh_Arabic.ttf",
    "/system/fonts/NotoSans[wdth,wght].ttf",
    "/system/fonts/NotoSansSymbols2-Regular.ttf",
];

#[derive(Default)]
pub struct Shaper {
    files: HashMap<String, Option<&'static [u8]>>,
}

/// A font file, mapped for good: there are few, and some are large.
fn map(path: &str) -> Option<&'static [u8]> {
    let file = std::fs::File::open(path).ok()?;
    let length = file.metadata().ok()?.len() as usize;
    if length == 0 {
        return None;
    }
    unsafe {
        let at = libc::mmap(
            std::ptr::null_mut(),
            length,
            libc::PROT_READ,
            libc::MAP_PRIVATE,
            file.as_raw_fd(),
            0,
        );
        (at != libc::MAP_FAILED).then(|| std::slice::from_raw_parts(at as *const u8, length))
    }
}

fn path_of(families: &[String], weight: i32, italic: bool) -> String {
    for family in families {
        if let Some(path) = crate::fonts::path(family, weight, italic) {
            return path;
        }
        match family.to_ascii_lowercase().as_str() {
            "serif" | "ui-serif" => break,
            "monospace" | "ui-monospace" => return MONOSPACE.into(),
            _ => {}
        }
        let is_sans = matches!(
            family.to_ascii_lowercase().as_str(),
            "sans-serif"
                | "system-ui"
                | "ui-sans-serif"
                | "ui-rounded"
                | "-apple-system"
                | "harmonyos sans"
                | "arial"
                | "helvetica"
        );
        if is_sans {
            return if italic { SANS_ITALIC } else { SANS }.into();
        }
    }
    SERIF.into()
}

impl Shaper {
    pub fn new() -> Self {
        Self::default()
    }

    fn face(&mut self, path: &str, weight: i32) -> Option<Face<'static>> {
        let file = (*self
            .files
            .entry(path.to_string())
            .or_insert_with(|| map(path)))?;
        let mut face = Face::from_slice(file, 0)?;
        face.set_variation(Tag::from_bytes(b"wght"), weight as f32);
        Some(face)
    }
}

struct Outline<'a> {
    commands: &'a mut Vec<f32>,
    x: f32,
    y: f32,
    scale: f32,
    pen: (f32, f32),
}

impl Outline<'_> {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.scale, self.y - y * self.scale)
    }
}

impl OutlineBuilder for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let to = self.at(x, y);
        self.pen = (x, y);
        PathSegment::Move(to.0, to.1).push_to(self.commands);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let to = self.at(x, y);
        self.pen = (x, y);
        PathSegment::Line(to.0, to.1).push_to(self.commands);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let toward = |from: f32, to: f32| from + (to - from) * 2.0 / 3.0;
        let (px, py) = self.pen;
        self.curve_to(
            toward(px, cx),
            toward(py, cy),
            toward(x, cx),
            toward(y, cy),
            x,
            y,
        );
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        let (a, b, to) = (self.at(ax, ay), self.at(bx, by), self.at(x, y));
        self.pen = (x, y);
        PathSegment::Cubic(a.0, a.1, b.0, b.1, to.0, to.1).push_to(self.commands);
    }
    fn close(&mut self) {
        PathSegment::Close.push_to(self.commands);
    }
}

impl TextShaper for Shaper {
    fn shape(
        &mut self,
        text: &str,
        font: &SvgFont<'_>,
        letter_spacing: f32,
        word_spacing: f32,
    ) -> SvgTextRun {
        let first = path_of(font.families, font.weight, font.italic);
        let mut faces: Vec<Face> = self.face(&first, font.weight).into_iter().collect();
        let lacks = |face: &Face| {
            text.chars()
                .any(|c| !c.is_whitespace() && face.glyph_index(c).is_none())
        };
        if faces.first().is_none_or(lacks) {
            faces.extend(
                FALLBACKS
                    .iter()
                    .filter_map(|path| self.face(path, font.weight)),
            );
        }
        let Some(main) = faces
            .first()
            .filter(|_| font.size > 0.0 && !text.is_empty())
        else {
            return SvgTextRun::default();
        };
        let scale_of = |face: &Face<'_>| font.size / face.units_per_em().max(1) as f32;
        let face_for = |ch: char| {
            faces
                .iter()
                .position(|f| f.glyph_index(ch).is_some())
                .unwrap_or(0)
        };
        let mut run = SvgTextRun {
            ascent: main.ascender() as f32 * scale_of(main),
            descent: -main.descender() as f32 * scale_of(main),
            x_height: main
                .x_height()
                .map_or(font.size / 2.0, |x| x as f32 * scale_of(main)),
            ..SvgTextRun::default()
        };
        let mut start = 0;
        while let Some(ch) = text[start..].chars().next() {
            let at = face_for(ch);
            let end = text[start..]
                .char_indices()
                .find(|(_, c)| !c.is_whitespace() && face_for(*c) != at)
                .map_or(text.len(), |(i, _)| start + i);
            let (face, part) = (&faces[at], &text[start..end]);
            let scale = scale_of(face);
            let mut buffer = UnicodeBuffer::new();
            buffer.push_str(part);
            let glyphs = rustybuzz::shape(face, &[], buffer);
            let (infos, places) = (glyphs.glyph_infos(), glyphs.glyph_positions());
            for (i, (info, place)) in infos.iter().zip(places).enumerate() {
                let mut outline = Outline {
                    commands: &mut run.commands,
                    x: run.advance + place.x_offset as f32 * scale,
                    y: -place.y_offset as f32 * scale,
                    scale,
                    pen: (0.0, 0.0),
                };
                face.outline_glyph(GlyphId(info.glyph_id as u16), &mut outline);
                run.advance += place.x_advance as f32 * scale;
                // Spacing goes after each cluster, as browsers do.
                if infos
                    .get(i + 1)
                    .is_none_or(|next| next.cluster != info.cluster)
                {
                    let is_space = part[info.cluster as usize..].starts_with([' ', '\u{a0}']);
                    run.advance += letter_spacing + if is_space { word_spacing } else { 0.0 };
                }
            }
            start = end;
        }
        run
    }
}
