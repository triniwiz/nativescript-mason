//! `role` and `aria-*` as GTK's accessible roles, properties, states and relations.

use crate::element::{Element, Kind, ROLE_SUMMARY};
use gtk::glib::translate::*;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_int, c_void, CString};

// The bindings leave these out below GTK 4.10, but they are as old as 4.0.
extern "C" {
    fn gtk_accessible_update_property_value(el: *mut c_void, n: c_int, keys: *const c_int, values: *const GValue);
    fn gtk_accessible_update_state_value(el: *mut c_void, n: c_int, keys: *const c_int, values: *const GValue);
    fn gtk_accessible_update_relation_value(el: *mut c_void, n: c_int, keys: *const c_int, values: *const GValue);
    fn gtk_accessible_property_init_value(key: c_int, value: *mut GValue);
    fn gtk_accessible_state_init_value(key: c_int, value: *mut GValue);
    fn gtk_accessible_relation_init_value(key: c_int, value: *mut GValue);
    fn gtk_accessible_reset_property(el: *mut c_void, key: c_int);
    fn gtk_accessible_reset_state(el: *mut c_void, key: c_int);
    fn gtk_accessible_reset_relation(el: *mut c_void, key: c_int);
}

type GValue = glib::gobject_ffi::GValue;
type Announce = unsafe extern "C" fn(*mut c_void, *const c_char, c_int);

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

/// GTK's names for its own values are ARIA's, with dashes in some: `text-box`, `value-now`.
fn by_name<T: StaticType>(name: &str) -> Option<i32> {
    let class = glib::EnumClass::with_type(T::static_type())?;
    let found = class.values().iter().find(|v| v.nick().chars().filter(|c| *c != '-').eq(name.chars()));
    found.map(|v| v.value())
}

fn gtk_role(role: &str) -> Option<i32> {
    let name = match role {
        "image" => "img",
        "complementary" | "contentinfo" => "region",
        "figure" => "group",
        "directory" => "list",
        "text" => "label",
        "none" => "presentation",
        "command" | "composite" | "input" | "landmark" | "range" | "section" | "sectionhead" | "select" | "structure" | "widget" | "window" => return None,
        other => other,
    };
    by_name::<gtk::AccessibleRole>(name)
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
    let known = role.split_whitespace().find_map(gtk_role).or_else(|| gtk_role("generic"));
    let Some(id) = known else { return };
    let mut value = glib::Value::from_type(gtk::AccessibleRole::static_type());
    unsafe { glib::gobject_ffi::g_value_set_enum(value.to_glib_none_mut().0, id) };
    target(el).set_property_from_value("accessible-role", &value);
}

fn parse(value: &mut glib::Value, text: &str) -> bool {
    use glib::gobject_ffi::*;
    let kind = value.type_();
    let on = text != "false";
    let raw = value.to_glib_none_mut().0;
    let number = || text.trim().parse::<f64>().ok().filter(|n| n.is_finite());
    let word = match text {
        "false" => Some(0),
        "true" => Some(1),
        "mixed" | "grammar" => Some(2),
        "spelling" => Some(3),
        "horizontal" => Some(0),
        "vertical" => Some(1),
        _ => None,
    };
    unsafe {
        if kind == glib::Type::STRING {
            let text = CString::new(text.replace('\0', "")).unwrap_or_default();
            g_value_set_string(raw, text.as_ptr());
        } else if kind == glib::Type::BOOL {
            g_value_set_boolean(raw, on as i32);
        } else if kind == glib::Type::F64 {
            let Some(n) = number() else { return false };
            g_value_set_double(raw, n);
        } else if kind == glib::Type::I32 {
            let Some(n) = word.or_else(|| number().map(|n| n as i32)) else { return false };
            g_value_set_int(raw, n);
        } else if kind.is_a(glib::Type::ENUM) {
            // GTK describes these as enums and reads them as integers
            let Some(n) = word else { return false };
            *value = n.to_value();
        } else {
            return false;
        }
    }
    true
}

type Slot = (
    i32,
    unsafe extern "C" fn(c_int, *mut GValue),
    unsafe extern "C" fn(*mut c_void, c_int, *const c_int, *const GValue),
    unsafe extern "C" fn(*mut c_void, c_int),
);

fn slot(name: &str) -> Option<Slot> {
    let property = by_name::<gtk::AccessibleProperty>(name)
        .map(|k| (k, gtk_accessible_property_init_value as _, gtk_accessible_update_property_value as _, gtk_accessible_reset_property as _));
    let state = || {
        by_name::<gtk::AccessibleState>(name)
            .map(|k| (k, gtk_accessible_state_init_value as _, gtk_accessible_update_state_value as _, gtk_accessible_reset_state as _))
    };
    let relation = || {
        by_name::<gtk::AccessibleRelation>(name)
            .map(|k| (k, gtk_accessible_relation_init_value as _, gtk_accessible_update_relation_value as _, gtk_accessible_reset_relation as _))
    };
    property.or_else(state).or_else(relation)
}

fn write(el: &Element, name: &str, text: &str) {
    let Some((key, init, update, reset)) = slot(name) else {
        return;
    };
    let target = target(el);
    let raw = target.as_ptr() as *mut c_void;
    unsafe {
        let mut value = glib::Value::uninitialized();
        init(key, value.to_glib_none_mut().0);
        if !text.is_empty() && parse(&mut value, text) {
            update(raw, 1, &key, value.to_glib_none().0);
        } else {
            reset(raw, key);
        }
    }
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
    // GTK 4.14
    let sym = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"gtk_accessible_announce".as_ptr()) };
    if let (false, Ok(text)) = (sym.is_null(), CString::new(text.trim())) {
        let announce = unsafe { std::mem::transmute::<*mut c_void, Announce>(sym) };
        unsafe { announce(region.as_ptr() as *mut c_void, text.as_ptr(), priority) };
    }
}
