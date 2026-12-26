use crate::node::{
    drain_deferred_cleanup, InlineMeasureCache, Node, NodeData, NodeRef, NodeType, SubtreeAnalysis,
    DETAILS_ROLE_DETAILS, DETAILS_ROLE_SUMMARY,
};
use crate::{BoxSizing, CompactLength, Dimension, LengthPercentage, LengthPercentageAuto};
use crate::pass_lock::{PassGuard, RawRwLock, RwLock, RwLockReadGuard, RwLockWriteGuard};
use crate::style::arena::{StyleArena, StyleHandle, STYLE_BUFFER_SIZE};
use crate::style::style_guard::StyleGuard;
use crate::style::utils::{resolve_calc, CONTAIN_BLOCK_SIZE, CONTAIN_INLINE_SIZE};
use crate::style::{DisplayMode, Style};
use crate::writing_mode::LayoutFrame;
use parking_lot::lock_api::{MappedRwLockReadGuard, MappedRwLockWriteGuard};
use parking_lot::Mutex;
use slotmap::{new_key_type, Key, KeyData, SecondaryMap, SlotMap};
use std::cell::Cell;
use std::fmt::Debug;
use std::sync::atomic::AtomicU32;
use std::sync::Arc;
use style_atoms::Atom;
use taffy::tree::DetailedLayoutInfo;
use taffy::{
    compute_block_layout, compute_cached_layout, compute_flexbox_layout, compute_grid_lanes_layout,
    compute_grid_layout, compute_hidden_layout, compute_leaf_layout, compute_root_layout,
    round_layout, style::Clear, AbsoluteAxis, AvailableSpace, BlockContext, CacheTree, ClearState, CoreStyle,
    DetailedGridInfo, Direction, Display, Float, Layout, LayoutBlockContainer, LayoutInput, LayoutOutput,
    LayoutPartialTree, MaybeResolve, NodeId, PrintTree, Rect, ResolveOrZero, RoundTree, Size,
    SizingMode, SubgridTracks, TraversePartialTree, TraverseTree,
};

new_key_type! {
   pub struct Id;
}

impl From<Id> for NodeId {
    fn from(value: Id) -> Self {
        NodeId::from(value.data().as_ffi())
    }
}

impl From<NodeId> for Id {
    fn from(value: NodeId) -> Self {
        KeyData::from_ffi(value.into()).into()
    }
}

#[derive(Debug)]
/// # Locking Discipline
///
/// `node_data` lives in its own `RwLock` (`Tree.2`), independent of `TreeInner`.
/// During layout:
/// 1. `TreeInner` locks must be short and non-reentrant
/// 2. Never call FFI/measure while holding `TreeInner`
/// 3. Use `copy_measure()` to extract measure data, then call without locks
/// 4. Callbacks may freely access `node_data` (separate lock)
pub(crate) struct TreeInner {
    pub(crate) nodes: SlotMap<Id, Node>,
    pub(crate) parents: SecondaryMap<Id, Option<Id>>,
    pub(crate) children: SecondaryMap<Id, Vec<Id>>,
    // Out-of-flow boxes for which this node is the containing block. Written by taffy's
    // out-of-flow pass, read by `round_layout`.
    pub(crate) hoisted_children: SecondaryMap<Id, Vec<Id>>,
    // Reverse of `hoisted_children`. Only holds boxes whose containing block is not their
    // tree parent, i.e. the ones whose native view attaches somewhere else.
    pub(crate) containing_block: SecondaryMap<Id, Id>,
    // Boxes laid out for a line, with what they leave to an outer containing block.
    pub(crate) inline_out_of_flow: SecondaryMap<Id, taffy::OofCandidates>,
    // Space a table's captions take above its box, and the height of the box alone.
    pub(crate) table_captions: SecondaryMap<Id, (f32, f32)>,
    // What `space` has to know of `transform`, on the few nodes in 3D.
    pub(crate) transforms: SecondaryMap<Id, crate::space::Transform>,
    // Table cells whose content `vertical-align` moved in the last pass.
    pub(crate) moved_cells: SecondaryMap<Id, f32>,
    // What a scroll container last snapped to on x and y, and the offsets there.
    pub(crate) snapped: SecondaryMap<Id, [Option<(Id, f32)>; 2]>,
    // Transient float rectangles collected during pre-layout.
    // Keyed by the container Id (the block/inline container that holds floats).
    pub(crate) float_context: SecondaryMap<Id, Vec<FloatRect>>,
    // The rectangles estimated before the last pass, which `float_context` then corrected.
    pub(crate) float_estimates: Vec<(Id, Vec<FloatRect>)>,
    pub(crate) use_rounding: bool,
    // small nesting counter to avoid re-entrant inline-run aggregation
    pub(crate) inline_run_nesting: usize,
    // pending child ids for the inline run - set_unrounded_layout will consume these
    pub(crate) inline_run_pending: Vec<Id>,
    pub(crate) density: Arc<AtomicU32>,
    pub(crate) style_arena: Box<StyleArena>,
    // Sticky "does this tree contain any of X" hints, set (never cleared) from
    // `with_style_mut` whenever a style write results in a float/scroll-container
    // value. Lets `collect_floats`/`fix_scroll_container_sizes` skip their
    // full-tree walk entirely for the common float-free/scroll-free tree,
    // instead of unconditionally re-scanning every node on every layout pass.
    pub(crate) has_floats: bool,
    pub(crate) has_scroll_containers: bool,
    // Skips writing-mode syncs until some node declares a writing mode.
    pub(crate) has_writing_modes: bool,
    // Nodes that declared `order`, `float` or `display: contents`. Sticky, like the hints above.
    pub(crate) reordered: SecondaryMap<Id, ()>,
    // Nodes that declared a sizing keyword in a min or max size. Sticky too.
    pub(crate) keyword_limited: SecondaryMap<Id, ()>,
    // Boxes laid out in each container whose list differs from its tree children, during a pass.
    pub(crate) box_children: SecondaryMap<Id, Vec<Id>>,
    // Set when a node is removed from `nodes`; tells compute_layout's
    // sanitize pass it needs to scrub stale ids from `children`.
    pub(crate) structure_dirty: bool,
    /// Definite height offered to the current layout root. CSS falls back to it as the line
    /// length of vertical text whose height is otherwise indefinite.
    pub(crate) viewport_height: Option<f32>,
    pub(crate) uid: u64,
    // Each <details> (see `Tree::sync_details`) with the children it hid on the last sync.
    pub(crate) details: Vec<(Id, Vec<Id>)>,
    // Roots laid out as a block-level box filling the offered width (`Tree::set_stretch_root`).
    pub(crate) stretch_roots: SecondaryMap<Id, ()>,
    // The current pass root's stretched `size.width`, when it has one.
    pub(crate) root_stretch: Option<(Id, f32)>,
}

impl TreeInner {
    /// The boxes `id` lays out: its children in `order`, with `display: contents` unwrapped.
    #[inline(always)]
    pub(crate) fn boxes(&self, id: Id) -> Option<&Vec<Id>> {
        if !self.box_children.is_empty() {
            if let Some(boxes) = self.box_children.get(id) {
                return Some(boxes);
            }
        }
        self.children.get(id)
    }

    /// Whether an ancestor lays `id` out, so its own cache is always empty.
    fn is_laid_out_outside(&self, id: Id) -> bool {
        use crate::style::{TABLE_PART_CAPTION, TABLE_PART_CELL, TABLE_PART_TABLE};
        const OWN: [i8; 4] = [0, TABLE_PART_TABLE, TABLE_PART_CELL, TABLE_PART_CAPTION];
        self.is_contents(id) || !OWN.contains(&self.nodes[id].style().table_part())
    }

    fn is_contents(&self, id: Id) -> bool {
        self.nodes.get(id).is_some_and(|n| n.style().is_contents() && !n.is_text_container())
    }

    /// The space a table's captions take above its box, and the height of the box alone.
    pub(crate) fn captions_of(&self, id: Id) -> Option<(f32, f32)> {
        let captions = self.table_captions.get(id)?;
        let is_table = self.nodes[id].style().table_part() == crate::style::TABLE_PART_TABLE;
        is_table.then_some(*captions)
    }

    /// The nearest ancestor of `id` that has a box.
    pub(crate) fn box_parent(&self, id: Id) -> Option<Id> {
        let mut current = self.parents.get(id).copied().flatten();
        if self.reordered.is_empty() {
            return current;
        }
        while let Some(parent) = current.filter(|p| self.is_contents(*p)) {
            current = self.parents.get(parent).copied().flatten();
        }
        current
    }

    /// Whether the grid takes its columns or its rows from its parent.
    fn is_subgrid(&self, id: Id, is_columns: bool) -> bool {
        let Some(node) = self.nodes.get(id) else {
            return false;
        };
        let style = node.style();
        let template = if is_columns {
            &style.grid().subgrid_columns
        } else {
            &style.grid().subgrid_rows
        };
        if template.is_none() || !style.can_be_subgrid() {
            return false;
        }
        let parent = self.box_parent(id).and_then(|id| self.nodes.get(id));
        parent.is_some_and(|parent| {
            parent.style().get_display() == Display::Grid
                && (!self.has_writing_modes
                    || node.cached_writing_mode == parent.cached_writing_mode)
        })
    }

    /// Whether the box's children can move while its own layout stays the same and nothing in it is
    /// dirty: a subgrid's tracks are sized by its parent.
    pub(crate) fn moves_children(&self, id: Id) -> bool {
        self.is_contents(id) || self.is_subgrid(id, true) || self.is_subgrid(id, false)
    }

    fn collect_boxes(&self, id: Id, boxes: &mut Vec<Id>) {
        for &child in self.children.get(id).into_iter().flatten() {
            if self.is_contents(child) {
                self.collect_boxes(child, boxes);
            } else if self.nodes.contains_key(child) {
                boxes.push(child);
            }
        }
    }

    fn is_within(&self, id: Id, root: Id) -> bool {
        let mut current = Some(id);
        while let Some(at) = current {
            if at == root {
                return true;
            }
            current = self.parents.get(at).copied().flatten();
        }
        false
    }

    /// Whether floats outside `id` reach the lines inside it.
    fn shares_floats(&self, id: Id) -> bool {
        self.nodes.get(id).is_some_and(|node| {
            let style = node.style();
            let overflow = style.get_overflow();
            style.get_float() == Float::None
                && style.get_display() != Display::FlowRoot
                && !matches!(
                    style.get_position(),
                    taffy::Position::Absolute | taffy::Position::Fixed
                )
                && style.display_mode() != crate::style::DisplayMode::Box
                && [overflow.x, overflow.y].iter().all(|o| {
                    matches!(
                        o,
                        crate::style::Overflow::Visible | crate::style::Overflow::Clip
                    )
                })
        })
    }

    fn collect_texts_beside_floats(&self, container: Id, out: &mut Vec<Id>) {
        for &child in self.boxes(container).into_iter().flatten() {
            if !self.shares_floats(child) {
                continue;
            }
            let node = &self.nodes[child];
            let empty = self.boxes(child).is_none_or(|boxes| boxes.is_empty());
            if node.has_measure && (empty || node.is_text_container()) {
                out.push(child);
            } else if flows_blocks(node) {
                self.collect_texts_beside_floats(child, out);
            }
        }
    }

    /// The floats that reach into a text as `[left, top, width, height, side]` margin boxes in its
    /// content box, `side` 1 for left and 2 for right. Vertical text gets them in its sideways
    /// frame: x along the lines, y across them from the block-start side.
    pub(crate) fn floats_beside(&self, text: Id) -> Vec<f32> {
        let mut out = Vec::new();
        let Some(node) = self.nodes.get(text).filter(|_| self.has_floats) else {
            return out;
        };
        let mode = node.cached_writing_mode;
        let layout = node.unrounded_layout;
        let origin = content_origin(&layout);
        let (mut x, mut y) = (layout.location.x + origin.0, layout.location.y + origin.1);
        let mut current = text;
        while self.shares_floats(current) {
            let Some(parent) = self.box_parent(current) else {
                break;
            };
            let Some(container) = self.nodes.get(parent) else {
                break;
            };
            if !flows_blocks(container)
                || container.cached_writing_mode != mode
            {
                break;
            }
            let own = container.unrounded_layout;
            let inset = content_origin(&own);
            let offset = match crate::writing_mode::LayoutFrame::from_writing_mode(mode) {
                crate::writing_mode::LayoutFrame::Physical => (x - inset.0, y - inset.1),
                crate::writing_mode::LayoutFrame::VerticalLr => (y - inset.1, x - inset.0),
                crate::writing_mode::LayoutFrame::VerticalRl => (
                    y - inset.1,
                    (own.size.width - own.padding.right - own.border.right)
                        - (layout.location.x + layout.size.width)
                        + layout.padding.right
                        + layout.border.right,
                ),
            };
            for rect in self.float_context.get(parent).into_iter().flatten() {
                let [ml, mr, mt, mb] = rect.margin;
                let side = match rect.side {
                    Float::Left => 1.0,
                    Float::Right => 2.0,
                    _ => continue,
                };
                let (width, height) = (rect.right + ml + mr, rect.bottom + mt + mb);
                let top = rect.top - mt - offset.1;
                if width > 0.0 && height > 0.0 && top + height > 0.0 {
                    out.extend_from_slice(&[rect.left - ml - offset.0, top, width, height, side]);
                }
            }
            if mode != crate::style::WritingMode::HorizontalTb {
                break;
            }
            x += own.location.x;
            y += own.location.y;
            current = parent;
        }
        out
    }

    /// A float sits beside the line it is written in, not under it.
    fn put_floats_before_their_lines(&self, boxes: &mut Vec<Id>) {
        let mut line = None;
        for index in 0..boxes.len() {
            let node = &self.nodes[boxes[index]];
            let style = node.style();
            if style.get_position() == taffy::Position::Absolute
                || style.get_position() == taffy::Position::Fixed
            {
                continue;
            }
            if style.get_float() != Float::None {
                if let Some(at) = line {
                    boxes[at..=index].rotate_right(1);
                    line = Some(at + 1);
                }
            } else if node.is_anonymous {
                line.get_or_insert(index);
            } else {
                line = None;
            }
        }
    }

    fn update_box_children(&mut self) {
        self.box_children.clear();
        if self.reordered.is_empty() {
            return;
        }
        let mut reordered = std::mem::take(&mut self.reordered);
        reordered.retain(|id, _| {
            self.nodes
                .get(id)
                .is_some_and(|n| n.style().reorders_boxes())
        });
        self.reordered = reordered;
        let containers: Vec<Id> = self
            .reordered
            .keys()
            .filter_map(|id| self.box_parent(id))
            .collect();
        for container in containers {
            if self.box_children.contains_key(container) {
                continue;
            }
            let mut boxes = Vec::new();
            self.collect_boxes(container, &mut boxes);
            if matches!(
                self.nodes[container].style().get_display(),
                Display::Flex | Display::Grid | Display::GridLanes
            ) {
                boxes.sort_by_key(|id| self.nodes[*id].style().get_order());
            } else {
                self.put_floats_before_their_lines(&mut boxes);
            }
            self.box_children.insert(container, boxes);
        }
    }

    /// The font size (CSS px) `em` resolves against for `id`: its own, a percentage of its
    /// parent's, or the inherited one, as the platforms resolve text.
    pub(crate) fn font_size(&self, id: Id) -> f32 {
        let mut factor = 1.0;
        let mut current = Some(id);
        while let Some(node_id) = current {
            if let Some(node) = self.nodes.get(node_id) {
                match node.style().own_font_size() {
                    Some(Ok(px)) => return factor * px,
                    Some(Err(fraction)) => factor *= fraction,
                    None => {}
                }
            }
            current = self.parents.get(node_id).copied().flatten();
        }
        factor * crate::style::DEFAULT_FONT_SIZE
    }

    /// The font size an `em` margin or `fit-tolerance: normal` of `id` needs, or the default
    /// when it has neither.
    #[inline(always)]
    pub(crate) fn margin_em_basis(&self, id: Id) -> f32 {
        match self.nodes.get(id) {
            Some(node) if node.style().has_em_margin() || node.style().has_em_fit_tolerance() => {
                self.font_size(id)
            }
            _ => crate::style::DEFAULT_FONT_SIZE,
        }
    }
    pub fn new() -> Self {
        Self {
            nodes: Default::default(),
            parents: Default::default(),
            children: Default::default(),
            hoisted_children: Default::default(),
            containing_block: Default::default(),
            inline_out_of_flow: Default::default(),
            snapped: Default::default(),
            table_captions: Default::default(),
            transforms: Default::default(),
            moved_cells: Default::default(),
            use_rounding: false,
            inline_run_nesting: 0,
            inline_run_pending: Vec::new(),
            density: Arc::new(AtomicU32::new(1f32.to_bits())),
            style_arena: Box::default(),
            float_context: Default::default(),
            float_estimates: Vec::new(),
            has_floats: false,
            reordered: Default::default(),
            keyword_limited: Default::default(),
            box_children: Default::default(),
            has_scroll_containers: false,
            has_writing_modes: false,
            structure_dirty: false,
            viewport_height: None,
            uid: next_tree_uid(),
            details: Vec::new(),
            stretch_roots: Default::default(),
            root_stretch: None,
        }
    }

    pub fn with_capacity(value: usize) -> Self {
        Self {
            nodes: SlotMap::with_capacity_and_key(value),
            parents: SecondaryMap::with_capacity(value),
            children: SecondaryMap::with_capacity(value),
            hoisted_children: SecondaryMap::with_capacity(value),
            containing_block: Default::default(),
            inline_out_of_flow: Default::default(),
            snapped: Default::default(),
            table_captions: Default::default(),
            transforms: Default::default(),
            moved_cells: Default::default(),
            float_context: SecondaryMap::with_capacity(value),
            float_estimates: Vec::new(),
            use_rounding: false,
            inline_run_nesting: 0,
            inline_run_pending: Vec::new(),
            density: Arc::new(AtomicU32::new(1f32.to_bits())),
            style_arena: Box::new(StyleArena::with_capacity(&[0u8; STYLE_BUFFER_SIZE], value)),
            has_floats: false,
            reordered: Default::default(),
            keyword_limited: Default::default(),
            box_children: Default::default(),
            has_scroll_containers: false,
            has_writing_modes: false,
            structure_dirty: false,
            viewport_height: None,
            uid: next_tree_uid(),
            details: Vec::new(),
            stretch_roots: Default::default(),
            root_stretch: None,
        }
    }

    #[inline(always)]
    pub fn node_from_id_mut(&mut self, node_id: NodeId) -> &mut Node {
        self.nodes.get_mut(node_id.into()).unwrap()
    }

    #[inline(always)]
    pub fn prepare_mut(&mut self, node_id: NodeId) {
        if let Some(node) = self.nodes.get_mut(node_id.into()) {
            let _ = node.style_mut();
        }
    }
}

impl Default for TreeInner {
    fn default() -> Self {
        Self::new()
    }
}

/// Text beside floats is measured before they are placed, then again where they moved.
const MAX_FLOAT_PASSES: usize = 4;

fn flows_blocks(node: &Node) -> bool {
    matches!(
        node.style().get_display(),
        Display::Block | Display::FlowRoot
    )
}

fn content_origin(layout: &Layout) -> (f32, f32) {
    (
        layout.border.left + layout.padding.left,
        layout.border.top + layout.padding.top,
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FloatRect {
    // Note: `left`/`top` are the position, `right`/`bottom` are used as
    // width/height for compatibility with existing `taffy::Rect` usage in
    // this codebase (i.e. `top + bottom` gives the bottom edge).
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub side: Float,
    pub node: Id,
    /// Resolved margins: left, right, top, bottom.
    pub margin: [f32; 4],
}

thread_local! {
    /// Depth of `Tree::compute_layout` calls on this thread.
    ///
    /// A leaf's measure callback writes back into the tree — text measurement
    /// pushes the segments it just resolved for the inline layout to consume.
    /// That write-back must not invalidate anything, since it's produced *by*
    /// the pass that's about to read it; `mark_dirty` climbing to the root on
    /// every measure made cache misses multiply up the tree.
    static LAYOUT_DEPTH: Cell<usize> = const { Cell::new(0) };
}

#[inline]
fn quantize_key(w: f32) -> f32 {
    (w * 64.0).round() / 64.0
}

/// The style values a leaf layout reads, copied out so the tree lock can drop before measuring.
#[derive(Clone, Copy)]
pub(crate) struct LeafStyle {
    generates_box: bool,
    is_block: bool,
    is_replaced: bool,
    box_sizing: taffy::BoxSizing,
    direction: taffy::Direction,
    overflow: taffy::Point<taffy::Overflow>,
    scrollbar_width: f32,
    position: taffy::Position,
    inset: taffy::Rect<taffy::LengthPercentageAuto>,
    pub(crate) size: taffy::Size<taffy::Dimension>,
    min_size: taffy::Size<taffy::LengthPercentageAuto>,
    max_size: taffy::Size<taffy::LengthPercentageAuto>,
    aspect_ratio: Option<f32>,
    margin: taffy::Rect<taffy::LengthPercentageAuto>,
    padding: taffy::Rect<taffy::LengthPercentage>,
    border: taffy::Rect<taffy::LengthPercentage>,
    contain: taffy::Contain,
}

impl taffy::CoreStyle for LeafStyle {
    type CustomIdent = Atom;

    #[inline(always)]
    fn box_generation_mode(&self) -> taffy::BoxGenerationMode {
        if self.generates_box {
            taffy::BoxGenerationMode::Normal
        } else {
            taffy::BoxGenerationMode::None
        }
    }
    #[inline(always)]
    fn is_block(&self) -> bool {
        self.is_block
    }
    #[inline(always)]
    fn is_compressible_replaced(&self) -> bool {
        self.is_replaced
    }
    #[inline(always)]
    fn is_replaced(&self) -> bool {
        self.is_replaced
    }
    #[inline(always)]
    fn box_sizing(&self) -> taffy::BoxSizing {
        self.box_sizing
    }
    #[inline(always)]
    fn direction(&self) -> taffy::Direction {
        self.direction
    }
    #[inline(always)]
    fn overflow(&self) -> taffy::Point<taffy::Overflow> {
        self.overflow
    }
    #[inline(always)]
    fn scrollbar_width(&self) -> f32 {
        self.scrollbar_width
    }
    #[inline(always)]
    fn position(&self) -> taffy::Position {
        self.position
    }
    #[inline(always)]
    fn inset(&self) -> taffy::Rect<taffy::LengthPercentageAuto> {
        self.inset
    }
    #[inline(always)]
    fn size(&self) -> taffy::Size<taffy::Dimension> {
        self.size
    }
    #[inline(always)]
    fn min_size(&self) -> taffy::Size<taffy::LengthPercentageAuto> {
        self.min_size
    }
    #[inline(always)]
    fn max_size(&self) -> taffy::Size<taffy::LengthPercentageAuto> {
        self.max_size
    }
    #[inline(always)]
    fn aspect_ratio(&self) -> Option<f32> {
        self.aspect_ratio
    }
    #[inline(always)]
    fn margin(&self) -> taffy::Rect<taffy::LengthPercentageAuto> {
        self.margin
    }
    #[inline(always)]
    fn padding(&self) -> taffy::Rect<taffy::LengthPercentage> {
        self.padding
    }
    #[inline(always)]
    fn border(&self) -> taffy::Rect<taffy::LengthPercentage> {
        self.border
    }
    #[inline(always)]
    fn contain(&self) -> taffy::Contain {
        self.contain
    }
}

#[inline]
pub(crate) fn leaf_layout_style(style: &Style, em_basis: f32) -> LeafStyle {
    let generates_box = style.box_generation_mode() != taffy::BoxGenerationMode::None;
    LeafStyle {
        generates_box,
        is_block: generates_box && style.is_block(),
        is_replaced: style.is_compressible_replaced(),
        box_sizing: style.box_sizing(),
        direction: style.direction(),
        overflow: style.overflow(),
        scrollbar_width: style.scrollbar_width(),
        position: style.position(),
        inset: style.inset(),
        size: style.size(),
        min_size: style.min_size(),
        max_size: style.max_size(),
        aspect_ratio: style.aspect_ratio(),
        margin: style.get_margin_em(em_basis),
        padding: style.padding(),
        border: style.border(),
        contain: style.contain(),
    }
}

/// The content-box size of a leaf with a `known` border-box size. compute_leaf_layout gives the
/// measure the border box as `known` and the content box as `available`.
pub(crate) fn known_content_box(
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
) -> Size<Option<f32>> {
    let content = |known: Option<f32>, available: AvailableSpace| {
        known.and(available.into_option()).map(|size| size.max(0.0))
    };
    Size {
        width: content(known.width, available.width),
        height: content(known.height, available.height),
    }
}

pub(crate) fn key_available(space: AvailableSpace, key: fn(f32) -> f32) -> AvailableSpace {
    match space {
        AvailableSpace::Definite(w) => AvailableSpace::Definite(key(w)),
        other => other,
    }
}

/// Half the 1/64 px step that text widths round up to, so a box a step over a whole pixel wraps at
/// the next one.
pub(crate) const WRAP_WIDTH_TOLERANCE: f32 = 1.0 / 128.0;

/// See `ceilConstraint` in TextEngine.kt.
pub(crate) fn ceil_constraint(w: f32) -> f32 {
    let kotlin_wraps_at_w = w > WRAP_WIDTH_TOLERANCE;
    if kotlin_wraps_at_w {
        (w - WRAP_WIDTH_TOLERANCE).ceil()
    } else {
        w
    }
}

pub(crate) fn keys_by_wrap_width(tree: &TreeInner, id: Id) -> bool {
    cfg!(target_os = "android")
        && tree
            .nodes
            .get(id)
            .is_some_and(|node| node.measures_with_text_engine)
        && !indent_resolves_against_exact_width(tree, id)
}

/// See `resolveTextIndent` in Style.kt.
fn indent_resolves_against_exact_width(tree: &TreeInner, id: Id) -> bool {
    use crate::style::{StyleKeys, STYLE_STATE_INHERIT, TEXT_INDENT_TYPE_PERCENT};
    let mut current = id;
    while let Some(node) = tree.nodes.get(current) {
        let data = node.style().data();
        match tree.parents.get(current).copied().flatten() {
            Some(parent) if data[StyleKeys::TEXT_INDENT_STATE as usize] == STYLE_STATE_INHERIT => {
                current = parent
            }
            _ => return data[StyleKeys::TEXT_INDENT_TYPE as usize] == TEXT_INDENT_TYPE_PERCENT,
        }
    }
    false
}

/// Platforms whose text measure breaks greedily and reports the widest line,
/// so a text leaf's max-content result answers any width at least that wide.
pub(crate) const TEXT_FIT_FROM_MAX_CONTENT: bool = cfg!(any(
    target_os = "android",
    target_vendor = "apple",
    target_os = "windows"
));

static BLOCK_MEASURE_CACHE: std::sync::OnceLock<parking_lot::Mutex<BlockMeasureMap>> =
    std::sync::OnceLock::new();

type BlockMeasureMap = std::collections::HashMap<(u64, u64), InlineMeasureCache, NodeKeyHasher>;

fn next_tree_uid() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

#[inline]
fn block_key(tree_uid: u64, id: Id) -> (u64, u64) {
    (tree_uid, id.data().as_ffi())
}

#[derive(Default, Clone, Copy)]
struct NodeKeyHasher;

impl std::hash::BuildHasher for NodeKeyHasher {
    type Hasher = NodeKeyHash;
    fn build_hasher(&self) -> NodeKeyHash {
        NodeKeyHash(0)
    }
}

struct NodeKeyHash(u64);

impl std::hash::Hasher for NodeKeyHash {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(5) ^ b as u64).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
        }
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v ^ (v >> 32)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

#[inline]
fn block_measure_cache() -> parking_lot::MutexGuard<'static, BlockMeasureMap> {
    BLOCK_MEASURE_CACHE
        .get_or_init(|| parking_lot::Mutex::new(BlockMeasureMap::default()))
        .lock()
}

pub(crate) fn forget_block_measure(tree_uid: u64, id: Id) {
    block_measure_cache().remove(&block_key(tree_uid, id));
}

#[cfg(test)]
pub(crate) fn block_measure_cached(tree_uid: u64, id: Id) -> bool {
    block_measure_cache().contains_key(&block_key(tree_uid, id))
}

/// True while this thread is inside `Tree::compute_layout`.
pub fn in_layout_pass() -> bool {
    LAYOUT_DEPTH.with(|depth| depth.get() > 0)
}

struct LayoutPassGuard;

impl LayoutPassGuard {
    fn enter() -> Self {
        LAYOUT_DEPTH.with(|depth| depth.set(depth.get() + 1));
        Self
    }
}

impl Drop for LayoutPassGuard {
    fn drop(&mut self) {
        LAYOUT_DEPTH.with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}

/// Per-node grid geometry from taffy's grid algorithm; the out-of-flow pass reads it back to
/// place an abspos item in its grid area rather than the container's padding box.
///
/// Not behind the `RwLock`: the getter returns a `&` borrowed from `&self`, which no lock
/// guard can outlive.
#[derive(Debug, Clone)]
pub(crate) struct DetailedLayout {
    map: SecondaryMap<Id, DetailedLayoutInfo<Atom>>,
    /// Handed out by reference for nodes with nothing recorded.
    none: DetailedLayoutInfo<Atom>,
    /// The columns and rows each subgrid was last given by its parent grid.
    subgrids: SecondaryMap<Id, [Option<SubgridTracks<Atom>>; 2]>,
}

impl Default for DetailedLayout {
    fn default() -> Self {
        Self {
            map: SecondaryMap::new(),
            none: DetailedLayoutInfo::None,
            subgrids: SecondaryMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Tree(
    pub(crate) Arc<RwLock<TreeInner>>,
    pub(crate) Arc<Mutex<Vec<Id>>>,
    pub(crate) Arc<RwLock<SecondaryMap<Id, NodeData>>>,
    pub(crate) DetailedLayout,
);

impl Default for Tree {
    fn default() -> Self {
        Self::new()
    }
}

impl Tree {
    /// Returns a reference to the shared deferred-cleanup queue used by `NodeRef::Drop`.
    fn deferred_cleanup_queue(&self) -> &Arc<Mutex<Vec<Id>>> {
        &self.1
    }
}

impl Tree {
    #[inline(always)]
    pub fn prepare_mut(&mut self, node_id: NodeId) {
        self.inner_mut().prepare_mut(node_id);
    }
    pub fn density(&self) -> MappedRwLockReadGuard<'_, RawRwLock, Arc<AtomicU32>> {
        RwLockReadGuard::map(self.0.read(), |v| &v.density)
    }

    pub fn density_mut(&mut self) -> MappedRwLockWriteGuard<'_, RawRwLock, Arc<AtomicU32>> {
        RwLockWriteGuard::map(self.0.write(), |v| &mut v.density)
    }

    pub fn use_rounding(&self) -> bool {
        self.inner().use_rounding
    }

    pub fn set_use_rounding(&mut self, value: bool) {
        self.inner_mut().use_rounding = value;
    }

    pub fn inline_run_nesting(&self) -> usize {
        self.inner().inline_run_nesting
    }

    pub fn set_inline_run_nesting(&mut self, value: usize) {
        self.inner_mut().inline_run_nesting = value;
    }

    pub fn new() -> Self {
        Self(
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
        )
    }

    pub fn with_capacity(value: usize) -> Self {
        Self(
            Arc::new(RwLock::new(TreeInner::with_capacity(value))),
            Default::default(),
            Arc::new(RwLock::new(SecondaryMap::with_capacity(value))),
            Default::default(),
        )
    }

    fn inner_ptr(&self) -> &Arc<RwLock<TreeInner>> {
        &self.0
    }

    pub(crate) fn inner_mut(&mut self) -> MappedRwLockWriteGuard<'_, RawRwLock, TreeInner> {
        RwLockWriteGuard::map(self.0.write(), |v| v)
    }

    pub(crate) fn inner(&self) -> MappedRwLockReadGuard<'_, RawRwLock, TreeInner> {
        RwLockReadGuard::map(self.0.read(), |v| v)
    }

    pub fn nodes(&self) -> MappedRwLockReadGuard<'_, RawRwLock, SlotMap<Id, Node>> {
        RwLockReadGuard::map(self.0.read(), |v| &v.nodes)
    }

    pub fn nodes_mut(&mut self) -> MappedRwLockWriteGuard<'_, RawRwLock, SlotMap<Id, Node>> {
        RwLockWriteGuard::map(self.0.write(), |v| &mut v.nodes)
    }

    pub fn node_data(&self) -> RwLockReadGuard<'_, SecondaryMap<Id, NodeData>> {
        self.2.read()
    }

    pub fn node_data_mut(&mut self) -> RwLockWriteGuard<'_, SecondaryMap<Id, NodeData>> {
        self.2.write()
    }

    pub fn children_mut(
        &mut self,
    ) -> MappedRwLockWriteGuard<'_, RawRwLock, SecondaryMap<Id, Vec<Id>>> {
        RwLockWriteGuard::map(self.0.write(), |v| &mut v.children)
    }

    pub fn parents(&self) -> MappedRwLockReadGuard<'_, RawRwLock, SecondaryMap<Id, Option<Id>>> {
        RwLockReadGuard::map(self.0.read(), |v| &v.parents)
    }
    pub fn parents_mut(
        &mut self,
    ) -> MappedRwLockWriteGuard<'_, RawRwLock, SecondaryMap<Id, Option<Id>>> {
        RwLockWriteGuard::map(self.0.write(), |v| &mut v.parents)
    }

    pub fn print_tree(&self, root: Id) {
        print_tree(self, root.into());
    }

    #[inline(always)]
    fn node_from_id(&self, node_id: NodeId) -> MappedRwLockReadGuard<'_, RawRwLock, Node> {
        RwLockReadGuard::map(self.0.read(), |v| {
            let key: Id = node_id.into();
            match v.nodes.get(key) {
                Some(n) => n,
                None => panic!("missing node for id: {:?}", node_id),
            }
        })
    }

    #[inline(always)]
    fn node_from_id_mut(&mut self, node_id: NodeId) -> MappedRwLockWriteGuard<'_, RawRwLock, Node> {
        RwLockWriteGuard::map(self.0.write(), |v| v.nodes.get_mut(node_id.into()).unwrap())
    }

    /// Style handed to taffy, read in the frame of the algorithm asking for it.
    #[inline(always)]
    fn style_guard(&self, node_id: NodeId) -> StyleGuard<'_> {
        let frame = crate::writing_mode::current_frame();
        let (em_basis, width, type_, in_frame) = {
            let inner = self.inner();
            let id: Id = node_id.into();
            let type_ = inner
                .nodes
                .get(id)
                .map_or(NodeType::Normal, |node| node.type_);
            let width = inner
                .root_stretch
                .filter(|(root, _)| *root == id)
                .map(|(_, w)| w);
            let in_frame = !inner.has_writing_modes
                || inner.nodes.get(id).is_some_and(|node| {
                    LayoutFrame::from_writing_mode(node.cached_writing_mode) == frame
                });
            (inner.margin_em_basis(id), width, type_, in_frame)
        };
        StyleGuard(
            self.style_from_id(node_id),
            frame,
            em_basis,
            width,
            type_,
            in_frame,
        )
    }

    #[inline(always)]
    pub fn style_from_id(&self, node_id: NodeId) -> MappedRwLockReadGuard<'_, RawRwLock, Style> {
        RwLockReadGuard::map(self.0.read(), |v| {
            v.nodes.get(node_id.into()).unwrap().style()
        })
    }

    pub fn get_node_data(&self, node_id: NodeId) -> MappedRwLockReadGuard<'_, RawRwLock, NodeData> {
        RwLockReadGuard::map(self.2.read(), |v| v.get(node_id.into()).unwrap())
    }

    pub fn get_node_data_mut(
        &mut self,
        node_id: NodeId,
    ) -> MappedRwLockWriteGuard<'_, RawRwLock, NodeData> {
        RwLockWriteGuard::map(self.2.write(), |v| v.get_mut(node_id.into()).unwrap())
    }

    pub fn containing_block(&self, node_id: Id) -> Option<Id> {
        self.0.read().containing_block.get(node_id).copied()
    }

    pub fn children(&self, node_id: Id) -> Vec<NodeRef> {
        let tree = self.inner();
        tree.children
            .get(node_id)
            .map(|children| {
                children
                    .iter()
                    .map(|child| {
                        let id = *child;
                        let node = tree.nodes.get(id).unwrap();
                        NodeRef {
                            id,
                            guard: Arc::clone(&node.guard),
                            tree: Arc::clone(self.inner_ptr()),
                            deferred_cleanup: Arc::clone(self.deferred_cleanup_queue()),
                            node_data: Arc::clone(&self.2),
                        }
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or(vec![])
    }

    /// Clear transient float context before a layout pass.
    pub fn clear_float_context(&mut self) {
        // Clear each inner Vec without dropping it so the allocated capacity is
        // reused on the next layout pass, avoiding per-pass heap allocations.
        for (_, rects) in self.inner_mut().float_context.iter_mut() {
            rects.clear();
        }
    }

    /// Collect floated children (by container) into `float_context`.
    /// This pass only records which children are floated and their side; sizing
    /// and precise rects are computed in a later step.
    pub fn collect_floats(&mut self, _root: Id) {
        let mut to_insert: Vec<(Id, Vec<FloatRect>)> = Vec::new();
        {
            let inner = self.inner();
            // Iterate containers and their children, record floated children.
            for (container_id, children) in inner.children.iter() {
                // Skip empty lists
                if children.is_empty() || inner.is_contents(container_id) {
                    continue;
                }
                let children = inner.boxes(container_id).unwrap_or(children);

                let mut floats: Vec<FloatRect> = Vec::new();

                for &child_id in children.iter() {
                    if let Some(node) = inner.nodes.get(child_id) {
                        let float_side = node.style().get_float();
                        let _ = float_side;
                        if float_side != Float::None {
                            floats.push(FloatRect {
                                left: 0.0,
                                top: 0.0,
                                right: 0.0,
                                bottom: 0.0,
                                side: float_side,
                                node: child_id,
                                margin: [0.0; 4],
                            });
                        }
                    } else {
                        // Node missing (possibly removed); skip gracefully.
                        continue;
                    }
                }

                if !floats.is_empty() {
                    to_insert.push((container_id, floats));
                }
            }
        }

        if !to_insert.is_empty() {
            let mut inner_mut = self.inner_mut();
            for (container_id, floats) in to_insert.into_iter() {
                inner_mut.float_context.insert(container_id, floats);
            }
        }
    }

    /// Measure floated children and populate width/height in `float_context`.
    /// Uses the provided `available_space` as a parent reference for resolving
    /// percentage sizes; when a node has a native measure callback, it will be
    /// invoked.
    pub fn measure_place_floats(&mut self, _root: Id, available_space: Size<AvailableSpace>) {
        // Build a list of containers to process under read lock, then perform
        // measurements by acquiring node_data as needed.
        let mut work: Vec<(Id, Vec<Id>)> = Vec::new();
        {
            let inner = self.inner();
            for (container_id, floats) in inner.float_context.iter() {
                let ids = floats.iter().map(|f| f.node).collect::<Vec<_>>();
                if !ids.is_empty() {
                    work.push((container_id, ids));
                }
            }
        }

        if work.is_empty() {
            return;
        }

        // For measurement, we will write back sizes into float_context.
        for (container_id, ids) in work.into_iter() {
            // before measuring the floats we need an estimate of the available
            // space for *this* container.  We resolve the container's explicit
            // width/height against the incoming available_space and clamp with
            // min/max rules.  This gives us something closer to what the layout
            // pass will eventually use than blindly using the root size.
            // A vertical container places its floats in its own frame, where lines run down
            // it: x along the lines (its height), y across them from its block-start side.
            // Exclusions stay in that frame, which is the one its sideways text is laid out in.
            let frame = {
                let inner = self.inner();
                if inner.has_writing_modes {
                    inner.nodes.get(container_id).map_or(
                        crate::writing_mode::LayoutFrame::Physical,
                        |n| {
                            crate::writing_mode::LayoutFrame::from_writing_mode(
                                n.cached_writing_mode,
                            )
                        },
                    )
                } else {
                    crate::writing_mode::LayoutFrame::Physical
                }
            };
            let vertical = frame.is_vertical();
            let (container_space, container_w, container_h) = {
                let parent_w = available_space.width.into_option().unwrap_or(f32::INFINITY);
                let parent_h = available_space
                    .height
                    .into_option()
                    .unwrap_or(f32::INFINITY);

                let (style_size, style_min, style_max, padding, border, border_box) = {
                    let lock = self.0.read();
                    let node = lock.nodes.get(container_id).unwrap();
                    let style = node.style();
                    (
                        style.get_size(),
                        style.get_min_size(),
                        style.get_max_size(),
                        style.get_padding(),
                        style.get_border(),
                        style.get_box_sizing() == taffy::BoxSizing::BorderBox,
                    )
                };

                let mut w = style_size
                    .width
                    .maybe_resolve(parent_w, resolve_calc)
                    .unwrap_or(parent_w);
                let mut h = style_size
                    .height
                    .maybe_resolve(parent_h, resolve_calc)
                    .unwrap_or(parent_h);

                if let Some(min_w) = style_min.width.maybe_resolve(parent_w, resolve_calc) {
                    w = w.max(min_w);
                }
                if let Some(max_w) = style_max
                    .width
                    .maybe_resolve(parent_w, resolve_calc)
                {
                    w = w.min(max_w);
                }
                if let Some(min_h) = style_min.height.maybe_resolve(parent_h, resolve_calc) {
                    h = h.max(min_h);
                }
                if let Some(max_h) = style_max
                    .height
                    .maybe_resolve(parent_h, resolve_calc)
                {
                    h = h.min(max_h);
                }

                // Floats sit in the content box. A border-box or auto width still
                // includes the padding and border.
                let inset = |a: taffy::LengthPercentage, b: taffy::LengthPercentage| {
                    a.resolve_or_zero(Some(parent_w), resolve_calc)
                        + b.resolve_or_zero(Some(parent_w), resolve_calc)
                };
                let pb_x = inset(padding.left, padding.right) + inset(border.left, border.right);
                let pb_y = inset(padding.top, padding.bottom) + inset(border.top, border.bottom);
                if border_box || style_size.width.is_auto() {
                    w = (w - pb_x).max(0.0);
                }
                if border_box || style_size.height.is_auto() {
                    h = (h - pb_y).max(0.0);
                }

                (
                    Size {
                        width: AvailableSpace::Definite(w),
                        height: AvailableSpace::Definite(h),
                    },
                    w,
                    h,
                )
            };
            let container_w = if vertical { container_h } else { container_w };

            for child_id in ids.into_iter() {
                // Extract measure/style under short locks
                let (has_measure, style_size, measure) = {
                    let lock = self.0.read();
                    let node = lock.nodes.get(child_id).unwrap();
                    let has_measure = node.has_measure;
                    let style_size = node.style().get_size();
                    let measure = self.node_data().get(child_id).unwrap().copy_measure();
                    (has_measure, style_size, measure)
                };

                // Resolve style-specified widths/heights against this container's
                // available space.
                let parent_w = container_space.width.into_option().unwrap_or(f32::INFINITY);
                let parent_h = container_space
                    .height
                    .into_option()
                    .unwrap_or(f32::INFINITY);

                // base resolved size from explicit width/height
                let mut resolved_width = style_size.width.maybe_resolve(parent_w, resolve_calc);
                let mut resolved_height = style_size.height.maybe_resolve(parent_h, resolve_calc);

                // Read min/max sizes under a single lock instead of two separate acquisitions
                let (style_min, style_max) = {
                    let lock = self.0.read();
                    let node = lock.nodes.get(child_id).unwrap();
                    (node.style().get_min_size(), node.style().get_max_size())
                };

                if let Some(min_w) = style_min.width.maybe_resolve(parent_w, resolve_calc) {
                    if let Some(w) = resolved_width {
                        resolved_width = Some(w.max(min_w));
                    }
                }
                if let Some(min_h) = style_min.height.maybe_resolve(parent_h, resolve_calc) {
                    if let Some(h) = resolved_height {
                        resolved_height = Some(h.max(min_h));
                    }
                }
                if let Some(max_w) = style_max
                    .width
                    .maybe_resolve(parent_w, resolve_calc)
                {
                    if let Some(w) = resolved_width {
                        resolved_width = Some(w.min(max_w));
                    }
                }
                if let Some(max_h) = style_max
                    .height
                    .maybe_resolve(parent_h, resolve_calc)
                {
                    if let Some(h) = resolved_height {
                        resolved_height = Some(h.min(max_h));
                    }
                }

                let final_known = taffy::Size {
                    width: resolved_width,
                    height: resolved_height,
                };

                let mut measured = if !has_measure {
                    taffy::Size {
                        width: final_known.width.unwrap_or(0.0),
                        height: final_known.height.unwrap_or(0.0),
                    }
                } else {
                    // IMPORTANT: `measure` was obtained via `copy_measure()` above
                    // under a short lock. Do NOT call platform/native measurement
                    // while holding `inner_mut()` or long-lived locks — the
                    // expectation is that callers snapshot required data then
                    // invoke the measure callback outside locks.

                    measure.measure(final_known, container_space)
                };

                // clamp measurement result as well (measure callbacks are free to
                // return anything).
                if let Some(min_w) = style_min.width.maybe_resolve(parent_w, resolve_calc) {
                    measured.width = measured.width.max(min_w);
                }
                if let Some(min_h) = style_min.height.maybe_resolve(parent_h, resolve_calc) {
                    measured.height = measured.height.max(min_h);
                }
                if let Some(max_w) = style_max
                    .width
                    .maybe_resolve(parent_w, resolve_calc)
                {
                    measured.width = measured.width.min(max_w);
                }
                if let Some(max_h) = style_max
                    .height
                    .maybe_resolve(parent_h, resolve_calc)
                {
                    measured.height = measured.height.min(max_h);
                }

                // Write back into float_context
                let mut inner_mut = self.inner_mut();
                if let Some(vec) = inner_mut.float_context.get_mut(container_id) {
                    if let Some(fr) = vec.iter_mut().find(|f| f.node == child_id) {
                        let size = frame.size(measured);
                        fr.right = size.width; // right := width
                        fr.bottom = size.height; // bottom := height
                    }
                }
            }

            // After measuring all floats for this container, assign x/y positions
            // using a simple left/right stacking algorithm. Margins and clears are
            // not yet applied here.
            // Use Vec<(Id, T)> with linear scan instead of HashMap for small
            // float collections — better cache locality, no hashing overhead.
            let mut clear_list: Vec<(Id, Clear)> = Vec::new();
            let mut margin_list: Vec<(Id, (f32, f32, f32, f32))> = Vec::new();
            {
                let inner = self.inner();
                if let Some(orig_vec) = inner.float_context.get(container_id) {
                    for fr in orig_vec.iter() {
                        if let Some(node) = inner.nodes.get(fr.node) {
                            clear_list.push((fr.node, node.style().get_clear()));
                            let m = node
                                .style()
                                .get_margin_em(inner.margin_em_basis(fr.node))
                                .resolve_or_zero(Some(container_w), resolve_calc);
                            let m = frame.rect(m);
                            margin_list.push((fr.node, (m.left, m.right, m.top, m.bottom)));
                        }
                    }
                }
            }

            let mut inner_mut = self.inner_mut();
            if let Some(vec) = inner_mut.float_context.get_mut(container_id) {
                // place floats with vertical stacking and clear rules
                let mut placed: Vec<FloatRect> = Vec::new();
                for fr in vec.iter_mut() {
                    let width = fr.right;
                    let height = fr.bottom;
                    let side = fr.side;
                    let clear = clear_list
                        .iter()
                        .find(|(id, _)| *id == fr.node)
                        .map(|(_, c)| *c)
                        .unwrap_or(Clear::None);

                    let mut y = 0.0_f32;
                    // apply clear constraints initially
                    if matches!(clear, Clear::Left | Clear::Both) {
                        let mut max_bot = 0.0_f32;
                        for p in &placed {
                            if p.side == Float::Left {
                                let (_pl, _pr, _pt, pb) = margin_list
                                    .iter()
                                    .find(|(id, _)| *id == p.node)
                                    .map(|(_, m)| *m)
                                    .unwrap_or((0.0, 0.0, 0.0, 0.0));
                                max_bot = max_bot.max(p.top + p.bottom + pb);
                            }
                        }
                        y = y.max(max_bot);
                    }
                    if matches!(clear, Clear::Right | Clear::Both) {
                        let mut max_bot = 0.0_f32;
                        for p in &placed {
                            if p.side == Float::Right {
                                let (_pl, _pr, _pt, pb) = margin_list
                                    .iter()
                                    .find(|(id, _)| *id == p.node)
                                    .map(|(_, m)| *m)
                                    .unwrap_or((0.0, 0.0, 0.0, 0.0));
                                max_bot = max_bot.max(p.top + p.bottom + pb);
                            }
                        }
                        y = y.max(max_bot);
                    }

                    // Prevent later floats from being placed above any previously
                    // placed float that itself had a `clear` for the same side.
                    // This ensures floats that were pushed down by a clear create
                    // a minimal baseline for subsequent floats on that side.
                    let mut min_after_cleared = 0.0_f32;
                    for p in &placed {
                        if p.side == side {
                            if let Some(c) = clear_list
                                .iter()
                                .find(|(id, _)| *id == p.node)
                                .map(|(_, c)| c)
                            {
                                if matches!(c, Clear::Left | Clear::Right | Clear::Both) {
                                    min_after_cleared = min_after_cleared.max(p.top);
                                }
                            }
                        }
                    }
                    y = y.max(min_after_cleared);

                    // Build finite set of candidate Y positions: current y plus
                    // tops and bottoms+margin of already placed floats. This
                    // guarantees the placement process checks a finite set and
                    // terminates.
                    use std::cmp::Ordering;
                    let mut candidates: Vec<f32> = Vec::new();
                    candidates.push(y);
                    for p in &placed {
                        let (_, _, _p_mt, p_mb) = margin_list
                            .iter()
                            .find(|(id, _)| *id == p.node)
                            .map(|(_, m)| *m)
                            .unwrap_or((0.0, 0.0, 0.0, 0.0));
                        candidates.push(p.top);
                        candidates.push(p.top + p.bottom + p_mb);
                    }
                    candidates.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
                    candidates.dedup_by(|a, b| (*a - *b).abs() < 1e-6);

                    // Precompute margins for this float
                    let (ml, mr, mt, mb) = margin_list
                        .iter()
                        .find(|(id, _)| *id == fr.node)
                        .map(|(_, m)| *m)
                        .unwrap_or((0.0, 0.0, 0.0, 0.0));
                    fr.margin = [ml, mr, mt, mb];

                    let mut placed_this = false;

                    for cand in candidates.into_iter().filter(|v| *v >= y) {
                        // compute occupied widths at candidate y
                        let mut left_occupied = 0.0_f32;
                        let mut right_occupied = 0.0_f32;
                        for p in &placed {
                            let (p_ml, p_mr, _p_mt, p_mb) = margin_list
                                .iter()
                                .find(|(id, _)| *id == p.node)
                                .map(|(_, m)| *m)
                                .unwrap_or((0.0, 0.0, 0.0, 0.0));
                            let p_top = p.top;
                            let p_bot = p.top + p.bottom + p_mb; // include bottom margin for overlap
                            if !(p_bot <= cand || p_top >= cand + height) {
                                if p.side == Float::Left {
                                    left_occupied += p.right + p_ml + p_mr;
                                } else if p.side == Float::Right {
                                    right_occupied += p.right + p_ml + p_mr;
                                }
                            }
                        }

                        // If nothing placed and this float (including margins)
                        // is wider than the container, force placement (allow overflow)
                        if placed.is_empty() && (ml + width + mr > container_w + 0.001) {
                            fr.left = ml;
                            fr.top = cand + mt;
                            placed.push(*fr);

                            placed_this = true;
                            break;
                        }

                        if side == Float::Left {
                            let x = left_occupied;
                            if x + ml + width + mr + right_occupied <= container_w + 0.001 {
                                fr.left = x + ml;
                                fr.top = cand + mt;
                                placed.push(*fr);

                                placed_this = true;
                                break;
                            }
                        } else if side == Float::Right {
                            let x = (container_w - right_occupied) - mr - width;
                            if x >= left_occupied - 0.001 {
                                fr.left = x;
                                fr.top = cand + mt;
                                placed.push(*fr);

                                placed_this = true;
                                break;
                            }
                        } else {
                            fr.left = left_occupied + ml;
                            fr.top = cand + mt;
                            placed.push(*fr);
                            placed_this = true;
                            break;
                        }
                    }

                    if !placed_this {
                        // No candidate fit: place below current floats (include bottom margins)
                        let mut max_bot = 0.0_f32;
                        for p in &placed {
                            let (_p_ml, _p_mr, _p_mt, p_mb) = margin_list
                                .iter()
                                .find(|(id, _)| *id == p.node)
                                .map(|(_, m)| *m)
                                .unwrap_or((0.0, 0.0, 0.0, 0.0));
                            max_bot = max_bot.max(p.top + p.bottom + p_mb);
                        }
                        y = max_bot;

                        // compute occupied widths at y and force placement according to side
                        let mut left_occupied = 0.0_f32;
                        let mut right_occupied = 0.0_f32;
                        for p in &placed {
                            let (p_ml, p_mr, _p_mt, p_mb) = margin_list
                                .iter()
                                .find(|(id, _)| *id == p.node)
                                .map(|(_, m)| *m)
                                .unwrap_or((0.0, 0.0, 0.0, 0.0));
                            let p_top = p.top;
                            let p_bot = p.top + p.bottom + p_mb;
                            if !(p_bot <= y || p_top >= y + height) {
                                if p.side == Float::Left {
                                    left_occupied += p.right + p_ml + p_mr;
                                } else if p.side == Float::Right {
                                    right_occupied += p.right + p_ml + p_mr;
                                }
                            }
                        }

                        if side == Float::Left {
                            fr.left = left_occupied + ml;
                            fr.top = y + mt;
                            placed.push(*fr);
                        } else if side == Float::Right {
                            let x = (container_w - right_occupied) - mr - width;
                            fr.left = x;
                            fr.top = y + mt;
                            placed.push(*fr);
                        } else {
                            fr.left = left_occupied + ml;
                            fr.top = y + mt;
                            placed.push(*fr);
                        }
                    }
                }
            }
        }
    }

    fn snapshot_float_context(&self) -> Vec<(Id, Vec<FloatRect>)> {
        self.inner()
            .float_context
            .iter()
            .filter(|(_, rects)| !rects.is_empty())
            .map(|(id, rects)| (id, rects.clone()))
            .collect()
    }

    /// Text beside a float is measured around it, so when a container's floats
    /// move or resize its other children's cached measures are stale.
    fn dirty_float_siblings(&mut self, previous: &[(Id, Vec<FloatRect>)]) {
        let mut changed: Vec<Id> = Vec::new();
        {
            let inner = self.inner();
            for (id, rects) in inner.float_context.iter() {
                if rects.is_empty() {
                    continue;
                }
                let before = previous.iter().find(|(p, _)| *p == id).map(|(_, r)| r);
                if before != Some(rects) {
                    changed.push(id);
                }
            }
            for (id, _) in previous {
                let now_empty = inner.float_context.get(*id).is_none_or(|r| r.is_empty());
                if now_empty && !changed.contains(id) {
                    changed.push(*id);
                }
            }
        }
        if changed.is_empty() {
            return;
        }
        let mut tree = self.0.write();
        for container in changed {
            let Some(children) = tree.children.get(container).cloned() else {
                continue;
            };
            for child in children {
                let floats = tree
                    .nodes
                    .get(child)
                    .is_some_and(|n| n.style().get_float() != Float::None);
                if !floats && tree.nodes.contains_key(child) {
                    Self::mark_dirty_inner(&mut tree, child);
                }
            }
        }
    }

    /// Puts back where the last pass placed the floats whose estimates are the same as then.
    fn restore_placed_floats(&mut self, previous: &[(Id, Vec<FloatRect>)]) {
        let estimates = self.snapshot_float_context();
        let mut tree = self.inner_mut();
        let before = std::mem::replace(&mut tree.float_estimates, estimates);
        for (container, rects) in previous {
            let find =
                |list: &[(Id, Vec<FloatRect>)]| list.iter().position(|(id, _)| id == container);
            let same = match (find(&before), find(&tree.float_estimates)) {
                (Some(old), Some(new)) => before[old].1 == tree.float_estimates[new].1,
                _ => false,
            };
            if same {
                tree.float_context.insert(*container, rects.clone());
            }
        }
    }

    /// The texts laid out under `root` that can have a float beside them, each with its floats,
    /// in id order.
    fn texts_beside_floats(&self, root: Id) -> Vec<(Id, Vec<f32>)> {
        let tree = self.inner();
        let mut texts = Vec::new();
        for (container, rects) in tree.float_context.iter() {
            if !rects.is_empty() && tree.is_within(container, root) {
                tree.collect_texts_beside_floats(container, &mut texts);
            }
        }
        texts.sort_unstable();
        texts.dedup();
        texts
            .into_iter()
            .map(|text| (text, tree.floats_beside(text)))
            .collect()
    }

    /// Moves the float rectangles to where the pass placed the floats. True when a text was
    /// measured beside others, and has to be measured again.
    fn settle_floats(&mut self, root: Id, before: &[(Id, Vec<f32>)]) -> bool {
        {
            let tree = &mut *self.inner_mut();
            for (container, rects) in tree.float_context.iter_mut() {
                let Some(parent) = tree.nodes.get(container) else {
                    continue;
                };
                if rects.is_empty() || parent.cached_writing_mode != crate::style::WritingMode::HorizontalTb {
                    continue;
                }
                let origin = content_origin(&parent.unrounded_layout);
                for rect in rects.iter_mut() {
                    let Some(float) = tree.nodes.get(rect.node) else {
                        continue;
                    };
                    let layout = &float.unrounded_layout;
                    let margin = layout.margin;
                    rect.left = layout.location.x - origin.0;
                    rect.top = layout.location.y - origin.1;
                    rect.right = layout.size.width;
                    rect.bottom = layout.size.height;
                    rect.margin = [margin.left, margin.right, margin.top, margin.bottom];
                }
            }
        }
        let after = self.texts_beside_floats(root);
        let mut moved = false;
        for (text, floats) in &after {
            let old = before
                .binary_search_by_key(text, |(id, _)| *id)
                .map_or(&[][..], |at| &before[at].1);
            let same = old.len() == floats.len()
                && old.iter().zip(floats).all(|(a, b)| (a - b).abs() < 0.05);
            if !same {
                Self::mark_dirty_inner(&mut self.0.write(), *text);
                moved = true;
            }
        }
        moved
    }

    /// Return cloned float rectangles for a container, if any.
    pub(crate) fn get_float_rects(&self, container_id: Id) -> Option<Vec<FloatRect>> {
        let inner = self.inner();
        inner.float_context.get(container_id).cloned()
    }

    /// Return float rects as `taffy::Rect<f32>` for easier consumption by
    /// inline layout code.
    pub fn get_float_rects_simple(&self, container_id: Id) -> Option<Vec<taffy::Rect<f32>>> {
        let inner = self.inner();
        if let Some(vec) = inner.float_context.get(container_id) {
            let mut result = Vec::with_capacity(vec.len());
            for fr in vec.iter() {
                result.push(Rect {
                    left: fr.left,
                    top: fr.top,
                    right: fr.right,
                    bottom: fr.bottom,
                });
            }
            return Some(result);
        }

        None
    }

    pub fn children_id(&self, node_id: Id) -> MappedRwLockReadGuard<'_, RawRwLock, Vec<Id>> {
        RwLockReadGuard::map(self.0.read(), |v| v.children.get(node_id).unwrap())
    }

    /// Sizes a box with size containment as if it were empty, where its content would set its size.
    fn contain_size(&self, id: Id, contain: u8, inputs: &mut LayoutInput) {
        let inner = self.0.read();
        let Some(node) = inner.nodes.get(id) else {
            return;
        };
        let style = node.style();
        if LayoutFrame::from_writing_mode(node.cached_writing_mode).is_vertical() {
            return;
        }
        let basis = inputs.parent_size.width;
        let sum = |a: LengthPercentage, b: LengthPercentage| {
            a.resolve_or_zero(basis, resolve_calc) + b.resolve_or_zero(basis, resolve_calc)
        };
        let (padding, border) = (style.padding(), style.border());
        let edges = Size {
            width: sum(padding.left, padding.right) + sum(border.left, border.right),
            height: sum(padding.top, padding.bottom) + sum(border.top, border.bottom),
        };
        let extra = match style.box_sizing() {
            BoxSizing::ContentBox => edges,
            BoxSizing::BorderBox => Size::ZERO,
        };
        let (size, min, max) = (style.size(), style.min_size(), style.max_size());
        let empty = |edges: f32, extra: f32, min: LengthPercentageAuto, max: LengthPercentageAuto, basis: Option<f32>| {
            let limit = |v: LengthPercentageAuto| v.maybe_resolve(basis, resolve_calc).map(|v| v + extra);
            let at_most = limit(max).map_or(edges, |max| edges.min(max));
            limit(min).map_or(at_most, |min| at_most.max(min)).max(edges)
        };
        if contain & CONTAIN_INLINE_SIZE as u8 != 0
            && size.width.is_auto()
            && inputs.known_dimensions.width.is_none()
        {
            inputs.known_dimensions.width =
                Some(empty(edges.width, extra.width, min.width, max.width, basis));
        }
        if contain & CONTAIN_BLOCK_SIZE as u8 != 0
            && size.height.is_auto()
            && inputs.known_dimensions.height.is_none()
        {
            let basis = inputs.parent_size.height;
            inputs.known_dimensions.height =
                Some(empty(edges.height, extra.height, min.height, max.height, basis));
        }
    }

    /// Whether a box is a no-wrap flex row, or a block of nothing but such rows.
    fn scrolls_a_row(&self, id: Id) -> bool {
        let inner = self.0.read();
        let is_row = |id: Id| {
            inner.nodes.get(id).is_some_and(|node| {
                let style = node.style();
                style.get_display() == Display::Flex
                    && style.get_flex_wrap() == taffy::FlexWrap::NoWrap
                    && matches!(
                        style.get_flex_direction(),
                        taffy::FlexDirection::Row | taffy::FlexDirection::RowReverse
                    )
            })
        };
        if is_row(id) {
            return true;
        }
        let is_block = inner.nodes.get(id).is_some_and(|node| {
            matches!(
                node.style().get_display(),
                Display::Block | Display::FlowRoot
            )
        });
        if !is_block {
            return false;
        }
        let mut in_flow = inner
            .boxes(id)
            .into_iter()
            .flatten()
            .copied()
            .filter(|child| {
                inner.nodes.get(*child).is_some_and(|node| {
                    node.style().get_position() != taffy::Position::Absolute
                })
            })
            .peekable();
        in_flow.peek().is_some() && in_flow.all(is_row)
    }

    fn analyze_subtree(&mut self, id: Id) -> SubtreeAnalysis {
        let mut inner = self.inner_mut();
        if let Some(analysis) = inner.nodes.get(id).and_then(|node| node.subtree_analysis) {
            return analysis;
        }

        let mut has_children = false;
        let mut has_inline = false;
        let mut has_non_inline = false;

        if let Some(children) = inner.boxes(id) {
            has_children = !children.is_empty();

            for child_id in children {
                if let Some(child) = inner.nodes.get(*child_id) {
                    let style = child.style();
                    // An absolutely positioned box is out of flow and blockified
                    // (CSS Display 3 §2.7), so it is neither inline nor block
                    // content here: an absolute <span> or <button> must not send
                    // an otherwise block container down the inline path.
                    if style.get_position() == taffy::Position::Absolute {
                        continue;
                    }
                    let mode = style.display_mode();
                    let inline_or_box_inline =
                        matches!(mode, DisplayMode::Inline | DisplayMode::Box);
                    // Anonymous inline blocks and <br> breaks are inline content.
                    let is_inline =
                        style.force_inline() || inline_or_box_inline || child.is_line_container();

                    if is_inline {
                        has_inline = true;
                    } else {
                        has_non_inline = true;
                    }

                    // Early exit if both found
                    if has_inline && has_non_inline {
                        break;
                    }
                } else {
                    // missing child entry (stale parent/child reference); skip
                    continue;
                }
            }
        }

        // Only in-flow children count: a container whose children are all
        // absolutely positioned has no inline content and takes block layout.
        let analysis = SubtreeAnalysis {
            has_children,
            has_mixed_content: has_inline && has_non_inline,
            all_inline: has_inline && !has_non_inline,
            all_out_of_flow: has_children && !has_inline && !has_non_inline,
        };
        if let Some(node) = inner.nodes.get_mut(id) {
            node.subtree_analysis = Some(analysis);
        }
        analysis
    }

    pub fn compute_layout(
        &mut self,
        root: NodeId,
        available_space: Size<AvailableSpace>,
        use_rounding: bool,
    ) {
        // Drain any deferred node removals from NodeRef::Drop before acquiring
        // locks for the layout pass.  This prevents the deferred queue from
        // growing unboundedly and cleans up nodes that couldn't be removed
        // earlier because the tree lock was contended.
        drain_deferred_cleanup(&self.0, self.deferred_cleanup_queue(), &self.2);

        self.sync_details();
        // A detached subtree computed as its own root no longer inherits a mode.
        Self::sync_writing_mode(&mut self.inner_mut(), root.into());

        // Hold both locks for the whole pass so its many short-lived guards skip the atomics.
        let (tree_lock, data_lock) = (Arc::clone(&self.0), Arc::clone(&self.2));
        // SAFETY: `raw()` is only used to begin and end the pass; the guard is dropped last.
        let _pass_lock = unsafe { PassGuard::enter(tree_lock.raw(), data_lock.raw()) };

        // update tree rounding mode so other helpers (Tree::layout etc.) are consistent
        self.set_use_rounding(use_rounding);

        // reset any inline-run state before doing a full layout pass to avoid
        // stale pending entries / nesting interfering with cached layouts
        self.inner_mut().inline_run_pending.clear();
        self.set_inline_run_nesting(0);

        // Clear and collect floats for the upcoming layout pass. We record
        // floated children per container first; then measure them against the
        // root available space so inline layout can consult approximate sizes.
        self.inner_mut().update_box_children();
        let has_floats = self.inner().has_floats;
        let previous_floats = if has_floats {
            self.snapshot_float_context()
        } else {
            Vec::new()
        };
        self.clear_float_context();
        if has_floats {
            self.collect_floats(root.into());
        }
        self.measure_place_floats(root.into(), available_space);
        if has_floats {
            self.restore_placed_floats(&previous_floats);
            self.dirty_float_siblings(&previous_floats);
        }

        // Sanitize children lists to remove stale node ids, but only when a
        // node was actually removed since the last pass.
        {
            let inner_mut = &mut *self.inner_mut();
            if inner_mut.structure_dirty {
                // raw pointer lets us read `nodes` while mutating `children`
                // through a disjoint borrow
                let nodes_ptr: *const SlotMap<Id, Node> = &inner_mut.nodes;
                for children in inner_mut.children.values_mut() {
                    children.retain(|c| unsafe { (*nodes_ptr).contains_key(*c) });
                }
                inner_mut.structure_dirty = false;
            }
        }

        mark_ignores_offered_height(&mut self.inner_mut(), root.into());
        self.inner_mut().viewport_height = available_space.height.into_option();

        let stretch = self
            .stretch_root_width(root.into(), available_space.width)
            .map(|width| (root.into(), width));
        let outer_stretch = std::mem::replace(&mut self.inner_mut().root_stretch, stretch);
        let mut texts = if has_floats {
            self.texts_beside_floats(root.into())
        } else {
            Vec::new()
        };
        for _ in 0..MAX_FLOAT_PASSES {
            {
                let _pass = LayoutPassGuard::enter();
                let _frame = crate::writing_mode::FramePassGuard::enter();
                compute_root_layout(self, root, available_space);
            }
            if !has_floats || !self.settle_floats(root.into(), &texts) {
                break;
            }
            texts = self.texts_beside_floats(root.into());
            self.inner_mut().inline_run_pending.clear();
            self.set_inline_run_nesting(0);
        }
        self.inner_mut().root_stretch = outer_stretch;

        // Post-process scroll containers to clamp their sizes to parent's available space.
        // This is done after layout because block layout measures children with intrinsic sizing
        // (MinContent) which doesn't pass the parent's actual available dimensions.
        if self.inner().has_scroll_containers {
            self.fix_scroll_container_sizes(root, available_space.width, available_space.height);
        }

        if use_rounding {
            round_layout(self, root);
        }
        self.place_contents(root.into());
    }

    /// A `display: contents` node covers its container's box, so its children's locations
    /// hold inside its native view too.
    fn place_contents(&mut self, root: Id) {
        let mut tree = self.0.write();
        let tree = &mut *tree;
        if tree.box_children.is_empty() {
            return;
        }
        tree.box_children.clear();
        let contents: Vec<Id> = tree.reordered.keys().filter(|id| *id != root).collect();
        for id in contents {
            if !tree.is_contents(id) {
                continue;
            }
            let Some(container) = tree.box_parent(id) else {
                continue;
            };
            let cover = |layout: Layout| {
                let mut covering = Layout::new();
                covering.size = Size {
                    width: layout.size.width.max(layout.scrollable_overflow_rect.right()),
                    height: layout.size.height.max(layout.scrollable_overflow_rect.bottom()),
                };
                covering
            };
            let unrounded = cover(tree.nodes[container].unrounded_layout);
            let rounded = cover(tree.nodes[container].final_layout);
            let node = &mut tree.nodes[id];
            node.unrounded_layout = unrounded;
            node.final_layout = rounded;
        }
    }

    /// Lays `node` out, when it's a layout root, as a block-level box in a block container
    /// as wide as the offered width: an auto width fills it less the margins. Inline-level boxes
    /// stay as wide as their content.
    pub fn set_stretch_root(&mut self, node: Id, value: bool) {
        let changed = {
            let mut inner = self.inner_mut();
            if value {
                inner.stretch_roots.insert(node, ()).is_none()
            } else {
                inner.stretch_roots.remove(node).is_some()
            }
        };
        if changed {
            self.mark_dirty(node);
        }
    }

    /// The `size.width` a stretched root fills `available` with, or None to lay it out as is.
    fn stretch_root_width(&self, root: Id, available: AvailableSpace) -> Option<f32> {
        let inner = self.inner();
        if !inner.stretch_roots.contains_key(root) {
            return None;
        }
        let AvailableSpace::Definite(width) = available else {
            return None;
        };
        let style = inner.nodes.get(root)?.style();
        if !style.get_size().width.is_auto()
            || style.get_display() == Display::None
            || matches!(
                style.display_mode(),
                crate::style::DisplayMode::Inline | crate::style::DisplayMode::Box
            )
        {
            return None;
        }
        let basis = Some(width);
        let margin = style
            .get_margin_em(inner.margin_em_basis(root))
            .resolve_or_zero(basis, resolve_calc);
        let mut fill = width - margin.left - margin.right;
        if style.get_box_sizing() == taffy::BoxSizing::ContentBox {
            let padding = style.get_padding().resolve_or_zero(basis, resolve_calc);
            let border = style.get_border().resolve_or_zero(basis, resolve_calc);
            fill -= padding.left + padding.right + border.left + border.right;
        }
        Some(fill.max(0.0))
    }

    pub fn layout(&self, node: Id) -> MappedRwLockReadGuard<'_, RawRwLock, Layout> {
        if self.use_rounding() {
            return RwLockReadGuard::map(self.0.read(), |v| &v.nodes[node].final_layout);
        }
        RwLockReadGuard::map(self.0.read(), |v| &v.nodes[node].unrounded_layout)
    }

    pub fn layout_raw(&self, node: Id) -> Layout {
        if self.use_rounding() {
            return self.0.read().nodes[node].final_layout;
        }
        self.0.read().nodes[node].unrounded_layout
    }

    /// Post-process scroll containers to clamp their sizes to the parent's available content area.
    /// This is necessary because block layout measures children with intrinsic sizing (MinContent)
    /// which doesn't constrain scroll containers to their parent's available dimensions.
    fn fix_scroll_container_sizes(
        &mut self,
        node_id: NodeId,
        parent_available_width: AvailableSpace,
        parent_available_height: AvailableSpace,
    ) {
        let id: Id = node_id.into();

        // Get parent's computed layout and style info
        let (layout, padding, border, children, overflow) = {
            let inner = self.0.read();
            let node = inner.nodes.get(id);
            if node.is_none() {
                return;
            }
            let node = node.unwrap();
            let style = node.style();
            let children = inner.boxes(id).cloned().unwrap_or_default();
            (
                node.unrounded_layout,
                style.get_padding(),
                style.get_border(),
                children,
                style.get_overflow(),
            )
        };

        // Check if this node itself is a scroll container that needs clamping
        let is_scroll_container_y = matches!(
            overflow.y,
            crate::style::Overflow::Scroll | crate::style::Overflow::Auto
        );
        let is_scroll_container_x = matches!(
            overflow.x,
            crate::style::Overflow::Scroll | crate::style::Overflow::Auto
        );

        if is_scroll_container_y {
            if let AvailableSpace::Definite(constraint_h) = parent_available_height {
                let mut inner = self.0.write();
                if let Some(node) = inner.nodes.get_mut(id) {
                    if node.unrounded_layout.size.height > constraint_h {
                        if node.unrounded_layout.scrollable_overflow_rect.bottom()
                            < node.unrounded_layout.size.height
                        {
                            node.unrounded_layout.scrollable_overflow_rect = crate::overflow_with_bottom(
                                node.unrounded_layout.scrollable_overflow_rect,
                                node.unrounded_layout.size.height,
                            );
                        }
                        node.unrounded_layout.size.height = constraint_h;
                    }
                }
            }
        }

        if is_scroll_container_x {
            if let AvailableSpace::Definite(constraint_w) = parent_available_width {
                let mut inner = self.0.write();
                if let Some(node) = inner.nodes.get_mut(id) {
                    if node.unrounded_layout.size.width > constraint_w {
                        if node.unrounded_layout.scrollable_overflow_rect.right()
                            < node.unrounded_layout.size.width
                        {
                            node.unrounded_layout.scrollable_overflow_rect = crate::overflow_with_right(
                                node.unrounded_layout.scrollable_overflow_rect,
                                node.unrounded_layout.size.width,
                            );
                        }
                        node.unrounded_layout.size.width = constraint_w;
                    }
                }
            }
        }

        // Calculate available dimensions for children (our content box)
        let padding_top = padding
            .top
            .resolve_or_zero(Some(layout.size.width), resolve_calc);
        let padding_bottom = padding
            .bottom
            .resolve_or_zero(Some(layout.size.width), resolve_calc);
        let border_top = border
            .top
            .resolve_or_zero(Some(layout.size.width), resolve_calc);
        let border_bottom = border
            .bottom
            .resolve_or_zero(Some(layout.size.width), resolve_calc);
        let padding_left = padding
            .left
            .resolve_or_zero(Some(layout.size.width), resolve_calc);
        let padding_right = padding
            .right
            .resolve_or_zero(Some(layout.size.width), resolve_calc);
        let border_left = border
            .left
            .resolve_or_zero(Some(layout.size.width), resolve_calc);
        let border_right = border
            .right
            .resolve_or_zero(Some(layout.size.width), resolve_calc);
        let content_box_height =
            layout.size.height - padding_top - padding_bottom - border_top - border_bottom;
        let content_box_width =
            layout.size.width - padding_left - padding_right - border_left - border_right;

        // Recursively process children
        for child_id in children {
            let child_node_id = NodeId::from(child_id);
            let child_avail_w = if content_box_width > 0.0 {
                AvailableSpace::Definite(content_box_width)
            } else {
                AvailableSpace::MinContent
            };
            let child_avail_h = if content_box_height > 0.0 {
                AvailableSpace::Definite(content_box_height)
            } else {
                AvailableSpace::MinContent
            };
            self.fix_scroll_container_sizes(child_node_id, child_avail_w, child_avail_h);
        }
    }

    fn get_arena(&mut self) -> *mut StyleArena {
        &mut *self.inner_mut().style_arena
    }

    pub fn reset_arena_defaults(&mut self) {
        let preflight = crate::PREFLIGHT_ENABLED.load(std::sync::atomic::Ordering::Relaxed);
        if preflight {
            self.inner_mut().style_arena.apply_preflight();
        } else {
            self.inner_mut().style_arena.remove_preflight();
        }
    }

    pub fn create_node(&mut self) -> NodeRef {
        let mut node = Node::new(self.get_arena());
        node.inner_style_mut().device_scale = Some(Arc::clone(&*self.density()));
        let guard = node.guard.clone();
        let id = {
            let mut tree = self.inner_mut();
            let id = tree.nodes.insert(node);
            tree.parents.insert(id, None);
            tree.children.insert(id, Vec::new());
            id
        };
        self.2.write().insert(id, NodeData::default());

        NodeRef {
            id,
            guard,
            tree: Arc::clone(self.inner_ptr()),
            deferred_cleanup: Arc::clone(self.deferred_cleanup_queue()),
            node_data: Arc::clone(&self.2),
        }
    }

    pub fn create_anonymous_node(&mut self) -> NodeRef {
        let mut node = Node::new(self.get_arena());
        node.is_anonymous = true;
        node.inner_style_mut().device_scale = Some(Arc::clone(&*self.density()));
        let guard = node.guard.clone();
        let id = {
            let mut tree = self.inner_mut();
            let id = tree.nodes.insert(node);
            tree.parents.insert(id, None);
            tree.children.insert(id, Vec::new());
            id
        };
        self.2.write().insert(id, NodeData::default());
        NodeRef {
            id,
            guard,
            tree: Arc::clone(self.inner_ptr()),
            deferred_cleanup: Arc::clone(self.deferred_cleanup_queue()),
            node_data: Arc::clone(&self.2),
        }
    }

    pub fn create_text_node(&mut self) -> NodeRef {
        // we are defaulting our text element nodes to inline
        let mut node = Node::new_with_handle(self.get_arena(), StyleHandle::DEFAULT_INLINE);
        node.inner_style_mut().device_scale = Some(Arc::clone(&*self.density()));
        node.type_ = NodeType::Text;
        let guard = node.guard.clone();
        let id = {
            let mut tree = self.inner_mut();
            let id = tree.nodes.insert(node);
            tree.parents.insert(id, None);
            tree.children.insert(id, Vec::new());
            id
        };
        self.2.write().insert(id, NodeData::default());
        NodeRef {
            id,
            guard,
            tree: Arc::clone(self.inner_ptr()),
            deferred_cleanup: Arc::clone(self.deferred_cleanup_queue()),
            node_data: Arc::clone(&self.2),
        }
    }

    pub fn create_anonymous_text_node(&mut self) -> NodeRef {
        // should always be inline by default
        let mut node = Node::new_with_handle(self.get_arena(), StyleHandle::DEFAULT_INLINE);
        node.inner_style_mut().device_scale = Some(Arc::clone(&*self.density()));
        node.type_ = NodeType::Text;
        node.is_anonymous = true;
        let guard = node.guard.clone();
        let id = {
            let mut tree = self.inner_mut();
            let id = tree.nodes.insert(node);
            tree.parents.insert(id, None);
            tree.children.insert(id, Vec::new());
            id
        };
        self.2.write().insert(id, NodeData::default());
        NodeRef {
            id,
            guard,
            tree: Arc::clone(self.inner_ptr()),
            deferred_cleanup: Arc::clone(self.deferred_cleanup_queue()),
            node_data: Arc::clone(&self.2),
        }
    }

    pub fn create_image_node(&mut self) -> NodeRef {
        let mut node = Node::new_with_handle(self.get_arena(), StyleHandle::DEFAULT_IMG);
        node.type_ = NodeType::Image;
        node.inner_style_mut().device_scale = Some(Arc::clone(&*self.density()));
        let guard = node.guard.clone();
        let id = {
            let mut tree = self.inner_mut();
            let id = tree.nodes.insert(node);
            tree.parents.insert(id, None);
            tree.children.insert(id, Vec::new());
            id
        };
        self.2.write().insert(id, NodeData::default());
        NodeRef {
            id,
            guard,
            tree: Arc::clone(self.inner_ptr()),
            deferred_cleanup: Arc::clone(self.deferred_cleanup_queue()),
            node_data: Arc::clone(&self.2),
        }
    }

    pub fn create_button_node(&mut self) -> NodeRef {
        // CSS spec: button { display: inline-block; text-align: center; box-sizing: border-box }
        let mut node = Node::new_with_handle(self.get_arena(), StyleHandle::DEFAULT_BUTTON);
        node.type_ = NodeType::Button;
        node.inner_style_mut().device_scale = Some(Arc::clone(&*self.density()));
        let guard = node.guard.clone();
        let id = {
            let mut tree = self.inner_mut();
            let id = tree.nodes.insert(node);
            tree.parents.insert(id, None);
            tree.children.insert(id, Vec::new());
            id
        };
        self.2.write().insert(id, NodeData::default());
        NodeRef {
            id,
            guard,
            tree: Arc::clone(self.inner_ptr()),
            deferred_cleanup: Arc::clone(self.deferred_cleanup_queue()),
            node_data: Arc::clone(&self.2),
        }
    }

    pub fn create_line_break_node(&mut self) -> NodeRef {
        let mut node = Node::new(self.get_arena());
        node.type_ = NodeType::LineBreak;
        node.inner_style_mut().device_scale = Some(Arc::clone(&*self.density()));
        let guard = node.guard.clone();
        let id = {
            let mut tree = self.inner_mut();
            let id = tree.nodes.insert(node);
            tree.parents.insert(id, None);
            tree.children.insert(id, Vec::new());
            id
        };
        self.2.write().insert(id, NodeData::default());
        NodeRef {
            id,
            guard,
            tree: Arc::clone(self.inner_ptr()),
            deferred_cleanup: Arc::clone(self.deferred_cleanup_queue()),
            node_data: Arc::clone(&self.2),
        }
    }

    pub fn create_list_item_node(&mut self) -> NodeRef {
        let mut node = Node::new_with_handle(self.get_arena(), StyleHandle::DEFAULT_LIST_ITEM);
        node.inner_style_mut().device_scale = Some(Arc::clone(&*self.density()));
        let guard = node.guard.clone();
        let id = {
            let mut tree = self.inner_mut();
            let id = tree.nodes.insert(node);
            tree.parents.insert(id, None);
            tree.children.insert(id, Vec::new());
            id
        };
        self.2.write().insert(id, NodeData::default());
        NodeRef {
            id,
            guard,
            tree: Arc::clone(self.inner_ptr()),
            deferred_cleanup: Arc::clone(self.deferred_cleanup_queue()),
            node_data: Arc::clone(&self.2),
        }
    }

    fn set_parent_inner(tree: &mut TreeInner, child: Id, parent: Option<Id>) -> bool {
        let res = match tree.parents.insert(child, parent) {
            Some(old_parent) => old_parent != parent,
            None => true,
        };
        Self::sync_writing_mode(tree, child);
        res
    }

    /// Cache keys ignore the inherited writing mode, text-orientation and direction, so when
    /// `id`'s resolved values differ from the ones its caches were built for, clear
    /// them for it and every descendant inheriting them. O(1) unless one changed.
    pub(crate) fn sync_writing_mode(tree: &mut TreeInner, id: Id) {
        if !tree.has_writing_modes {
            return;
        }
        let Some(node) = tree.nodes.get(id) else {
            return;
        };
        let inherited = tree
            .parents
            .get(id)
            .copied()
            .flatten()
            .and_then(|parent| tree.nodes.get(parent))
            .map_or(Flow::default(), Flow::cached);
        let resolved = Flow::of(node, inherited);
        if Flow::cached(node) == resolved && node.style().inherited_direction == inherited.direction
        {
            return;
        }
        let mut side = block_measure_cache();
        let mut stack = vec![(id, inherited)];
        while let Some((current, inherited)) = stack.pop() {
            let node = &mut tree.nodes[current];
            let resolved = Flow::of(node, inherited);
            node.cached_writing_mode = resolved.mode;
            node.cached_text_orientation = resolved.text;
            node.cached_direction = resolved.direction;
            let style = node.inner_style_mut();
            style.writing_mode = resolved.mode;
            style.inherited_direction = inherited.direction;
            node.mark_dirty();
            side.remove(&block_key(tree.uid, current));
            if let Some(children) = tree.children.get(current) {
                for &child in children {
                    let Some(node) = tree.nodes.get(child) else {
                        continue;
                    };
                    if Flow::cached(node) != Flow::of(node, resolved)
                        || node.style().inherited_direction != resolved.direction
                    {
                        stack.push((child, resolved));
                    }
                }
            }
        }
    }

    pub fn detach(&mut self, child: Id) {
        let mut tree = self.0.write();
        Self::detach_inner(&mut tree, child);
    }

    fn detach_inner(tree: &mut TreeInner, child: Id) {
        if let Some(Some(parent)) = tree.parents.remove(child) {
            if let Some(children) = tree.children.get_mut(parent) {
                children.retain(|&id| id != child);
            }
            // Propagate the dirty flag up the ancestor chain (matching `append`).
            // Marking only the immediate parent leaves ancestors' (and the root's)
            // layout caches intact, so a subsequent compute from the root returns
            // a stale cached layout and never re-lays-out the mutated subtree.
            Tree::mark_dirty_inner(tree, parent);
        }
    }

    pub fn append(&mut self, parent: Id, child: Id) {
        // Perform detach + parent insert + push under one write lock to avoid
        // transient inconsistent state where children vectors may be mutated
        // between operations.
        let mut tree = self.0.write();
        Self::detach_inner(&mut tree, child);
        let same = Tree::set_parent_inner(&mut tree, child, Some(parent));
        if same {
            let children = tree.children.get_mut(parent).unwrap();
            children.push(child);
            Tree::mark_dirty_inner(&mut tree, parent);
        }
    }

    pub fn set_children(&mut self, parent: Id, children: &[Id]) {
        let mut guard = self.0.write();
        let tree = &mut *guard;
        let Some(current) = tree.children.get(parent) else {
            tree.children.insert(parent, children.to_vec());
            for &child in children {
                Self::detach_inner(tree, child);
                Self::set_parent_inner(tree, child, Some(parent));
            }
            Self::mark_dirty_inner(tree, parent);
            return;
        };
        if current.as_slice() == children {
            return;
        }

        // Detach every previous child; the ones listed again are re-attached below.
        for &child in current {
            tree.parents.remove(child);
        }
        for &child in children {
            if let Some(Some(old_parent)) = tree.parents.insert(child, Some(parent)) {
                if old_parent != parent {
                    if let Some(siblings) = tree.children.get_mut(old_parent) {
                        siblings.retain(|&id| id != child);
                    }
                    Self::mark_dirty_inner(tree, old_parent);
                }
            }
        }

        // Like remove_all, release dropped subtrees nothing else references.
        let collectable: Vec<Id> = tree.children[parent]
            .iter()
            .copied()
            .filter(|&child| crate::node::is_collectable_root(tree, child))
            .collect();

        let current = &mut tree.children[parent];
        current.clear();
        current.extend_from_slice(children);
        Self::mark_dirty_inner(tree, parent);
        if tree.has_writing_modes {
            for &child in children {
                Self::sync_writing_mode(tree, child);
            }
        }

        if !collectable.is_empty() {
            let mut data = self.2.write();
            for child in collectable {
                crate::node::remove_unreferenced_subtree(tree, &mut data, child);
            }
        }
    }

    pub fn append_children(&mut self, parent: Id, children: &[Id]) {
        for child in children.iter() {
            self.detach(*child);
            self.append(parent, *child);
        }
    }

    pub fn prepend(&mut self, parent: Id, child: Id) {
        let mut tree = self.0.write();
        Tree::detach_inner(&mut tree, child);
        let same = Tree::set_parent_inner(&mut tree, child, Some(parent));
        if same {
            let children = tree.children.get_mut(parent).unwrap();
            children.insert(0, child);
            Tree::mark_dirty_inner(&mut tree, parent);
        }
    }

    pub fn prepend_children(&mut self, parent: Id, children: &[Id]) {
        let mut tree = self.0.write();
        for child in children.iter() {
            Tree::detach_inner(&mut tree, *child);
            Tree::set_parent_inner(&mut tree, *child, Some(parent));
        }
        if let Some(nodes) = tree.children.get_mut(parent) {
            let mut joined = children.to_vec();
            joined.append(nodes);
            let _ = std::mem::replace(nodes, joined);
        }
        // Mark the parent dirty, matching `append`/`add_child_at_index`.
        Tree::mark_dirty_inner(&mut tree, parent);
    }

    pub fn child_count(&self, node: Id) -> usize {
        self.inner().children.get(node).map_or(0, Vec::len)
    }

    pub fn child_at(&self, node: Id, index: usize) -> Option<NodeRef> {
        let tree = self.0.read();
        let children = tree.children.get(node)?;
        let child_id = children.get(index)?;
        let child_node = tree.nodes.get(*child_id)?;
        Some(NodeRef {
            id: *child_id,
            guard: Arc::clone(&child_node.guard),
            tree: Arc::clone(self.inner_ptr()),
            deferred_cleanup: Arc::clone(self.deferred_cleanup_queue()),
            node_data: Arc::clone(&self.2),
        })
    }

    pub fn clear(&mut self) {
        let mut tree = self.inner_mut();
        tree.nodes.clear();
        tree.parents.clear();
        tree.children.clear();
        drop(tree);
        self.2.write().clear();
    }

    pub fn is_children_same(&self, node: Id, children: &[Id]) -> bool {
        let tree = self.0.read();
        let Some(ids) = tree.children.get(node) else {
            return false;
        };

        if ids.len() != children.len() {
            return false;
        }

        if ids.is_empty() {
            return true;
        }

        ids == children
    }

    pub fn dirty(&self, node: Id) -> bool {
        self.nodes()
            .get(node)
            .map(|node| node.cache.is_empty())
            .unwrap_or(false)
    }

    pub fn insert_after(&mut self, parent: Id, node: Id, reference: Id) {
        let mut tree = self.0.write();
        // Find the position of the reference node
        let Some(children) = tree.children.get(parent) else {
            return;
        };

        if let Some(node_pos) = children.iter().position(|&id| id == reference) {
            // If child is already in the correct position, do nothing
            if node_pos + 1 < children.len() && children[node_pos + 1] == reference {
                return;
            }

            // Detach child from its current parent
            Tree::detach_inner(&mut tree, node);

            // Re-get children after detach (it may have modified the vec)
            let children = tree.children.get_mut(parent).unwrap();

            // Find node position again (may have shifted if child was before it)
            let Some(node_pos) = children.iter().position(|&id| id == reference) else {
                return;
            };

            // Insert after the reference node
            children.insert(node_pos + 1, node);
            Tree::set_parent_inner(&mut tree, node, Some(parent));
        } else {
            // Detach child from its current parent
            Tree::detach_inner(&mut tree, node);

            // Re-get children after detach (it may have modified the vec)
            let children = tree.children.get_mut(parent).unwrap();
            children.push(node);
            Tree::set_parent_inner(&mut tree, node, Some(parent));
            Tree::mark_dirty_inner(&mut tree, parent);
            return;
        }
        Tree::mark_dirty_inner(&mut tree, parent);
    }

    pub fn insert_before(&mut self, parent: Id, node: Id, reference: Id) {
        let mut tree = self.0.write();
        // Find the position of the reference node
        let Some(children) = tree.children.get(parent) else {
            return;
        };

        let Some(node_pos) = children.iter().position(|&id| id == reference) else {
            return;
        };

        // If child is already in the correct position, do nothing
        if node_pos > 0 && children[node_pos - 1] == reference {
            return;
        }

        // Detach child from its current parent
        Tree::detach_inner(&mut tree, node);

        // Re-get children after detach (it may have modified the vec)
        let children = tree.children.get_mut(parent).unwrap();

        // Find node position again (may have shifted if child was before it)
        let node_pos = children.iter().position(|&id| id == reference).unwrap();

        // Insert before the reference node
        children.insert(node_pos, node);
        Tree::set_parent_inner(&mut tree, node, Some(parent));

        Tree::mark_dirty_inner(&mut tree, parent);
    }

    pub fn add_child_at_index(&mut self, node: Id, child: Id, index: usize) {
        let mut tree = self.0.write();
        if let Some(children) = tree.children.get(node) {
            if let Some(current_index) = children.iter().position(|&id| id == child) {
                if current_index == index {
                    return;
                }
            }
        }

        Tree::detach_inner(&mut tree, child);

        if let Some(children) = tree.children.get_mut(node) {
            if let Some(current_index) = children.iter().position(|&id| id == child) {
                children.remove(current_index);
                let insert_index = if current_index < index {
                    index - 1
                } else {
                    index
                };
                children.insert(insert_index.min(children.len()), child);
            } else {
                children.insert(index.min(children.len()), child);
            }

            Tree::set_parent_inner(&mut tree, child, Some(node));

            Tree::mark_dirty_inner(&mut tree, node);
        }
    }

    /// Sets a node's `<details>`/`<summary>` role and whether a details is open. The content is
    /// shown or hidden on the next layout pass.
    pub fn set_details(&mut self, node: Id, role: u8, open: bool) {
        let mut tree = self.0.write();
        let Some(n) = tree.nodes.get_mut(node) else {
            return;
        };
        if n.details_role == role && n.details_open == open {
            return;
        }
        n.details_role = role;
        n.details_open = open;
        if role == DETAILS_ROLE_DETAILS && !tree.details.iter().any(|(id, _)| *id == node) {
            tree.details.push((node, Vec::new()));
        }
        Self::mark_dirty_inner(&mut tree, node);
    }

    /// A closed details lays out only its first summary: every other child generates no box, as
    /// with `display: none`, without touching its style. What a details no longer hides (it
    /// opened, the child moved out, or it stopped being a details) is shown again.
    fn sync_details(&mut self) {
        let mut tree = self.0.write();
        if tree.details.is_empty() {
            return;
        }
        let entries = std::mem::take(&mut tree.details);
        let mut next = Vec::with_capacity(entries.len());
        let mut previous = Vec::new();
        for (id, hid) in entries {
            previous.extend(hid);
            let Some(n) = tree.nodes.get(id) else {
                continue;
            };
            if n.details_role != DETAILS_ROLE_DETAILS {
                continue;
            }
            let mut hide = Vec::new();
            if !n.details_open {
                if let Some(children) = tree.children.get(id) {
                    let summary = children.iter().copied().find(|c| {
                        tree.nodes
                            .get(*c)
                            .is_some_and(|n| n.details_role == DETAILS_ROLE_SUMMARY)
                    });
                    hide.extend(
                        children
                            .iter()
                            .copied()
                            .filter(|c| Some(*c) != summary && tree.nodes.contains_key(*c)),
                    );
                }
            }
            next.push((id, hide));
        }
        // Shown first, so a child that moved into another closed details stays hidden.
        for child in previous {
            if next.iter().any(|(_, hide)| hide.contains(&child)) {
                continue;
            }
            if tree
                .nodes
                .get_mut(child)
                .is_some_and(|n| n.set_hidden(false))
            {
                Self::mark_dirty_inner(&mut tree, child);
            }
        }
        for &child in next.iter().flat_map(|(_, hide)| hide) {
            if tree.nodes[child].set_hidden(true) {
                Self::mark_dirty_inner(&mut tree, child);
            }
        }
        tree.details = next;
    }

    pub fn mark_dirty(&mut self, node: Id) {
        let mut tree = self.0.write();
        // Buffer-backed style writes (the platform bindings) end here rather than
        // in `with_style_mut`, so refresh the sticky float/scroll hints too.
        if let Some(n) = tree.nodes.get(node) {
            let style = n.style();
            let floats = style.get_float() != Float::None;
            let writing_mode = style.get_writing_mode().is_some()
                || style.get_text_orientation().is_some()
                || style.get_text_combine_upright().is_some()
                || style.own_direction().is_some();
            let overflow = style.get_overflow();
            let scrolls = matches!(
                overflow.x,
                crate::style::Overflow::Scroll | crate::style::Overflow::Auto
            ) || matches!(
                overflow.y,
                crate::style::Overflow::Scroll | crate::style::Overflow::Auto
            );
            let reordered = style.reorders_boxes();
            let keyword_limited = style.has_keyword_limits();
            if floats {
                tree.has_floats = true;
            }
            if scrolls {
                tree.has_scroll_containers = true;
            }
            if writing_mode {
                tree.has_writing_modes = true;
            }
            if reordered {
                tree.reordered.insert(node, ());
            }
            if keyword_limited {
                tree.keyword_limited.insert(node, ());
            }
        }
        Self::mark_dirty_inner(&mut tree, node);
        Self::sync_writing_mode(&mut tree, node);
    }

    fn mark_dirty_inner(tree: &mut TreeInner, node: Id) {
        let mut current = Some(node);
        // Always climb at least one level before honoring AlreadyEmpty: a
        // leaf whose cache is never populated (e.g. text laid out via its
        // parent's inline context) reports AlreadyEmpty even when its
        // parent still holds a stale cache entry.
        let mut first_step = true;
        // Locked on first use and evicted while climbing; collecting ids first
        // cost a heap allocation per call.
        let mut side = None;
        while let Some(id) = current {
            match tree.nodes[id].mark_dirty() {
                ClearState::AlreadyEmpty if !first_step && !tree.is_laid_out_outside(id) => break,
                _ => {
                    side.get_or_insert_with(block_measure_cache)
                        .remove(&block_key(tree.uid, id));
                    current = tree.parents.get(id).copied().flatten();
                }
            }
            first_step = false;
        }
    }

    pub fn replace_child_at_index(&mut self, node: Id, child: Id, index: usize) -> Option<NodeRef> {
        let mut tree = self.0.write();
        let replaced = *tree.children.get(node)?.get(index)?;

        if replaced != child {
            Self::detach_inner(&mut tree, child);
            let children = tree.children.get_mut(node)?;
            // Detaching an earlier sibling shifts the original index. Locate
            // the target again so the intended child is still replaced.
            let index = children.iter().position(|&id| id == replaced)?;
            children[index] = child;
            tree.parents.remove(replaced);
            Self::set_parent_inner(&mut tree, child, Some(node));
            Self::mark_dirty_inner(&mut tree, node);
        }

        Some(NodeRef {
            id: replaced,
            guard: Arc::clone(&tree.nodes.get(replaced)?.guard),
            tree: Arc::clone(self.inner_ptr()),
            deferred_cleanup: Arc::clone(self.deferred_cleanup_queue()),
            node_data: Arc::clone(&self.2),
        })
    }

    pub fn remove_child_at_index(&mut self, node: Id, index: usize) -> Option<NodeRef> {
        let mut tree = self.0.write();
        let tree = &mut tree;
        if let Some(children) = tree.children.get_mut(node) {
            if index < children.len() {
                let removed = children.remove(index);
                Tree::detach_inner(tree, removed);
                return Some(NodeRef {
                    id: removed,
                    guard: Arc::clone(&tree.nodes.get_mut(removed)?.guard),
                    tree: Arc::clone(self.inner_ptr()),
                    deferred_cleanup: Arc::clone(self.deferred_cleanup_queue()),
                    node_data: Arc::clone(&self.2),
                });
            }
        }
        None
    }

    pub fn remove(&mut self, parent: Id, child: Id) -> Option<NodeRef> {
        let mut tree = self.0.write();
        let is_child = tree.children.get_mut(parent)?.contains(&child);
        if is_child {
            Tree::detach_inner(&mut tree, child);
            tree.nodes.get(child).map(|node| NodeRef {
                id: child,
                guard: Arc::clone(&node.guard),
                tree: Arc::clone(self.inner_ptr()),
                deferred_cleanup: Arc::clone(self.deferred_cleanup_queue()),
                node_data: Arc::clone(&self.2),
            })
        } else {
            None
        }
    }

    pub fn remove_all(&mut self, parent: Id) {
        let mut tree = self.0.write();
        let tree = &mut tree;
        let mut to_remove: Option<Vec<Id>> = None;
        if let Some(children) = tree.children.get_mut(parent) {
            if children.is_empty() {
                return;
            }

            to_remove = Some(children.clone());

            children.clear();
        }

        if let Some(children) = to_remove {
            for child in children.iter() {
                tree.parents.remove(*child);
            }

            Tree::mark_dirty_inner(tree, parent);

            let collectable: Vec<Id> = children
                .into_iter()
                .filter(|child| crate::node::is_collectable_root(tree, *child))
                .collect();
            if !collectable.is_empty() {
                let mut nd = self.2.write();
                for child in collectable {
                    crate::node::remove_unreferenced_subtree(tree, &mut nd, child);
                }
            }
        }
    }

    pub fn root(&self, node: Id) -> Option<NodeRef> {
        let mut current_id = Some(node);
        let mut last_id = current_id;

        while let Some(id) = current_id {
            last_id = Some(id);
            current_id = self.parents().get(id).copied().flatten();
        }

        last_id.and_then(|id| {
            self.nodes().get(id).map(|node_data| NodeRef {
                id,
                guard: node_data.guard.clone(),
                tree: Arc::clone(self.inner_ptr()),
                deferred_cleanup: Arc::clone(self.deferred_cleanup_queue()),
                node_data: Arc::clone(&self.2),
            })
        })
    }

    pub fn with_style<F>(&self, node: Id, func: F)
    where
        F: FnOnce(&Style),
    {
        if let Some(node) = self.nodes().get(node) {
            func(node.style());
        }
    }

    pub fn with_style_mut<F>(&mut self, node: Id, func: F)
    where
        F: FnOnce(&mut Style),
    {
        let mut scale: Option<Arc<AtomicU32>> = None;

        {
            // ......
            let tree = self.0.read();
            if let Some(node) = tree.nodes.get(node) {
                let style = node.style();
                if style.device_scale.is_none() {
                    scale = Some(Arc::clone(&tree.density))
                }
            }
        }

        let mut tree = self.0.write();
        let tree = &mut tree;
        let node_id = node;
        // Sticky has-floats/has-scroll-containers hints (see TreeInner) — only
        // ever set, never cleared, so a later removal can't cause a false
        // negative that skips a walk that's still needed. Computed from a
        // plain local here (rather than writing `tree.has_*` inline below)
        // because `style` already holds a mutable borrow through
        // `tree.nodes.get_mut(..)`, and this crate's `Tree` guard type derefs
        // to `TreeInner` rather than exposing plain struct fields, so the
        // borrow checker can't otherwise see `tree.nodes` and `tree.has_floats`
        // as disjoint through it.
        let mut sets_float = false;
        let mut sets_scroll_container = false;
        let mut sets_writing_mode = false;
        let mut reordered = false;
        let mut keyword_limited = false;
        let mut changed = true;
        if let Some(node) = tree.nodes.get_mut(node_id) {
            let style = node.style_mut();
            if let Some(scale) = scale {
                style.device_scale = Some(scale);
            }

            // snapshot before/after to detect a no-op write and skip
            // invalidating this node's (and every ancestor's) cache below
            let buffer_before: Box<[u8]> = style.data().into();
            let non_buffer_before = style.non_buffer_snapshot();

            func(style);

            changed = style.data() != &buffer_before[..]
                || style.non_buffer_snapshot() != non_buffer_before;

            sets_float = style.get_float() != Float::None;
            reordered = style.reorders_boxes();
            keyword_limited = style.has_keyword_limits();
            sets_writing_mode = style.get_writing_mode().is_some()
                || style.get_text_orientation().is_some()
                || style.get_text_combine_upright().is_some()
                || style.own_direction().is_some();
            let overflow = style.get_overflow();
            sets_scroll_container = matches!(
                overflow.x,
                crate::style::Overflow::Scroll | crate::style::Overflow::Auto
            ) || matches!(
                overflow.y,
                crate::style::Overflow::Scroll | crate::style::Overflow::Auto
            );
        }
        if sets_float {
            tree.has_floats = true;
        }
        if sets_scroll_container {
            tree.has_scroll_containers = true;
        }
        if sets_writing_mode {
            tree.has_writing_modes = true;
        }
        if reordered {
            tree.reordered.insert(node_id, ());
        }
        if keyword_limited {
            tree.keyword_limited.insert(node_id, ());
        }
        if changed {
            // A style change can affect this node's contribution to its
            // ancestors' layout (size, flex basis, etc.), so propagate the
            // dirty flag to the root — marking only this node leaves
            // ancestor/root caches stale.
            Tree::mark_dirty_inner(tree, node_id);
            Tree::sync_writing_mode(tree, node_id);
        }
    }
}

impl TraverseTree for Tree {}

pub struct ChildIter<'a> {
    guard: MappedRwLockReadGuard<'a, RawRwLock, Vec<Id>>,
    position: usize,
}

impl Iterator for ChildIter<'_> {
    type Item = NodeId;
    fn next(&mut self) -> Option<Self::Item> {
        if self.position < self.guard.len() {
            let item = self.guard[self.position];
            self.position += 1;
            Some(NodeId::from(item))
        } else {
            None
        }
    }
}

impl TraversePartialTree for Tree {
    type ChildIter<'a> = ChildIter<'a>;

    fn child_ids(&self, node_id: NodeId) -> Self::ChildIter<'_> {
        let guard = RwLockReadGuard::map(self.0.read(), |v| {
            return v.boxes(node_id.into()).unwrap();
        });
        ChildIter { guard, position: 0 }
    }

    fn child_count(&self, node_id: NodeId) -> usize {
        self.inner().boxes(node_id.into()).map_or(0, Vec::len)
    }

    fn get_child_id(&self, node_id: NodeId, index: usize) -> NodeId {
        let tree = self.0.read();
        let children = tree.boxes(node_id.into()).unwrap();
        let child: Id = children[index];
        <Id as Into<NodeId>>::into(child)
    }
}

impl LayoutPartialTree for Tree {
    type CoreContainerStyle<'a>
        = StyleGuard<'a>
    where
        Self: 'a;
    type CustomIdent = Atom;

    fn get_core_container_style(&self, node_id: NodeId) -> Self::CoreContainerStyle<'_> {
        self.style_guard(node_id)
    }

    fn resolve_calc_value(&self, val: taffy::CalcHandle, basis: f32) -> f32 {
        resolve_calc(val, basis)
    }

    fn set_unrounded_layout(&mut self, node_id: NodeId, layout: &Layout) {
        // If this node is part of an inline-run we placed, preserve the manual location
        // and only merge the other layout fields. Consume pending entries as they are applied.
        let id: Id = node_id.into();
        let mut tree = self.inner_mut();
        let mut layout = *layout;
        if let Some((above, height)) = tree.captions_of(id) {
            layout.location.y += above;
            layout.size.height = height;
        }
        if let Some(pos) = tree.inline_run_pending.iter().position(|&x| x == id) {
            let node = tree.node_from_id_mut(node_id);
            // preserve location, update size/metrics from the computed layout
            node.unrounded_layout.size = layout.size;
            node.unrounded_layout.scrollable_overflow_rect = layout.scrollable_overflow_rect;
            node.unrounded_layout.border = layout.border;
            node.unrounded_layout.padding = layout.padding;
            node.unrounded_layout.margin = layout.margin;
            // consume this pending entry
            tree.inline_run_pending.remove(pos);
            // if that was the last pending entry, we can clear the nesting guard
            if tree.inline_run_pending.is_empty() {
                tree.inline_run_nesting = tree.inline_run_nesting.saturating_sub(1);
            }
        } else {
            let node = tree.node_from_id_mut(node_id);
            node.unrounded_layout = layout;
            if crate::writing_mode::current_frame().is_vertical() {
                crate::writing_mode::record_placed(id);
            }
        }
    }

    fn compute_child_layout(&mut self, node_id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        let mut output = self.compute_block_child_layout(node_id, inputs, None);
        if inputs.run_mode == taffy::RunMode::PerformLayout && self.lines_up_on_baseline(node_id.into()) {
            let first =
                self.first_baseline(node_id.into(), output.size, inputs.parent_size.width);
            output.baselines.first = first.or(output.baselines.first);
        }
        output
    }
}

impl Tree {
    /// Whether `id` is a flex or grid item with `align-self: baseline`, its own or its container's.
    fn lines_up_on_baseline(&self, id: Id) -> bool {
        if crate::writing_mode::current_frame().is_vertical() {
            return false;
        }
        let inner = self.inner();
        let Some(parent) = inner.box_parent(id) else {
            return false;
        };
        let container = inner.nodes[parent].style();
        matches!(
            container.get_display(),
            Display::Flex | Display::Grid | Display::GridLanes
        ) && inner.nodes[id]
            .style()
            .get_align_self()
            .or(container.get_align_items())
            == Some(taffy::AlignItems::BASELINE)
    }

    /// Resolves the sizing keywords in the children's min and max sizes against `id`, which is
    /// about to lay them out: the layout algorithms only take lengths there.
    fn resolve_keyword_limits(&mut self, id: Id, inputs: &LayoutInput) {
        let children: Vec<Id> = {
            let inner = self.inner();
            inner
                .boxes(id)
                .into_iter()
                .flatten()
                .copied()
                .filter(|c| inner.keyword_limited.contains_key(*c))
                .collect()
        };
        if children.is_empty() {
            return;
        }
        let edges_of = |style: &crate::style::Style, basis: Option<f32>| {
            style.get_padding().resolve_or_zero(basis, resolve_calc)
                + style.get_border().resolve_or_zero(basis, resolve_calc)
        };
        let (width, height) = {
            let inner = self.inner();
            let style = inner.nodes[id].style();
            let edges = edges_of(style, inputs.parent_size.width);
            let outer = |known: Option<f32>, own: Dimension, basis: Option<f32>, edges: f32| {
                known.or_else(|| {
                    let own = own.maybe_resolve(basis, resolve_calc)?;
                    let content = style.get_box_sizing() == taffy::BoxSizing::ContentBox;
                    Some(if content { own + edges } else { own })
                })
            };
            let own = style.get_size();
            let (known, parent) = (inputs.known_dimensions, inputs.parent_size);
            let (across, along) = (edges.left + edges.right, edges.top + edges.bottom);
            let width = match outer(known.width, own.width, parent.width, across) {
                Some(width) => AvailableSpace::Definite(width),
                None => inputs.available_space.width,
            };
            let inset = |space: AvailableSpace, edges: f32| match space {
                AvailableSpace::Definite(length) => AvailableSpace::Definite((length - edges).max(0.0)),
                other => other,
            };
            let height = outer(known.height, own.height, parent.height, along);
            (inset(width, across), height.map(|h| (h - along).max(0.0)))
        };
        for child in children {
            self.resolve_child_limits(child, width, height);
        }
    }

    fn resolve_child_limits(&mut self, child: Id, width: AvailableSpace, height: Option<f32>) {
        let basis = width.into_option();
        let (values, margin, own_width, edges) = {
            let inner = self.inner();
            let style = inner.nodes[child].style();
            if style.get_display() == Display::None {
                return;
            }
            let margin = style
                .get_margin_em(inner.margin_em_basis(child))
                .resolve_or_zero(basis, resolve_calc);
            let edges = if style.get_box_sizing() == taffy::BoxSizing::ContentBox {
                style.get_padding().resolve_or_zero(basis, resolve_calc)
                    + style.get_border().resolve_or_zero(basis, resolve_calc)
            } else {
                Rect::ZERO
            };
            let own_width = style.get_size().width.maybe_resolve(basis, resolve_calc);
            (style.keyword_limit_values(), margin, own_width, edges)
        };
        let across = edges.left + edges.right;
        let measure = |tree: &mut Self, known: Option<f32>, available: AvailableSpace| {
            tree.compute_block_child_layout(
                child.into(),
                LayoutInput {
                    run_mode: taffy::RunMode::ComputeSize,
                    sizing_mode: SizingMode::ContentSize,
                    axis: taffy::RequestedAxis::Both,
                    known_dimensions: Size { width: known, height: None },
                    known_dimensions_are_definite: Size { width: true, height: true },
                    parent_size: Size { width: basis, height },
                    available_space: Size { width: available, height: AvailableSpace::MaxContent },
                    vertical_margins_are_collapsible: taffy::Line::FALSE,
                },
                None,
            )
            .size
        };
        let stretched = basis.map(|w| (w - margin.left - margin.right).max(0.0));
        let mut content: Option<(f32, f32)> = None;
        let mut limits = [None; 4];
        for slot in [0, 2] {
            let Some(value) = values[slot] else { continue };
            let raw = value.into_raw();
            if raw.tag() == CompactLength::STRETCH_TAG {
                limits[slot] = stretched.map(|w| (w - across).max(0.0));
                continue;
            }
            let (min, max) = *content.get_or_insert_with(|| {
                (
                    measure(self, None, AvailableSpace::MinContent).width,
                    measure(self, None, AvailableSpace::MaxContent).width,
                )
            });
            let fit = |limit: Option<f32>| match (limit, width) {
                (Some(limit), _) => max.min(min.max(limit)),
                (None, AvailableSpace::MinContent) => min,
                (None, _) => max,
            };
            let length = match raw.tag() {
                CompactLength::MIN_CONTENT_TAG => min,
                CompactLength::FIT_CONTENT_KEYWORD_TAG => fit(stretched),
                CompactLength::FIT_CONTENT_PX_TAG => fit(Some(raw.value() + across)),
                CompactLength::FIT_CONTENT_PERCENT_TAG => fit(basis.map(|b| b * raw.value() + across)),
                _ => max,
            };
            limits[slot] = Some((length - across).max(0.0));
        }
        let along = edges.top + edges.bottom;
        let mut content_height = None;
        for slot in [1, 3] {
            let Some(value) = values[slot] else { continue };
            limits[slot] = if value.into_raw().tag() == CompactLength::STRETCH_TAG {
                height.map(|h| (h - margin.top - margin.bottom - along).max(0.0))
            } else {
                // Along the block axis every content keyword is the content's height.
                let known = own_width.map(|w| w + across);
                let available = stretched.map_or(width, AvailableSpace::Definite);
                let height = *content_height.get_or_insert_with(|| measure(self, known, available).height);
                Some((height - along).max(0.0))
            };
        }
        let changed = {
            let mut inner = self.inner_mut();
            let style = inner.nodes[child].style_mut();
            std::mem::replace(&mut style.keyword_limits, limits) != limits
        };
        if changed {
            self.inner_mut().nodes[child].inline_measure_cache.clear();
            self.cache_clear(child.into());
        }
    }
}

fn mark_ignores_offered_height(tree: &mut TreeInner, root: Id) {
    let mut order = Vec::new();
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        if tree.nodes.get(id).is_some_and(|n| !n.cache.is_empty()) {
            continue;
        }
        order.push(id);
        if let Some(children) = tree.boxes(id) {
            stack.extend(children.iter().copied());
        }
    }
    for &id in order.iter().rev() {
        let Some(node) = tree.nodes.get(id) else {
            continue;
        };
        let style = node.style();
        let scrolls_y = matches!(
            style.get_overflow().y,
            crate::style::Overflow::Scroll | crate::style::Overflow::Auto
        );
        let wraps_column = style.get_display() == Display::Flex
            && matches!(
                style.get_flex_direction(),
                taffy::FlexDirection::Column | taffy::FlexDirection::ColumnReverse
            )
            && style.get_flex_wrap() != taffy::FlexWrap::NoWrap;
        let free = !scrolls_y
            && !wraps_column
            && !is_vertical_writing_mode(tree, id)
            && tree.boxes(id).map_or(true, |children| {
                children.iter().all(|c| {
                    tree.nodes
                        .get(*c)
                        .map_or(true, |n| n.ignores_offered_height)
                })
            });
        tree.nodes[id].ignores_offered_height = free;
    }
}

/// The inherited properties that change how a box's text and children flow.
#[derive(Clone, Copy, PartialEq)]
struct Flow {
    mode: crate::style::WritingMode,
    /// text-orientation in the low 2 bits, text-combine-upright above them.
    text: u8,
    direction: Direction,
}

impl Default for Flow {
    fn default() -> Self {
        Self {
            mode: crate::style::WritingMode::HorizontalTb,
            text: 0,
            direction: Direction::Ltr,
        }
    }
}

impl Flow {
    fn cached(node: &Node) -> Self {
        Self {
            mode: node.cached_writing_mode,
            text: node.cached_text_orientation,
            direction: node.cached_direction,
        }
    }

    fn of(node: &Node, inherited: Self) -> Self {
        let style = node.style();
        let orientation = style
            .get_text_orientation()
            .unwrap_or(inherited.text & 3);
        let combine = style
            .get_text_combine_upright()
            .unwrap_or(inherited.text >> 2);
        Self {
            mode: style.get_writing_mode().unwrap_or(inherited.mode),
            text: orientation | combine << 2,
            direction: style.own_direction().unwrap_or(inherited.direction),
        }
    }
}

/// Whether `id` lays its text out vertically: its own `writing-mode`, else the nearest
/// ancestor's (it inherits, and an anonymous text container never sets its own).
pub(crate) fn is_vertical_writing_mode(tree: &TreeInner, id: Id) -> bool {
    resolved_writing_mode(tree, id) != crate::style::WritingMode::HorizontalTb
}

/// `id`'s writing mode: its own, else the nearest ancestor's.
pub(crate) fn resolved_writing_mode(tree: &TreeInner, id: Id) -> crate::style::WritingMode {
    let mut current = Some(id);
    while let Some(n) = current {
        if let Some(mode) = tree
            .nodes
            .get(n)
            .and_then(|node| node.style().get_writing_mode())
        {
            return mode;
        }
        current = tree.parents.get(n).copied().flatten();
    }
    crate::style::WritingMode::HorizontalTb
}

/// `id`'s white-space (0 normal, 1 pre, ...): its own, else the nearest ancestor's.
pub(crate) fn resolved_white_space(tree: &TreeInner, id: Id) -> u8 {
    use crate::style::StyleKeys;
    let mut current = Some(id);
    while let Some(n) = current {
        if let Some(node) = tree.nodes.get(n) {
            let data = node.style().data();
            if data[StyleKeys::WHITE_SPACE_STATE as usize] != 0 {
                return data[StyleKeys::WHITE_SPACE as usize];
            }
        }
        current = tree.parents.get(n).copied().flatten();
    }
    0
}

/// `id`'s text-spacing-trim (0 normal, 1 space-all, ...): its own, else the nearest ancestor's.
pub(crate) fn resolved_text_spacing_trim(tree: &TreeInner, id: Id) -> u8 {
    use crate::style::StyleKeys;
    let mut current = Some(id);
    while let Some(n) = current {
        if let Some(node) = tree.nodes.get(n) {
            let data = node.style().data();
            if data[StyleKeys::TEXT_SPACING_TRIM_STATE as usize] != 0 {
                return data[StyleKeys::TEXT_SPACING_TRIM as usize];
            }
        }
        current = tree.parents.get(n).copied().flatten();
    }
    0
}

/// `id`'s text-combine-upright (0 none, 1 all, 2-4 digits): its own, else the nearest ancestor's.
pub(crate) fn resolved_text_combine_upright(tree: &TreeInner, id: Id) -> u8 {
    let mut current = Some(id);
    while let Some(n) = current {
        if let Some(value) = tree
            .nodes
            .get(n)
            .and_then(|node| node.style().get_text_combine_upright())
        {
            return value;
        }
        current = tree.parents.get(n).copied().flatten();
    }
    0
}

/// `id`'s text-orientation (0 mixed, 1 upright, 2 sideways): its own, else the nearest ancestor's.
pub(crate) fn resolved_text_orientation(tree: &TreeInner, id: Id) -> u8 {
    use crate::style::StyleKeys;
    let mut current = Some(id);
    while let Some(n) = current {
        if let Some(node) = tree.nodes.get(n) {
            let data = node.style().data();
            if data[StyleKeys::TEXT_ORIENTATION_STATE as usize] != 0 {
                return data[StyleKeys::TEXT_ORIENTATION as usize].min(2);
            }
        }
        current = tree.parents.get(n).copied().flatten();
    }
    0
}

pub(crate) fn resolved_direction(tree: &TreeInner, id: Id) -> taffy::style::Direction {
    let mut current = Some(id);
    while let Some(n) = current {
        if let Some(node) = tree.nodes.get(n) {
            let raw = node.style().data()[crate::style::StyleKeys::DIRECTION as usize] as i8;
            if let Some(direction) = crate::utils::direction_from_enum(raw) {
                return direction;
            }
        }
        current = tree.parents.get(n).copied().flatten();
    }
    taffy::style::Direction::Ltr
}

/// Vertical text with no definite line length (no known or definite available height) takes
/// its containing block's definite content height, else the viewport height, as CSS does for
/// orthogonal flows. Works on transposed sizes, where the line length is the width.
#[inline]
pub(crate) fn with_viewport_line_length(
    known: Size<Option<f32>>,
    mut available: Size<AvailableSpace>,
    containing_height: Option<f32>,
    viewport_height: Option<f32>,
) -> Size<AvailableSpace> {
    if known.width.is_none() && !matches!(available.width, AvailableSpace::Definite(_)) {
        if let Some(height) = containing_height.or(viewport_height) {
            available.width = AvailableSpace::Definite(height);
        }
    }
    available
}

/// The definite content height of `id`'s parent, from its own style. Intrinsic sizing passes
/// don't offer it, but it is the line length of vertical text the parent holds.
pub(crate) fn containing_block_height(tree: &TreeInner, id: Id) -> Option<f32> {
    let parent = tree.box_parent(id)?;
    let style = tree.nodes.get(parent)?.style();
    let height = style.get_size().height.maybe_resolve(None, resolve_calc)?;
    if style.get_box_sizing() == taffy::BoxSizing::ContentBox {
        return Some(height);
    }
    let edges = style.get_padding().resolve_or_zero(None, resolve_calc)
        + style.border().resolve_or_zero(None, resolve_calc);
    Some((height - edges.top - edges.bottom).max(0.0))
}

/// A vertical box's line length is its height. CSS only takes it from the containing block when
/// that block's height is definite (taffy's percentage basis); an available height offered by an
/// auto-height parent doesn't count, so drop it and let the viewport fallback apply.
#[inline]
pub(crate) fn orthogonal_flow_inputs(mut inputs: LayoutInput) -> LayoutInput {
    if inputs.known_dimensions.height.is_none() {
        match inputs.parent_size.height {
            None => inputs.available_space.height = AvailableSpace::MaxContent,
            // A block child is offered no height, but its containing block's is definite.
            Some(height)
                if !matches!(inputs.available_space.height, AvailableSpace::Definite(_)) =>
            {
                inputs.available_space.height = AvailableSpace::Definite(height);
            }
            _ => {}
        }
    }
    inputs
}

#[inline]
pub(crate) fn transpose<T>(size: Size<T>) -> Size<T> {
    Size {
        width: size.height,
        height: size.width,
    }
}

#[inline]
fn measure_cache_key(ignores_offered_height: bool, inputs: &LayoutInput) -> LayoutInput {
    let mut key = *inputs;
    if ignores_offered_height
        && inputs.run_mode == taffy::RunMode::ComputeSize
        && inputs.known_dimensions.height.is_none()
    {
        key.available_space.height = AvailableSpace::MaxContent;
    }
    key
}

impl CacheTree for Tree {
    #[inline]
    fn cache_get(&self, node_id: NodeId, inputs: &LayoutInput) -> Option<LayoutOutput> {
        let node = self.node_from_id(node_id);
        node.cache
            .get(&measure_cache_key(node.ignores_offered_height, inputs))
    }

    #[inline]
    fn cache_store(
        &mut self,
        node_id: NodeId,
        inputs: &taffy::LayoutInput,
        layout_output: taffy::LayoutOutput,
    ) {
        let mut node = self.node_from_id_mut(node_id);
        let key = measure_cache_key(node.ignores_offered_height, inputs);
        node.cache.store(&key, layout_output);
        node.set_node_state(false);
    }

    #[inline]
    fn cache_clear(&mut self, node_id: NodeId) {
        let uid = self.inner().uid;
        let mut node = self.node_from_id_mut(node_id);
        node.cache.clear();
        node.set_node_state(true);
        drop(node);
        block_measure_cache().remove(&block_key(uid, Id::from(node_id)));
    }
}

impl taffy::LayoutFlexboxContainer for Tree {
    type FlexboxContainerStyle<'a>
        = StyleGuard<'a>
    where
        Self: 'a;

    type FlexboxItemStyle<'a>
        = StyleGuard<'a>
    where
        Self: 'a;

    fn get_flexbox_container_style(&self, node_id: NodeId) -> Self::FlexboxContainerStyle<'_> {
        self.style_guard(node_id)
    }

    fn get_flexbox_child_style(&self, child_node_id: NodeId) -> Self::FlexboxItemStyle<'_> {
        self.style_guard(child_node_id)
    }
}

impl taffy::LayoutGridContainer for Tree {
    type GridContainerStyle<'a>
        = StyleGuard<'a>
    where
        Self: 'a;

    type GridItemStyle<'a>
        = StyleGuard<'a>
    where
        Self: 'a;

    fn get_grid_container_style(&self, node_id: NodeId) -> Self::GridContainerStyle<'_> {
        self.style_guard(node_id)
    }

    fn get_grid_child_style(&self, child_node_id: NodeId) -> Self::GridItemStyle<'_> {
        self.style_guard(child_node_id)
    }

    #[inline]
    fn subgrid_tracks(&self, node_id: NodeId, axis: AbsoluteAxis) -> Option<SubgridTracks<Atom>> {
        let id: Id = node_id.into();
        let tracks = self.3.subgrids.get(id)?[axis as usize].as_ref()?;
        self.inner()
            .is_subgrid(id, axis == AbsoluteAxis::Horizontal)
            .then(|| tracks.clone())
    }

    fn set_subgrid_tracks(
        &mut self,
        node_id: NodeId,
        axis: AbsoluteAxis,
        tracks: SubgridTracks<Atom>,
    ) {
        let id: Id = node_id.into();
        if let Some(entry) = self.3.subgrids.entry(id) {
            entry.or_default()[axis as usize] = Some(tracks);
        }
        let uid = self.inner().uid;
        self.node_from_id_mut(node_id).cache.clear();
        block_measure_cache().remove(&block_key(uid, id));
    }

    fn set_detailed_grid_info(
        &mut self,
        node_id: NodeId,
        detailed_grid_info: DetailedGridInfo<Self::CustomIdent>,
    ) {
        self.3.map.insert(
            node_id.into(),
            DetailedLayoutInfo::Grid(Box::new(detailed_grid_info)),
        );
    }
}

impl LayoutBlockContainer for Tree {
    type BlockContainerStyle<'a>
        = StyleGuard<'a>
    where
        Self: 'a;

    type BlockItemStyle<'a>
        = StyleGuard<'a>
    where
        Self: 'a;

    fn get_block_container_style(&self, node_id: NodeId) -> Self::BlockContainerStyle<'_> {
        self.style_guard(node_id)
    }

    fn get_block_child_style(&self, child_node_id: NodeId) -> Self::BlockItemStyle<'_> {
        self.style_guard(child_node_id)
    }

    fn compute_block_child_layout(
        &mut self,
        node_id: NodeId,
        inputs: LayoutInput,
        mut block_ctx: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        let frame = crate::writing_mode::current_frame();
        if frame.is_vertical() {
            // Asked by a vertical container's algorithm: the child itself lays out physically.
            let outer = crate::writing_mode::set_frame(LayoutFrame::Physical);
            let parallel = self.inner().nodes.get(node_id.into()).is_some_and(|node| {
                LayoutFrame::from_writing_mode(node.cached_writing_mode).is_vertical()
            });
            let outer_child =
                crate::writing_mode::set_parallel_child(parallel.then_some(node_id.into()));
            let mut physical = inputs.transpose();
            if !parallel {
                // A horizontal child is an orthogonal flow: its line length is its containing
                // block's width when the container can only offer it an intrinsic size.
                if physical.known_dimensions.width.is_none()
                    && !matches!(physical.available_space.width, AvailableSpace::Definite(_))
                {
                    if let Some(width) = physical.parent_size.width {
                        physical.available_space.width = AvailableSpace::Definite(width);
                    }
                }
                physical = fit_orthogonal_inline_size(
                    self,
                    node_id.into(),
                    physical,
                    false,
                    &mut |tree, inputs| tree.compute_block_child_layout(node_id, inputs, None),
                );
            }
            let output = self.compute_block_child_layout(node_id, physical, None);
            crate::writing_mode::set_parallel_child(outer_child);
            crate::writing_mode::set_frame(outer);
            return crate::writing_mode::output_to_frame(output, frame);
        }
        compute_cached_layout(self, node_id, inputs, |tree, node_id, inputs| {
            let id: Id = node_id.into();
            let frame = crate::writing_mode::container_frame(tree, id);
            let mut laid_out_in_frame = false;
            let (
                has_children,
                display_mode,
                display,
                size,
                is_text_container,
                overflow,
                contain,
                is_table,
            ) = {
                let inner = tree.0.read();
                let node = inner.nodes.get(id).unwrap();
                let style = node.style();

                let has_children = inner
                    .boxes(id)
                    .map(|children| !children.is_empty())
                    .unwrap_or(false);
                // The tracks of an empty grid still give it a size.
                let has_children = has_children
                    || (!node.has_measure && !node.is_text_container() && style.has_grid_tracks());

                (
                    has_children,
                    style.display_mode(),
                    style.get_display(),
                    style.size(),
                    node.is_text_container(),
                    style.get_overflow(),
                    style.size_containment(),
                    style.table_part() == crate::style::TABLE_PART_TABLE,
                )
            };

            if display == Display::None {
                return LayoutOutput::HIDDEN;
            }

            if has_children && !tree.inner().keyword_limited.is_empty() {
                tree.resolve_keyword_limits(id, &inputs);
            }

            let mut inputs = inputs;
            if contain != 0 {
                tree.contain_size(id, contain, &mut inputs);
            }

            // For scroll/auto overflow containers, we need the layout engine
            // to compute the *unconstrained* content size so that native
            // scroll views know the full scrollable area.  We therefore do NOT
            // inject `known_dimensions` before the compute.  Instead we
            // save the viewport constraint and apply it *after* the compute,
            // clamping `size` while preserving `scrollable_overflow_rect`.
            #[derive(Clone, Copy)]
            struct ScrollConstraint {
                limit: f32,
                /// True when the constraint came from `inputs.known_dimensions`
                /// (e.g. a flex-grown, stretched, or grid-allocated size) rather
                /// than available space. Definite constraints must be restored
                /// even when intrinsic content is smaller than `limit`.
                definite: bool,
            }

            let is_scroll_container_y = matches!(
                overflow.y,
                crate::style::Overflow::Scroll | crate::style::Overflow::Auto
            );
            let scroll_constraint_y: Option<ScrollConstraint> =
                if is_scroll_container_y && size.height.is_auto() {
                    // Resolve the viewport constraint but do NOT apply it yet.
                    if let Some(h) = inputs.known_dimensions.height {
                        // Already has a definite height from the caller — clear it
                        // so children lay out unconstrained to discover scrollable
                        // overflow, then restore it after layout.
                        inputs.known_dimensions.height = None;
                        Some(ScrollConstraint {
                            limit: h,
                            definite: true,
                        })
                    } else if let AvailableSpace::Definite(h) = inputs.available_space.height {
                        Some(ScrollConstraint {
                            limit: h,
                            definite: false,
                        })
                    } else if let Some(parent_h) = inputs.parent_size.height {
                        inputs.available_space.height = AvailableSpace::Definite(parent_h);
                        Some(ScrollConstraint {
                            limit: parent_h,
                            definite: false,
                        })
                    } else {
                        None
                    }
                } else {
                    None
                };

            let is_scroll_container_x = matches!(
                overflow.x,
                crate::style::Overflow::Scroll | crate::style::Overflow::Auto
            );
            let scroll_constraint_x: Option<ScrollConstraint> =
                if is_scroll_container_x && size.width.is_auto() {
                    // A row of items keeps its natural width. Other content is laid out in the
                    // box's own width, and only what doesn't fit scrolls.
                    let natural = has_children && tree.scrolls_a_row(id);
                    if let Some(w) = inputs.known_dimensions.width {
                        natural.then(|| {
                            inputs.known_dimensions.width = None;
                            inputs.available_space.width = AvailableSpace::MaxContent;
                            ScrollConstraint {
                                limit: w,
                                definite: true,
                            }
                        })
                    } else if let AvailableSpace::Definite(w) = inputs.available_space.width {
                        if natural {
                            inputs.available_space.width = AvailableSpace::MaxContent;
                        }
                        Some(ScrollConstraint {
                            limit: w,
                            definite: false,
                        })
                    } else if let Some(parent_w) = inputs.parent_size.width {
                        Some(ScrollConstraint {
                            limit: parent_w,
                            definite: false,
                        })
                    } else {
                        None
                    }
                } else {
                    None
                };

            let apply_scroll_constraints = |computed_layout: &mut LayoutOutput| {
                if let Some(c) = scroll_constraint_y {
                    if computed_layout.size.height > c.limit {
                        computed_layout.scrollable_overflow_rect = crate::overflow_with_bottom(
                            computed_layout.scrollable_overflow_rect,
                            computed_layout
                                .scrollable_overflow_rect
                                .bottom()
                                .max(computed_layout.size.height),
                        );
                        computed_layout.size.height = c.limit;
                    } else if c.definite {
                        computed_layout.size.height = c.limit;
                    }
                }
                if let Some(c) = scroll_constraint_x {
                    if computed_layout.size.width > c.limit {
                        computed_layout.scrollable_overflow_rect = crate::overflow_with_right(
                            computed_layout.scrollable_overflow_rect,
                            computed_layout
                                .scrollable_overflow_rect
                                .right()
                                .max(computed_layout.size.width),
                        );
                        computed_layout.size.width = c.limit;
                    } else if c.definite {
                        computed_layout.size.width = c.limit;
                    }
                }
            };

            let mut output = match display_mode {
                _ if is_table => tree.compute_table_layout(node_id, inputs),
                DisplayMode::None => match (display, has_children) {
                    (Display::None, _) => compute_hidden_layout(tree, node_id),
                    (Display::Block | Display::FlowRoot, true) => {
                        let analysis = tree.analyze_subtree(id);

                        // A text whose only boxes are out of flow still has its own lines.
                        let only_text = is_text_container && analysis.all_out_of_flow;
                        let mut computed_layout = if analysis.all_inline || only_text {
                            tree.compute_inline_layout(node_id, inputs, block_ctx)
                        } else if analysis.has_mixed_content {
                            let children =
                                tree.inner().boxes(id).cloned().unwrap_or_default();
                            tree.compute_mixed_layout(id, children.as_slice(), inputs, block_ctx)
                        } else {
                            in_frame(
                                tree,
                                node_id,
                                inputs,
                                frame,
                                &mut laid_out_in_frame,
                                |t, i, framed| {
                                    let ctx = if framed {
                                        None
                                    } else {
                                        block_ctx.as_deref_mut()
                                    };
                                    compute_block_layout(t, node_id, i, ctx)
                                },
                            )
                        };

                        // If the block layout produced zero or tiny height despite
                        // having children (e.g. inline/text children), try the mixed
                        // layout path as a fallback so inline flows are handled.
                        // A request for the width alone gets no height.
                        let width_only = inputs.run_mode == taffy::RunMode::ComputeSize
                            && inputs.axis == taffy::RequestedAxis::Horizontal;
                        if !width_only
                            && computed_layout.size.height <= 1e-6
                            && analysis.has_children
                            && !tree.holds_table(id)
                        {
                            let children = tree.inner().boxes(id).cloned().unwrap_or_default();
                            let mixed_out =
                                tree.compute_mixed_layout(id, children.as_slice(), inputs, None);
                            if mixed_out.size.height > 1e-6 {
                                computed_layout = mixed_out;
                            }
                        }

                        // For scroll containers, clamp visible size to the
                        // viewport while preserving full content extent (and
                        // restore definite caller-allocated sizes).
                        apply_scroll_constraints(&mut computed_layout);

                        if is_text_container {
                            if let Some(resolved_height) = size
                                .height
                                .maybe_resolve(inputs.parent_size.height, resolve_calc)
                            {
                                if computed_layout.size.height < resolved_height {
                                    computed_layout.size.height = resolved_height;
                                    // set in layout cache ?
                                }
                            }
                        }

                        computed_layout
                    }
                    (Display::Flex, true) => {
                        let mut computed_layout = in_frame(
                            tree,
                            node_id,
                            inputs,
                            frame,
                            &mut laid_out_in_frame,
                            |t, i, _| compute_flexbox_layout(t, node_id, i),
                        );
                        // Clamp scroll container visible size, preserve content extent
                        apply_scroll_constraints(&mut computed_layout);
                        computed_layout
                    }
                    (Display::Grid, true) => {
                        #[cfg(test)]
                        eprintln!("GRID_TRACE node={:?} known_w={:?} avail_w={:?} parent_w={:?} sizing={:?}",
                            node_id, inputs.known_dimensions.width, inputs.available_space.width,
                            inputs.parent_size.width, inputs.sizing_mode);
                        let mut computed_layout = in_frame(
                            tree,
                            node_id,
                            inputs,
                            frame,
                            &mut laid_out_in_frame,
                            |t, i, _| compute_grid_layout(t, node_id, i),
                        );
                        #[cfg(test)]
                        eprintln!(
                            "GRID_TRACE result size={:?} scrollable_overflow_rect={:?}",
                            computed_layout.size, computed_layout.scrollable_overflow_rect
                        );
                        // Clamp scroll container visible size, preserve content extent
                        apply_scroll_constraints(&mut computed_layout);
                        computed_layout
                    }
                    (Display::GridLanes, true) => {
                        let mut computed_layout = in_frame(
                            tree,
                            node_id,
                            inputs,
                            frame,
                            &mut laid_out_in_frame,
                            |t, i, _| compute_grid_lanes_layout(t, node_id, i),
                        );
                        apply_scroll_constraints(&mut computed_layout);
                        computed_layout
                    }
                    (_, false) => {
                        // Extract data under short locks, then drop before
                        // calling compute_leaf_layout (measure is FFI).
                        let (
                            has_measure,
                            style,
                            style_size,
                            measure,
                            is_text_container,
                            wrap_width_keys,
                            tree_uid,
                            vertical,
                            viewport_height,
                            containing_height,
                        ) = {
                            let inner = tree.inner();
                            let tree_uid = inner.uid;
                            let node = inner.nodes.get(id).unwrap();
                            let has_measure = node.has_measure;
                            let style = leaf_layout_style(node.style(), inner.margin_em_basis(id));
                            let style_size = node.style().get_size();
                            let is_text_container = node.is_text_container();
                            let wrap_width_keys = keys_by_wrap_width(&inner, id);
                            let vertical =
                                is_text_container && is_vertical_writing_mode(&inner, id);
                            let orthogonal = vertical && !crate::writing_mode::is_parallel_flow(id);
                            // A vertical container's own child already gets its line length.
                            let (viewport_height, containing_height) = if orthogonal {
                                (inner.viewport_height, containing_block_height(&inner, id))
                            } else {
                                (None, None)
                            };
                            let measure = tree.node_data().get(id).unwrap().copy_measure();
                            (
                                has_measure,
                                style,
                                style_size,
                                measure,
                                is_text_container,
                                wrap_width_keys,
                                tree_uid,
                                vertical,
                                viewport_height,
                                containing_height,
                            )
                        };

                        let inputs = if vertical && !crate::writing_mode::is_parallel_flow(id) {
                            orthogonal_flow_inputs(inputs)
                        } else {
                            inputs
                        };
                        let mut computed_layout = compute_leaf_layout(
                            inputs,
                            &style,
                            resolve_calc,
                            |known_dimensions, available_space| {
                                // ContentSize mode wants content size with style size ignored,
                                // so flex-basis/flex-shrink can size below it.
                                let use_style_fallback =
                                    inputs.sizing_mode == SizingMode::InherentSize;

                                // resolve explicit known dimensions (from parent) or style
                                // size, then apply min/max clamping so floats or other
                                // leaves cannot grow beyond constraints.
                                let mut resolved_width = known_dimensions.width.or_else(|| {
                                    use_style_fallback
                                        .then(|| {
                                            style_size
                                                .width
                                                .maybe_resolve(inputs.parent_size.width, resolve_calc)
                                        })
                                        .flatten()
                                });

                                let mut resolved_height = known_dimensions.height.or_else(|| {
                                    use_style_fallback
                                        .then(|| {
                                            style_size
                                                .height
                                                .maybe_resolve(inputs.parent_size.height, resolve_calc)
                                        })
                                        .flatten()
                                });

                                // get constraints from style
                                let style_min = style.min_size();
                                let style_max = style.max_size();
                                if use_style_fallback {
                                    if let Some(pw) = inputs.parent_size.width {
                                        if let Some(min_w) =
                                            style_min.width.maybe_resolve(pw, resolve_calc)
                                        {
                                            if let Some(w) = resolved_width {
                                                resolved_width = Some(w.max(min_w));
                                            }
                                        }
                                        if let Some(max_w) =
                                            style_max.width.maybe_resolve(pw, resolve_calc)
                                        {
                                            if let Some(w) = resolved_width {
                                                resolved_width = Some(w.min(max_w));
                                            }
                                        }
                                    }
                                    if let Some(ph) = inputs.parent_size.height {
                                        if let Some(min_h) =
                                            style_min.height.maybe_resolve(ph, resolve_calc)
                                        {
                                            if let Some(h) = resolved_height {
                                                resolved_height = Some(h.max(min_h));
                                            }
                                        }
                                        if let Some(max_h) =
                                            style_max.height.maybe_resolve(ph, resolve_calc)
                                        {
                                            if let Some(h) = resolved_height {
                                                resolved_height = Some(h.min(max_h));
                                            }
                                        }
                                    }
                                }

                                let final_known = Size {
                                    width: resolved_width,
                                    height: resolved_height,
                                };

                                let mut result = if !has_measure {
                                    Size {
                                        width: final_known.width.unwrap_or(0.0),
                                        height: final_known.height.unwrap_or(0.0),
                                    }
                                } else {
                                    let final_known = if is_text_container {
                                        known_content_box(final_known, available_space)
                                    } else {
                                        final_known
                                    };
                                    // Vertical text runs its lines along the height: measure in
                                    // the platform's horizontal frame, then turn the result back.
                                    let (final_known, available_space, known_dimensions) =
                                        if vertical {
                                            let known = transpose(final_known);
                                            let available = with_viewport_line_length(
                                                known,
                                                transpose(available_space),
                                                containing_height,
                                                viewport_height,
                                            );
                                            (known, available, transpose(known_dimensions))
                                        } else {
                                            (final_known, available_space, known_dimensions)
                                        };
                                    let canonical_avail =
                                        if is_text_container && known_dimensions.height.is_none() {
                                            Size {
                                                width: available_space.width,
                                                height: AvailableSpace::MaxContent,
                                            }
                                        } else {
                                            available_space
                                        };

                                    let offered_known = Size {
                                        width: final_known.width.map(quantize_key),
                                        height: final_known.height.map(quantize_key),
                                    };
                                    let offered_avail = Size {
                                        width: key_available(canonical_avail.width, quantize_key),
                                        height: key_available(canonical_avail.height, quantize_key),
                                    };
                                    let width_key: fn(f32) -> f32 = if wrap_width_keys {
                                        ceil_constraint
                                    } else {
                                        quantize_key
                                    };
                                    let wrap_width_known = Size {
                                        width: final_known.width.map(width_key),
                                        ..offered_known
                                    };
                                    let wrap_width_avail = Size {
                                        width: key_available(canonical_avail.width, width_key),
                                        ..offered_avail
                                    };

                                    let cache_key = block_key(tree_uid, id);
                                    let cached = block_measure_cache()
                                        .get(&cache_key)
                                        .and_then(|c| c.get(wrap_width_known, wrap_width_avail));
                                    let fit = if TEXT_FIT_FROM_MAX_CONTENT
                                        && is_text_container
                                        && cached.is_none()
                                    {
                                        block_measure_cache().get(&cache_key).and_then(|c| {
                                            c.text_fit_from_max_content(
                                                offered_known,
                                                offered_avail,
                                            )
                                        })
                                    } else {
                                        None
                                    };
                                    let measured = if let Some(cached) = cached.or(fit) {
                                        cached
                                    } else {
                                        // IMPORTANT: `measure` was obtained via `copy_measure()`
                                        // under a short lock. Do not call platform/native
                                        // measurement while holding tree write locks; callers
                                        // must snapshot data then invoke measure.
                                        let meas = measure.measure(final_known, available_space);
                                        block_measure_cache()
                                            .entry(cache_key)
                                            .or_insert_with(InlineMeasureCache::new)
                                            .store(wrap_width_known, wrap_width_avail, meas);
                                        meas
                                    };
                                    if vertical {
                                        transpose(measured)
                                    } else {
                                        measured
                                    }
                                };

                                // clamp measured results too (skipped in ContentSize mode —
                                // the caller applies its own clamp afterwards).
                                if use_style_fallback {
                                    if let Some(pw) = inputs.parent_size.width {
                                        if let Some(min_w) =
                                            style_min.width.maybe_resolve(pw, resolve_calc)
                                        {
                                            result.width = result.width.max(min_w);
                                        }
                                        if let Some(max_w) =
                                            style_max.width.maybe_resolve(pw, resolve_calc)
                                        {
                                            result.width = result.width.min(max_w);
                                        }
                                    }
                                    if let Some(ph) = inputs.parent_size.height {
                                        if let Some(min_h) =
                                            style_min.height.maybe_resolve(ph, resolve_calc)
                                        {
                                            result.height = result.height.max(min_h);
                                        }
                                        if let Some(max_h) =
                                            style_max.height.maybe_resolve(ph, resolve_calc)
                                        {
                                            result.height = result.height.min(max_h);
                                        }
                                    }
                                }
                                result
                            },
                        );
                        // Restore definite caller-allocated scroll container sizes
                        // when the scroll container has no children.
                        if let Some(c) = scroll_constraint_y {
                            if c.definite {
                                computed_layout.size.height = c.limit;
                            }
                        }
                        if let Some(c) = scroll_constraint_x {
                            if c.definite {
                                computed_layout.size.width = c.limit;
                            }
                        }
                        computed_layout
                    }
                },
                DisplayMode::Inline => {
                    if display == Display::None {
                        return compute_hidden_layout(tree, node_id);
                    }
                    let mut computed_layout =
                        tree.compute_inline_layout(node_id, inputs, block_ctx);
                    if is_scroll_container_y {
                        if let Some(constrained_h) = inputs.known_dimensions.height {
                            if computed_layout.size.height > constrained_h {
                                computed_layout.scrollable_overflow_rect = crate::overflow_with_bottom(
                                    computed_layout.scrollable_overflow_rect,
                                    computed_layout.scrollable_overflow_rect.bottom().max(computed_layout.size.height),
                                );
                                computed_layout.size.height = constrained_h;
                            }
                        }
                    }
                    apply_scroll_constraints(&mut computed_layout);
                    computed_layout
                }
                DisplayMode::Box => {
                    // Inline-level boxes (inline-block, inline-flex, inline-grid):
                    // outer behavior is inline (parent positions them in IFC),
                    // but inner layout uses the appropriate algorithm per display.
                    if display == Display::None {
                        return compute_hidden_layout(tree, node_id);
                    }

                    let mut computed_layout = if is_text_container
                        && !(has_children
                            && matches!(display, Display::Flex | Display::Grid | Display::GridLanes))
                    {
                        // Text containers still use inline measurement for native text sizing
                        tree.compute_inline_layout(node_id, inputs, block_ctx)
                    } else {
                        match (display, has_children) {
                            (Display::Flex, true) => in_frame(
                                tree,
                                node_id,
                                inputs,
                                frame,
                                &mut laid_out_in_frame,
                                |t, i, _| compute_flexbox_layout(t, node_id, i),
                            ),
                            (Display::Grid, true) => in_frame(
                                tree,
                                node_id,
                                inputs,
                                frame,
                                &mut laid_out_in_frame,
                                |t, i, _| compute_grid_layout(t, node_id, i),
                            ),
                            (Display::GridLanes, true) => in_frame(
                                tree,
                                node_id,
                                inputs,
                                frame,
                                &mut laid_out_in_frame,
                                |t, i, _| compute_grid_lanes_layout(t, node_id, i),
                            ),
                            (Display::Block | Display::FlowRoot, true) => {
                                let analysis = tree.analyze_subtree(id);
                                if analysis.all_inline {
                                    tree.compute_inline_layout(node_id, inputs, block_ctx)
                                } else if analysis.has_mixed_content {
                                    let children =
                                        tree.inner().boxes(id).cloned().unwrap_or_default();
                                    tree.compute_mixed_layout(
                                        id,
                                        children.as_slice(),
                                        inputs,
                                        block_ctx,
                                    )
                                } else {
                                    in_frame(
                                        tree,
                                        node_id,
                                        inputs,
                                        frame,
                                        &mut laid_out_in_frame,
                                        |t, i, framed| {
                                            let ctx = if framed {
                                                None
                                            } else {
                                                block_ctx.as_deref_mut()
                                            };
                                            compute_block_layout(t, node_id, i, ctx)
                                        },
                                    )
                                }
                            }
                            _ => {
                                // Leaf node or fallback — use inline layout with measure
                                tree.compute_inline_layout(node_id, inputs, block_ctx)
                            }
                        }
                    };

                    if is_scroll_container_y {
                        if let Some(constrained_h) = inputs.known_dimensions.height {
                            if computed_layout.size.height > constrained_h {
                                computed_layout.scrollable_overflow_rect = crate::overflow_with_bottom(
                                    computed_layout.scrollable_overflow_rect,
                                    computed_layout.scrollable_overflow_rect.bottom().max(computed_layout.size.height),
                                );
                                computed_layout.size.height = constrained_h;
                            }
                        }
                    }
                    apply_scroll_constraints(&mut computed_layout);
                    computed_layout
                }
                DisplayMode::ListItem => {
                    // Quick path: ask the node to measure the marker (if it
                    // provides a measure function), reserve that width plus a
                    // gap for the marker, then measure/layout children with
                    // the reduced available width. Finally add the reserved
                    // width back to the computed size so the li includes the
                    // marker.

                    // Extract measure data under short locks (measure is FFI).
                    let measure = {
                        let lock = tree.0.read();
                        let node = lock.nodes.get(id).unwrap();
                        if node.has_measure {
                            Some(tree.node_data().get(id).unwrap().copy_measure())
                        } else {
                            None
                        }
                    };

                    let marker_size = if let Some(m) = measure {
                        // Call the measure function; many native `Li`
                        // implementations return the marker size when
                        // measured.
                        m.measure(Size::NONE, inputs.available_space)
                    } else {
                        Size::ZERO
                    };

                    let marker_width = marker_size.width;
                    let marker_gap = 10.0_f32; // match native gap used in Li
                    let reserved = marker_width + marker_gap;

                    // Adjust available width for children by subtracting
                    // reserved marker space when definite.
                    let adjusted_width = inputs
                        .available_space
                        .width
                        .into_option()
                        .map(|w| (w - reserved).max(0.0));

                    let adjusted_available_width = adjusted_width
                        .map(AvailableSpace::Definite)
                        .unwrap_or(inputs.available_space.width);

                    // A known width already includes the marker, like the available one.
                    let adjusted_inputs = LayoutInput {
                        known_dimensions: Size {
                            width: inputs.known_dimensions.width.map(|w| (w - reserved).max(0.0)),
                            height: inputs.known_dimensions.height,
                        },
                        available_space: Size {
                            width: adjusted_available_width,
                            height: inputs.available_space.height,
                        },
                        parent_size: inputs.parent_size,
                        sizing_mode: inputs.sizing_mode,
                        ..inputs
                    };

                    let analysis = tree.analyze_subtree(id);
                    let mut computed_layout = if analysis.all_inline {
                        tree.compute_inline_layout(node_id, adjusted_inputs, block_ctx)
                    } else if analysis.has_mixed_content {
                        let children = tree.inner().boxes(id).cloned().unwrap_or_default();
                        tree.compute_mixed_layout(
                            id,
                            children.as_slice(),
                            adjusted_inputs,
                            block_ctx,
                        )
                    } else {
                        compute_block_layout(tree, node_id, adjusted_inputs, block_ctx)
                    };

                    // Add reserved marker space back into reported size
                    computed_layout.size.width += reserved;
                    computed_layout.scrollable_overflow_rect = crate::overflow_with_right(
                        computed_layout.scrollable_overflow_rect,
                        computed_layout.scrollable_overflow_rect.right() + reserved,
                    );

                    // Honor explicit size on text-containers like other blocks
                    if is_text_container {
                        if let Some(resolved_height) = size
                            .height
                            .maybe_resolve(inputs.parent_size.height, resolve_calc)
                        {
                            if computed_layout.size.height < resolved_height {
                                computed_layout.size.height = resolved_height;
                            }
                        }
                    }

                    computed_layout
                }
            };

            // Lay out the out-of-flow boxes for which this node is the containing block;
            // the rest keep bubbling up via `output.oof_candidates`.
            // (A vertical container ran this pass in its own frame.)
            if inputs.run_mode == taffy::RunMode::PerformLayout && !laid_out_in_frame {
                let rtl = tree.inner().has_writing_modes
                    && tree.inner().nodes[id].cached_direction == Direction::Rtl;
                let waiting = rtl.then(|| output.oof_candidates.clone());
                taffy::compute_oof_layout(tree, node_id, &mut output);
                if let Some(waiting) = waiting {
                    crate::writing_mode::reach_left_overflow(tree, id, &waiting, &mut output);
                }
            }

            output
        })
    }
}

/// Runs a taffy container algorithm, in the node's own frame when it is a vertical container.
#[inline]
fn in_frame(
    tree: &mut Tree,
    node_id: NodeId,
    inputs: LayoutInput,
    frame: LayoutFrame,
    laid_out_in_frame: &mut bool,
    mut algorithm: impl FnMut(&mut Tree, LayoutInput, bool) -> LayoutOutput,
) -> LayoutOutput {
    if !frame.is_vertical() {
        return algorithm(tree, inputs, false);
    }
    *laid_out_in_frame = true;
    let id: Id = node_id.into();
    let mut run = |tree: &mut Tree, inputs: LayoutInput| {
        crate::writing_mode::layout_in_frame(tree, node_id, inputs, frame, |t, i| {
            algorithm(t, i, true)
        })
    };
    if crate::writing_mode::is_parallel_flow(id) {
        return run(tree, inputs);
    }
    let inputs = vertical_container_inputs(&tree.inner(), id, inputs);
    let inputs = fit_orthogonal_inline_size(tree, id, inputs, true, &mut run);
    run(tree, inputs)
}

/// A vertical container's inline size is its height. With none known, CSS takes the containing
/// block's definite height (not an available height an auto-height parent offers), else the
/// viewport height, as for vertical text.
fn vertical_container_inputs(tree: &TreeInner, id: Id, mut inputs: LayoutInput) -> LayoutInput {
    if inputs.known_dimensions.height.is_none() {
        let line = inputs
            .parent_size
            .height
            .or_else(|| containing_block_height(tree, id))
            .or(tree.viewport_height);
        inputs.available_space.height =
            line.map_or(AvailableSpace::MaxContent, AvailableSpace::Definite);
    }
    inputs
}

/// A box whose writing mode is orthogonal to its container's, with an auto inline size, is
/// fit-content in its definite available inline space (CSS Writing Modes 7.3). `vertical` says
/// the box's inline axis is its height.
pub(crate) fn fit_orthogonal_inline_size(
    tree: &mut Tree,
    id: Id,
    mut inputs: LayoutInput,
    vertical: bool,
    measure: &mut impl FnMut(&mut Tree, LayoutInput) -> LayoutOutput,
) -> LayoutInput {
    let inline = |s: Size<f32>| if vertical { s.height } else { s.width };
    let (known, available) = if vertical {
        (
            inputs.known_dimensions.height,
            inputs.available_space.height,
        )
    } else {
        (inputs.known_dimensions.width, inputs.available_space.width)
    };
    let AvailableSpace::Definite(available) = available else {
        return inputs;
    };
    if known.is_some() {
        return inputs;
    }
    // The box's min and max inline size, as border-box lengths.
    let Some((min, max)) = tree.inner().nodes.get(id).and_then(|node| {
        let style = node.style();
        let pick = |s: Size<taffy::Dimension>| if vertical { s.height } else { s.width };
        if !pick(style.get_size()).is_auto() {
            return None;
        }
        let basis = if vertical {
            inputs.parent_size.height
        } else {
            inputs.parent_size.width
        };
        let edges = if style.get_box_sizing() == taffy::BoxSizing::ContentBox {
            let pb = style
                .get_padding()
                .resolve_or_zero(inputs.parent_size.width, resolve_calc)
                + style
                    .border()
                    .resolve_or_zero(inputs.parent_size.width, resolve_calc);
            if vertical {
                pb.top + pb.bottom
            } else {
                pb.left + pb.right
            }
        } else {
            0.0
        };
        let min = pick(style.get_min_size()).maybe_resolve(basis, resolve_calc);
        let max = pick(style.get_max_size()).maybe_resolve(basis, resolve_calc);
        Some((min.map(|v| v + edges), max.map(|v| v + edges)))
    }) else {
        return inputs;
    };
    let mut probe = |tree: &mut Tree, space: AvailableSpace| {
        let mut probe = LayoutInput {
            run_mode: taffy::RunMode::ComputeSize,
            ..inputs
        };
        if vertical {
            probe.available_space.height = space;
        } else {
            probe.available_space.width = space;
        }
        inline(measure(tree, probe).size)
    };
    let max_content = probe(tree, AvailableSpace::MaxContent);
    let mut size = if max_content <= available {
        max_content
    } else {
        probe(tree, AvailableSpace::MinContent).max(available)
    };
    if let Some(max) = max {
        size = size.min(max);
    }
    if let Some(min) = min {
        size = size.max(min);
    }
    if vertical {
        inputs.known_dimensions.height = Some(size);
    } else {
        inputs.known_dimensions.width = Some(size);
    }
    inputs
}

impl RoundTree for Tree {
    fn get_unrounded_layout(&self, node_id: NodeId) -> Layout {
        self.node_from_id(node_id).unrounded_layout
    }

    fn set_final_layout(&mut self, node_id: NodeId, layout: &Layout) {
        self.node_from_id_mut(node_id).final_layout = *layout;
    }

    fn is_out_of_flow(&self, node_id: NodeId) -> bool {
        let node = self.node_from_id(node_id);
        let style = node.style();
        style.get_position().is_out_of_flow() && style.get_display() != Display::None
    }

    fn hoisted_child_count(&self, node_id: NodeId) -> usize {
        self.inner()
            .hoisted_children
            .get(node_id.into())
            .map_or(0, Vec::len)
    }

    fn get_hoisted_child_id(&self, node_id: NodeId, index: usize) -> NodeId {
        let tree = self.0.read();
        NodeId::from(tree.hoisted_children.get(node_id.into()).unwrap()[index])
    }
}

impl taffy::LayoutContainingBlock for Tree {
    type OofItemStyle<'a>
        = StyleGuard<'a>
    where
        Self: 'a;

    fn get_oof_item_style(&self, node_id: NodeId) -> Self::OofItemStyle<'_> {
        self.style_guard(node_id)
    }

    fn clear_hoisted_children(&mut self, node_id: NodeId) {
        let mut tree = self.0.write();
        let Some(mut hoisted) = tree
            .hoisted_children
            .get_mut(node_id.into())
            .map(std::mem::take)
        else {
            return;
        };
        for child in hoisted.drain(..) {
            tree.containing_block.remove(child);
        }
        // Put the (now empty) buffer back so its capacity is reused next pass.
        if let Some(slot) = tree.hoisted_children.get_mut(node_id.into()) {
            *slot = hoisted;
        }
    }

    fn get_detailed_layout_info(&self, node_id: NodeId) -> &DetailedLayoutInfo<Self::CustomIdent> {
        self.3.map.get(node_id.into()).unwrap_or(&self.3.none)
    }

    fn add_hoisted_children(&mut self, node_id: NodeId, hoisted: &[NodeId]) {
        let cb: Id = node_id.into();
        let mut tree = self.0.write();
        for &child in hoisted {
            let child: Id = child.into();
            if tree.parents.get(child).copied().flatten() != Some(cb) {
                tree.containing_block.insert(child, cb);
            }
        }
        tree.hoisted_children
            .entry(cb)
            .unwrap()
            .or_default()
            .extend(hoisted.iter().copied().map(Id::from));
    }
}

impl TreeInner {
    /// `id`'s layout with its location in its tree parent. An absolute box is laid out in the frame
    /// of its containing block; a fixed one stays in that frame, as hosts lift it out to it.
    pub(crate) fn placed_layout(&self, id: Id, rounded: bool) -> Layout {
        let layout_of = |id: Id| {
            let node = &self.nodes[id];
            if rounded {
                node.final_layout
            } else {
                node.unrounded_layout
            }
        };
        let mut layout = layout_of(id);
        let Some(&block) = self.containing_block.get(id) else {
            return layout;
        };
        if self.nodes[id].style().get_position() == taffy::Position::Fixed {
            return layout;
        }
        let mut parent = self.parents.get(id).copied().flatten();
        while let Some(at) = parent.filter(|&at| at != block) {
            let location = layout_of(at).location;
            layout.location.x -= location.x;
            layout.location.y -= location.y;
            parent = self.parents.get(at).copied().flatten();
        }
        layout
    }
}

impl PrintTree for Tree {
    fn get_debug_label(&self, node_id: NodeId) -> &'static str {
        let node = self.node_from_id(node_id);

        if node.type_ == NodeType::Image {
            return "IMAGE";
        }

        let mode = node.style().display_mode();
        if node.is_anonymous {
            if node.style().force_inline() {
                return "ANONYMOUS-INLINE";
            }

            return match mode {
                DisplayMode::None => match node.style().get_display() {
                    Display::Block => "ANONYMOUS-BLOCK",
                    Display::FlowRoot => "ANONYMOUS-FLOW-ROOT",
                    Display::Flex => "ANONYMOUS-FLEX",
                    Display::Grid => "ANONYMOUS-GRID",
                    Display::GridLanes => "ANONYMOUS-GRID-LANES",
                    Display::None => "ANONYMOUS-NONE",
                },
                DisplayMode::Inline => {
                    if node.type_ == NodeType::Text {
                        return "ANONYMOUS-INLINE-TEXT";
                    }
                    return "ANONYMOUS-INLINE";
                }
                DisplayMode::Box => match node.style().get_display() {
                    Display::Block => "ANONYMOUS-INLINE-BLOCK",
                    Display::FlowRoot => "ANONYMOUS-INLINE-FLOW-ROOT",
                    Display::Flex => "ANONYMOUS-INLINE-FLEX",
                    Display::Grid => "ANONYMOUS-INLINE-GRID",
                    Display::GridLanes => "ANONYMOUS-INLINE-GRID-LANES",
                    Display::None => "NONE",
                },
                DisplayMode::ListItem => "ANONYMOUS-LIST-ITEM",
            };
        }

        if node.style().force_inline() {
            return "INLINE";
        }

        match mode {
            DisplayMode::None => match node.style().get_display() {
                Display::Block => "BLOCK",
                Display::FlowRoot => "FLOW-ROOT",
                Display::Flex => "FLEX",
                Display::Grid => "GRID",
                Display::GridLanes => "GRID-LANES",
                Display::None => "NONE",
            },
            DisplayMode::Inline => "INLINE",
            DisplayMode::Box => match node.style().get_display() {
                Display::Block => "INLINE-BLOCK",
                Display::FlowRoot => "INLINE-FLOW-ROOT",
                Display::Flex => "INLINE-FLEX",
                Display::Grid => "INLINE-GRID",
                Display::GridLanes => "INLINE-GRID-LANES",
                Display::None => "NONE",
            },
            DisplayMode::ListItem => "LIST-ITEM",
        }
    }

    #[inline(always)]
    fn get_final_layout(&self, node_id: NodeId) -> Layout {
        let inner = self.inner();
        let node = &inner.nodes[node_id.into()];
        if inner.use_rounding {
            node.final_layout
        } else {
            node.unrounded_layout
        }
    }
}

#[cfg(not(target_os = "android"))]
pub fn print_tree(tree: &impl PrintTree, root: NodeId) {
    println!("TREE");
    print_node(tree, root, false, String::new());

    /// Recursive function that prints each node in the tree
    fn print_node(tree: &impl PrintTree, node_id: NodeId, has_sibling: bool, lines_string: String) {
        let layout = &tree.get_final_layout(node_id);
        let display = tree.get_debug_label(node_id);
        let num_children = tree.child_count(node_id);

        let fork_string = if has_sibling {
            "├── "
        } else {
            "└── "
        };
        println!(
            "{lines}{fork} {display} [x: {x:<4} y: {y:<4} w: {width:<4} h: {height:<4} content_w: {content_width:<4} content_h: {content_height:<4} border: l:{bl} r:{br} t:{bt} b:{bb}, padding: l:{pl} r:{pr} t:{pt} b:{pb}] ({key:?})",
            lines = lines_string,
            fork = fork_string,
            display = display,
            x = layout.location.x,
            y = layout.location.y,
            width = layout.size.width,
            height = layout.size.height,
            content_width = layout.scrollable_overflow_rect.right(),
            content_height = layout.scrollable_overflow_rect.bottom(),
            bl = layout.border.left,
            br = layout.border.right,
            bt = layout.border.top,
            bb = layout.border.bottom,
            pl = layout.padding.left,
            pr = layout.padding.right,
            pt = layout.padding.top,
            pb = layout.padding.bottom,
            key = node_id,
        );
        let bar = if has_sibling { "│   " } else { "    " };
        let new_string = lines_string + bar;

        // Recurse into children
        for (index, child) in tree.child_ids(node_id).enumerate() {
            let has_sibling = index < num_children - 1;
            print_node(tree, child, has_sibling, new_string.clone());
        }
    }
}

#[cfg(test)]
mod print_tree_tests {
    use super::*;

    #[test]
    fn final_layout_respects_the_rounding_mode() {
        let mut tree = Tree::new();
        let node = tree.create_node();
        let node_id = NodeId::from(node.id());
        tree.node_from_id_mut(node_id).unrounded_layout.size.width = 1.0;
        tree.node_from_id_mut(node_id).final_layout.size.width = 2.0;

        assert_eq!(PrintTree::get_final_layout(&tree, node_id).size.width, 1.0);
        tree.set_use_rounding(true);
        assert_eq!(PrintTree::get_final_layout(&tree, node_id).size.width, 2.0);
    }

    #[test]
    fn subtree_analysis_cache_is_invalidated_by_child_changes() {
        let mut tree = Tree::new();
        let parent = tree.create_node();
        let child = tree.create_node();
        tree.with_style_mut(child.id(), |style| {
            style.set_display_mode(DisplayMode::Inline)
        });
        tree.append(parent.id(), child.id());

        assert!(tree.analyze_subtree(parent.id()).all_inline);
        assert!(tree.inner().nodes[parent.id()].subtree_analysis.is_some());

        tree.with_style_mut(child.id(), |style| {
            style.set_display_mode(DisplayMode::ListItem)
        });

        assert!(tree.inner().nodes[parent.id()].subtree_analysis.is_none());
        assert!(!tree.analyze_subtree(parent.id()).all_inline);
    }

    #[test]
    fn absolutely_positioned_children_are_not_inline_content() {
        let mut tree = Tree::new();
        let parent = tree.create_node();
        let block = tree.create_node();
        let abs_inline = tree.create_node();
        tree.with_style_mut(abs_inline.id(), |style| {
            style.set_display_mode(DisplayMode::Inline);
            style.set_position(taffy::Position::Absolute);
        });
        tree.append(parent.id(), block.id());
        tree.append(parent.id(), abs_inline.id());

        // A block child plus an absolute inline one is block content only.
        let analysis = tree.analyze_subtree(parent.id());
        assert!(analysis.has_children);
        assert!(!analysis.has_mixed_content);
        assert!(!analysis.all_inline);

        // Back in flow, the same child makes the content mixed.
        tree.with_style_mut(abs_inline.id(), |style| {
            style.set_position(taffy::Position::Relative)
        });
        assert!(tree.analyze_subtree(parent.id()).has_mixed_content);
    }

    #[test]
    fn a_container_of_only_absolute_children_has_no_inline_content() {
        let mut tree = Tree::new();
        let parent = tree.create_node();
        let abs_inline = tree.create_node();
        tree.with_style_mut(abs_inline.id(), |style| {
            style.set_display_mode(DisplayMode::Inline);
            style.set_position(taffy::Position::Absolute);
        });
        tree.append(parent.id(), abs_inline.id());

        let analysis = tree.analyze_subtree(parent.id());
        assert!(analysis.has_children);
        assert!(!analysis.has_mixed_content);
        assert!(!analysis.all_inline);
    }

    #[test]
    fn an_absolute_block_child_does_not_make_inline_content_mixed() {
        let mut tree = Tree::new();
        let parent = tree.create_node();
        let inline = tree.create_node();
        let abs_block = tree.create_node();
        tree.with_style_mut(inline.id(), |style| {
            style.set_display_mode(DisplayMode::Inline)
        });
        tree.with_style_mut(abs_block.id(), |style| {
            style.set_position(taffy::Position::Absolute)
        });
        tree.append(parent.id(), inline.id());
        tree.append(parent.id(), abs_block.id());

        let analysis = tree.analyze_subtree(parent.id());
        assert!(analysis.all_inline);
        assert!(!analysis.has_mixed_content);
    }
}

#[cfg(test)]
mod wrap_width_key_tests {
    use super::*;
    use crate::node::{BASELINE_QUERY, KNOWN_NONE, MAX_CONTENT_QUERY, MIN_CONTENT_QUERY};
    use crate::style::{
        StyleKeys, STYLE_STATE_SET, TEXT_INDENT_TYPE_LENGTH, TEXT_INDENT_TYPE_PERCENT,
    };

    fn kotlin_ceil_constraint(w: f32) -> f32 {
        (w - 1.0 / 128.0).ceil()
    }

    #[test]
    fn a_width_keys_on_the_whole_pixel_kotlin_wraps_at() {
        let edge: f32 = 100.0 + 1.0 / 128.0;
        let cases = [
            (99.5, 100.0),
            (99.99, 100.0),
            (100.0, 100.0),
            (100.001, 100.0),
            (edge, 100.0),
            (f32::from_bits(edge.to_bits() + 1), 101.0),
            (100.0 + 1.0 / 64.0, 101.0),
            (100.25, 101.0),
            (100.5, 101.0),
            (100.999, 101.0),
            (0.02, 1.0),
            (1079.63, 1080.0),
        ];
        for (width, key) in cases {
            assert_eq!(ceil_constraint(width), key, "{width}");
            assert_eq!(
                ceil_constraint(width),
                kotlin_ceil_constraint(width),
                "{width}"
            );
        }
    }

    #[test]
    fn a_width_kotlin_does_not_wrap_at_keeps_its_exact_key() {
        let exact = [
            0.0,
            -0.0,
            1.0 / 128.0,
            -0.5,
            MIN_CONTENT_QUERY,
            MAX_CONTENT_QUERY,
            KNOWN_NONE,
            BASELINE_QUERY,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ];
        for width in exact {
            assert_eq!(ceil_constraint(width).to_bits(), width.to_bits(), "{width}");
        }
        assert!(ceil_constraint(f32::NAN).is_nan());
    }

    #[test]
    fn intrinsic_sizes_keep_their_keys() {
        let key = |space| key_available(space, ceil_constraint);
        assert_eq!(key(AvailableSpace::MinContent), AvailableSpace::MinContent);
        assert_eq!(key(AvailableSpace::MaxContent), AvailableSpace::MaxContent);
        assert_eq!(
            key(AvailableSpace::Definite(200.25)),
            AvailableSpace::Definite(201.0)
        );
    }

    #[test]
    fn a_percentage_text_indent_resolves_from_the_nearest_set_style() {
        fn set_indent(tree: &mut Tree, id: Id, percent: bool) {
            tree.with_style_mut(id, |style| {
                let data = style.data_mut();
                data[StyleKeys::TEXT_INDENT_TYPE as usize] = if percent {
                    TEXT_INDENT_TYPE_PERCENT
                } else {
                    TEXT_INDENT_TYPE_LENGTH
                };
                data[StyleKeys::TEXT_INDENT_STATE as usize] = STYLE_STATE_SET;
            });
        }
        let mut tree = Tree::new();
        let root = tree.create_node();
        let div = tree.create_node();
        let text = tree.create_text_node();
        tree.append(root.id(), div.id());
        tree.append(div.id(), text.id());
        let percent = |tree: &Tree| indent_resolves_against_exact_width(&tree.inner(), text.id());

        assert!(!percent(&tree));
        set_indent(&mut tree, root.id(), true);
        assert!(percent(&tree), "inherited from the root");
        set_indent(&mut tree, div.id(), false);
        assert!(!percent(&tree), "the nearest set ancestor wins");
        set_indent(&mut tree, text.id(), true);
        assert!(percent(&tree), "its own wins");
    }
}

#[cfg(target_os = "android")]
pub fn print_tree(tree: &impl PrintTree, root: NodeId) {
    log::info!("TREE");
    print_node(tree, root, false, String::new());

    /// Recursive function that prints each node in the tree
    fn print_node(tree: &impl PrintTree, node_id: NodeId, has_sibling: bool, lines_string: String) {
        let layout = &tree.get_final_layout(node_id);
        let display = tree.get_debug_label(node_id);
        let num_children = tree.child_count(node_id);

        let fork_string = if has_sibling {
            "├── "
        } else {
            "└── "
        };

        log::info!(
            "{lines}{fork} {display} [x: {x:<4} y: {y:<4} w: {width:<4} h: {height:<4} content_w: {content_width:<4} content_h: {content_height:<4} border: l:{bl} r:{br} t:{bt} b:{bb}, padding: l:{pl} r:{pr} t:{pt} b:{pb}] ({key:?})",
            lines = lines_string,
            fork = fork_string,
            display = display,
            x = layout.location.x,
            y = layout.location.y,
            width = layout.size.width,
            height = layout.size.height,
            content_width = layout.scrollable_overflow_rect.right(),
            content_height = layout.scrollable_overflow_rect.bottom(),
            bl = layout.border.left,
            br = layout.border.right,
            bt = layout.border.top,
            bb = layout.border.bottom,
            pl = layout.padding.left,
            pr = layout.padding.right,
            pt = layout.padding.top,
            pb = layout.padding.bottom,
            key = node_id,
        );
        let bar = if has_sibling { "│   " } else { "    " };
        let new_string = lines_string + bar;

        // Recurse into children
        for (index, child) in tree.child_ids(node_id).enumerate() {
            let has_sibling = index < num_children - 1;
            print_node(tree, child, has_sibling, new_string.clone());
        }
    }
}

static BACKGROUND_VERSION: AtomicU32 = AtomicU32::new(1);

impl Tree {
    /// The new background buffer, or `None` when the value is invalid.
    pub fn set_background(
        &mut self,
        node: Id,
        prop: crate::css::background::BgProperty,
        css: &str,
    ) -> Option<Vec<u8>> {
        let mut tree = self.0.write();
        let style = tree.nodes.get_mut(node)?.style_mut();
        let bg = style.background_mut();
        let color = bg.set(prop, css).ok()?;
        let version = BACKGROUND_VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Some(crate::css::buffer::encode_background(bg, version, color))
    }

    pub fn background_buffer(&self, node: Id) -> Vec<u8> {
        let tree = self.0.read();
        let bg = tree.nodes.get(node).and_then(|n| n.style().background().cloned()).unwrap_or_default();
        crate::css::buffer::encode_background(&bg, 0, None)
    }

    pub fn background_css(&self, node: Id, prop: crate::css::background::BgProperty) -> String {
        use crate::style::utils::{get_style_data_i32, get_style_data_u8};
        use crate::style::StyleKeys;
        let tree = self.0.read();
        let Some(n) = tree.nodes.get(node) else { return String::new() };
        let style = n.style();
        let data = style.data();
        let color = if get_style_data_u8(data, StyleKeys::BACKGROUND_COLOR_STATE) != 0 {
            get_style_data_i32(data, StyleKeys::BACKGROUND_COLOR) as u32
        } else {
            0
        };
        style
            .background()
            .cloned()
            .unwrap_or_default()
            .to_css(prop, crate::css::color::CssColor::Argb(color))
    }
}
