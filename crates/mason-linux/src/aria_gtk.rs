//! `aria-*` as GTK's accessible roles, properties, states and relations.

use super::target;
use crate::element::Element;
use gtk::glib;
use gtk::glib::translate::*;
use gtk::prelude::*;
use std::ffi::{c_char, c_int, c_void, CString};

// The bindings leave these out below GTK 4.10, but they are as old as 4.0.
extern "C" {
    fn gtk_accessible_update_property_value(
        el: *mut c_void,
        n: c_int,
        keys: *const c_int,
        values: *const GValue,
    );
    fn gtk_accessible_update_state_value(
        el: *mut c_void,
        n: c_int,
        keys: *const c_int,
        values: *const GValue,
    );
    fn gtk_accessible_update_relation_value(
        el: *mut c_void,
        n: c_int,
        keys: *const c_int,
        values: *const GValue,
    );
    fn gtk_accessible_property_init_value(key: c_int, value: *mut GValue);
    fn gtk_accessible_state_init_value(key: c_int, value: *mut GValue);
    fn gtk_accessible_relation_init_value(key: c_int, value: *mut GValue);
    fn gtk_accessible_reset_property(el: *mut c_void, key: c_int);
    fn gtk_accessible_reset_state(el: *mut c_void, key: c_int);
    fn gtk_accessible_reset_relation(el: *mut c_void, key: c_int);
}

type GValue = glib::gobject_ffi::GValue;
type Announce = unsafe extern "C" fn(*mut c_void, *const c_char, c_int);

/// GTK's names for its own values are ARIA's, with dashes in some: `text-box`, `value-now`.
fn by_name<T: StaticType>(name: &str) -> Option<i32> {
    let class = glib::EnumClass::with_type(T::static_type())?;
    let found = class
        .values()
        .iter()
        .find(|v| v.nick().chars().filter(|c| *c != '-').eq(name.chars()));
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
        "command" | "composite" | "input" | "landmark" | "range" | "section" | "sectionhead"
        | "select" | "structure" | "widget" | "window" => return None,
        other => other,
    };
    by_name::<gtk::AccessibleRole>(name)
}

pub fn set_role(target: &gtk::Widget, role: &str) {
    let known = role
        .split_whitespace()
        .find_map(gtk_role)
        .or_else(|| gtk_role("generic"));
    let Some(id) = known else { return };
    let mut value = glib::Value::from_type(gtk::AccessibleRole::static_type());
    unsafe { glib::gobject_ffi::g_value_set_enum(value.to_glib_none_mut().0, id) };
    target.set_property_from_value("accessible-role", &value);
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
            let Some(n) = word.or_else(|| number().map(|n| n as i32)) else {
                return false;
            };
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
    let property = by_name::<gtk::AccessibleProperty>(name).map(|k| {
        (
            k,
            gtk_accessible_property_init_value as _,
            gtk_accessible_update_property_value as _,
            gtk_accessible_reset_property as _,
        )
    });
    let state = || {
        by_name::<gtk::AccessibleState>(name).map(|k| {
            (
                k,
                gtk_accessible_state_init_value as _,
                gtk_accessible_update_state_value as _,
                gtk_accessible_reset_state as _,
            )
        })
    };
    let relation = || {
        by_name::<gtk::AccessibleRelation>(name).map(|k| {
            (
                k,
                gtk_accessible_relation_init_value as _,
                gtk_accessible_update_relation_value as _,
                gtk_accessible_reset_relation as _,
            )
        })
    };
    property.or_else(state).or_else(relation)
}

pub fn write(el: &Element, name: &str, text: &str) {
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

pub fn announce(region: &Element, text: &str, priority: c_int) {
    // GTK 4.14
    let sym = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"gtk_accessible_announce".as_ptr()) };
    if let (false, Ok(text)) = (sym.is_null(), CString::new(text)) {
        let announce = unsafe { std::mem::transmute::<*mut c_void, Announce>(sym) };
        unsafe { announce(region.as_ptr() as *mut c_void, text.as_ptr(), priority) };
    }
}
