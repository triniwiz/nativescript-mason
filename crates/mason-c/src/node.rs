use crate::{CMason, CMasonNode};
use mason_core::{InlineSegment, Size};
use once_cell::sync::Lazy;
use std::collections::HashSet;
use std::ffi::{c_float, c_longlong, c_void};
use std::sync::Mutex as StdMutex;

// A set, not a list: every node destroy unregisters, and a linear scan made
// unmounting n nodes O(n^2).
static REGISTRY: Lazy<StdMutex<HashSet<usize>>> = Lazy::new(|| StdMutex::new(HashSet::new()));

fn register_cnode(ptr: *mut CMasonNode) {
    let mut reg = REGISTRY.lock().unwrap();
    reg.insert(ptr as usize);
}

pub(crate) fn registered_cnode_count() -> usize {
    REGISTRY.lock().unwrap().len()
}

fn unregister_cnode(ptr: *mut CMasonNode) {
    let mut reg = REGISTRY.lock().unwrap();
    reg.remove(&(ptr as usize));
}

#[repr(C)]
pub enum AvailableSpace {
    Definite(f32),
    MinContent,
    MaxContent,
}

#[allow(clippy::from_over_into)]
impl Into<mason_core::AvailableSpace> for AvailableSpace {
    fn into(self) -> mason_core::AvailableSpace {
        match self {
            AvailableSpace::Definite(value) => mason_core::AvailableSpace::Definite(value),
            AvailableSpace::MinContent => mason_core::AvailableSpace::MinContent,
            AvailableSpace::MaxContent => mason_core::AvailableSpace::MaxContent,
        }
    }
}

/// Callers may pass null for an empty list, which `slice::from_raw_parts` forbids.
unsafe fn children_slice<'a>(
    children: *const *mut CMasonNode,
    len: usize,
) -> &'a [*mut CMasonNode] {
    if len == 0 {
        &[]
    } else {
        std::slice::from_raw_parts(children, len)
    }
}

#[repr(C)]
pub struct NodeArray {
    pub array: *mut *mut c_void,
    pub length: usize,
}

impl Default for NodeArray {
    fn default() -> Self {
        Self {
            array: std::ptr::null_mut(),
            length: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Debug)]
pub struct CMasonInlineTextSegment {
    width: f32,
    ascent: f32,
    descent: f32,
    flags: u8,
}

#[repr(C)]
#[derive(Clone, Debug)]
pub struct CMasonInlineChildSegment {
    node: *const CMasonNode,
    descent: f32,
}

#[repr(C)]
#[derive(Clone, Debug)]
pub enum CMasonSegment {
    Text(CMasonInlineTextSegment),
    InlineChild(CMasonInlineChildSegment),
    LineBreak,
}

impl From<&CMasonSegment> for InlineSegment {
    fn from(segment: &CMasonSegment) -> Self {
        match segment {
            CMasonSegment::Text(text) => InlineSegment::Text {
                flags: text.flags,
                width: text.width,
                ascent: text.ascent,
                descent: text.descent,
            },
            CMasonSegment::InlineChild(child) => {
                let id = if child.node.is_null() {
                    None
                } else {
                    unsafe {
                        let node = &*child.node;
                        Some(node.0.id())
                    }
                };

                InlineSegment::InlineChild {
                    id,
                    baseline: child.descent,
                }
            }
            CMasonSegment::LineBreak => InlineSegment::LineBreak,
        }
    }
}

impl Into<InlineSegment> for CMasonSegment {
    fn into(self) -> InlineSegment {
        match self {
            CMasonSegment::Text(text) => InlineSegment::Text {
                flags: text.flags,
                width: text.width,
                ascent: text.ascent,
                descent: text.descent,
            },
            CMasonSegment::InlineChild(child) => {
                let id = if child.node.is_null() {
                    None
                } else {
                    unsafe {
                        let node = &*child.node;
                        Some(node.0.id())
                    }
                };

                InlineSegment::InlineChild {
                    id,
                    baseline: child.descent,
                }
            }
            CMasonSegment::LineBreak => InlineSegment::LineBreak,
        }
    }
}

#[no_mangle]
pub extern "C" fn mason_node_set_segments(
    mason: *mut CMason,
    node: *mut CMasonNode,
    segments: *mut CMasonSegment,
    segments_len: usize,
) {
    if mason.is_null() || node.is_null() || segments.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node = &(*node).0;
        let segments = std::slice::from_raw_parts(segments, segments_len)
            .iter()
            .map(|segment| segment.into())
            .collect::<Vec<InlineSegment>>();
        mason.set_segments(node.id(), segments);
    }
}

#[no_mangle]
pub extern "C" fn mason_node_clear_segments(mason: *mut CMason, node: *mut CMasonNode) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node = &(*node).0;
        mason.clear_segments(node.id());
    }
}

#[no_mangle]
pub extern "C" fn mason_node_is_equal(node_a: *mut CMasonNode, node_b: *mut CMasonNode) -> bool {
    if node_a.is_null() || node_b.is_null() {
        return false;
    }

    let a = unsafe { Box::from_raw(node_a) };

    let b = unsafe { Box::from_raw(node_b) };

    let ret = a == b;

    Box::leak(a);
    Box::leak(b);

    ret
}

#[no_mangle]
pub extern "C" fn mason_node_array_destroy(array: *mut NodeArray) {
    if array.is_null() {
        return;
    }
    let array = unsafe { Box::from_raw(array) };
    if !array.array.is_null() {
        // get_children returns a boxed slice and an independently allocated
        // descriptor. Release both, and unregister each owned child wrapper.
        let nodes = unsafe {
            Box::from_raw(std::slice::from_raw_parts_mut(
                array.array as *mut *mut CMasonNode,
                array.length,
            ))
        };
        for &node in nodes.iter() {
            mason_node_destroy(node);
        }
    }
}

#[no_mangle]
pub extern "C" fn mason_node_id(node: *const CMasonNode) -> u64 {
    if node.is_null() {
        return 0;
    }
    unsafe { (*node).0.raw_id() }
}

#[no_mangle]
pub extern "C" fn mason_node_destroy(node: *mut CMasonNode) {
    if node.is_null() {
        return;
    }
    unsafe {
        unregister_cnode(node);
        let _ = Box::from_raw(node);
    }
}

#[no_mangle]
pub extern "C" fn mason_node_new_image_node(mason: *mut CMason) -> *mut CMasonNode {
    if mason.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let mason = &mut (*mason).0;
        let ptr = Box::into_raw(Box::new(CMasonNode(mason.create_image_node())));
        register_cnode(ptr);
        ptr
    }
}

#[no_mangle]
pub extern "C" fn mason_node_new_button_node(mason: *mut CMason) -> *mut CMasonNode {
    if mason.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let mason = &mut (*mason).0;
        let ptr = Box::into_raw(Box::new(CMasonNode(mason.create_button_node())));
        register_cnode(ptr);
        ptr
    }
}

#[cfg(not(target_os = "android"))]
#[no_mangle]
pub extern "C" fn mason_node_new_button_node_with_context(
    mason: *mut CMason,
    measure_data: *mut c_void,
    measure: Option<extern "C" fn(*const c_void, c_float, c_float, c_float, c_float) -> c_longlong>,
) -> *mut CMasonNode {
    if mason.is_null() {
        return std::ptr::null_mut();
    }

    unsafe {
        let mason = &mut (*mason).0;

        let node_id = mason.create_button_node();

        mason.set_measure(node_id.id(), measure, measure_data);

        let ptr = Box::into_raw(Box::new(CMasonNode(node_id)));
        register_cnode(ptr);
        ptr
    }
}

#[no_mangle]
pub extern "C" fn mason_node_new_node(mason: *mut CMason, anonymous: bool) -> *mut CMasonNode {
    if mason.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node_ref = if anonymous {
            mason.create_anonymous_node()
        } else {
            mason.create_node()
        };
        let ptr = Box::into_raw(Box::new(CMasonNode(node_ref)));
        register_cnode(ptr);
        ptr
    }
}

#[cfg(not(target_os = "android"))]
#[no_mangle]
pub extern "C" fn mason_node_new_node_with_context(
    mason: *mut CMason,
    measure_data: *mut c_void,
    measure: Option<extern "C" fn(*const c_void, c_float, c_float, c_float, c_float) -> c_longlong>,
) -> *mut CMasonNode {
    if mason.is_null() {
        return std::ptr::null_mut();
    }

    unsafe {
        let mason = &mut (*mason).0;

        let node_id = mason.create_node();

        mason.set_measure(node_id.id(), measure, measure_data);

        let ptr = Box::into_raw(Box::new(CMasonNode(node_id)));
        register_cnode(ptr);
        ptr
    }
}

#[no_mangle]
pub extern "C" fn mason_node_new_node_with_children(
    mason: *mut CMason,
    children: *mut *mut CMasonNode,
    children_size: usize,
) -> *mut CMasonNode {
    if mason.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let mason = &mut (*mason).0;

        let data = children_slice(children, children_size);

        let data: Vec<_> = data
            .iter()
            .map(|v| {
                let node = &*(*v);
                node.0.id()
            })
            .collect();

        let node_id = mason.create_node();
        mason.set_children(node_id.id(), &data);

        let ptr = Box::into_raw(Box::new(CMasonNode(node_id)));
        register_cnode(ptr);
        ptr
    }
}

#[no_mangle]
pub extern "C" fn mason_node_new_text_node(mason: *mut CMason, anonymous: bool) -> *mut CMasonNode {
    if mason.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node_ref = if anonymous {
            mason.create_anonymous_text_node()
        } else {
            mason.create_text_node()
        };
        let ptr = Box::into_raw(Box::new(CMasonNode(node_ref)));
        register_cnode(ptr);
        ptr
    }
}

#[cfg(not(target_os = "android"))]
#[no_mangle]
pub extern "C" fn mason_node_new_text_node_with_context(
    mason: *mut CMason,
    measure_data: *mut c_void,
    measure: Option<extern "C" fn(*const c_void, c_float, c_float, c_float, c_float) -> c_longlong>,
) -> *mut CMasonNode {
    if mason.is_null() {
        return std::ptr::null_mut();
    }

    unsafe {
        let mason = &mut (*mason).0;

        let node_id = mason.create_text_node();

        mason.set_measure(node_id.id(), measure, measure_data);

        let ptr = Box::into_raw(Box::new(CMasonNode(node_id)));
        register_cnode(ptr);
        ptr
    }
}

#[no_mangle]
pub extern "C" fn mason_node_new_text_node_with_children(
    mason: *mut CMason,
    children: *mut *mut CMasonNode,
    children_size: usize,
) -> *mut CMasonNode {
    if mason.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let mason = &mut (*mason).0;

        let data = children_slice(children, children_size);

        let data: Vec<_> = data
            .iter()
            .map(|v| {
                let node = &*(*v);
                node.0.id()
            })
            .collect();

        let node_id = mason.create_text_node();
        mason.set_children(node_id.id(), &data);

        let ptr = Box::into_raw(Box::new(CMasonNode(node_id)));
        register_cnode(ptr);
        ptr
    }
}

#[no_mangle]
pub extern "C" fn mason_node_new_line_break_node(mason: *mut CMason) -> *mut CMasonNode {
    if mason.is_null() {
        return std::ptr::null_mut();
    }

    unsafe {
        let mason = &mut (*mason).0;

        let node_id = mason.create_line_break_node();

        let ptr = Box::into_raw(Box::new(CMasonNode(node_id)));
        register_cnode(ptr);
        ptr
    }
}

#[cfg(not(target_os = "android"))]
#[no_mangle]
pub extern "C" fn mason_node_new_line_break_node_with_context(
    mason: *mut CMason,
    measure_data: *mut c_void,
    measure: Option<extern "C" fn(*const c_void, c_float, c_float, c_float, c_float) -> c_longlong>,
) -> *mut CMasonNode {
    if mason.is_null() {
        return std::ptr::null_mut();
    }

    unsafe {
        let mason = &mut (*mason).0;

        let node_id = mason.create_line_break_node();

        mason.set_measure(node_id.id(), measure, measure_data);

        let ptr = Box::into_raw(Box::new(CMasonNode(node_id)));
        register_cnode(ptr);
        ptr
    }
}

#[no_mangle]
pub extern "C" fn mason_node_new_list_item_node(mason: *mut CMason) -> *mut CMasonNode {
    if mason.is_null() {
        return std::ptr::null_mut();
    }

    unsafe {
        let mason = &mut (*mason).0;

        let node_id = mason.create_list_item_node();

        let ptr = Box::into_raw(Box::new(CMasonNode(node_id)));
        register_cnode(ptr);
        ptr
    }
}

#[cfg(not(target_os = "android"))]
#[no_mangle]
pub extern "C" fn mason_node_new_list_item_node_with_context(
    mason: *mut CMason,
    measure_data: *mut c_void,
    measure: Option<extern "C" fn(*const c_void, c_float, c_float, c_float, c_float) -> c_longlong>,
) -> *mut CMasonNode {
    if mason.is_null() {
        return std::ptr::null_mut();
    }

    unsafe {
        let mason = &mut (*mason).0;

        let node_id = mason.create_list_item_node();

        mason.set_measure(node_id.id(), measure, measure_data);

        let ptr = Box::into_raw(Box::new(CMasonNode(node_id)));
        register_cnode(ptr);
        ptr
    }
}

#[no_mangle]
pub extern "C" fn mason_node_layout(
    mason: *mut CMason,
    node: *mut CMasonNode,
    layout: extern "C" fn(*const c_float, usize) -> *mut c_void,
) -> *mut c_void {
    if mason.is_null() || node.is_null() {
        return layout(std::ptr::null_mut(), 0);
    }
    unsafe {
        let mason = &(*mason).0;
        let node = &(*node).0;

        let output = mason.layout(node.id());

        layout(output.as_ptr(), output.len())
    }
}

/// 0 horizontal-tb, 1 vertical-rl, 2 vertical-lr.
#[no_mangle]
pub extern "C" fn mason_node_get_writing_mode(mason: *mut CMason, node: *mut CMasonNode) -> u8 {
    if mason.is_null() || node.is_null() {
        return 0;
    }
    unsafe {
        match (*mason).0.resolved_writing_mode((*node).0.id()) {
            mason_core::style::WritingMode::HorizontalTb => 0,
            mason_core::style::WritingMode::VerticalRl => 1,
            mason_core::style::WritingMode::VerticalLr => 2,
        }
    }
}

/// text-orientation of the node's vertical text: 0 mixed, 1 upright, 2 sideways.
#[no_mangle]
pub extern "C" fn mason_node_get_text_orientation(mason: *mut CMason, node: *mut CMasonNode) -> u8 {
    if mason.is_null() || node.is_null() {
        return 0;
    }
    unsafe { (*mason).0.resolved_text_orientation((*node).0.id()) }
}

#[no_mangle]
pub extern "C" fn mason_node_get_text_combine_upright(
    mason: *mut CMason,
    node: *mut CMasonNode,
) -> u8 {
    if mason.is_null() || node.is_null() {
        return 0;
    }
    unsafe { (*mason).0.resolved_text_combine_upright((*node).0.id()) }
}

#[no_mangle]
pub extern "C" fn mason_node_get_text_spacing_trim(
    mason: *mut CMason,
    node: *mut CMasonNode,
) -> u8 {
    if mason.is_null() || node.is_null() {
        return 0;
    }
    unsafe { (*mason).0.resolved_text_spacing_trim((*node).0.id()) }
}

#[no_mangle]
pub extern "C" fn mason_node_get_white_space(mason: *mut CMason, node: *mut CMasonNode) -> u8 {
    if mason.is_null() || node.is_null() {
        return 0;
    }
    unsafe { (*mason).0.resolved_white_space((*node).0.id()) }
}

/// 1 when the box's content starts at its right and scrolls to the left.
#[no_mangle]
pub extern "C" fn mason_node_scrolls_from_right(mason: *mut CMason, node: *mut CMasonNode) -> u8 {
    if mason.is_null() || node.is_null() {
        return 0;
    }
    unsafe { (*mason).0.scrolls_from_right((*node).0.id()) as u8 }
}

#[no_mangle]
pub extern "C" fn mason_node_get_direction(mason: *mut CMason, node: *mut CMasonNode) -> u8 {
    if mason.is_null() || node.is_null() {
        return 0;
    }
    unsafe { (*mason).0.is_rtl((*node).0.id()) as u8 }
}

#[no_mangle]
pub extern "C" fn mason_node_get_unrounded_size(
    mason: *mut CMason,
    node: *mut CMasonNode,
    width: *mut c_float,
    height: *mut c_float,
) {
    if mason.is_null() || node.is_null() || width.is_null() || height.is_null() {
        return;
    }
    unsafe {
        let size = (*mason).0.unrounded_size((*node).0.id());
        *width = size.width;
        *height = size.height;
    }
}

#[no_mangle]
pub extern "C" fn mason_node_layout_shallow(
    mason: *mut CMason,
    node: *mut CMasonNode,
    layout: extern "C" fn(*const c_float, usize) -> *mut c_void,
) -> *mut c_void {
    if mason.is_null() || node.is_null() {
        return layout(std::ptr::null_mut(), 0);
    }
    unsafe {
        let mason = &(*mason).0;
        let node = &(*node).0;

        let output = mason.layout_shallow(node.id());

        layout(output.as_ptr(), output.len())
    }
}

#[no_mangle]
pub extern "C" fn mason_node_get_float_rects(
    mason: *mut CMason,
    node: *mut CMasonNode,
    callback: extern "C" fn(*const c_float) -> *mut c_void,
) -> *mut c_void {
    if mason.is_null() || node.is_null() {
        return callback(std::ptr::null());
    }
    unsafe {
        let mason = &(*mason).0;
        let node = &(*node).0;

        let output = mason.get_float_rects(node.id());

        callback(output.as_ptr())
    }
}

#[repr(C)]
pub struct CMasonBuffer {
    pub data: *mut u8,
    pub size: usize,
}

#[no_mangle]
pub extern "C" fn mason_node_get_float_rects_buffer(
    mason: *mut CMason,
    node: *mut CMasonNode,
) -> *mut CMasonBuffer {
    if mason.is_null() || node.is_null() {
        return std::ptr::null_mut();
    }

    unsafe {
        let mason = &(*mason).0;
        let node = &(*node).0;

        // Request float rects including node ids from the engine
        let output = mason.get_float_rects_with_nodes(node.id());

        if output.is_empty() {
            return Box::into_raw(Box::new(CMasonBuffer {
                data: std::ptr::null_mut(),
                size: 0,
            }));
        }

        // We'll serialize each entry as: [node_ptr (usize), left(f32), top(f32), right(f32), bottom(f32)]
        let entry_size = size_of::<usize>() + 4 * size_of::<f32>();
        let mut bytes: Vec<u8> = Vec::with_capacity(output.len() * entry_size);

        // Lookup registered CMasonNode pointers and serialize
        let reg = REGISTRY.lock().unwrap();
        for (id, left, top, right, bottom) in output.into_iter() {
            // Find a registered CMasonNode whose inner NodeRef id matches `id`
            let mut node_ptr_usize: usize = 0;
            for &entry in reg.iter() {
                let candidate = entry as *mut CMasonNode;
                if !candidate.is_null() && (*candidate).0.id() == id {
                    node_ptr_usize = entry;
                    break;
                }
            }

            // serialize node_ptr_usize (native pointer) in native endianness
            bytes.extend_from_slice(&node_ptr_usize.to_ne_bytes());
            bytes.extend_from_slice(&left.to_ne_bytes());
            bytes.extend_from_slice(&top.to_ne_bytes());
            bytes.extend_from_slice(&right.to_ne_bytes());
            bytes.extend_from_slice(&bottom.to_ne_bytes());
        }

        let mut boxed: Box<[u8]> = bytes.into_boxed_slice();
        let ptr = boxed.as_mut_ptr();
        let len = boxed.len();
        std::mem::forget(boxed);

        Box::into_raw(Box::new(CMasonBuffer {
            data: ptr,
            size: len,
        }))
    }
}

/// Marks a node as a line of its parent's inline content, for one not created anonymous.
#[no_mangle]
pub extern "C" fn mason_node_set_anonymous(
    mason: *mut CMason,
    node: *mut CMasonNode,
    value: bool,
) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let id = (*node).0.id();
        (*mason).0.set_anonymous(id, value);
    }
}

/// Writes up to `capacity` values of the floats beside the text `node` into `out` and returns
/// how many there are in total: `[left, top, width, height, side]` margin boxes in its content
/// box, side 1 for left and 2 for right.
#[no_mangle]
pub extern "C" fn mason_node_get_float_exclusions(
    mason: *mut CMason,
    node: *mut CMasonNode,
    out: *mut c_float,
    capacity: usize,
) -> usize {
    if mason.is_null() || node.is_null() {
        return 0;
    }
    unsafe {
        let mason = &(*mason).0;
        let node = &(*node).0;
        let output = mason.get_floats_beside(node.id());
        if !out.is_null() {
            let n = output.len().min(capacity);
            std::ptr::copy_nonoverlapping(output.as_ptr(), out, n);
        }
        output.len()
    }
}

#[no_mangle]
pub extern "C" fn mason_node_release_float_rects_buffer(buffer: *mut CMasonBuffer) {
    if buffer.is_null() {
        return;
    }

    unsafe {
        let buf = Box::from_raw(buffer);
        if !buf.data.is_null() && buf.size > 0 {
            // Recover the boxed u8 slice and drop it
            let count = buf.size;
            let ptr = buf.data as *mut u8;
            let _ = Box::from_raw(std::slice::from_raw_parts_mut(ptr, count));
        }
        // buf is dropped here
    }
}

#[no_mangle]
pub extern "C" fn mason_node_compute_wh(
    mason: *mut CMason,
    node: *mut CMasonNode,
    width: c_float,
    height: c_float,
) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node = &(*node).0;
        mason.compute_wh(node.id(), width, height);
    }
}

/// A layout root laid out as a block-level box filling the offered width (a list row).
#[no_mangle]
pub extern "C" fn mason_node_set_stretch_root(
    mason: *mut CMason,
    node: *mut CMasonNode,
    value: bool,
) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node = &(*node).0;
        mason.set_stretch_root(node.id(), value);
    }
}

#[no_mangle]
pub extern "C" fn mason_node_compute_size(
    mason: *mut CMason,
    node: *mut CMasonNode,
    width: AvailableSpace,
    height: AvailableSpace,
) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node = &(*node).0;
        mason.compute_size(
            node.id(),
            Size::<mason_core::AvailableSpace> {
                width: width.into(),
                height: height.into(),
            },
        );
    }
}

#[no_mangle]
pub extern "C" fn mason_node_compute_max_content(mason: *mut CMason, node: *mut CMasonNode) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node = &(*node).0;
        let size = Size::max_content();
        mason.compute_size(node.id(), size);
    }
}

#[no_mangle]
pub extern "C" fn mason_node_compute_min_content(mason: *mut CMason, node: *mut CMasonNode) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node = &(*node).0;
        let size = Size::min_content();
        mason.compute_size(node.id(), size);
    }
}

#[no_mangle]
pub extern "C" fn mason_node_compute(mason: *mut CMason, node: *mut CMasonNode) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node = &(*node).0;
        mason.compute(node.id());
    }
}

/// Combined compute-with-size + layout in a single FFI crossing.
#[no_mangle]
pub extern "C" fn mason_node_compute_wh_and_layout(
    mason: *mut CMason,
    node: *mut CMasonNode,
    width: c_float,
    height: c_float,
    layout: extern "C" fn(*const c_float, usize) -> *mut c_void,
) -> *mut c_void {
    if mason.is_null() || node.is_null() {
        return layout(std::ptr::null_mut(), 0);
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node = &(*node).0;
        mason.compute_wh(node.id(), width, height);
        let output = mason.layout(node.id());
        layout(output.as_ptr(), output.len())
    }
}

/// Combined compute (auto size) + layout in a single FFI crossing.
#[no_mangle]
pub extern "C" fn mason_node_compute_and_layout(
    mason: *mut CMason,
    node: *mut CMasonNode,
    layout: extern "C" fn(*const c_float, usize) -> *mut c_void,
) -> *mut c_void {
    if mason.is_null() || node.is_null() {
        return layout(std::ptr::null_mut(), 0);
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node = &(*node).0;
        mason.compute(node.id());
        let output = mason.layout(node.id());
        layout(output.as_ptr(), output.len())
    }
}

/// Combined compute-max-content + layout in a single FFI crossing.
#[no_mangle]
pub extern "C" fn mason_node_compute_max_content_and_layout(
    mason: *mut CMason,
    node: *mut CMasonNode,
    layout: extern "C" fn(*const c_float, usize) -> *mut c_void,
) -> *mut c_void {
    if mason.is_null() || node.is_null() {
        return layout(std::ptr::null_mut(), 0);
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node = &(*node).0;
        let size = Size::max_content();
        mason.compute_size(node.id(), size);
        let output = mason.layout(node.id());
        layout(output.as_ptr(), output.len())
    }
}

/// Combined compute-min-content + layout in a single FFI crossing.
#[no_mangle]
pub extern "C" fn mason_node_compute_min_content_and_layout(
    mason: *mut CMason,
    node: *mut CMasonNode,
    layout: extern "C" fn(*const c_float, usize) -> *mut c_void,
) -> *mut c_void {
    if mason.is_null() || node.is_null() {
        return layout(std::ptr::null_mut(), 0);
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node = &(*node).0;
        let size = Size::min_content();
        mason.compute_size(node.id(), size);
        let output = mason.layout(node.id());
        layout(output.as_ptr(), output.len())
    }
}

#[no_mangle]
pub extern "C" fn mason_node_get_child_at(
    mason: *mut CMason,
    node: *mut CMasonNode,
    index: usize,
) -> *mut CMasonNode {
    if mason.is_null() || node.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let mason = &(*mason).0;
        let node_id = &(*node).0;

        match mason.child_at_index(node_id.id(), index) {
            None => std::ptr::null_mut(),
            Some(id) => {
                let ptr = Box::into_raw(Box::new(CMasonNode(id)));
                register_cnode(ptr);
                ptr
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn mason_node_set_children(
    mason: *mut CMason,
    node: *mut CMasonNode,
    children: *const *mut CMasonNode,
    children_size: usize,
) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;

        let node_id = &(*node).0;

        let data = children_slice(children, children_size);

        let data: Vec<_> = data
            .iter()
            .map(|v| {
                let node = &*(*v);
                node.0.id()
            })
            .collect();

        mason.set_children(node_id.id(), &data);
    }
}

#[no_mangle]
pub extern "C" fn mason_node_add_children(
    mason: *mut CMason,
    node: *mut CMasonNode,
    children: *const *mut CMasonNode,
    children_size: usize,
) {
    if mason.is_null() || node.is_null() {
        return;
    }

    unsafe {
        if children_size == 0 {
            return;
        }

        let mason = &mut (*mason).0;
        let node_id = &(*node).0;

        let data = std::slice::from_raw_parts(children, children_size);

        let data: Vec<_> = data
            .iter()
            .map(|v| {
                let node = &*(*v);
                node.0.id()
            })
            .collect();

        mason.add_children(node_id.id(), &data);
    }
}

#[no_mangle]
pub extern "C" fn mason_node_prepend_children(
    mason: *mut CMason,
    node: *mut CMasonNode,
    children: *const *mut CMasonNode,
    children_size: usize,
) {
    if mason.is_null() || node.is_null() {
        return;
    }

    unsafe {
        if children_size == 0 {
            return;
        }

        let mason = &mut (*mason).0;
        let node_id = &(*node).0;

        let data = std::slice::from_raw_parts(children, children_size);

        let data: Vec<_> = data
            .iter()
            .map(|v| {
                let node = &*(*v);
                node.0.id()
            })
            .collect();

        mason.prepend_children(node_id.id(), &data);
    }
}

#[no_mangle]
pub extern "C" fn mason_node_prepend(
    mason: *mut CMason,
    node: *mut CMasonNode,
    child: *mut CMasonNode,
) {
    if mason.is_null() || node.is_null() || child.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node = &(*node).0;
        let child = &(*child).0;

        mason.prepend(node.id(), child.id());
    }
}

#[no_mangle]
pub extern "C" fn mason_node_add_child(
    mason: *mut CMason,
    node: *mut CMasonNode,
    child: *mut CMasonNode,
) {
    if mason.is_null() || node.is_null() || child.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node = &(*node).0;
        let child = &(*child).0;

        mason.add_child(node.id(), child.id());
    }
}

#[no_mangle]
pub extern "C" fn mason_node_replace_child_at(
    mason: *mut CMason,
    node: *mut CMasonNode,
    child: *mut CMasonNode,
    index: usize,
) -> *mut CMasonNode {
    if mason.is_null() || node.is_null() || child.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node_id = &(*node).0;
        let child_id = &(*child).0;

        let ret = mason
            .replace_child_at_index(node_id.id(), child_id.id(), index)
            .map(|v| {
                let ptr = Box::into_raw(Box::new(CMasonNode(v)));
                register_cnode(ptr);
                ptr
            })
            .unwrap_or_else(std::ptr::null_mut);

        ret
    }
}

#[no_mangle]
pub extern "C" fn mason_node_add_child_at(
    mason: *mut CMason,
    node: *mut CMasonNode,
    child: *mut CMasonNode,
    index: usize,
) {
    if mason.is_null() || node.is_null() || child.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node_id = &(*node).0;
        let child_id = &(*child).0;
        mason.add_child_at_index(node_id.id(), child_id.id(), index);
    }
}

#[no_mangle]
pub extern "C" fn mason_node_insert_child_before(
    mason: *mut CMason,
    node: *mut CMasonNode,
    child: *mut CMasonNode,
    reference: *mut CMasonNode,
) {
    if mason.is_null() || node.is_null() || child.is_null() || reference.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node_id = &(*node).0;
        let child_id = &(*child).0;
        let reference_id = &(*reference).0;
        mason.insert_child_before(node_id.id(), child_id.id(), reference_id.id());
    }
}

#[no_mangle]
pub extern "C" fn mason_node_insert_child_after(
    mason: *mut CMason,
    node: *mut CMasonNode,
    child: *mut CMasonNode,
    reference: *mut CMasonNode,
) {
    if mason.is_null() || node.is_null() || child.is_null() || reference.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node_id = &(*node).0;
        let child_id = &(*child).0;
        let reference_id = &(*reference).0;
        mason.insert_child_after(node_id.id(), child_id.id(), reference_id.id());
    }
}

#[no_mangle]
pub extern "C" fn mason_node_dirty(mason: *mut CMason, node: *mut CMasonNode) -> bool {
    if mason.is_null() || node.is_null() {
        return false;
    }
    unsafe {
        let mason = &(*mason).0;
        let node_id = &(*node).0;

        mason.dirty(node_id.id())
    }
}

#[no_mangle]
pub extern "C" fn mason_node_mark_dirty(mason: *mut CMason, node: *mut CMasonNode) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason);
        let node_id = &(*node).0;

        mason.0.mark_dirty(node_id.id());
    }
}

#[no_mangle]
pub extern "C" fn mason_node_set_pseudo_states(
    mason: *mut CMason,
    node: *mut CMasonNode,
    flags: u16,
) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason);
        let node_id = &(*node).0;

        mason.0.set_pseudo_states(node_id.id(), flags);
    }
}

/// `<details>`/`<summary>` role (0 none, 1 details, 2 summary) and whether a details is open.
#[no_mangle]
pub extern "C" fn mason_node_set_details(
    mason: *mut CMason,
    node: *mut CMasonNode,
    role: u8,
    open: bool,
) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason);
        let node_id = &(*node).0;

        mason.0.set_details(node_id.id(), role, open);
    }
}

#[no_mangle]
pub extern "C" fn mason_node_get_pseudo_states(mason: *mut CMason, node: *mut CMasonNode) -> u16 {
    if mason.is_null() || node.is_null() {
        return 0;
    }
    unsafe {
        let mason = &*mason;
        let node_id = &(*node).0;
        mason.0.get_pseudo_states(node_id.id())
    }
}

#[no_mangle]
pub extern "C" fn mason_node_has_pseudo_state(
    mason: *mut CMason,
    node: *mut CMasonNode,
    flag: u16,
) -> bool {
    if mason.is_null() || node.is_null() {
        return false;
    }
    unsafe {
        let mason = &*mason;
        let node_id = &(*node).0;
        let bits = mason.0.get_pseudo_states(node_id.id());
        (bits & flag) != 0
    }
}

/// Return the node's state buffer as raw pointer + length.
/// The state buffer holds pseudo flags and other per-node state.
#[no_mangle]
pub extern "C" fn mason_node_get_state_buffer(
    mason: *mut CMason,
    node: *mut CMasonNode,
    out_len: *mut usize,
) -> *const u8 {
    if mason.is_null() || node.is_null() {
        if !out_len.is_null() {
            unsafe {
                *out_len = 0;
            }
        }
        return std::ptr::null();
    }
    unsafe {
        let mason = &mut *mason;
        let node_id = &(*node).0;
        let (ptr, len) = mason.0.node_state_data_raw(node_id.id());
        if !out_len.is_null() {
            *out_len = len;
        }
        ptr
    }
}

/// Return a mutable pointer to the node's state buffer.
#[no_mangle]
pub extern "C" fn mason_node_get_state_buffer_mut(
    mason: *mut CMason,
    node: *mut CMasonNode,
    out_len: *mut usize,
) -> *mut u8 {
    if mason.is_null() || node.is_null() {
        if !out_len.is_null() {
            unsafe {
                *out_len = 0;
            }
        }
        return std::ptr::null_mut();
    }
    unsafe {
        let mason = &mut *mason;
        let node_id = &(*node).0;
        let (ptr, len) = mason.0.node_state_data_raw_mut(node_id.id());
        if !out_len.is_null() {
            *out_len = len;
        }
        ptr
    }
}

/// Return an existing pseudo style buffer (read-only raw pointer + length).
/// Returns null if no pseudo buffer exists for the given flags.
#[no_mangle]
pub extern "C" fn mason_node_get_pseudo_style_buffer(
    mason: *mut CMason,
    node: *mut CMasonNode,
    flags: u16,
    out_len: *mut usize,
) -> *const u8 {
    if mason.is_null() || node.is_null() {
        if !out_len.is_null() {
            unsafe {
                *out_len = 0;
            }
        }
        return std::ptr::null();
    }
    unsafe {
        let mason = &(*mason);
        let node_id = &(*node).0;
        let (ptr, len) = mason.0.pseudo_style_data_raw(node_id.id(), flags);
        if !out_len.is_null() {
            *out_len = len;
        }
        ptr
    }
}

/// Prepare (create if needed) and return a mutable pseudo style buffer.
/// Clones from the base style if this is the first call for the given pseudo state.
/// Returns a raw mutable pointer + length for direct buffer writes.
#[no_mangle]
pub extern "C" fn mason_node_prepare_pseudo_style_buffer(
    mason: *mut CMason,
    node: *mut CMasonNode,
    flags: u16,
    out_len: *mut usize,
) -> *mut u8 {
    if mason.is_null() || node.is_null() {
        if !out_len.is_null() {
            unsafe {
                *out_len = 0;
            }
        }
        return std::ptr::null_mut();
    }
    unsafe {
        let mason = &mut *mason;
        let node_id = &(*node).0;
        let (ptr, len) = mason.0.pseudo_style_data_raw_mut(node_id.id(), flags);
        if !out_len.is_null() {
            *out_len = len;
        }
        ptr
    }
}

#[no_mangle]
pub extern "C" fn mason_node_is_children_same(
    mason: *mut CMason,
    node: *mut CMasonNode,
    children: *const *mut CMasonNode,
    children_size: usize,
) -> bool {
    unsafe {
        let mason = &(*mason).0;
        let node_id = &(*node).0;

        if children_size != mason.child_count(node_id.id()) {
            return false;
        }

        let data = children_slice(children, children_size);

        let data: Vec<_> = data
            .iter()
            .map(|v| {
                let node = &*(*v);
                node.0.id()
            })
            .collect();

        mason.is_children_same(node_id.id(), &data)
    }
}

#[no_mangle]
pub extern "C" fn mason_node_remove_children(mason: *mut CMason, node: *mut CMasonNode) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;

        let node_id = &(*node).0;

        mason.remove_children(node_id.id());
    }
}

#[no_mangle]
pub extern "C" fn mason_node_remove_child_at(
    mason: *mut CMason,
    node: *mut CMasonNode,
    index: usize,
) -> *mut CMasonNode {
    if mason.is_null() || node.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node_id = &(*node).0;

        mason
            .remove_child_at_index(node_id.id(), index)
            .map(|v| {
                let ptr = Box::into_raw(Box::new(CMasonNode(v)));
                register_cnode(ptr);
                ptr
            })
            .unwrap_or_else(std::ptr::null_mut)
    }
}

#[no_mangle]
pub extern "C" fn mason_node_remove_child(
    mason: *mut CMason,
    node: *mut CMasonNode,
    child: *mut CMasonNode,
) -> *mut CMasonNode {
    if mason.is_null() || node.is_null() || child.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node_id = &(*node).0;
        let child_id = &(*child).0;

        mason
            .remove_child(node_id.id(), child_id.id())
            .map(|v| {
                let ptr = Box::into_raw(Box::new(CMasonNode(v)));
                register_cnode(ptr);
                ptr
            })
            .unwrap_or_else(std::ptr::null_mut)
    }
}

#[no_mangle]
pub extern "C" fn mason_node_get_children(
    mason: *mut CMason,
    node: *mut CMasonNode,
) -> *mut NodeArray {
    if mason.is_null() || node.is_null() {
        return Box::into_raw(Box::new(Default::default()));
    }
    unsafe {
        let mason = &(*mason).0;
        let node_id = &&(*node).0;

        let buf = mason
            .children(node_id.id())
            .into_iter()
            .map(|v| {
                let ptr = Box::into_raw(Box::new(CMasonNode(v)));
                register_cnode(ptr);
                ptr
            })
            .collect::<Vec<_>>();

        let mut buf = buf.into_boxed_slice();
        let len = buf.len();
        let ret = NodeArray {
            array: buf.as_mut_ptr() as *mut *mut c_void,
            length: len,
        };
        Box::leak(buf);

        Box::into_raw(Box::new(ret))
    }
}

#[cfg(not(target_os = "android"))]
#[no_mangle]
pub extern "C" fn mason_node_set_context(
    mason: *mut CMason,
    node: *mut CMasonNode,
    measure_data: *mut c_void,
    measure: Option<extern "C" fn(*const c_void, c_float, c_float, c_float, c_float) -> c_longlong>,
) {
    if mason.is_null() || node.is_null() {
        return;
    }

    unsafe {
        let mason = &mut (*mason).0;
        let node_id = &(*node).0;
        mason.set_measure(node_id.id(), measure, measure_data);
    }
}

#[cfg(not(target_os = "android"))]
#[no_mangle]
pub extern "C" fn mason_node_remove_context(mason: *mut CMason, node: *mut CMasonNode) {
    if mason.is_null() || node.is_null() {
        return;
    }
    unsafe {
        let mason = &mut (*mason).0;
        let node_id = &(*node);
        mason.set_measure(node_id.0.id(), None, 0 as _);
    }
}

#[cfg(target_vendor = "apple")]
#[no_mangle]
pub extern "C" fn mason_node_set_apple_node(
    mason: *mut CMason,
    node: *mut CMasonNode,
    apple_node: *mut c_void,
) {
    if mason.is_null() || node.is_null() {
        return;
    }

    unsafe {
        let mason = &mut (*mason).0;
        let node_id = &(*node).0;
        mason.set_apple_data(node_id.id(), apple_node);
    }
}

/// Where the scroll container `node` comes to rest for a scroll from `from` to `to`, written to
/// `out` (x, y). False when it doesn't snap. `directional` is a fling or a relative scroll; `port`
/// is the scrollport's width and height when another view scrolls the container, else null.
#[no_mangle]
pub extern "C" fn mason_node_snap_scroll(
    mason: *mut CMason,
    node: *mut CMasonNode,
    from_x: f32,
    from_y: f32,
    to_x: f32,
    to_y: f32,
    max_x: f32,
    max_y: f32,
    directional: bool,
    port: *const f32,
    out: *mut f32,
) -> bool {
    if mason.is_null() || node.is_null() || out.is_null() {
        return false;
    }
    unsafe {
        let scroll = mason_core::SnapScroll {
            from: (from_x, from_y),
            to: (to_x, to_y),
            max: (max_x, max_y),
            directional,
            port: port_of(port),
        };
        write_offset((*mason).0.snap_scroll((*node).0.id(), scroll), out)
    }
}

/// The offset of the scroll container `node` after a layout: what it snapped to stays snapped.
#[no_mangle]
pub extern "C" fn mason_node_resnap_scroll(
    mason: *mut CMason,
    node: *mut CMasonNode,
    x: f32,
    y: f32,
    max_x: f32,
    max_y: f32,
    port: *const f32,
    out: *mut f32,
) -> bool {
    if mason.is_null() || node.is_null() || out.is_null() {
        return false;
    }
    unsafe {
        let at = (*mason)
            .0
            .resnap_scroll((*node).0.id(), (x, y), (max_x, max_y), port_of(port));
        write_offset(at, out)
    }
}

/// An inline element's margins (top, right, bottom, left) in px, percentages against `basis`.
#[no_mangle]
pub extern "C" fn mason_node_inline_margins(
    mason: *mut CMason,
    node: *mut CMasonNode,
    basis: f32,
    out: *mut f32,
) {
    if mason.is_null() || node.is_null() || out.is_null() {
        return;
    }
    unsafe {
        let margins = (*mason).0.inline_margins((*node).0.id(), basis);
        std::ptr::copy_nonoverlapping(margins.as_ptr(), out, 4);
    }
}

/// Where a row, row group or column of a table with space between its cells paints its background:
/// `x, y, width, height` in its box for each of up to `capacity` cells. Returns how many there are,
/// -1 when it paints all of its box.
#[no_mangle]
pub extern "C" fn mason_node_table_backdrop(
    mason: *mut CMason,
    node: *mut CMasonNode,
    out: *mut f32,
    capacity: usize,
) -> i32 {
    if mason.is_null() || node.is_null() || (out.is_null() && capacity != 0) {
        return -1;
    }
    let cells = unsafe { (*mason).0.table_backdrop((*node).0.id()) };
    let Some(cells) = cells else { return -1 };
    for (i, cell) in cells.iter().take(capacity).enumerate() {
        unsafe { std::ptr::copy_nonoverlapping(cell.as_ptr(), out.add(i * 4), 4) };
    }
    cells.len() as i32
}

/// How far the sticky box `node` is held from (`x`, `y`), where it was laid out in `scroller`
/// without the scrolling, once that is scrolled to the offset. `port` as for snapping.
#[no_mangle]
pub extern "C" fn mason_node_sticky_shift(
    mason: *mut CMason,
    node: *mut CMasonNode,
    scroller: *mut CMasonNode,
    x: f32,
    y: f32,
    offset_x: f32,
    offset_y: f32,
    port: *const f32,
    out: *mut f32,
) -> bool {
    if mason.is_null() || node.is_null() || scroller.is_null() || out.is_null() {
        return false;
    }
    unsafe {
        let scroll = mason_core::StickyScroll {
            origin: (x, y),
            offset: (offset_x, offset_y),
            port: port_of(port),
        };
        let by = (*mason)
            .0
            .sticky_shift((*node).0.id(), (*scroller).0.id(), scroll);
        write_offset(Some(by), out)
    }
}

/// Keeps the node's `transform` for `mason_node_placed_in_3d`. Lengths are in units of `scale` layout
/// pixels. Returns whether it is a 3D one.
#[no_mangle]
pub extern "C" fn mason_node_set_transform(
    mason: *mut CMason,
    node: *mut CMasonNode,
    value: *const std::ffi::c_char,
    em: f32,
    rem: f32,
    viewport_width: f32,
    viewport_height: f32,
    scale: f32,
) -> bool {
    if mason.is_null() || node.is_null() {
        return false;
    }
    let basis = mason_core::css::filter::LengthBasis {
        em,
        rem,
        viewport: (viewport_width, viewport_height),
    };
    unsafe {
        let value = match value.is_null() {
            true => Default::default(),
            false => std::ffi::CStr::from_ptr(value).to_string_lossy(),
        };
        (*mason).0.set_transform((*node).0.id(), &value, basis, scale)
    }
}

/// How the node is drawn when it or what is around it is in 3D, else false. `out` takes 11 values:
/// flags (1 replaces its 2D transform, 2 hidden, 4 has a depth), the depth, and a row-major 3x3
/// matrix about its top left corner.
#[no_mangle]
pub extern "C" fn mason_node_placed_in_3d(mason: *mut CMason, node: *mut CMasonNode, out: *mut f32) -> bool {
    if mason.is_null() || node.is_null() || out.is_null() {
        return false;
    }
    unsafe {
        let Some(placed) = (*mason).0.placed_in_3d((*node).0.id()) else {
            return false;
        };
        std::ptr::copy_nonoverlapping(placed.to_array().as_ptr(), out, 11);
    }
    true
}

/// Whether the node's children can move while its own layout stays the same and nothing in it is dirty.
#[no_mangle]
pub extern "C" fn mason_node_moves_children(mason: *mut CMason, node: *mut CMasonNode) -> bool {
    if mason.is_null() || node.is_null() {
        return false;
    }
    unsafe { (*mason).0.moves_children((*node).0.id()) }
}

unsafe fn port_of(port: *const f32) -> Option<(f32, f32)> {
    (!port.is_null()).then(|| (*port, *port.add(1)))
}

unsafe fn write_offset(at: Option<(f32, f32)>, out: *mut f32) -> bool {
    let Some((x, y)) = at else { return false };
    *out = x;
    *out.add(1) = y;
    true
}

/// `scroll-padding` of a scroll container, or `scroll-margin`: top, right, bottom, left into `out`.
#[no_mangle]
pub extern "C" fn mason_node_scroll_edges(
    mason: *mut CMason,
    node: *mut CMasonNode,
    margin: bool,
    port: *const f32,
    out: *mut f32,
) {
    if mason.is_null() || node.is_null() || out.is_null() {
        return;
    }
    unsafe {
        let (mason, id) = (&(*mason).0, (*node).0.id());
        let edges = if margin {
            mason.scroll_margin(id)
        } else {
            mason.scroll_padding(id, port_of(port))
        };
        std::ptr::copy_nonoverlapping(edges.as_ptr(), out, 4);
    }
}
