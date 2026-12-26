use std::ffi::{c_char, CString};

/// The text of a numbered list marker, null for the types drawn as a shape. Freed with
/// `mason_util_destroy_string`.
#[no_mangle]
pub extern "C" fn mason_list_marker_text(kind: u8, index: i32) -> *mut c_char {
    mason_core::css::list_marker::text(kind, index)
        .and_then(|text| CString::new(text).ok())
        .map_or(std::ptr::null_mut(), CString::into_raw)
}
