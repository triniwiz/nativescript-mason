//! The menu over selected text after a long touch.

use crate::selection::{copy, select_all};
use gtk::controls::{fill, Dialog, Place};
use gtk::platform::{density, set_f32, set_i32, set_string, set_u32};
use gtk::sys::*;
use gtk::Widget;
use std::cell::RefCell;

const HEIGHT: f64 = 40.0;
const ABOVE: f64 = 64.0;

thread_local! {
    static OPEN: RefCell<Option<Dialog>> = const { RefCell::new(None) };
}

/// `can_copy` is whether something is selected.
pub fn show(window: &gtk::Window, x: f64, y: f64, can_copy: bool) {
    let row = Widget::control(ARKUI_NODE_ROW);
    let node = row.node();
    set_u32(node, NODE_BACKGROUND_COLOR, &[0xffff_ffff]);
    set_i32(
        node,
        NODE_SHADOW,
        &[ARKUI_SHADOW_STYLE_OUTER_FLOATING_SM as i32],
    );
    set_f32(node, NODE_BORDER_RADIUS, &[HEIGHT as f32 / 2.0 * density()]);
    set_f32(
        node,
        NODE_PADDING,
        &[0.0, 8.0 * density(), 0.0, 8.0 * density()],
    );
    let item = |label: &str, run: fn(&gtk::Window) -> bool| {
        let item = Widget::control(ARKUI_NODE_TEXT);
        let node = item.node();
        set_string(node, NODE_TEXT_CONTENT, label);
        set_f32(node, NODE_FONT_SIZE, &[14.0 * density()]);
        set_f32(node, NODE_TEXT_LINE_HEIGHT, &[HEIGHT as f32 * density()]);
        set_f32(
            node,
            NODE_PADDING,
            &[0.0, 12.0 * density(), 0.0, 12.0 * density()],
        );
        set_u32(node, NODE_FONT_COLOR, &[0xe500_0000]);
        let window = window.clone();
        item.on(NODE_ON_CLICK, move |_| {
            OPEN.with(|o| o.take());
            run(&window);
        });
        item
    };
    let mut items = Vec::new();
    if can_copy {
        items.push(item("Copy", copy));
    }
    items.push(item("Select all", select_all));
    fill(&row, &items);
    let parts = std::iter::once(row).chain(items).collect();
    let above = if y > ABOVE + HEIGHT {
        y - ABOVE
    } else {
        y + HEIGHT
    };
    let dialog = Dialog::show(parts, Place::At((x - HEIGHT).max(8.0) as f32, above as f32));
    OPEN.with(|o| o.replace(dialog));
}
