use crate::node::CMasonBuffer;
use crate::{CMason, CMasonNode};
use mason_core::css::background::{parse_image_list, BgProperty};
use mason_core::css::buffer::encode_images;
use mason_core::css::clip::clip_path_buffer;
use mason_core::css::filter::{filter_buffer, filter_steps, parse_filter, steps_to_bytes, LengthBasis};
use mason_core::css::mask::{mask_buffer, MaskLonghands};
use mason_core::css::nine_slice::{nine_slice_buffer, nine_slice_shorthand_buffer, NineSliceLonghands};
use std::ffi::{c_char, CStr, CString};

fn into_buffer(bytes: Vec<u8>) -> *mut CMasonBuffer {
    let mut boxed = bytes.into_boxed_slice();
    let size = boxed.len();
    let data = boxed.as_mut_ptr();
    std::mem::forget(boxed);
    Box::into_raw(Box::new(CMasonBuffer { data, size }))
}

fn as_str<'a>(value: *const c_char) -> Option<std::borrow::Cow<'a, str>> {
    if value.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(value) }.to_string_lossy())
    }
}

/// Returns the new background buffer, or null when the value is invalid.
#[no_mangle]
pub extern "C" fn mason_style_set_background(
    mason: *mut CMason,
    node: *mut CMasonNode,
    property: u8,
    value: *const c_char,
) -> *mut CMasonBuffer {
    if mason.is_null() || node.is_null() {
        return std::ptr::null_mut();
    }
    let Some(prop) = BgProperty::from_u8(property) else { return std::ptr::null_mut() };
    let value = as_str(value).unwrap_or_default();
    unsafe {
        let mason = &mut (*mason).0;
        let id = (*node).0.id();
        match mason.set_background(id, prop, &value) {
            Some(bytes) => into_buffer(bytes),
            None => std::ptr::null_mut(),
        }
    }
}

#[no_mangle]
pub extern "C" fn mason_style_get_background_buffer(mason: *mut CMason, node: *mut CMasonNode) -> *mut CMasonBuffer {
    if mason.is_null() || node.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { into_buffer((*mason).0.background_buffer((*node).0.id())) }
}

/// Free with `mason_util_destroy_string`.
#[no_mangle]
pub extern "C" fn mason_style_get_background_css(
    mason: *mut CMason,
    node: *mut CMasonNode,
    property: u8,
) -> *mut c_char {
    if mason.is_null() || node.is_null() {
        return std::ptr::null_mut();
    }
    let Some(prop) = BgProperty::from_u8(property) else { return std::ptr::null_mut() };
    let css = unsafe { (*mason).0.background_css((*node).0.id(), prop) };
    CString::new(css).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// An `<image>` list (masks, border-image) as a buffer, or null when invalid.
#[no_mangle]
pub extern "C" fn mason_css_parse_images(value: *const c_char) -> *mut CMasonBuffer {
    let value = as_str(value).unwrap_or_default();
    match parse_image_list(&value) {
        Some(images) => into_buffer(encode_images(&images)),
        None => std::ptr::null_mut(),
    }
}

/// The `mask-*` layer longhands in background buffer layout: image, size, position, repeat,
/// origin, clip, mode, composite. Null entries are initial values.
#[no_mangle]
pub extern "C" fn mason_css_parse_mask(longhands: *const *const c_char) -> *mut CMasonBuffer {
    let at = |i: usize| if longhands.is_null() { None } else { as_str(unsafe { *longhands.add(i) }) };
    let v: [Option<std::borrow::Cow<str>>; 8] = std::array::from_fn(at);
    let s = |i: usize| v[i].as_deref().unwrap_or("");
    into_buffer(mask_buffer(&MaskLonghands {
        image: s(0),
        size: s(1),
        position: s(2),
        repeat: s(3),
        origin: s(4),
        clip: s(5),
        mode: s(6),
        composite: s(7),
    }))
}

/// The clip-path buffer, or null when nothing clips.
#[no_mangle]
pub extern "C" fn mason_css_parse_clip_path(value: *const c_char) -> *mut CMasonBuffer {
    let bytes = clip_path_buffer(&as_str(value).unwrap_or_default());
    if bytes.is_empty() {
        std::ptr::null_mut()
    } else {
        into_buffer(bytes)
    }
}

fn non_empty(bytes: Vec<u8>) -> *mut CMasonBuffer {
    if bytes.is_empty() {
        std::ptr::null_mut()
    } else {
        into_buffer(bytes)
    }
}

/// `border-image-*` (or with `mask`, `mask-border-*`) longhands: source, slice, width, outset,
/// repeat, mode. Null entries are initial values; null when nothing is drawn.
#[no_mangle]
pub extern "C" fn mason_css_parse_nine_slice(longhands: *const *const c_char, mask: bool) -> *mut CMasonBuffer {
    let at = |i: usize| if longhands.is_null() { None } else { as_str(unsafe { *longhands.add(i) }) };
    let v: [Option<std::borrow::Cow<str>>; 6] = std::array::from_fn(at);
    let s = |i: usize| v[i].as_deref().unwrap_or("");
    non_empty(nine_slice_buffer(
        &NineSliceLonghands { source: s(0), slice: s(1), width: s(2), outset: s(3), repeat: s(4), mode: s(5) },
        mask,
    ))
}

/// The `border-image` (or with `mask`, `mask-border`) shorthand; null when nothing is drawn.
#[no_mangle]
pub extern "C" fn mason_css_parse_nine_slice_shorthand(value: *const c_char, mask: bool) -> *mut CMasonBuffer {
    non_empty(nine_slice_shorthand_buffer(&as_str(value).unwrap_or_default(), mask))
}

/// A `filter` / `backdrop-filter` value as a filter buffer, or null when invalid.
#[no_mangle]
pub extern "C" fn mason_css_parse_filter(value: *const c_char) -> *mut CMasonBuffer {
    match filter_buffer(&as_str(value).unwrap_or_default()) {
        Some(bytes) => into_buffer(bytes),
        None => std::ptr::null_mut(),
    }
}

/// The filter as drawing steps (see `steps_to_bytes`); empty for `none`, null when invalid.
#[no_mangle]
pub extern "C" fn mason_css_filter_steps(
    value: *const c_char,
    em: f32,
    rem: f32,
    viewport_width: f32,
    viewport_height: f32,
    current_argb: u32,
) -> *mut CMasonBuffer {
    let Some(fns) = parse_filter(&as_str(value).unwrap_or_default()) else { return std::ptr::null_mut() };
    let basis = LengthBasis { em, rem, viewport: (viewport_width, viewport_height) };
    into_buffer(steps_to_bytes(&filter_steps(&fns, &basis, current_argb)))
}

/// `box-shadow` (or with `text`, `text-shadow`) as a shadow buffer, or null when invalid.
#[no_mangle]
pub extern "C" fn mason_css_parse_shadows(value: *const c_char, text: bool) -> *mut CMasonBuffer {
    match mason_core::css::shadow::shadow_buffer(&as_str(value).unwrap_or_default(), text) {
        Some(bytes) => into_buffer(bytes),
        None => std::ptr::null_mut(),
    }
}

/// Shadows resolved for drawing (see `resolved_to_bytes`); empty for `none`, null when invalid.
#[no_mangle]
pub extern "C" fn mason_css_shadow_steps(
    value: *const c_char,
    text: bool,
    em: f32,
    rem: f32,
    viewport_width: f32,
    viewport_height: f32,
    current_argb: u32,
) -> *mut CMasonBuffer {
    use mason_core::css::shadow::{parse_shadows, resolve_shadows, resolved_to_bytes};
    let Some(shadows) = parse_shadows(&as_str(value).unwrap_or_default(), text) else { return std::ptr::null_mut() };
    let basis = LengthBasis { em, rem, viewport: (viewport_width, viewport_height) };
    into_buffer(resolved_to_bytes(&resolve_shadows(&shadows, &basis, current_argb)))
}

/// A `transform` value as a transform buffer, or null when invalid.
#[no_mangle]
pub extern "C" fn mason_css_parse_transform(value: *const c_char) -> *mut CMasonBuffer {
    match mason_core::css::transform::transform_buffer(&as_str(value).unwrap_or_default()) {
        Some(bytes) => into_buffer(bytes),
        None => std::ptr::null_mut(),
    }
}

/// The style buffer bytes from `TRANSFORM_COUNT` to the end of `TRANSFORM_MATRIX`, or null when invalid.
#[no_mangle]
pub extern "C" fn mason_css_transform_style_region(
    value: *const c_char,
    em: f32,
    rem: f32,
    viewport_width: f32,
    viewport_height: f32,
) -> *mut CMasonBuffer {
    use mason_core::css::transform::{parse_transform, style_region};
    let Some(fns) = parse_transform(&as_str(value).unwrap_or_default()) else { return std::ptr::null_mut() };
    into_buffer(style_region(&fns, &LengthBasis { em, rem, viewport: (viewport_width, viewport_height) }))
}

/// The 2D affine part `[a, b, c, d, e, f]` for a box of `width` x `height` into `out`; false
/// when the value is invalid or `none`.
#[no_mangle]
pub extern "C" fn mason_css_transform_affine(
    value: *const c_char,
    width: f32,
    height: f32,
    em: f32,
    rem: f32,
    viewport_width: f32,
    viewport_height: f32,
    out: *mut f32,
) -> bool {
    use mason_core::css::transform::{affine, parse_transform};
    let Some(fns) = parse_transform(&as_str(value).unwrap_or_default()) else { return false };
    if fns.is_empty() || out.is_null() {
        return false;
    }
    let m = affine(&fns, &LengthBasis { em, rem, viewport: (viewport_width, viewport_height) }, (width, height));
    unsafe { std::ptr::copy_nonoverlapping(m.as_ptr(), out, 6) };
    true
}

/// Parses a box shorthand (a `StyleWrite` property code) and writes it into the `len`-byte
/// style buffer at `buffer`; false when the value is invalid, leaving the buffer as it was.
#[no_mangle]
pub extern "C" fn mason_css_apply_style(
    property: u8,
    value: *const c_char,
    em: f32,
    rem: f32,
    viewport_width: f32,
    viewport_height: f32,
    scale: f32,
    current_argb: u32,
    buffer: *mut u8,
    len: usize,
) -> bool {
    use mason_core::css::box_values::BoxBasis;
    use mason_core::css::style_write::apply;
    if buffer.is_null() {
        return false;
    }
    let buf = unsafe { std::slice::from_raw_parts_mut(buffer, len) };
    let basis = BoxBasis { lengths: LengthBasis { em, rem, viewport: (viewport_width, viewport_height) }, scale };
    apply(property, &as_str(value).unwrap_or_default(), &basis, current_argb, buf)
}

/// A calc slot's value and `*_CALC_LENGTH` against `basis`.
#[no_mangle]
pub extern "C" fn mason_css_resolve_calc(value: f32, length: f32, basis: f32) -> f32 {
    mason_core::style::utils::resolve_calc_slot(value, length, basis)
}

/// A CSS color: 1 with its ARGB in `out_argb`, 2 for `currentColor`, 0 when invalid.
#[no_mangle]
pub extern "C" fn mason_css_parse_color(value: *const c_char, out_argb: *mut u32) -> u8 {
    use mason_core::css::color::{parse_color_str, CssColor};
    match parse_color_str(as_str(value).unwrap_or_default().trim()) {
        Some(CssColor::Argb(argb)) => {
            if !out_argb.is_null() {
                unsafe { *out_argb = argb };
            }
            1
        }
        Some(CssColor::CurrentColor) => 2,
        None => 0,
    }
}

/// A `style` attribute's declarations, parsed by mason-core: the ones stored in the style buffer
/// are written into the `len`-byte `buffer`, and their state bits go to `out_state` (low, high).
/// Returns the rest as `name US value RS ...` (ASCII 0x1F / 0x1E), freed with
/// `mason_util_destroy_string`, or null when there is none.
#[no_mangle]
pub extern "C" fn mason_css_apply_declarations(
    block: *const c_char,
    em: f32,
    rem: f32,
    viewport_width: f32,
    viewport_height: f32,
    scale: f32,
    current_argb: u32,
    buffer: *mut u8,
    len: usize,
    out_state: *mut u64,
) -> *mut c_char {
    use mason_core::css::box_values::BoxBasis;
    if buffer.is_null() || len < mason_core::style::arena::STYLE_BUFFER_SIZE {
        return std::ptr::null_mut();
    }
    let buf = unsafe { std::slice::from_raw_parts_mut(buffer, len) };
    let basis = BoxBasis { lengths: LengthBasis { em, rem, viewport: (viewport_width, viewport_height) }, scale };
    let applied = mason_core::css::declarations::apply_block(&as_str(block).unwrap_or_default(), &basis, current_argb, buf);
    if !out_state.is_null() {
        unsafe {
            *out_state = applied.state as u64;
            *out_state.add(1) = (applied.state >> 64) as u64;
        }
    }
    if applied.rest.is_empty() {
        return std::ptr::null_mut();
    }
    let joined = mason_core::css::declarations::join(&applied.rest);
    std::ffi::CString::new(joined).map_or(std::ptr::null_mut(), |s| s.into_raw())
}

#[no_mangle]
pub extern "C" fn mason_background_buffer_release(buffer: *mut CMasonBuffer) {
    crate::node::mason_node_release_float_rects_buffer(buffer);
}
