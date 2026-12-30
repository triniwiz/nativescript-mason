//! `role` and `aria-*`, and the names elements get from what is in them.

#[cfg_attr(not(target_env = "ohos"), path = "aria_gtk.rs")]
#[cfg_attr(target_env = "ohos", path = "ohos/aria.rs")]
mod platform;

use crate::element::{Element, Kind, ROLE_SUMMARY};
use gtk::prelude::*;
use gtk::glib;
use gtk::subclass::prelude::*;
use std::cell::{Cell, RefCell};
use platform::write;
#[cfg(target_env = "ohos")]
pub use platform::set_announcer;
use std::ffi::c_int;

/// Roles that take their name from what's inside them.
const NAMED_BY_CONTENT: [&str; 19] = [
    "button",
    "cell",
    "checkbox",
    "columnheader",
    "gridcell",
    "heading",
    "link",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "radio",
    "row",
    "rowheader",
    "switch",
    "tab",
    "togglebutton",
    "tooltip",
    "treeitem",
];

#[derive(Default)]
pub struct AriaState {
    attrs: RefCell<Vec<(String, String)>>,
    /// The name last taken from the content.
    name: RefCell<String>,
}

thread_local! {
    static LIVE_REGIONS: Cell<bool> = const { Cell::new(false) };
}

fn state(el: &Element) -> &AriaState {
    &el.imp().aria
}

fn attr(el: &Element, name: &str) -> Option<String> {
    let attrs = state(el).attrs.borrow();
    attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone())
}

fn role_of(el: &Element) -> String {
    attr(el, "role").unwrap_or_else(|| match el.kind() {
        Kind::Button => "button".into(),
        Kind::Image => "img".into(),
        Kind::Li => "listitem".into(),
        Kind::Text if el.text_state().as_ref().is_some_and(|t| t.is_list_item) => "listitem".into(),
        Kind::Text => "label".into(),
        _ if el.role() == ROLE_SUMMARY => "button".into(),
        _ => "generic".into(),
    })
}

/// The widget that stands for the element: an input's control, not the box around it.
fn target(el: &Element) -> gtk::Widget {
    let control = el.input_state().as_ref().and_then(|s| s.control.borrow().clone());
    control.unwrap_or_else(|| el.clone().upcast())
}

pub fn apply_role(el: &Element) {
    if el.input_state().is_some() && attr(el, "role").is_none() {
        return;
    }
    let role = role_of(el);
    platform::set_role(&target(el), &role);
}

/// `value` is empty for an attribute that isn't set.
pub fn set(el: &Element, name: &str, value: &str) {
    {
        let mut attrs = state(el).attrs.borrow_mut();
        attrs.retain(|(n, _)| n != name);
        if !value.is_empty() {
            attrs.push((name.into(), value.into()));
        }
    }
    apply(el, name, value);
}

fn apply(el: &Element, name: &str, value: &str) {
    match name {
        "role" => {
            apply_role(el);
            content_changed(el);
        }
        "aria-label" => {
            write(el, "label", value);
            if value.is_empty() {
                state(el).name.borrow_mut().clear();
                rename(el);
            }
            content_changed(el);
        }
        "aria-hidden" => write(el, "hidden", if value == "true" || !el.is_mapped() { "true" } else { "false" }),
        "aria-live" => LIVE_REGIONS.with(|l| l.set(l.get() || !value.is_empty())),
        _ => write(el, name.strip_prefix("aria-").unwrap_or(name), value),
    }
    if matches!(name, "aria-description" | "aria-valuenow" | "aria-valuetext") {
        describe_value(el);
    }
    if matches!(attr(el, "role").as_deref(), Some("alert" | "status" | "log")) {
        LIVE_REGIONS.with(|l| l.set(true));
    }
}

/// GTK clears the hidden state at the end of mapping, after the signal.
pub fn mapped(el: &Element) {
    if attr(el, "aria-hidden").is_none_or(|v| v != "true") {
        return;
    }
    let el = el.downgrade();
    glib::idle_add_local_once(move || {
        if let Some(el) = el.upgrade() {
            if attr(&el, "aria-hidden").is_some_and(|v| v == "true") {
                write(&el, "hidden", "true");
            }
        }
    });
}

/// GTK tells assistive technology the value of its own ranges only, so it goes in the description.
fn describe_value(el: &Element) {
    let title = crate::hover::title(el).filter(|t| *t != name(el));
    let parts = [attr(el, "aria-valuetext").or_else(|| attr(el, "aria-valuenow")), attr(el, "aria-description").or(title)];
    write(el, "description", &parts.into_iter().flatten().collect::<Vec<_>>().join(", "));
}

/// A `title` names an element nothing else does, and describes any other.
pub fn title_changed(el: &Element) {
    rename(el);
    describe_value(el);
}

/// A recycling list's row, whose siblings aren't all there to count; an author's values win.
pub fn set_position(el: &Element, position: i32, count: i32) {
    for (name, value) in [("aria-posinset", position), ("aria-setsize", count)] {
        if attr(el, name).is_none() {
            let value = if value > 0 { value.to_string() } else { String::new() };
            write(el, &name[5..], &value);
        }
    }
}

/// After an input has made another control.
pub fn reapply(el: &Element) {
    let attrs = state(el).attrs.borrow().clone();
    for (name, value) in attrs {
        apply(el, &name, &value);
    }
}

fn own_text(el: &Element) -> Option<String> {
    let text = crate::text::laid_out(el)?;
    Some(text.chars().filter(|c| !matches!(c, '\u{FFFC}' | '\u{2064}' | '\u{200B}' | '\u{AD}')).collect())
}

fn text_of(widget: &gtk::Widget, out: &mut String) {
    if !widget.is_visible() {
        return;
    }
    let el = widget.downcast_ref::<Element>();
    let mut own = el.and_then(|el| attr(el, "aria-label"));
    if own.is_none() {
        own = el.filter(|el| !el.lays_out_children()).and_then(own_text);
    }
    if let Some(text) = own {
        out.push_str(&text);
        out.push(' ');
    }
    if el.is_some_and(|el| attr(el, "aria-label").is_some()) {
        return;
    }
    let mut child = widget.first_child();
    while let Some(c) = child {
        text_of(&c, out);
        child = c.next_sibling();
    }
}

fn rename(el: &Element) {
    if attr(el, "aria-label").is_some() {
        return;
    }
    let mut text = String::new();
    if el.kind().is_text() || named_by_content(el) {
        text_of(el.upcast_ref(), &mut text);
    }
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let title = crate::hover::title(el);
    if let (true, Some(title)) = (text.is_empty(), &title) {
        text.clone_from(title);
    }
    if *state(el).name.borrow() != text {
        write(el, "label", &text);
        state(el).name.replace(text);
        if title.is_some() {
            describe_value(el);
        }
    }
}

pub fn name(el: &Element) -> String {
    attr(el, "aria-label").unwrap_or_else(|| state(el).name.borrow().clone())
}

fn named_by_content(el: &Element) -> bool {
    NAMED_BY_CONTENT.contains(&role_of(el).as_str())
}

/// Names `el` and the ancestors named by their content again.
pub fn content_changed(el: &Element) {
    if el.kind().is_text() || named_by_content(el) {
        rename(el);
    }
    let mut at = Element::mason_parent(el.upcast_ref());
    while let Some(ancestor) = at {
        if named_by_content(&ancestor) {
            rename(&ancestor);
        }
        at = Element::mason_parent(ancestor.upcast_ref());
    }
}

pub fn text_changed(el: &Element) {
    let before = state(el).name.borrow().clone();
    content_changed(el);
    let changed = *state(el).name.borrow() != before;
    if changed && LIVE_REGIONS.with(|l| l.get()) {
        announce(el);
    }
}

/// The live region that reads out a change in `el`: its GTK priority, and whether all of it is read.
pub fn live_region(el: &Element) -> Option<(Element, c_int, bool)> {
    let mut at = Some(el.clone());
    while let Some(region) = at {
        let role = attr(&region, "role").unwrap_or_default();
        let live = attr(&region, "aria-live").or_else(|| match role.as_str() {
            "alert" => Some("assertive".into()),
            "status" | "log" => Some("polite".into()),
            _ => None,
        });
        let priority = match live.as_deref() {
            Some("assertive") => 2,
            Some("polite") => 1,
            Some(_) => return None,
            None => {
                at = Element::mason_parent(region.upcast_ref());
                continue;
            }
        };
        // What a region is created with is only read out by an alert.
        if region.width() == 0 && role != "alert" {
            return None;
        }
        let atomic = attr(&region, "aria-atomic").map_or(matches!(role.as_str(), "alert" | "status"), |a| a == "true");
        return Some((region, priority, atomic));
    }
    None
}

fn announce(el: &Element) {
    let Some((region, priority, atomic)) = live_region(el) else { return };
    let mut text = String::new();
    text_of(if atomic { region.upcast_ref() } else { el.upcast_ref() }, &mut text);
    platform::announce(&region, text.trim(), priority);
}
