use crate::node::{NodeMeasure, NodeType};
use crate::style::{DisplayMode, FontMetrics, VerticalAlign, VerticalAlignValue};
use crate::style::utils::resolve_calc;
use crate::{Id, InlineSegment, Tree};
use std::cell::RefCell;

use taffy::{
    compute_leaf_layout, AvailableSpace, BlockContext, BoxSizing, CoreStyle, Dimension, Display,
    Layout, LayoutInput, LayoutOutput, LayoutPartialTree, MaybeMath, MaybeResolve, NodeId, Point,
    Position, ResolveOrZero, RunMode, Size, SizingMode,
};

thread_local! {
    /// Stack of `(child_id, pre_pass_layout)` recorded during an inline layout pass.
    /// On `PerformLayout`, final layouts are diffed once against the first recorded pre-pass
    /// layout (avoiding transient `Point::zero()` false positives). On `ComputeSize`, saved
    /// layouts are restored so sizing probes never corrupt cached child geometry or emit deltas.
    static INLINE_TOUCHED: RefCell<Vec<(Id, Layout)>> = const { RefCell::new(Vec::new()) };
}

#[inline(always)]
fn inline_touched_len() -> usize {
    INLINE_TOUCHED.with(|v| v.borrow().len())
}

#[inline(always)]
fn record_inline_touched(id: Id, prev: Layout) {
    INLINE_TOUCHED.with(|v| v.borrow_mut().push((id, prev)));
}

fn finish_inline_touched(tree: &mut Tree, start: usize, run_mode: RunMode) {
    INLINE_TOUCHED.with(|v| {
        let mut touched = v.borrow_mut();
        if touched.len() <= start {
            return;
        }
        // Stable sort by Id preserves the first recorded pre-pass layout for each child.
        touched[start..].sort_by_key(|(id, _)| *id);
        let mut inner = tree.inner_mut();
        let mut last = None;
        for &(id, prev) in &touched[start..] {
            if last == Some(id) {
                continue;
            }
            last = Some(id);
            if run_mode == RunMode::PerformLayout {
                let changed = inner
                    .nodes
                    .get(id)
                    .is_some_and(|node| !crate::tree::layout_eq(&prev, &node.unrounded_layout));
                if changed {
                    inner.mark_layout_changed(id);
                }
            } else if let Some(node) = inner.nodes.get_mut(id) {
                node.unrounded_layout = prev;
            }
        }
        touched.truncate(start);
    });
}

/// Reusable per-thread buffers for inline layout, which otherwise allocates and frees
/// several Vecs per node on every pass. Dropping a `ScratchVec` returns its buffer.
mod scratch {
    use std::ops::{Deref, DerefMut};

    // Buffers that grew past this are freed rather than kept.
    const MAX_KEPT_CAPACITY: usize = 1024;
    const MAX_POOLED: usize = 32;

    pub(super) trait Pooled: Sized + 'static {
        fn with_pool<R>(f: impl FnOnce(&mut Vec<Vec<Self>>) -> R) -> Option<R>;
    }

    macro_rules! pooled {
        ($($t:ty),*) => {$(
            impl crate::tree_inline::scratch::Pooled for $t {
                fn with_pool<R>(f: impl FnOnce(&mut Vec<Vec<Self>>) -> R) -> Option<R> {
                    thread_local!(static POOL: std::cell::RefCell<Vec<Vec<$t>>> =
                        const { std::cell::RefCell::new(Vec::new()) });
                    // try_with: a drop during thread teardown just frees the buffer
                    POOL.try_with(|p| f(&mut p.borrow_mut())).ok()
                }
            }
        )*};
    }
    pub(super) use pooled;

    pub(super) struct ScratchVec<T: Pooled>(Vec<T>);

    impl<T: Pooled> ScratchVec<T> {
        pub(super) fn take() -> Self {
            ScratchVec(T::with_pool(|p| p.pop()).flatten().unwrap_or_default())
        }
    }

    impl<T: Pooled> Drop for ScratchVec<T> {
        fn drop(&mut self) {
            let mut v = std::mem::take(&mut self.0);
            if v.capacity() == 0 || v.capacity() > MAX_KEPT_CAPACITY {
                return;
            }
            v.clear();
            T::with_pool(|p| {
                if p.len() < MAX_POOLED {
                    p.push(v);
                }
            });
        }
    }

    impl<T: Pooled> Deref for ScratchVec<T> {
        type Target = Vec<T>;
        fn deref(&self) -> &Vec<T> {
            &self.0
        }
    }

    impl<T: Pooled> DerefMut for ScratchVec<T> {
        fn deref_mut(&mut self) -> &mut Vec<T> {
            &mut self.0
        }
    }

    impl<'a, T: Pooled> IntoIterator for &'a ScratchVec<T> {
        type Item = &'a T;
        type IntoIter = std::slice::Iter<'a, T>;
        fn into_iter(self) -> Self::IntoIter {
            self.0.iter()
        }
    }

    impl<'a, T: Pooled> IntoIterator for &'a mut ScratchVec<T> {
        type Item = &'a mut T;
        type IntoIter = std::slice::IterMut<'a, T>;
        fn into_iter(self) -> Self::IntoIter {
            self.0.iter_mut()
        }
    }
}

use scratch::ScratchVec;
scratch::pooled!(LineItem, Line, PreparedItem, Id, (Id, f32, f32));

/// Represents an item in a line during inline layout
#[derive(Clone, Debug)]
enum LineItem {
    /// Text segment with metrics
    Text {
        width: f32,
        ascent: f32,
        descent: f32,
    },
    /// Inline child (inline, inline-block, image, etc.)
    InlineChild {
        id: Id,
        width: f32,
        height: f32,
        margin_left: f32,
        margin_right: f32,
        margin_top: f32,
        margin_bottom: f32,
        baseline: f32,
        vertical_align: VerticalAlignValue,
        is_replaced: bool,
    },
    /// Block-level child that breaks the flow
    BlockChild {
        id: Id,
        height: f32,
        width: f32,
        margin_left: f32,
        margin_top: f32,
        margin_bottom: f32,
        is_virtual: bool,
    },
}

/// A completed line ready for placement
struct Line {
    items: ScratchVec<LineItem>,
    width: f32,
    /// Parent font metrics for text-relative alignments
    parent_font: FontMetrics,
    /// Maximum ascent above baseline
    max_ascent: f32,
    /// Maximum descent below baseline
    max_descent: f32,
    /// Maximum height of top-aligned items
    max_top_height: f32,
    /// Maximum height of bottom-aligned items
    max_bottom_height: f32,
}

impl Line {
    fn new(parent_font: FontMetrics) -> Self {
        let font = parent_font.or_default();
        Self {
            items: ScratchVec::take(),
            width: 0.0,
            parent_font: font,
            // Start with zero - only add strut contribution when text is present
            max_ascent: 0.0,
            max_descent: 0.0,
            max_top_height: 0.0,
            max_bottom_height: 0.0,
        }
    }

    fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn height(&self) -> f32 {
        let baseline_height = self.max_ascent + self.max_descent;
        baseline_height
            .max(self.max_top_height)
            .max(self.max_bottom_height)
    }

    fn baseline(&self) -> f32 {
        self.max_ascent
    }

    fn add_text(&mut self, width: f32, ascent: f32, descent: f32) {
        self.items.push(LineItem::Text {
            width,
            ascent,
            descent,
        });
        self.width += width;
        // Text establishes the struct - ensure minimum from parent font
        self.max_ascent = self.max_ascent.max(ascent).max(self.parent_font.ascent);
        self.max_descent = self.max_descent.max(descent).max(self.parent_font.descent);
    }

    #[allow(clippy::too_many_arguments)]
    fn add_inline_child(
        &mut self,
        id: Id,
        width: f32,
        height: f32,
        margin_left: f32,
        margin_right: f32,
        margin_top: f32,
        margin_bottom: f32,
        baseline: f32,
        vertical_align: VerticalAlignValue,
        is_pure_inline: bool,
        is_virtual: bool,
        is_replaced: bool,
    ) {
        // For 0x0 elements, still add them but don't let them affect line metrics
        if width == 0.0 && height == 0.0 {
            self.items.push(LineItem::InlineChild {
                id,
                width,
                height,
                margin_left,
                margin_right,
                margin_top,
                margin_bottom,
                baseline,
                vertical_align,
                is_replaced,
            });
            self.width += margin_left + margin_right;
            return;
        }

        // For pure inline elements, vertical margins are ignored
        let effective_margin_top = if is_pure_inline { 0.0 } else { margin_top };
        let effective_margin_bottom = if is_pure_inline { 0.0 } else { margin_bottom };

        let total_width = margin_left + width + margin_right;
        let total_height = effective_margin_top + height + effective_margin_bottom;

        self.items.push(LineItem::InlineChild {
            id,
            width,
            height,
            margin_left,
            margin_right,
            margin_top: effective_margin_top,
            margin_bottom: effective_margin_bottom,
            baseline,
            vertical_align,
            is_replaced,
        });

        self.width += total_width;

        // If this child is marked virtual (detached), it should not affect
        // the parent's line height calculations. Keep its size valid but
        // skip updating ascent/descent/top/bottom metrics.
        if is_virtual {
            return;
        }

        // Ensure we always have at least the parent font's strut
        // This establishes the text reference for text-top/text-bottom
        let font_ascent = self.parent_font.ascent;
        let font_descent = self.parent_font.descent;

        // Calculate contribution to line height based on alignment
        match vertical_align.align {
            VerticalAlign::Top => {
                // Top-aligned elements don't affect baseline metrics directly
                // They just need enough room from the top of the line
                self.max_top_height = self.max_top_height.max(total_height);
            }
            VerticalAlign::TextTop => {
                // Element's top aligns with parent font's ascender line
                // The ascender line is font_ascent above the baseline
                //
                // We need:
                // 1. At least font_ascent above baseline (for the text reference)
                // 2. If element is taller than font_ascent, the excess goes below baseline

                self.max_ascent = self.max_ascent.max(font_ascent);

                // If element extends below the ascender line
                let below_ascender = total_height - font_ascent;
                if below_ascender > 0.0 {
                    // This extends below the baseline by (below_ascender - 0) since
                    // the ascender IS at font_ascent above baseline
                    self.max_descent = self.max_descent.max(below_ascender);
                }
            }
            VerticalAlign::Bottom => {
                // Bottom-aligned elements need room from the bottom of the line
                self.max_bottom_height = self.max_bottom_height.max(total_height);
            }
            VerticalAlign::TextBottom => {
                // Element's bottom aligns with parent font's descender line
                // The descender line is font_descent below the baseline
                //
                // We need:
                // 1. At least font_descent below baseline (for the text reference)
                // 2. If element is taller than font_descent, the excess goes above baseline

                self.max_descent = self.max_descent.max(font_descent);

                // If element extends above the descender line
                let above_descender = total_height - font_descent;
                if above_descender > 0.0 {
                    self.max_ascent = self.max_ascent.max(above_descender);
                }
            }
            VerticalAlign::Baseline => {
                let offset = if vertical_align.is_percent {
                    self.parent_font.line_height() * vertical_align.offset / 100.0
                } else {
                    vertical_align.offset
                };

                let element_baseline = baseline.max(0.0).min(height);

                let ascent_contribution =
                    (height - element_baseline) + effective_margin_top + offset;
                let descent_contribution = element_baseline + effective_margin_bottom - offset;

                self.max_ascent = self.max_ascent.max(ascent_contribution.max(0.0));
                self.max_descent = self.max_descent.max(descent_contribution.max(0.0));
            }
            VerticalAlign::Sub => {
                let sub_offset = font_ascent * 0.3;
                let element_baseline = baseline.max(0.0).min(height);
                let ascent_contribution =
                    (height - element_baseline) + effective_margin_top - sub_offset;
                let descent_contribution = element_baseline + effective_margin_bottom + sub_offset;

                self.max_ascent = self.max_ascent.max(ascent_contribution.max(0.0));
                self.max_descent = self.max_descent.max(descent_contribution);
            }
            VerticalAlign::Super => {
                let super_offset = font_ascent * 0.4;
                let element_baseline = baseline.max(0.0).min(height);
                let ascent_contribution =
                    (height - element_baseline) + effective_margin_top + super_offset;
                let descent_contribution =
                    element_baseline + effective_margin_bottom - super_offset;

                self.max_ascent = self.max_ascent.max(ascent_contribution);
                self.max_descent = self.max_descent.max(descent_contribution.max(0.0));
            }
            VerticalAlign::Middle => {
                // Middle aligns the vertical midpoint of the element with
                // the baseline plus half the x-height
                let x_height = self.parent_font.x_height;
                let half_x_height = x_height / 2.0;
                let element_half_height = total_height / 2.0;

                // The middle point should be at baseline + half_x_height
                // Element extends element_half_height above and below this point
                let ascent_contribution = element_half_height + half_x_height;
                let descent_contribution = element_half_height - half_x_height;

                self.max_ascent = self.max_ascent.max(ascent_contribution.max(0.0));
                self.max_descent = self.max_descent.max(descent_contribution.max(0.0));
            }
        }
    }

    fn add_block_child(
        &mut self,
        id: Id,
        width: f32,
        height: f32,
        margin_left: f32,
        _margin_right: f32,
        margin_top: f32,
        margin_bottom: f32,
        is_virtual: bool,
    ) {
        self.items.push(LineItem::BlockChild {
            id,
            width,
            height,
            margin_left,
            margin_top,
            margin_bottom,
            is_virtual,
        });

        // If virtual, do not let this block child affect the parent's
        // computed line height or width. Its own layout remains valid.
        if is_virtual {
            return;
        }

        self.max_ascent = margin_top + height + margin_bottom;
        self.max_descent = 0.0;
        self.width = width;
    }

    fn total_width(&self) -> f32 {
        self.width
    }

    fn calculate_y_position(
        &self,
        y_offset: f32,
        height: f32,
        margin_top: f32,
        margin_bottom: f32,
        baseline: f32,
        vertical_align: VerticalAlignValue,
    ) -> f32 {
        let line_height = self.height();
        let line_baseline = self.baseline();
        let font_ascent = self.parent_font.ascent;
        let font_descent = self.parent_font.descent;

        match vertical_align.align {
            VerticalAlign::Top => {
                // Top of element (including margin) at top of line
                y_offset + margin_top
            }
            VerticalAlign::TextTop => {
                // Top of element aligns with top of parent font (ascender line)
                // Ascender line is at: y_offset + line_baseline - font_ascent
                let ascender_y = y_offset + line_baseline - font_ascent;
                ascender_y + margin_top
            }
            VerticalAlign::Bottom => {
                // Bottom of element (including margin) at bottom of line
                y_offset + line_height - height - margin_bottom
            }
            VerticalAlign::TextBottom => {
                // Bottom of element aligns with bottom of parent font (descender line)
                // Descender line is at: y_offset + line_baseline + font_descent
                let descender_y = y_offset + line_baseline + font_descent;
                descender_y - height - margin_bottom
            }
            VerticalAlign::Baseline => {
                let offset = if vertical_align.is_percent {
                    self.parent_font.line_height() * vertical_align.offset / 100.0
                } else {
                    vertical_align.offset
                };

                let element_baseline = baseline.max(0.0).min(height);
                // Position so element's baseline aligns with line baseline
                y_offset + line_baseline - (height - element_baseline) - offset
            }
            VerticalAlign::Sub => {
                let sub_offset = font_ascent * 0.3;
                let element_baseline = baseline.max(0.0);
                y_offset + line_baseline - (height - element_baseline) + sub_offset
            }
            VerticalAlign::Super => {
                let super_offset = font_ascent * 0.4;
                let element_baseline = baseline.max(0.0);
                y_offset + line_baseline - (height - element_baseline) - super_offset
            }
            VerticalAlign::Middle => {
                // Middle of element aligns with baseline + half x-height
                let half_x_height = self.parent_font.x_height / 2.0;
                let middle_target_y = y_offset + line_baseline - half_x_height;
                let element_middle = height / 2.0;
                middle_target_y - element_middle + margin_top
            }
        }
    }
}

/// Prepared item for layout
#[derive(Clone, Debug)]
enum PreparedItem {
    Text {
        width: f32,
        ascent: f32,
        descent: f32,
    },
    InlineChild {
        id: Id,
        width: f32,
        height: f32,
        margin: taffy::Rect<f32>,
        baseline: f32,
        vertical_align: VerticalAlignValue,
        is_pure_inline: bool,
        is_virtual: bool,
        is_replaced: bool,
    },
    BlockChild {
        id: Id,
        width: f32,
        height: f32,
        margin: taffy::Rect<f32>,
        is_virtual: bool,
    },
    /// Explicit line break (e.g. <br>)
    LineBreak,
}

/// Turns a child box into a vertical box's own frame, where lines run down the box: its height
/// is its extent along the line and its width its thickness across lines. Items centre on
/// each line, CSS's central baseline for vertical text.
fn transpose_prepared_item(item: &mut PreparedItem, vertical_rl: bool) {
    let turn_margin = |m: taffy::Rect<f32>| taffy::Rect {
        left: m.top,
        right: m.bottom,
        top: if vertical_rl { m.right } else { m.left },
        bottom: if vertical_rl { m.left } else { m.right },
    };
    match item {
        PreparedItem::InlineChild {
            width,
            height,
            margin,
            baseline,
            ..
        } => {
            std::mem::swap(width, height);
            *margin = turn_margin(*margin);
            *baseline = *height / 2.0;
        }
        PreparedItem::BlockChild {
            width,
            height,
            margin,
            ..
        } => {
            std::mem::swap(width, height);
            *margin = turn_margin(*margin);
        }
        PreparedItem::Text { .. } | PreparedItem::LineBreak => {}
    }
}

/// Context for inline formatting
struct InlineFormattingContext {
    available_width: f32,
    lines: ScratchVec<Line>,
    current_line: Line,
    content_box_left: f32,
    content_box_top: f32,
    parent_font: FontMetrics,
    text_align: taffy::TextAlign,
    base_available: f32,
    content_box_left_base: f32,
    float_rects: Vec<taffy::Rect<f32>>,
    // Running total of `line.height()` for every line already pushed to
    // `lines`, kept in sync at each of the 3 push sites. `current_y_offset()`
    // used to re-sum all of `lines` on every call, and it's called from
    // `update_available_for_current_line()` at up to 8 sites during
    // float-aware layout - O(n^2) in line count. This makes it O(1).
    y_offset_accum: f32,
}

impl InlineFormattingContext {
    fn new(
        available_width: f32,
        content_box_left: f32,
        content_box_top: f32,
        parent_font: FontMetrics,
        text_align: taffy::TextAlign,
        float_rects: Vec<taffy::Rect<f32>>,
    ) -> Self {
        let mut s = Self {
            available_width,
            lines: ScratchVec::take(),
            current_line: Line::new(parent_font),
            content_box_left: content_box_left,
            content_box_top,
            parent_font,
            text_align,
            base_available: available_width,
            content_box_left_base: content_box_left,
            float_rects,
            y_offset_accum: 0.0,
        };

        // Initialize available width for the first line
        s.update_available_for_current_line();
        s
    }

    fn current_y_offset(&self) -> f32 {
        self.y_offset_accum + self.content_box_top
    }

    fn update_available_for_current_line(&mut self) {
        let y = self.current_y_offset();
        let mut left_occupied = 0.0_f32;
        let mut right_occupied = 0.0_f32;
        for fr in &self.float_rects {
            if fr.top <= y && fr.top + fr.bottom > y {
                if fr.left <= self.content_box_left_base + 0.1 {
                    left_occupied += fr.right;
                } else {
                    right_occupied += fr.right;
                }
            }
        }

        if self.base_available.is_finite() {
            self.available_width = (self.base_available - left_occupied - right_occupied).max(0.0);
        } else {
            self.available_width = self.base_available;
        }
        self.content_box_left = self.content_box_left_base + left_occupied;
    }

    fn would_overflow(&self, width: f32) -> bool {
        !self.current_line.is_empty()
            && self.available_width.is_finite()
            && self.current_line.total_width() + width > self.available_width
    }

    fn wrap_line(&mut self) {
        if !self.current_line.is_empty() {
            let line = std::mem::replace(&mut self.current_line, Line::new(self.parent_font));
            self.y_offset_accum += line.height();
            self.lines.push(line);
        }
    }

    /// Force a line break even if the current line is empty (for <br>)
    fn line_break(&mut self) {
        let mut line = std::mem::replace(&mut self.current_line, Line::new(self.parent_font));

        // If the line is empty, ensure it still contributes the parent's strut
        if line.is_empty() {
            line.max_ascent = line.max_ascent.max(self.parent_font.ascent);
            line.max_descent = line.max_descent.max(self.parent_font.descent);
        }

        self.y_offset_accum += line.height();
        self.lines.push(line);
    }

    fn add_text(&mut self, width: f32, ascent: f32, descent: f32) {
        // update available width for the current line before measuring overflow
        self.update_available_for_current_line();
        // If the incoming text run is wider than the available width and we
        // have a finite available width, split it across multiple lines so
        // that a single measured run cannot create a single giant line.
        if self.available_width.is_finite()
            && width > self.available_width
            && self.available_width > 0.0
        {
            let mut remaining = width;
            let piece = self.available_width;

            while remaining > 0.0 {
                // If current line already has content and adding a piece would overflow,
                // wrap to a new line first.
                if self.would_overflow(piece) {
                    self.wrap_line();
                    self.update_available_for_current_line();
                }

                // If available width is non-positive after update, append remaining as-is.
                if !self.available_width.is_finite() || self.available_width <= 0.0 {
                    self.current_line.add_text(remaining, ascent, descent);
                    break;
                }

                let take = remaining.min(self.available_width);
                self.current_line.add_text(take, ascent, descent);
                remaining -= take;

                // After consuming a piece, if there is still remaining text, force a wrap
                // so the remainder moves to the next line.
                if remaining > 0.0 {
                    self.wrap_line();
                    self.update_available_for_current_line();
                }
            }
        } else {
            if self.would_overflow(width) {
                self.wrap_line();
                self.update_available_for_current_line();
            }
            self.current_line.add_text(width, ascent, descent);
        }
    }

    fn add_inline_child(
        &mut self,
        id: Id,
        size: Size<f32>,
        margin: &taffy::Rect<f32>,
        baseline: f32,
        vertical_align: VerticalAlignValue,
        is_pure_inline: bool,
        is_virtual: bool,
        is_replaced: bool,
    ) {
        let total_width = margin.left + size.width + margin.right;
        self.update_available_for_current_line();
        if self.would_overflow(total_width) {
            self.wrap_line();
            self.update_available_for_current_line();
        }

        self.current_line.add_inline_child(
            id,
            size.width,
            size.height,
            margin.left,
            margin.right,
            margin.top,
            margin.bottom,
            baseline,
            vertical_align,
            is_pure_inline,
            is_virtual,
            is_replaced,
        );
    }

    fn add_block_child(&mut self, id: Id, size: Size<f32>, margin: taffy::Rect<f32>) {
        // Block children always start on a fresh line
        self.wrap_line();
        self.update_available_for_current_line();

        let mut block_line = Line::new(self.parent_font);
        block_line.add_block_child(
            id,
            size.width,
            size.height,
            margin.left,
            margin.right,
            margin.top,
            margin.bottom,
            false,
        );
        self.y_offset_accum += block_line.height();
        self.lines.push(block_line);
    }

    fn process_items(&mut self, items: &[PreparedItem]) {
        for item in items {
            match item {
                PreparedItem::Text {
                    width,
                    ascent,
                    descent,
                } => {
                    self.add_text(*width, *ascent, *descent);
                }
                PreparedItem::LineBreak => {
                    self.line_break();
                }
                PreparedItem::InlineChild {
                    id,
                    width,
                    height,
                    margin,
                    baseline,
                    vertical_align,
                    is_pure_inline,
                    is_virtual,
                    is_replaced,
                } => {
                    self.add_inline_child(
                        *id,
                        Size {
                            width: *width,
                            height: *height,
                        },
                        margin,
                        *baseline,
                        *vertical_align,
                        *is_pure_inline,
                        *is_virtual,
                        *is_replaced,
                    );
                }
                PreparedItem::BlockChild {
                    id,
                    width,
                    height,
                    margin,
                    is_virtual,
                } => {
                    self.add_block_child(
                        *id,
                        Size {
                            width: *width,
                            height: *height,
                        },
                        *margin,
                    );
                    // Mark virtual on the block line item so finalize logic can
                    // skip its contribution (we still set layout on the child).
                    if *is_virtual {
                        if let Some(last) = self.lines.last_mut() {
                            if let Some(line_item) = last.items.last_mut() {
                                if let LineItem::BlockChild { is_virtual: v, .. } = line_item {
                                    *v = true;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn finalize(&mut self) -> (f32, f32, ScratchVec<(Id, f32, f32)>) {
        self.wrap_line();
        let mut total_height = 0.0;
        let mut max_width = 0.0f32;
        let mut y_offset = self.content_box_top;
        let mut placements: ScratchVec<(Id, f32, f32)> = ScratchVec::take();

        for (_, line) in self.lines.iter().enumerate() {
            // Compute a conservative text-derived ascent/descent baseline
            // to avoid runaway contributions from oversized inline children.
            let mut text_ascent = 0.0f32;
            let mut text_descent = 0.0f32;
            for it in &line.items {
                match it {
                    LineItem::Text {
                        ascent, descent, ..
                    } => {
                        text_ascent = text_ascent.max(*ascent);
                        text_descent = text_descent.max(*descent);
                    }
                    _ => {}
                }
            }

            // If no text segments present, fall back to the line's parent font
            if text_ascent == 0.0 {
                text_ascent = line.parent_font.ascent;
            }
            if text_descent == 0.0 {
                text_descent = line.parent_font.descent;
            }

            // Allow larger inline elements (drop-caps, inline-blocks) to
            // increase the ascent/descent. By default we cap their contribution
            // to a reasonable multiplier of the text metrics to prevent
            // pathological outliers producing enormous line heights. However,
            // when the line actually contains a large inline child (e.g. an
            // inline image), treat its contribution as authoritative and do
            // not apply the cap so replaced elements can contribute full size.
            let allowed_mult = 6.0f32;
            let allowed_ascent = text_ascent * allowed_mult;
            let allowed_descent = text_descent * allowed_mult;

            // If any inline child in this line is significantly larger than
            // the parent font, treat it as a "large" inline child and
            // skip the sanitizer cap so it contributes its full height.
            // Previously we only treated explicitly replaced elements as
            // large; also consider the computed line metrics (ascent/descent)
            // exceeding the allowed cap so inline-blocks/images expand lines.
            let mut has_large_inline_child = false;
            for it in &line.items {
                if let LineItem::InlineChild { is_replaced, .. } = it {
                    if *is_replaced {
                        has_large_inline_child = true;
                        break;
                    }
                }
            }

            // If sanitizer would otherwise clamp a large contribution, but
            // the line metrics already exceed the allowed caps, treat the
            // line as containing a large inline child so we avoid clamping.
            if !has_large_inline_child {
                if line.max_ascent > allowed_ascent || line.max_descent > allowed_descent {
                    has_large_inline_child = true;
                }
            }

            let sanitized_max_ascent = if has_large_inline_child {
                line.max_ascent
            } else {
                line.max_ascent.min(allowed_ascent)
            };

            let sanitized_max_descent = if has_large_inline_child {
                line.max_descent
            } else {
                line.max_descent.min(allowed_descent)
            };

            // diagnostic prints removed

            // Compute line height using the sanitized metrics, but still allow
            // top/bottom aligned items to expand the line if necessary (capped).
            let line_height = (sanitized_max_ascent + sanitized_max_descent)
                .max(line.max_top_height)
                .max(line.max_bottom_height);

            #[cfg(test)]
            {
                let _ = (
                    line.items.len(),
                    line.width,
                    line.total_width(),
                    line.max_ascent,
                    line.max_descent,
                    sanitized_max_ascent,
                    sanitized_max_descent,
                    line.max_top_height,
                    line.max_bottom_height,
                    line_height,
                );
            }

            let is_block_line = line.items.len() == 1
                && matches!(line.items.first(), Some(LineItem::BlockChild { .. }));

            if is_block_line {
                if let Some(LineItem::BlockChild {
                    id,
                    height,
                    width,
                    margin_left,
                    margin_top,
                    margin_bottom,
                    is_virtual,
                    ..
                }) = line.items.first()
                {
                    let x = self.content_box_left + margin_left;
                    let y = y_offset + margin_top;
                    placements.push((*id, x, y));

                    // If this block child is virtual, don't accumulate its
                    // height into the parent's total. The child's own
                    // layout remains set separately.
                    if !*is_virtual {
                        let block_height = height + margin_top + margin_bottom;
                        total_height += block_height;
                        y_offset += block_height;
                        max_width = max_width.max(*width);
                    }
                }
            } else {
                // Note: stderr printing removed (keep log::debug for diagnostics)
                // Compute horizontal alignment offset for the line
                let mut cursor_x = self.content_box_left;
                if self.available_width.is_finite() {
                    let line_w = line.total_width();
                    let avail = self.available_width;
                    let mut align_offset = 0.0f32;
                    match self.text_align {
                        // center
                        taffy::TextAlign::LegacyCenter => {
                            if avail > line_w {
                                align_offset = (avail - line_w) / 2.0;
                            }
                        }
                        // right
                        taffy::TextAlign::LegacyRight => {
                            if avail > line_w {
                                align_offset = avail - line_w;
                            }
                        }
                        // left/auto/legacy-left: no offset
                        _ => {}
                    }
                    cursor_x += align_offset;
                }

                for item in &line.items {
                    match item {
                        LineItem::Text { width, .. } => {
                            cursor_x += width;
                        }
                        LineItem::InlineChild {
                            id,
                            width,
                            height,
                            margin_left,
                            margin_right,
                            margin_top,
                            margin_bottom,
                            baseline,
                            vertical_align,
                            is_replaced: _,
                        } => {
                            // For 0x0 elements, place at top of line (y_offset)
                            // They have no visual impact but need a valid position
                            if *width == 0.0 && *height == 0.0 {
                                let y = y_offset; // Top of content area
                                let x = cursor_x + margin_left;
                                placements.push((*id, x, y));
                                // Still advance cursor by margins
                                cursor_x += margin_left + margin_right;
                                continue;
                            }

                            let y = line.calculate_y_position(
                                y_offset,
                                *height,
                                *margin_top,
                                *margin_bottom,
                                *baseline,
                                *vertical_align,
                            );

                            let x = cursor_x + margin_left;
                            placements.push((*id, x, y));
                            cursor_x += margin_left + width + margin_right;
                        }
                        LineItem::BlockChild { .. } => {}
                    }
                }

                total_height += line_height;
                y_offset += line_height;
                max_width = max_width.max(line.width);
            }
        }

        // Ensure non-zero total height if we produced lines but sanitization
        // or other logic collapsed heights to zero. In such cases, fall
        // back to at least the parent's line height per line so callers
        // receive a positive content height.
        if total_height == 0.0 && !self.lines.is_empty() {
            total_height = self
                .lines
                .iter()
                .map(|l| {
                    let h = l.height();
                    if h > 0.0 {
                        h
                    } else {
                        self.parent_font.line_height()
                    }
                })
                .sum();
        }
        (max_width, total_height, placements)
    }
}

impl Tree {
    /// Returns true if the child has `position: absolute`.
    fn is_absolutely_positioned(&self, child_id: Id) -> bool {
        if let Some(node) = self.inner().nodes.get(child_id) {
            node.style().get_position() == Position::Absolute
        } else {
            false
        }
    }

    fn is_inline_level(&self, child_id: Id) -> bool {
        if let Some(node) = self.inner().nodes.get(child_id) {
            let style = node.style();
            let display_mode = style.display_mode();

            match display_mode {
                // Inline text container or inline-block
                DisplayMode::Inline | DisplayMode::Box => true,
                DisplayMode::ListItem => false,
                DisplayMode::None => {
                    // Check if it's a text node or has force_inline
                    let is_text = node.type_ == NodeType::Text;
                    let is_block = style.get_display() == Display::Block;
                    let force_inline = style.force_inline();

                    force_inline || (is_text && !is_block)
                }
            }
        } else {
            // Missing node entry; conservative default -> block-level
            false
        }
    }

    fn is_block_level(&self, child_id: Id) -> bool {
        !self.is_inline_level(child_id)
    }

    /// Check if a node is an empty inline text container (should have 0x0 size)
    fn is_empty_inline_text(&self, child_id: Id) -> bool {
        let node = &self.nodes()[child_id];
        let style = node.style();

        // Replaced elements (images) are never empty inline text
        if style.get_item_is_replaced() {
            return false;
        }

        // Only applies to DisplayMode::Inline (not Box/inline-block)
        if style.display_mode() != DisplayMode::Inline {
            return false;
        }

        // If it has a measure function, it's not empty (native text measurement)
        if node.has_measure {
            return false;
        }

        // Check if it has text segments
        let has_text_segments = self
            .node_data()
            .get(child_id)
            .map(|data| {
                data.inline_segments()
                    .iter()
                    .any(|seg| matches!(seg, InlineSegment::Text { .. }))
            })
            .unwrap_or(false);

        if has_text_segments {
            return false;
        }

        // Check if it has inline children
        let has_inline_children = self
            .inner()
            .children
            .get(child_id)
            .map(|children| children.iter().any(|&c| self.is_inline_level(c)))
            .unwrap_or(false);

        !has_inline_children
    }

    /// Get the vertical alignment from child's style
    fn get_vertical_align(&self, child_id: Id) -> VerticalAlignValue {
        if let Some(node) = self.inner().nodes.get(child_id) {
            node.style().vertical_align()
        } else {
            VerticalAlignValue::BASELINE
        }
    }

    /// Get font metrics from node's style, with inheritance fallback
    fn get_font_metrics(&self, node_id: Id) -> FontMetrics {
        let metrics = self.nodes()[node_id].style().font_metrics();
        if metrics.is_set() {
            return metrics;
        }

        // Try to inherit from parent
        if let Some(Some(parent_id)) = self.parents().get(node_id) {
            let parent_metrics = self.nodes()[*parent_id].style().font_metrics();
            if parent_metrics.is_set() {
                return parent_metrics;
            }
        }

        // Return default
        FontMetrics::DEFAULT
    }

    /// Distance from the bottom of an inline-level box to the baseline it sits on; 0 puts its
    /// bottom edge on the line's baseline.
    pub(crate) fn get_child_baseline(&self, child_id: Id) -> f32 {
        self.box_baseline(child_id).unwrap_or(0.0)
    }

    fn box_baseline(&self, id: Id) -> Option<f32> {
        let node = &self.nodes()[id];
        let style = node.style();
        // Replaced elements and boxes that clip their overflow sit on their bottom edge.
        if style.get_item_is_replaced() {
            return None;
        }
        let overflow = style.overflow();
        if overflow.x != taffy::Overflow::Visible || overflow.y != taffy::Overflow::Visible {
            return None;
        }
        let layout = &node.unrounded_layout;

        if node.has_measure && node.is_text_container() {
            let top = layout.padding.top + layout.border.top;
            let content = taffy::Size {
                width: layout.size.width
                    - layout.padding.left
                    - layout.padding.right
                    - layout.border.left
                    - layout.border.right,
                height: layout.size.height - top - layout.padding.bottom - layout.border.bottom,
            };
            let from_content_top = self
                .node_data()
                .get(id)
                .and_then(|data| data.copy_measure().baseline(content));
            if let Some(from_content_top) = from_content_top {
                return Some(layout.size.height - top - from_content_top);
            }
        }

        match style.display_mode() {
            DisplayMode::Inline if self.is_pure_inline(id) => {
                let descent = self
                    .node_data()
                    .get(id)
                    .and_then(|data| {
                        data.inline_segments().iter().find_map(|segment| match segment {
                            InlineSegment::Text { descent, .. } => Some(*descent),
                            _ => None,
                        })
                    })
                    .unwrap_or_else(|| self.get_font_metrics(id).descent);
                return Some(layout.padding.bottom + layout.border.bottom + descent);
            }
            DisplayMode::None | DisplayMode::ListItem if node.type_ == NodeType::Text => {
                let metrics = self.get_font_metrics(id);
                let descent = if metrics.is_set() {
                    metrics.descent
                } else {
                    FontMetrics::DEFAULT.descent
                };
                let baseline = layout.padding.bottom + layout.border.bottom + descent;
                return Some(baseline.min(layout.size.height.max(0.0)));
            }
            _ => {}
        }

        // A flex or grid container takes its first item's baseline, a block its last line's.
        let inner = self.inner();
        let children = inner.children.get(id)?;
        let first = matches!(style.get_display(), Display::Flex | Display::Grid);
        let in_flow = |&&child: &&Id| {
            let child_node = &self.nodes()[child];
            let child_style = child_node.style();
            child_style.get_display() != Display::None
                && child_style.get_position() != Position::Absolute
                && child_node.unrounded_layout.size.height > 0.0
        };
        let baseline_of = |&child: &Id| {
            let child_layout = &self.nodes()[child].unrounded_layout;
            self.box_baseline(child).map(|from_child_bottom| {
                layout.size.height - (child_layout.location.y + child_layout.size.height)
                    + from_child_bottom
            })
        };
        if first {
            children.iter().filter(in_flow).find_map(baseline_of)
        } else {
            children.iter().rev().filter(in_flow).find_map(baseline_of)
        }
    }

    /// Check if a node is a pure inline container (DisplayMode::Inline)
    /// Pure inline containers ignore explicit size styling and use content size
    pub(crate) fn is_pure_inline(&self, child_id: Id) -> bool {
        let node = &self.nodes()[child_id];
        let style = node.style();

        // Replaced elements are not pure inline
        if style.get_item_is_replaced() {
            return false;
        }

        // Must be DisplayMode::Inline (not Box/inline-block)
        if style.display_mode() != DisplayMode::Inline {
            return false;
        }

        // The native text engines draw an inline element with padding, a border or a set size
        // as an atomic box, so it is measured before the text that reserves room for it.
        let size = style.size();
        if !size.width.is_auto() || !size.height.is_auto() {
            return false;
        }
        let spacing = style.get_padding().resolve_or_zero(Some(100.0), resolve_calc)
            + style.border().resolve_or_zero(Some(100.0), resolve_calc);
        if spacing.left > 0.0 || spacing.right > 0.0 || spacing.top > 0.0 || spacing.bottom > 0.0 {
            return false;
        }

        if !node.is_text_container() && !node.has_measure {
            let has_segments = self
                .node_data()
                .get(child_id)
                .is_some_and(|data| !data.inline_segments().is_empty());
            if !has_segments {
                return false;
            }
        }

        true
    }

    /// Get the content size from inline segments for a pure inline element
    fn get_inline_content_size(
        &self,
        child_id: Id,
        available_width: Option<f32>,
    ) -> Option<Size<f32>> {
        let nd = self.node_data();
        let node_data = nd.get(child_id)?;
        let segments = node_data.inline_segments();

        if segments.is_empty() {
            return Some(Size::ZERO);
        }

        let fallback_metrics = self.get_font_metrics(child_id);

        #[cfg(test)]
        let _ = (child_id, available_width, segments.len());

        // Compute per-line ascent/descent so that explicit line breaks and
        // per-line wrapping produce correct heights (each line can have its
        // own metrics). If a line contains no segments that contribute
        // metrics, fall back to the node's font metrics for that line.
        let mut current_line_width = 0.0f32;
        let mut max_line_width = 0.0f32;
        let mut current_line_ascent = 0.0f32;
        let mut current_line_descent = 0.0f32;
        let mut total_height = 0.0f32;

        let avail = available_width.filter(|v| v.is_finite() && *v > 0.0);

        for segment in segments.iter() {
            match segment {
                InlineSegment::Text {
                    width,
                    ascent,
                    descent,
                    ..
                } => {
                    if let Some(w) = avail {
                        let mut remaining = *width;
                        while remaining > 0.0 {
                            let take = remaining.min(w);

                            if current_line_width > 0.0 && current_line_width + take > w {
                                // finish current line
                                max_line_width = max_line_width.max(current_line_width);
                                let (a, d) =
                                    if current_line_ascent == 0.0 && current_line_descent == 0.0 {
                                        (fallback_metrics.ascent, fallback_metrics.descent)
                                    } else {
                                        (current_line_ascent, current_line_descent)
                                    };
                                total_height += a + d;
                                current_line_width = 0.0;
                                current_line_ascent = 0.0;
                                current_line_descent = 0.0;
                            }

                            current_line_width += take;
                            current_line_ascent = current_line_ascent.max(*ascent);
                            current_line_descent = current_line_descent.max(*descent);
                            remaining -= take;

                            if remaining > 0.0 {
                                max_line_width = max_line_width.max(current_line_width);
                                let (a, d) =
                                    if current_line_ascent == 0.0 && current_line_descent == 0.0 {
                                        (fallback_metrics.ascent, fallback_metrics.descent)
                                    } else {
                                        (current_line_ascent, current_line_descent)
                                    };
                                total_height += a + d;
                                current_line_width = 0.0;
                                current_line_ascent = 0.0;
                                current_line_descent = 0.0;
                            }
                        }
                    } else {
                        current_line_width += *width;
                        current_line_ascent = current_line_ascent.max(*ascent);
                        current_line_descent = current_line_descent.max(*descent);
                    }
                }
                InlineSegment::InlineChild { id: Some(id), .. } => {
                    let child_size = self.nodes()[*id].unrounded_layout.size;

                    if let Some(w) = avail {
                        if current_line_width > 0.0 && current_line_width + child_size.width > w {
                            max_line_width = max_line_width.max(current_line_width);
                            let (a, d) =
                                if current_line_ascent == 0.0 && current_line_descent == 0.0 {
                                    (fallback_metrics.ascent, fallback_metrics.descent)
                                } else {
                                    (current_line_ascent, current_line_descent)
                                };
                            total_height += a + d;
                            current_line_width = 0.0;
                            current_line_ascent = 0.0;
                            current_line_descent = 0.0;
                        }
                    }

                    current_line_width += child_size.width;
                    current_line_ascent = current_line_ascent.max(child_size.height);
                }
                InlineSegment::InlineChild { id: None, .. } => {}
                InlineSegment::LineBreak => {
                    max_line_width = max_line_width.max(current_line_width);
                    let (a, d) = if current_line_ascent == 0.0 && current_line_descent == 0.0 {
                        (fallback_metrics.ascent, fallback_metrics.descent)
                    } else {
                        (current_line_ascent, current_line_descent)
                    };
                    total_height += a + d;
                    current_line_width = 0.0;
                    current_line_ascent = 0.0;
                    current_line_descent = 0.0;
                }
            }
        }

        // finalize last line
        max_line_width = max_line_width.max(current_line_width);
        if current_line_width > 0.0 || !segments.is_empty() {
            let (a, d) = if current_line_ascent == 0.0 && current_line_descent == 0.0 {
                (fallback_metrics.ascent, fallback_metrics.descent)
            } else {
                (current_line_ascent, current_line_descent)
            };
            total_height += a + d;
        }

        Some(Size {
            width: max_line_width,
            height: total_height,
        })
    }

    /// Measure a leaf via its JNI-backed `NodeMeasure`, going through `child_id`'s
    /// `inline_measure_cache` first. `compute_leaf_layout` (taffy) can invoke its
    /// measure closure several times per call with the same exact
    /// known-dimensions/available-space combo (e.g. once per line-breaking probe at
    /// a given width) - this avoids re-crossing into Java for repeats.
    #[inline]
    fn cached_leaf_measure(
        &mut self,
        child_id: Id,
        measure: &NodeMeasure,
        known_dimensions: Size<Option<f32>>,
        available_space: Size<AvailableSpace>,
    ) -> Size<f32> {
        // Vertical text runs its lines along the height: measure in the platform's
        // horizontal frame, then turn the result back.
        if crate::tree::is_vertical_writing_mode(&self.inner(), child_id) {
            use crate::tree::{transpose, with_viewport_line_length};
            let known = transpose(known_dimensions);
            let (containing_height, viewport_height) = {
                let inner = self.inner();
                // Under a vertical container the offered height already is the line length.
                let parallel = crate::writing_mode::is_parallel_flow(child_id)
                    || inner
                        .parents
                        .get(child_id)
                        .copied()
                        .flatten()
                        .is_some_and(crate::writing_mode::is_parallel_flow);
                if parallel {
                    (None, None)
                } else {
                    (
                        crate::tree::containing_block_height(&inner, child_id),
                        inner.viewport_height,
                    )
                }
            };
            let available = with_viewport_line_length(
                known,
                transpose(available_space),
                containing_height,
                viewport_height,
            );
            let measured = self.cached_leaf_measure_horizontal(child_id, measure, known, available);
            return transpose(measured);
        }
        self.cached_leaf_measure_horizontal(child_id, measure, known_dimensions, available_space)
    }

    #[inline]
    fn cached_leaf_measure_horizontal(
        &mut self,
        child_id: Id,
        measure: &NodeMeasure,
        known_dimensions: Size<Option<f32>>,
        available_space: Size<AvailableSpace>,
    ) -> Size<f32> {
        // A text leaf's size is a function of the width it's offered, not the
        // height it's given — it wraps horizontally and reports how tall the
        // result came out. Canonicalise the height for text containers so the
        // cache doesn't split across every height a pass probes, and so the
        // engines (iOS clamps CTFramesetter to the offered height) agree.
        let available_space =
            if self.nodes()[child_id].is_text_container() && known_dimensions.height.is_none() {
                Size {
                    width: available_space.width,
                    height: AvailableSpace::MaxContent,
                }
            } else {
                available_space
            };
        let wrap_width_keys = crate::tree::keys_by_wrap_width(&self.inner(), child_id);
        let width_key: fn(f32) -> f32 = if wrap_width_keys {
            crate::tree::ceil_constraint
        } else {
            |w| w
        };
        let wrap_width_known = Size {
            width: known_dimensions.width.map(width_key),
            ..known_dimensions
        };
        let wrap_width_available = Size {
            width: crate::tree::key_available(available_space.width, width_key),
            ..available_space
        };
        {
            let node = &self.nodes()[child_id];
            let cache = &node.inline_measure_cache;
            if let Some(cached) = cache.get(wrap_width_known, wrap_width_available) {
                return cached;
            }
            if crate::tree::TEXT_FIT_FROM_MAX_CONTENT && node.is_text_container() {
                if let Some(fit) =
                    cache.text_fit_from_max_content(known_dimensions, available_space)
                {
                    return fit;
                }
            }
        }
        let result = measure.measure(known_dimensions, available_space);
        self.nodes_mut()[child_id].inline_measure_cache.store(
            wrap_width_known,
            wrap_width_available,
            result,
        );
        result
    }

    /// Lays out an inline-level child for its line and records the baseline the natives place a
    /// baseline-aligned box on (see `NodeStateKeys::BASELINE`).
    fn measure_inline_child(&mut self, child_id: Id, inputs: LayoutInput) -> LayoutOutput {
        let output = self.lay_out_inline_child(child_id, inputs);
        let sits_on_baseline = self.nodes()[child_id].style().vertical_align().align
            == VerticalAlign::Baseline
            && !self.is_pure_inline(child_id);
        if sits_on_baseline {
            let baseline = self.get_child_baseline(child_id);
            self.nodes_mut()[child_id].set_baseline(baseline);
        }
        output
    }

    fn lay_out_inline_child(&mut self, child_id: Id, inputs: LayoutInput) -> LayoutOutput {
        // Check if this is a replaced element (image, video, etc.)
        let is_replaced = self.nodes()[child_id].style().get_item_is_replaced();

        if is_replaced {
            // Replaced elements use their measure function or intrinsic size
            let child_node_id = NodeId::from(child_id);

            let measure_inputs = LayoutInput {
                known_dimensions: Size::NONE,
                available_space: Size {
                    width: inputs.available_space.width,
                    height: AvailableSpace::MaxContent,
                },
                parent_size: inputs.parent_size,
                ..inputs
            };

            // debug prints removed

            let layout = self.compute_child_layout(child_node_id, measure_inputs);

            self.write_inline_child_layout(child_id, |child| {
                let padding = child
                    .style()
                    .get_padding()
                    .resolve_or_zero(inputs.parent_size, resolve_calc);
                let border = child
                    .style()
                    .border()
                    .resolve_or_zero(inputs.parent_size, resolve_calc);

                // Content size is the layout size minus padding and border
                let content_size = Size {
                    width: (layout.size.width
                        - padding.left
                        - padding.right
                        - border.left
                        - border.right)
                        .max(0.0),
                    height: (layout.size.height
                        - padding.top
                        - padding.bottom
                        - border.top
                        - border.bottom)
                        .max(0.0),
                };

                child.unrounded_layout.location = Point::zero();
                child.unrounded_layout.border = border;
                child.unrounded_layout.size = layout.size;
                child.unrounded_layout.padding = padding;
                child.unrounded_layout.scrollable_overflow_rect =
                    crate::scrollable_overflow_rect_from_size(content_size);
            });

            #[cfg(target_vendor = "apple")]
            if let Some(data) = self.node_data_mut().get_mut(child_id) {
                if let Some(node) = data.apple_data.as_mut() {
                    node.set_computed_size(layout.size.width as f64, layout.size.height as f64);
                }
            }

            #[cfg(test)]
            let _ = (child_id, layout.size.width, layout.size.height);

            #[cfg(target_os = "android")]
            if let Some(data) = self.node_data_mut().get_mut(child_id) {
                if let Some(node) = data.android_data.as_mut() {
                    node.set_computed_size(layout.size.width, layout.size.height);
                }
            }

            return layout;
        }

        // Check if this is an empty inline text container
        if self.is_empty_inline_text(child_id) {
            // Empty inline elements have 0x0 size
            self.write_inline_child_layout(child_id, |child| {
                child.unrounded_layout.location = Point::zero();
                child.unrounded_layout.size = Size::ZERO;
                child.unrounded_layout.scrollable_overflow_rect = taffy::ScrollableOverflow::ZERO;
                child.unrounded_layout.padding = taffy::Rect::zero();
                child.unrounded_layout.border = taffy::Rect::zero();
            });

            return LayoutOutput {
                size: Size::ZERO,
                scrollable_overflow_rect: taffy::ScrollableOverflow::ZERO,
                baselines: taffy::Baselines::NONE,
                top_margin: taffy::CollapsibleMarginSet::ZERO,
                bottom_margin: taffy::CollapsibleMarginSet::ZERO,
                margins_can_collapse_through: true,
                oof_candidates: Default::default(),
                oof_positioning_area: None,
            };
        }

        let child_node_id = NodeId::from(child_id);
        let is_pure_inline = self.is_pure_inline(child_id);

        // Check if this node has a measure function (native text measurement)
        let has_measure = self.nodes()[child_id].has_measure;
        let is_text_container = self.nodes()[child_id].is_text_container();

        #[cfg(test)]
        let _ = (child_id, is_replaced, is_text_container, has_measure);

        // If this inline node has a native measure function (but is not a
        // text container), use that measure to populate its size. This covers
        // cases where an element is `display: block` with `display-mode:
        // inline` (pure-inline) but still supplies a native measure. The
        // measure must be invoked after the parent measurement in the IFC
        // flow (the caller ensures phase ordering), so it's safe to call
        // here.
        if has_measure && !is_text_container {
            let measure = self.node_data().get(child_id).unwrap().copy_measure();
            let is_inline = matches!(
                self.nodes()[child_id].style().display_mode(),
                DisplayMode::Inline
            );

            let em_basis = self.inner().margin_em_basis(child_id);
            let mut adjusted_style =
                crate::tree::leaf_layout_style(self.nodes()[child_id].style(), em_basis);
            if is_inline {
                let mut size = adjusted_style.size();
                if !size.width.is_auto() && size.width.value() == 0.0 {
                    size.width = Dimension::auto();
                }
                if !size.height.is_auto() && size.height.value() == 0.0 {
                    size.height = Dimension::auto();
                }
                adjusted_style.size = size;
            }

            let layout = compute_leaf_layout(
                inputs,
                &adjusted_style,
                resolve_calc,
                |known_dimensions, available_space| {
                    let measure_known = if is_inline {
                        Size::NONE
                    } else {
                        known_dimensions
                    };
                    // measure was copied via `copy_measure()` earlier; ensure
                    // we invoke it outside long-lived tree locks. This log
                    // helps detect accidental lock-holding during tests.

                    self.cached_leaf_measure(child_id, &measure, measure_known, available_space)
                },
            );

            self.write_inline_child_layout(child_id, |child| {
                let padding = child
                    .style()
                    .get_padding()
                    .resolve_or_zero(inputs.parent_size, resolve_calc);
                let border = child
                    .style()
                    .border()
                    .resolve_or_zero(inputs.parent_size, resolve_calc);

                child.unrounded_layout.location = Point::zero();
                child.unrounded_layout.size = layout.size;
                child.unrounded_layout.scrollable_overflow_rect = layout.scrollable_overflow_rect;
                child.unrounded_layout.padding = padding;
                child.unrounded_layout.border = border;
            });

            #[cfg(test)]
            crate::test_helpers::call_computed_size(
                child_id,
                layout.size.width as f32,
                layout.size.height as f32,
            );

            #[cfg(target_vendor = "apple")]
            if let Some(data) = self.node_data_mut().get_mut(child_id) {
                if let Some(node) = data.apple_data.as_mut() {
                    node.set_computed_size(layout.size.width as f64, layout.size.height as f64);
                }
            }

            #[cfg(target_os = "android")]
            if let Some(data) = self.node_data_mut().get_mut(child_id) {
                if let Some(node) = data.android_data.as_mut() {
                    node.set_computed_size(layout.size.width, layout.size.height);
                }
            }

            return layout;
        }

        // For text containers with measure functions, use the measure function
        // This allows native platforms to measure text. An inline-flex or inline-grid
        // box with children still needs flex/grid layout in the DisplayMode::Box path below.
        let is_flex_or_grid_box = matches!(
            self.nodes()[child_id].style().display_mode(),
            DisplayMode::Box
        ) && matches!(
            self.nodes()[child_id].style().get_display(),
            Display::Flex | Display::Grid
        ) && self
            .inner()
            .children
            .get(child_id)
            .is_some_and(|c| !c.is_empty());

        if is_text_container && has_measure && !is_flex_or_grid_box {
            // First, measure all children of this text container
            let grandchild_ids: Vec<Id> = self
                .inner()
                .children
                .get(child_id)
                .cloned()
                .unwrap_or_default();

            let content_available_width = inputs.available_space.width;

            let grandchild_inputs = LayoutInput {
                known_dimensions: Size::NONE,
                available_space: Size {
                    width: content_available_width,
                    height: AvailableSpace::MaxContent,
                },
                parent_size: Size {
                    width: content_available_width.into_option(),
                    height: inputs.parent_size.height,
                },
                ..inputs
            };

            // Measure all grandchildren (children of this text container)
            for &grandchild_id in &grandchild_ids {
                if self.is_inline_level(grandchild_id) {
                    self.measure_inline_child(grandchild_id, grandchild_inputs);
                } else {
                    self.measure_block_child(grandchild_id, content_available_width, inputs);
                }
            }

            let measure = self.node_data().get(child_id).unwrap().copy_measure();
            let display_mode = self.nodes()[child_id].style().display_mode();
            let is_inline = matches!(display_mode, DisplayMode::Inline);
            // An inline-block keeps its own width and height while its line is sized, as in the
            // DisplayMode::Box path below.
            let inputs = if matches!(display_mode, DisplayMode::Box) {
                LayoutInput {
                    sizing_mode: SizingMode::InherentSize,
                    ..inputs
                }
            } else {
                inputs
            };

            let em_basis = self.inner().margin_em_basis(child_id);
            let mut adjusted_style =
                crate::tree::leaf_layout_style(self.nodes()[child_id].style(), em_basis);

            if is_inline {
                let mut size = adjusted_style.size();
                if !size.width.is_auto() && size.width.value() == 0.0 {
                    size.width = Dimension::auto();
                }
                if !size.height.is_auto() && size.height.value() == 0.0 {
                    size.height = Dimension::auto();
                }
                adjusted_style.size = size;
            }

            /*
            let margin = style
                .margin()
                .resolve_or_zero(inputs.parent_size.width, |_,_|0.0);
            let padding = style
                .padding()
                .resolve_or_zero(inputs.parent_size.width, |_,_|0.0);
            let border = style
                .border()
                .resolve_or_zero(inputs.parent_size.width, |_,_|0.0);
            let container_pb = padding + border;
            let pb_sum = container_pb.sum_axes();
            let box_sizing_adjustment = if style.box_sizing() == BoxSizing::ContentBox {
                pb_sum
            } else {
                Size::ZERO
            };

            // Scrollbar gutters are reserved when the `overflow` property is set to `Overflow::Scroll`.
            // However, the axis are switched (transposed) because a node that scrolls vertically needs
            // *horizontal* space to be reserved for a scrollbar
            let scrollbar_gutter = style.overflow().transpose().map(|overflow| match overflow {
                taffy::Overflow::Scroll => style.scrollbar_width(),
                _ => 0.0,
            });
            // TODO: make side configurable based on the `direction` property
            let mut content_box_inset = container_pb;
            content_box_inset.right += scrollbar_gutter.x;
            content_box_inset.bottom += scrollbar_gutter.y;


            let (node_size, node_min_size, node_max_size, aspect_ratio) = match inputs.sizing_mode {
                SizingMode::ContentSize => {
                    let node_size = inputs.known_dimensions;
                    let node_min_size = Size::NONE;
                    let node_max_size = Size::NONE;
                    (node_size, node_min_size, node_max_size, None)
                }
                SizingMode::InherentSize => {
                    let aspect_ratio = style.aspect_ratio();
                    let style_size = style
                        .size()
                        .maybe_resolve(inputs.parent_size, |_,_| 0.0)
                        .maybe_apply_aspect_ratio(aspect_ratio)
                        .maybe_add(box_sizing_adjustment);
                    let style_min_size = style
                        .min_size()
                        .maybe_resolve(inputs.parent_size, |_,_| 0.0)
                        .maybe_apply_aspect_ratio(aspect_ratio)
                        .maybe_add(box_sizing_adjustment);
                    let style_max_size = style
                        .max_size()
                        .maybe_resolve(inputs.parent_size, |_,_| 0.0)
                        .maybe_add(box_sizing_adjustment);

                    let node_size =
                        inputs.known_dimensions.or(style_size.maybe_clamp(style_min_size, style_max_size));
                    (node_size, style_min_size, style_max_size, aspect_ratio)
                }
            };

            // Compute available space
            let available_space = Size {
                width: inputs.known_dimensions
                    .width
                    .map(AvailableSpace::from)
                    .unwrap_or(inputs.available_space.width)
                    .maybe_sub(margin.horizontal_axis_sum())
                    .maybe_set(inputs.known_dimensions.width)
                    .maybe_set(node_size.width)
                    .map_definite_value(|size| {
                        size.maybe_clamp(node_min_size.width, node_max_size.width)
                            - content_box_inset.horizontal_axis_sum()
                    }),
                height: inputs.known_dimensions
                    .height
                    .map(AvailableSpace::from)
                    .unwrap_or(inputs.available_space.height)
                    .maybe_sub(margin.vertical_axis_sum())
                    .maybe_set(inputs.known_dimensions.height)
                    .maybe_set(node_size.height)
                    .map_definite_value(|size| {
                        size.maybe_clamp(node_min_size.height, node_max_size.height)
                            - content_box_inset.vertical_axis_sum()
                    }),
            };

            let child_inputs = taffy::tree::LayoutInput {
                known_dimensions: Size::NONE,
                available_space,
                sizing_mode: SizingMode::InherentSize,
                parent_size: available_space.into_options(),
                ..inputs
            };


            let a = self.compute_child_layout(child_node_id, child_inputs);
            */

            let layout = compute_leaf_layout(
                inputs,
                &adjusted_style,
                resolve_calc,
                |known_dimensions, available_space| {
                    let measure_known = if is_inline {
                        Size::NONE
                    } else {
                        crate::tree::known_content_box(known_dimensions, available_space)
                    };
                    // debug prints removed

                    self.cached_leaf_measure(child_id, &measure, measure_known, available_space)
                },
            );

            self.write_inline_child_layout(child_id, |child| {
                let padding = child
                    .style()
                    .get_padding()
                    .resolve_or_zero(inputs.parent_size, resolve_calc);
                let border = child
                    .style()
                    .border()
                    .resolve_or_zero(inputs.parent_size, resolve_calc);

                child.unrounded_layout.location = Point::zero();
                child.unrounded_layout.size = layout.size;
                child.unrounded_layout.scrollable_overflow_rect = layout.scrollable_overflow_rect;
                child.unrounded_layout.padding = padding;
                child.unrounded_layout.border = border;
            });

            #[cfg(target_vendor = "apple")]
            if let Some(data) = self.node_data_mut().get_mut(child_id) {
                if let Some(node) = data.apple_data.as_mut() {
                    node.set_computed_size(layout.size.width as f64, layout.size.height as f64);
                }
            }

            #[cfg(test)]
            crate::test_helpers::call_computed_size(
                child_id,
                layout.size.width as f32,
                layout.size.height as f32,
            );

            #[cfg(target_os = "android")]
            if let Some(data) = self.node_data_mut().get_mut(child_id) {
                if let Some(node) = data.android_data.as_mut() {
                    node.set_computed_size(layout.size.width, layout.size.height);
                }
            }

            return layout;
        }

        #[cfg(test)]
        {
            let node_layout = self.nodes()[child_id].unrounded_layout.size;
            let _ = (child_id, node_layout.width, node_layout.height);
        }

        // For pure inline elements WITHOUT a measure function,
        // calculate size from content (segments)
        if is_pure_inline {
            // Determine definite available width (if any) to allow wrapping
            let avail_w = match inputs.available_space.width {
                AvailableSpace::Definite(v) => Some(v),
                _ => None,
            };

            // debug prints removed

            if let Some(content_size) = self.get_inline_content_size(child_id, avail_w) {
                // Get padding and border (these still apply to inline elements)
                let padding = self.nodes()[child_id]
                    .style()
                    .get_padding()
                    .resolve_or_zero(inputs.parent_size, resolve_calc);
                let border = self.nodes()[child_id]
                    .style()
                    .border()
                    .resolve_or_zero(inputs.parent_size, resolve_calc);

                let size = Size {
                    width: content_size.width
                        + padding.left
                        + padding.right
                        + border.left
                        + border.right,
                    height: content_size.height
                        + padding.top
                        + padding.bottom
                        + border.top
                        + border.bottom,
                };

                self.write_inline_child_layout(child_id, |child| {
                    child.unrounded_layout.location = Point::zero();
                    child.unrounded_layout.size = size;
                    child.unrounded_layout.scrollable_overflow_rect =
                        crate::scrollable_overflow_rect_from_size(content_size);
                    child.unrounded_layout.padding = padding;
                    child.unrounded_layout.border = border;
                });

                #[cfg(target_vendor = "apple")]
                if let Some(data) = self.node_data_mut().get_mut(child_id) {
                    if let Some(node) = data.apple_data.as_mut() {
                        node.set_computed_size(size.width as f64, size.height as f64);
                    }
                }

                #[cfg(test)]
                crate::test_helpers::call_computed_size(child_id, size.width, size.height);

                #[cfg(target_os = "android")]
                if let Some(data) = self.node_data_mut().get_mut(child_id) {
                    if let Some(node) = data.android_data.as_mut() {
                        node.set_computed_size(size.width, size.height);
                    }
                }

                return LayoutOutput {
                    size,
                    scrollable_overflow_rect: crate::scrollable_overflow_rect_from_size(
                        content_size,
                    ),
                    baselines: taffy::Baselines::NONE,
                    top_margin: taffy::CollapsibleMarginSet::ZERO,
                    bottom_margin: taffy::CollapsibleMarginSet::ZERO,
                    margins_can_collapse_through: false,
                    oof_candidates: Default::default(),
                    oof_positioning_area: None,
                };
            }
        }

        // For inline-block, inline-flex, or inline-grid (DisplayMode::Box),
        // use normal layout which delegates to the appropriate algorithm
        // (flex, grid, or block) based on the display property.
        // An inline-level box keeps its own width/height even while its line is being sized:
        // ContentSize (which ignores them) is for flex items shrinking below their style size,
        // and would size an empty inline-block as 0x0 during intrinsic probes.
        let measure_inputs = LayoutInput {
            known_dimensions: Size::NONE,
            available_space: Size {
                width: inputs.available_space.width,
                height: AvailableSpace::MaxContent,
            },
            parent_size: inputs.parent_size,
            sizing_mode: SizingMode::InherentSize,
            ..inputs
        };

        let layout = self.compute_child_layout(child_node_id, measure_inputs);

        self.write_inline_child_layout(child_id, |child| {
            let padding = child
                .style()
                .get_padding()
                .resolve_or_zero(inputs.parent_size, resolve_calc);
            let border = child
                .style()
                .border()
                .resolve_or_zero(inputs.parent_size, resolve_calc);

            child.unrounded_layout.location = Point::zero();
            child.unrounded_layout.border = border;
            child.unrounded_layout.size = layout.size;
            child.unrounded_layout.padding = padding;

            // Preserve the content_size from the layout computation.
            // For scroll containers, this may be larger than size - padding - border.
            // For non-scroll containers, use the computed content_size or calculate it.
            let overflow = child.style().get_overflow();
            let is_scroll_container = matches!(
                overflow.y,
                crate::style::Overflow::Scroll
                    | crate::style::Overflow::Auto
                    | crate::style::Overflow::Hidden
            ) || matches!(
                overflow.x,
                crate::style::Overflow::Scroll
                    | crate::style::Overflow::Auto
                    | crate::style::Overflow::Hidden
            );

            if is_scroll_container {
                // For scroll containers, preserve the full content extent
                child.unrounded_layout.scrollable_overflow_rect = layout.scrollable_overflow_rect;
            } else {
                // For non-scroll containers, content_size is the visible content area
                child.unrounded_layout.scrollable_overflow_rect =
                    crate::scrollable_overflow_rect_from_size(Size {
                        width: (layout.size.width
                            - padding.left
                            - padding.right
                            - border.left
                            - border.right)
                            .max(0.0),
                        height: (layout.size.height
                            - padding.top
                            - padding.bottom
                            - border.top
                            - border.bottom)
                            .max(0.0),
                    });
            }
        });

        #[cfg(target_vendor = "apple")]
        if let Some(data) = self.node_data_mut().get_mut(child_id) {
            if let Some(node) = data.apple_data.as_mut() {
                node.set_computed_size(layout.size.width as f64, layout.size.height as f64);
            }
        }

        #[cfg(test)]
        crate::test_helpers::call_computed_size(
            child_id,
            layout.size.width as f32,
            layout.size.height as f32,
        );

        #[cfg(target_os = "android")]
        if let Some(data) = self.node_data_mut().get_mut(child_id) {
            if let Some(node) = data.android_data.as_mut() {
                node.set_computed_size(layout.size.width, layout.size.height);
            }
        }

        layout
    }

    fn measure_block_child(
        &mut self,
        child_id: Id,
        available_width: AvailableSpace,
        inputs: LayoutInput,
    ) -> LayoutOutput {
        let child_node_id = NodeId::from(child_id);

        // CSS block layout: auto-width block-level children stretch to fill
        // the parent's content box (available width minus child's horizontal
        // margins).  Without this, block children in mixed-content containers
        // would shrink-to-fit like inline-blocks.
        let child_style = self.nodes()[child_id].style().clone();
        let child_width_auto = child_style.width().is_auto();
        let stretched_width = if child_width_auto {
            if let AvailableSpace::Definite(avail) = available_width {
                let child_margin = child_style
                    .get_margin_em(self.inner().margin_em_basis(child_id))
                    .resolve_or_zero(Size::NONE, resolve_calc);
                let w = (avail - child_margin.left - child_margin.right).max(0.0);
                Some(w)
            } else {
                None
            }
        } else {
            None
        };

        // The parent's content-size probe applies to the parent; the child keeps its own size.
        let block_inputs = LayoutInput {
            sizing_mode: SizingMode::InherentSize,
            known_dimensions: Size {
                width: stretched_width,
                height: None,
            },
            available_space: Size {
                width: available_width,
                height: inputs.available_space.height,
            },
            parent_size: Size {
                width: available_width.into_option(),
                height: inputs.parent_size.height,
            },
            ..inputs
        };

        let mut layout = self.compute_child_layout(child_node_id, block_inputs);

        // Debug: measured layout for block children (tests may inspect sizes)
        #[cfg(test)]
        {
            let _ = (child_id, layout.size.width, layout.size.height);
        }

        if let AvailableSpace::Definite(value) = available_width {
            if layout.size.width > value {
                layout.size.width = value;
            }
            // Don't clamp content_size for scroll/auto/hidden overflow containers —
            // they need the true content extent for native scroll views
            let overflow = self.nodes()[child_id].style().get_overflow();
            let is_scroll_container = matches!(
                overflow.x,
                crate::style::Overflow::Scroll
                    | crate::style::Overflow::Auto
                    | crate::style::Overflow::Hidden
            );
            if !is_scroll_container && layout.scrollable_overflow_rect.right() > value {
                layout.scrollable_overflow_rect =
                    crate::overflow_with_right(layout.scrollable_overflow_rect, value);
            }
        }

        self.write_inline_child_layout(child_id, |child| {
            child.unrounded_layout.size = layout.size;
            child.unrounded_layout.scrollable_overflow_rect = layout.scrollable_overflow_rect;
        });

        // Notify platform of computed size
        #[cfg(target_vendor = "apple")]
        if let Some(data) = self.node_data_mut().get_mut(child_id) {
            if let Some(node) = data.apple_data.as_mut() {
                node.set_computed_size(layout.size.width as f64, layout.size.height as f64);
            }
        }

        #[cfg(test)]
        crate::test_helpers::call_computed_size(child_id, layout.size.width, layout.size.height);

        #[cfg(target_os = "android")]
        if let Some(data) = self.node_data_mut().get_mut(child_id) {
            if let Some(node) = data.android_data.as_mut() {
                node.set_computed_size(layout.size.width, layout.size.height);
            }
        }

        layout
    }

    fn collect_child_info(
        &self,
        child_id: Id,
    ) -> (
        Size<f32>,
        taffy::Rect<f32>,
        bool,
        VerticalAlignValue,
        bool,
        bool,
        bool,
    ) {
        let em_basis = self.inner().margin_em_basis(child_id);
        let node = &self.nodes()[child_id];
        let margin = node
            .style()
            .get_margin_em(em_basis)
            .resolve_or_zero(Size::NONE, resolve_calc);
        let size = node.unrounded_layout.size;
        let is_block = self.is_block_level(child_id);
        let vertical_align = self.get_vertical_align(child_id);
        let node_is_virtual = node.is_virtual();
        let is_replaced = node.style().get_item_is_replaced();
        let is_list_item = node.style().get_item_is_list_item();
        (
            size,
            margin,
            is_block,
            vertical_align,
            node_is_virtual,
            is_replaced,
            is_list_item,
        )
    }

    /// Lay out absolutely-positioned children after the IFC pass.
    ///
    /// Per CSS 2.1 §10.1 / CSS Position §3, absolutely-positioned elements are
    /// removed from the normal flow. Their containing block is the nearest
    /// ancestor that establishes one (here: the inline/inline-* container's
    /// padding box, i.e. inside its border). Inset properties
    /// (top/left/right/bottom) and percentage sizes resolve against that
    /// containing block. If both left and right (or top and bottom) are auto
    /// the element stays at its static position, the container's content-box
    /// origin.
    fn write_inline_child_layout(&mut self, child_id: Id, f: impl FnOnce(&mut crate::node::Node)) {
        let mut inner = self.inner_mut();
        if let Some(node) = inner.nodes.get_mut(child_id) {
            record_inline_touched(child_id, node.unrounded_layout);
            f(node);
        }
    }

    fn layout_absolute_children(
        &mut self,
        abs_children: &[Id],
        container_size: Size<f32>,
        border: taffy::Rect<f32>,
        pb: taffy::Rect<f32>,
        parent_size: Size<Option<f32>>,
        inputs: LayoutInput,
    ) {
        if inputs.run_mode != RunMode::PerformLayout {
            return;
        }
        let cb_width = (container_size.width - border.left - border.right).max(0.0);
        let cb_height = (container_size.height - border.top - border.bottom).max(0.0);

        for &child_id in abs_children {
            let child_style = self.nodes()[child_id].style().clone();
            let child_node_id = NodeId::from(child_id);

            // Resolve child's own size constraints
            let child_min_size = child_style.min_size().maybe_resolve(
                Size {
                    width: Some(cb_width),
                    height: Some(cb_height),
                },
                resolve_calc,
            );
            let child_max_size = child_style.max_size().maybe_resolve(
                Size {
                    width: Some(cb_width),
                    height: Some(cb_height),
                },
                resolve_calc,
            );
            // clamp specified size to min/max before use
            let child_size = child_style
                .size()
                .maybe_resolve(
                    Size {
                        width: Some(cb_width),
                        height: Some(cb_height),
                    },
                    resolve_calc,
                )
                .maybe_clamp(child_min_size, child_max_size);
            let child_margin = child_style
                .get_margin_em(self.inner().margin_em_basis(child_id))
                .resolve_or_zero(
                Size {
                    width: Some(cb_width),
                    height: Some(cb_height),
                },
                resolve_calc,
            );

            let inset = child_style.get_inset();
            let inset_left = inset.left.maybe_resolve(Some(cb_width), resolve_calc);
            let inset_right = inset.right.maybe_resolve(Some(cb_width), resolve_calc);
            let inset_top = inset.top.maybe_resolve(Some(cb_height), resolve_calc);
            let inset_bottom = inset.bottom.maybe_resolve(Some(cb_height), resolve_calc);

            // Determine known width: if left+right are both specified
            // and width is auto, shrink to fit. Otherwise use explicit width.
            let known_width = child_size
                .width
                .or_else(|| match (inset_left, inset_right) {
                    (Some(l), Some(r)) => {
                        Some((cb_width - l - r - child_margin.left - child_margin.right).max(0.0))
                    }
                    _ => None,
                });

            let known_height = child_size
                .height
                .or_else(|| match (inset_top, inset_bottom) {
                    (Some(t), Some(b)) => {
                        Some((cb_height - t - b - child_margin.top - child_margin.bottom).max(0.0))
                    }
                    _ => None,
                });

            // re-clamp: the inset-derived shrink-to-fit fallback too
            let Size {
                width: known_width,
                height: known_height,
            } = Size {
                width: known_width,
                height: known_height,
            }
            .maybe_clamp(child_min_size, child_max_size);

            // available_space should be MaxContent when the axis isn't
            // resolved, so percentage tracks re-resolve against real content
            // size instead of this placeholder container size.
            let child_inputs = LayoutInput {
                known_dimensions: Size {
                    width: known_width,
                    height: known_height,
                },
                parent_size: Size {
                    width: Some(cb_width),
                    height: Some(cb_height),
                },
                available_space: Size {
                    width: known_width.map_or(AvailableSpace::MaxContent, AvailableSpace::Definite),
                    height: known_height
                        .map_or(AvailableSpace::MaxContent, AvailableSpace::Definite),
                },
                ..inputs
            };

            let child_layout = self.compute_child_layout(child_node_id, child_inputs);
            let child_w = child_layout.size.width;
            let child_h = child_layout.size.height;

            // Resolve x position
            let x = if let Some(l) = inset_left {
                border.left + l + child_margin.left
            } else if let Some(r) = inset_right {
                container_size.width - border.right - r - child_margin.right - child_w
            } else {
                // Static position: place at content-box origin
                pb.left + child_margin.left
            };

            // Resolve y position
            let y = if let Some(t) = inset_top {
                border.top + t + child_margin.top
            } else if let Some(b) = inset_bottom {
                container_size.height - border.bottom - b - child_margin.bottom - child_h
            } else {
                pb.top + child_margin.top
            };

            self.inner_mut().update_unrounded_layout(child_id, |node| {
                node.unrounded_layout.location = Point { x, y };
                node.unrounded_layout.size = child_layout.size;
                node.unrounded_layout.scrollable_overflow_rect =
                    child_layout.scrollable_overflow_rect;
                let child_padding = child_style
                    .get_padding()
                    .resolve_or_zero(parent_size, resolve_calc);
                let child_border = child_style
                    .border()
                    .resolve_or_zero(parent_size, resolve_calc);
                node.unrounded_layout.padding = child_padding;
                node.unrounded_layout.border = child_border;
            });

            // Notify platform of computed size
            #[cfg(target_vendor = "apple")]
            if let Some(data) = self.node_data_mut().get_mut(child_id) {
                if let Some(node) = data.apple_data.as_mut() {
                    node.set_computed_size(child_w as f64, child_h as f64);
                }
            }

            #[cfg(test)]
            crate::test_helpers::call_computed_size(child_id, child_w, child_h);

            #[cfg(target_os = "android")]
            if let Some(data) = self.node_data_mut().get_mut(child_id) {
                if let Some(node) = data.android_data.as_mut() {
                    node.set_computed_size(child_w, child_h);
                }
            }
        }
    }

    pub fn compute_inline_or_mixed_layout(
        &mut self,
        node_id: NodeId,
        inputs: LayoutInput,
        block_ctx: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        let touched_start = inline_touched_len();
        let output = self.compute_inline_or_mixed_layout_inner(node_id, inputs, block_ctx);
        finish_inline_touched(self, touched_start, inputs.run_mode);
        output
    }

    fn compute_inline_or_mixed_layout_inner(
        &mut self,
        node_id: NodeId,
        inputs: LayoutInput,
        _block_ctx: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        let id: Id = node_id.into();
        let vertical_box = crate::tree::is_vertical_writing_mode(&self.inner(), id);
        let inputs = if vertical_box && !crate::writing_mode::is_parallel_flow(id) {
            crate::tree::orthogonal_flow_inputs(inputs)
        } else {
            inputs
        };
        let mut child_ids: ScratchVec<Id> = ScratchVec::take();
        if let Some(children) = self.inner().children.get(id) {
            child_ids.extend_from_slice(children);
        }

        // Partition children: absolutely-positioned children are removed from
        // the normal flow and laid out separately after the IFC pass.
        let mut flow_child_ids: ScratchVec<Id> = ScratchVec::take();
        let mut abs_child_ids: ScratchVec<Id> = ScratchVec::take();
        for &cid in &child_ids {
            if self.is_absolutely_positioned(cid) {
                abs_child_ids.push(cid);
            } else {
                flow_child_ids.push(cid);
            }
        }

        let (style, is_text_container, has_measure) = {
            let node = &self.nodes()[id];
            (
                node.style().clone(),
                node.is_text_container(),
                node.has_measure,
            )
        };

        // Get parent font metrics for this container
        let parent_font = self.get_font_metrics(id);

        let LayoutInput {
            known_dimensions,
            parent_size,
            available_space,
            ..
        } = inputs;

        let padding = style
            .get_padding()
            .resolve_or_zero(parent_size.width, resolve_calc);
        let border = style
            .border()
            .resolve_or_zero(parent_size.width, resolve_calc);
        let pb = padding + border;
        let box_sizing = style.get_box_sizing();
        let box_sizing_adjustment = if box_sizing == BoxSizing::ContentBox {
            pb.sum_axes()
        } else {
            Size::ZERO
        };

        let aspect_ratio = style.aspect_ratio();
        let (node_size, _node_min_size, _node_max_size) = match inputs.sizing_mode {
            SizingMode::ContentSize => (known_dimensions, Size::NONE, Size::NONE),
            SizingMode::InherentSize => {
                let style_size = style
                    .size()
                    .maybe_resolve(parent_size, resolve_calc)
                    .maybe_apply_aspect_ratio(aspect_ratio)
                    .maybe_add(box_sizing_adjustment);
                let style_min_size = style
                    .min_size()
                    .maybe_resolve(parent_size, resolve_calc)
                    .maybe_apply_aspect_ratio(aspect_ratio)
                    .maybe_add(box_sizing_adjustment);
                let style_max_size = style
                    .max_size()
                    .maybe_resolve(parent_size, resolve_calc)
                    .maybe_add(box_sizing_adjustment);

                let node_size =
                    known_dimensions.or(style_size.maybe_clamp(style_min_size, style_max_size));
                (node_size, style_min_size, style_max_size)
            }
        };

        // Compute content-box dimensions for children.  Block-level
        // containers resolve children's percentage sizes against the content
        // box (border-box minus padding+border).  Inline containers do not
        // establish a content box for this purpose and pass through the
        // parent's dimensions unchanged.
        let is_inline_container = matches!(style.display_mode(), DisplayMode::Inline);
        let content_box_child_base = if !is_inline_container {
            let content_box_parent_size = Size {
                width: node_size
                    .width
                    .or(known_dimensions.width)
                    .map(|w| (w - pb.left - pb.right).max(0.0)),
                height: node_size
                    .height
                    .or(known_dimensions.height)
                    .map(|h| (h - pb.top - pb.bottom).max(0.0)),
            };
            let content_box_available_space = Size {
                width: match (content_box_parent_size.width, available_space.width) {
                    // Its own definite width is the line length, whatever the parent offers.
                    (Some(w), _) => AvailableSpace::Definite(w),
                    (_, AvailableSpace::Definite(w)) => {
                        AvailableSpace::Definite((w - pb.left - pb.right).max(0.0))
                    }
                    (_, other) => other,
                },
                height: match (
                    vertical_box,
                    content_box_parent_size.height,
                    available_space.height,
                ) {
                    // A vertical box's own height is its line length.
                    (true, Some(h), _) => AvailableSpace::Definite(h),
                    (_, _, AvailableSpace::Definite(h)) => {
                        AvailableSpace::Definite((h - pb.top - pb.bottom).max(0.0))
                    }
                    (_, _, other) => other,
                },
            };
            LayoutInput {
                known_dimensions: Size::NONE,
                parent_size: content_box_parent_size,
                available_space: content_box_available_space,
                ..inputs
            }
        } else {
            LayoutInput {
                known_dimensions: Size::NONE,
                ..inputs
            }
        };

        if is_text_container && has_measure {
            let sizing_mode = match inputs.available_space.width {
                AvailableSpace::Definite(_) => SizingMode::InherentSize,
                AvailableSpace::MinContent | AvailableSpace::MaxContent => SizingMode::ContentSize,
            };

            let child_inputs = LayoutInput {
                sizing_mode,
                ..content_box_child_base
            };

            // Phase 1: Measure non-pure-inline children first.
            // Pure inline children are flattened into the parent's text —
            // their computed sizes must NOT be set before the parent measures,
            // otherwise the native measure includes their heights and inflates
            // the parent's total height.
            for &child_id in &flow_child_ids {
                if self.is_pure_inline(child_id) {
                    continue;
                }
                if self.is_inline_level(child_id) {
                    self.measure_inline_child(child_id, child_inputs);
                } else {
                    self.measure_block_child(
                        child_id,
                        child_inputs.available_space.width,
                        content_box_child_base,
                    );
                }
            }

            // Compute container size FIRST — the native measure function
            // populates fresh inline segments as a side effect, so we must
            // call it before reading segments for IFC positioning.
            let measure = self.node_data().get(id).unwrap().copy_measure();
            let is_inline = matches!(style.display_mode(), DisplayMode::Inline);
            let _is_block = matches!(style.get_display(), Display::Block);

            let mut adjusted_style =
                crate::tree::leaf_layout_style(&style, self.inner().margin_em_basis(id));
            if is_inline {
                let mut size = adjusted_style.size();
                if !size.width.is_auto() && size.width.value() == 0.0 {
                    size.width = Dimension::auto();
                }
                if !size.height.is_auto() && size.height.value() == 0.0 {
                    size.height = Dimension::auto();
                }
                adjusted_style.size = size;
            }

            let mut ret = compute_leaf_layout(
                inputs,
                &adjusted_style,
                resolve_calc,
                |known_dimensions, available_space| {
                    let measure_known = if is_inline {
                        Size::NONE
                    } else {
                        crate::tree::known_content_box(known_dimensions, available_space)
                    };
                    // Measure callback must be invoked outside of long-held
                    // tree locks; we copy the measure earlier to enforce this.
                    let meas =
                        self.cached_leaf_measure(id, &measure, measure_known, available_space);
                    #[cfg(test)]
                    eprintln!(
                        "MEASURE_TRACE node={:?} known={:?} avail={:?} => size={:?}",
                        node_id, measure_known, available_space, meas
                    );
                    meas
                },
            );

            // Phase 2: Now measure pure inline children (after parent).
            // Their sizes are needed for IFC positioning but must not
            // affect the parent's height.
            for &child_id in &flow_child_ids {
                if self.is_pure_inline(child_id) {
                    self.measure_inline_child(child_id, child_inputs);
                }
            }

            // Read freshly-populated segments without cloning them.
            let nd = self.node_data();
            let node_data = nd.get(id).unwrap();
            let segments = node_data.inline_segments();

            // If there are children, IFC is needed for placement. For direct text-only
            // segments, use IFC only when native measurement did not provide a size.
            if !flow_child_ids.is_empty()
                || (!segments.is_empty() && ret.size.width <= 1e-6 && ret.size.height <= 1e-6)
            {
                let mut prepared_items: ScratchVec<PreparedItem> = ScratchVec::take();

                // Build prepared items from segments (which include text and inline children)
                for segment in segments.iter() {
                    match segment {
                        InlineSegment::Text {
                            width,
                            ascent,
                            descent,
                            ..
                        } => {
                            prepared_items.push(PreparedItem::Text {
                                width: *width,
                                ascent: *ascent,
                                descent: *descent,
                            });
                        }
                        InlineSegment::LineBreak => {
                            prepared_items.push(PreparedItem::LineBreak);
                        }
                        InlineSegment::InlineChild {
                            id: child_id_opt,
                            baseline,
                        } => {
                            if let Some(child_id) = child_id_opt {
                                let (
                                    size,
                                    margin,
                                    _,
                                    vertical_align,
                                    node_is_virtual,
                                    is_replaced,
                                    is_list_item,
                                ) = self.collect_child_info(*child_id);
                                let is_pure_inline = self.is_pure_inline(*child_id);
                                // debug prints removed
                                // Only treat a child as virtual for line metrics when
                                // it is both marked virtual AND is a list-item.
                                let is_virtual = node_is_virtual && is_list_item;
                                prepared_items.push(PreparedItem::InlineChild {
                                    id: *child_id,
                                    width: size.width,
                                    height: size.height,
                                    margin,
                                    baseline: *baseline,
                                    vertical_align,
                                    is_pure_inline,
                                    is_virtual,
                                    is_replaced,
                                });
                            }
                        }
                    }
                }
                drop(segments);
                drop(nd);

                // If no segments but we have children, add children directly
                if prepared_items.is_empty() {
                    // Ensure inline descendants are measured before requesting baselines.
                    // Traverse descendants using a stack to avoid recursion.
                    let mut stack: Vec<Id> = flow_child_ids.clone();
                    while let Some(cur) = stack.pop() {
                        if self.is_inline_level(cur) {
                            let needs_measure = inputs.run_mode == RunMode::PerformLayout || {
                                let node = &self.nodes()[cur];
                                let sz = node.unrounded_layout.size;
                                (sz.width == 0.0 && sz.height == 0.0) || node.cache.is_empty()
                            };
                            if needs_measure {
                                self.measure_inline_child(cur, child_inputs);
                            }
                        }
                        if let Some(children) = self.inner().children.get(cur) {
                            for &gc in children.iter() {
                                stack.push(gc);
                            }
                        }
                    }

                    for &child_id in &flow_child_ids {
                        // A line-break node (<br>) forces a new line.
                        if self.nodes()[child_id].is_line_container() {
                            prepared_items.push(PreparedItem::LineBreak);
                            continue;
                        }
                        let (
                            size,
                            margin,
                            is_block,
                            vertical_align,
                            node_is_virtual,
                            is_replaced,
                            is_list_item,
                        ) = self.collect_child_info(child_id);
                        if is_block {
                            prepared_items.push(PreparedItem::BlockChild {
                                id: child_id,
                                width: size.width,
                                height: size.height,
                                margin,
                                is_virtual: node_is_virtual && is_list_item,
                            });
                        } else {
                            let baseline = self.get_child_baseline(child_id);
                            let is_pure_inline = self.is_pure_inline(child_id);
                            let is_virtual = node_is_virtual && is_list_item;
                            prepared_items.push(PreparedItem::InlineChild {
                                id: child_id,
                                width: size.width,
                                height: size.height,
                                margin,
                                baseline,
                                vertical_align,
                                is_pure_inline,
                                is_virtual,
                                is_replaced,
                            });
                        }
                    }
                }

                // Vertical text: the segments run along sideways lines, so the flow runs in
                // the box's own frame (line length = height) and placements are turned back.
                let vertical_rl = vertical_box
                    && crate::tree::resolved_writing_mode(&self.inner(), id)
                        == crate::style::WritingMode::VerticalRl;
                if vertical_box {
                    for item in prepared_items.iter_mut() {
                        transpose_prepared_item(item, vertical_rl);
                    }
                }
                let content_available_width = if vertical_box {
                    content_box_child_base.available_space.height
                } else {
                    child_inputs.available_space.width
                }
                .into_option()
                .unwrap_or(f32::INFINITY);

                let float_rects = if vertical_box {
                    Vec::new()
                } else {
                    self.get_float_rects_simple(id).unwrap_or_default()
                };
                let (content_left, content_top) = if vertical_box {
                    (0.0, 0.0)
                } else {
                    (pb.left, pb.top)
                };
                let mut ifc = InlineFormattingContext::new(
                    content_available_width,
                    content_left,
                    content_top,
                    parent_font,
                    style.get_text_align(),
                    float_rects,
                );
                ifc.process_items(&prepared_items);
                let (flow_width, flow_height, mut placements) = ifc.finalize();
                let (ifc_width, ifc_height) = if vertical_box {
                    (flow_height, flow_width)
                } else {
                    (flow_width, flow_height)
                };

                // Ensure the native-measured size accommodates inline formatting
                // results (lines / inline-blocks). The IFC returns the content's block
                // size excluding padding; incorporate padding so the parent size grows
                // to fit inline children when necessary.
                if vertical_box {
                    let required_width = ifc_width + pb.left + pb.right;
                    if ret.size.width < required_width {
                        ret.size.width = required_width;
                    }
                    let physical_content_width = (ret.size.width - pb.left - pb.right).max(0.0);
                    for (child_id, x, y) in placements.iter_mut() {
                        let thickness = self
                            .nodes()
                            .get(*child_id)
                            .map_or(0.0, |node| node.unrounded_layout.size.width);
                        let across = if vertical_rl {
                            physical_content_width - *y - thickness
                        } else {
                            *y
                        };
                        (*x, *y) = (pb.left + across, pb.top + *x);
                    }
                } else {
                    let required_height = ifc_height + pb.top + pb.bottom;
                    if ret.size.height < required_height {
                        ret.size.height = required_height;
                    }
                }

                // Ensure content_size reflects the content-box (exclude padding+border)
                // per CSS box-sizing: prefer the visible content area derived
                // from the measured layout size, but always accommodate IFC results.
                let visible_content_width = (ret.size.width - pb.left - pb.right).max(0.0);
                let visible_content_height = (ret.size.height - pb.top - pb.bottom).max(0.0);

                ret.scrollable_overflow_rect = crate::overflow_with_right(
                    ret.scrollable_overflow_rect,
                    ret.scrollable_overflow_rect.right().max(visible_content_width).max(ifc_width),
                );
                ret.scrollable_overflow_rect = crate::overflow_with_bottom(
                    ret.scrollable_overflow_rect,
                    ret.scrollable_overflow_rect.bottom().max(visible_content_height).max(ifc_height),
                );

                // If the parent is a list, native list containers (ListView)
                // may position items themselves. In that case, avoid
                // overriding the child's `y` for list-item children.
                let parent_is_list = style.get_item_is_list();
                for (child_id, x, y) in placements.iter() {
                    self.write_inline_child_layout(*child_id, |node| {
                        node.unrounded_layout.location.x = *x;
                        if parent_is_list && node.is_list_item() {
                            // Leave y untouched so native container can position it.
                        } else {
                            node.unrounded_layout.location.y = *y;
                        }
                    });
                }
            } else {
                drop(segments);
                drop(nd);
            }

            // For scroll/overflow containers, preserve the content_size from
            // the native measure - this is needed for scrolling to work.
            let is_scroll_container = matches!(
                style.get_overflow().y,
                crate::style::Overflow::Scroll
                    | crate::style::Overflow::Auto
                    | crate::style::Overflow::Hidden
            ) || matches!(
                style.get_overflow().x,
                crate::style::Overflow::Scroll
                    | crate::style::Overflow::Auto
                    | crate::style::Overflow::Hidden
            );

            if is_scroll_container {
                // For scroll containers, content_size should be the actual measured content
                // which may be larger than the layout size (enabling scroll)
                let measured_content =
                    crate::scrollable_overflow_size(ret.scrollable_overflow_rect);
                ret.scrollable_overflow_rect = crate::scrollable_overflow_rect_from_size(Size {
                    width: measured_content.width.max(ret.size.width),
                    height: measured_content.height.max(ret.size.height),
                });
            }

            // Update the node's layout. Only a real layout may: a sizing probe's result is
            // returned to the caller, and writing it here would leave the probe's size behind
            // whenever the parent's final layout is then served from its cache.
            if inputs.run_mode == RunMode::PerformLayout {
                self.inner_mut().update_unrounded_layout(id, |node| {
                    node.unrounded_layout.size = ret.size;
                    node.unrounded_layout.scrollable_overflow_rect = ret.scrollable_overflow_rect;
                    node.unrounded_layout.padding = padding;
                    node.unrounded_layout.border = border;
                });
            }

            // Notify platform of computed size
            #[cfg(target_vendor = "apple")]
            if let Some(data) = self.node_data_mut().get_mut(id) {
                if let Some(node) = data.apple_data.as_mut() {
                    node.set_computed_size(ret.size.width as f64, ret.size.height as f64);
                }
            }

            #[cfg(test)]
            crate::test_helpers::call_computed_size(id, ret.size.width, ret.size.height);

            #[cfg(target_os = "android")]
            if let Some(data) = self.node_data_mut().get_mut(id) {
                if let Some(node) = data.android_data.as_mut() {
                    node.set_computed_size(ret.size.width, ret.size.height);
                }
            }

            // Lay out absolutely-positioned children after the IFC pass
            if !abs_child_ids.is_empty() {
                self.layout_absolute_children(
                    &abs_child_ids,
                    ret.size,
                    border,
                    pb,
                    parent_size,
                    inputs,
                );
            }

            return ret;
        }

        let has_segments = {
            let nd = self.node_data();
            let node_data = nd.get(id).unwrap();
            let has_segments = !node_data.inline_segments().is_empty();
            has_segments
        };

        if flow_child_ids.is_empty() && !has_segments {
            let leaf_output = if has_measure {
                let measure = self.node_data().get(id).unwrap().copy_measure();
                // A replaced box (an image) is measured knowing its own definite width or height,
                // so it can keep its ratio; taffy only passes the parent's.
                let replaced = style.get_item_is_replaced() || self.nodes()[id].is_image();
                let own_known = node_size.maybe_sub(pb.sum_axes());
                compute_leaf_layout(
                    inputs,
                    &style,
                    resolve_calc,
                    |known_dimensions, available_space| {
                        let known = if replaced {
                            known_dimensions.or(own_known)
                        } else {
                            known_dimensions
                        };
                        self.cached_leaf_measure(id, &measure, known, available_space)
                    },
                )
            } else {
                compute_leaf_layout(inputs, &style, resolve_calc, |_, _| Size::ZERO)
            };
            if !abs_child_ids.is_empty() {
                self.layout_absolute_children(
                    &abs_child_ids,
                    leaf_output.size,
                    border,
                    pb,
                    parent_size,
                    inputs,
                );
            }
            return leaf_output;
        }

        let sizing_mode = match inputs.available_space.width {
            AvailableSpace::Definite(_) => SizingMode::InherentSize,
            AvailableSpace::MinContent | AvailableSpace::MaxContent => SizingMode::ContentSize,
        };

        let child_inputs = LayoutInput {
            sizing_mode,
            ..content_box_child_base
        };

        for &child_id in &flow_child_ids {
            if self.is_inline_level(child_id) {
                self.measure_inline_child(child_id, child_inputs);
            } else {
                self.measure_block_child(
                    child_id,
                    child_inputs.available_space.width,
                    content_box_child_base,
                );
            }
        }

        let mut prepared_items: ScratchVec<PreparedItem> = ScratchVec::take();

        if has_segments && flow_child_ids.is_empty() {
            let nd = self.node_data();
            let node_data = nd.get(id).unwrap();
            let segments = node_data.inline_segments();
            for segment in segments.iter() {
                match segment {
                    InlineSegment::Text {
                        width,
                        ascent,
                        descent,
                        ..
                    } => {
                        prepared_items.push(PreparedItem::Text {
                            width: *width,
                            ascent: *ascent,
                            descent: *descent,
                        });
                    }
                    InlineSegment::LineBreak => {
                        prepared_items.push(PreparedItem::LineBreak);
                    }
                    InlineSegment::InlineChild {
                        id: child_id_opt,
                        baseline,
                    } => {
                        if let Some(child_id) = child_id_opt {
                            let (
                                size,
                                margin,
                                _,
                                vertical_align,
                                node_is_virtual,
                                is_replaced,
                                is_list_item,
                            ) = self.collect_child_info(*child_id);
                            let is_virtual = node_is_virtual && is_list_item;
                            prepared_items.push(PreparedItem::InlineChild {
                                id: *child_id,
                                width: size.width,
                                height: size.height,
                                margin,
                                baseline: *baseline,
                                vertical_align,
                                is_pure_inline: false,
                                is_virtual,
                                is_replaced,
                            });
                        }
                    }
                }
            }
        } else {
            for &child_id in &flow_child_ids {
                // A line-break node (<br>) forces a new line.
                if self.nodes()[child_id].is_line_container() {
                    prepared_items.push(PreparedItem::LineBreak);
                    continue;
                }
                let (
                    size,
                    margin,
                    is_block,
                    vertical_align,
                    node_is_virtual,
                    is_replaced,
                    is_list_item,
                ) = self.collect_child_info(child_id);
                if is_block {
                    prepared_items.push(PreparedItem::BlockChild {
                        id: child_id,
                        width: size.width,
                        height: size.height,
                        margin,
                        is_virtual: node_is_virtual && is_list_item,
                    });
                } else {
                    let baseline = self.get_child_baseline(child_id);
                    let is_pure_inline = self.is_pure_inline(child_id);
                    let is_virtual = node_is_virtual && is_list_item;
                    prepared_items.push(PreparedItem::InlineChild {
                        id: child_id,
                        width: size.width,
                        height: size.height,
                        margin,
                        baseline,
                        vertical_align,
                        is_pure_inline,
                        is_virtual,
                        is_replaced,
                    });
                }
            }
        }

        // A vertical box flows its children down its lines and stacks lines across: run the
        // same flow in the box's own frame (line length = height) and turn placements back.
        let vertical_flow = vertical_box && !(has_segments && flow_child_ids.is_empty());
        let vertical_rl = vertical_flow
            && crate::tree::resolved_writing_mode(&self.inner(), id)
                == crate::style::WritingMode::VerticalRl;
        if vertical_flow {
            for item in prepared_items.iter_mut() {
                transpose_prepared_item(item, vertical_rl);
            }
        }

        let content_available_width = if vertical_flow {
            content_box_child_base.available_space.height.into_option()
        } else {
            inputs.available_space.width.into_option()
        }
        .unwrap_or(f32::INFINITY);

        // Pass parent_font to the IFC
        let float_rects = if vertical_flow {
            Vec::new()
        } else {
            self.get_float_rects_simple(id).unwrap_or_default()
        };
        let (content_left, content_top) = if vertical_flow {
            (0.0, 0.0)
        } else {
            (pb.left, pb.top)
        };
        let mut ifc = InlineFormattingContext::new(
            content_available_width,
            content_left,
            content_top,
            parent_font,
            style.get_text_align(),
            float_rects,
        );
        ifc.process_items(&prepared_items);

        let (flow_width, flow_height, placements) = ifc.finalize();
        let (content_width, content_height) = if vertical_flow {
            (flow_height, flow_width)
        } else {
            (flow_width, flow_height)
        };

        // Compute the final layout using leaf algorithm
        let mut output = compute_leaf_layout(
            inputs,
            &style,
            resolve_calc,
            |_known_dimensions, _available_space| Size {
                width: content_width,
                height: content_height,
            },
        );

        let parent_is_list = style.get_item_is_list();
        let physical_content_width = (output.size.width - pb.left - pb.right).max(0.0);
        for &(child_id, x, y) in placements.iter() {
            self.write_inline_child_layout(child_id, |node| {
                let (x, y) = if vertical_flow {
                    // Line position x runs down the box; block position y runs across it,
                    // from the right for vertical-rl.
                    let thickness = node.unrounded_layout.size.width;
                    let across = if vertical_rl {
                        physical_content_width - y - thickness
                    } else {
                        y
                    };
                    (pb.left + across, pb.top + x)
                } else {
                    (x, y)
                };
                node.unrounded_layout.location.x = x;
                if parent_is_list && node.is_list_item() {
                    // Leave y untouched so native container can position it.
                } else {
                    node.unrounded_layout.location.y = y;
                }
            });
        }

        // For scroll/overflow containers, ensure content_size reflects the true
        // content extent from IFC, not the clamped layout size. This is critical
        // for native scroll views to know the full scrollable area.
        let is_scroll_container = matches!(
            style.get_overflow().y,
            crate::style::Overflow::Scroll
                | crate::style::Overflow::Auto
                | crate::style::Overflow::Hidden
        ) || matches!(
            style.get_overflow().x,
            crate::style::Overflow::Scroll
                | crate::style::Overflow::Auto
                | crate::style::Overflow::Hidden
        );

        if is_scroll_container {
            // The IFC-computed content dimensions represent the full content extent.
            // Add padding+border to get the full content box dimensions.
            let full_content_width = content_width + pb.left + pb.right;
            let full_content_height = content_height + pb.top + pb.bottom;

            // content_size should be the larger of computed content and layout size
            // to ensure scroll views know the full scrollable area
            output.scrollable_overflow_rect = crate::scrollable_overflow_rect_from_size(Size {
                width: full_content_width.max(output.size.width),
                height: full_content_height.max(output.size.height),
            });
        } else {
            // For non-scroll containers, content_size is the actual content (without padding/border)
            output.scrollable_overflow_rect = crate::scrollable_overflow_rect_from_size(Size {
                width: content_width,
                height: content_height,
            });
        }

        // Update the node's layout with proper content_size (real layouts only, as above)
        if inputs.run_mode == RunMode::PerformLayout {
            self.inner_mut().update_unrounded_layout(id, |node| {
                node.unrounded_layout.size = output.size;
                node.unrounded_layout.scrollable_overflow_rect = output.scrollable_overflow_rect;
                node.unrounded_layout.padding = padding;
                node.unrounded_layout.border = border;
            });
        }

        // Notify platform of computed size
        #[cfg(target_vendor = "apple")]
        if let Some(data) = self.node_data_mut().get_mut(id) {
            if let Some(node) = data.apple_data.as_mut() {
                node.set_computed_size(output.size.width as f64, output.size.height as f64);
            }
        }

        #[cfg(test)]
        crate::test_helpers::call_computed_size(id, output.size.width, output.size.height);

        #[cfg(target_os = "android")]
        if let Some(data) = self.node_data_mut().get_mut(id) {
            if let Some(node) = data.android_data.as_mut() {
                node.set_computed_size(output.size.width, output.size.height);
            }
        }

        // Lay out absolutely-positioned children after the IFC pass
        if !abs_child_ids.is_empty() {
            self.layout_absolute_children(
                &abs_child_ids,
                output.size,
                border,
                pb,
                parent_size,
                inputs,
            );
        }

        output
    }

    pub fn compute_inline_layout(
        &mut self,
        node_id: NodeId,
        inputs: LayoutInput,
        block_ctx: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        self.compute_inline_or_mixed_layout(node_id, inputs, block_ctx)
    }

    pub(crate) fn compute_mixed_layout(
        &mut self,
        parent: Id,
        _child_ids: &[Id],
        inputs: LayoutInput,
        _block_ctx: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        let node_id = NodeId::from(parent);
        self.compute_inline_or_mixed_layout(node_id, inputs, None)
    }
}
