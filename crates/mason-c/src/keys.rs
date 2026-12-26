use mason_core::keys;
use std::ffi::c_char;

/// DOM `KeyboardEvent.code` of a PC scan code, a static string.
#[no_mangle]
pub extern "C" fn mason_key_code_name(scan: u32, extended: bool) -> *const c_char {
    keys::code_from_scan(scan, extended).as_ptr()
}
