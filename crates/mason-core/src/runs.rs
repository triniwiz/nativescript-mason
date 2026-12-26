//! Which of a container's children share an anonymous text, for hosts that build those texts themselves.

use crate::style::{StyleKeys, TABLE_PART_ROW, TABLE_PART_TABLE};

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Run = 0,
    Break = 1,
    Inline = 2,
    /// `display: none`: stays in an open run, never starts one.
    Hidden = 3,
    Block = 4,
    /// Absolute and fixed boxes: placed on their own, the text around them stays one text.
    OutOfFlow = 5,
    /// Floats: beside the lines, so the text around them stays one text too.
    Float = 6,
}

impl Flow {
    pub fn from_u8(value: u8) -> Flow {
        match value {
            0 => Flow::Run,
            1 => Flow::Break,
            2 => Flow::Inline,
            3 => Flow::Hidden,
            5 => Flow::OutOfFlow,
            6 => Flow::Float,
            _ => Flow::Block,
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Grouping {
    /// Block containers: consecutive inline-level children share a text.
    #[default]
    Lines = 0,
    /// Flex and grid containers: only consecutive text does; everything else is an item.
    Items = 1,
}

const DISPLAY_NONE: u8 = 0;
const DISPLAY_FLEX: u8 = 1;
const DISPLAY_GRID: u8 = 2;
const DISPLAY_BLOCK: u8 = 3;
const DISPLAY_GRID_LANES: u8 = 8;
const MODE_NONE: u8 = 0;
const MODE_INLINE: u8 = 1;
const MODE_BOX: u8 = 2;
const POSITION_ABSOLUTE: u8 = 2;
const POSITION_FIXED: u8 = 3;

const BOX_LENGTHS: [StyleKeys; 8] = [
    StyleKeys::PADDING_LEFT_VALUE,
    StyleKeys::PADDING_RIGHT_VALUE,
    StyleKeys::PADDING_TOP_VALUE,
    StyleKeys::PADDING_BOTTOM_VALUE,
    StyleKeys::BORDER_LEFT_VALUE,
    StyleKeys::BORDER_RIGHT_VALUE,
    StyleKeys::BORDER_TOP_VALUE,
    StyleKeys::BORDER_BOTTOM_VALUE,
];

const TEXT_RANGES: [(usize, usize); 3] = [
    (
        StyleKeys::FONT_COLOR as usize,
        StyleKeys::BACKGROUND_COLOR as usize,
    ),
    (
        StyleKeys::DECORATION_LINE as usize,
        StyleKeys::PSEUDO_SET_MASK_LOW as usize,
    ),
    (
        StyleKeys::HYPHENS as usize,
        StyleKeys::LINE_CLAMP_STATE as usize + 1,
    ),
];

fn byte(style: &[u8], key: StyleKeys) -> u8 {
    style.get(key as usize).copied().unwrap_or(0)
}

fn float(style: &[u8], key: StyleKeys) -> f32 {
    style
        .get(key as usize..key as usize + 4)
        .map_or(0.0, |b| f32::from_ne_bytes([b[0], b[1], b[2], b[3]]))
}

fn is_inline(style: &[u8]) -> bool {
    byte(style, StyleKeys::DISPLAY_MODE) == MODE_INLINE
}

pub fn flow_of(style: &[u8]) -> Flow {
    let mode = byte(style, StyleKeys::DISPLAY_MODE);
    if mode != MODE_INLINE && byte(style, StyleKeys::DISPLAY) == DISPLAY_NONE {
        return Flow::Hidden;
    }
    if matches!(
        byte(style, StyleKeys::POSITION),
        POSITION_ABSOLUTE | POSITION_FIXED
    ) {
        return Flow::OutOfFlow;
    }
    if byte(style, StyleKeys::FLOAT) != 0 {
        Flow::Float
    } else if matches!(mode, MODE_INLINE | MODE_BOX) {
        Flow::Inline
    } else {
        Flow::Block
    }
}

fn is_flex_or_grid(style: &[u8]) -> bool {
    !is_inline(style)
        && matches!(
            byte(style, StyleKeys::DISPLAY),
            DISPLAY_FLEX | DISPLAY_GRID | DISPLAY_GRID_LANES
        )
}

/// Whether a text element's child elements are boxes of their own: in flex, grid and table layout.
pub fn lays_out_items(style: &[u8]) -> bool {
    is_flex_or_grid(style)
        || (!is_inline(style)
            && byte(style, StyleKeys::DISPLAY) == DISPLAY_BLOCK
            && (TABLE_PART_TABLE..=TABLE_PART_ROW)
                .contains(&(byte(style, StyleKeys::TABLE_PART) as i8)))
}

pub fn grouping_of(style: &[u8]) -> Grouping {
    if is_inline(style) || is_flex_or_grid(style) {
        Grouping::Items
    } else {
        Grouping::Lines
    }
}

/// Whether a text element is drawn as part of the text around it instead of as a box in its line.
pub fn joins_text(style: &[u8]) -> bool {
    (is_inline(style) || byte(style, StyleKeys::DISPLAY) == DISPLAY_NONE)
        && flow_of(style) != Flow::OutOfFlow
        && byte(style, StyleKeys::WIDTH_TYPE) == 0
        && byte(style, StyleKeys::HEIGHT_TYPE) == 0
        && !BOX_LENGTHS.iter().any(|&key| float(style, key) > 0.0)
}

pub fn is_positioned(style: &[u8]) -> bool {
    byte(style, StyleKeys::POSITION) != 0
}

/// The anonymous text each child goes in, numbered from 0; -1 for a child laid out as it is.
pub fn plan(grouping: Grouping, flows: &[Flow], groups: &mut Vec<i32>) {
    groups.clear();
    groups.resize(flows.len(), -1);
    let lines = grouping == Grouping::Lines;
    let mut next = 0;
    let mut open: Option<usize> = None;
    let mut members = 0;
    for (index, &flow) in flows.iter().enumerate() {
        let joins = match flow {
            Flow::Run => true,
            Flow::Break | Flow::Inline => lines,
            Flow::Hidden => lines && open.is_some(),
            Flow::OutOfFlow | Flow::Float if lines => continue,
            Flow::Block | Flow::OutOfFlow | Flow::Float => false,
        };
        if joins {
            groups[index] = next;
            open.get_or_insert(index);
            members += 1;
        } else if let Some(first) = open.take() {
            close(flows, groups, first, members, &mut next);
            members = 0;
        }
    }
    if let Some(first) = open {
        close(flows, groups, first, members, &mut next);
    }
}

/// An element with nothing beside it needs no text; beside a float it is a line.
fn close(flows: &[Flow], groups: &mut [i32], first: usize, members: usize, next: &mut i32) {
    if members == 1 && flows[first] == Flow::Inline && !flows.contains(&Flow::Float) {
        groups[first] = -1;
    } else {
        *next += 1;
    }
}

pub fn blockify(style: &mut [u8]) -> bool {
    if !is_inline(style) {
        return false;
    }
    style[StyleKeys::DISPLAY as usize] = DISPLAY_BLOCK;
    style[StyleKeys::DISPLAY_MODE as usize] = MODE_NONE;
    true
}

pub fn unblockify(style: &mut [u8]) -> bool {
    if !is_blockified(style) {
        return false;
    }
    style[StyleKeys::DISPLAY as usize] = DISPLAY_FLEX;
    style[StyleKeys::DISPLAY_MODE as usize] = MODE_INLINE;
    true
}

pub fn is_blockified(style: &[u8]) -> bool {
    byte(style, StyleKeys::DISPLAY) == DISPLAY_BLOCK
        && byte(style, StyleKeys::DISPLAY_MODE) == MODE_NONE
}

pub fn copy_text_style(from: &[u8], to: &mut [u8]) -> bool {
    let mut changed = !is_blockified(to);
    if changed {
        to[StyleKeys::DISPLAY as usize] = DISPLAY_BLOCK;
        to[StyleKeys::DISPLAY_MODE as usize] = MODE_NONE;
    }
    for (start, end) in TEXT_RANGES {
        if from[start..end] != to[start..end] {
            to[start..end].copy_from_slice(&from[start..end]);
            changed = true;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use Flow::*;

    fn planned(grouping: Grouping, flows: &[Flow]) -> Vec<i32> {
        let mut groups = vec![9];
        plan(grouping, flows, &mut groups);
        groups
    }

    fn style(display: u8, mode: u8) -> Vec<u8> {
        let mut style = vec![0u8; 1024];
        style[StyleKeys::DISPLAY as usize] = display;
        style[StyleKeys::DISPLAY_MODE as usize] = mode;
        style
    }

    #[test]
    fn a_block_container_groups_inline_children() {
        let lines = |flows| planned(Grouping::Lines, flows);
        assert_eq!(lines(&[]), []);
        assert_eq!(lines(&[Run, Inline, Break, Run]), [0, 0, 0, 0]);
        assert_eq!(lines(&[Run, Block, Inline, Run]), [0, -1, 1, 1]);
        assert_eq!(lines(&[Block, Block]), [-1, -1]);
    }

    #[test]
    fn a_lone_element_needs_no_text() {
        let lines = |flows| planned(Grouping::Lines, flows);
        assert_eq!(lines(&[Inline]), [-1]);
        assert_eq!(lines(&[Block, Inline, Block]), [-1, -1, -1]);
        assert_eq!(lines(&[Inline, Inline]), [0, 0]);
        assert_eq!(lines(&[Run]), [0]);
        assert_eq!(lines(&[Break]), [0]);
    }

    #[test]
    fn a_hidden_child_stays_in_an_open_run() {
        let lines = |flows| planned(Grouping::Lines, flows);
        assert_eq!(lines(&[Run, Hidden, Run]), [0, 0, 0]);
        assert_eq!(lines(&[Hidden, Run]), [-1, 0]);
        assert_eq!(lines(&[Block, Hidden]), [-1, -1]);
    }

    #[test]
    fn an_out_of_flow_child_does_not_split_a_line() {
        let lines = |flows| planned(Grouping::Lines, flows);
        assert_eq!(lines(&[Run, OutOfFlow, Run, Block, Run]), [0, -1, 0, -1, 1]);
        assert_eq!(lines(&[Inline, OutOfFlow, Inline]), [0, -1, 0]);
        assert_eq!(lines(&[Inline, OutOfFlow]), [-1, -1]);
        assert_eq!(lines(&[OutOfFlow, Hidden, Run]), [-1, -1, 0]);
        assert_eq!(planned(Grouping::Items, &[Run, OutOfFlow, Run]), [0, -1, 1]);
        assert_eq!(lines(&[Run, Float, Run]), [0, -1, 0]);
        assert_eq!(lines(&[Inline, Float]), [0, -1]);
    }

    #[test]
    fn items_group_only_text() {
        let items = |flows| planned(Grouping::Items, flows);
        assert_eq!(items(&[Run, Run, Inline, Run]), [0, 0, -1, 1]);
        assert_eq!(items(&[Run, Break, Run]), [0, -1, 1]);
        assert_eq!(items(&[Run, Hidden, Run]), [0, -1, 1]);
    }

    #[test]
    fn flow_follows_display_position_and_float() {
        assert_eq!(flow_of(&style(DISPLAY_FLEX, MODE_INLINE)), Inline);
        assert_eq!(flow_of(&style(DISPLAY_BLOCK, MODE_BOX)), Inline);
        assert_eq!(flow_of(&style(DISPLAY_FLEX, MODE_NONE)), Block);
        assert_eq!(flow_of(&style(DISPLAY_NONE, MODE_NONE)), Hidden);
        for position in [POSITION_ABSOLUTE, POSITION_FIXED] {
            let mut out = style(DISPLAY_FLEX, MODE_INLINE);
            out[StyleKeys::POSITION as usize] = position;
            assert_eq!(flow_of(&out), OutOfFlow);
        }
        let mut floated = style(DISPLAY_FLEX, MODE_INLINE);
        floated[StyleKeys::FLOAT as usize] = 1;
        assert_eq!(flow_of(&floated), Float);
    }

    #[test]
    fn grouping_follows_display() {
        assert_eq!(
            grouping_of(&style(DISPLAY_BLOCK, MODE_NONE)),
            Grouping::Lines
        );
        assert_eq!(
            grouping_of(&style(DISPLAY_BLOCK, MODE_BOX)),
            Grouping::Lines
        );
        for display in [DISPLAY_FLEX, DISPLAY_GRID, DISPLAY_GRID_LANES] {
            assert_eq!(grouping_of(&style(display, MODE_NONE)), Grouping::Items);
            assert_eq!(grouping_of(&style(display, MODE_BOX)), Grouping::Items);
        }
        assert!(!lays_out_items(&style(DISPLAY_FLEX, MODE_INLINE)));
        let mut row = style(DISPLAY_BLOCK, MODE_NONE);
        assert!(!lays_out_items(&row));
        row[StyleKeys::TABLE_PART as usize] = TABLE_PART_ROW as u8;
        assert!(lays_out_items(&row));
        assert_eq!(grouping_of(&row), Grouping::Lines);
    }

    #[test]
    fn text_with_a_box_is_not_joined() {
        assert!(joins_text(&style(DISPLAY_FLEX, MODE_INLINE)));
        assert!(joins_text(&style(DISPLAY_NONE, MODE_NONE)));
        assert!(!joins_text(&style(DISPLAY_BLOCK, MODE_BOX)));
        let mut padded = style(DISPLAY_FLEX, MODE_INLINE);
        let key = StyleKeys::PADDING_LEFT_VALUE as usize;
        padded[key..key + 4].copy_from_slice(&4.0f32.to_ne_bytes());
        assert!(!joins_text(&padded));
        let mut wide = style(DISPLAY_FLEX, MODE_INLINE);
        wide[StyleKeys::WIDTH_TYPE as usize] = 1;
        assert!(!joins_text(&wide));
        let mut out = style(DISPLAY_FLEX, MODE_INLINE);
        out[StyleKeys::POSITION as usize] = POSITION_ABSOLUTE;
        assert!(!joins_text(&out));
    }

    #[test]
    fn blockify_round_trips() {
        let inline = style(DISPLAY_FLEX, MODE_INLINE);
        let mut item = inline.clone();
        assert!(blockify(&mut item));
        assert!(!blockify(&mut item));
        assert_eq!(flow_of(&item), Block);
        assert!(unblockify(&mut item));
        assert_eq!(item, inline);
        let mut flex = style(DISPLAY_FLEX, MODE_NONE);
        assert!(!unblockify(&mut flex));
    }

    #[test]
    fn anonymous_text_copies_only_text_styles() {
        let mut from = style(DISPLAY_FLEX, MODE_NONE);
        from[StyleKeys::FONT_COLOR as usize] = 7;
        from[StyleKeys::WIDTH_TYPE as usize] = 1;
        let mut to = style(DISPLAY_FLEX, MODE_INLINE);
        assert!(copy_text_style(&from, &mut to));
        assert_eq!(to[StyleKeys::FONT_COLOR as usize], 7);
        assert_eq!(to[StyleKeys::WIDTH_TYPE as usize], 0);
        assert_eq!(flow_of(&to), Block);
        assert!(!copy_text_style(&from, &mut to));
    }
}
