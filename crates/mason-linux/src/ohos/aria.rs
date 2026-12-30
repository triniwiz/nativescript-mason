//! `aria-*` as ArkUI's accessibility attributes.

use super::{attr, NAMED_BY_CONTENT};
use crate::element::Element;
use gtk::platform::{reset, set_i32, set_string, set_u32, set_values};
use gtk::prelude::*;
use gtk::sys::*;
use std::cell::Cell;
use std::ffi::{c_char, c_void, CString};

const ROLES: [(&str, ArkUI_NodeType); 24] = [
    ("button", ARKUI_NODE_BUTTON),
    ("checkbox", ARKUI_NODE_CHECKBOX),
    ("combobox", ARKUI_NODE_TEXT_PICKER),
    ("figure", ARKUI_NODE_STACK),
    ("group", ARKUI_NODE_STACK),
    ("heading", ARKUI_NODE_TEXT),
    ("image", ARKUI_NODE_IMAGE),
    ("img", ARKUI_NODE_IMAGE),
    ("label", ARKUI_NODE_TEXT),
    ("link", ARKUI_NODE_BUTTON),
    ("list", ARKUI_NODE_LIST),
    ("listbox", ARKUI_NODE_LIST),
    ("listitem", ARKUI_NODE_LIST_ITEM),
    ("menuitem", ARKUI_NODE_BUTTON),
    ("option", ARKUI_NODE_LIST_ITEM),
    ("progressbar", ARKUI_NODE_PROGRESS),
    ("radio", ARKUI_NODE_RADIO),
    ("searchbox", ARKUI_NODE_TEXT_INPUT),
    ("slider", ARKUI_NODE_SLIDER),
    ("switch", ARKUI_NODE_TOGGLE),
    ("tab", ARKUI_NODE_BUTTON),
    ("text", ARKUI_NODE_TEXT),
    ("textbox", ARKUI_NODE_TEXT_INPUT),
    ("togglebutton", ARKUI_NODE_TOGGLE),
];

/// Those a screen reader's double tap clicks.
const CLICKED: [&str; 10] = [
    "button",
    "checkbox",
    "link",
    "menuitem",
    "option",
    "radio",
    "switch",
    "tab",
    "togglebutton",
    "treeitem",
];

const CLICKS_KEY: &str = "mason-aria-clicks";

type Announcer = extern "C" fn(text: *const c_char);

thread_local! {
    static ANNOUNCER: Cell<Option<Announcer>> = const { Cell::new(None) };
}

/// Called with what a live region reads out: ArkUI's C API can't.
pub fn set_announcer(announcer: Option<Announcer>) {
    ANNOUNCER.with(|a| a.set(announcer));
}

pub fn set_role(target: &gtk::Widget, role: &str) {
    let node = target.node();
    let words = || role.split_whitespace();
    match words().find_map(|word| ROLES.iter().find(|r| r.0 == word)) {
        Some((_, kind)) => {
            set_u32(node, NODE_ACCESSIBILITY_ROLE, &[*kind as u32]);
        }
        None => reset(node, NODE_ACCESSIBILITY_ROLE),
    }
    let is_one = words().any(|word| NAMED_BY_CONTENT.contains(&word));
    set_i32(node, NODE_ACCESSIBILITY_GROUP, &[is_one as i32]);
    if words().any(|word| CLICKED.contains(&word)) {
        take_clicks(target);
    }
}

fn take_clicks(target: &gtk::Widget) {
    unsafe {
        if target.data::<bool>(CLICKS_KEY).is_some() {
            return;
        }
        target.set_data(CLICKS_KEY, true);
    }
    set_u32(
        target.node(),
        NODE_ACCESSIBILITY_ACTIONS,
        &[ARKUI_ACCESSIBILITY_ACTION_CLICK as u32],
    );
    let weak = target.downgrade();
    target.on(NODE_ON_ACCESSIBILITY_ACTIONS, move |event| {
        if event.int(0) as u32 != ARKUI_ACCESSIBILITY_ACTION_CLICK as u32 {
            return;
        }
        let Some(target) = weak.upgrade() else { return };
        if let Some(el) = Element::from_widget(&target).or_else(|| Element::mason_parent(&target)) {
            crate::focus::activate(&el);
        }
    });
}

fn object(node: ArkUI_NodeHandle, attribute: ArkUI_NodeAttributeType, object: *mut c_void) {
    set_values(node, attribute, &[], None, object);
}

fn is_true(el: &Element, name: &str) -> bool {
    attr(el, name).is_some_and(|v| v != "false")
}

fn write_state(el: &Element, node: ArkUI_NodeHandle) {
    unsafe {
        let state = OH_ArkUI_AccessibilityState_Create();
        OH_ArkUI_AccessibilityState_SetDisabled(state, is_true(el, "aria-disabled") as i32);
        OH_ArkUI_AccessibilityState_SetSelected(state, is_true(el, "aria-selected") as i32);
        let is_checked = is_true(el, "aria-checked") || is_true(el, "aria-pressed");
        OH_ArkUI_AccessibilityState_SetCheckedState(state, is_checked as i32);
        object(node, NODE_ACCESSIBILITY_STATE, state as *mut c_void);
        OH_ArkUI_AccessibilityState_Dispose(state);
    }
}

fn write_value(el: &Element, node: ArkUI_NodeHandle) {
    let number = |name| {
        attr(el, name)
            .and_then(|v| v.trim().parse::<f64>().ok())
            .map(|v| v.round() as i32)
    };
    unsafe {
        let value = OH_ArkUI_AccessibilityValue_Create();
        if let Some(min) = number("aria-valuemin") {
            OH_ArkUI_AccessibilityValue_SetMin(value, min);
        }
        if let Some(max) = number("aria-valuemax") {
            OH_ArkUI_AccessibilityValue_SetMax(value, max);
        }
        if let Some(now) = number("aria-valuenow") {
            OH_ArkUI_AccessibilityValue_SetCurrent(value, now);
        }
        let text = attr(el, "aria-valuetext")
            .map(|t| CString::new(t.replace('\0', "")).unwrap_or_default());
        if let Some(text) = &text {
            OH_ArkUI_AccessibilityValue_SetText(value, text.as_ptr());
        }
        object(node, NODE_ACCESSIBILITY_VALUE, value as *mut c_void);
        OH_ArkUI_AccessibilityValue_Dispose(value);
    }
}

pub fn write(el: &Element, name: &str, text: &str) {
    let node = super::target(el).node();
    let string = |attribute| {
        if text.is_empty() {
            reset(node, attribute);
        } else {
            set_string(node, attribute, text);
        }
    };
    match name {
        "label" => string(NODE_ACCESSIBILITY_TEXT),
        "description" => string(NODE_ACCESSIBILITY_DESCRIPTION),
        "hidden" => {
            let mode = if text == "true" {
                ARKUI_ACCESSIBILITY_MODE_DISABLED_FOR_DESCENDANTS
            } else {
                ARKUI_ACCESSIBILITY_MODE_AUTO
            };
            set_i32(
                el.upcast_ref::<gtk::Widget>().node(),
                NODE_ACCESSIBILITY_MODE,
                &[mode as i32],
            );
        }
        "disabled" | "selected" | "checked" | "pressed" => write_state(el, node),
        "valuemin" | "valuemax" | "valuenow" | "valuetext" => write_value(el, node),
        _ => {}
    }
}

pub fn announce(_region: &Element, text: &str, _priority: i32) {
    let Some(announcer) = ANNOUNCER.with(Cell::get) else {
        return;
    };
    if let Ok(text) = CString::new(text) {
        announcer(text.as_ptr());
    }
}
