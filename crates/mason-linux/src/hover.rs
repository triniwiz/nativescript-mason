//! CSS `cursor` and the `title` tooltip, inline text elements included.

use crate::element::Element;
use crate::text;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::{Cell, RefCell};

#[derive(Default)]
pub struct HoverState {
    cursor: RefCell<Option<String>>,
    title: RefCell<Option<String>>,
    /// Whether this text follows the pointer over the elements inside it.
    follows: Cell<bool>,
}

thread_local! {
    static USED: Cell<bool> = const { Cell::new(false) };
}

fn state(el: &Element) -> &HoverState {
    &el.imp().hover
}

fn cursor(el: &Element) -> Option<String> {
    state(el).cursor.borrow().clone()
}

pub fn has_cursor(el: &Element) -> bool {
    state(el).cursor.borrow().is_some()
}

pub fn title(el: &Element) -> Option<String> {
    state(el).title.borrow().clone()
}

/// A CSS keyword, or empty for an element that takes its parent's.
pub fn set_cursor(el: &Element, name: &str) {
    let name = Some(name).filter(|n| !n.is_empty()).map(|n| if n == "auto" { "default" } else { n }.to_string());
    state(el).cursor.replace(name.clone());
    USED.with(|u| u.set(true));
    el.set_cursor_from_name(name.as_deref());
    if let Some(control) = control(el) {
        cursor_of_fields(&control, name.as_deref());
    }
    follow_host(el);
}

pub fn set_title(el: &Element, text: &str) {
    let text = Some(text).filter(|t| !t.is_empty());
    state(el).title.replace(text.map(str::to_string));
    USED.with(|u| u.set(true));
    #[cfg(not(target_env = "ohos"))]
    {
        el.set_tooltip_text(text);
        if state(el).follows.get() {
            el.set_has_tooltip(true);
        }
    }
    crate::aria::title_changed(el);
    follow_host(el);
}

/// After an input has made another control.
pub fn reapply(el: &Element) {
    if let (Some(name), Some(control)) = (cursor(el), control(el)) {
        cursor_of_fields(&control, Some(&name));
    }
}

fn control(el: &Element) -> Option<gtk::Widget> {
    el.input_state().as_ref().and_then(|s| s.control.borrow().clone())
}

/// ArkUI's fields have a cursor of their own.
#[cfg(target_env = "ohos")]
fn cursor_of_fields(_widget: &gtk::Widget, _name: Option<&str>) {}

/// A text field has a cursor of its own, set again whenever its state changes.
#[cfg(not(target_env = "ohos"))]
fn cursor_of_fields(widget: &gtk::Widget, name: Option<&str>) {
    if widget.is::<gtk::Text>() || widget.is::<gtk::TextView>() {
        let first = widget.cursor().and_then(|c| c.name()).is_none_or(|n| n == "text");
        widget.set_cursor_from_name(name.or(Some("text")));
        if let (true, Some(_)) = (first, name) {
            widget.connect_state_flags_changed(|field, _| {
                let element = Element::mason_parent(field);
                field.set_cursor_from_name(element.and_then(|el| cursor(&el)).as_deref().or(Some("text")));
            });
        }
    }
    let mut child = widget.first_child();
    while let Some(c) = child {
        cursor_of_fields(&c, name);
        child = c.next_sibling();
    }
}

fn follow_host(el: &Element) {
    let host = text::top_host(el);
    if host != *el {
        follow(&host);
    }
}

/// After a paragraph's layout: whether anything drawn in it has a cursor or a title.
pub fn laid_out(host: &Element) {
    if !USED.with(|u| u.get()) || state(host).follows.get() {
        return;
    }
    let any = text::inline_elements(host).iter().any(|el| cursor(el).is_some() || title(el).is_some());
    if any {
        follow(host);
    }
}

fn follow(host: &Element) {
    if state(host).follows.replace(true) {
        return;
    }
    let motion = gtk::EventControllerMotion::new();
    let show = |motion: &gtk::EventControllerMotion, x: f64, y: f64| {
        if let Some(host) = motion.widget().and_downcast::<Element>() {
            let beam = || crate::selection::selectable(&text::hit_text(&host, x, y)).then(|| "text".to_string());
            host.set_cursor_from_name(nearest(&host, x, y, cursor).or_else(beam).as_deref());
        }
    };
    motion.connect_enter(show);
    motion.connect_motion(show);
    host.add_controller(motion);
    #[cfg(not(target_env = "ohos"))]
    show_titles(host);
}

#[cfg(not(target_env = "ohos"))]
fn show_titles(host: &Element) {
    host.set_has_tooltip(true);
    host.connect_query_tooltip(|host, x, y, keyboard, tooltip| {
        if keyboard {
            return false;
        }
        let Some(text) = nearest(host, x as f64, y as f64, title) else {
            return false;
        };
        tooltip.set_text(Some(&text));
        true
    });
}

/// What the innermost element at a point has, up to and including the host.
fn nearest(host: &Element, x: f64, y: f64, get: fn(&Element) -> Option<String>) -> Option<String> {
    let mut at = text::hit_text(host, x, y);
    loop {
        if let Some(found) = get(&at) {
            return Some(found);
        }
        if at == *host {
            return None;
        }
        let up = at.text_state().as_ref().and_then(|t| t.host.upgrade())?;
        at = up;
    }
}

#[cfg(test)]
pub fn at(host: &Element, x: f64, y: f64) -> (Option<String>, Option<String>) {
    (nearest(host, x, y, cursor), nearest(host, x, y, title))
}

pub fn follows(host: &Element) -> bool {
    state(host).follows.get()
}
