use std::ffi::{c_char, c_void, CStr, CString};

use mason_core::svg::{self, SvgFont, SvgTextRun, TextShaper};

use crate::node::CMasonBuffer;

/// Shapes `text` for `<text>` layout and reports the run with `mason_svg_shape_result`. `families`
/// is the font-family list joined by U+001F.
pub type CSvgShapeFn = extern "C" fn(
    ctx: *mut c_void,
    text: *const c_char,
    families: *const c_char,
    size: f32,
    weight: i32,
    italic: bool,
    letter_spacing: f32,
    word_spacing: f32,
    out: *mut CSvgShapeResult,
);

/// A shaped run being reported by a `CSvgShapeFn`.
pub struct CSvgShapeResult(SvgTextRun);

/// Reports a shaped run: metrics, then the outline as css::path tags and coordinates.
#[no_mangle]
pub extern "C" fn mason_svg_shape_result(
    out: *mut CSvgShapeResult,
    advance: f32,
    ascent: f32,
    descent: f32,
    x_height: f32,
    commands: *const f32,
    count: usize,
) {
    let Some(out) = (unsafe { out.as_mut() }) else { return };
    let commands = if commands.is_null() || count == 0 { Vec::new() } else { unsafe { std::slice::from_raw_parts(commands, count) }.to_vec() };
    out.0 = SvgTextRun { commands, advance, ascent, descent, x_height };
}

struct CallbackShaper {
    shape: CSvgShapeFn,
    ctx: *mut c_void,
}

impl TextShaper for CallbackShaper {
    fn shape(&mut self, text: &str, font: &SvgFont<'_>, letter_spacing: f32, word_spacing: f32) -> SvgTextRun {
        let mut result = CSvgShapeResult(SvgTextRun { commands: Vec::new(), advance: 0.0, ascent: 0.0, descent: 0.0, x_height: 0.0 });
        let (Ok(text), Ok(families)) = (CString::new(text), CString::new(font.families.join("\u{1F}"))) else { return result.0 };
        (self.shape)(self.ctx, text.as_ptr(), families.as_ptr(), font.size, font.weight, font.italic, letter_spacing, word_spacing, &mut result);
        result.0
    }
}

/// Parses an SVG document into an svg-buffer.schema buffer, shaping `<text>` through `shape`.
/// Null when it isn't a usable SVG; release with `mason_svg_buffer_release`.
#[no_mangle]
pub extern "C" fn mason_svg_parse(svg: *const c_char, shape: CSvgShapeFn, ctx: *mut c_void) -> *mut CMasonBuffer {
    if svg.is_null() {
        return std::ptr::null_mut();
    }
    let Ok(svg) = unsafe { CStr::from_ptr(svg) }.to_str() else { return std::ptr::null_mut() };
    let mut shaper = CallbackShaper { shape, ctx };
    let Some(doc) = svg::parse_document(svg, &mut shaper) else { return std::ptr::null_mut() };
    let mut bytes = svg::encode_document(&doc).into_boxed_slice();
    let buffer = CMasonBuffer { data: bytes.as_mut_ptr(), size: bytes.len() };
    std::mem::forget(bytes);
    Box::into_raw(Box::new(buffer))
}

#[no_mangle]
pub extern "C" fn mason_svg_buffer_release(buffer: *mut CMasonBuffer) {
    if buffer.is_null() {
        return;
    }
    let buffer = unsafe { Box::from_raw(buffer) };
    if !buffer.data.is_null() {
        let _ = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(buffer.data, buffer.size)) };
    }
}
