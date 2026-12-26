use crate::layout_cache::LayoutCache;
use crate::style::{Style, WritingMode};
use crate::tree::{forget_block_measure, Id, TreeInner};
use crate::MeasureOutput;
use std::fmt::Debug;

/// Maps `AvailableSpace` to the float sentinel encoding used at FFI boundaries.
#[inline]
fn available_space_to_f32(space: AvailableSpace) -> f32 {
    match space {
        AvailableSpace::MinContent => MIN_CONTENT_QUERY,
        AvailableSpace::MaxContent => MAX_CONTENT_QUERY,
        AvailableSpace::Definite(v) => v,
    }
}

#[cfg(target_vendor = "apple")]
use objc2::runtime::NSObject;

use crate::pass_lock::RwLock;
use parking_lot::Mutex;
use slotmap::SecondaryMap;
use std::sync::Arc;
use taffy::{AvailableSpace, ClearState, Direction, Layout, Size};

use crate::style::arena::{StyleArena, StyleHandle};
use crate::style::utils::{
    get_style_data_f32, get_style_data_i32, get_style_data_i8_raw, get_style_data_u8,
    set_style_data_f32, set_style_data_i32, set_style_data_i8_raw, set_style_data_u8,
};
#[cfg(target_os = "android")]
use crate::{JVM, JVM_CACHE};

/// The Swift node backing this one. Not retained: the Swift node owns this node and clears the
/// pointer before it is deallocated (retaining it made each pair keep the other alive forever).
#[cfg(target_vendor = "apple")]
#[derive(Debug, Clone)]
pub struct AppleNode(std::ptr::NonNull<NSObject>);

#[cfg(target_vendor = "apple")]
impl AppleNode {
    pub fn from_ptr(ptr: *mut NSObject) -> Option<Self> {
        std::ptr::NonNull::new(ptr).map(AppleNode)
    }
    fn object(&self) -> &NSObject {
        unsafe { self.0.as_ref() }
    }
    pub fn set_computed_size(&mut self, width: f64, height: f64) {
        let _: () =
            unsafe { objc2::msg_send![self.object(), setComputedSize: width, height: height] };
    }
    pub fn computed_width(&self) -> f64 {
        unsafe { objc2::msg_send![self.object(), computedWidth] }
    }

    pub fn computed_height(&self) -> f64 {
        unsafe { objc2::msg_send![self.object(), computedHeight] }
    }
}

#[cfg(target_os = "android")]
#[derive(Debug, Clone, Copy)]
pub struct AndroidNode {
    pub(crate) id: jni::sys::jint,
    pub(crate) last_computed_size: Option<(f32, f32)>,
}

#[cfg(target_os = "android")]
impl AndroidNode {
    pub fn set_computed_size(&mut self, width: f32, height: f32) {
        if self.last_computed_size == Some((width, height)) {
            return;
        }
        self.last_computed_size = Some((width, height));
        if let Some(jvm) = crate::JVM.get() {
            let mut env = match jvm.get_env() {
                Ok(env) => env,
                Err(_) => return,
            };
            if let Some(cache) = crate::JVM_CACHE.get() {
                let node = unsafe { jni::objects::JClass::from_raw(cache.node_clazz.as_raw()) };
                let _ = unsafe {
                    env.call_static_method_unchecked(
                        node,
                        cache.node_set_computed_size_id,
                        jni::signature::ReturnType::Primitive(jni::signature::Primitive::Void),
                        &[
                            jni::sys::jvalue { i: self.id },
                            jni::sys::jvalue { f: width },
                            jni::sys::jvalue { f: height },
                        ],
                    )
                };
            }
        }
    }
    pub fn computed_width(&self) -> f32 {
        0f32
    }

    pub fn computed_height(&self) -> f32 {
        0f32
    }
}

#[derive(Debug)]
pub struct NodeMeasure {
    #[cfg(not(target_os = "android"))]
    pub(crate) data: *mut std::os::raw::c_void,
    #[cfg(target_os = "android")]
    pub(crate) measure: jni::sys::jint,
    #[cfg(target_os = "android")]
    pub(crate) prepared_text: Option<std::sync::Arc<crate::prepared_text::PreparedText>>,
    #[cfg(not(target_os = "android"))]
    pub(crate) measure: Option<
        extern "C" fn(
            *const std::os::raw::c_void,
            std::os::raw::c_float,
            std::os::raw::c_float,
            std::os::raw::c_float,
            std::os::raw::c_float,
        ) -> std::os::raw::c_longlong,
    >,
}

impl NodeMeasure {
    /// Asks a text leaf for its last line's baseline from the top of a content box `size` big. A leaf
    /// answers with the query in the height, so a measure that doesn't know it gives `None`.
    pub(crate) fn baseline(&self, size: taffy::Size<f32>) -> Option<f32> {
        self.ask_baseline(size, BASELINE_QUERY)
    }

    /// The same for its first line.
    pub(crate) fn first_baseline(&self, size: taffy::Size<f32>) -> Option<f32> {
        self.ask_baseline(size, FIRST_BASELINE)
    }

    fn ask_baseline(&self, size: taffy::Size<f32>, line: f32) -> Option<f32> {
        let query = AvailableSpace::Definite(BASELINE_QUERY);
        let answer = self.measure(
            taffy::Size {
                width: Some(size.width),
                height: Some(size.height),
            },
            taffy::Size {
                width: query,
                height: AvailableSpace::Definite(line),
            },
        );
        (answer.height == BASELINE_QUERY && answer.width.is_finite()).then_some(answer.width)
    }

    #[cfg(target_os = "android")]
    pub fn measure(
        &self,
        known_dimensions: taffy::Size<Option<f32>>,
        available_space: taffy::Size<AvailableSpace>,
    ) -> taffy::geometry::Size<f32> {
        if let Some(text) = &self.prepared_text {
            return text.measure(known_dimensions, available_space);
        }
        // If no JVM measure context is registered (measure == -1), avoid calling
        // into Java and return the known dimensions or zero fallback.
        if self.measure < 0 {
            return known_dimensions.map(|v| v.unwrap_or(0.0));
        }

        match crate::JVM.get() {
            Some(jvm) => {
                let Ok(mut env) = jvm.get_env() else {
                    return known_dimensions.map(|v| v.unwrap_or(0.0));
                };

                if let Some(cache) = crate::JVM_CACHE.get() {
                    let node = unsafe { jni::objects::JClass::from_raw(cache.node_clazz.as_raw()) };
                    // Trace inputs to the JVM measure call for auditing.
                    let packed_known = MeasureOutput::make_bits(
                        known_dimensions.width.unwrap_or(KNOWN_NONE).to_bits(),
                        known_dimensions.height.unwrap_or(KNOWN_NONE).to_bits(),
                    );
                    let packed_avail = MeasureOutput::make_bits(
                        available_space_to_f32(available_space.width).to_bits(),
                        available_space_to_f32(available_space.height).to_bits(),
                    );

                    let result = unsafe {
                        env.call_static_method_unchecked(
                            node,
                            cache.measure_measure_id,
                            jni::signature::ReturnType::Primitive(jni::signature::Primitive::Long),
                            &[
                                jni::sys::jvalue { i: self.measure },
                                jni::sys::jvalue { j: packed_known },
                                jni::sys::jvalue { j: packed_avail },
                            ],
                        )
                    };

                    return match result {
                        Ok(result) => {
                            let size = result.j().unwrap_or_default();
                            let width = MeasureOutput::get_width(size);
                            let height = MeasureOutput::get_height(size);

                            Size { width, height }
                        }
                        Err(_) => {
                            let _ = env.exception_clear();
                            known_dimensions.map(|v| v.unwrap_or(0.0))
                        }
                    };
                }

                known_dimensions.map(|v| v.unwrap_or(0.0))
            }
            _ => known_dimensions.map(|v| v.unwrap_or(0.0)),
        }
    }

    #[cfg(not(target_os = "android"))]
    pub fn measure(
        &self,
        known_dimensions: Size<Option<f32>>,
        available_space: Size<AvailableSpace>,
    ) -> Size<f32> {
        let Some(measure) = self.measure.as_ref() else {
            return Size {
                width: known_dimensions.width.unwrap_or_default(),
                height: known_dimensions.height.unwrap_or_default(),
            };
        };

        let result = measure(
            self.data,
            known_dimensions.width.unwrap_or(f32::NAN),
            known_dimensions.height.unwrap_or(f32::NAN),
            available_space_to_f32(available_space.width),
            available_space_to_f32(available_space.height),
        );
        Size {
            width: MeasureOutput::get_width(result),
            height: MeasureOutput::get_height(result),
        }
    }
}

#[derive(Clone, Debug)]
pub enum InlineSegment {
    Text {
        width: f32,
        ascent: f32,
        descent: f32,
        flags: u8,
    },
    InlineChild {
        id: Option<Id>,
        baseline: f32,
    },
    /// Explicit line break (e.g. <br>)
    LineBreak,
}

#[derive(Debug)]
pub struct NodeData {
    pub(crate) inline_segments: Mutex<Vec<InlineSegment>>,
    #[cfg(not(target_os = "android"))]
    pub(crate) data: *mut std::os::raw::c_void,
    #[cfg(target_vendor = "apple")]
    pub apple_data: Option<AppleNode>,
    #[cfg(target_os = "android")]
    pub(crate) android_data: Option<AndroidNode>,
    #[cfg(target_os = "android")]
    pub(crate) measure: jni::sys::jint,
    #[cfg(target_os = "android")]
    pub(crate) prepared_text: Option<std::sync::Arc<crate::prepared_text::PreparedText>>,
    #[cfg(not(target_os = "android"))]
    pub(crate) measure: Option<
        extern "C" fn(
            *const std::os::raw::c_void,
            std::os::raw::c_float,
            std::os::raw::c_float,
            std::os::raw::c_float,
            std::os::raw::c_float,
        ) -> std::os::raw::c_longlong,
    >,
}

impl NodeData {
    pub fn inline_segments(&self) -> parking_lot::MutexGuard<'_, Vec<InlineSegment>> {
        self.inline_segments.lock()
    }

    pub fn set_inline_segments(&self, segments: Vec<InlineSegment>) {
        *self.inline_segments.lock() = segments;
    }

    #[cfg(target_os = "android")]
    pub(crate) fn new() -> Self {
        unsafe {
            Self {
                measure: -1,
                prepared_text: None,
                android_data: None,
                inline_segments: Mutex::new(vec![]),
            }
        }
    }

    #[cfg(not(target_os = "android"))]
    pub(crate) fn new() -> Self {
        Self {
            data: std::ptr::null_mut(),
            #[cfg(target_vendor = "apple")]
            apple_data: None,
            measure: None,
            inline_segments: Mutex::new(vec![]),
        }
    }

    // copy measure
    pub(crate) fn copy_measure(&self) -> NodeMeasure {
        NodeMeasure {
            #[cfg(not(target_os = "android"))]
            data: self.data,
            #[cfg(not(target_os = "android"))]
            measure: self.measure,
            #[cfg(target_os = "android")]
            measure: self.measure,
            #[cfg(target_os = "android")]
            prepared_text: self.prepared_text.clone(),
        }
    }
}

impl Default for NodeData {
    fn default() -> Self {
        Self::new()
    }
}

bitflags::bitflags! {
    #[derive(Default, Debug, Copy, Clone)]
    pub struct PseudoStates: u16 {
        const HOVER         = 1 << 0;
        const ACTIVE        = 1 << 1;
        const FOCUS         = 1 << 2;
        const FOCUS_WITHIN  = 1 << 3;
        const FOCUS_VISIBLE = 1 << 4;
        const ENABLED       = 1 << 5;
        const DISABLED      = 1 << 6;
        const CHECKED       = 1 << 7;
    }
}

#[derive(Debug, Default, Clone)]
pub struct PseudoStyles {
    pub hover: Option<crate::style::Style>,
    pub active: Option<crate::style::Style>,
    pub focus: Option<crate::style::Style>,
    pub focus_within: Option<crate::style::Style>,
    pub focus_visible: Option<crate::style::Style>,
    pub disabled: Option<crate::style::Style>,
    pub checked: Option<crate::style::Style>,
}

impl PseudoStyles {
    /// Return immutable reference to the first matching pseudo style by priority.
    pub fn resolve(&self, flags: u16) -> Option<&crate::style::Style> {
        let bits = PseudoStates::from_bits_truncate(flags);
        if bits.contains(PseudoStates::HOVER) {
            if let Some(s) = &self.hover {
                return Some(s);
            }
        }
        if bits.contains(PseudoStates::ACTIVE) {
            if let Some(s) = &self.active {
                return Some(s);
            }
        }
        if bits.contains(PseudoStates::FOCUS) {
            if let Some(s) = &self.focus {
                return Some(s);
            }
        }
        if bits.contains(PseudoStates::FOCUS_WITHIN) {
            if let Some(s) = &self.focus_within {
                return Some(s);
            }
        }
        if bits.contains(PseudoStates::FOCUS_VISIBLE) {
            if let Some(s) = &self.focus_visible {
                return Some(s);
            }
        }
        if bits.contains(PseudoStates::DISABLED) {
            if let Some(s) = &self.disabled {
                return Some(s);
            }
        }
        if bits.contains(PseudoStates::CHECKED) {
            if let Some(s) = &self.checked {
                return Some(s);
            }
        }
        None
    }

    /// Return mutable reference to the first matching pseudo style by priority,
    /// creating/cloning from `base` if missing.
    pub fn resolve_or_create_mut(
        &mut self,
        flags: u16,
        base: &crate::style::Style,
        init: fn(&mut crate::style::Style),
    ) -> Option<&mut crate::style::Style> {
        let bits = PseudoStates::from_bits_truncate(flags);
        let slot = if bits.contains(PseudoStates::HOVER) {
            Some(&mut self.hover)
        } else if bits.contains(PseudoStates::ACTIVE) {
            Some(&mut self.active)
        } else if bits.contains(PseudoStates::FOCUS) {
            Some(&mut self.focus)
        } else if bits.contains(PseudoStates::FOCUS_WITHIN) {
            Some(&mut self.focus_within)
        } else if bits.contains(PseudoStates::FOCUS_VISIBLE) {
            Some(&mut self.focus_visible)
        } else if bits.contains(PseudoStates::DISABLED) {
            Some(&mut self.disabled)
        } else if bits.contains(PseudoStates::CHECKED) {
            Some(&mut self.checked)
        } else {
            None
        };
        slot.map(|opt| {
            if opt.is_none() {
                let mut s = base.clone();
                init(&mut s);
                *opt = Some(s);
            } else {
                opt.as_mut().unwrap().prepare_mut();
            }
            opt.as_mut().unwrap()
        })
    }
}

/*
#[derive(Default, Debug, Clone)]
pub struct PseudoStyles {
    pub hover: std::cell::LazyCell<Style>,
    pub active: std::cell::LazyCell<Style>,
    pub focus: std::cell::LazyCell<Style>,
    pub disabled: std::cell::LazyCell<Style>,
    pub checked: std::cell::LazyCell<Style>,
}
*/

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NodeType {
    Normal,
    Text,
    Image,
    LineBreak,
    Button,
}

#[repr(usize)]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[allow(non_camel_case_types)]
pub enum NodeStateKeys {
    IS_NODE_DIRTY = 0,
    IS_VIRTUAL = 1,
    IS_MUTABLE = 2,
    // two bytes reserved for pseudo state bitmask (u16)
    PSEUDO_FLAGS_LOW = 3,
    PSEUDO_FLAGS_HIGH = 4,
    // 1 while the node is hidden by a closed <details> (see `Tree::sync_details`).
    IS_HIDDEN = 5,
    // f32 (8-11): an inline-level box's baseline from its bottom edge, set when its line is laid out.
    BASELINE = 8,
}

pub const NODE_STATE_BUFFER_SIZE: usize = 12;

pub const MIN_CONTENT_QUERY: f32 = -1.0;
pub const MAX_CONTENT_QUERY: f32 = -2.0;
pub const KNOWN_NONE: f32 = -3.0;
/// `available_width` of a measure call that asks a text leaf for its last line's baseline, from
/// the top of a content box the known size; it answers in the width.
pub const BASELINE_QUERY: f32 = -4.0;
/// `available_height` of a baseline query for the first line instead.
pub const FIRST_BASELINE: f32 = -5.0;

/// HTML `<details>`/`<summary>` roles, set by the platform.
pub const DETAILS_ROLE_NONE: u8 = 0;
pub const DETAILS_ROLE_DETAILS: u8 = 1;
pub const DETAILS_ROLE_SUMMARY: u8 = 2;

/// Exact-value-keyed cache for inline/text leaf measurement results.
///
/// Taffy's own [`Cache`] buckets by *combo-class* (which of known-width/height
/// are set, and whether the other axis is under a min/max-content or definite
/// constraint) - see `taffy::tree::cache::Cache::compute_cache_slot`. That's a
/// fine strategy for block-level layout, but the inline/text-measurement path
/// probes the same leaf at many distinct `Definite(width)` values while
/// line-breaking (one per candidate width), and all of those collide into a
/// single combo-class slot and clobber each other. This cache instead matches
/// on the exact known-dimensions/available-space values, so repeated probes at
/// the same width still hit.
///
/// Sized at 20 entries per the reviewer note on the P1 audit item: cheaper
/// than a 32-slot design (~24 bytes/entry here vs. an assumed ~40 bytes/entry
/// for 32) while still covering the realistic probe count per inline leaf per
/// compute pass (min-content, max-content, a couple of definite finalization
/// passes, plus a bounded number of line-candidate widths). Overflow beyond 20
/// just evicts round-robin - it degrades to a cache miss, never a wrong
/// result.
const INLINE_MEASURE_CACHE_SIZE: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq)]
struct InlineMeasureCacheEntry {
    known_width: Option<f32>,
    known_height: Option<f32>,
    available_width: AvailableSpace,
    available_height: AvailableSpace,
    result: Size<f32>,
}

type InlineMeasureEntries = [Option<InlineMeasureCacheEntry>; INLINE_MEASURE_CACHE_SIZE];

// Boxed on first store: only measured leaves use it, and inline it would make up
// over half of every Node.
#[derive(Debug, Clone)]
pub(crate) struct InlineMeasureCache {
    entries: Option<Box<InlineMeasureEntries>>,
    next_write_idx: u8,
}

impl InlineMeasureCache {
    pub(crate) const fn new() -> Self {
        Self {
            entries: None,
            next_write_idx: 0,
        }
    }

    #[inline]
    pub(crate) fn get(
        &self,
        known_dimensions: Size<Option<f32>>,
        available_space: Size<AvailableSpace>,
    ) -> Option<Size<f32>> {
        self.entries.as_deref()?.iter().flatten().find_map(|entry| {
            (entry.known_width == known_dimensions.width
                && entry.known_height == known_dimensions.height
                && entry.available_width == available_space.width
                && entry.available_height == available_space.height)
                .then_some(entry.result)
        })
    }

    #[inline]
    pub(crate) fn store(
        &mut self,
        known_dimensions: Size<Option<f32>>,
        available_space: Size<AvailableSpace>,
        result: Size<f32>,
    ) {
        let idx = self.next_write_idx as usize % INLINE_MEASURE_CACHE_SIZE;
        let entries = self
            .entries
            .get_or_insert_with(|| Box::new([None; INLINE_MEASURE_CACHE_SIZE]));
        entries[idx] = Some(InlineMeasureCacheEntry {
            known_width: known_dimensions.width,
            known_height: known_dimensions.height,
            available_width: available_space.width,
            available_height: available_space.height,
            result,
        });
        self.next_write_idx = self.next_write_idx.wrapping_add(1);
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        if let Some(entries) = self.entries.as_deref_mut() {
            *entries = [None; INLINE_MEASURE_CACHE_SIZE];
        }
        self.next_write_idx = 0;
    }

    #[inline]
    pub(crate) fn text_fit_from_max_content(
        &self,
        known_dimensions: Size<Option<f32>>,
        available_space: Size<AvailableSpace>,
    ) -> Option<Size<f32>> {
        let offered = match (known_dimensions.width, available_space.width) {
            (Some(w), _) => w,
            (None, AvailableSpace::Definite(w)) => w,
            _ => return None,
        };
        if offered <= 0.0 {
            return None;
        }
        let max_content = self.get(
            Size {
                width: None,
                height: known_dimensions.height,
            },
            Size {
                width: AvailableSpace::MaxContent,
                height: available_space.height,
            },
        )?;
        // Android's StaticLayout takes an int width, so it wraps at the offered width truncated to
        // whole pixels while reporting the fractional widest line. iOS (CoreText, in points) and
        // Windows (in DIPs) lay out at the exact width.
        let limit = if cfg!(target_os = "android") {
            offered.floor()
        } else {
            offered
        };
        (max_content.width <= limit).then_some(max_content)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SubtreeAnalysis {
    pub(crate) has_children: bool,
    pub(crate) has_mixed_content: bool,
    pub(crate) all_inline: bool,
    pub(crate) all_out_of_flow: bool,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub(crate) style: Style,
    /// Per-node cache that lets distinct measure constraints coexist instead of
    /// evicting each other through taffy's fixed 9-slot cache.
    pub(crate) cache: LayoutCache,
    /// Resolved writing mode `cache` was built for; see `Tree::sync_writing_mode`.
    pub(crate) cached_writing_mode: WritingMode,
    /// text-orientation in the low 2 bits, text-combine-upright above them.
    pub(crate) cached_text_orientation: u8,
    pub(crate) cached_direction: Direction,
    pub(crate) inline_measure_cache: InlineMeasureCache,
    pub(crate) subtree_analysis: Option<SubtreeAnalysis>,
    pub(crate) unrounded_layout: Layout,
    pub(crate) final_layout: Layout,
    pub(crate) guard: Arc<()>,
    pub(crate) has_measure: bool,
    pub(crate) measures_with_text_engine: bool,
    pub(crate) type_: NodeType,
    pub(crate) is_anonymous: bool,
    // Boxed because platform code maps this buffer as a raw pointer and caches it;
    // the pointee must not move when the SlotMap reallocates.
    pub(crate) state: Box<[u8; NODE_STATE_BUFFER_SIZE]>,
    // optional per-node pseudo styles (hover/active/focus/disabled/checked)
    pub(crate) pseudo_styles: Option<Box<PseudoStyles>>,
    pub(crate) ignores_offered_height: bool,
    pub(crate) details_role: u8,
    pub(crate) details_open: bool,
    #[cfg(target_os = "android")]
    pub(crate) state_buffer: jni::sys::jint,
}

impl Node {
    pub fn new(arena: *mut StyleArena) -> Self {
        Self {
            style: Style::new(arena),
            cache: Default::default(),
            cached_writing_mode: WritingMode::HorizontalTb,
            cached_text_orientation: 0,
            cached_direction: Direction::Ltr,
            inline_measure_cache: InlineMeasureCache::new(),
            subtree_analysis: None,
            unrounded_layout: Default::default(),
            final_layout: Default::default(),
            guard: Default::default(),
            has_measure: false,
            measures_with_text_engine: false,
            type_: NodeType::Normal,
            is_anonymous: false,
            state: Box::new([0u8; NODE_STATE_BUFFER_SIZE]),
            pseudo_styles: None,
            ignores_offered_height: false,
            details_role: DETAILS_ROLE_NONE,
            details_open: false,
            #[cfg(target_os = "android")]
            state_buffer: -1,
        }
    }

    pub fn new_with_handle(arena: *mut StyleArena, handle: StyleHandle) -> Self {
        Self {
            style: Style::new_with_handle(arena, handle),
            cache: Default::default(),
            cached_writing_mode: WritingMode::HorizontalTb,
            cached_text_orientation: 0,
            cached_direction: Direction::Ltr,
            inline_measure_cache: InlineMeasureCache::new(),
            subtree_analysis: None,
            unrounded_layout: Default::default(),
            final_layout: Default::default(),
            guard: Default::default(),
            has_measure: false,
            measures_with_text_engine: false,
            type_: NodeType::Normal,
            is_anonymous: false,
            state: Box::new([0u8; NODE_STATE_BUFFER_SIZE]),
            pseudo_styles: None,
            ignores_offered_height: false,
            details_role: DETAILS_ROLE_NONE,
            details_open: false,
            #[cfg(target_os = "android")]
            state_buffer: -1,
        }
    }

    /// Attach a pseudo `Style` to this node for the given pseudo state.
    /// The `style` should have been created with the same arena as the node.
    pub fn set_pseudo_style(&mut self, state: PseudoStates, style: Style) {
        if self.pseudo_styles.is_none() {
            self.pseudo_styles = Some(Box::new(PseudoStyles::default()))
        }
        if let Some(p) = &mut self.pseudo_styles {
            if state.contains(PseudoStates::HOVER) {
                p.hover = Some(style.clone());
            }
            if state.contains(PseudoStates::ACTIVE) {
                p.active = Some(style.clone());
            }
            if state.contains(PseudoStates::FOCUS) {
                p.focus = Some(style.clone());
            }
            if state.contains(PseudoStates::FOCUS_WITHIN) {
                p.focus_within = Some(style.clone());
            }
            if state.contains(PseudoStates::FOCUS_VISIBLE) {
                p.focus_visible = Some(style.clone());
            }
            if state.contains(PseudoStates::DISABLED) {
                p.disabled = Some(style.clone());
            }
            if state.contains(PseudoStates::CHECKED) {
                p.checked = Some(style.clone());
            }
        }
    }

    /// Return the attached `Style` for the given pseudo `state`, if any.
    /// If `state` contains multiple flags, the first matching pseudo style
    /// is returned in the priority order: HOVER, ACTIVE, FOCUS, FOCUS_WITHIN, FOCUS_VISIBLE,
    /// DISABLED, CHECKED.
    pub fn get_pseudo_style(&self, state: PseudoStates) -> Option<Style> {
        if let Some(p) = &self.pseudo_styles {
            if state.contains(PseudoStates::HOVER) {
                if let Some(s) = &p.hover {
                    return Some(s.clone());
                }
            }
            if state.contains(PseudoStates::ACTIVE) {
                if let Some(s) = &p.active {
                    return Some(s.clone());
                }
            }
            if state.contains(PseudoStates::FOCUS) {
                if let Some(s) = &p.focus {
                    return Some(s.clone());
                }
            }
            if state.contains(PseudoStates::FOCUS_WITHIN) {
                if let Some(s) = &p.focus_within {
                    return Some(s.clone());
                }
            }
            if state.contains(PseudoStates::FOCUS_VISIBLE) {
                if let Some(s) = &p.focus_visible {
                    return Some(s.clone());
                }
            }
            if state.contains(PseudoStates::DISABLED) {
                if let Some(s) = &p.disabled {
                    return Some(s.clone());
                }
            }
            if state.contains(PseudoStates::CHECKED) {
                if let Some(s) = &p.checked {
                    return Some(s.clone());
                }
            }
        }

        None
    }

    pub fn style(&self) -> &Style {
        &self.style
    }

    pub fn style_mut(&mut self) -> &mut Style {
        self.style.prepare_mut();
        &mut self.style
    }

    // don't mutable the raw buffer w/o calling prepare_mut
    pub(crate) fn inner_style_mut(&mut self) -> &mut Style {
        &mut self.style
    }

    pub(crate) fn set_node_state(&mut self, value: bool) {
        set_style_data_i8_raw(
            self.state.as_mut_slice(),
            NodeStateKeys::IS_NODE_DIRTY as usize,
            if value { 1 } else { 0 },
        );
    }

    pub(crate) fn baseline(&self) -> f32 {
        let at = NodeStateKeys::BASELINE as usize;
        f32::from_ne_bytes(self.state[at..at + 4].try_into().unwrap_or_default())
    }

    pub(crate) fn set_baseline(&mut self, from_bottom: f32) {
        let at = NodeStateKeys::BASELINE as usize;
        self.state[at..at + 4].copy_from_slice(&from_bottom.to_ne_bytes());
    }

    #[inline]
    pub fn is_hidden(&self) -> bool {
        self.style.hidden
    }

    // Returns whether it changed.
    pub(crate) fn set_hidden(&mut self, value: bool) -> bool {
        if self.style.hidden == value {
            return false;
        }
        self.style.hidden = value;
        self.state[NodeStateKeys::IS_HIDDEN as usize] = value as u8;
        true
    }

    #[inline(always)]
    pub fn is_virtual(&self) -> bool {
        get_style_data_i8_raw(self.state.as_slice(), NodeStateKeys::IS_VIRTUAL as usize) != 0
    }

    #[inline(always)]
    pub fn is_mutable(&self) -> bool {
        get_style_data_i8_raw(self.state.as_slice(), NodeStateKeys::IS_MUTABLE as usize) != 0
    }

    pub fn mark_dirty(&mut self) -> ClearState {
        self.set_node_state(true);
        self.inline_measure_cache.clear();
        self.subtree_analysis = None;
        self.cache.clear()
    }

    #[inline]
    pub fn is_text_container(&self) -> bool {
        matches!(self.type_, NodeType::Text | NodeType::Button)
    }

    #[inline]
    pub fn is_image(&self) -> bool {
        self.type_ == NodeType::Image
    }

    #[inline]
    pub fn is_list(&self) -> bool {
        self.style.get_item_is_list()
    }

    #[inline]
    pub fn is_list_item(&self) -> bool {
        self.style.get_item_is_list_item()
    }

    #[inline]
    pub fn is_line_container(&self) -> bool {
        self.type_ == NodeType::LineBreak
    }

    #[inline]
    pub fn get_is_virtual(&self) -> bool {
        get_style_data_i8_raw(self.state.as_slice(), NodeStateKeys::IS_VIRTUAL as usize) != 0
    }
    #[inline]
    pub fn set_is_virtual(&mut self, value: bool) {
        set_style_data_i8_raw(
            self.state.as_mut_slice(),
            NodeStateKeys::IS_VIRTUAL as usize,
            if value { 1 } else { 0 },
        );
    }

    #[inline]
    pub fn get_pseudo_states(&self) -> PseudoStates {
        let low = self.state[NodeStateKeys::PSEUDO_FLAGS_LOW as usize];
        let high = self.state[NodeStateKeys::PSEUDO_FLAGS_HIGH as usize];
        let bits = u16::from_ne_bytes([low, high]);
        PseudoStates::from_bits_truncate(bits)
    }

    #[inline]
    pub fn set_pseudo_states(&mut self, flags: PseudoStates) {
        let bytes = flags.bits().to_ne_bytes();
        self.state[NodeStateKeys::PSEUDO_FLAGS_LOW as usize] = bytes[0];
        self.state[NodeStateKeys::PSEUDO_FLAGS_HIGH as usize] = bytes[1];
    }

    pub fn compute_style(&self) -> Style {
        let mut result = self.style.clone();
        if self.is_text_container() && result.is_inline() {
            result.set_size(Size::auto());
        }

        // Merge pseudo styles (if attached) for commonly-used properties.
        let flags = self.get_pseudo_states();

        // Merge helper: for each property with a STATE byte, if SET in src, copy to dst.
        // Also checks the pseudo set bitmask for layout properties without STATE bytes.
        let merge_from = |src: &crate::style::Style, dst: &mut crate::style::Style| {
            dst.prepare_mut();
            use crate::style::StyleKeys;

            // Read the pseudo set bitmask from the source buffer
            let src_data = src.data();
            let pseudo_set_low = i64::from_ne_bytes(
                src_data[StyleKeys::PSEUDO_SET_MASK_LOW as usize
                    ..StyleKeys::PSEUDO_SET_MASK_LOW as usize + 8]
                    .try_into()
                    .unwrap_or([0u8; 8]),
            ) as u64;
            let pseudo_set_high = i64::from_ne_bytes(
                src_data[StyleKeys::PSEUDO_SET_MASK_HIGH as usize
                    ..StyleKeys::PSEUDO_SET_MASK_HIGH as usize + 8]
                    .try_into()
                    .unwrap_or([0u8; 8]),
            ) as u64;
            let pseudo_set = (pseudo_set_high as u128) << 64 | pseudo_set_low as u128;

            // Helper: check if a StateKeys flag is set in the pseudo bitmask
            macro_rules! is_pseudo_set {
                ($flag:expr) => {
                    (pseudo_set & $flag.bits()) != 0
                };
            }

            // Copies the fields from `$first` up to, not including, `$end`.
            macro_rules! copy_keys {
                ($first:ident, $end:ident) => {
                    let (start, end) = (StyleKeys::$first as usize, StyleKeys::$end as usize);
                    dst.data_mut()[start..end].copy_from_slice(&src.data()[start..end]);
                };
            }

            // Helper: merge an i32 (4-byte) property via STATE byte
            macro_rules! merge_i32 {
                ($val:expr, $state:expr) => {
                    if get_style_data_u8(src.data(), $state) != 0 {
                        let v = get_style_data_i32(src.data(), $val);
                        set_style_data_i32(dst.data_mut(), $val, v);
                        set_style_data_u8(dst.data_mut(), $state, 1);
                    }
                };
            }

            // Helper: merge a u8 (1-byte) property
            macro_rules! merge_u8 {
                ($val:expr, $state:expr) => {
                    if get_style_data_u8(src.data(), $state) != 0 {
                        let v = get_style_data_i8_raw(src.data(), $val as usize);
                        set_style_data_i8_raw(dst.data_mut(), $val as usize, v);
                        set_style_data_u8(dst.data_mut(), $state, 1);
                    }
                };
            }

            // Background color (i32 + type byte)
            if get_style_data_u8(src.data(), StyleKeys::BACKGROUND_COLOR_STATE) != 0 {
                let v = get_style_data_i32(src.data(), StyleKeys::BACKGROUND_COLOR);
                set_style_data_i32(dst.data_mut(), StyleKeys::BACKGROUND_COLOR, v);
                set_style_data_u8(dst.data_mut(), StyleKeys::BACKGROUND_COLOR_STATE, 1);
                let t =
                    get_style_data_i8_raw(src.data(), StyleKeys::BACKGROUND_COLOR_TYPE as usize);
                set_style_data_i8_raw(dst.data_mut(), StyleKeys::BACKGROUND_COLOR_TYPE as usize, t);
            }

            // Font color (i32)
            merge_i32!(StyleKeys::FONT_COLOR, StyleKeys::FONT_COLOR_STATE);

            // Font size (f32 + type byte)
            if get_style_data_u8(src.data(), StyleKeys::FONT_SIZE_STATE) != 0 {
                let v = get_style_data_f32(src.data(), StyleKeys::FONT_SIZE);
                set_style_data_f32(dst.data_mut(), StyleKeys::FONT_SIZE, v);
                set_style_data_u8(dst.data_mut(), StyleKeys::FONT_SIZE_STATE, 1);
                let t = get_style_data_i8_raw(src.data(), StyleKeys::FONT_SIZE_TYPE as usize);
                set_style_data_i8_raw(dst.data_mut(), StyleKeys::FONT_SIZE_TYPE as usize, t);
            }

            // Font weight (i32)
            merge_i32!(StyleKeys::FONT_WEIGHT, StyleKeys::FONT_WEIGHT_STATE);

            // Font style (i32 slant + type byte)
            if get_style_data_u8(src.data(), StyleKeys::FONT_STYLE_STATE) != 0 {
                let v = get_style_data_i32(src.data(), StyleKeys::FONT_STYLE_SLANT);
                set_style_data_i32(dst.data_mut(), StyleKeys::FONT_STYLE_SLANT, v);
                set_style_data_u8(dst.data_mut(), StyleKeys::FONT_STYLE_STATE, 1);
                let t = get_style_data_i8_raw(src.data(), StyleKeys::FONT_STYLE_TYPE as usize);
                set_style_data_i8_raw(dst.data_mut(), StyleKeys::FONT_STYLE_TYPE as usize, t);
            }

            // Font family (state only — family stored externally)
            if get_style_data_u8(src.data(), StyleKeys::FONT_FAMILY_STATE) != 0 {
                set_style_data_u8(dst.data_mut(), StyleKeys::FONT_FAMILY_STATE, 1);
            }

            // Text align (u8)
            merge_u8!(StyleKeys::TEXT_ALIGN, StyleKeys::TEXT_ALIGN_STATE);

            // Text justify (u8)
            merge_u8!(StyleKeys::TEXT_JUSTIFY, StyleKeys::TEXT_JUSTIFY_STATE);

            // Text transform (u8)
            merge_u8!(StyleKeys::TEXT_TRANSFORM, StyleKeys::TEXT_TRANSFORM_STATE);

            // Text wrap (u8)
            merge_u8!(StyleKeys::TEXT_WRAP, StyleKeys::TEXT_WRAP_STATE);

            // White space (u8)
            merge_u8!(StyleKeys::WHITE_SPACE, StyleKeys::WHITE_SPACE_STATE);

            // Writing mode (u8)
            merge_u8!(StyleKeys::WRITING_MODE, StyleKeys::WRITING_MODE_STATE);

            // Decoration line (u8)
            merge_u8!(StyleKeys::DECORATION_LINE, StyleKeys::DECORATION_LINE_STATE);

            // Decoration color (i32)
            merge_i32!(
                StyleKeys::DECORATION_COLOR,
                StyleKeys::DECORATION_COLOR_STATE
            );

            // Decoration style (u8)
            merge_u8!(
                StyleKeys::DECORATION_STYLE,
                StyleKeys::DECORATION_STYLE_STATE
            );

            // Decoration thickness (i32)
            merge_i32!(
                StyleKeys::DECORATION_THICKNESS,
                StyleKeys::DECORATION_THICKNESS_STATE
            );

            // Letter spacing (i32)
            merge_i32!(StyleKeys::LETTER_SPACING, StyleKeys::LETTER_SPACING_STATE);

            // Text indent (i32 + type byte)
            if get_style_data_u8(src.data(), StyleKeys::TEXT_INDENT_STATE) != 0 {
                let v = get_style_data_i32(src.data(), StyleKeys::TEXT_INDENT);
                set_style_data_i32(dst.data_mut(), StyleKeys::TEXT_INDENT, v);
                set_style_data_u8(dst.data_mut(), StyleKeys::TEXT_INDENT_STATE, 1);
                let t = get_style_data_i8_raw(src.data(), StyleKeys::TEXT_INDENT_TYPE as usize);
                set_style_data_i8_raw(dst.data_mut(), StyleKeys::TEXT_INDENT_TYPE as usize, t);
            }

            // Line clamp (i32)
            merge_i32!(StyleKeys::LINE_CLAMP, StyleKeys::LINE_CLAMP_STATE);

            // Transform origin (two types + two f32 values)
            if get_style_data_u8(src.data(), StyleKeys::TRANSFORM_ORIGIN_STATE) != 0 {
                copy_keys!(TRANSFORM_ORIGIN_X_TYPE, TRANSFORM_ORIGIN_STATE);
                set_style_data_u8(dst.data_mut(), StyleKeys::TRANSFORM_ORIGIN_STATE, 1);
            }

            // Line height (i32 + type byte)
            if get_style_data_u8(src.data(), StyleKeys::LINE_HEIGHT_STATE) != 0 {
                let v = get_style_data_i32(src.data(), StyleKeys::LINE_HEIGHT);
                set_style_data_i32(dst.data_mut(), StyleKeys::LINE_HEIGHT, v);
                set_style_data_u8(dst.data_mut(), StyleKeys::LINE_HEIGHT_STATE, 1);
                let t = get_style_data_i8_raw(src.data(), StyleKeys::LINE_HEIGHT_TYPE as usize);
                set_style_data_i8_raw(dst.data_mut(), StyleKeys::LINE_HEIGHT_TYPE as usize, t);
            }

            // Text shadow (state only — shadows stored externally)
            if get_style_data_u8(src.data(), StyleKeys::TEXT_SHADOW_STATE) != 0 {
                set_style_data_u8(dst.data_mut(), StyleKeys::TEXT_SHADOW_STATE, 1);
            }

            // List style position (u8)
            merge_u8!(
                StyleKeys::LIST_STYLE_POSITION,
                StyleKeys::LIST_STYLE_POSITION_STATE
            );

            // List style type (u8)
            merge_u8!(StyleKeys::LIST_STYLE_TYPE, StyleKeys::LIST_STYLE_TYPE_STATE);

            // Bitmask-based merge for properties without STATE bytes
            // These use the pseudo set mask to detect explicit overrides.
            use crate::style::StateKeys as SK;

            // Border colors (4 x u32, no STATE bytes)
            if is_pseudo_set!(SK::BORDER_COLOR) {
                copy_keys!(BORDER_LEFT_COLOR, BORDER_RADIUS_TOP_LEFT_X_TYPE);
            }

            // Border radius: types, values and exponents
            if is_pseudo_set!(SK::BORDER_RADIUS) {
                copy_keys!(BORDER_RADIUS_TOP_LEFT_X_TYPE, FLOAT);
            }

            // Border styles (4 x u8)
            if is_pseudo_set!(SK::BORDER_STYLE) {
                copy_keys!(BORDER_LEFT_STYLE, BORDER_LEFT_COLOR);
            }

            // Single-byte enum properties
            if is_pseudo_set!(SK::DISPLAY) {
                copy_keys!(DISPLAY, POSITION);
                copy_keys!(TABLE_PART, ITEM_IS_REPLACED);
            }
            if is_pseudo_set!(SK::POSITION) {
                copy_keys!(POSITION, DIRECTION);
            }
            if is_pseudo_set!(SK::DIRECTION) {
                copy_keys!(DIRECTION, FLEX_DIRECTION);
            }
            if is_pseudo_set!(SK::FLEX_DIRECTION) {
                copy_keys!(FLEX_DIRECTION, FLEX_WRAP);
            }
            if is_pseudo_set!(SK::FLEX_WRAP) {
                copy_keys!(FLEX_WRAP, OVERFLOW_X);
            }
            if is_pseudo_set!(SK::OVERFLOW_X) {
                copy_keys!(OVERFLOW_X, OVERFLOW_Y);
            }
            if is_pseudo_set!(SK::OVERFLOW_Y) {
                copy_keys!(OVERFLOW_Y, ALIGN_ITEMS);
            }
            if is_pseudo_set!(SK::ALIGN_ITEMS) {
                copy_keys!(ALIGN_ITEMS, ALIGN_SELF);
            }
            if is_pseudo_set!(SK::ALIGN_SELF) {
                copy_keys!(ALIGN_SELF, ALIGN_CONTENT);
            }
            if is_pseudo_set!(SK::ALIGN_CONTENT) {
                copy_keys!(ALIGN_CONTENT, JUSTIFY_ITEMS);
            }
            if is_pseudo_set!(SK::JUSTIFY_ITEMS) {
                copy_keys!(JUSTIFY_ITEMS, JUSTIFY_SELF);
            }
            if is_pseudo_set!(SK::JUSTIFY_SELF) {
                copy_keys!(JUSTIFY_SELF, JUSTIFY_CONTENT);
            }
            if is_pseudo_set!(SK::JUSTIFY_CONTENT) {
                copy_keys!(JUSTIFY_CONTENT, INSET_LEFT_TYPE);
            }

            // Type+value pair properties
            if is_pseudo_set!(SK::INSET) {
                copy_keys!(INSET_LEFT_TYPE, MARGIN_LEFT_TYPE);
                copy_keys!(INSET_LEFT_CALC_LENGTH, MARGIN_LEFT_CALC_LENGTH);
            }
            if is_pseudo_set!(SK::MARGIN) {
                copy_keys!(MARGIN_LEFT_TYPE, PADDING_LEFT_TYPE);
                copy_keys!(MARGIN_LEFT_CALC_LENGTH, PADDING_LEFT_CALC_LENGTH);
            }
            if is_pseudo_set!(SK::PADDING) {
                copy_keys!(PADDING_LEFT_TYPE, BORDER_LEFT_TYPE);
                copy_keys!(PADDING_LEFT_CALC_LENGTH, FLEX_BASIS_CALC_LENGTH);
            }
            if is_pseudo_set!(SK::BORDER) {
                copy_keys!(BORDER_LEFT_TYPE, FLEX_GROW);
            }
            if is_pseudo_set!(SK::FLEX_GROW) {
                copy_keys!(FLEX_GROW, FLEX_SHRINK);
            }
            if is_pseudo_set!(SK::FLEX_SHRINK) {
                copy_keys!(FLEX_SHRINK, FLEX_BASIS_TYPE);
            }
            if is_pseudo_set!(SK::FLEX_BASIS) {
                copy_keys!(FLEX_BASIS_TYPE, WIDTH_TYPE);
                copy_keys!(FLEX_BASIS_CALC_LENGTH, WIDTH_CALC_LENGTH);
            }
            if is_pseudo_set!(SK::SIZE) {
                copy_keys!(WIDTH_TYPE, MIN_WIDTH_TYPE);
                copy_keys!(WIDTH_CALC_LENGTH, MIN_WIDTH_CALC_LENGTH);
            }
            if is_pseudo_set!(SK::MIN_SIZE) {
                copy_keys!(MIN_WIDTH_TYPE, MAX_WIDTH_TYPE);
                copy_keys!(MIN_WIDTH_CALC_LENGTH, MAX_WIDTH_CALC_LENGTH);
            }
            if is_pseudo_set!(SK::MAX_SIZE) {
                copy_keys!(MAX_WIDTH_TYPE, GAP_ROW_TYPE);
                copy_keys!(MAX_WIDTH_CALC_LENGTH, GAP_ROW_CALC_LENGTH);
            }
            if is_pseudo_set!(SK::GAP) {
                copy_keys!(GAP_ROW_TYPE, ASPECT_RATIO);
                let start = StyleKeys::GAP_ROW_CALC_LENGTH as usize;
                dst.data_mut()[start..start + 8].copy_from_slice(&src.data()[start..start + 8]);
            }
            if is_pseudo_set!(SK::ASPECT_RATIO) {
                copy_keys!(ASPECT_RATIO, GRID_AUTO_FLOW);
            }
            if is_pseudo_set!(SK::GRID_AUTO_FLOW) {
                copy_keys!(GRID_AUTO_FLOW, GRID_COLUMN_START_TYPE);
            }
            // Placements store their four types, then their four values.
            if is_pseudo_set!(SK::GRID_COLUMN) {
                copy_keys!(GRID_COLUMN_START_TYPE, GRID_ROW_START_TYPE);
                copy_keys!(GRID_COLUMN_START_VALUE, GRID_ROW_START_VALUE);
            }
            if is_pseudo_set!(SK::GRID_ROW) {
                copy_keys!(GRID_ROW_START_TYPE, GRID_COLUMN_START_VALUE);
                copy_keys!(GRID_ROW_START_VALUE, SCROLLBAR_WIDTH);
            }
            if is_pseudo_set!(SK::SCROLLBAR_WIDTH) {
                copy_keys!(SCROLLBAR_WIDTH, ALIGN);
            }
            if is_pseudo_set!(SK::ALIGN) {
                copy_keys!(ALIGN, BOX_SIZING);
            }
            if is_pseudo_set!(SK::BOX_SIZING) {
                copy_keys!(BOX_SIZING, OVERFLOW);
            }
            if is_pseudo_set!(SK::OVERFLOW) {
                copy_keys!(OVERFLOW, TABLE_PART);
            }
            if is_pseudo_set!(SK::TABLE_PART) {
                let table = StyleKeys::TABLE_FLAGS as usize..StyleKeys::BORDER_SPACING_Y as usize + 4;
                dst.data_mut()[table.clone()].copy_from_slice(&src.data()[table]);
            }
            if is_pseudo_set!(SK::ITEM_IS_REPLACED) {
                copy_keys!(ITEM_IS_REPLACED, DISPLAY_MODE);
            }
            if is_pseudo_set!(SK::DISPLAY_MODE) {
                copy_keys!(DISPLAY_MODE, FORCE_INLINE);
            }
            if is_pseudo_set!(SK::FORCE_INLINE) {
                copy_keys!(FORCE_INLINE, MIN_CONTENT_WIDTH);
            }
            if is_pseudo_set!(SK::MIN_CONTENT_WIDTH) {
                copy_keys!(MIN_CONTENT_WIDTH, MIN_CONTENT_HEIGHT);
            }
            if is_pseudo_set!(SK::MIN_CONTENT_HEIGHT) {
                copy_keys!(MIN_CONTENT_HEIGHT, MAX_CONTENT_WIDTH);
            }
            if is_pseudo_set!(SK::MAX_CONTENT_WIDTH) {
                copy_keys!(MAX_CONTENT_WIDTH, MAX_CONTENT_HEIGHT);
            }
            if is_pseudo_set!(SK::MAX_CONTENT_HEIGHT) {
                copy_keys!(MAX_CONTENT_HEIGHT, BORDER_LEFT_STYLE);
            }

            // Float, Clear, Object Fit
            if is_pseudo_set!(SK::FLOAT) {
                copy_keys!(FLOAT, CLEAR);
            }
            if is_pseudo_set!(SK::CLEAR) {
                copy_keys!(CLEAR, OBJECT_FIT);
            }
            if is_pseudo_set!(SK::OBJECT_FIT) {
                copy_keys!(OBJECT_FIT, FONT_METRICS_ASCENT_OFFSET);
            }

            // Z-Index
            if is_pseudo_set!(SK::Z_INDEX) {
                copy_keys!(Z_INDEX, ITEM_IS_LIST);
                copy_keys!(STACKING, CONTAIN);
                copy_keys!(MIX_BLEND_MODE, FONT_VARIANT_NUMERIC);
            }
            if is_pseudo_set!(SK::SPACE_3D) {
                copy_keys!(SPACE_3D, TRANSFORM_ORIGIN_Z);
            }

            if is_pseudo_set!(SK::ORDER) {
                let order = src.get_order();
                dst.set_order(order);
            }

            // List style
            if is_pseudo_set!(SK::LIST_STYLE_POSITION) {
                copy_keys!(LIST_STYLE_POSITION, LIST_STYLE_TYPE);
            }
            if is_pseudo_set!(SK::LIST_STYLE_TYPE) {
                copy_keys!(LIST_STYLE_TYPE, LIST_STYLE_POSITION_STATE);
            }
        };

        // CSS specificity order: later entries override earlier ones.
        // :active overrides :focus, :focus overrides :hover.
        if let Some(p) = &self.pseudo_styles {
            if flags.contains(PseudoStates::HOVER) {
                if let Some(s) = &p.hover {
                    merge_from(s, &mut result);
                }
            }
            if flags.contains(PseudoStates::FOCUS_WITHIN) {
                if let Some(s) = &p.focus_within {
                    merge_from(s, &mut result);
                }
            }
            if flags.contains(PseudoStates::FOCUS) {
                if let Some(s) = &p.focus {
                    merge_from(s, &mut result);
                }
            }
            if flags.contains(PseudoStates::FOCUS_VISIBLE) {
                if let Some(s) = &p.focus_visible {
                    merge_from(s, &mut result);
                }
            }
            if flags.contains(PseudoStates::ACTIVE) {
                if let Some(s) = &p.active {
                    merge_from(s, &mut result);
                }
            }
            if flags.contains(PseudoStates::DISABLED) {
                if let Some(s) = &p.disabled {
                    merge_from(s, &mut result);
                }
            }
            if flags.contains(PseudoStates::CHECKED) {
                if let Some(s) = &p.checked {
                    merge_from(s, &mut result);
                }
            }
        }

        result
    }
}

#[derive(Debug, Clone)]
pub struct NodeRef {
    pub(crate) id: Id,
    pub(crate) guard: Arc<()>,
    pub(crate) tree: Arc<RwLock<TreeInner>>,
    pub(crate) deferred_cleanup: Arc<Mutex<Vec<Id>>>,
    pub(crate) node_data: Arc<RwLock<SecondaryMap<Id, NodeData>>>,
}

unsafe impl Send for NodeRef {}

impl NodeRef {
    pub fn id(&self) -> Id {
        self.id
    }

    /// Unique for the node's lifetime.
    pub fn raw_id(&self) -> u64 {
        use slotmap::Key;
        self.id.data().as_ffi()
    }
}

impl PartialEq for NodeRef {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

pub(crate) fn remove_unreferenced_subtree(
    tree: &mut TreeInner,
    node_data: &mut SecondaryMap<Id, NodeData>,
    root: Id,
) {
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        if let Some(children) = tree.children.remove(id) {
            for child in children {
                match tree.parents.get_mut(child) {
                    Some(parent) if *parent == Some(id) => *parent = None,
                    _ => continue,
                }
                let unreferenced = tree
                    .nodes
                    .get(child)
                    .map(|node| Arc::strong_count(&node.guard) == 1)
                    .unwrap_or(false);
                if unreferenced {
                    stack.push(child);
                }
            }
        }
        // Remove the node; Style::drop will release the arena handle
        tree.nodes.remove(id);
        forget_block_measure(tree.uid, id);
        tree.parents.remove(id);
        tree.hoisted_children.remove(id);
        tree.inline_out_of_flow.remove(id);
        tree.snapped.remove(id);
        tree.table_captions.remove(id);
        tree.transforms.remove(id);
        tree.moved_cells.remove(id);
        tree.float_context.remove(id);
        node_data.remove(id);
        tree.structure_dirty = true;
    }
}

pub(crate) fn is_collectable_root(tree: &TreeInner, id: Id) -> bool {
    let has_parent = tree.parents.get(id).map(|p| p.is_some()).unwrap_or(false);
    !has_parent
        && tree
            .nodes
            .get(id)
            .map(|node| Arc::strong_count(&node.guard) == 1)
            .unwrap_or(false)
}

/// Drain deferred node removals. Must be called when no read/write lock
/// is held on the tree (e.g. before `compute_layout`).
pub(crate) fn drain_deferred_cleanup(
    tree: &Arc<RwLock<TreeInner>>,
    deferred: &Arc<Mutex<Vec<Id>>>,
    node_data: &Arc<RwLock<SecondaryMap<Id, NodeData>>>,
) {
    let ids: Vec<Id> = {
        let mut queue = deferred.lock();
        if queue.is_empty() {
            return;
        }
        queue.drain(..).collect()
    };
    let mut tree = tree.write();
    let mut nd = node_data.write();
    for id in ids {
        if is_collectable_root(&tree, id) {
            remove_unreferenced_subtree(&mut tree, &mut nd, id);
        }
    }
}

impl Drop for NodeRef {
    fn drop(&mut self) {
        // 2 = this ref + default ref
        if Arc::strong_count(&self.guard) != 2 {
            return;
        }
        // Try non-blocking write lock first to avoid deadlocking with
        // concurrent read locks held by the layout algorithm.
        if let Some(mut tree) = self.tree.try_write() {
            let has_parent = tree
                .parents
                .get(self.id)
                .map(|p| p.is_some())
                .unwrap_or(false);
            if has_parent {
                return;
            }
            if let Some(mut nd) = self.node_data.try_write() {
                remove_unreferenced_subtree(&mut tree, &mut nd, self.id);
                return;
            }
        }
        // Lock is contended — defer cleanup to avoid deadlock.
        self.deferred_cleanup.lock().push(self.id);
    }
}

#[cfg(test)]
mod inline_measure_cache_tests {
    use super::*;

    fn known(w: Option<f32>, h: Option<f32>) -> Size<Option<f32>> {
        Size {
            width: w,
            height: h,
        }
    }

    fn avail(w: AvailableSpace, h: AvailableSpace) -> Size<AvailableSpace> {
        Size {
            width: w,
            height: h,
        }
    }

    #[test]
    fn text_fit_uses_max_content_only_when_it_fits() {
        use AvailableSpace::{Definite, MaxContent, MinContent};
        let mut cache = InlineMeasureCache::new();
        let max = Size {
            width: 120.0,
            height: 16.0,
        };
        cache.store(known(None, None), avail(MaxContent, MaxContent), max);

        let fit = |k, a| cache.text_fit_from_max_content(k, a);
        assert_eq!(
            fit(known(None, None), avail(Definite(300.0), MaxContent)),
            Some(max)
        );
        assert_eq!(
            fit(known(Some(120.4), None), avail(Definite(80.0), MaxContent)),
            Some(max)
        );
        assert_eq!(
            fit(known(None, None), avail(Definite(119.5), MaxContent)),
            None
        );
        assert_eq!(
            fit(known(Some(0.0), None), avail(Definite(300.0), MaxContent)),
            None
        );
        assert_eq!(fit(known(None, None), avail(MinContent, MaxContent)), None);
        assert_eq!(
            fit(known(None, Some(16.0)), avail(Definite(300.0), MaxContent)),
            None
        );
    }

    #[test]
    fn text_fit_floors_fractional_widths_only_on_android() {
        use AvailableSpace::{Definite, MaxContent};
        let mut cache = InlineMeasureCache::new();
        let max = Size {
            width: 55.2,
            height: 15.2,
        };
        cache.store(known(None, None), avail(MaxContent, MaxContent), max);

        let expected = if cfg!(target_os = "android") {
            None
        } else {
            Some(max)
        };
        assert_eq!(
            cache.text_fit_from_max_content(
                known(Some(55.2), None),
                avail(Definite(55.2), MaxContent)
            ),
            expected
        );
    }

    #[test]
    fn miss_on_empty_cache() {
        let cache = InlineMeasureCache::new();
        assert_eq!(
            cache.get(
                known(None, None),
                avail(AvailableSpace::MaxContent, AvailableSpace::MaxContent)
            ),
            None
        );
    }

    #[test]
    fn exact_value_hit() {
        let mut cache = InlineMeasureCache::new();
        let k = known(Some(120.0), None);
        let a = avail(AvailableSpace::Definite(120.0), AvailableSpace::MinContent);
        let result = Size {
            width: 100.0,
            height: 20.0,
        };

        cache.store(k, a, result);
        assert_eq!(cache.get(k, a), Some(result));
    }

    #[test]
    fn distinct_definite_widths_dont_collide() {
        // This is the exact scenario taffy's own combo-class Cache can't
        // handle: two different Definite(width) probes both fall in the
        // "neither known, x=definite/max, y=definite/max" combo-class, but
        // here they must be tracked (and returned) independently.
        let mut cache = InlineMeasureCache::new();
        let a1 = avail(AvailableSpace::Definite(100.0), AvailableSpace::MaxContent);
        let a2 = avail(AvailableSpace::Definite(200.0), AvailableSpace::MaxContent);
        let k = known(None, None);

        cache.store(
            k,
            a1,
            Size {
                width: 90.0,
                height: 20.0,
            },
        );
        cache.store(
            k,
            a2,
            Size {
                width: 190.0,
                height: 20.0,
            },
        );

        assert_eq!(
            cache.get(k, a1),
            Some(Size {
                width: 90.0,
                height: 20.0
            })
        );
        assert_eq!(
            cache.get(k, a2),
            Some(Size {
                width: 190.0,
                height: 20.0
            })
        );
    }

    #[test]
    fn miss_on_different_known_dimensions() {
        let mut cache = InlineMeasureCache::new();
        let a = avail(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        cache.store(
            known(Some(50.0), None),
            a,
            Size {
                width: 50.0,
                height: 10.0,
            },
        );

        assert_eq!(cache.get(known(Some(60.0), None), a), None);
    }

    #[test]
    fn overflow_beyond_capacity_evicts_round_robin_without_panicking() {
        let mut cache = InlineMeasureCache::new();
        let k = known(None, None);

        // Store more than INLINE_MEASURE_CACHE_SIZE distinct probes.
        for i in 0..(INLINE_MEASURE_CACHE_SIZE + 5) {
            let a = avail(
                AvailableSpace::Definite(i as f32),
                AvailableSpace::MaxContent,
            );
            cache.store(
                k,
                a,
                Size {
                    width: i as f32,
                    height: 1.0,
                },
            );
        }

        // The earliest entries were evicted (round-robin) — degrades to a
        // miss, not a wrong/stale result.
        let evicted = avail(AvailableSpace::Definite(0.0), AvailableSpace::MaxContent);
        assert_eq!(cache.get(k, evicted), None);

        // The most recent entries are still present and correct.
        let last_idx = INLINE_MEASURE_CACHE_SIZE + 4;
        let recent = avail(
            AvailableSpace::Definite(last_idx as f32),
            AvailableSpace::MaxContent,
        );
        assert_eq!(
            cache.get(k, recent),
            Some(Size {
                width: last_idx as f32,
                height: 1.0
            })
        );
    }

    #[test]
    fn clear_resets_everything() {
        let mut cache = InlineMeasureCache::new();
        let k = known(Some(10.0), Some(10.0));
        let a = avail(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        cache.store(
            k,
            a,
            Size {
                width: 10.0,
                height: 10.0,
            },
        );
        assert!(cache.get(k, a).is_some());

        cache.clear();
        assert_eq!(cache.get(k, a), None);
    }

    #[test]
    fn node_mark_dirty_clears_inline_measure_cache() {
        let mut arena = crate::style::arena::StyleArena::default();
        let mut node = Node::new(&mut arena as *mut _);
        let k = known(Some(10.0), None);
        let a = avail(AvailableSpace::Definite(10.0), AvailableSpace::MaxContent);
        node.inline_measure_cache.store(
            k,
            a,
            Size {
                width: 10.0,
                height: 5.0,
            },
        );
        assert!(node.inline_measure_cache.get(k, a).is_some());

        node.mark_dirty();
        assert_eq!(node.inline_measure_cache.get(k, a), None);
    }
}
