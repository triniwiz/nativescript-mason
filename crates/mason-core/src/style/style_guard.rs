use crate::node::NodeType;
use crate::pass_lock::RawRwLock;
use crate::writing_mode::LayoutFrame;
use crate::Style;
use parking_lot::lock_api::MappedRwLockReadGuard;
use std::ops::Deref;
use style_atoms::Atom;
use taffy::{
    AbsoluteAxis, AlignContent, AlignItems, AlignSelf, BlockContainerStyle, BlockItemStyle,
    BoxGenerationMode, BoxSizing, Clear, CoreStyle, Dimension, Direction, Display, FitTolerance,
    FlexDirection, FlexWrap, FlexboxContainerStyle, FlexboxItemStyle, Float,
    GenericGridTemplateComponent, GridAutoFlow, GridContainerStyle, GridItemStyle,
    GridLanesDirection, GridPlacement, GridTemplateArea, GridTemplateComponent,
    GridTemplateRepetition, JustifyContent, LengthPercentage, LengthPercentageAuto, Line, Point,
    Position, Rect, Size, SubgridTemplate, TextAlign, TrackSizingFunction,
};

/// `.1` is the frame the asking algorithm runs in: sides and sizes are read in it, so a
/// vertical container's algorithm sees its inline axis as x (see `writing_mode`).
/// `.2` is the font size (CSS px) the node's `em` margins resolve against.
/// `.3` is the width a stretched layout root fills, standing in for its auto width.
/// `.5` is whether the node's writing mode is that of the frame.
/// `.4` tells buttons and images, which keep their own width as blocks, from other elements.
pub struct StyleGuard<'a>(
    pub(crate) MappedRwLockReadGuard<'a, RawRwLock, Style>,
    pub(crate) LayoutFrame,
    pub(crate) f32,
    pub(crate) Option<f32>,
    pub(crate) NodeType,
    pub(crate) bool,
);

impl<'a> Deref for StyleGuard<'a> {
    type Target = Style;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<'a> CoreStyle for StyleGuard<'a> {
    type CustomIdent = Atom;

    #[inline(always)]
    fn box_generation_mode(&self) -> BoxGenerationMode {
        match self.get_display() {
            Display::None => BoxGenerationMode::None,
            _ => BoxGenerationMode::Normal,
        }
    }
    #[inline(always)]
    fn is_block(&self) -> bool {
        // An inline-level element isn't one from outside: as a root it shrinks to fit.
        matches!(self.get_display(), Display::Block)
            && !matches!(
                self.display_mode(),
                crate::style::DisplayMode::Box | crate::style::DisplayMode::Inline
            )
    }

    #[inline(always)]
    fn is_compressible_replaced(&self) -> bool {
        self.get_item_is_replaced() || matches!(self.4, NodeType::Button | NodeType::Image)
    }

    #[inline(always)]
    fn is_replaced(&self) -> bool {
        self.4 == NodeType::Image
    }

    #[inline(always)]
    fn box_sizing(&self) -> BoxSizing {
        self.get_box_sizing()
    }

    #[inline(always)]
    fn direction(&self) -> Direction {
        if self.1.is_vertical() {
            return Direction::Ltr;
        }
        self.get_direction()
    }

    #[inline(always)]
    fn overflow(&self) -> Point<taffy::Overflow> {
        let flow = self.get_overflow();
        self.1.point(Point {
            x: flow.x.into(),
            y: flow.y.into(),
        })
    }

    #[inline(always)]
    fn scrollbar_width(&self) -> f32 {
        self.get_scrollbar_width()
    }

    #[inline(always)]
    fn is_containing_block(&self) -> taffy::style::ContainingBlockClaims {
        taffy::style::ContainingBlockClaims {
            absolute: self.0.holds_absolute(),
            fixed: false,
        }
    }

    #[inline(always)]
    fn position(&self) -> Position {
        self.get_position()
    }
    #[inline(always)]
    fn inset(&self) -> Rect<LengthPercentageAuto> {
        self.1.rect(self.get_inset())
    }

    #[inline(always)]
    fn size(&self) -> Size<Dimension> {
        let mut size = self.get_size();
        if let Some(width) = self.3 {
            size.width = Dimension::length(width);
        }
        self.1.size(size)
    }

    #[inline(always)]
    fn min_size(&self) -> Size<LengthPercentageAuto> {
        self.1.size(
            self.get_min_size()
                .map(crate::style::dimension_to_length_percentage_auto),
        )
    }

    #[inline(always)]
    fn max_size(&self) -> Size<LengthPercentageAuto> {
        self.1.size(
            self.get_max_size()
                .map(crate::style::dimension_to_length_percentage_auto),
        )
    }

    #[inline(always)]
    fn aspect_ratio(&self) -> Option<f32> {
        let ratio = self.get_aspect_ratio();
        if self.1.is_vertical() {
            return ratio.filter(|r| *r != 0.0).map(|r| 1.0 / r);
        }
        ratio
    }

    #[inline(always)]
    fn margin(&self) -> Rect<LengthPercentageAuto> {
        self.1.rect(self.get_margin_em(self.2))
    }

    #[inline(always)]
    fn padding(&self) -> Rect<LengthPercentage> {
        self.1.rect(self.get_padding())
    }
    #[inline(always)]
    fn border(&self) -> Rect<LengthPercentage> {
        self.1.rect(self.get_border())
    }
}

impl<'a> BlockContainerStyle for StyleGuard<'a> {
    #[inline(always)]
    fn text_align(&self) -> TextAlign {
        self.get_text_align()
    }
}

impl<'a> BlockItemStyle for StyleGuard<'a> {
    /// A box whose writing mode is orthogonal to its block container's (a vertical box in
    /// horizontal flow, or the reverse) has its inline-axis extent in the container sized by
    /// its lines, not stretched: `start` makes block layout size it as fit-content.
    /// Everything else keeps `normal`.
    #[inline(always)]
    fn justify_self(&self) -> Option<AlignSelf> {
        let container_vertical = self.1.is_vertical();
        let vertical = self.get_writing_mode().map_or(container_vertical, |mode| {
            mode != crate::style::WritingMode::HorizontalTb
        });
        (vertical != container_vertical && self.size().width.is_auto()).then_some(AlignSelf::START)
    }

    #[inline(always)]
    fn is_table(&self) -> bool {
        self.table_part() == crate::style::utils::TABLE_PART_TABLE
    }

    #[inline(always)]
    fn float(&self) -> Float {
        self.get_float()
    }

    #[inline(always)]
    fn clear(&self) -> Clear {
        self.get_clear()
    }
}

impl<'a> FlexboxContainerStyle for StyleGuard<'a> {
    #[inline(always)]
    fn flex_direction(&self) -> FlexDirection {
        self.get_flex_direction()
    }

    #[inline(always)]
    fn flex_wrap(&self) -> FlexWrap {
        self.get_flex_wrap()
    }

    #[inline(always)]
    fn gap(&self) -> Size<LengthPercentage> {
        self.get_gap()
    }

    #[inline(always)]
    fn align_content(&self) -> AlignContent {
        self.get_align_content().unwrap_or(AlignContent::NORMAL)
    }

    #[inline(always)]
    fn align_items(&self) -> AlignItems {
        self.get_align_items().unwrap_or(AlignItems::NORMAL)
    }

    #[inline(always)]
    fn justify_content(&self) -> JustifyContent {
        self.get_justify_content().unwrap_or(JustifyContent::NORMAL)
    }
}

impl<'a> FlexboxItemStyle for StyleGuard<'a> {
    #[inline(always)]
    fn flex_basis(&self) -> Dimension {
        self.get_flex_basis()
    }

    #[inline(always)]
    fn flex_grow(&self) -> f32 {
        self.get_flex_grow()
    }

    #[inline(always)]
    fn flex_shrink(&self) -> f32 {
        self.get_flex_shrink()
    }

    #[inline(always)]
    fn align_self(&self) -> Option<AlignSelf> {
        self.get_align_self()
    }
}

impl<'a> GridContainerStyle for StyleGuard<'a> {
    type Repetition<'b>
        = &'b GridTemplateRepetition<Atom>
    where
        Self: 'b;

    type TemplateTrackList<'b>
        = core::iter::Map<
        core::slice::Iter<'b, GridTemplateComponent<Atom>>,
        fn(
            &'b GridTemplateComponent<Atom>,
        ) -> GenericGridTemplateComponent<Atom, &'b GridTemplateRepetition<Atom>>,
    >
    where
        Self: 'b;

    type AutoTrackList<'b>
        = core::iter::Copied<core::slice::Iter<'b, TrackSizingFunction>>
    where
        Self: 'b;
    type TemplateLineNames<'b>
        = core::iter::Map<
        core::slice::Iter<'b, Vec<Atom>>,
        fn(&Vec<Atom>) -> core::slice::Iter<'_, Atom>,
    >
    where
        Self: 'b;

    type GridTemplateAreas<'b>
        = core::iter::Cloned<core::slice::Iter<'b, GridTemplateArea<Atom>>>
    where
        Self: 'b;

    #[inline(always)]
    fn grid_template_rows(&self) -> Option<Self::TemplateTrackList<'_>> {
        Some(
            self.grid()
                .grid_template_rows
                .iter()
                .map(|value| value.as_component_ref()),
        )
    }

    #[inline(always)]
    fn grid_template_columns(&self) -> Option<Self::TemplateTrackList<'_>> {
        Some(
            self.grid()
                .grid_template_columns
                .iter()
                .map(|value| value.as_component_ref()),
        )
    }

    #[inline(always)]
    fn grid_auto_rows(&self) -> Self::AutoTrackList<'_> {
        self.grid().grid_auto_rows.iter().copied()
    }

    #[inline(always)]
    fn grid_auto_columns(&self) -> Self::AutoTrackList<'_> {
        self.grid().grid_auto_columns.iter().copied()
    }

    #[inline(always)]
    fn grid_template_areas(&self) -> Option<Self::GridTemplateAreas<'_>> {
        Some(self.grid().grid_template_areas.iter().cloned())
    }

    #[inline(always)]
    fn grid_template_column_names(&self) -> Option<Self::TemplateLineNames<'_>> {
        Some(
            self.grid()
                .grid_template_column_names
                .iter()
                .map(|names| names.iter()),
        )
    }

    #[inline(always)]
    fn grid_template_row_names(&self) -> Option<Self::TemplateLineNames<'_>> {
        Some(
            self.grid()
                .grid_template_row_names
                .iter()
                .map(|names| names.iter()),
        )
    }

    #[inline(always)]
    fn grid_auto_flow(&self) -> GridAutoFlow {
        self.get_grid_auto_flow()
    }

    #[inline(always)]
    fn grid_lanes_direction(&self) -> GridLanesDirection {
        self.get_grid_lanes_direction()
    }

    /// `normal` is 1em; `self.2` is the node's font size when it is a grid-lanes container.
    #[inline(always)]
    fn fit_tolerance(&self) -> FitTolerance {
        self.get_fit_tolerance()
            .unwrap_or_else(|| FitTolerance::length(self.2 * self.get_device_scale()))
    }

    #[inline(always)]
    fn gap(&self) -> Size<LengthPercentage> {
        self.get_gap()
    }

    #[inline(always)]
    fn gap_is_normal(&self) -> Size<bool> {
        Style::gap_is_normal(self)
    }

    #[inline(always)]
    fn align_content(&self) -> AlignContent {
        self.get_align_content().unwrap_or(AlignContent::NORMAL)
    }

    #[inline(always)]
    fn justify_content(&self) -> JustifyContent {
        self.get_justify_content().unwrap_or(JustifyContent::NORMAL)
    }

    #[inline(always)]
    fn align_items(&self) -> AlignItems {
        self.get_align_items().unwrap_or(AlignItems::NORMAL)
    }

    #[inline(always)]
    fn justify_items(&self) -> AlignItems {
        self.get_justify_items().unwrap_or(AlignItems::NORMAL)
    }

    #[inline(always)]
    fn grid_template_tracks(&self, axis: AbsoluteAxis) -> Option<Self::TemplateTrackList<'_>> {
        match axis {
            AbsoluteAxis::Horizontal => self.grid_template_columns(),
            AbsoluteAxis::Vertical => self.grid_template_rows(),
        }
    }
}

impl<'a> taffy::OofItemStyle for StyleGuard<'a> {
    #[inline(always)]
    fn grid_row(&self) -> Line<GridPlacement<Atom>> {
        self.get_grid_row()
    }

    #[inline(always)]
    fn grid_column(&self) -> Line<GridPlacement<Atom>> {
        self.get_grid_column()
    }
}

impl<'a> GridItemStyle for StyleGuard<'a> {
    #[inline(always)]
    fn is_subgrid(&self) -> Size<bool> {
        let grid = self.grid();
        let is_subgrid = Size {
            width: grid.subgrid_columns.is_some(),
            height: grid.subgrid_rows.is_some(),
        };
        if !(is_subgrid.width || is_subgrid.height) || !self.5 || !self.can_be_subgrid() {
            return Size {
                width: false,
                height: false,
            };
        }
        is_subgrid
    }

    fn subgrid(&self) -> Size<Option<SubgridTemplate<Atom>>> {
        let grid = self.grid();
        Size {
            width: grid.subgrid_columns.as_deref().cloned(),
            height: grid.subgrid_rows.as_deref().cloned(),
        }
    }

    #[inline(always)]
    fn grid_row(&self) -> Line<GridPlacement<Atom>> {
        self.get_grid_row()
    }

    #[inline(always)]
    fn grid_column(&self) -> Line<GridPlacement<Atom>> {
        self.get_grid_column()
    }

    #[inline(always)]
    fn align_self(&self) -> Option<AlignSelf> {
        self.get_align_self()
    }

    #[inline(always)]
    fn justify_self(&self) -> Option<AlignSelf> {
        self.get_justify_self()
    }

    #[inline(always)]
    fn grid_placement(&self, axis: AbsoluteAxis) -> Line<GridPlacement<Atom>> {
        match axis {
            AbsoluteAxis::Horizontal => self.grid_column(),
            AbsoluteAxis::Vertical => self.grid_row(),
        }
    }
}
