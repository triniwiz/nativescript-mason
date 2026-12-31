//! `<details>` / `<summary>`: a closed details lays out only its summary.

use crate::element::{Element, Kind, ROLE_DETAILS, ROLE_SUMMARY};
use crate::events::{self, EventInit};
use gtk::glib;
use gtk::prelude::*;
use mason_core::style::{StateKeys, StyleKeys};
use std::cell::Cell;

pub(crate) const HIDDEN_KEY: &str = "mason-details-hidden";

thread_local! {
    static CLICK_PREVENTED: Cell<bool> = const { Cell::new(false) };
}

/// A listener called `preventDefault()` on the current click, so the summary under it won't toggle.
pub fn click_prevented() {
    CLICK_PREVENTED.with(|p| p.set(true));
}

fn summary_of(details: &Element) -> Option<gtk::Widget> {
    let mut child = details.first_child();
    while let Some(c) = child {
        let view = c
            .downcast_ref::<Element>()
            .cloned()
            .or_else(|| crate::element::scroll_content(&c));
        if view.is_some_and(|v| v.role() == ROLE_SUMMARY) {
            return Some(c);
        }
        child = c.next_sibling();
    }
    None
}

pub fn first_text(summary: &Element) -> Option<Element> {
    std::iter::successors(summary.first_child(), |c| c.next_sibling())
        .filter_map(|c| c.downcast::<Element>().ok())
        .find(|c| c.kind().is_text())
}

/// The disclosure triangle drawn before `text`, which a summary's first text has.
pub fn marker(text: &Element) -> Option<&'static str> {
    let summary = Element::mason_parent(text.upcast_ref()).filter(|p| p.role() == ROLE_SUMMARY)?;
    let style = summary.style();
    if style.u8(StyleKeys::LIST_STYLE_TYPE_STATE) != 0 && style.u8(StyleKeys::LIST_STYLE_TYPE) == 0 {
        return None;
    }
    first_text(&summary).filter(|first| first == text)?;
    Some(if details_of(&summary).is_some_and(|d| d.open()) { "▾" } else { "▸" })
}

fn refresh_marker(summary: &Element) {
    if let Some(text) = first_text(summary) {
        crate::text::request_rebuild(&text);
    }
}

fn hide_closed_content(details: &Element) {
    let closed = details.role() == ROLE_DETAILS && !details.open();
    let summary = if details.role() == ROLE_DETAILS {
        summary_of(details)
    } else {
        None
    };
    let mut child = details.first_child();
    while let Some(c) = child {
        child = c.next_sibling();
        if crate::element::is_internal(&c) {
            continue;
        }
        let hidden_here = unsafe { c.data::<bool>(HIDDEN_KEY).is_some() };
        let hidden_by_input = unsafe { c.data::<bool>(crate::input::HIDDEN_KEY).is_some() };
        let hide = closed && Some(&c) != summary.as_ref();
        if hide && (c.is_visible() || hidden_by_input) {
            if c.is_visible() {
                c.set_visible(false);
            }
            unsafe { c.set_data(HIDDEN_KEY, true) };
        } else if !hide && hidden_here {
            unsafe {
                let _ = c.steal_data::<bool>(HIDDEN_KEY);
            }
            if !hidden_by_input {
                c.set_visible(true);
            }
        }
    }
    details.mark_children_dirty();
}

pub fn role_changed(el: &Element) {
    if el.role() == ROLE_SUMMARY && unsafe { el.data::<bool>("mason-summary").is_none() } {
        unsafe { el.set_data("mason-summary", true) };
        let gesture = gtk::GestureClick::new();
        gesture.connect_pressed(|_, _, _, _| CLICK_PREVENTED.with(|p| p.set(false)));
        let weak = el.downgrade();
        gesture.connect_released(move |_, n, _, _| {
            if n != 1 {
                return;
            }
            // Listeners of the elements around it hear the click after this.
            let weak = weak.clone();
            glib::idle_add_local_full(glib::Priority::HIGH, move || {
                if let Some(summary) = weak.upgrade().filter(|_| !CLICK_PREVENTED.with(Cell::get)) {
                    activate(&summary);
                }
                glib::ControlFlow::Break
            });
        });
        el.add_controller(gesture);
    }
    crate::focus::sync(el);
    crate::aria::apply_role(el);
    hide_closed_content(el);
    expanded_changed(el);
    refresh_marker(el);
}

pub fn open_changed(el: &Element) {
    hide_closed_content(el);
    if let Some(summary) = summary_of(el).and_then(|s| s.downcast::<Element>().ok()) {
        refresh_marker(&summary);
    }
    expanded_changed(el);
}

fn expanded_changed(details: &Element) {
    let summary = summary_of(details).and_then(|w| w.downcast::<Element>().ok());
    if let Some(summary) = summary {
        crate::aria::set(&summary, "aria-expanded", if details.open() { "true" } else { "false" });
    }
}

pub fn details_of(summary: &Element) -> Option<Element> {
    if summary.role() != ROLE_SUMMARY {
        return None;
    }
    let mut parent = summary.parent();
    if parent
        .as_ref()
        .is_some_and(|p| p.is::<gtk::Viewport>() || p.is::<gtk::ScrolledWindow>())
    {
        parent = parent.and_then(|p| p.parent());
    }
    parent
        .and_then(|p| p.downcast::<Element>().ok())
        .filter(|d| d.role() == ROLE_DETAILS)
}

pub fn activate(summary: &Element) {
    let Some(details) = details_of(summary) else {
        return;
    };
    let open = !details.open();
    details.set_open(open);
    events::dispatch(
        &details,
        EventInit {
            kind: "toggle".into(),
            data: if open { "open".into() } else { "closed".into() },
            ..Default::default()
        },
    );
}

pub fn child_added(el: &Element) {
    if el.role() == ROLE_DETAILS {
        hide_closed_content(el);
        expanded_changed(el);
    } else if el.role() == ROLE_SUMMARY {
        refresh_marker(el);
    }
}

pub fn style_synced(el: &Element, dirty: u128) {
    let is_marked = el.role() == ROLE_SUMMARY || el.kind() == Kind::Li;
    if is_marked && dirty & (StateKeys::LIST_STYLE_TYPE.bits() | StateKeys::LIST_STYLE_POSITION.bits()) != 0 {
        refresh_marker(el);
    }
}
