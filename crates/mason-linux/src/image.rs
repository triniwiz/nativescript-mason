//! Image elements and the texture cache; remote URLs are fetched by JS.

use crate::element::Element;
#[cfg(feature = "images")]
use crate::engine::{self, mason};
#[cfg(feature = "images")]
use crate::paint::{fit_rect, BoxGeometry};
#[cfg(feature = "images")]
use gtk::glib::translate::*;
use gtk::prelude::*;
use gtk::{gdk, gdk_pixbuf, glib};
#[cfg(feature = "images")]
use gtk::graphene;
#[cfg(feature = "images")]
use mason_core::style::StyleKeys;
use mason_core::svg::SvgDocument;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_char, CString};
use std::rc::Rc;

#[cfg(feature = "images")]
#[derive(Default)]
pub struct ImageState {
    pub src: String,
}

/// A decoded image: the texture at its intrinsic size, and for SVG the document to draw at others.
#[derive(Clone)]
pub(crate) struct Loaded {
    pub texture: gdk::Texture,
    svg: Option<Rc<SvgSource>>,
}

/// An SVG image and its latest renders, keyed by px size and currentColor.
struct SvgSource {
    doc: SvgDocument,
    renders: RefCell<Vec<((i32, i32, u32), gdk::Texture)>>,
}

enum Entry {
    Ready(Loaded),
    Loading(Vec<glib::WeakRef<gtk::Widget>>),
    Failed,
}

pub type UrlLoader = extern "C" fn(*const c_char);

thread_local! {
    static CACHE: RefCell<HashMap<String, Entry>> = RefCell::new(HashMap::new());
    static LOADER: Cell<Option<UrlLoader>> = const { Cell::new(None) };
}

pub fn set_loader(loader: Option<UrlLoader>) {
    LOADER.with(|l| l.set(loader));
}

pub(crate) fn decode_data_uri(src: &str) -> Option<glib::Bytes> {
    let (meta, data) = src.strip_prefix("data:")?.split_once(',')?;
    if meta.ends_with(";base64") {
        Some(glib::Bytes::from_owned(glib::base64_decode(data)))
    } else {
        let decoded = glib::Uri::unescape_string(data, None::<&str>)
            .map(|s| s.to_string())
            .unwrap_or_else(|| data.to_string());
        Some(glib::Bytes::from_owned(decoded.into_bytes()))
    }
}

/// Images whose declared size is over this many pixels aren't decoded (4 bytes each).
const MAX_PIXELS: i64 = 1 << 26;
/// Encoded image files over this are refused.
const MAX_FILE_BYTES: u64 = 128 << 20;
/// Renders of one SVG kept for the sizes and colors it was last drawn at.
const MAX_SVG_RENDERS: usize = 4;

fn fits(w: i32, h: i32) -> bool {
    w > 0 && h > 0 && w as i64 * h as i64 <= MAX_PIXELS
}

/// The size an encoded image declares, read without decoding its pixels; None when gdk-pixbuf
/// doesn't know the format.
fn declared_size(bytes: &[u8]) -> Option<(i32, i32)> {
    let loader = gdk_pixbuf::PixbufLoader::new();
    let size = Rc::new(Cell::new(None));
    let seen = size.clone();
    loader.connect_size_prepared(move |loader, w, h| {
        seen.set(Some((w, h)));
        // 0x0 stops the loader before it allocates (as gdk_pixbuf_get_file_info does)
        loader.set_size(0, 0);
    });
    for chunk in bytes.chunks(64 << 10) {
        if loader.write(chunk).is_err() || size.get().is_some() {
            break;
        }
    }
    let _ = loader.close();
    size.get()
}

/// SVG documents are drawn by svg.rs, other formats decoded by gdk-pixbuf.
pub(crate) fn decode(bytes: &glib::Bytes) -> Option<Loaded> {
    if crate::svg::is_svg(bytes) {
        let doc = crate::svg::parse(bytes)?;
        let (w, h) = crate::svg::pixel_size(&doc);
        if !fits(w, h) {
            return None;
        }
        let texture = crate::svg::texture(&doc, w, h, crate::svg::DEFAULT_COLOR)?;
        let svg = Some(Rc::new(SvgSource { doc, renders: RefCell::new(Vec::new()) }));
        return Some(Loaded { texture, svg });
    }
    if declared_size(bytes).is_some_and(|(w, h)| !fits(w, h)) {
        return None;
    }
    let texture = gdk::Texture::from_bytes(bytes).ok()?;
    Some(Loaded { texture, svg: None })
}

/// A local image: an absolute path to a regular file (not one relative to the CWD, nor a device
/// or FIFO that never ends).
fn read_file(path: &str) -> Option<glib::Bytes> {
    let path = std::path::Path::new(path);
    if !path.is_absolute() {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    std::io::Read::read_to_end(&mut std::io::Read::take(file, MAX_FILE_BYTES), &mut bytes).ok()?;
    Some(glib::Bytes::from_owned(bytes))
}

fn load_now(src: &str) -> Option<Result<Loaded, ()>> {
    if src.starts_with("data:") {
        return Some(decode_data_uri(src).and_then(|b| decode(&b)).ok_or(()));
    }
    if src.starts_with("http://") || src.starts_with("https://") {
        return None;
    }
    let path = src.strip_prefix("file://").unwrap_or(src);
    Some(read_file(path).and_then(|b| decode(&b)).ok_or(()))
}

/// The texture for `src` at its intrinsic size, or None while it loads; `waiter` is laid out
/// again when it arrives.
pub fn texture_for(src: &str, waiter: &gtk::Widget) -> Option<gdk::Texture> {
    loaded_for(src, waiter).map(|l| l.texture)
}

/// `src` for `el` to draw over `w` x `h` device px: an SVG is drawn at that size with the
/// element's color as currentColor, other images come as decoded.
pub fn texture_at(src: &str, el: &Element, w: f32, h: f32) -> Option<gdk::Texture> {
    let loaded = loaded_for(src, el.upcast_ref())?;
    let Some(svg) = &loaded.svg else { return Some(loaded.texture) };
    let (pw, ph) = (w.round() as i32, h.round() as i32);
    let color = if svg.doc.uses_current_color {
        crate::paint::current_color(el)
    } else {
        crate::svg::DEFAULT_COLOR
    };
    let intrinsic = (loaded.texture.width(), loaded.texture.height());
    if !fits(pw, ph) || ((pw, ph) == intrinsic && color == crate::svg::DEFAULT_COLOR) {
        return Some(loaded.texture);
    }
    let key = (pw, ph, color);
    let mut renders = svg.renders.borrow_mut();
    if let Some(i) = renders.iter().position(|(k, _)| *k == key) {
        let hit = renders.remove(i);
        renders.insert(0, hit.clone());
        return Some(hit.1);
    }
    let Some(texture) = crate::svg::texture(&svg.doc, pw, ph, color) else { return Some(loaded.texture) };
    renders.insert(0, (key, texture.clone()));
    renders.truncate(MAX_SVG_RENDERS);
    Some(texture)
}

fn loaded_for(src: &str, waiter: &gtk::Widget) -> Option<Loaded> {
    if src.is_empty() {
        return None;
    }
    let cached = CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        match cache.get_mut(src) {
            Some(Entry::Ready(t)) => Some(Some(t.clone())),
            Some(Entry::Loading(waiters)) => {
                waiters.push(waiter.downgrade());
                Some(None)
            }
            Some(Entry::Failed) => Some(None),
            None => None,
        }
    });
    if let Some(result) = cached {
        return result;
    }
    match load_now(src) {
        Some(Ok(loaded)) => {
            CACHE.with(|c| {
                c.borrow_mut()
                    .insert(src.to_string(), Entry::Ready(loaded.clone()))
            });
            Some(loaded)
        }
        Some(Err(())) => {
            CACHE.with(|c| c.borrow_mut().insert(src.to_string(), Entry::Failed));
            None
        }
        None => {
            CACHE.with(|c| {
                c.borrow_mut()
                    .insert(src.to_string(), Entry::Loading(vec![waiter.downgrade()]))
            });
            match LOADER.with(|l| l.get()) {
                Some(loader) => {
                    let url = CString::new(src).unwrap_or_default();
                    loader(url.as_ptr());
                }
                None => {
                    CACHE.with(|c| c.borrow_mut().insert(src.to_string(), Entry::Failed));
                }
            }
            None
        }
    }
}

/// Bytes JS fetched for `src` (empty when the fetch failed).
pub fn texture_loaded(src: &str, bytes: &[u8]) {
    let loaded = if bytes.is_empty() {
        None
    } else {
        decode(&glib::Bytes::from(bytes))
    };
    let waiters = CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        let entry = match loaded {
            Some(l) => Entry::Ready(l),
            None => Entry::Failed,
        };
        match cache.insert(src.to_string(), entry) {
            Some(Entry::Loading(w)) => w,
            _ => Vec::new(),
        }
    });
    for w in waiters.into_iter().filter_map(|w| w.upgrade()) {
        #[cfg(feature = "images")]
        if let Ok(el) = w.clone().downcast::<Element>() {
            if el.kind() == crate::element::Kind::Image {
                if let Some(node) = el.try_node() {
                    mason().mark_dirty(node.id());
                }
                el.invalidate_layout();
            }
        }
        w.queue_draw();
    }
}

#[cfg(feature = "images")]
pub fn init(el: &Element) {
    el.image_state_mut().replace(ImageState::default());
    let node = el.node();
    mason().set_measure(node.id(), Some(measure), el.as_ptr() as *mut _);
}

#[cfg(feature = "images")]
pub fn set_source(el: &Element, src: &str) {
    if let Some(state) = el.image_state_mut().as_mut() {
        if state.src == src {
            return;
        }
        state.src = src.to_string();
    }
    if let Some(node) = el.try_node() {
        mason().mark_dirty(node.id());
    }
    el.invalidate_layout();
    el.queue_draw();
}

#[cfg(feature = "images")]
pub fn source(el: &Element) -> String {
    el.image_state()
        .as_ref()
        .map(|s| s.src.clone())
        .unwrap_or_default()
}

#[cfg(feature = "images")]
fn natural(el: &Element) -> Option<(f32, f32)> {
    let src = source(el);
    texture_for(&src, el.upcast_ref()).map(|t| (t.width() as f32, t.height() as f32))
}

#[cfg(feature = "images")]
extern "C" fn measure(data: *const std::ffi::c_void, kw: f32, kh: f32, _aw: f32, _ah: f32) -> i64 {
    let widget: gtk::Widget = unsafe { from_glib_none(data as *mut gtk::ffi::GtkWidget) };
    let Ok(el) = widget.downcast::<Element>() else {
        return engine::pack(0.0, 0.0);
    };
    let (iw, ih) = natural(&el).unwrap_or((0.0, 0.0));
    let (w, h) = match (kw.is_nan(), kh.is_nan()) {
        (false, false) => (kw, kh),
        (false, true) => (kw, if iw > 0.0 { kw * ih / iw } else { 0.0 }),
        (true, false) => (if ih > 0.0 { kh * iw / ih } else { 0.0 }, kh),
        _ => (iw, ih),
    };
    engine::pack(w, h)
}

#[cfg(feature = "images")]
pub fn snapshot(el: &Element, s: &gtk::Snapshot, g: &BoxGeometry) {
    let src = source(el);
    let Some(texture) = texture_for(&src, el.upcast_ref()) else {
        return;
    };
    let content = g.content_box();
    let rect = content.bounds().clone();
    let style = el.style();
    let fit = style.u8(StyleKeys::OBJECT_FIT) as i32;
    // object-position: a percentage of the free space, or px from the start edge
    let pos = |ty: StyleKeys, val: StyleKeys| -> Option<(bool, f32)> {
        (style.u8(StyleKeys::OBJECT_POSITION_STATE) != 0).then(|| (style.u8(ty) == 1, style.f32(val)))
    };
    let dest = fit_rect(
        fit,
        (1, 1),
        texture.width() as f32,
        texture.height() as f32,
        rect,
    );
    let dest = match (
        pos(
            StyleKeys::OBJECT_POSITION_X_TYPE,
            StyleKeys::OBJECT_POSITION_X_VALUE,
        ),
        pos(
            StyleKeys::OBJECT_POSITION_Y_TYPE,
            StyleKeys::OBJECT_POSITION_Y_VALUE,
        ),
    ) {
        (Some(x), Some(y)) => place_object(&dest, &rect, x, y),
        _ => dest,
    };
    let scale = el.scale_factor().max(1) as f32;
    let texture = texture_at(&src, el, dest.width() * scale, dest.height() * scale).unwrap_or(texture);
    s.push_rounded_clip(&content);
    s.append_texture(&texture, &dest);
    s.pop();
}

/// `dest` moved to an object-position: per axis a percentage of the free space, or px from the start edge.
#[cfg(feature = "images")]
fn place_object(dest: &graphene::Rect, rect: &graphene::Rect, x: (bool, f32), y: (bool, f32)) -> graphene::Rect {
    let place = |(percent, v): (bool, f32), free: f32, start: f32| if percent { start + free * v / 100.0 } else { start + v };
    graphene::Rect::new(
        place(x, rect.width() - dest.width(), rect.x()),
        place(y, rect.height() - dest.height(), rect.y()),
        dest.width(),
        dest.height(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine;
    use gtk::graphene;
    use mason_core::style::StyleKeys;

    const PNG_1X1: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6,
        0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240,
        31, 0, 5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    // IHDR says 9000x9000 (324 MB decoded)
    const PNG_HUGE: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 35, 40, 0, 0, 35, 40,
        8, 6, 0, 0, 0, 109, 213, 114, 186, 0, 0, 0, 11, 73, 68, 65, 84, 120, 156, 99, 96, 64, 5, 0,
        0, 16, 0, 1, 57, 189, 143, 101, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];

    #[test]
    fn declared_sizes() {
        assert_eq!(declared_size(PNG_1X1), Some((1, 1)));
        assert_eq!(declared_size(PNG_HUGE), Some((9000, 9000)));
        assert_eq!(declared_size(b"not an image"), None);
        assert!(decode(&glib::Bytes::from_static(PNG_1X1)).is_some());
        assert!(decode(&glib::Bytes::from_static(PNG_HUGE)).is_none());
    }

    #[test]
    fn local_files() {
        assert!(read_file("relative.png").is_none(), "relative to the CWD");
        assert!(read_file("/dev/zero").is_none());
        assert!(read_file("/").is_none());
        let path = std::env::temp_dir().join(format!("mason-img-{}.png", std::process::id()));
        std::fs::write(&path, PNG_1X1).unwrap();
        assert!(load_now(&format!("file://{}", path.display()))
            .unwrap()
            .is_ok());
        let _ = std::fs::remove_file(&path);
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='20000' height='20000'/>";
        assert!(decode(&glib::Bytes::from_static(svg)).is_none(), "too large to draw");
    }

    #[test]
    fn svg_sources() {
        let uri = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 6 4' width='3'%3E%3Crect width='6' height='4' fill='red'/%3E%3C/svg%3E";
        let texture = load_now(uri).unwrap().unwrap().texture;
        assert_eq!((texture.width(), texture.height()), (3, 2));
        let mut pixels = [0u8; 24];
        texture.download(&mut pixels, 12);
        assert_eq!(u32::from_ne_bytes(pixels[..4].try_into().unwrap()), 0xffff_0000);
        let path = std::env::temp_dir().join(format!("mason-img-{}.svg", std::process::id()));
        std::fs::write(&path, "<?xml version='1.0'?>\n<svg xmlns='http://www.w3.org/2000/svg' width='5' height='7'/>").unwrap();
        let texture = load_now(&path.display().to_string()).unwrap().unwrap().texture;
        assert_eq!((texture.width(), texture.height()), (5, 7));
        let _ = std::fs::remove_file(&path);
        assert!(load_now("data:image/svg+xml,%3Csvg%3E").unwrap().is_err(), "no size");
    }

    #[test]
    fn svg_drawn_at_size() {
        crate::gtk_test::on_gtk(|| {
            let el = Element::new(crate::element::Kind::View);
            let style = engine::style_mut(&el.node());
            style[StyleKeys::FONT_COLOR_STATE as usize] = 1;
            let at = StyleKeys::FONT_COLOR as usize;
            style[at..at + 4].copy_from_slice(&0xff00_ff00u32.to_le_bytes());
            let uri = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 2 2'%3E%3Crect width='2' height='2' fill='currentColor'/%3E%3C/svg%3E";
            let w = el.upcast_ref::<gtk::Widget>();
            let texture = texture_at(uri, &el, 30.0, 20.0).unwrap();
            assert_eq!((texture.width(), texture.height()), (30, 20));
            let mut pixels = vec![0u8; 30 * 20 * 4];
            texture.download(&mut pixels, 30 * 4);
            let at = |x: usize, y: usize| u32::from_ne_bytes(pixels[(y * 30 + x) * 4..][..4].try_into().unwrap());
            // xMidYMid meet: a 20 px square in the middle, in the element's color.
            assert_eq!(at(15, 10), 0xff00_ff00);
            assert_eq!(at(2, 10), 0);
            assert_eq!(texture_for(uri, w).map(|t| (t.width(), t.height())), Some((2, 2)));
            let again = texture_at(uri, &el, 30.0, 20.0).unwrap();
            assert_eq!(again, texture, "reused");

            // A 2 px circle as a 40 px background is drawn at 40 px, not scaled up.
            let src = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 2 2'%3E%3Ccircle cx='1' cy='1' r='1'/%3E%3C/svg%3E";
            let image = crate::css::Image::Url { src: src.to_string() };
            let snapshot = gtk::Snapshot::new();
            let rect = graphene::Rect::new(0.0, 0.0, 40.0, 40.0);
            crate::paint::draw_image(&el, &snapshot, &image, rect, 2, (1, 1));
            let node = snapshot.to_node().expect("node");
            let renderer = gtk::gsk::CairoRenderer::new();
            renderer.realize(None::<&gdk::Surface>).expect("realize");
            let texture = renderer.render_texture(&node, Some(&rect));
            renderer.unrealize();
            let mut pixels = vec![0u8; 40 * 40 * 4];
            texture.download(&mut pixels, 40 * 4);
            let alpha = |x: usize, y: usize| pixels[(y * 40 + x) * 4 + 3];
            assert_eq!(alpha(20, 20), 255);
            assert_eq!(alpha(2, 2), 0, "corner outside the circle");
            assert!(alpha(20, 0) > 200, "edge of the circle at the top");
        });
    }

    #[cfg(feature = "images")]
    #[test]
    fn object_positions() {
        let (dest, rect) = (graphene::Rect::new(0.0, 0.0, 20.0, 10.0), graphene::Rect::new(5.0, 5.0, 100.0, 50.0));
        let at = |x, y| {
            let r = place_object(&dest, &rect, x, y);
            (r.x(), r.y())
        };
        assert_eq!(at((true, 100.0), (true, 50.0)), (85.0, 25.0));
        assert_eq!(at((false, 10.0), (false, 0.0)), (15.0, 5.0));
        assert_eq!(at((false, -10.0), (true, -10.0)), (-5.0, 1.0), "negative offsets move toward the start");
    }
}
