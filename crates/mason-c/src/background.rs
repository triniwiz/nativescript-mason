use crate::node::CMasonBuffer;
use crate::{CMason, CMasonNode};
use mason_core::css::background::{parse_image_list, BgProperty};
use mason_core::css::buffer::encode_images;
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

#[no_mangle]
pub extern "C" fn mason_background_buffer_release(buffer: *mut CMasonBuffer) {
    crate::node::mason_node_release_float_rects_buffer(buffer);
}
