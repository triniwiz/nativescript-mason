//! Backgrounds parsed by mason-core, turned into paint.rs layers.

use crate::css::{self, Layer, LayerSize, Stop};
use mason_core::css::background::{
    BackgroundStyle, BgBox, BgSize, Gradient, Image, PosAxis, Position, RadialExtent, RadialSize, Repeat,
};
use mason_core::css::color::CssColor;
use mason_core::css::length::{Len, LenUnit};

const ROOT_FONT_SIZE: f32 = 16.0;

thread_local! {
    static APP_FOLDER: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

pub fn set_app_folder(path: &str) {
    APP_FOLDER.with(|f| *f.borrow_mut() = path.trim_end_matches('/').to_string());
}

fn image_source(src: &str) -> String {
    match src.strip_prefix("~/") {
        Some(rest) => APP_FOLDER.with(|f| format!("{}/{}", f.borrow(), rest)),
        None => src.to_string(),
    }
}

/// CSS px for a non-percent length.
pub fn len_px(l: &Len, viewport: (f32, f32)) -> f32 {
    let (vw, vh) = viewport;
    match l.unit {
        LenUnit::Px | LenUnit::Dppx | LenUnit::Percent => l.value,
        LenUnit::Em | LenUnit::Rem => l.value * ROOT_FONT_SIZE,
        LenUnit::Vw => l.value / 100.0 * vw,
        LenUnit::Vh => l.value / 100.0 * vh,
        LenUnit::Vmin => l.value / 100.0 * vw.min(vh),
        LenUnit::Vmax => l.value / 100.0 * vw.max(vh),
    }
}

pub fn to_len(l: &Len, viewport: (f32, f32)) -> css::Len {
    if l.is_percent() {
        css::Len { px: 0.0, pct: l.value * 100.0 }
    } else {
        css::Len { px: len_px(l, viewport), pct: 0.0 }
    }
}

pub fn axis(a: &PosAxis, viewport: (f32, f32)) -> css::Len {
    css::Len { px: len_px(&a.offset, viewport), pct: a.fraction * 100.0 }
}

fn box_code(b: BgBox) -> u8 {
    match b {
        BgBox::BorderBox => 0,
        BgBox::PaddingBox => 1,
        BgBox::ContentBox => 2,
        BgBox::Text => 4,
        BgBox::NoClip => 3,
    }
}

/// One core layer as a painter layer; `none` has no image.
pub fn layer_of(
    image: &Image,
    position: &Position,
    size: &BgSize,
    repeat: &Repeat,
    origin: BgBox,
    clip: BgBox,
    viewport: (f32, f32),
) -> Layer {
    Layer {
        image: match image {
            Image::None => None,
            Image::Url(src) => Some(css::Image::Url { src: image_source(src) }),
            Image::Gradient(g) => Some(css::Image::Gradient(g.clone())),
        },
        size: match size {
            BgSize::Auto => LayerSize::Auto,
            BgSize::Cover => LayerSize::Cover,
            BgSize::Contain => LayerSize::Contain,
            BgSize::Explicit(w, h) => LayerSize::Explicit(w.map(|w| to_len(&w, viewport)), h.map(|h| to_len(&h, viewport))),
        },
        position: (axis(&position.x, viewport), axis(&position.y, viewport)),
        repeat: (repeat.x as u8, repeat.y as u8),
        origin: box_code(origin),
        clip: box_code(clip),
        blend: 0,
    }
}

pub fn layers(bg: &BackgroundStyle, viewport: (f32, f32)) -> Vec<Layer> {
    if bg.is_initial() {
        return Vec::new();
    }
    (0..bg.layer_count())
        .filter_map(|i| {
            let l = bg.layer(i);
            if matches!(l.image, Image::None) {
                return None;
            }
            Some(Layer { blend: l.blend, ..layer_of(l.image, &l.position, &l.size, &l.repeat, l.origin, l.clip, viewport) })
        })
        .collect()
}

/// CSS stop position fix-up.
fn fix_positions(given: &[Option<f32>]) -> Vec<f32> {
    let n = given.len();
    let mut out = vec![0.0; n];
    let mut anchor: Option<usize> = None;
    for i in 0..n {
        let Some(mut pos) = given[i].or(if i == 0 {
            Some(0.0)
        } else if i + 1 == n {
            Some(1.0)
        } else {
            None
        }) else {
            continue;
        };
        if let Some(a) = anchor {
            pos = pos.max(out[a]);
            for k in a + 1..i {
                out[k] = out[a] + (pos - out[a]) * (k - a) as f32 / (i - a) as f32;
            }
        }
        out[i] = pos;
        anchor = Some(i);
    }
    out
}

fn lerp_argb(a: u32, b: u32, w: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 0xff) as f32, ((b >> s) & 0xff) as f32);
        ((x + (y - x) * w).round().clamp(0.0, 255.0) as u32) << s
    };
    ch(24) | ch(16) | ch(8) | ch(0)
}

const HINT_SAMPLES: usize = 16;

/// Stop offsets along a `length` px line (0 for conic), hints expanded.
pub fn resolve_stops(g: &Gradient, length: f32, current: u32, viewport: (f32, f32)) -> Vec<Stop> {
    let fraction = |l: &Len| -> Option<f32> {
        if l.is_percent() {
            Some(l.value)
        } else if length > 0.0 {
            Some(len_px(l, viewport) / length)
        } else if l.value == 0.0 {
            Some(0.0)
        } else {
            None
        }
    };
    let mut colors = Vec::new();
    let mut given = Vec::new();
    let mut hints: Vec<Option<f32>> = Vec::new();
    for s in &g.stops {
        let pos = s.pos.as_ref().and_then(fraction);
        if s.hint {
            if let Some(last) = hints.last_mut() {
                *last = pos;
            }
            continue;
        }
        colors.push(match s.color {
            CssColor::CurrentColor => current,
            c => c.argb(),
        });
        given.push(pos);
        hints.push(None);
    }
    let positions = fix_positions(&given);
    let mut out = Vec::with_capacity(colors.len());
    for i in 0..colors.len() {
        out.push(Stop { offset: positions[i], argb: colors[i] });
        let (Some(h), true) = (hints[i], i + 1 < colors.len()) else { continue };
        let (a, b) = (positions[i], positions[i + 1]);
        if b - a <= 1e-6 {
            continue;
        }
        let hint = (h.clamp(a, b) - a) / (b - a);
        if (hint - 0.5).abs() < 1e-3 {
            continue;
        }
        if hint <= 0.0 || hint >= 1.0 {
            let (offset, argb) = if hint <= 0.0 { (a, colors[i + 1]) } else { (b, colors[i]) };
            out.push(Stop { offset, argb });
            continue;
        }
        let exponent = 0.5f32.ln() / hint.ln();
        let samples = if length > 0.0 {
            (((b - a) * length / 2.0) as usize).clamp(2, HINT_SAMPLES)
        } else {
            HINT_SAMPLES
        };
        for k in 1..samples {
            let t = k as f32 / samples as f32;
            out.push(Stop {
                offset: a + (b - a) * t,
                argb: lerp_argb(colors[i], colors[i + 1], t.powf(exponent)),
            });
        }
    }
    out
}

pub fn point(x: &PosAxis, y: &PosAxis, w: f32, h: f32, viewport: (f32, f32)) -> (f32, f32) {
    (
        x.fraction * w + len_px(&x.offset, viewport),
        y.fraction * h + len_px(&y.offset, viewport),
    )
}

/// The ending shape's radii, per CSS Images 3.
pub fn radii(g: &Gradient, cx: f32, cy: f32, w: f32, h: f32, viewport: (f32, f32)) -> (f32, f32) {
    let circle = g.shape == mason_core::css::background::RadialShape::Circle;
    let resolve = |l: &Len, basis: f32| if l.is_percent() { l.value * basis } else { len_px(l, viewport) };
    let (rx, ry) = match g.size {
        RadialSize::Lengths(a, b) => {
            let rx = resolve(&a, w);
            (rx, if circle { rx } else { resolve(&b, h) })
        }
        RadialSize::Extent(e) => {
            let closest = matches!(e, RadialExtent::ClosestSide | RadialExtent::ClosestCorner);
            let corner = matches!(e, RadialExtent::ClosestCorner | RadialExtent::FarthestCorner);
            let pick = |a: f32, b: f32| if closest { a.min(b) } else { a.max(b) };
            let (sx, sy) = (pick(cx, w - cx), pick(cy, h - cy));
            match (circle, corner) {
                (true, true) => (sx.hypot(sy), sx.hypot(sy)),
                (true, false) => (pick(sx, sy), pick(sx, sy)),
                (false, true) => (sx * std::f32::consts::SQRT_2, sy * std::f32::consts::SQRT_2),
                (false, false) => (sx, sy),
            }
        }
    };
    (rx.max(0.01), ry.max(0.01))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mason_core::css::background::{parse_single_image, BgProperty};

    fn gradient(css: &str) -> Gradient {
        match parse_single_image(css).unwrap() {
            Image::Gradient(g) => *g,
            _ => panic!(),
        }
    }

    #[test]
    fn stops_fix_up_and_lengths() {
        let s = resolve_stops(&gradient("linear-gradient(red 0 20px, blue 20px 40px)"), 100.0, 0, (0.0, 0.0));
        let offsets: Vec<f32> = s.iter().map(|s| s.offset).collect();
        assert_eq!(offsets, [0.0, 0.2, 0.2, 0.4]);
        let s = resolve_stops(&gradient("linear-gradient(red 50%, blue 20%, green)"), 0.0, 0, (0.0, 0.0));
        assert_eq!(s.iter().map(|s| s.offset).collect::<Vec<_>>(), [0.5, 0.5, 1.0]);
    }

    #[test]
    fn hint_moves_the_midpoint() {
        let s = resolve_stops(&gradient("linear-gradient(rgb(255, 0, 0), 25%, rgb(0, 0, 255))"), 100.0, 0, (0.0, 0.0));
        let mid = s.iter().find(|s| (s.offset - 0.25).abs() < 1e-6).unwrap();
        assert!((((mid.argb >> 16) & 0xff) as i32 - 128).abs() <= 2);
        let edge = resolve_stops(&gradient("linear-gradient(red 50%, 10%, blue)"), 100.0, 0, (0.0, 0.0));
        assert_eq!(edge.len(), 3, "a hint before its stop is a hard edge");
    }

    #[test]
    fn current_color() {
        let s = resolve_stops(&gradient("linear-gradient(currentColor, blue)"), 100.0, 0xff00ff00, (0.0, 0.0));
        assert_eq!(s[0].argb, 0xff00ff00);
    }

    #[test]
    fn radial_shapes() {
        let g = gradient("radial-gradient(red, blue)");
        let (rx, ry) = radii(&g, 50.0, 25.0, 100.0, 50.0, (0.0, 0.0));
        assert!((rx - 50.0 * std::f32::consts::SQRT_2).abs() < 1e-3 && (ry - 25.0 * std::f32::consts::SQRT_2).abs() < 1e-3);
        let g = gradient("radial-gradient(circle closest-side at 20% 20%, red, blue)");
        assert_eq!(radii(&g, 20.0, 10.0, 100.0, 50.0, (0.0, 0.0)), (10.0, 10.0));
        let g = gradient("radial-gradient(40px 20%, red, blue)");
        assert_eq!(radii(&g, 50.0, 25.0, 100.0, 50.0, (0.0, 0.0)), (40.0, 10.0));
    }

    #[test]
    fn layers_from_the_shorthand() {
        let mut bg = BackgroundStyle::default();
        bg.set(BgProperty::Shorthand, "url(a.png) no-repeat right 10px top / 50% 2em, none, linear-gradient(red, blue) content-box text").unwrap();
        let l = layers(&bg, (400.0, 800.0));
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].repeat, (1, 1));
        assert_eq!((l[0].position.0.px, l[0].position.0.pct), (-10.0, 100.0));
        assert!(matches!(l[0].size, LayerSize::Explicit(Some(w), Some(h)) if w.pct == 50.0 && h.px == 32.0));
        assert_eq!((l[1].origin, l[1].clip), (2, 4));
    }

    #[test]
    fn app_relative_urls() {
        set_app_folder("/opt/app/");
        let mut bg = BackgroundStyle::default();
        bg.set(BgProperty::Image, "url(~/images/a.png), url(/abs/b.png)").unwrap();
        let l = layers(&bg, (0.0, 0.0));
        assert!(matches!(&l[0].image, Some(css::Image::Url { src }) if src == "/opt/app/images/a.png"));
        assert!(matches!(&l[1].image, Some(css::Image::Url { src }) if src == "/abs/b.png"));
    }

    /// Paints `css` into a `w` x `h` texture through paint.rs; needs a display.
    fn render(css: &str, w: i32, h: i32) -> Vec<u8> {
        use gtk::prelude::*;
        let el = crate::element::Element::new(crate::element::Kind::View);
        let image = match parse_single_image(css).unwrap() {
            Image::Gradient(g) => css::Image::Gradient(g),
            _ => panic!(),
        };
        let snapshot = gtk::Snapshot::new();
        let rect = gtk::graphene::Rect::new(0.0, 0.0, w as f32, h as f32);
        crate::paint::draw_image(&el, &snapshot, &image, rect, 2, (1, 1));
        let node = snapshot.to_node().expect("node");
        let renderer = gtk::gsk::CairoRenderer::new();
        renderer.realize(None::<&gtk::gdk::Surface>).expect("realize");
        let texture = renderer.render_texture(&node, Some(&rect));
        renderer.unrealize();
        let mut out = vec![0u8; (w * h * 4) as usize];
        texture.download(&mut out, (w * 4) as usize);
        out
    }

    /// (r, g, b) at a pixel; GDK downloads premultiplied BGRA on little-endian.
    fn px(buf: &[u8], w: i32, x: i32, y: i32) -> (i32, i32, i32) {
        let i = ((y * w + x) * 4) as usize;
        (buf[i + 2] as i32, buf[i + 1] as i32, buf[i] as i32)
    }

    #[test]
    fn paints_gradients() {
        crate::gtk_test::on_gtk(|| {
            let (w, h) = (400, 20);
            let b = render("linear-gradient(to right, rgb(255, 0, 0), 25%, rgb(0, 0, 255))", w, h);
            let (r, _, bl) = px(&b, w, w / 4, 10);
            assert!((r - 128).abs() <= 8 && (bl - 128).abs() <= 8, "hint midpoint {r} {bl}");
            assert!(px(&b, w, w / 2, 10).2 > 170);

            let (w, h) = (400, 200);
            let b = render("linear-gradient(to bottom right, rgb(255, 0, 0), rgb(0, 0, 255))", w, h);
            let (r, _, bl) = px(&b, w, w - 1, 0);
            assert!((r - 128).abs() <= 8 && (bl - 128).abs() <= 8, "corner keyword halfway {r} {bl}");

            let (w, h) = (200, 100);
            let b = render("radial-gradient(closest-side, rgb(255, 0, 0) 0 90%, rgb(0, 0, 255) 90%)", w, h);
            assert!(px(&b, w, 185, 50).0 > 200, "inside on the long axis");
            assert!(px(&b, w, 100, 2).2 > 200, "outside on the short axis");
            let b = render("conic-gradient(from 90deg, rgb(255, 0, 0) 0 50%, rgb(0, 0, 255) 50%)", w, h);
            assert!(px(&b, w, 100, 90).0 > 200, "below the centre is the first half from 90deg");
            assert!(px(&b, w, 100, 10).2 > 200, "above the centre is the second half");
        });
    }
}
