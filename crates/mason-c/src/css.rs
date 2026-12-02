//! C-ABI bindings for `mason-css` (`CssEngine`) — consumed by iOS/macOS Swift (`Mason.framework`)
//! and any C/Obj-C/Swift caller without JS<->Native string-per-property chatter.

use std::ffi::{c_char, CStr, CString};

use mason_css::{CssEngine, PseudoElement, PseudoState};

use crate::{CMason, CMasonNode};

pub struct CMasonCssEngine(CssEngine);

#[inline]
unsafe fn cstr_to_str<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    CStr::from_ptr(ptr).to_str().ok()
}

#[inline]
fn to_c_string(s: &str) -> *mut c_char {
    CString::new(s)
        .map(CString::into_raw)
        .unwrap_or(std::ptr::null_mut())
}

// ---------------------------------------------------------------------------
// Lifecycle & environment
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "C" fn mason_css_init() -> *mut CMasonCssEngine {
    Box::into_raw(Box::new(CMasonCssEngine(CssEngine::new())))
}

#[no_mangle]
pub extern "C" fn mason_css_release(engine: *mut CMasonCssEngine) {
    if engine.is_null() {
        return;
    }
    unsafe {
        let _ = Box::from_raw(engine);
    }
}

#[no_mangle]
pub extern "C" fn mason_css_free_string(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        let _ = CString::from_raw(ptr);
    }
}

#[no_mangle]
pub extern "C" fn mason_css_set_color_scheme(engine: *mut CMasonCssEngine, is_dark: bool) {
    if engine.is_null() {
        return;
    }
    unsafe {
        (&mut *engine).0.set_color_scheme(is_dark);
    }
}

#[no_mangle]
pub extern "C" fn mason_css_set_viewport(
    engine: *mut CMasonCssEngine,
    width: f32,
    device_scale: f32,
) {
    if engine.is_null() {
        return;
    }
    unsafe {
        (&mut *engine).0.set_viewport(width, device_scale);
    }
}

#[no_mangle]
pub extern "C" fn mason_css_set_root_font_size(engine: *mut CMasonCssEngine, size_px: f32) {
    if engine.is_null() || size_px <= 0.0 {
        return;
    }
    unsafe {
        (&mut *engine).0.root_font_size = size_px;
    }
}

// ---------------------------------------------------------------------------
// Stylesheet registry (W3C CSSStyleSheet API)
// ---------------------------------------------------------------------------

/// Parse & register (or replace) a stylesheet. Returns parse error count (0 = clean).
#[no_mangle]
pub extern "C" fn mason_css_set_stylesheet(
    engine: *mut CMasonCssEngine,
    sheet_id: *const c_char,
    css: *const c_char,
) -> usize {
    if engine.is_null() {
        return 0;
    }
    unsafe {
        let Some(id) = cstr_to_str(sheet_id) else {
            return 0;
        };
        let Some(text) = cstr_to_str(css) else {
            return 0;
        };
        (&mut *engine).0.set_stylesheet(id, text)
    }
}

#[no_mangle]
pub extern "C" fn mason_css_remove_stylesheet(
    engine: *mut CMasonCssEngine,
    sheet_id: *const c_char,
) -> bool {
    if engine.is_null() {
        return false;
    }
    unsafe {
        let Some(id) = cstr_to_str(sheet_id) else {
            return false;
        };
        (&mut *engine).0.remove_stylesheet(id)
    }
}

/// Insert a CSS rule at `index`. Returns inserted index, or -1 on error.
#[no_mangle]
pub extern "C" fn mason_css_insert_rule(
    engine: *mut CMasonCssEngine,
    sheet_id: *const c_char,
    rule_css: *const c_char,
    index: usize,
) -> i32 {
    if engine.is_null() {
        return -1;
    }
    unsafe {
        let Some(id) = cstr_to_str(sheet_id) else {
            return -1;
        };
        let Some(rule) = cstr_to_str(rule_css) else {
            return -1;
        };
        match (&mut *engine).0.insert_rule(id, rule, index) {
            Ok(idx) => idx as i32,
            Err(_) => -1,
        }
    }
}

#[no_mangle]
pub extern "C" fn mason_css_delete_rule(
    engine: *mut CMasonCssEngine,
    sheet_id: *const c_char,
    index: usize,
) -> bool {
    if engine.is_null() {
        return false;
    }
    unsafe {
        let Some(id) = cstr_to_str(sheet_id) else {
            return false;
        };
        (&mut *engine).0.delete_rule(id, index)
    }
}

#[no_mangle]
pub extern "C" fn mason_css_total_rule_count(engine: *mut CMasonCssEngine) -> usize {
    if engine.is_null() {
        return 0;
    }
    unsafe { (&*engine).0.total_rule_count() }
}

// ---------------------------------------------------------------------------
// DOM tree & element metadata
// ---------------------------------------------------------------------------

/// Register a DOM node in the CSS engine, optionally bound to a live `CMasonNode`
/// so `mason_css_restyle_subtree` writes directly into its 744-byte `StyleArena` buffer.
#[no_mangle]
pub extern "C" fn mason_css_register_node(
    engine: *mut CMasonCssEngine,
    node_id: u64,
    tag: *const c_char,
    mason_node: *mut CMasonNode,
) {
    if engine.is_null() {
        return;
    }
    unsafe {
        let tag_str = cstr_to_str(tag).unwrap_or("div");
        let mason_id = if mason_node.is_null() {
            None
        } else {
            Some((&*mason_node).0.id())
        };
        (&mut *engine).0.register_node(node_id, tag_str, mason_id);
    }
}

#[no_mangle]
pub extern "C" fn mason_css_unregister_node(engine: *mut CMasonCssEngine, node_id: u64) {
    if engine.is_null() {
        return;
    }
    unsafe {
        (&mut *engine).0.unregister_node(node_id);
    }
}

#[no_mangle]
pub extern "C" fn mason_css_append_child(
    engine: *mut CMasonCssEngine,
    parent_id: u64,
    child_id: u64,
) {
    if engine.is_null() {
        return;
    }
    unsafe {
        (&mut *engine).0.append_child(parent_id, child_id);
    }
}

#[no_mangle]
pub extern "C" fn mason_css_insert_before(
    engine: *mut CMasonCssEngine,
    parent_id: u64,
    child_id: u64,
    ref_child_id: u64,
) {
    if engine.is_null() {
        return;
    }
    unsafe {
        let reference = if ref_child_id == 0 {
            None
        } else {
            Some(ref_child_id)
        };
        (&mut *engine)
            .0
            .insert_before(parent_id, child_id, reference);
    }
}

#[no_mangle]
pub extern "C" fn mason_css_remove_child(
    engine: *mut CMasonCssEngine,
    parent_id: u64,
    child_id: u64,
) {
    if engine.is_null() {
        return;
    }
    unsafe {
        (&mut *engine).0.remove_child(parent_id, child_id);
    }
}

#[no_mangle]
pub extern "C" fn mason_css_set_id(
    engine: *mut CMasonCssEngine,
    node_id: u64,
    element_id: *const c_char,
) {
    if engine.is_null() {
        return;
    }
    unsafe {
        let id_opt = cstr_to_str(element_id).filter(|s| !s.is_empty());
        (&mut *engine).0.set_id(node_id, id_opt);
    }
}

#[no_mangle]
pub extern "C" fn mason_css_set_classes(
    engine: *mut CMasonCssEngine,
    node_id: u64,
    class_list: *const c_char,
) {
    if engine.is_null() {
        return;
    }
    unsafe {
        let cls = cstr_to_str(class_list).unwrap_or("");
        (&mut *engine).0.set_classes(node_id, cls);
    }
}

#[no_mangle]
pub extern "C" fn mason_css_add_class(
    engine: *mut CMasonCssEngine,
    node_id: u64,
    class_name: *const c_char,
) {
    if engine.is_null() {
        return;
    }
    unsafe {
        if let Some(cls) = cstr_to_str(class_name) {
            (&mut *engine).0.add_class(node_id, cls);
        }
    }
}

#[no_mangle]
pub extern "C" fn mason_css_remove_class(
    engine: *mut CMasonCssEngine,
    node_id: u64,
    class_name: *const c_char,
) {
    if engine.is_null() {
        return;
    }
    unsafe {
        if let Some(cls) = cstr_to_str(class_name) {
            (&mut *engine).0.remove_class(node_id, cls);
        }
    }
}

#[no_mangle]
pub extern "C" fn mason_css_set_attribute(
    engine: *mut CMasonCssEngine,
    node_id: u64,
    name: *const c_char,
    value: *const c_char,
) {
    if engine.is_null() {
        return;
    }
    unsafe {
        if let Some(k) = cstr_to_str(name) {
            let v = cstr_to_str(value).unwrap_or("");
            (&mut *engine).0.set_attribute(node_id, k, v);
        }
    }
}

#[no_mangle]
pub extern "C" fn mason_css_remove_attribute(
    engine: *mut CMasonCssEngine,
    node_id: u64,
    name: *const c_char,
) {
    if engine.is_null() {
        return;
    }
    unsafe {
        if let Some(k) = cstr_to_str(name) {
            (&mut *engine).0.remove_attribute(node_id, k);
        }
    }
}

#[no_mangle]
pub extern "C" fn mason_css_set_pseudo_state(
    engine: *mut CMasonCssEngine,
    node_id: u64,
    pseudo_bits: u32,
) {
    if engine.is_null() {
        return;
    }
    unsafe {
        let state = PseudoState::from_bits_truncate(pseudo_bits);
        (&mut *engine).0.set_pseudo_state(node_id, state);
    }
}

#[no_mangle]
pub extern "C" fn mason_css_set_inline_style(
    engine: *mut CMasonCssEngine,
    node_id: u64,
    css_text: *const c_char,
) {
    if engine.is_null() {
        return;
    }
    unsafe {
        let text = cstr_to_str(css_text).unwrap_or("");
        (&mut *engine).0.set_inline_style(node_id, text);
    }
}

#[no_mangle]
pub extern "C" fn mason_css_set_inline_property(
    engine: *mut CMasonCssEngine,
    node_id: u64,
    property: *const c_char,
    value: *const c_char,
) {
    if engine.is_null() {
        return;
    }
    unsafe {
        if let Some(prop) = cstr_to_str(property) {
            let val = cstr_to_str(value).unwrap_or("");
            (&mut *engine).0.set_inline_property(node_id, prop, val);
        }
    }
}

// ---------------------------------------------------------------------------
// Cascade + direct StyleArena sync
// ---------------------------------------------------------------------------

/// Restyle all dirty nodes in the subtree rooted at `root_id`, writing resolved
/// styles directly into `mason`'s 744-byte `StyleArena` buffers (if `mason` is non-null).
///
/// Writes up to `capacity` entries into `out_ids`, `out_state_low`, and `out_state_high`
/// (any of the `out_*` pointers may be null if not needed) and returns the TOTAL number
/// of restyled nodes.
#[no_mangle]
pub extern "C" fn mason_css_restyle_subtree(
    engine: *mut CMasonCssEngine,
    mason: *mut CMason,
    root_id: u64,
    out_ids: *mut u64,
    out_state_low: *mut u64,
    out_state_high: *mut u64,
    capacity: usize,
) -> usize {
    if engine.is_null() {
        return 0;
    }
    unsafe {
        let mason_opt = if mason.is_null() {
            None
        } else {
            Some(&mut (&mut *mason).0)
        };
        let restyled = (&mut *engine).0.restyle_subtree(root_id, mason_opt);
        let count = restyled.len();
        let copy_len = count.min(capacity);
        for (i, item) in restyled.iter().take(copy_len).enumerate() {
            if !out_ids.is_null() {
                *out_ids.add(i) = item.node_id;
            }
            let bits = item.dirty_state.bits();
            if !out_state_low.is_null() {
                *out_state_low.add(i) = bits as u64;
            }
            if !out_state_high.is_null() {
                *out_state_high.add(i) = (bits >> 64) as u64;
            }
        }
        count
    }
}

// ---------------------------------------------------------------------------
// Computed queries, keyframes & selectors
// ---------------------------------------------------------------------------

/// Return a freshly allocated C string for a computed property (or `--*` custom property),
/// or NULL if unset. Caller must free with `mason_css_free_string`.
#[no_mangle]
pub extern "C" fn mason_css_get_computed_property(
    engine: *mut CMasonCssEngine,
    node_id: u64,
    property: *const c_char,
) -> *mut c_char {
    if engine.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let Some(prop) = cstr_to_str(property) else {
            return std::ptr::null_mut();
        };
        match (&*engine).0.computed_property(node_id, prop) {
            Some(val) => to_c_string(val),
            None => std::ptr::null_mut(),
        }
    }
}

/// Serialize `ExtraComputedStyle` (opacity, cursor, box-shadow, animation, transform, etc.)
/// for `node_id` as JSON. Caller must free with `mason_css_free_string`.
#[no_mangle]
pub extern "C" fn mason_css_get_extra_style_json(
    engine: *mut CMasonCssEngine,
    node_id: u64,
) -> *mut c_char {
    if engine.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let Some(node) = (&*engine).0.node(node_id) else {
            return std::ptr::null_mut();
        };
        match serde_json::to_string(&node.computed.extra) {
            Ok(json) => to_c_string(&json),
            Err(_) => std::ptr::null_mut(),
        }
    }
}

/// Serialize `@keyframes <name>` as JSON (or NULL if not found).
/// Caller must free with `mason_css_free_string`.
#[no_mangle]
pub extern "C" fn mason_css_get_keyframes_json(
    engine: *mut CMasonCssEngine,
    name: *const c_char,
) -> *mut c_char {
    if engine.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let Some(kf_name) = cstr_to_str(name) else {
            return std::ptr::null_mut();
        };
        let Some(kf) = (&mut *engine).0.keyframes(kf_name) else {
            return std::ptr::null_mut();
        };
        match serde_json::to_string(kf) {
            Ok(json) => to_c_string(&json),
            Err(_) => std::ptr::null_mut(),
        }
    }
}

/// Compute `::before` (`pseudo_kind == 0`) or `::after` (`pseudo_kind == 1`) styles as JSON
/// (or NULL if no matching pseudo-element rule). Caller must free with `mason_css_free_string`.
#[no_mangle]
pub extern "C" fn mason_css_get_pseudo_element_json(
    engine: *mut CMasonCssEngine,
    node_id: u64,
    pseudo_kind: u32,
) -> *mut c_char {
    if engine.is_null() {
        return std::ptr::null_mut();
    }
    let pseudo = match pseudo_kind {
        0 => PseudoElement::Before,
        1 => PseudoElement::After,
        2 => PseudoElement::Placeholder,
        3 => PseudoElement::Selection,
        _ => return std::ptr::null_mut(),
    };
    unsafe {
        let Some(computed) = (&mut *engine).0.compute_pseudo_element_style(node_id, &pseudo) else {
            return std::ptr::null_mut();
        };
        match serde_json::to_string(&computed.properties) {
            Ok(json) => to_c_string(&json),
            Err(_) => std::ptr::null_mut(),
        }
    }
}

/// W3C `querySelector` within `root_id`. Returns matching node ID or `0` if none.
#[no_mangle]
pub extern "C" fn mason_css_query_selector(
    engine: *mut CMasonCssEngine,
    root_id: u64,
    selector: *const c_char,
) -> u64 {
    if engine.is_null() {
        return 0;
    }
    unsafe {
        let Some(sel) = cstr_to_str(selector) else {
            return 0;
        };
        (&*engine)
            .0
            .query_selector(root_id, sel)
            .ok()
            .flatten()
            .unwrap_or(0)
    }
}

/// W3C `querySelectorAll` within `root_id`. Writes up to `capacity` IDs into `out_ids`
/// and returns total match count.
#[no_mangle]
pub extern "C" fn mason_css_query_selector_all(
    engine: *mut CMasonCssEngine,
    root_id: u64,
    selector: *const c_char,
    out_ids: *mut u64,
    capacity: usize,
) -> usize {
    if engine.is_null() {
        return 0;
    }
    unsafe {
        let Some(sel) = cstr_to_str(selector) else {
            return 0;
        };
        let Ok(matches) = (&*engine).0.query_selector_all(root_id, sel) else {
            return 0;
        };
        let copy_len = matches.len().min(capacity);
        if !out_ids.is_null() {
            for (i, &id) in matches.iter().take(copy_len).enumerate() {
                *out_ids.add(i) = id;
            }
        }
        matches.len()
    }
}

/// W3C `Element.matches(selector)`.
#[no_mangle]
pub extern "C" fn mason_css_matches_selector(
    engine: *mut CMasonCssEngine,
    node_id: u64,
    selector: *const c_char,
) -> bool {
    if engine.is_null() {
        return false;
    }
    unsafe {
        let Some(sel) = cstr_to_str(selector) else {
            return false;
        };
        (&*engine).0.matches_selector(node_id, sel).unwrap_or(false)
    }
}
