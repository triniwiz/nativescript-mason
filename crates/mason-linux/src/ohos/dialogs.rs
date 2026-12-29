//! The menu of a `<select>` and the pickers of inputs.

use crate::controls::Choice;
use gtk::controls::{fill, Dialog, Place};
use gtk::platform::{density, screen_height, set_f32, set_i32, set_string, set_u32};
use gtk::sys::*;
use gtk::Widget;
use std::cell::Cell;
use std::rc::Rc;

pub const DATE: i32 = 5;
pub const TIME: i32 = 15;
pub const DATE_TIME: i32 = 16;
pub const MONTH: i32 = 17;

const PICKER_HEIGHT: f32 = 200.0;
const ACCENT: u32 = 0xff0a_59f7;
const SELECTED: u32 = 0x1a0a_59f7;
const DISABLED_OPACITY: f32 = 0.4;
const BOLD: i32 = ARKUI_FONT_WEIGHT_BOLD as i32;
/// The most of the screen's height a menu takes.
const MENU_HEIGHT: f32 = 0.6;
const CHANNELS: [(u32, u32); 3] = [(16, 0xffe5_3935), (8, 0xff43_a047), (0, 0xff1e_88e5)];

fn px(css: f32) -> f32 {
    css * density()
}

fn wide(kind: ArkUI_NodeType) -> Widget {
    let widget = Widget::control(kind);
    set_f32(widget.node(), NODE_WIDTH_PERCENT, &[1.0]);
    widget
}

fn text(content: &str, size: f32) -> Widget {
    let widget = Widget::control(ARKUI_NODE_TEXT);
    set_string(widget.node(), NODE_TEXT_CONTENT, content);
    set_f32(widget.node(), NODE_FONT_SIZE, &[px(size)]);
    widget
}

pub fn menu(
    choices: &[Choice],
    selected: Option<usize>,
    chosen: impl Fn(usize) + 'static,
) -> Option<Dialog> {
    if choices.is_empty() {
        return None;
    }
    let chosen = Rc::new(chosen);
    let rows: Vec<Widget> = choices
        .iter()
        .enumerate()
        .map(|(line, choice)| {
            let row = text(&choice.label, if choice.title { 14.0 } else { 16.0 });
            let node = row.node();
            let start = if choice.grouped { 36.0 } else { 24.0 };
            set_f32(node, NODE_WIDTH_PERCENT, &[1.0]);
            set_f32(
                node,
                NODE_PADDING,
                &[px(12.0), px(24.0), px(12.0), px(start)],
            );
            set_i32(node, NODE_TEXT_ALIGN, &[ARKUI_TEXT_ALIGNMENT_START as i32]);
            if choice.title {
                set_i32(node, NODE_FONT_WEIGHT, &[BOLD]);
            } else if choice.disabled {
                set_f32(node, NODE_OPACITY, &[DISABLED_OPACITY]);
            } else {
                let chosen = chosen.clone();
                row.on(NODE_ON_CLICK, move |_| chosen(line));
            }
            if selected == Some(line) {
                set_u32(node, NODE_FONT_COLOR, &[ACCENT]);
                set_u32(node, NODE_BACKGROUND_COLOR, &[SELECTED]);
            }
            row
        })
        .collect();
    let scroll = wide(ARKUI_NODE_SCROLL);
    let column = wide(ARKUI_NODE_COLUMN);
    let most = screen_height() * MENU_HEIGHT;
    set_f32(
        scroll.node(),
        NODE_CONSTRAINT_SIZE,
        &[0.0, f32::MAX, 0.0, px(most)],
    );
    set_f32(column.node(), NODE_PADDING, &[px(8.0), 0.0, px(8.0), 0.0]);
    fill(&column, &rows);
    fill(&scroll, std::slice::from_ref(&column));
    let parts = [scroll, column].into_iter().chain(rows).collect();
    Dialog::show(parts, Place::Middle)
}

/// `done` gets the color, or none when it was called off.
pub fn colors(color: u32, done: impl Fn(Option<u32>) + 'static) -> Option<Dialog> {
    let color = Rc::new(Cell::new(color));
    let column = wide(ARKUI_NODE_COLUMN);
    set_f32(column.node(), NODE_PADDING, &[px(24.0)]);
    let swatch = wide(ARKUI_NODE_STACK);
    set_f32(swatch.node(), NODE_HEIGHT, &[px(48.0)]);
    set_f32(swatch.node(), NODE_BORDER_RADIUS, &[px(8.0)]);
    set_f32(swatch.node(), NODE_MARGIN, &[0.0, 0.0, px(12.0), 0.0]);
    set_u32(
        swatch.node(),
        NODE_BACKGROUND_COLOR,
        &[0xff00_0000 | color.get()],
    );
    let mut parts = vec![column, swatch.clone()];
    for (shift, track) in CHANNELS {
        let slider = wide(ARKUI_NODE_SLIDER);
        let node = slider.node();
        set_f32(node, NODE_SLIDER_MIN_VALUE, &[0.0]);
        set_f32(node, NODE_SLIDER_MAX_VALUE, &[255.0]);
        set_f32(
            node,
            NODE_SLIDER_VALUE,
            &[(color.get() >> shift & 0xff) as f32],
        );
        set_u32(node, NODE_SLIDER_SELECTED_COLOR, &[track]);
        let (color, swatch) = (color.clone(), swatch.clone());
        slider.on(NODE_SLIDER_EVENT_ON_CHANGE, move |event| {
            let level = (event.float(0).round() as u32).min(255);
            color.set(color.get() & !(0xff << shift) | level << shift);
            set_u32(
                swatch.node(),
                NODE_BACKGROUND_COLOR,
                &[0xff00_0000 | color.get()],
            );
        });
        parts.push(slider);
    }
    show(parts, move |is_done| done(is_done.then(|| color.get())))
}

fn show(mut parts: Vec<Widget>, answer: impl Fn(bool) + 'static) -> Option<Dialog> {
    let answer = Rc::new(answer);
    let buttons = wide(ARKUI_NODE_ROW);
    set_i32(
        buttons.node(),
        NODE_ROW_JUSTIFY_CONTENT,
        &[ARKUI_FLEX_ALIGNMENT_SPACE_EVENLY as i32],
    );
    set_f32(buttons.node(), NODE_MARGIN, &[px(12.0), 0.0, 0.0, 0.0]);
    let labels = ["Cancel", "OK"].map(|label| {
        let button = text(label, 16.0);
        set_f32(
            button.node(),
            NODE_PADDING,
            &[px(10.0), px(24.0), px(10.0), px(24.0)],
        );
        set_u32(button.node(), NODE_FONT_COLOR, &[ACCENT]);
        let answer = answer.clone();
        button.on(NODE_ON_CLICK, move |_| answer(label == "OK"));
        button
    });
    fill(&buttons, &labels);
    parts.push(buttons);
    fill(&parts[0], &parts[1..]);
    parts.extend(labels);
    Dialog::show(parts, Place::Middle)
}

/// Year, month from 1, day, hour and minute.
type Moment = [i32; 5];

fn now() -> Moment {
    unsafe {
        let mut now: libc::tm = std::mem::zeroed();
        libc::localtime_r(&libc::time(std::ptr::null_mut()), &mut now);
        [
            now.tm_year + 1900,
            now.tm_mon + 1,
            now.tm_mday,
            now.tm_hour,
            now.tm_min,
        ]
    }
}

/// What a value says, and now for the rest.
fn moment_of(kind: i32, value: &str) -> Moment {
    let mut moment = now();
    let first = if kind == TIME { 3 } else { 0 };
    let numbers = value
        .split(['-', 'T', ' ', ':'])
        .map_while(|n| n.parse().ok());
    moment[first..]
        .iter_mut()
        .zip(numbers)
        .for_each(|(part, number)| *part = number);
    moment
}

fn written(kind: i32, [year, month, day, hour, minute]: Moment) -> String {
    match kind {
        TIME => format!("{hour:02}:{minute:02}"),
        MONTH => format!("{year:04}-{month:02}"),
        DATE_TIME => format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}"),
        _ => format!("{year:04}-{month:02}-{day:02}"),
    }
}

/// What an input of this kind without a value shows.
pub fn pattern(kind: i32) -> &'static str {
    match kind {
        DATE => "yyyy-mm-dd",
        TIME => "--:--",
        MONTH => "yyyy-mm",
        DATE_TIME => "yyyy-mm-dd --:--",
        _ => "",
    }
}

/// `done` gets the value picked for an input of this kind, or none when it was called off.
pub fn moment(kind: i32, value: &str, done: impl Fn(Option<String>) + 'static) -> Option<Dialog> {
    let picked = Rc::new(Cell::new(moment_of(kind, value)));
    let column = wide(ARKUI_NODE_COLUMN);
    set_f32(column.node(), NODE_PADDING, &[px(24.0)]);
    let mut parts = vec![column];
    let mut add =
        |picker: ArkUI_NodeType, selected, changed, shown: String, first: usize, count: usize| {
            let widget = wide(picker);
            set_f32(widget.node(), NODE_HEIGHT, &[px(PICKER_HEIGHT)]);
            set_string(widget.node(), selected, &shown);
            let picked = picked.clone();
            widget.on(changed, move |event| {
                let mut moment = picked.get();
                (0..count).for_each(|i| moment[first + i] = event.int(i));
                if first == 0 {
                    moment[1] += 1;
                }
                picked.set(moment);
            });
            parts.push(widget.clone());
            widget
        };
    let start = picked.get();
    if kind != TIME {
        add(
            ARKUI_NODE_DATE_PICKER,
            NODE_DATE_PICKER_SELECTED,
            NODE_DATE_PICKER_EVENT_ON_DATE_CHANGE,
            written(DATE, start),
            0,
            3,
        );
    }
    if matches!(kind, TIME | DATE_TIME) {
        let clock = add(
            ARKUI_NODE_TIME_PICKER,
            NODE_TIME_PICKER_SELECTED,
            NODE_TIME_PICKER_EVENT_ON_CHANGE,
            written(TIME, start),
            3,
            2,
        );
        set_i32(clock.node(), NODE_TIME_PICKER_USE_MILITARY_TIME, &[1]);
    }
    show(parts, move |is_done| {
        done(is_done.then(|| written(kind, picked.get())))
    })
}
