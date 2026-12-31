//! What the script calls on HarmonyOS only: ArkUI has no main loop, main window or references to share.

use crate::element::Element;
use crate::ffi::string;
use gtk::glib;
use gtk::glib::translate::*;
use gtk::platform::{set_density, set_wake, WakeCallback};
use gtk::Window;
use std::ffi::{c_char, c_void};

type W = *mut gtk::ffi::GtkWidget;

/// `wake` asks for a call of [`mason_ohos_run`]; `resize` for a new layout of a widget the app holds.
#[no_mangle]
pub extern "C" fn mason_ohos_start(
    wake: Option<WakeCallback>,
    resize: Option<extern "C" fn(W)>,
    cursor: Option<gtk::CursorHandler>,
) {
    set_wake(wake);
    gtk::set_resize_handler(resize);
    gtk::set_cursor_handler(cursor);
    crate::ffi::mason_gtk_init();
}

#[no_mangle]
pub extern "C" fn mason_ohos_set_window(density: f32, width: f32, height: f32) {
    set_density(density);
    Window::main().set_size(width, height);
}

#[no_mangle]
pub extern "C" fn mason_ohos_set_active(on: bool) {
    Window::main().set_active(on);
    gtk::flush();
}

#[no_mangle]
pub extern "C" fn mason_ohos_run(kind: i32) {
    gtk::run(kind);
}

#[no_mangle]
pub unsafe extern "C" fn mason_ohos_layout(widget: W, width: f32, height: f32) {
    if !widget.is_null() {
        let widget: gtk::Widget = from_glib_none(widget);
        gtk::layout_top(&widget, width, height);
    }
}

#[no_mangle]
pub extern "C" fn mason_ohos_hold(object: *mut c_void) {
    glib::hold(object as usize);
}

#[no_mangle]
pub extern "C" fn mason_ohos_release(object: *mut c_void) {
    glib::release(object as usize);
}

/// A new view of the app has this node, or its view is gone.
#[no_mangle]
pub extern "C" fn mason_ohos_set_view(node: *mut c_void, exists: bool) {
    gtk::set_view(node as usize, exists);
}

#[no_mangle]
pub extern "C" fn mason_ohos_set_announcer(announcer: Option<extern "C" fn(*const c_char)>) {
    crate::aria::set_announcer(announcer);
}

#[no_mangle]
pub extern "C" fn mason_ohos_set_file_picker(
    picker: Option<extern "C" fn(*mut c_void, bool, *const c_char)>,
) {
    crate::input::set_file_picker(picker);
}

#[no_mangle]
pub unsafe extern "C" fn mason_ohos_set_system_backdrop(el: W, on: bool) {
    use gtk::prelude::*;
    if let Some(el) = Element::from_ptr(el) {
        el.css().system_backdrop = on;
        el.queue_draw();
    }
}

/// `flags` are those of `parseTouchAction`.
#[no_mangle]
pub unsafe extern "C" fn mason_ohos_set_touch_action(el: W, flags: i32) {
    if let Some(el) = Element::from_ptr(el) {
        el.set_touch_action(flags);
    }
}

/// The files chosen for an input, a path on each line.
#[no_mangle]
pub unsafe extern "C" fn mason_ohos_input_set_files(el: W, paths: *const c_char) {
    if let Some(el) = Element::from_ptr(el) {
        crate::input::set_files(&el, &string(paths));
    }
}
