//! `mason_core::runs` for hosts that build anonymous texts in C++.

use mason_core::runs::{self, Flow, Grouping};

unsafe fn bytes<'a>(data: *const u8, len: usize) -> &'a [u8] {
    if data.is_null() {
        &[]
    } else {
        std::slice::from_raw_parts(data, len)
    }
}

unsafe fn bytes_mut<'a>(data: *mut u8, len: usize) -> &'a mut [u8] {
    if data.is_null() {
        &mut []
    } else {
        std::slice::from_raw_parts_mut(data, len)
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_runs_flow(style: *const u8, len: usize) -> u8 {
    runs::flow_of(bytes(style, len)) as u8
}

#[no_mangle]
pub unsafe extern "C" fn mason_runs_joins_text(style: *const u8, len: usize) -> bool {
    runs::joins_text(bytes(style, len))
}

/// Bit 0: only consecutive text shares a line box. Bit 1: child elements are boxes (flex, grid, table).
#[no_mangle]
pub unsafe extern "C" fn mason_runs_layout(style: *const u8, len: usize) -> u8 {
    let style = bytes(style, len);
    u8::from(runs::grouping_of(style) == Grouping::Items)
        | (u8::from(runs::lays_out_items(style)) << 1)
}

/// Writes the anonymous text each of `count` children goes in to `groups`, -1 for one laid out as it is.
#[no_mangle]
pub unsafe extern "C" fn mason_runs_plan(
    items: bool,
    flows: *const u8,
    count: usize,
    groups: *mut i32,
) {
    if flows.is_null() || groups.is_null() || count == 0 {
        return;
    }
    let flows: Vec<Flow> = bytes(flows, count)
        .iter()
        .map(|&f| Flow::from_u8(f))
        .collect();
    let mut planned = Vec::new();
    runs::plan(
        if items {
            Grouping::Items
        } else {
            Grouping::Lines
        },
        &flows,
        &mut planned,
    );
    std::slice::from_raw_parts_mut(groups, count).copy_from_slice(&planned);
}

#[no_mangle]
pub unsafe extern "C" fn mason_runs_blockify(style: *mut u8, len: usize) -> bool {
    runs::blockify(bytes_mut(style, len))
}

#[no_mangle]
pub unsafe extern "C" fn mason_runs_unblockify(style: *mut u8, len: usize) -> bool {
    runs::unblockify(bytes_mut(style, len))
}

#[no_mangle]
pub unsafe extern "C" fn mason_runs_is_blockified(style: *const u8, len: usize) -> bool {
    runs::is_blockified(bytes(style, len))
}

#[no_mangle]
pub unsafe extern "C" fn mason_runs_copy_text_style(
    from: *const u8,
    to: *mut u8,
    len: usize,
) -> bool {
    !from.is_null() && !to.is_null() && runs::copy_text_style(bytes(from, len), bytes_mut(to, len))
}
