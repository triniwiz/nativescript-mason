//! An [`SvgDocument`] as the buffer the platforms decode (svg-buffer.schema).

use super::model::*;
use crate::css::svg_keys::{align, cap, header, join, op, paint, spread};

/// Encodes `doc` as svg-buffer.schema: the header, then the root op list.
pub fn encode_document(doc: &SvgDocument) -> Vec<u8> {
    let mut out = vec![0u8; header::STRIDE];
    let put_f32 = |out: &mut Vec<u8>, at: usize, v: f32| out[at..at + 4].copy_from_slice(&v.to_le_bytes());
    put_f32(&mut out, header::WIDTH, doc.width);
    put_f32(&mut out, header::HEIGHT, doc.height);
    if let Some(vb) = doc.view_box {
        put_f32(&mut out, header::VIEWBOX_X, vb[0]);
        put_f32(&mut out, header::VIEWBOX_Y, vb[1]);
        put_f32(&mut out, header::VIEWBOX_WIDTH, vb[2]);
        put_f32(&mut out, header::VIEWBOX_HEIGHT, vb[3]);
        out[header::HAS_VIEWBOX] = 1;
    }
    out[header::ALIGN_X] = align_byte(doc.align_x);
    out[header::ALIGN_Y] = align_byte(doc.align_y);
    out[header::SLICE] = doc.slice as u8;
    out[header::USES_CURRENT_COLOR] = doc.uses_current_color as u8;
    let mut w = Writer(out);
    w.ops(&doc.ops);
    w.0
}

fn align_byte(v: Option<i8>) -> u8 {
    v.unwrap_or(align::NONE as i8) as u8
}

struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }

    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    fn floats(&mut self, v: &[f32]) {
        self.0.reserve(v.len() * 4);
        for x in v {
            self.f32(*x);
        }
    }

    fn path(&mut self, commands: &[f32]) {
        self.u32(commands.len() as u32);
        self.floats(commands);
    }

    fn ops(&mut self, ops: &[SvgOp]) {
        self.u32(ops.len() as u32);
        for o in ops {
            match o {
                SvgOp::Shape(s) => {
                    self.u8(op::SHAPE);
                    self.shape(s);
                }
                SvgOp::BeginGroup(opacity) => {
                    self.u8(op::BEGIN_GROUP);
                    self.f32(*opacity);
                }
                SvgOp::EndGroup => self.u8(op::END_GROUP),
                SvgOp::BeginClip(clip) => {
                    self.u8(op::BEGIN_CLIP);
                    self.clip(clip);
                }
                SvgOp::EndClip => self.u8(op::END_CLIP),
                SvgOp::Image(image) => {
                    self.u8(op::IMAGE);
                    self.image(image);
                }
                SvgOp::Masked { mask, content } => {
                    self.u8(op::MASKED);
                    self.ops(&mask.ops);
                    self.clip(&mask.region);
                    self.u8(mask.luminance as u8);
                    self.ops(content);
                }
            }
        }
    }

    fn shape(&mut self, s: &SvgShape) {
        self.path(&s.commands);
        self.floats(&s.transform);
        self.paint(&s.fill);
        self.f32(s.fill_opacity);
        self.u8(s.even_odd as u8);
        self.paint(&s.stroke);
        self.f32(s.stroke_opacity);
        self.f32(s.stroke_width);
        self.u8(match s.line_cap {
            SvgLineCap::Butt => cap::BUTT,
            SvgLineCap::Round => cap::ROUND,
            SvgLineCap::Square => cap::SQUARE,
        });
        self.u8(match s.line_join {
            SvgLineJoin::Miter => join::MITER,
            SvgLineJoin::Round => join::ROUND,
            SvgLineJoin::Bevel => join::BEVEL,
        });
        self.f32(s.miter_limit);
        let dashes = s.dash_array.as_deref().unwrap_or(&[]);
        self.u32(dashes.len() as u32);
        self.floats(dashes);
        self.f32(s.dash_offset);
    }

    fn clip(&mut self, clip: &SvgClip) {
        self.u32(clip.paths.len() as u32);
        for p in &clip.paths {
            self.path(&p.commands);
            self.floats(&p.transform);
            self.u8(p.even_odd as u8);
        }
    }

    fn paint(&mut self, p: &SvgPaint) {
        match p {
            SvgPaint::None => self.u8(paint::NONE),
            SvgPaint::CurrentColor => self.u8(paint::CURRENT_COLOR),
            SvgPaint::Color(argb) => {
                self.u8(paint::COLOR);
                self.u32(*argb);
            }
            SvgPaint::Gradient(g) => {
                self.u8(paint::GRADIENT);
                self.u8(g.radial as u8);
                self.floats(&[g.x1, g.y1, g.x2, g.y2, g.cx, g.cy, g.r, g.fx, g.fy]);
                self.u8(match g.spread {
                    SvgSpread::Pad => spread::PAD,
                    SvgSpread::Reflect => spread::REFLECT,
                    SvgSpread::Repeat => spread::REPEAT,
                });
                self.floats(&g.transform);
                self.u32(g.stops.len() as u32);
                for s in &g.stops {
                    self.f32(s.offset);
                    self.u32(s.argb);
                    self.u8(s.current_color as u8);
                }
            }
            SvgPaint::Pattern(p) => {
                self.u8(paint::PATTERN);
                self.f32(p.width);
                self.f32(p.height);
                self.floats(&p.transform);
                self.ops(&p.ops);
            }
        }
    }

    fn image(&mut self, i: &SvgImage) {
        let href = i.href.as_bytes();
        self.u32(href.len() as u32);
        self.0.extend_from_slice(href);
        self.f32(i.x);
        self.f32(i.y);
        self.f32(i.width.unwrap_or(f32::NAN));
        self.f32(i.height.unwrap_or(f32::NAN));
        self.u8(align_byte(i.align_x));
        self.u8(align_byte(i.align_y));
        self.u8(i.slice as u8);
        self.floats(&i.transform);
        self.f32(i.opacity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::svg::{parse_document, SvgFont, SvgTextRun, TextShaper};

    struct Boxes;
    impl TextShaper for Boxes {
        fn shape(&mut self, text: &str, font: &SvgFont<'_>, _: f32, _: f32) -> SvgTextRun {
            let w = text.chars().count() as f32 * font.size * 0.5;
            SvgTextRun { commands: vec![0.0, 0.0, 0.0, 1.0, w, 0.0, 4.0], advance: w, ascent: font.size * 0.8, descent: font.size * 0.2, x_height: font.size * 0.5 }
        }
    }

    // Walks the stream as the platform readers do; returns the ops read and where it stopped.
    struct Reader<'a>(&'a [u8], usize, usize);
    impl Reader<'_> {
        fn u8(&mut self) -> u8 {
            self.1 += 1;
            self.0[self.1 - 1]
        }
        fn u32(&mut self) -> u32 {
            self.1 += 4;
            u32::from_le_bytes(self.0[self.1 - 4..self.1].try_into().unwrap())
        }
        fn skip(&mut self, n: usize) {
            self.1 += n;
        }
        fn path(&mut self) {
            let n = self.u32() as usize;
            self.skip(n * 4);
        }
        fn clip(&mut self) {
            for _ in 0..self.u32() {
                self.path();
                self.skip(24 + 1);
            }
        }
        fn paint(&mut self) {
            match self.u8() {
                paint::COLOR => self.skip(4),
                paint::GRADIENT => {
                    self.skip(1 + 36 + 1 + 24);
                    let stops = self.u32() as usize;
                    self.skip(stops * 9);
                }
                paint::PATTERN => {
                    self.skip(8 + 24);
                    self.ops();
                }
                _ => {}
            }
        }
        fn ops(&mut self) {
            for _ in 0..self.u32() {
                self.2 += 1;
                match self.u8() {
                    op::SHAPE => {
                        self.path();
                        self.skip(24);
                        self.paint();
                        self.skip(5);
                        self.paint();
                        self.skip(4 + 4 + 2 + 4);
                        let dashes = self.u32() as usize;
                        self.skip(dashes * 4 + 4);
                    }
                    op::BEGIN_GROUP => self.skip(4),
                    op::BEGIN_CLIP => self.clip(),
                    op::IMAGE => {
                        let len = self.u32() as usize;
                        self.skip(len + 16 + 3 + 24 + 4);
                    }
                    op::MASKED => {
                        self.ops();
                        self.clip();
                        self.skip(1);
                        self.ops();
                    }
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn the_stream_matches_the_schema() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" preserveAspectRatio="none">
            <defs>
              <linearGradient id="g"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="currentColor"/></linearGradient>
              <pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse"><circle cx="5" cy="5" r="3"/></pattern>
              <clipPath id="c"><rect width="50" height="50"/></clipPath>
              <mask id="m"><rect width="100" height="100" fill="white"/></mask>
            </defs>
            <g opacity="0.5" clip-path="url(#c)">
              <rect width="40" height="40" fill="url(#g)" stroke="url(#p)" stroke-dasharray="2 1"/>
              <image href="a.png" x="1" y="2" width="10"/>
            </g>
            <circle cx="50" cy="50" r="10" mask="url(#m)"/>
            <text x="10" y="90">Hi</text>
          </svg>"##;
        let doc = parse_document(svg, &mut Boxes).unwrap();
        let bytes = encode_document(&doc);
        assert_eq!(bytes[header::ALIGN_X], align::NONE);
        assert_eq!(bytes[header::USES_CURRENT_COLOR], 1);
        let mut r = Reader(&bytes, header::STRIDE, 0);
        r.ops();
        assert_eq!(r.1, bytes.len(), "the readers consume the whole buffer");
        assert!(r.2 >= 8, "every op kind is present, read {} ops", r.2);
    }
}
