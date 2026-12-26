use mason_core::{Mason, NodeRef};
use std::ffi::{c_char, c_int, c_void, CStr};

pub mod background;
pub mod ffi;
pub mod keys;
pub mod list_marker;
pub mod node;
pub mod runs;
pub mod style;
pub mod svg;
pub mod util;

#[derive(Debug)]
#[repr(transparent)]
pub struct CMason(Mason);

impl CMason {
    pub fn with<F>(&self, func: F)
    where
        F: FnOnce(&Mason),
    {
        func(&self.0);
    }

    pub fn with_mut<F>(&mut self, func: F)
    where
        F: FnOnce(&mut Mason),
    {
        func(&mut self.0);
    }
}

#[no_mangle]
pub extern "C" fn mason_init() -> *mut CMason {
    Box::into_raw(Box::new(CMason(Mason::new())))
}

/// Like `mason_init`, but pre-reserves storage for `capacity` nodes up
/// front instead of `Mason::new()`'s built-in default (512). Callers who
/// know roughly how many nodes their screen/tree will have (e.g. a known
/// list length) can pass that here to avoid the SlotMap/SecondaryMap
/// doubling-reallocation churn that shows up as noisy compute_wh timings
/// and ~2x extra peak memory on very large trees. `capacity` is a soft
/// hint, not a hard limit - the tree still grows past it if needed.
#[no_mangle]
pub extern "C" fn mason_init_with_capacity(capacity: usize) -> *mut CMason {
    Box::into_raw(Box::new(CMason(Mason::with_capacity(capacity))))
}

#[no_mangle]
pub extern "C" fn mason_clear(mason: *mut CMason) {
    if mason.is_null() {
        return;
    }
    unsafe {
        (&mut *mason).0.clear();
    }
}

/// Fills `out` with [live nodes, total buffers, active buffers, shared buffers, free slots,
/// buffer memory, live C node wrappers], the same counters Android's Mason.debugStats reports.
#[no_mangle]
pub extern "C" fn mason_debug_stats(mason: *mut CMason, out: *mut i64, len: usize) {
    if mason.is_null() || out.is_null() {
        return;
    }
    let mason = unsafe { &(*mason).0 };
    let stats = mason.arena_state();
    let values = [
        mason.node_count() as i64,
        stats.total_buffers as i64,
        stats.active_buffers as i64,
        stats.shared_buffers as i64,
        stats.free_slots as i64,
        stats.buffer_memory as i64,
        crate::node::registered_cnode_count() as i64,
    ];
    let out = unsafe { std::slice::from_raw_parts_mut(out, len) };
    for (slot, value) in out.iter_mut().zip(values) {
        *slot = value;
    }
}

#[no_mangle]
pub extern "C" fn mason_release(mason: *mut CMason) {
    if mason.is_null() {
        return;
    }
    unsafe {
        let _ = Box::from_raw(mason);
    }
}

#[no_mangle]
pub extern "C" fn mason_print_tree(mason: *mut CMason, node: *mut CMasonNode) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let mason = &*mason;
        let node = &*node;
        mason.0.print_tree(node.0.id());
    }
}

#[no_mangle]
pub extern "C" fn mason_set_device_scale(mason: *mut CMason, scale: f32) {
    if mason.is_null() {
        return;
    }
    unsafe {
        let mason = &mut *mason;
        mason.0.set_device_scale(scale);
    }
}

#[no_mangle]
pub extern "C" fn mason_set_preflight(mason: *mut CMason, enabled: bool) {
    mason_core::PREFLIGHT_ENABLED.store(enabled, std::sync::atomic::Ordering::Relaxed);
    if mason.is_null() {
        return;
    }
    unsafe {
        let mason = &mut *mason;
        mason.0.reset_arena_defaults();
    }
}

#[no_mangle]
pub extern "C" fn mason_get_preflight() -> bool {
    mason_core::PREFLIGHT_ENABLED.load(std::sync::atomic::Ordering::Relaxed)
}

/// User-agent default (font-size, margin) for a block text tag ("p",
/// "h1".."h6", "blockquote", "pre"), in unscaled CSS px. Callers apply their
/// own device-scale multiplier. Returns `false` (and leaves `out` untouched)
/// if `tag` is null, not valid UTF-8, or has no UA default.
#[repr(C)]
pub struct CMasonUaDefault {
    pub font_size: f32,
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
}

#[no_mangle]
pub extern "C" fn mason_ua_default_for_tag(tag: *const c_char, out: *mut CMasonUaDefault) -> bool {
    if tag.is_null() || out.is_null() {
        return false;
    }
    let tag = match unsafe { CStr::from_ptr(tag) }.to_str() {
        Ok(tag) => tag,
        Err(_) => return false,
    };
    match mason_core::utils::ua_default_for_tag(tag) {
        Some(value) => {
            unsafe {
                *out = CMasonUaDefault {
                    font_size: value.font_size,
                    margin_top: value.margin_top,
                    margin_bottom: value.margin_bottom,
                    margin_left: value.margin_left,
                    margin_right: value.margin_right,
                };
            }
            true
        }
        None => false,
    }
}

/// The bytes of the shared default style slot.
#[no_mangle]
pub extern "C" fn mason_default_style_ptr(mason: *mut CMason) -> *mut u8 {
    if mason.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        (*(mason as *mut Mason))
            .buffer_raw_mut_from(0)
            .map_or(std::ptr::null_mut(), |(ptr, _)| ptr)
    }
}

#[derive(Debug, Clone, PartialEq)]
#[repr(transparent)]
pub struct CMasonNode(NodeRef);

impl CMasonNode {
    /// Wraps a node created through mason-core (the Linux bindings).
    pub fn from_ref(node: NodeRef) -> Self {
        CMasonNode(node)
    }
}
