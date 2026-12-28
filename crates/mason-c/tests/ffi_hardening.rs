use mason_c::background::*;
use mason_c::list_marker::mason_list_marker_text;
use mason_c::node::{mason_node_destroy, mason_node_new_node, CMasonBuffer};
use mason_c::svg::{
    mason_svg_buffer_release, mason_svg_parse, mason_svg_shape_result, CSvgShapeResult,
};
use mason_c::util::mason_util_destroy_string;
use mason_c::{mason_init, mason_release, CMason, CMasonNode};
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr;

const BAD_UTF8: [c_char; 3] = [0xffu8 as c_char, 0xfeu8 as c_char, 0];

struct Engine(*mut CMason);
impl Engine {
    fn new() -> Self {
        Self(mason_init())
    }
    fn node(&self) -> Node {
        Node(mason_node_new_node(self.0, false))
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        mason_release(self.0);
    }
}

struct Node(*mut CMasonNode);
impl Drop for Node {
    fn drop(&mut self) {
        mason_node_destroy(self.0);
    }
}

struct BgBuf(*mut CMasonBuffer);
impl BgBuf {
    fn assert_non_empty(ptr: *mut CMasonBuffer, label: &str) -> Self {
        assert!(!ptr.is_null(), "{label}: expected non-null buffer");
        let guard = Self(ptr);
        assert!(
            unsafe { (*guard.0).size } > 0,
            "{label}: expected non-empty buffer"
        );
        guard
    }

    fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts((*self.0).data, (*self.0).size) }
    }
}
impl Drop for BgBuf {
    fn drop(&mut self) {
        mason_background_buffer_release(self.0);
    }
}

struct SvgBuf(*mut CMasonBuffer);
impl Drop for SvgBuf {
    fn drop(&mut self) {
        mason_svg_buffer_release(self.0);
    }
}

struct OwnedCString(*mut c_char);
impl OwnedCString {
    fn as_str(&self) -> &str {
        unsafe { CStr::from_ptr(self.0) }.to_str().unwrap()
    }
}
impl Drop for OwnedCString {
    fn drop(&mut self) {
        mason_util_destroy_string(self.0);
    }
}

extern "C" fn counting_shaper(
    ctx: *mut c_void,
    _text: *const c_char,
    _families: *const c_char,
    size: f32,
    _weight: i32,
    _italic: bool,
    _letter_spacing: f32,
    _word_spacing: f32,
    out: *mut CSvgShapeResult,
) {
    if !ctx.is_null() {
        unsafe { *(ctx as *mut usize) += 1 };
    }
    let cmds = [0.0f32, 0.0, 0.0, 1.0, size, 0.0];
    mason_svg_shape_result(
        out,
        size,
        size * 0.8,
        size * 0.2,
        size * 0.5,
        cmds.as_ptr(),
        cmds.len(),
    );
}

#[test]
fn background_ffi_handles_null_invalid_property_and_round_trip() {
    assert!(mason_style_set_background(ptr::null_mut(), ptr::null_mut(), 0, ptr::null()).is_null());
    assert!(mason_style_get_background_buffer(ptr::null_mut(), ptr::null_mut()).is_null());
    assert!(mason_style_get_background_css(ptr::null_mut(), ptr::null_mut(), 0).is_null());
    mason_background_buffer_release(ptr::null_mut());

    let engine = Engine::new();
    let node = engine.node();
    let gradient = CString::new("linear-gradient(red, blue)").unwrap();

    assert!(mason_style_set_background(engine.0, node.0, 255, gradient.as_ptr()).is_null());
    assert!(mason_style_get_background_css(engine.0, node.0, 255).is_null());

    let _set_buf = BgBuf::assert_non_empty(
        mason_style_set_background(engine.0, node.0, 0, gradient.as_ptr()),
        "set_background",
    );
    let css_ptr = mason_style_get_background_css(engine.0, node.0, 0);
    assert!(!css_ptr.is_null());
    let css = OwnedCString(css_ptr);
    assert!(
        css.as_str().contains("linear-gradient"),
        "unexpected css: {}",
        css.as_str()
    );
    let _raw_buf = BgBuf::assert_non_empty(
        mason_style_get_background_buffer(engine.0, node.0),
        "get_background_buffer",
    );
}

#[test]
fn standalone_css_parsers_handle_null_invalid_and_valid_inputs() {
    assert!(mason_css_parse_clip_path(ptr::null()).is_null());
    assert!(mason_css_parse_clip_path(BAD_UTF8.as_ptr()).is_null());
    assert!(mason_css_parse_images(BAD_UTF8.as_ptr()).is_null());
    assert!(mason_css_parse_filter(BAD_UTF8.as_ptr()).is_null());
    assert!(mason_css_parse_shadows(BAD_UTF8.as_ptr(), false).is_null());
    assert!(mason_css_parse_transform(BAD_UTF8.as_ptr()).is_null());

    let empty_filter = BgBuf::assert_non_empty(mason_css_parse_filter(ptr::null()), "filter(null)");
    assert_eq!(empty_filter.bytes(), &[0, 0, 0, 0]);
    let empty_mask = BgBuf::assert_non_empty(mason_css_parse_mask(ptr::null()), "mask(null)");
    assert_eq!(empty_mask.bytes().len(), 24);
    assert_eq!(
        u32::from_le_bytes(empty_mask.bytes()[4..8].try_into().unwrap()),
        0
    );

    let cases: [(
        &str,
        extern "C" fn(*const c_char) -> *mut CMasonBuffer,
        &str,
        &str,
    ); 4] = [
        (
            "clip_path",
            mason_css_parse_clip_path,
            "circle(50%)",
            "bogus(1px)",
        ),
        (
            "images",
            mason_css_parse_images,
            "linear-gradient(red, blue)",
            "not-an-image",
        ),
        (
            "filter",
            mason_css_parse_filter,
            "blur(4px) opacity(0.5)",
            "blur(-5px)",
        ),
        (
            "transform",
            mason_css_parse_transform,
            "translate(10px, 20px) scale(2)",
            "matrix3d(1,2)",
        ),
    ];
    for (name, parse, valid, invalid) in cases {
        let valid_c = CString::new(valid).unwrap();
        let _ok = BgBuf::assert_non_empty(parse(valid_c.as_ptr()), name);
        let invalid_c = CString::new(invalid).unwrap();
        assert!(
            parse(invalid_c.as_ptr()).is_null(),
            "{name}: expected null for {invalid:?}"
        );
    }

    let valid_shadow = CString::new("2px 4px 6px red").unwrap();
    let _ok_shadow = BgBuf::assert_non_empty(
        mason_css_parse_shadows(valid_shadow.as_ptr(), false),
        "shadows",
    );
    let invalid_shadow = CString::new("not a shadow").unwrap();
    assert!(mason_css_parse_shadows(invalid_shadow.as_ptr(), false).is_null());
}

#[test]
fn svg_ffi_rejects_null_and_invalid_utf8_and_invokes_text_shaper() {
    assert!(mason_svg_parse(ptr::null(), counting_shaper, ptr::null_mut()).is_null());
    assert!(mason_svg_parse(BAD_UTF8.as_ptr(), counting_shaper, ptr::null_mut()).is_null());
    mason_svg_buffer_release(ptr::null_mut());
    mason_svg_shape_result(ptr::null_mut(), 0.0, 0.0, 0.0, 0.0, ptr::null(), 0);

    let mut shaper_calls: usize = 0;
    let svg = CString::new(
        r#"<svg viewBox="0 0 100 50"><rect width="40" height="20" fill="red"/><text x="5" y="20">Hi</text></svg>"#,
    )
    .unwrap();
    let svg_ptr = mason_svg_parse(
        svg.as_ptr(),
        counting_shaper,
        (&mut shaper_calls as *mut usize).cast(),
    );
    assert!(!svg_ptr.is_null());
    let svg_buf = SvgBuf(svg_ptr);
    assert!(unsafe { (*svg_buf.0).size } > 0);
    assert_eq!(shaper_calls, 1);
}

#[test]
fn list_marker_ffi_returns_null_for_unknown_kind_and_formats_numbered_marker() {
    assert!(mason_list_marker_text(255, 1).is_null());
    let marker_ptr = mason_list_marker_text(5, 7);
    assert!(!marker_ptr.is_null());
    let marker = OwnedCString(marker_ptr);
    assert_eq!(marker.as_str(), "7.");
}
