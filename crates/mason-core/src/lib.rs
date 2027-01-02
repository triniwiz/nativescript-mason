pub use crate::tree::{Id, Tree};

use crate::pass_lock::{RawRwLock, RwLockReadGuard};
use parking_lot::lock_api::MappedRwLockReadGuard;
use slotmap::Key;
use std::ffi::{c_float, c_longlong, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use taffy::ScrollableOverflow;
pub use style_atoms::Atom;

pub static PREFLIGHT_ENABLED: AtomicBool = AtomicBool::new(false);
pub use taffy::geometry::{Line, Point, Rect, Size};
pub use taffy::style::{
    AlignContent, AlignItems, AlignSelf, AvailableSpace, BoxSizing, CompactLength, Dimension,
    Display, FitTolerance, FlexDirection, FlexWrap, Float, GridAutoFlow, GridLanesDirection,
    GridPlacement, GridTemplateArea,
    GridTemplateComponent, GridTemplateRepetition, JustifyContent, LengthPercentage,
    LengthPercentageAuto, MaxTrackSizingFunction, MinTrackSizingFunction, Position,
    RepetitionCount, TextAlign, TrackSizingFunction,
};
pub use taffy::style_helpers::*;
pub use taffy::Layout;
pub use taffy::Overflow;
pub mod keys;
mod layout_cache;
mod node;
mod pass_lock;
pub mod prepared_text;

#[cfg(target_vendor = "apple")]
use crate::node::AppleNode;

pub use crate::node::InlineSegment;
use crate::style::arena::{ArenaStats, StyleHandle, STYLE_BUFFER_SIZE};
pub use crate::style::Style;
pub use node::NodeRef;
pub use node::{DETAILS_ROLE_DETAILS, DETAILS_ROLE_NONE, DETAILS_ROLE_SUMMARY};

pub mod batch;
pub mod css;
pub mod runs;
mod scroll_snap;
pub use scroll_snap::SnapScroll;
mod sticky;
mod table;
pub use sticky::StickyScroll;
mod space;
pub use space::Placed;
#[cfg(feature = "svg")]
pub mod svg;
pub mod style;
mod tree;
mod tree_inline;
pub mod utils;
mod writing_mode;

#[inline]
pub(crate) fn scrollable_overflow_rect_from_size(size: Size<f32>) -> ScrollableOverflow {
    ScrollableOverflow::new(
        Rect {
            left: 0.0,
            right: size.width.max(0.0),
            top: 0.0,
            bottom: size.height.max(0.0),
        },
        Point { x: false, y: false },
    )
}

#[inline]
pub(crate) fn overflow_with_right(o: ScrollableOverflow, right: f32) -> ScrollableOverflow {
    let mut rect = o.rect();
    rect.right = right.max(0.0);
    ScrollableOverflow::new(rect, o.is_reversed())
}

#[inline]
pub(crate) fn overflow_with_bottom(o: ScrollableOverflow, bottom: f32) -> ScrollableOverflow {
    let mut rect = o.rect();
    rect.bottom = bottom.max(0.0);
    ScrollableOverflow::new(rect, o.is_reversed())
}

#[inline]
pub(crate) fn scrollable_overflow_size(rect: ScrollableOverflow) -> Size<f32> {
    Size {
        width: rect.right().max(0.0),
        height: rect.bottom().max(0.0),
    }
}

#[cfg(target_os = "android")]
pub static JVM: std::sync::OnceLock<jni::JavaVM> = std::sync::OnceLock::new();

#[cfg(target_os = "android")]
#[derive(Debug, Clone)]
pub struct JVMCache {
    pub(crate) measure_measure_id: jni::objects::JStaticMethodID,
    pub(crate) node_clazz: jni::objects::GlobalRef,
    pub(crate) node_set_computed_size_id: jni::objects::JStaticMethodID,
    pub object_manager_clazz: jni::objects::GlobalRef,
    pub object_manager_add_id: jni::objects::JStaticMethodID,
}

#[cfg(target_os = "android")]
impl JVMCache {
    pub fn new(
        node_clazz: jni::objects::GlobalRef,
        measure_measure_id: jni::objects::JStaticMethodID,
        node_set_computed_size_id: jni::objects::JStaticMethodID,
        object_manager_clazz: jni::objects::GlobalRef,
        object_manager_add_id: jni::objects::JStaticMethodID,
    ) -> Self {
        Self {
            measure_measure_id,
            node_clazz,
            node_set_computed_size_id,
            object_manager_clazz,
            object_manager_add_id,
        }
    }
}
#[cfg(target_os = "android")]
pub static JVM_CACHE: std::sync::OnceLock<JVMCache> = std::sync::OnceLock::new();

#[cfg(target_os = "android")]
use jni::sys::jint;

#[inline]
fn initialize_pseudo_style_from_base(style: &mut Style) {
    style.prepare_mut();
    let data = style.data_mut();
    data[style::StyleKeys::PSEUDO_SET_MASK_LOW as usize
        ..style::StyleKeys::PSEUDO_SET_MASK_HIGH as usize + 8]
        .fill(0);
}

/// Returns a mutable reference to `slot`, initialising it by cloning `base` if absent.
fn get_or_init_pseudo<'a>(slot: &'a mut Option<Style>, base: &Style) -> &'a mut Style {
    if slot.is_none() {
        let mut s = base.clone();
        initialize_pseudo_style_from_base(&mut s);
        *slot = Some(s);
    } else {
        slot.as_mut().unwrap().prepare_mut();
    }
    slot.as_mut().unwrap()
}

pub struct MeasureOutput;
impl MeasureOutput {
    /// Tagged quiet-NaN payloads for MinContent / MaxContent signaling.
    /// These match the Kotlin `MeasureOutput.MIN_BITS` / `MAX_BITS` constants.
    pub const MIN_BITS: u32 = 0x7FC0_0001;
    pub const MAX_BITS: u32 = 0x7FC0_0002;

    /// Packs two u32 bit patterns into an i64
    pub fn make_bits(width_bits: u32, height_bits: u32) -> i64 {
        ((width_bits as i64) << 32) | (height_bits as i64)
    }
}

impl MeasureOutput {
    pub fn make(width: f32, height: f32) -> i64 {
        let w_bits = width.to_bits();
        let h_bits = height.to_bits();
        (w_bits as i64) << 32 | (h_bits as i64)
    }

    pub fn make_i32(width: i32, height: i32) -> i64 {
        MeasureOutput::make(width as f32, height as f32)
    }

    pub fn get_width(measure_output: i64) -> f32 {
        f32::from_bits((0xFFFFFFFF & (measure_output >> 32)) as u32)
    }

    pub fn get_height(measure_output: i64) -> f32 {
        f32::from_bits((0xFFFFFFFF & measure_output) as u32)
    }
}

fn copy_output(taffy: &Tree, node: Id, output: &mut Vec<f32>) {
    // Hold a single read lock for the entire tree walk instead of acquiring
    // 2 locks per node (layout_raw + inner().children).
    let inner = taffy.inner();
    let use_rounding = inner.use_rounding;
    copy_output_inner(&inner, node, output, use_rounding);
}

fn copy_output_inner(
    inner: &crate::tree::TreeInner,
    node: Id,
    output: &mut Vec<f32>,
    use_rounding: bool,
) {
    let children = inner.children.get(node);
    let len = children.map(|c| c.len()).unwrap_or(0);

    output.reserve(len * 22 + 22);
    push_layout_record(inner, node, len, output, use_rounding);

    if let Some(children) = children {
        for child in children {
            copy_output_inner(inner, *child, output, use_rounding);
        }
    }
}

fn push_layout_record(
    inner: &crate::tree::TreeInner,
    node: Id,
    child_count: usize,
    output: &mut Vec<f32>,
    use_rounding: bool,
) {
    let layout = inner.placed_layout(node, use_rounding);

    let export_h = {
        let h = layout.size.height;
        // Promote a near-zero (degenerate) height to content_size.height when
        // the content itself is larger — avoids invisible collapsed containers.
        if h.abs() <= 1e-6 && layout.scrollable_overflow_rect.bottom() > h {
            layout.scrollable_overflow_rect.bottom()
        } else {
            h
        }
    };

    output.extend_from_slice(&[
        layout.order as f32,
        layout.location.x,
        layout.location.y,
        layout.size.width,
        export_h,
        layout.border.top,
        layout.border.right,
        layout.border.bottom,
        layout.border.left,
        layout.margin.top,
        layout.margin.right,
        layout.margin.bottom,
        layout.margin.left,
        layout.padding.top,
        layout.padding.right,
        layout.padding.bottom,
        layout.padding.left,
        layout.scrollable_overflow_rect.right(),
        layout.scrollable_overflow_rect.bottom(),
        layout.scrollbar_size.width,
        layout.scrollbar_size.height,
        child_count as f32,
    ]);
}

fn copy_output_to_slice_inner(
    inner: &crate::tree::TreeInner,
    node: Id,
    output: &mut [f32],
    position: &mut usize,
    use_rounding: bool,
) {
    let children = inner.children.get(node);
    let len = children.map(|c| c.len()).unwrap_or(0);
    let end = *position + 22;

    // Once the caller's buffer is full, keep walking only to report the exact
    // required length. The caller can then grow its reusable buffer and retry.
    if end <= output.len() {
        let layout = inner.placed_layout(node, use_rounding);
        let export_h = {
            let h = layout.size.height;
            if h.abs() <= 1e-6 && layout.scrollable_overflow_rect.bottom() > h {
                layout.scrollable_overflow_rect.bottom()
            } else {
                h
            }
        };

        output[*position..end].copy_from_slice(&[
            layout.order as f32,
            layout.location.x,
            layout.location.y,
            layout.size.width,
            export_h,
            layout.border.top,
            layout.border.right,
            layout.border.bottom,
            layout.border.left,
            layout.margin.top,
            layout.margin.right,
            layout.margin.bottom,
            layout.margin.left,
            layout.padding.top,
            layout.padding.right,
            layout.padding.bottom,
            layout.padding.left,
            layout.scrollable_overflow_rect.right(),
            layout.scrollable_overflow_rect.bottom(),
            layout.scrollbar_size.width,
            layout.scrollbar_size.height,
            len as f32,
        ]);
    }
    *position = end;

    if let Some(children) = children {
        for child in children {
            copy_output_to_slice_inner(inner, *child, output, position, use_rounding);
        }
    }
}

/// Maps the float sentinel encoding used at FFI boundaries to `AvailableSpace`.
/// `-1.0` → `MinContent`, `-2.0` → `MaxContent`, any other value → `Definite`.
#[inline]
fn f32_to_available_space(v: f32) -> AvailableSpace {
    match v {
        x if x == -1.0 => AvailableSpace::MinContent,
        x if x == -2.0 => AvailableSpace::MaxContent,
        x => AvailableSpace::Definite(x),
    }
}

// todo objc layout

// static mut TREE: Lazy<Rc<RefCell<Tree>>> = Lazy::new(|| Rc::new(RefCell::new(Tree::new())));

#[derive(Debug, Clone)]
pub struct Mason(Tree);

unsafe impl Send for Mason {}

impl Default for Mason {
    fn default() -> Self {
        Self::new()
    }
}

impl Mason {
    pub fn arena_state(&self) -> ArenaStats {
        self.0.inner().style_arena.stats()
    }

    pub fn node_count(&self) -> usize {
        self.0.nodes().len()
    }
    pub fn new() -> Self {
        // 128 measurably undershoots a typical real screen (the perf-audit
        // baseline scenario alone was 287 nodes) - every platform's default
        // init path (Android nativeInit, iOS mason_init, Windows) goes
        // through this constructor, so undersizing here means every app
        // pays several SlotMap/SecondaryMap doubling-reallocation events
        // during its very first layout pass. 512 comfortably covers a
        // single small-to-medium screen without materially increasing
        // memory for trivial ones (each pre-reserved slot is a few hundred
        // bytes, not the multi-KB per-node cost of an actually-populated
        // node - see Node's Style/Cache/inline_measure_cache fields).
        Self::with_capacity(512)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn set_device_scale(&mut self, scale: f32) {
        self.0
            .inner_mut()
            .density
            .store(scale.to_bits(), Ordering::Release);
    }

    pub fn get_device_scale(&self) -> f32 {
        f32::from_bits(self.0.inner().density.load(Ordering::Acquire))
    }

    pub fn with_capacity(size: usize) -> Self {
        Self(Tree::with_capacity(size))
    }

    #[track_caller]
    pub fn create_node(&mut self) -> NodeRef {
        self.0.create_node()
    }

    #[track_caller]
    pub fn create_anonymous_node(&mut self) -> NodeRef {
        self.0.create_anonymous_node()
    }

    #[track_caller]
    pub fn create_text_node(&mut self) -> NodeRef {
        self.0.create_text_node()
    }

    #[track_caller]
    pub fn create_anonymous_text_node(&mut self) -> NodeRef {
        self.0.create_anonymous_text_node()
    }

    #[track_caller]
    pub fn create_image_node(&mut self) -> NodeRef {
        self.0.create_image_node()
    }

    #[track_caller]
    pub fn create_line_break_node(&mut self) -> NodeRef {
        self.0.create_line_break_node()
    }

    #[track_caller]
    pub fn create_list_item_node(&mut self) -> NodeRef {
        self.0.create_list_item_node()
    }

    #[track_caller]
    pub fn create_button_node(&mut self) -> NodeRef {
        self.0.create_button_node()
    }

    pub fn prepare_mut(&mut self, node: &NodeRef) {
        self.0.prepare_mut(node.id.into())
    }

    #[cfg(not(any(target_os = "android", target_vendor = "apple")))]
    #[track_caller]
    pub fn node_state_data(&mut self, node: Id) -> &[u8] {
        self.0
            .nodes()
            .get(node)
            .map(|data| unsafe {
                std::slice::from_raw_parts(data.state.as_ptr(), data.state.len())
            })
            .unwrap_or(&[])
    }

    #[cfg(target_os = "android")]
    #[track_caller]
    pub fn node_state_data(&mut self, node: Id) -> jni::sys::jint {
        self.0
            .nodes_mut()
            .get_mut(node)
            .map(|data| data.state_buffer)
            .unwrap_or(-1 as _)
    }

    #[cfg(not(any(target_os = "android", target_vendor = "apple")))]
    #[track_caller]
    pub fn style_data(&mut self, node: Id) -> &[u8] {
        self.0
            .nodes()
            .get(node)
            .map(|data| {
                let (ptr, len) = data.style().raw();
                unsafe { std::slice::from_raw_parts(ptr, len) }
            })
            .unwrap_or(&[])
    }

    /// Test helper: query whether a node has its virtual bit set.
    pub fn is_node_virtual(&self, node: Id) -> bool {
        self.0
            .nodes()
            .get(node)
            .map(|n| n.is_virtual())
            .unwrap_or(false)
    }

    /// Test helper: query whether a node's style marks it as a list-item.
    pub fn is_node_list_item(&self, node: Id) -> bool {
        self.0
            .nodes()
            .get(node)
            .map(|n| n.style().get_item_is_list_item())
            .unwrap_or(false)
    }

    #[track_caller]
    pub fn pseudo_style_data_raw(&self, node: Id, flags: u16) -> (*const u8, usize) {
        self.0
            .nodes()
            .get(node)
            .and_then(|node| {
                node.pseudo_styles
                    .as_ref()
                    .and_then(|p| p.resolve(flags))
                    .map(|s| s.raw())
            })
            .unwrap_or((0 as _, 0))
    }

    /// Prepare and return a mutable pseudo style buffer for `node` matching `flags`.
    /// This will create the pseudo Style slot (cloned from base style) if missing
    /// and call `prepare_mut()` on it so callers can safely mutate the raw buffer.
    #[track_caller]
    pub fn pseudo_style_data_raw_mut(&mut self, node: Id, flags: u16) -> (*mut u8, usize) {
        self.0
            .nodes_mut()
            .get_mut(node)
            .and_then(|node| {
                if node.pseudo_styles.is_none() {
                    node.pseudo_styles = Some(Box::new(node::PseudoStyles::default()));
                }
                node.pseudo_styles
                    .as_mut()
                    .unwrap()
                    .resolve_or_create_mut(flags, &node.style, initialize_pseudo_style_from_base)
                    .map(|s| s.raw_mut())
            })
            .unwrap_or((0 as _, 0))
    }

    /// Gives the node its own style slot if it shares one; returns the slot index.
    pub fn prepare_style_slot(&mut self, node: Id) -> Option<usize> {
        let mut nodes = self.0.nodes_mut();
        Some(nodes.get_mut(node)?.style_mut().slot())
    }

    /// The node's current style slot index (a shared default until its first write).
    pub fn style_slot(&self, node: Id) -> Option<usize> {
        self.0.nodes().get(node).map(|n| n.style().slot())
    }

    /// The slot index of the node's existing pseudo-class style for `flags`.
    pub fn pseudo_style_slot(&self, node: Id, flags: u16) -> Option<usize> {
        self.0
            .nodes()
            .get(node)
            .and_then(|n| n.pseudo_styles.as_ref().and_then(|p| p.resolve(flags)).map(|s| s.slot()))
    }

    /// Creates the node's pseudo-class style for `flags` from its base style if missing; returns its slot index.
    pub fn prepare_pseudo_style_slot(&mut self, node: Id, flags: u16) -> Option<usize> {
        let mut nodes = self.0.nodes_mut();
        let node = nodes.get_mut(node)?;
        if node.pseudo_styles.is_none() {
            node.pseudo_styles = Some(Box::new(crate::node::PseudoStyles::default()));
        }
        node.pseudo_styles
            .as_mut()
            .unwrap()
            .resolve_or_create_mut(flags, &node.style, initialize_pseudo_style_from_base)
            .map(|s| s.slot())
    }

    /// The bytes of one arena chunk (64 style slots), or None past the last chunk.
    pub fn style_chunk_ptr(&mut self, chunk: usize) -> Option<*mut u8> {
        self.0.inner_mut().style_arena.chunk_ptr(chunk)
    }

    #[track_caller]
    pub fn style_data_raw(&self, node: Id) -> (*const u8, usize) {
        self.0
            .nodes()
            .get(node)
            .map(|data| data.style().raw())
            .unwrap_or((0 as _, 0))
    }

    #[track_caller]
    pub fn style_data_raw_mut(&mut self, node: Id) -> (*mut u8, usize) {
        self.0
            .nodes_mut()
            .get_mut(node)
            .map(|data| data.style_mut().raw_mut())
            .unwrap_or((0 as _, 0))
    }

    #[track_caller]
    pub fn node_state_data_raw(&self, node: Id) -> (*const u8, usize) {
        self.0
            .nodes()
            .get(node)
            .map(|data| (data.state.as_ptr(), data.state.len()))
            .unwrap_or((0 as _, 0))
    }

    #[track_caller]
    pub fn node_state_data_raw_mut(&mut self, node: Id) -> (*mut u8, usize) {
        self.0
            .nodes_mut()
            .get_mut(node)
            .map(|data| (data.state.as_mut_ptr(), data.state.len()))
            .unwrap_or((0 as _, 0))
    }

    #[cfg(target_os = "android")]
    #[track_caller]
    pub fn set_measure(&mut self, node: Id, measure: jni::sys::jint) {
        let has_measure = measure != -1;
        if let Some(nd) = self.0.node_data_mut().get_mut(node) {
            nd.measure = measure;
        }
        if let Some(n) = self.0.nodes_mut().get_mut(node) {
            n.has_measure = has_measure;
            n.measures_with_text_engine = false;
        }
        // measure fn changed; invalidate cached layout
        self.0.mark_dirty(node);
    }

    #[cfg(target_os = "android")]
    #[track_caller]
    pub fn set_text_engine_measure(&mut self, node: Id, measure: jni::sys::jint) {
        self.set_measure(node, measure);
        if let Some(n) = self.0.nodes_mut().get_mut(node) {
            n.measures_with_text_engine = true;
        }
    }

    /// Measures the node from `text` instead of its JVM measure, or from the JVM measure again
    /// when `text` is `None`. Takes the node data's write lock, so never call it during a compute.
    #[cfg(target_os = "android")]
    pub fn set_prepared_text(&mut self, node: Id, text: Option<prepared_text::PreparedText>) {
        if let Some(nd) = self.0.node_data_mut().get_mut(node) {
            // A node with inline segments lays out from them, and segments the JVM measure sent
            // for earlier content can name children since removed.
            if text.is_some() {
                nd.inline_segments.get_mut().clear();
            }
            nd.prepared_text = text.map(std::sync::Arc::new);
        }
        self.0.mark_dirty(node);
    }

    #[cfg(target_os = "android")]
    pub fn prepared_text_drawn_layout(
        &self,
        node: Id,
        content_width: f32,
        view_width: f32,
        width_from_parent: bool,
    ) -> Option<prepared_text::DrawnLayout> {
        let nodes = self.0.node_data();
        let text = nodes.get(node)?.prepared_text.as_ref()?;
        Some(text.drawn_layout(content_width, view_width, width_from_parent))
    }

    /// Alias for [`set_measure`]; kept for ABI compatibility.
    #[cfg(target_os = "android")]
    #[track_caller]
    #[deprecated(since = "0.0.0", note = "use set_measure instead")]
    pub fn setup(&mut self, node: Id, measure: jni::sys::jint) {
        self.set_measure(node, measure);
    }

    #[cfg(not(target_os = "android"))]
    #[track_caller]
    pub fn set_measure(
        &mut self,
        node: Id,
        measure: Option<
            extern "C" fn(*const c_void, c_float, c_float, c_float, c_float) -> c_longlong,
        >,
        data: *mut c_void,
    ) {
        let has_measure = measure.is_some();

        if let Some(node) = self.0.node_data_mut().get_mut(node) {
            node.measure = measure;
            node.data = data;

            // #[cfg(target_vendor = "apple")]
            // if let Some(apple_node) = AppleNode::from_ptr(data as *mut _) {
            //     node.apple_data = Some(apple_node);
            // }
        }

        if let Some(node) = self.0.nodes_mut().get_mut(node) {
            node.has_measure = has_measure;
        }
        // measure fn changed; invalidate cached layout
        self.0.mark_dirty(node);
    }

    #[cfg(target_vendor = "apple")]
    #[track_caller]
    pub fn set_apple_data(&mut self, node: Id, data: *mut c_void) {
        if let Some(node) = self.0.node_data_mut().get_mut(node) {
            if data.is_null() {
                node.apple_data = None;
            } else if let Some(apple_node) = AppleNode::from_ptr(data as *mut _) {
                node.apple_data = Some(apple_node);
            }
        }
    }

    #[cfg(target_os = "android")]
    #[track_caller]
    pub fn set_android_node(&mut self, node: Id, android_node: Option<jni::sys::jint>) {
        if let Some(node) = self.0.node_data_mut().get_mut(node) {
            node.android_data = android_node.map(|id| node::AndroidNode {
                id,
                last_computed_size: None,
            });
        }
    }

    #[cfg(target_os = "android")]
    #[track_caller]
    pub fn clear_android_node(&mut self, node: Id) {
        if let Some(node) = self.0.node_data_mut().get_mut(node) {
            node.android_data = None;
        }
    }

    #[cfg(target_os = "android")]
    #[track_caller]
    /// Return the Android-side node id associated with `node`, if one was set.
    pub fn get_android_node(&self, node: Id) -> Option<jint> {
        if let Some(data) = self.0.node_data().get(node) {
            data.android_data.map(|n| n.id)
        } else {
            None
        }
    }

    pub fn layout(&self, node_id: Id) -> Vec<f32> {
        // Reuse a thread-local scratch buffer across calls instead of walking
        // the tree into a fresh, zero-capacity Vec every time - the walk in
        // copy_output grows the buffer incrementally as it recurses, which
        // otherwise reallocates repeatedly on every single `layout()` call.
        // The final clone is still one allocation (this fn's signature
        // returns an owned Vec), but that's one copy instead of several
        // grow-and-copy steps during the walk itself.
        thread_local! {
            static SCRATCH: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        SCRATCH.with(|scratch| {
            let mut output = scratch.borrow_mut();
            output.clear();
            copy_output(&self.0, node_id, &mut output);
            output.clone()
        })
    }

    /// Same records as `layout`, but only `node` and its direct children, each
    /// reported with zero children.
    pub fn layout_shallow(&self, node_id: Id) -> Vec<f32> {
        let inner = self.0.inner();
        let use_rounding = inner.use_rounding;
        let children = inner.children.get(node_id);
        let len = children.map(|c| c.len()).unwrap_or(0);
        let mut output = Vec::with_capacity((len + 1) * 22);
        push_layout_record(&inner, node_id, len, &mut output, use_rounding);
        if let Some(children) = children {
            for child in children {
                push_layout_record(&inner, *child, 0, &mut output, use_rounding);
            }
        }
        output
    }

    /// Writes the flattened layout into caller-owned storage and returns the
    /// number of floats required. If the slice is too small, its contents are
    /// incomplete and the caller should grow it to the returned length and retry.
    pub fn layout_into(&self, node_id: Id, output: &mut [f32]) -> usize {
        let inner = self.0.inner();
        let use_rounding = inner.use_rounding;
        let mut position = 0;
        copy_output_to_slice_inner(&inner, node_id, output, &mut position, use_rounding);
        position
    }

    pub fn layout_raw(&self, node_id: Id) -> Layout {
        let inner = self.0.inner();
        inner.placed_layout(node_id, inner.use_rounding)
    }

    /// The writing mode `node_id` lays its text out in: its own, else the nearest ancestor's.
    pub fn resolved_writing_mode(&self, node_id: Id) -> crate::style::WritingMode {
        crate::tree::resolved_writing_mode(&self.0.inner(), node_id)
    }

    /// `text-orientation` for `node_id`'s vertical text, inherited like the writing mode:
    /// 0 mixed, 1 upright, 2 sideways.
    pub fn resolved_text_orientation(&self, node_id: Id) -> u8 {
        crate::tree::resolved_text_orientation(&self.0.inner(), node_id)
    }

    /// `white-space` for `node_id`, inherited: 0 normal, 1 pre, 2 pre-wrap, 3 pre-line, 4 nowrap.
    pub fn resolved_white_space(&self, node_id: Id) -> u8 {
        crate::tree::resolved_white_space(&self.0.inner(), node_id)
    }

    /// `text-spacing-trim` for `node_id`, inherited: 0 normal, 1 space-all, 2 space-first,
    /// 3 trim-start, 4 trim-both, 5 trim-all, 6 auto.
    pub fn resolved_text_spacing_trim(&self, node_id: Id) -> u8 {
        crate::tree::resolved_text_spacing_trim(&self.0.inner(), node_id)
    }

    /// `text-combine-upright` for `node_id`, inherited: 0 none, 1 all, 2-4 digits.
    pub fn resolved_text_combine_upright(&self, node_id: Id) -> u8 {
        crate::tree::resolved_text_combine_upright(&self.0.inner(), node_id)
    }

    /// Whether the box's content starts at its right and scrolls to the left: vertical-rl, or
    /// horizontal right-to-left. `scrollLeft` counts from there, and is negative.
    pub fn scrolls_from_right(&self, node_id: Id) -> bool {
        match self.resolved_writing_mode(node_id) {
            crate::style::WritingMode::HorizontalTb => self.is_rtl(node_id),
            mode => mode == crate::style::WritingMode::VerticalRl,
        }
    }

    pub fn is_rtl(&self, node_id: Id) -> bool {
        matches!(
            crate::tree::resolved_direction(&self.0.inner(), node_id),
            taffy::style::Direction::Rtl
        )
    }

    pub fn unrounded_size(&self, node_id: Id) -> Size<f32> {
        self.0
            .nodes()
            .get(node_id)
            .map(|n| n.unrounded_layout.size)
            .unwrap_or(Size::ZERO)
    }

    /// Return transient float rects for a container as a flat `[left, top, right, bottom, …]` vec.
    pub fn get_float_rects(&self, container_id: Id) -> Vec<f32> {
        self.0
            .get_float_rects_simple(container_id)
            .map(|rects| {
                let mut out = Vec::with_capacity(rects.len() * 4);
                for r in rects {
                    out.extend_from_slice(&[r.left, r.top, r.right, r.bottom]);
                }
                out
            })
            .unwrap_or_default()
    }

    /// Float exclusions for text in a container as a flat
    /// `[left, top, width, height, side]` vec: margin boxes in the container's
    /// content box, `side` 1 for left and 2 for right.
    pub fn get_float_exclusions(&self, container_id: Id) -> Vec<f32> {
        self.0
            .get_float_rects(container_id)
            .map(|rects| {
                let mut out = Vec::with_capacity(rects.len() * 5);
                for r in rects {
                    let [ml, mr, mt, mb] = r.margin;
                    let side = match r.side {
                        Float::Left => 1.0,
                        Float::Right => 2.0,
                        _ => 0.0,
                    };
                    out.extend_from_slice(&[
                        r.left - ml,
                        r.top - mt,
                        r.right + ml + mr,
                        r.bottom + mt + mb,
                        side,
                    ]);
                }
                out
            })
            .unwrap_or_default()
    }

    /// Marks a node as a line of its parent's inline content, made by the platform.
    pub fn set_anonymous(&mut self, id: Id, value: bool) {
        if let Some(node) = self.0.inner_mut().nodes.get_mut(id) {
            node.is_anonymous = value;
        }
    }

    /// The floats beside a text; see `TreeInner::floats_beside`.
    pub fn get_floats_beside(&self, text: Id) -> Vec<f32> {
        self.0.inner().floats_beside(text)
    }

    /// Return float rects including the `node` id for each rect so callers
    /// can correlate rects with author nodes. Each entry is a tuple
    /// `(Id, left, top, right, bottom)` in engine logical units.
    pub fn get_float_rects_with_nodes(&self, container_id: Id) -> Vec<(Id, f32, f32, f32, f32)> {
        if let Some(rects) = self.0.get_float_rects(container_id) {
            rects
                .into_iter()
                .map(|r| (r.node, r.left, r.top, r.right, r.bottom))
                .collect()
        } else {
            Vec::new()
        }
    }

    pub fn get_float_rects_with_node_ids(&self, container_id: Id) -> Vec<(i64, i64, i64)> {
        if let Some(rects) = self.0.get_float_rects(container_id) {
            rects
                .into_iter()
                .map(|r| {
                    (
                        r.node.data().as_ffi() as i64,
                        MeasureOutput::make(r.left, r.top),
                        MeasureOutput::make(r.right, r.bottom),
                    )
                })
                .collect()
        } else {
            Vec::new()
        }
    }

    pub fn compute_layout(&mut self, node_id: Id, available_space: Size<AvailableSpace>) {
        let use_rounding = self.0.use_rounding();
        self.0
            .compute_layout(node_id.into(), available_space, use_rounding);
    }

    pub fn compute(&mut self, node_id: Id) {
        self.compute_layout(node_id, Size::max_content());
    }

    pub fn compute_min(&mut self, node_id: Id) {
        self.compute_layout(node_id, Size::min_content());
    }

    /// See `TreeInner::moves_children`: a host that skips boxes whose own layout didn't change has to
    /// place the children of this one again.
    pub fn moves_children(&self, node_id: Id) -> bool {
        self.0.inner().moves_children(node_id)
    }

    /// See `Tree::set_stretch_root`: a list row fills the row width like a block-level box.
    pub fn set_stretch_root(&mut self, node_id: Id, value: bool) {
        self.0.set_stretch_root(node_id, value);
    }

    pub fn compute_wh(&mut self, node_id: Id, width: f32, height: f32) {
        let size = Size {
            width: f32_to_available_space(width),
            height: f32_to_available_space(height),
        };
        self.compute_layout(node_id, size);
    }

    #[inline]
    pub fn compute_size(&mut self, node_id: Id, size: Size<AvailableSpace>) {
        self.compute_layout(node_id, size);
    }

    pub fn append(&mut self, node_id: Id, child: Id) {
        self.0.append(node_id, child);
    }

    pub fn append_node(&mut self, node_id: Id, node_ids: &[Id]) {
        self.0.append_children(node_id, node_ids);
    }

    pub fn remove_node(&mut self, parent: Id, node: Id) -> Option<NodeRef> {
        self.0.remove(parent, node)
    }

    pub fn append_segment(&mut self, node: Id, segment: InlineSegment) {
        if let Some(data) = self.0.node_data().get(node) {
            data.inline_segments.lock().push(segment);
        }
        // Invalidate cached layout, but not mid-pass; see `tree::in_layout_pass`.
        if !crate::tree::in_layout_pass() {
            self.0.mark_dirty(node);
        }
    }

    pub fn clear_segments(&mut self, node: Id) {
        if let Some(data) = self.0.node_data().get(node) {
            data.inline_segments.lock().clear();
        }
        // Same reasoning as `set_segments`.
        if !crate::tree::in_layout_pass() {
            self.0.mark_dirty(node);
        }
    }

    pub fn set_segments(&mut self, node: Id, segments: Vec<InlineSegment>) {
        if let Some(data) = self.0.node_data().get(node) {
            *data.inline_segments.lock() = segments;
        }
        // A measure callback pushing back the segments it just resolved is the
        // pass writing to itself, not a content change; see `tree::in_layout_pass`.
        if !crate::tree::in_layout_pass() {
            self.0.mark_dirty(node);
        }
    }

    pub fn get_segments(&self, node: Id) -> Vec<InlineSegment> {
        self.0
            .node_data()
            .get(node)
            .map(|data| data.inline_segments.lock().clone())
            .unwrap_or_default()
    }

    pub fn set_children(&mut self, parent: Id, children: &[Id]) {
        self.0.set_children(parent, children);
    }

    pub fn add_children(&mut self, node: Id, children: &[Id]) {
        self.append_children(node, children);
    }

    pub fn append_children(&mut self, node: Id, children: &[Id]) {
        self.0.append_children(node, children)
    }

    pub fn prepend_children(&mut self, node: Id, children: &[Id]) {
        self.0.prepend_children(node, children)
    }

    pub fn print_tree(&self, node: Id) {
        self.0.print_tree(node);
    }

    pub fn add_child(&mut self, node: Id, child: Id) {
        self.append(node, child)
    }

    pub fn prepend(&mut self, node: Id, child: Id) {
        self.0.prepend(node, child)
    }

    pub fn add_child_at_index(&mut self, node: Id, child: Id, index: usize) {
        self.0.add_child_at_index(node, child, index);
    }

    pub fn replace_child_at_index(&mut self, node: Id, child: Id, index: usize) -> Option<NodeRef> {
        self.0.replace_child_at_index(node, child, index)
    }

    pub fn insert_child_before(&mut self, node: Id, child: Id, reference: Id) {
        self.0.insert_before(node, child, reference);
    }

    pub fn insert_child_after(&mut self, node: Id, child: Id, reference: Id) {
        self.0.insert_after(node, child, reference);
    }

    pub fn remove_child(&mut self, node: Id, child: Id) -> Option<NodeRef> {
        self.0.remove(node, child)
    }

    pub fn remove_child_at_index(&mut self, node: Id, index: usize) -> Option<NodeRef> {
        self.0.remove_child_at_index(node, index)
    }

    pub fn remove_children(&mut self, node: Id) {
        self.0.remove_all(node)
    }

    pub fn is_children_same(&self, node: Id, children: &[Id]) -> bool {
        self.0.is_children_same(node, children)
    }

    pub fn children(&self, node: Id) -> Vec<NodeRef> {
        self.0.children(node)
    }

    /// The node an out-of-flow box was laid out in, when that is not its tree parent. `None` for in-flow nodes, and where the containing block is the tree parent.
    pub fn containing_block(&self, node: Id) -> Option<Id> {
        self.0.containing_block(node)
    }

    /// From the bottom of a laid-out box to the baseline it sits on in a line.
    pub fn inline_baseline(&self, node: Id) -> f32 {
        self.0.get_child_baseline(node)
    }

    /// The margins of an inline element (top, right, bottom, left), logical sides and `calc()`
    /// resolved, percentages against `basis`. A span drawn as part of its line is never laid out,
    /// so the line makes room for them.
    pub fn inline_margins(&self, node: Id, basis: f32) -> [f32; 4] {
        use taffy::ResolveOrZero;
        let inner = self.0.inner();
        let Some(n) = inner.nodes.get(node) else {
            return [0.0; 4];
        };
        let margin = n.style().get_margin_em(inner.margin_em_basis(node));
        [margin.top, margin.right, margin.bottom, margin.left]
            .map(|side| side.resolve_or_zero(Some(basis), crate::style::utils::resolve_calc))
    }

    pub fn dirty(&self, node: Id) -> bool {
        self.0.dirty(node)
    }

    pub fn mark_dirty(&mut self, node: Id) {
        self.0.mark_dirty(node)
    }

    /// `<details>`/`<summary>` role (`node::DETAILS_ROLE_*`) and, for a details, whether it's
    /// open. A closed details lays out only its first summary.
    pub fn set_details(&mut self, node: Id, role: u8, open: bool) {
        self.0.set_details(node, role, open)
    }

    /// Whether a closed `<details>` hides this node (as of the last layout pass).
    pub fn is_hidden(&self, node: Id) -> bool {
        self.0.nodes().get(node).is_some_and(|n| n.is_hidden())
    }

    /// Set the pseudo-state bitmask for a node and mark it dirty.
    pub fn set_pseudo_states(&mut self, node: Id, flags: u16) {
        if let Some(node) = self.0.nodes_mut().get_mut(node) {
            node.set_pseudo_states(crate::node::PseudoStates::from_bits_truncate(flags));
            node.mark_dirty();
        }
    }

    /// Read the pseudo-state bitmask for a node.
    pub fn get_pseudo_states(&self, node: Id) -> u16 {
        if let Some(node) = self.0.nodes().get(node) {
            node.get_pseudo_states().bits()
        } else {
            0
        }
    }

    pub fn child_count(&self, node: Id) -> usize {
        self.0.child_count(node)
    }

    pub fn child_at_index(&self, node: Id, index: usize) -> Option<NodeRef> {
        self.0.child_at(node, index)
    }

    pub fn style(&self, node: Id) -> Option<MappedRwLockReadGuard<'_, RawRwLock, Style>> {
        RwLockReadGuard::try_map(self.0 .0.read(), |data| {
            data.nodes.get(node).map(|node| node.style())
        })
        .ok()
    }

    pub fn buffer_raw_mut_from(&mut self, handle: u64) -> Option<(*mut u8, usize)> {
        let mut reader = self.0 .0.write();
        reader
            .style_arena
            .get_ptr_mut_opt(StyleHandle::from_raw(handle))
            .map(|buffer| (buffer, STYLE_BUFFER_SIZE))
    }

    pub fn with_style<F>(&self, node: Id, func: F)
    where
        F: FnOnce(&Style),
    {
        self.0.with_style(node, func)
    }

    pub fn set_background(&mut self, node: Id, prop: css::background::BgProperty, value: &str) -> Option<Vec<u8>> {
        self.0.set_background(node, prop, value)
    }

    pub fn background_buffer(&self, node: Id) -> Vec<u8> {
        self.0.background_buffer(node)
    }

    pub fn background_css(&self, node: Id, prop: css::background::BgProperty) -> String {
        self.0.background_css(node, prop)
    }

    pub fn with_style_mut<F>(&mut self, node: Id, func: F)
    where
        F: FnOnce(&mut Style),
    {
        self.0.with_style_mut(node, func)
    }

    /// Prepare and invoke `func` on a mutable pseudo `Style` for `node` matching `flags`.
    /// Creates the pseudo slot (cloned from base style) if absent.
    #[track_caller]
    pub fn with_pseudo_style_mut<F>(&mut self, node: Id, flags: u16, func: F)
    where
        F: FnOnce(&mut Style),
    {
        use crate::node::PseudoStates;
        let mut nodes = self.0.nodes_mut();
        let Some(node) = nodes.get_mut(node) else {
            return;
        };

        let bits = PseudoStates::from_bits_truncate(flags);
        if bits.is_empty() {
            node.style.prepare_mut();
            func(&mut node.style);
            return;
        }

        if node.pseudo_styles.is_none() {
            node.pseudo_styles = Some(Box::new(crate::node::PseudoStyles::default()));
        }
        let base = node.style.clone();
        let p = node.pseudo_styles.as_mut().unwrap();

        let slot = if bits.contains(PseudoStates::HOVER) {
            &mut p.hover
        } else if bits.contains(PseudoStates::ACTIVE) {
            &mut p.active
        } else if bits.contains(PseudoStates::FOCUS) {
            &mut p.focus
        } else if bits.contains(PseudoStates::FOCUS_WITHIN) {
            &mut p.focus_within
        } else if bits.contains(PseudoStates::FOCUS_VISIBLE) {
            &mut p.focus_visible
        } else if bits.contains(PseudoStates::DISABLED) {
            &mut p.disabled
        } else if bits.contains(PseudoStates::CHECKED) {
            &mut p.checked
        } else {
            return;
        };

        func(get_or_init_pseudo(slot, &base));
    }
    pub fn get_root(&self, node: Id) -> Option<NodeRef> {
        self.0.root(node)
    }

    /// Whether the node has no parent. Cheaper than comparing against `get_root`, which walks
    /// the whole parent chain and builds a `NodeRef`.
    pub fn is_root(&self, node: Id) -> bool {
        self.0.parents().get(node).copied().flatten().is_none()
    }

    pub fn reset_arena_defaults(&mut self) {
        self.0.reset_arena_defaults();
    }
}

#[doc(hidden)]
pub mod test_helpers {
    use super::Id;
    use std::sync::{Mutex, OnceLock};

    type CB = Box<dyn Fn(Id, f32, f32) + Send + Sync>;

    static CALLBACK: OnceLock<Mutex<Option<CB>>> = OnceLock::new();

    pub fn set_computed_size_callback(cb: Option<CB>) {
        let m = CALLBACK.get_or_init(|| Mutex::new(None));
        let mut guard = m.lock().unwrap();
        *guard = cb;
    }

    pub fn call_computed_size(id: Id, width: f32, height: f32) {
        if let Some(m) = CALLBACK.get() {
            if let Some(cb) = &*m.lock().unwrap() {
                cb(id, width, height);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_into_matches_owned_layout_and_reports_required_length() {
        let mut mason = Mason::new();
        let root = mason.create_node();
        let child = mason.create_node();
        mason.append_node(root.id(), &[child.id()]);
        mason.compute(root.id());

        let expected = mason.layout(root.id());
        let mut undersized = vec![0.0; expected.len() - 1];
        assert_eq!(
            mason.layout_into(root.id(), &mut undersized),
            expected.len()
        );

        let mut output = vec![0.0; expected.len()];
        assert_eq!(mason.layout_into(root.id(), &mut output), expected.len());
        assert_eq!(output, expected);
    }
    use crate::style::DisplayMode;
    use std::ffi::{c_float, c_longlong, c_void};

    extern "C" fn test_measure(
        _data: *const c_void,
        _known_w: c_float,
        _known_h: c_float,
        _avail_w: c_float,
        _avail_h: c_float,
    ) -> c_longlong {
        MeasureOutput::make(200.0, 20.0)
    }

    extern "C" fn test_measure_parent_text(
        _data: *const c_void,
        _known_w: c_float,
        _known_h: c_float,
        _avail_w: c_float,
        _avail_h: c_float,
    ) -> c_longlong {
        MeasureOutput::make(150.0, 12.0)
    }

    #[test]
    fn inline_text_segments_compute_size() {
        let mut mason = Mason::new();

        let parent = mason.create_text_node();
        let pid = parent.id();

        mason.set_segments(
            pid,
            vec![
                InlineSegment::Text {
                    flags: 0,
                    width: 50.0,
                    ascent: 10.0,
                    descent: 2.0,
                },
                InlineSegment::Text {
                    flags: 0,
                    width: 100.0,
                    ascent: 10.0,
                    descent: 2.0,
                },
            ],
        );

        mason.set_measure(pid, Some(test_measure_parent_text), std::ptr::null_mut());

        mason.compute(pid);
        let out = mason.layout(pid);

        let width = out[3];
        let height = out[4];

        assert!((width - 150.0).abs() < 0.001, "unexpected width: {}", width);
        assert!(
            (height - 12.0).abs() < 0.001,
            "unexpected height: {}",
            height
        );
    }

    #[test]
    fn layout_shallow_matches_deep_records_one_level_down() {
        const RECORD: usize = 22;
        const CHILD_COUNT: usize = RECORD - 1;
        let mut mason = Mason::new();
        let root = mason.create_node();
        let a = mason.create_node();
        let b = mason.create_node();
        let grandchild = mason.create_node();
        mason.append_node(a.id(), &[grandchild.id()]);
        mason.append_node(root.id(), &[a.id(), b.id()]);
        mason.set_measure(grandchild.id(), Some(test_measure), std::ptr::null_mut());
        mason.compute(root.id());

        let deep = mason.layout(root.id());
        let shallow = mason.layout_shallow(root.id());
        assert_eq!(shallow.len(), 3 * RECORD);
        assert_eq!(shallow[..RECORD], deep[..RECORD], "root record");

        // Deep order is root, a, grandchild, b.
        let (a_deep, b_deep) = (&deep[RECORD..2 * RECORD], &deep[3 * RECORD..4 * RECORD]);
        let (a_shallow, b_shallow) = (&shallow[RECORD..2 * RECORD], &shallow[2 * RECORD..]);
        assert_eq!(a_deep[CHILD_COUNT], 1.0);
        assert_eq!(
            a_shallow[CHILD_COUNT], 0.0,
            "children are reported without their own children"
        );
        assert_eq!(a_shallow[..CHILD_COUNT], a_deep[..CHILD_COUNT]);
        assert_eq!(b_shallow, b_deep);
    }

    #[test]
    fn removed_node_releases_its_block_measure_entry() {
        let mut mason = Mason::new();
        let root = mason.create_node();
        mason.with_style_mut(root.id(), |s| s.set_display(Display::Block));
        let child = mason.create_node();
        let cid = child.id();
        mason.append_node(root.id(), &[cid]);
        mason.set_measure(cid, Some(test_measure), std::ptr::null_mut());

        mason.compute(root.id());
        let uid = mason.0.inner().uid;
        assert!(
            crate::tree::block_measure_cached(uid, cid),
            "measure result cached"
        );

        let removed = mason.remove_child(root.id(), cid);
        drop(removed);
        drop(child);
        assert!(
            !crate::tree::block_measure_cached(uid, cid),
            "entry released with the node"
        );
    }

    extern "C" fn image_measure_2x1(
        _data: *const c_void,
        known_w: c_float,
        known_h: c_float,
        _avail_w: c_float,
        _avail_h: c_float,
    ) -> c_longlong {
        if !known_w.is_nan() && known_h.is_nan() {
            return MeasureOutput::make(known_w, known_w / 2.0);
        }
        MeasureOutput::make(120.0, 60.0)
    }

    #[test]
    fn inline_image_with_a_width_keeps_its_ratio() {
        let mut mason = Mason::new();
        let root = mason.create_node();
        let bx = mason.create_text_node();
        let img = mason.create_image_node();
        mason.with_style_mut(root.id(), |s| s.set_display(Display::Block));
        mason.with_style_mut(bx.id(), |s| {
            s.set_display(Display::Block);
            s.set_size(Size {
                width: Dimension::length(110.0),
                height: Dimension::auto(),
            });
        });
        mason.with_style_mut(img.id(), |s| {
            s.set_size(Size {
                width: Dimension::length(110.0),
                height: Dimension::auto(),
            })
        });
        mason.set_segments(
            bx.id(),
            vec![InlineSegment::InlineChild {
                id: Some(img.id()),
                baseline: 0.0,
            }],
        );
        mason.append_node(root.id(), &[bx.id()]);
        mason.append_node(bx.id(), &[img.id()]);
        mason.set_measure(img.id(), Some(image_measure_2x1), std::ptr::null_mut());
        mason.set_measure(
            bx.id(),
            Some(test_measure_parent_text),
            std::ptr::null_mut(),
        );
        mason.compute_wh(root.id(), 400.0, -2.0);
        let out = mason.layout(img.id());
        assert!((out[3] - 110.0).abs() < 0.01, "width {}", out[3]);
        assert!((out[4] - 55.0).abs() < 0.01, "height {}", out[4]);
    }

    #[test]
    fn inline_child_with_measure_function() {
        let mut mason = Mason::new();

        let parent = mason.create_text_node();
        let child = mason.create_image_node();

        let pid = parent.id();
        let cid = child.id();

        mason.set_segments(
            pid,
            vec![InlineSegment::InlineChild {
                id: Some(cid),
                baseline: 0.0,
            }],
        );

        mason.append_node(pid, &[cid]);

        mason.set_measure(cid, Some(test_measure), std::ptr::null_mut());
        mason.set_measure(pid, Some(test_measure), std::ptr::null_mut());

        mason.compute(pid);
        let pout = mason.layout(pid);
        let cout = mason.layout(cid);

        let parent_width = pout[3];
        let parent_height = pout[4];

        let child_width = cout[3];
        let child_height = cout[4];

        assert!(
            (child_width - 200.0).abs() < 0.001,
            "child width: {}",
            child_width
        );
        assert!(
            (child_height - 20.0).abs() < 0.001,
            "child height: {}",
            child_height
        );

        assert!(parent_width >= child_width - 0.001);
        assert!(parent_height >= child_height - 0.001);
    }

    fn inline_box_layout_in_text(nested: bool, inline_block: bool) -> (f32, f32) {
        let mut mason = Mason::new();
        let parent = mason.create_text_node();
        let span = mason.create_text_node();
        let boxed = mason.create_node();
        let (pid, sid, bid) = (parent.id(), span.id(), boxed.id());

        mason.with_style_mut(bid, |s| {
            if inline_block {
                s.set_display_mode(crate::style::DisplayMode::Box);
            }
            s.set_size(Size {
                width: Dimension::length(60.0),
                height: Dimension::length(30.0),
            });
        });
        let text = InlineSegment::Text { flags: 0, width: 40.0, ascent: 8.0, descent: 3.0 };
        let child = InlineSegment::InlineChild { id: Some(bid), baseline: 0.0 };
        mason.set_segments(pid, vec![text.clone(), child]);
        mason.set_measure(pid, Some(test_measure), std::ptr::null_mut());
        if nested {
            mason.set_segments(sid, vec![text]);
            mason.set_measure(sid, Some(test_measure), std::ptr::null_mut());
            mason.append_node(sid, &[bid]);
            mason.append_node(pid, &[sid]);
        } else {
            mason.append_node(pid, &[bid]);
        }
        mason.compute_wh(pid, 400.0, -2.0);
        let out = mason.layout(bid);
        (out[3], out[4])
    }

    #[test]
    fn sized_block_in_a_flex_item_text_keeps_its_size() {
        let mut mason = Mason::new();
        let root = mason.create_node();
        let text = mason.create_text_node();
        let boxed = mason.create_node();
        let (rid, tid, bid) = (root.id(), text.id(), boxed.id());
        mason.with_style_mut(rid, |s| {
            s.set_display(Display::Flex);
            s.set_flex_direction(FlexDirection::Column);
        });
        mason.with_style_mut(bid, |s| {
            s.set_size(Size { width: Dimension::length(60.0), height: Dimension::length(30.0) });
        });
        mason.set_segments(tid, vec![
            InlineSegment::Text { flags: 0, width: 40.0, ascent: 8.0, descent: 3.0 },
            InlineSegment::InlineChild { id: Some(bid), baseline: 0.0 },
        ]);
        mason.set_measure(tid, Some(test_measure), std::ptr::null_mut());
        mason.append_node(tid, &[bid]);
        mason.append_node(rid, &[tid]);
        mason.compute_wh(rid, 400.0, 300.0);
        let out = mason.layout(bid);
        assert_eq!((out[3], out[4]), (60.0, 30.0));
    }

    extern "C" fn wrapping_boxes_measure(
        _data: *const c_void,
        known_w: c_float,
        _known_h: c_float,
        avail_w: c_float,
        _avail_h: c_float,
    ) -> c_longlong {
        // Three 107-wide, 48-tall boxes: one line when they fit, else two.
        let w = if known_w.is_nan() { avail_w } else { known_w };
        if w.is_nan() || w <= 0.0 || w >= 321.0 {
            MeasureOutput::make(321.0, 48.0)
        } else {
            MeasureOutput::make(w.min(214.0), 96.0)
        }
    }

    #[test]
    fn block_grows_to_a_wrapped_run_of_inline_boxes() {
        let mut mason = Mason::new();
        let root = mason.create_node();
        let div = mason.create_node();
        let run = mason.create_anonymous_text_node();
        let boxes: Vec<_> = (0..3).map(|_| mason.create_node()).collect();
        let ids: Vec<Id> = boxes.iter().map(|b| b.id()).collect();
        for &b in &ids {
            mason.with_style_mut(b, |s| {
                s.set_display_mode(crate::style::DisplayMode::Box);
                s.set_size(Size { width: Dimension::length(107.0), height: Dimension::length(48.0) });
            });
        }
        mason.set_segments(
            run.id(),
            ids.iter().map(|&id| InlineSegment::InlineChild { id: Some(id), baseline: 0.0 }).collect(),
        );
        mason.set_measure(run.id(), Some(wrapping_boxes_measure), std::ptr::null_mut());
        mason.append_node(run.id(), &ids);
        mason.append_node(div.id(), &[run.id()]);
        mason.append_node(root.id(), &[div.id()]);
        mason.compute_wh(root.id(), 273.0, -2.0);
        let run_h = mason.layout(run.id())[4];
        let div_h = mason.layout(div.id())[4];
        assert_eq!(run_h, 96.0, "run height");
        assert_eq!(div_h, run_h, "div height");
    }

    #[test]
    fn padded_or_sized_inline_text_is_an_inline_box() {
        let mut mason = Mason::new();
        let parent = mason.create_text_node();
        let plain = mason.create_text_node();
        let padded = mason.create_text_node();
        let sized = mason.create_text_node();
        let text = InlineSegment::Text { flags: 0, width: 20.0, ascent: 8.0, descent: 3.0 };
        for n in [&plain, &padded, &sized] {
            mason.set_segments(n.id(), vec![text.clone()]);
        }
        mason.with_style_mut(padded.id(), |s| {
            s.set_padding(taffy::Rect {
                left: LengthPercentage::length(4.0),
                right: LengthPercentage::length(4.0),
                top: LengthPercentage::length(0.0),
                bottom: LengthPercentage::length(0.0),
            })
        });
        mason.with_style_mut(sized.id(), |s| s.set_width(Dimension::length(40.0)));
        mason.append_node(parent.id(), &[plain.id(), padded.id(), sized.id()]);
        assert!(mason.0.is_pure_inline(plain.id()));
        assert!(!mason.0.is_pure_inline(padded.id()));
        assert!(!mason.0.is_pure_inline(sized.id()));
    }

    extern "C" fn two_lines_measure(
        _data: *const c_void,
        _known_w: c_float,
        _known_h: c_float,
        _avail_w: c_float,
        _avail_h: c_float,
    ) -> c_longlong {
        MeasureOutput::make(200.0, 40.0)
    }

    extern "C" fn line_measure(
        _data: *const c_void,
        _known_w: c_float,
        _known_h: c_float,
        _avail_w: c_float,
        _avail_h: c_float,
    ) -> c_longlong {
        MeasureOutput::make(0.0, 20.0)
    }

    #[test]
    fn text_run_with_a_line_break_is_measured_as_text() {
        let mut mason = Mason::new();
        let root = mason.create_node();
        let run = mason.create_anonymous_text_node();
        let br = mason.create_line_break_node();
        mason.set_segments(
            run.id(),
            vec![
                InlineSegment::Text { flags: 0, width: 50.0, ascent: 8.0, descent: 3.0 },
                InlineSegment::LineBreak,
                InlineSegment::Text { flags: 0, width: 150.0, ascent: 8.0, descent: 3.0 },
            ],
        );
        mason.with_style_mut(run.id(), |s| {
            s.set_display(Display::Block);
            s.set_display_mode(crate::style::DisplayMode::None);
        });
        mason.set_measure(run.id(), Some(two_lines_measure), std::ptr::null_mut());
        // A break measured as its own line, as a native <br> outside text does.
        mason.set_measure(br.id(), Some(line_measure), std::ptr::null_mut());
        mason.append_node(run.id(), &[br.id()]);
        mason.append_node(root.id(), &[run.id()]);
        mason.compute_wh(root.id(), 400.0, 300.0);
        assert!(mason.layout(run.id())[4] >= 22.0, "run height {}", mason.layout(run.id())[4]);
    }

    #[test]
    fn inline_block_in_text_keeps_its_size() {
        assert_eq!(inline_box_layout_in_text(false, true), (60.0, 30.0));
    }

    #[test]
    fn inline_block_in_a_flattened_span_keeps_its_size() {
        assert_eq!(inline_box_layout_in_text(true, true), (60.0, 30.0));
    }

    #[test]
    fn sized_block_in_text_keeps_its_size() {
        assert_eq!(inline_box_layout_in_text(false, false), (60.0, 30.0));
    }

    #[test]
    fn sized_block_in_a_flattened_span_keeps_its_size() {
        assert_eq!(inline_box_layout_in_text(true, false), (60.0, 30.0));
    }

    #[test]
    fn root_height_with_maxcontent() {
        // simulate the Android/IOS wrapper mapping of an unconstrained spec
        // (UNSPECIFIED or AT_MOST 0) to MaxContent.  The parent should grow to
        // contain its child rather than collapsing to 0.
        let mut mason = Mason::new();
        let parent = mason.create_node();
        let child = mason.create_node();

        // child is a text leaf with intrinsic height
        mason.set_segments(
            child.id(),
            vec![InlineSegment::Text {
                flags: 0,
                width: 20.0,
                ascent: 8.0,
                descent: 3.0,
            }],
        );

        mason.append_node(parent.id(), &[child.id()]);
        // width definite; height max-content (-2.0 sentinel)
        mason.compute_wh(parent.id(), 100.0, -2.0);

        let pout = mason.layout(parent.id());
        let parent_h = pout[4];
        assert!(
            parent_h > 0.0,
            "parent height should be positive but was {}",
            parent_h
        );
    }

    #[test]
    fn root_height_with_text_child_measure() {
        // Mimics the Android RootHeightInstrumentedTest scenario:
        // a normal View parent with a TextView child that has a measure function.
        // The measure function returns (318, 65).
        extern "C" fn text_measure(
            _data: *const c_void,
            _known_w: c_float,
            _known_h: c_float,
            _avail_w: c_float,
            _avail_h: c_float,
        ) -> c_longlong {
            MeasureOutput::make(318.0, 65.0)
        }

        let mut mason = Mason::new();
        let parent = mason.create_node();
        let child = mason.create_text_node();

        let pid = parent.id();
        let cid = child.id();

        mason.set_measure(cid, Some(text_measure), std::ptr::null_mut());
        mason.append_node(pid, &[cid]);

        // Track computed sizes for debugging
        let sizes = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sizes_clone = sizes.clone();
        crate::test_helpers::set_computed_size_callback(Some(Box::new(move |id, w, h| {
            sizes_clone.lock().unwrap().push((id, w, h));
        })));

        // First: MinContent width, MaxContent height (like Android -1, -2)
        mason.compute_wh(pid, -1.0, -2.0);
        let pout = mason.layout(pid);
        let parent_h = pout[4];
        let _parent_w = pout[3];

        let cout = mason.layout(cid);
        let _child_h = cout[4];
        let _child_w = cout[3];

        // Print all computed sizes
        let computed = sizes.lock().unwrap();
        for &(_id, _w, _h) in computed.iter() {}
        drop(computed);

        assert!(
            parent_h > 0.0,
            "parent height should be positive but was {} (bits=0x{:08x})",
            parent_h,
            parent_h.to_bits()
        );

        // Cleanup callback
        crate::test_helpers::set_computed_size_callback(None);
    }

    #[test]
    fn shared_style_handle_cow() {
        let mut mason = Mason::new();

        let a = mason.create_text_node();
        let b = mason.create_text_node();
        let a_id = a.id();
        let b_id = b.id();

        mason.with_style(a_id, |s| {
            assert_eq!(s.display_mode(), DisplayMode::Inline);
        });
        mason.with_style(b_id, |s| {
            assert_eq!(s.display_mode(), DisplayMode::Inline);
        });

        mason.with_style_mut(a_id, |s| {
            s.set_display(Display::Block);
            s.set_display_mode(DisplayMode::None);
        });

        mason.with_style(a_id, |s| {
            assert_eq!(
                s.display_mode(),
                DisplayMode::None,
                "a should be None after set_display(Block)"
            );
        });

        mason.with_style(b_id, |s| {
            assert_eq!(
                s.display_mode(),
                DisplayMode::Inline,
                "b must be unchanged after mutating a"
            );
        });
    }

    // A 40x20 text leaf whose last baseline is 15 from its content top.
    extern "C" fn text_leaf_40x20(
        _data: *const std::ffi::c_void,
        _known_w: f32,
        _known_h: f32,
        avail_w: f32,
        _avail_h: f32,
    ) -> i64 {
        if avail_w == crate::node::BASELINE_QUERY {
            return MeasureOutput::make(15.0, crate::node::BASELINE_QUERY);
        }
        MeasureOutput::make(40.0, 20.0)
    }

    fn text_leaf(mason: &mut Mason) -> NodeRef {
        let leaf = mason.create_text_node();
        mason.set_measure(leaf.id(), Some(text_leaf_40x20), std::ptr::null_mut());
        leaf
    }

    #[test]
    fn inline_block_takes_its_last_lines_baseline_and_inline_flex_its_first() {
        for (display, expected) in [(Display::Block, 5.0), (Display::Flex, 25.0)] {
            let mut mason = Mason::new();
            let ib = mason.create_node();
            let first = text_leaf(&mut mason);
            let last = text_leaf(&mut mason);
            mason.with_style_mut(ib.id(), |s| {
                s.set_display(display);
                s.set_display_mode(crate::style::DisplayMode::Box);
                s.set_flex_direction(taffy::FlexDirection::Column);
            });
            mason.append_node(ib.id(), &[first.id(), last.id()]);
            mason.compute(ib.id());

            assert_eq!(mason.0.get_child_baseline(ib.id()), expected, "{display:?}");
        }
    }

    #[test]
    fn text_leaf_answers_its_own_baseline() {
        let mut mason = Mason::new();
        let leaf = text_leaf(&mut mason);
        mason.with_style_mut(leaf.id(), |s| s.set_display_mode(crate::style::DisplayMode::Box));
        mason.compute(leaf.id());

        assert_eq!(mason.0.get_child_baseline(leaf.id()), 5.0);
    }

    #[test]
    fn a_control_answers_its_own_baseline_or_sits_on_its_bottom_edge() {
        extern "C" fn no_baseline(_: *const std::ffi::c_void, _: f32, _: f32, _: f32, _: f32) -> i64 {
            MeasureOutput::make(40.0, 20.0)
        }
        let mut mason = Mason::new();
        for (measure, expected) in [(text_leaf_40x20 as extern "C" fn(_, _, _, _, _) -> _, 5.0), (no_baseline, 0.0)] {
            for replaced in [true, false] {
                let leaf = mason.create_node();
                mason.set_measure(leaf.id(), Some(measure), std::ptr::null_mut());
                mason.with_style_mut(leaf.id(), |s| {
                    s.set_display_mode(crate::style::DisplayMode::Box);
                    s.set_item_is_replaced(replaced);
                });
                mason.compute(leaf.id());
                assert_eq!(mason.0.get_child_baseline(leaf.id()), expected);
            }
        }
    }

    fn sized(mason: &mut Mason, width: f32, height: f32) -> NodeRef {
        let node = mason.create_node();
        mason.with_style_mut(node.id(), |s| s.set_size(Size::from_lengths(width, height)));
        node
    }

    fn location(mason: &Mason, node: &NodeRef) -> (f32, f32) {
        let layout = mason.0.inner().nodes[node.id()].unrounded_layout;
        (layout.location.x, layout.location.y)
    }

    #[test]
    fn order_moves_flex_items_and_not_blocks() {
        for (display, expected) in [
            (Display::Flex, [(20.0, 0.0), (30.0, 0.0), (0.0, 0.0)]),
            (Display::Block, [(0.0, 0.0), (0.0, 10.0), (0.0, 20.0)]),
        ] {
            let mut mason = Mason::new();
            let root = mason.create_node();
            let items = [10.0, 20.0, 20.0].map(|w| sized(&mut mason, w, 10.0));
            mason.with_style_mut(root.id(), |s| s.set_display(display));
            mason.append_node(root.id(), &items.each_ref().map(|n| n.id()));
            mason.with_style_mut(items[2].id(), |s| s.set_order(-1));
            mason.compute(root.id());
            assert_eq!(items.each_ref().map(|n| location(&mason, n)), expected, "{display:?}");

            mason.with_style_mut(items[2].id(), |s| s.set_order(0));
            mason.compute(root.id());
            let x = if display == Display::Flex { 30.0 } else { 0.0 };
            assert_eq!(location(&mason, &items[2]).0, x);
        }
    }

    #[test]
    fn contents_lays_its_children_out_in_its_parent() {
        let mut mason = Mason::new();
        let root = mason.create_node();
        let (outer, inner) = (mason.create_node(), mason.create_node());
        let [a, b, c] = [10.0, 20.0, 40.0].map(|w| sized(&mut mason, w, 10.0));
        for node in [&outer, &inner] {
            mason.with_style_mut(node.id(), |s| {
                s.set_contents();
                s.set_padding(Rect::length(5.0));
            });
        }
        mason.with_style_mut(root.id(), |s| {
            s.set_display(Display::Flex);
            s.set_size(Size::from_lengths(200.0, 50.0));
        });
        mason.append_node(inner.id(), &[b.id()]);
        mason.append_node(outer.id(), &[a.id(), inner.id()]);
        mason.append_node(root.id(), &[outer.id(), c.id()]);
        mason.compute(root.id());
        assert_eq!([&a, &b, &c].map(|n| location(&mason, n).0), [0.0, 10.0, 30.0]);
        for node in [&outer, &inner] {
            assert_eq!(mason.0.inner().nodes[node.id()].unrounded_layout.size, Size { width: 200.0, height: 50.0 });
        }

        // A change under the unwrapped nodes reaches the container.
        mason.with_style_mut(b.id(), |s| s.set_size(Size::from_lengths(60.0, 10.0)));
        mason.compute(root.id());
        assert_eq!(location(&mason, &c).0, 70.0);

        mason.with_style_mut(a.id(), |s| s.set_order(1));
        mason.compute(root.id());
        assert_eq!([&a, &b, &c].map(|n| location(&mason, n).0), [100.0, 0.0, 60.0]);

        mason.with_style_mut(outer.id(), |s| s.set_display_mode(crate::style::DisplayMode::None));
        mason.compute(root.id());
        assert_eq!(location(&mason, &a), (5.0, 5.0));
        assert_eq!(location(&mason, &c).0, 70.0);
    }

    // Text that wraps: 30 wide at least, 90 on one line, 10 high per line.
    extern "C" fn wrapping_text(_: *const std::ffi::c_void, w: f32, _: f32, avail_w: f32, _: f32) -> i64 {
        let line: f32 = if w >= 0.0 { w } else { avail_w };
        let width = if line == -1.0 { 30.0 } else if line == -2.0 { 90.0 } else { line.clamp(30.0, 90.0) };
        MeasureOutput::make(width, 10.0 * (90.0 / width).ceil())
    }

    #[test]
    fn min_and_max_sizes_take_sizing_keywords() {
        use crate::Dimension as D;
        // (display, width, min-width, max-width) in a 60 wide container => width.
        let cases = [
            (Display::Block, D::auto(), D::auto(), D::max_content(), 60.0),
            (Display::Block, D::length(200.0), D::auto(), D::max_content(), 90.0),
            (Display::Block, D::length(200.0), D::auto(), D::min_content(), 30.0),
            (Display::Block, D::length(200.0), D::auto(), D::fit_content(), 60.0),
            (Display::Block, D::length(200.0), D::auto(), D::fit_content_px(40.0), 40.0),
            (Display::Block, D::length(200.0), D::auto(), D::stretch(), 60.0),
            (Display::Block, D::length(10.0), D::min_content(), D::auto(), 30.0),
            (Display::Block, D::length(10.0), D::max_content(), D::auto(), 90.0),
            (Display::Flex, D::length(200.0), D::length(0.0), D::max_content(), 60.0),
            (Display::Flex, D::length(200.0), D::max_content(), D::auto(), 90.0),
            (Display::Grid, D::length(200.0), D::auto(), D::fit_content(), 60.0),
        ];
        for (index, (display, width, min, max, expected)) in cases.into_iter().enumerate() {
            let mut mason = Mason::new();
            let root = mason.create_node();
            let item = mason.create_node();
            let text = mason.create_text_node();
            mason.set_measure(text.id(), Some(wrapping_text), std::ptr::null_mut());
            mason.with_style_mut(root.id(), |s| {
                s.set_display(display);
                s.set_size(Size::from_lengths(60.0, 100.0));
            });
            mason.with_style_mut(item.id(), |s| {
                s.set_width(width);
                s.set_min_size(Size { width: min, height: D::auto() });
                s.set_max_size(Size { width: max, height: D::auto() });
            });
            mason.append_node(item.id(), &[text.id()]);
            mason.append_node(root.id(), &[item.id()]);
            mason.compute(root.id());
            let layout = mason.0.inner().nodes[item.id()].unrounded_layout;
            assert_eq!(layout.size.width, expected, "case {index}");
        }
    }

    #[test]
    fn content_heights_limit_a_box_and_follow_its_content() {
        use crate::Dimension as D;
        let mut mason = Mason::new();
        let root = mason.create_node();
        let item = mason.create_node();
        let text = mason.create_text_node();
        mason.set_measure(text.id(), Some(wrapping_text), std::ptr::null_mut());
        mason.with_style_mut(root.id(), |s| s.set_size(Size::from_lengths(100.0, 100.0)));
        mason.with_style_mut(item.id(), |s| {
            s.set_size(Size { width: D::length(45.0), height: D::length(5.0) });
            s.set_min_size(Size { width: D::auto(), height: D::min_content() });
        });
        mason.append_node(item.id(), &[text.id()]);
        mason.append_node(root.id(), &[item.id()]);
        mason.compute(root.id());
        let height = |mason: &Mason| mason.0.inner().nodes[item.id()].unrounded_layout.size.height;
        assert_eq!(height(&mason), 20.0);

        mason.with_style_mut(item.id(), |s| s.set_width(D::length(30.0)));
        mason.compute(root.id());
        assert_eq!(height(&mason), 30.0);

        mason.with_style_mut(item.id(), |s| s.set_min_size(Size::auto()));
        mason.compute(root.id());
        assert_eq!(height(&mason), 5.0);
    }

    #[test]
    fn inline_block_baseline_simple() {
        let mut mason = Mason::new();

        let ib = mason.create_node();
        let txt = mason.create_text_node();
        let ib_id = ib.id();
        let txt_id = txt.id();

        mason.set_segments(
            txt_id,
            vec![InlineSegment::Text {
                flags: 0,
                width: 20.0,
                ascent: 8.0,
                descent: 3.0,
            }],
        );

        mason.with_style_mut(ib_id, |s| {
            s.set_display_mode(crate::style::DisplayMode::Box);
        });

        mason.append_node(ib_id, &[txt_id]);
        mason.compute(ib_id);

        let child_baseline = mason.0.get_child_baseline(txt_id);
        assert!(
            child_baseline > 0.0,
            "child baseline expected >0, got {}",
            child_baseline
        );

        let baseline = mason.0.get_child_baseline(ib_id);
        assert!(
            baseline > 0.0,
            "expected positive baseline for inline-block, got {}",
            baseline
        );
    }

    #[test]
    fn inline_block_baseline_deep_descendant() {
        let mut mason = Mason::new();

        let ib = mason.create_node();
        let wrapper = mason.create_node();
        let txt = mason.create_text_node();

        let ib_id = ib.id();
        let wrapper_id = wrapper.id();
        let txt_id = txt.id();

        mason.set_segments(
            txt_id,
            vec![InlineSegment::Text {
                flags: 0,
                width: 30.0,
                ascent: 9.0,
                descent: 4.0,
            }],
        );

        mason.with_style_mut(ib_id, |s| {
            s.set_display_mode(crate::style::DisplayMode::Box);
        });

        mason.append_node(wrapper_id, &[txt_id]);
        mason.append_node(ib_id, &[wrapper_id]);

        mason.compute(ib_id);

        let baseline = mason.0.get_child_baseline(ib_id);
        assert!(
            baseline > 0.0,
            "expected positive baseline from deep descendant, got {}",
            baseline
        );
    }

    #[test]
    fn inline_flex_baseline_simple() {
        let mut mason = Mason::new();

        let ifc = mason.create_node();
        let txt = mason.create_text_node();
        let ifc_id = ifc.id();
        let txt_id = txt.id();

        mason.set_segments(
            txt_id,
            vec![InlineSegment::Text {
                flags: 0,
                width: 25.0,
                ascent: 7.0,
                descent: 3.0,
            }],
        );

        mason.with_style_mut(ifc_id, |s| {
            s.set_display_mode(crate::style::DisplayMode::Box);
            s.set_display(taffy::style::Display::Flex);
        });

        mason.append_node(ifc_id, &[txt_id]);
        mason.compute(ifc_id);

        let child_baseline = mason.0.get_child_baseline(txt_id);
        assert!(
            child_baseline > 0.0,
            "child baseline expected >0, got {}",
            child_baseline
        );

        let baseline = mason.0.get_child_baseline(ifc_id);
        assert!(
            baseline > 0.0,
            "expected positive baseline for inline-flex, got {}",
            baseline
        );
    }

    #[test]
    fn inline_grid_baseline_simple() {
        let mut mason = Mason::new();

        let igc = mason.create_node();
        let txt = mason.create_text_node();
        let igc_id = igc.id();
        let txt_id = txt.id();

        mason.set_segments(
            txt_id,
            vec![InlineSegment::Text {
                flags: 0,
                width: 18.0,
                ascent: 6.0,
                descent: 2.0,
            }],
        );

        mason.with_style_mut(igc_id, |s| {
            s.set_display_mode(crate::style::DisplayMode::Box);
            s.set_display(taffy::style::Display::Grid);
        });

        mason.append_node(igc_id, &[txt_id]);
        mason.compute(igc_id);

        let child_baseline = mason.0.get_child_baseline(txt_id);
        assert!(
            child_baseline > 0.0,
            "child baseline expected >0, got {}",
            child_baseline
        );

        let baseline = mason.0.get_child_baseline(igc_id);
        assert!(
            baseline > 0.0,
            "expected positive baseline for inline-grid, got {}",
            baseline
        );
    }

    #[test]
    fn cache_invalidation_on_style_change() {
        let mut mason = Mason::new();

        let parent = mason.create_node();
        let child = mason.create_text_node();
        let pid = parent.id();
        let cid = child.id();

        mason.append_node(pid, &[cid]);

        // set simple text segments so layout does work
        mason.set_segments(
            cid,
            vec![InlineSegment::Text {
                flags: 0,
                width: 10.0,
                ascent: 5.0,
                descent: 2.0,
            }],
        );

        // First compute: should populate cache for parent
        mason.compute(pid);

        // Access internal cache state to ensure something was stored
        let inner = mason.0.inner();
        let node = inner.nodes.get(pid).unwrap();
        assert!(
            !node.cache.is_empty(),
            "expected cache to be populated after compute"
        );

        drop(inner);

        // mutate to a different value; should mark dirty and clear cache
        mason.with_style_mut(pid, |s| {
            s.set_display(taffy::style::Display::Flex);
        });

        let inner2 = mason.0.inner();
        let node2 = inner2.nodes.get(pid).unwrap();
        assert!(
            node2.cache.is_empty(),
            "expected cache to be cleared after a real style change"
        );
        drop(inner2);

        // recompute, then re-apply the same value as a no-op write
        mason.compute(pid);
        let inner3 = mason.0.inner();
        assert!(
            !inner3.nodes.get(pid).unwrap().cache.is_empty(),
            "expected cache to be populated after recompute"
        );
        drop(inner3);

        mason.with_style_mut(pid, |s| {
            s.set_display(taffy::style::Display::Flex);
        });
        let inner4 = mason.0.inner();
        assert!(
            !inner4.nodes.get(pid).unwrap().cache.is_empty(),
            "expected cache to survive a no-op style write (same value re-applied)"
        );
    }

    #[test]
    fn inline_line_breaks_height() {
        let mut mason = Mason::new();
        let parent = mason.create_node();
        let txt = mason.create_text_node();
        let pid = parent.id();
        let tid = txt.id();

        mason.append_node(pid, &[tid]);

        mason.set_segments(
            tid,
            vec![
                InlineSegment::Text {
                    flags: 0,
                    width: 50.0,
                    ascent: 10.0,
                    descent: 2.0,
                },
                InlineSegment::LineBreak,
                InlineSegment::Text {
                    flags: 0,
                    width: 30.0,
                    ascent: 8.0,
                    descent: 2.0,
                },
            ],
        );

        mason.compute(pid);
        let out = mason.layout(pid);
        let height = out[4];

        let expected = (10.0 + 2.0) + (8.0 + 2.0);
        assert!(
            (height - expected).abs() < 0.001,
            "line-break height mismatch: {} vs {}",
            height,
            expected
        );
    }

    #[test]
    fn anonymous_text_baseline() {
        let mut mason = Mason::new();

        let txt = mason.create_anonymous_text_node();
        let tid = txt.id();

        mason.set_segments(
            tid,
            vec![InlineSegment::Text {
                flags: 0,
                width: 20.0,
                ascent: 9.0,
                descent: 3.0,
            }],
        );

        mason.compute(tid);

        let baseline = mason.0.get_child_baseline(tid);
        assert!(
            baseline > 0.0,
            "anonymous text baseline should be positive, got {}",
            baseline
        );
    }

    #[test]
    fn inline_block_overflow_hidden_baseline_zero() {
        let mut mason = Mason::new();

        let ib = mason.create_node();
        let txt = mason.create_text_node();
        let ib_id = ib.id();
        let txt_id = txt.id();

        mason.set_segments(
            txt_id,
            vec![InlineSegment::Text {
                flags: 0,
                width: 20.0,
                ascent: 8.0,
                descent: 3.0,
            }],
        );

        mason.with_style_mut(ib_id, |s| {
            s.set_display_mode(crate::style::DisplayMode::Box);
            s.set_overflow(taffy::Point {
                x: crate::style::Overflow::Hidden,
                y: crate::style::Overflow::Hidden,
            });
        });

        mason.append_node(ib_id, &[txt_id]);
        mason.compute(ib_id);

        let baseline = mason.0.get_child_baseline(ib_id);
        assert!(
            (baseline - 0.0).abs() < 0.001,
            "expected baseline 0 for overflow:hidden, got {}",
            baseline
        );
    }

    #[test]
    fn css_whitespace_behavior_documentation() {
        // This test documents the current engine behavior for consecutive
        // text segments (spaces are represented as segments). It asserts
        // the total width equals the sum of segment widths (no automatic
        // collapsing at this layer).
        let mut mason = Mason::new();
        let parent = mason.create_node();
        let txt = mason.create_text_node();
        let pid = parent.id();
        let tid = txt.id();

        mason.append_node(pid, &[tid]);

        // Simulate: "foo  bar" as segments: 'foo'(30), ' '(5), ' '(5), 'bar'(30)
        mason.set_segments(
            tid,
            vec![
                InlineSegment::Text {
                    flags: 0,
                    width: 30.0,
                    ascent: 10.0,
                    descent: 2.0,
                },
                InlineSegment::Text {
                    flags: 0,
                    width: 5.0,
                    ascent: 0.0,
                    descent: 0.0,
                },
                InlineSegment::Text {
                    flags: 0,
                    width: 5.0,
                    ascent: 0.0,
                    descent: 0.0,
                },
                InlineSegment::Text {
                    flags: 0,
                    width: 30.0,
                    ascent: 10.0,
                    descent: 2.0,
                },
            ],
        );

        mason.compute(pid);
        let out = mason.layout(pid);
        let width = out[3];

        let expected = 30.0 + 5.0 + 5.0 + 30.0;
        assert!(
            (width - expected).abs() < 0.001,
            "whitespace width mismatch: {} vs {}",
            width,
            expected
        );
    }

    #[test]
    fn anonymous_block_wrapping() {
        // Tests that inline text before and after a block child are laid out
        // as separate line boxes surrounding the block (anonymous block
        // behavior). We assert the parent height equals sum of lines + block.
        let mut mason = Mason::new();

        let parent = mason.create_node();
        let text1 = mason.create_text_node();
        let block = mason.create_node();
        let text2 = mason.create_text_node();

        let pid = parent.id();
        let t1 = text1.id();
        let b = block.id();
        let t2 = text2.id();

        // Attach children in order: text1, block, text2
        mason.append_node(pid, &[t1, b, t2]);

        // text segments small single-line
        mason.set_segments(
            t1,
            vec![InlineSegment::Text {
                flags: 0,
                width: 20.0,
                ascent: 8.0,
                descent: 2.0,
            }],
        );
        mason.set_segments(
            t2,
            vec![InlineSegment::Text {
                flags: 0,
                width: 30.0,
                ascent: 9.0,
                descent: 3.0,
            }],
        );

        // make block have a height
        mason.with_style_mut(b, |s| {
            s.set_display(taffy::style::Display::Block);
        });

        // Ensure block child has an intrinsic size by measuring it via leaf
        mason.compute(pid);

        let out = mason.layout(pid);
        let parent_h = out[4];

        // expected: line1 height + block height + line2 height
        let line1 = 8.0 + 2.0;
        // block height read from computed layout of block
        let block_out = mason.layout(b);
        let block_h = block_out[4];
        let line2 = 9.0 + 3.0;

        let expected = line1 + block_h + line2;
        assert!(
            (parent_h - expected).abs() < 0.001,
            "anonymous block wrapping height mismatch: {} vs {}",
            parent_h,
            expected
        );
    }

    /// Regression: the per-node state buffer is handed to platform code as a raw
    /// pointer (a direct ByteBuffer on Android) and cached, so its address must
    /// stay stable when the tree's SlotMap reallocates on growth.
    #[test]
    fn node_state_buffer_stable_across_tree_growth() {
        use crate::node::{NodeStateKeys, NODE_STATE_BUFFER_SIZE};

        let mut mason = Mason::new();
        let first = mason.create_node();
        let first_id = first.id();

        let (ptr_before, len) = mason.node_state_data_raw_mut(first_id);
        assert!(!ptr_before.is_null());
        assert_eq!(len, NODE_STATE_BUFFER_SIZE);

        unsafe {
            *ptr_before.add(NodeStateKeys::IS_VIRTUAL as usize) = 1;
        }

        // Grow past the SlotMap's initial capacity to force reallocation.
        let mut nodes = Vec::new();
        for _ in 0..4096 {
            nodes.push(mason.create_node());
        }

        let (ptr_after, len_after) = mason.node_state_data_raw(first_id);
        assert_eq!(len_after, NODE_STATE_BUFFER_SIZE);
        assert_eq!(
            ptr_before, ptr_after as *mut u8,
            "state buffer address changed after tree growth"
        );
        let sentinel = unsafe { *ptr_after.add(NodeStateKeys::IS_VIRTUAL as usize) };
        assert_eq!(sentinel, 1, "state buffer contents lost after tree growth");
    }
}
