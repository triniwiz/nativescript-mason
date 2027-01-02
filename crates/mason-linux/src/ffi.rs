//! The C ABI the JS facade (native.linux.ts) calls through generated metadata.

use crate::content;
use crate::css;
use crate::element::{dirty_mask, foreign_leaf, Element, Kind};
use crate::engine::{self, mason};
use crate::events;
use crate::textnode::TextNode;
use gtk::glib::translate::*;
use gtk::prelude::*;
use gtk::{ffi as gffi, glib};
use mason_c::{CMason, CMasonNode};
use mason_core::style::StyleKeys;
use std::cell::{Cell, RefCell};
use std::ffi::{c_char, CStr, CString};

type W = *mut gffi::GtkWidget;

thread_local! {
    static RETURNED: RefCell<CString> = RefCell::new(CString::default());
}

pub(crate) unsafe fn string(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

/// Valid until the next string returned from here.
fn ret(value: String) -> *const c_char {
    RETURNED.with(|r| {
        *r.borrow_mut() = CString::new(value.replace('\0', "")).unwrap_or_default();
        r.borrow().as_ptr()
    })
}

unsafe fn widget(p: W) -> Option<gtk::Widget> {
    (!p.is_null()).then(|| from_glib_none(p))
}

unsafe fn element(p: W) -> Option<Element> {
    Element::from_ptr(p)
}

fn node_ptr(node: mason_core::NodeRef) -> CMasonNode {
    CMasonNode::from_ref(node)
}

fn mason_ptr() -> *mut CMason {
    mason() as *mut mason_core::Mason as *mut CMason
}

/// Adopts GTK once the app (core) has initialized it.
#[cfg(not(target_env = "ohos"))]
#[no_mangle]
pub extern "C" fn mason_gtk_init() -> bool {
    if !gtk::is_initialized() && unsafe { gffi::gtk_is_initialized() } != 0 {
        unsafe { gtk::set_initialized() };
    }
    let ready = gtk::is_initialized();
    if ready {
        crate::fonts::watch();
    }
    ready
}

#[no_mangle]
pub extern "C" fn mason_gtk_scratch() -> *mut f32 {
    crate::element::scratch_ptr()
}

#[no_mangle]
pub extern "C" fn mason_gtk_style_size() -> i32 {
    mason_core::style::arena::STYLE_BUFFER_SIZE as i32
}

#[no_mangle]
pub extern "C" fn mason_gtk_get_preflight() -> bool {
    mason_c::mason_get_preflight()
}

#[no_mangle]
pub extern "C" fn mason_gtk_set_preflight(enabled: bool) {
    mason_c::mason_set_preflight(mason_ptr(), enabled);
}

#[no_mangle]
pub extern "C" fn mason_gtk_set_foreign_measure(cb: Option<crate::element::ForeignMeasure>) {
    crate::element::set_foreign_measure(cb);
}

#[no_mangle]
pub extern "C" fn mason_gtk_set_foreign_layout(cb: Option<crate::element::ForeignLayout>) {
    crate::element::set_foreign_layout(cb);
}

#[no_mangle]
pub extern "C" fn mason_gtk_set_event_dispatcher(cb: Option<events::Dispatcher>) {
    events::set_dispatcher(cb);
}

#[no_mangle]
pub extern "C" fn mason_gtk_set_url_loader(cb: Option<crate::image::UrlLoader>) {
    crate::image::set_loader(cb);
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_texture_loaded(url: *const c_char, data: *const u8, len: usize) {
    let bytes = if data.is_null() {
        &[][..]
    } else {
        std::slice::from_raw_parts(data, len)
    };
    crate::image::texture_loaded(&string(url), bytes);
}

#[no_mangle]
pub extern "C" fn mason_gtk_element_new(kind: i32) -> W {
    mason_gtk_init();
    let el = Element::new(Kind::from_i32(kind));
    el.upcast::<gtk::Widget>().into_glib_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_element_kind(el: W) -> i32 {
    element(el).map_or(-1, |e| e.kind() as i32)
}

#[cfg(target_env = "ohos")]
#[no_mangle]
pub extern "C" fn mason_gtk_init() -> bool {
    crate::fonts::watch();
    true
}

#[cfg(target_env = "ohos")]
fn new_scroller(content: &gtk::Widget) -> gtk::ScrolledWindow {
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_child(Some(content));
    if let Some(el) = content.downcast_ref::<Element>() {
        let content = el.downgrade();
        scrolled.set_may_pan(move |window, x, y| {
            content.upgrade().is_none_or(|el| crate::scroll::touch_axes(window.upcast_ref(), &el, x, y).1)
        });
    }
    scrolled
}

#[cfg(not(target_env = "ohos"))]
fn new_scroller(content: &gtk::Widget) -> gtk::ScrolledWindow {
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_propagate_natural_height(false);
    scrolled.set_child(Some(content));
    // Mason reports sizes as natural ones (minimum 0), so the viewport must scroll by those.
    // Horizontally it doesn't scroll: a natural width (max-content) wider than the window
    // would be allocated anyway and clipped, instead of the content fitting the window.
    if let Some(viewport) = scrolled
        .child()
        .and_then(|c| c.downcast::<gtk::Viewport>().ok())
    {
        viewport.set_vscroll_policy(gtk::ScrollablePolicy::Natural);
        viewport.set_hscroll_policy(gtk::ScrollablePolicy::Minimum);
    }
    scrolled
}

pub(crate) fn create_scroll_window(content: &gtk::Widget) -> gtk::ScrolledWindow {
    let scrolled = new_scroller(content);
    if let Some(el) = content.downcast_ref::<Element>() {
        crate::scroll::watch_wheel(&scrolled, el);
    }
    let (weak, page) = (content.downgrade(), Cell::new(0.0));
    scrolled.vadjustment().connect_changed(move |a| {
        if let Some(content) = weak.upgrade().filter(|_| page.replace(a.page_size()) != a.page_size()) {
            content.queue_allocate();
        }
    });
    let weak = content.downgrade();
    scrolled.vadjustment().connect_value_changed(move |_| {
        if let Some(content) = weak.upgrade() {
            content.queue_draw();
            if let Some(el) = content.downcast_ref::<Element>() {
                crate::positioning::window_scrolled(el);
            }
            if let Some(el) = content.downcast_ref::<Element>().filter(|el| !el.motion().1) {
                crate::scroll::settle_when_idle(el);
            }
        }
    });
    scrolled
}

/// A vertical scroller around a Mason element.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_scroll_new(content: W) -> W {
    mason_gtk_init();
    let Some(content) = widget(content) else {
        return std::ptr::null_mut();
    };
    create_scroll_window(&content).upcast::<gtk::Widget>().into_glib_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_style_values(el: W) -> *mut u8 {
    let Some(el) = element(el) else {
        return std::ptr::null_mut();
    };
    engine::style_mut(&el.node()).as_mut_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_foreign_style_values(w: W) -> *mut u8 {
    let Some(w) = widget(w) else {
        return std::ptr::null_mut();
    };
    engine::style_mut(&foreign_leaf(&w)).as_mut_ptr()
}

/// The shared default style bytes (read-only use).
#[no_mangle]
pub extern "C" fn mason_gtk_default_style() -> *mut u8 {
    mason_c::mason_default_style_ptr(mason_ptr())
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_sync_style(el: W, d0: i32, d1: i32, d2: i32, d3: i32) {
    if let Some(el) = element(el) {
        el.style_synced(dirty_mask(d0, d1, d2, d3));
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_sync_foreign_style(w: W, d0: i32, d1: i32, d2: i32, d3: i32) {
    let Some(w) = widget(w) else { return };
    if dirty_mask(d0, d1, d2, d3) & crate::element::LAYOUT_KEYS == 0 {
        return;
    }
    let leaf = foreign_leaf(&w);
    mason().mark_dirty(leaf.id());
    content::foreign_synced(&w);
    if let Some(parent) = Element::mason_parent(&w) {
        parent.invalidate_layout();
    }
}

/// Inserts `child` at `index` among the element's children (-1 appends).
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_reparent_child(parent: W, child: W, index: i32) {
    let (Some(parent), Some(child)) = (element(parent), widget(child)) else {
        return;
    };
    parent.insert_child(&child, index);
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_remove_child(parent: W, child: W) {
    let (Some(parent), Some(child)) = (element(parent), widget(child)) else {
        return;
    };
    if parent.kind().is_text() && crate::text::has_inline_box(&parent, &child) {
        crate::text::remove_inline_box(&parent, &child);
    } else {
        parent.remove_child(&child);
    }
}

unsafe fn object(p: *mut glib::gobject_ffi::GObject) -> Option<glib::Object> {
    (!p.is_null()).then(|| from_glib_none(p))
}

/// Inserts a text node or widget at `index` among an element's children (-1 appends). Inline ones
/// share a text, as CSS lays them out; every change is applied together before the next layout.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_insert_content(
    el: W,
    item: *mut glib::gobject_ffi::GObject,
    index: i32,
) {
    if let (Some(el), Some(item)) = (element(el), object(item)) {
        content::insert(&el, &item, index);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_remove_content(el: W, item: *mut glib::gobject_ffi::GObject) {
    if let (Some(el), Some(item)) = (element(el), object(item)) {
        content::remove(&el, &item);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_clear_content(el: W) {
    if let Some(el) = element(el) {
        content::clear(&el);
    }
}

#[no_mangle]
pub extern "C" fn mason_gtk_flush_content() {
    content::flush();
}

/// Percentage width / height of a non-Mason child, as a 0-1 fraction (NaN clears).
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_set_percent_size(w: W, horizontal: bool, fraction: f32) {
    let Some(w) = widget(w) else { return };
    let leaf = foreign_leaf(&w);
    let style = engine::style_mut(&leaf);
    let (ty, val) = if horizontal {
        (StyleKeys::WIDTH_TYPE, StyleKeys::WIDTH_VALUE)
    } else {
        (StyleKeys::HEIGHT_TYPE, StyleKeys::HEIGHT_VALUE)
    };
    if fraction.is_nan() {
        style[ty as usize] = 0;
    } else {
        style[ty as usize] = 2;
        style[val as usize..val as usize + 4].copy_from_slice(&fraction.to_le_bytes());
    }
    mason().mark_dirty(leaf.id());
    if let Some(parent) = Element::mason_parent(&w) {
        parent.invalidate_layout();
    }
}

/// A widget Mason sized may want another size.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_invalidate_foreign(w: W) {
    let Some(w) = widget(w) else { return };
    if let Some(parent) = Element::mason_parent(&w) {
        mason().mark_dirty(foreign_leaf(&w).id());
        parent.invalidate_layout();
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_invalidate(el: W) {
    if let Some(el) = element(el) {
        el.invalidate_layout();
    }
}

/// Measures for NativeScript specs; the size goes to scratch[0..2].
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_measure(el: W, width_spec: i32, height_spec: i32) {
    let Some(el) = element(el) else { return };
    let (w, h) = el.measure_specs(width_spec, height_spec);
    crate::element::SCRATCH.with(|s| {
        let mut s = s.borrow_mut();
        s[0] = w;
        s[1] = h;
    });
}

/// The element's border box from its last layout into scratch[0..4] (x, y, w, h).
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_layout(el: W) {
    let Some(el) = element(el) else { return };
    let l = engine::layout(el.node().id());
    crate::element::SCRATCH.with(|s| {
        let mut s = s.borrow_mut();
        s[0] = l.location.x;
        s[1] = l.location.y;
        s[2] = l.size.width;
        s[3] = l.size.height;
        s[4] = l.margin.top;
        s[5] = l.margin.right;
        s[6] = l.margin.bottom;
        s[7] = l.margin.left;
    });
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_print_tree(el: W) {
    if let Some(el) = element(el) {
        mason().print_tree(el.node().id());
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_add_event_listener(el: W, kind: *const c_char) -> i32 {
    element(el).map_or(0, |e| events::add_listener(&e, &string(kind)))
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_remove_event_listener(
    el: W,
    kind: *const c_char,
    id: i32,
) -> bool {
    element(el).is_some_and(|e| events::remove_listener(&e, &string(kind), id))
}

/// CSS `pointer-events`: 0 auto, 1 none.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_set_pointer_events(el: W, value: i32) {
    if let Some(el) = element(el) {
        el.set_pointer_events(value);
    }
}

/// CSS `user-select`: 0 auto, 1 none, 2 text, 3 all.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_set_user_select(el: W, value: i32) {
    if let Some(el) = element(el) {
        crate::selection::set_user_select(&el, value);
    }
}

#[no_mangle]
pub extern "C" fn mason_gtk_selection_text() -> *const c_char {
    ret(crate::selection::selected_text())
}

/// x, y, width and height of each box of the selection in its window, space separated.
#[no_mangle]
pub extern "C" fn mason_gtk_selection_rects() -> *const c_char {
    joined(crate::selection::rects().iter().flat_map(|r| [r.x(), r.y(), r.width(), r.height()]))
}

/// Selects everything in an element; null drops the selection.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_select(el: W) {
    match widget(el) {
        Some(el) => crate::selection::select_element(&el),
        None => crate::selection::clear(),
    }
}

/// `tabindex`; INT32_MIN for an element without one.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_set_tab_index(el: W, value: i32) {
    if let Some(el) = element(el) {
        crate::focus::set_tab_index(&el, value);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_set_aria(el: W, name: *const c_char, value: *const c_char) {
    if let Some(el) = element(el) {
        crate::aria::set(&el, &string(name), &string(value));
    }
}

/// CSS `cursor`; empty for an element that takes its parent's.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_set_cursor(el: W, name: *const c_char) {
    if let Some(el) = element(el) {
        crate::hover::set_cursor(&el, &string(name));
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_set_title(el: W, text: *const c_char) {
    if let Some(el) = element(el) {
        crate::hover::set_title(&el, &string(text));
    }
}

/// Raises `mason:viewport` after the next layout even if nothing it reports changes.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_request_viewport(el: W) {
    if let Some(el) = element(el) {
        crate::viewport::request(&el);
    }
}

/// A row's 1-based position in a recycling list and the list's length; 0 clears them.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_set_list_position(el: W, position: i32, count: i32) {
    let Some(el) = element(el) else { return };
    if el.list_position().replace(position) != position {
        el.queue_draw();
    }
    crate::aria::set_position(&el, position, count);
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_focus(el: W) -> bool {
    element(el).is_some_and(|el| crate::focus::focus(&el))
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_blur(el: W) {
    if let Some(el) = element(el) {
        crate::focus::blur(&el);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_is_focus_visible(el: W) -> bool {
    element(el).is_some_and(|el| crate::focus::is_visible(&el))
}

/// The ring drawn around an element while its focus is visible; off when it styles focus itself.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_set_focus_ring(el: W, on: bool) {
    if let Some(el) = element(el) {
        crate::focus::set_ring(&el, on);
    }
}

/// Pointer capture: op 0 sets it (false for a pointer that isn't down), 1 releases it, 2 asks.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_pointer_capture(el: W, pointer_id: i32, op: i32) -> bool {
    let Some(el) = element(el) else {
        return false;
    };
    match op {
        0 => crate::pointer::set_capture(&el, pointer_id),
        1 => {
            crate::pointer::release_capture(&el, pointer_id);
            true
        }
        _ => crate::pointer::has_capture(&el, pointer_id),
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_element_from_point(el: W, x: f32, y: f32) -> W {
    let Some(el) = element(el) else {
        return std::ptr::null_mut();
    };
    events::element_at(el.upcast_ref(), x as f64, y as f64)
        .map_or(std::ptr::null_mut(), |hit| hit.upcast_ref::<gtk::Widget>().as_ptr())
}

/// Event fields: 0 type, 1 data, 2 inputType, 3 key, 4 files ("\n"-joined), 5 pointerType, 6 code.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_event_string(
    ev: *mut glib::gobject_ffi::GObject,
    which: i32,
) -> *const c_char {
    let ev: glib::Object = from_glib_none(ev);
    let Ok(ev) = ev.downcast::<events::Event>() else {
        return ret(String::new());
    };
    let init = ev.init();
    ret(match which {
        0 => init.kind.clone(),
        1 => init.data.clone(),
        2 => init.input_type.clone(),
        3 => init.key.clone(),
        5 => init.pointer_type.clone(),
        6 => init.code.clone(),
        _ => init.files.join("\n"),
    })
}

/// Event numbers: 0 bubbles, 1 cancelable, 2 time, 3 defaultPrevented, 4 propagationStopped,
/// 5 immediatePropagationStopped, 6 repeat, 7 ctrl, 8 shift, 9 alt, 10 meta, 11 x, 12 y, 13 button;
/// pointer events: 14 pointerId, 15 isPrimary, 16 clientX, 17 clientY, 18 offsetX, 19 offsetY,
/// 20 movementX, 21 movementY, 22 buttons, 23 pressure, 24 width, 25 height; 26 isComposing.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_event_number(
    ev: *mut glib::gobject_ffi::GObject,
    which: i32,
) -> f64 {
    let ev: glib::Object = from_glib_none(ev);
    let Ok(ev) = ev.downcast::<events::Event>() else {
        return 0.0;
    };
    let b = |v: bool| if v { 1.0 } else { 0.0 };
    let init = ev.init();
    match which {
        0 => b(init.bubbles),
        1 => b(init.cancelable),
        2 => ev.time(),
        3 => b(ev.default_prevented()),
        4 => b(ev.propagation_stopped()),
        5 => b(ev.immediate_stopped()),
        6 => b(init.repeat),
        7 => b(init.ctrl),
        8 => b(init.shift),
        9 => b(init.alt),
        10 => b(init.meta),
        11 => init.x,
        12 => init.y,
        13 => init.button as f64,
        14 => init.pointer_id as f64,
        15 => b(init.is_primary),
        16 => init.client_x,
        17 => init.client_y,
        18 => init.offset_x,
        19 => init.offset_y,
        20 => init.movement_x,
        21 => init.movement_y,
        22 => init.buttons as f64,
        23 => init.pressure,
        24 => init.width,
        25 => init.height,
        26 => b(init.composing),
        _ => 0.0,
    }
}

/// 0 target, 1 currentTarget, 2 relatedTarget.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_event_target(
    ev: *mut glib::gobject_ffi::GObject,
    which: i32,
) -> W {
    let ev: glib::Object = from_glib_none(ev);
    let Ok(ev) = ev.downcast::<events::Event>() else {
        return std::ptr::null_mut();
    };
    let target = match which {
        0 => ev.target(),
        2 => crate::pointer::related_target(&ev),
        _ => ev.current_target(),
    };
    target.map_or(std::ptr::null_mut(), |t| {
        t.upcast_ref::<gtk::Widget>().as_ptr()
    })
}

/// 0 preventDefault, 1 stopPropagation, 2 stopImmediatePropagation.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_event_call(ev: *mut glib::gobject_ffi::GObject, which: i32) {
    let ev: glib::Object = from_glib_none(ev);
    let Ok(ev) = ev.downcast::<events::Event>() else {
        return;
    };
    match which {
        0 => ev.prevent_default(),
        1 => ev.stop_propagation(),
        _ => ev.stop_immediate(),
    }
}

fn scroller_of(el: &Element) -> Option<gtk::ScrolledWindow> {
    let mut cur = el.parent();
    for _ in 0..2 {
        let w = cur?;
        if let Ok(s) = w.clone().downcast::<gtk::ScrolledWindow>() {
            return Some(s);
        }
        cur = w.parent();
    }
    None
}

fn joined(values: impl IntoIterator<Item = f32>) -> *const c_char {
    let values: Vec<String> = values.into_iter().map(|v| v.to_string()).collect();
    ret(values.join(" "))
}

/// x, y, width and height of each box of an element in its window, space separated.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_client_rects(el: W) -> *const c_char {
    let rects = widget(el).map_or_else(Vec::new, |w| crate::geometry::client_rects(&w));
    joined(rects.iter().flat_map(|r| [r.x(), r.y(), r.width(), r.height()]))
}

/// left, top, width, height, borders and paddings; see `geometry::offset_box`.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_offset_box(el: W, ancestor: W) -> *const c_char {
    let ancestor = widget(ancestor);
    widget(el).map_or(ret(String::new()), |w| joined(crate::geometry::offset_box(&w, ancestor.as_ref())))
}

/// 0 scrollLeft, 1 scrollTop, 2 scrollWidth, 3 scrollHeight, 4 clientWidth, 5 clientHeight.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_scroll_metric(el: W, which: i32) -> f64 {
    let Some(el) = element(el) else { return 0.0 };
    el.flush_layout();
    if crate::scroll::active(&el) && crate::scroll::window_of(&el).is_none() {
        let (x, y) = crate::scroll::offset(&el);
        let (cw, ch) = crate::scroll::client_size(&el);
        let (mx, my) = crate::scroll::max_offset(&el);
        return match which {
            0 => crate::scroll::web_left(&el, x as f64, false),
            1 => y as f64,
            2 => cw + mx,
            3 => ch + my,
            4 => cw,
            _ => ch,
        };
    }
    let scroller = scroller_of(&el);
    let (h, v) = scroller.as_ref().map_or((None, None), |s| {
        (Some(s.hadjustment()), Some(s.vadjustment()))
    });
    let (ew, eh) = el.scroll_extent();
    let (bw, bh) = el.layout_size();
    match which {
        0 => crate::scroll::web_left(&el, crate::scroll::range(&el).0 .0, false),
        1 => v.map_or(0.0, |a| a.value()),
        2 => ew as f64,
        3 => eh as f64,
        4 => h.map_or(bw as f64, |a| a.page_size()),
        _ => v.map_or(bh as f64, |a| a.page_size()),
    }
}

/// NaN keeps an axis.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_scroll_to(el: W, left: f64, top: f64, smooth: bool) {
    let Some(el) = element(el) else { return };
    scroll_element(&el, left, top, smooth, false);
}

/// A `scrollBy`, given where it ends: it snaps in its own direction.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_scroll_relative(el: W, left: f64, top: f64, smooth: bool) {
    let Some(el) = element(el) else { return };
    scroll_element(&el, left, top, smooth, true);
}

fn scroll_element(el: &Element, left: f64, top: f64, smooth: bool, relative: bool) {
    if crate::scroll::active(el) || crate::scroll::window_of(el).is_some() {
        el.flush_layout();
        let left = crate::scroll::web_left(el, left, true);
        crate::scroll::web_scroll_to(el, left, top, smooth, relative);
    }
}

/// block / inline: 0 start, 1 center, 2 end, 3 nearest.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_scroll_into_view(el: W, block: i32, inline: i32, smooth: bool) {
    let Some(el) = element(el) else { return };
    el.flush_layout();
    crate::scroll::into_view(&el, block, inline, smooth);
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_set_role(el: W, role: i32) {
    if let Some(el) = element(el) {
        el.set_role(role);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_role(el: W) -> i32 {
    element(el).map_or(0, |e| e.role())
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_set_open(el: W, open: bool) {
    if let Some(el) = element(el) {
        el.set_open(open);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_open(el: W) -> bool {
    element(el).is_some_and(|e| e.open())
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_details(el: W) -> W {
    element(el)
        .and_then(|e| crate::details::details_of(&e))
        .map_or(std::ptr::null_mut(), |d| {
            d.upcast_ref::<gtk::Widget>().as_ptr()
        })
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_list_set_ordered(el: W, ordered: bool) {
    if let Some(el) = element(el) {
        el.set_list_ordered(ordered);
        el.queue_draw();
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_list_ordered(el: W) -> bool {
    element(el).is_some_and(|e| e.list_ordered())
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn mason_gtk_update_grid(
    el: W,
    auto_rows: *const c_char,
    auto_columns: *const c_char,
    column: *const c_char,
    column_start: *const c_char,
    column_end: *const c_char,
    row: *const c_char,
    row_start: *const c_char,
    row_end: *const c_char,
    template_rows: *const c_char,
    template_columns: *const c_char,
    area: *const c_char,
    template_areas: *const c_char,
) {
    let Some(el) = element(el) else { return };
    let mut node = node_ptr(el.node());
    mason_c::style::mason_style_update_non_buffer_data(
        mason_ptr(),
        &mut node,
        auto_rows,
        auto_columns,
        column,
        column_start,
        column_end,
        row,
        row_start,
        row_end,
        template_rows,
        template_columns,
        area,
        template_areas,
    );
    el.invalidate_layout();
}

/// 0 area, 1 templateAreas, 2 autoRows, 3 autoColumns, 4 column, 5 columnStart, 6 columnEnd,
/// 7 row, 8 rowStart, 9 rowEnd, 10 templateRows, 11 templateColumns.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_grid_css(el: W, which: i32) -> *const c_char {
    use mason_c::style::*;
    let Some(el) = element(el) else {
        return ret(String::new());
    };
    let mut node = node_ptr(el.node());
    let m = mason_ptr();
    let n: *mut CMasonNode = &mut node;
    let raw = match which {
        0 => mason_style_get_grid_area_css(m, n),
        1 => mason_style_get_grid_template_areas_css(m, n),
        2 => mason_style_get_grid_auto_rows_css(m, n),
        3 => mason_style_get_grid_auto_columns_css(m, n),
        4 => mason_style_get_grid_column_css(m, n),
        5 => mason_style_get_grid_column_start_css(m, n),
        6 => mason_style_get_grid_column_end_css(m, n),
        7 => mason_style_get_grid_row_css(m, n),
        8 => mason_style_get_grid_row_start_css(m, n),
        9 => mason_style_get_grid_row_end_css(m, n),
        10 => mason_style_get_grid_template_rows_css(m, n),
        _ => mason_style_get_grid_template_columns_css(m, n),
    };
    if raw.is_null() {
        return ret(String::new());
    }
    let value = CString::from_raw(raw).to_string_lossy().into_owned();
    ret(value)
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_set_content(el: W, value: *const c_char) {
    if let Some(el) = element(el) {
        crate::text::set_content(&el, &string(value));
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_content(el: W) -> *const c_char {
    content::flush();
    ret(element(el)
        .map(|e| crate::text::content(&e))
        .unwrap_or_default())
}

/// Font families of a Text, Input or TextArea, or of the text directly inside a container.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_set_font_family(el: W, family: *const c_char) {
    let Some(el) = element(el) else { return };
    let family = string(family);
    if el.input_state().is_some() {
        crate::input::set_font_family(&el, &family);
        return;
    }
    if el.kind().is_text() {
        crate::text::set_font_family(&el, &family);
    }
    content::set_font_family(&el, &family);
}

unsafe fn text_node(p: *mut glib::gobject_ffi::GObject) -> Option<TextNode> {
    if p.is_null() {
        return None;
    }
    let o: glib::Object = from_glib_none(p);
    o.downcast::<TextNode>().ok()
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_set_run(
    el: W,
    run: *mut glib::gobject_ffi::GObject,
    index: i32,
) {
    if let (Some(el), Some(run)) = (element(el), text_node(run)) {
        crate::text::set_run(&el, &run, index);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_remove_run(el: W, run: *mut glib::gobject_ffi::GObject) {
    if let (Some(el), Some(run)) = (element(el), text_node(run)) {
        crate::text::remove_run(&el, &run);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_clear_runs(el: W) {
    if let Some(el) = element(el) {
        crate::text::clear_runs(&el);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_set_inline_text(el: W, child: W, index: i32) {
    if let (Some(el), Some(child)) = (element(el), element(child)) {
        crate::text::set_inline_text(&el, &child, index);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_remove_inline_text(el: W, child: W) {
    if let (Some(el), Some(child)) = (element(el), element(child)) {
        crate::text::remove_inline_text(&el, &child);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_set_inline_box(el: W, child: W, index: i32) {
    if let (Some(el), Some(child)) = (element(el), widget(child)) {
        crate::text::set_inline_box(&el, &child, index);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_remove_inline_box(el: W, child: W) {
    if let (Some(el), Some(child)) = (element(el), widget(child)) {
        crate::text::remove_inline_box(&el, &child);
    }
}

/// 0 anonymous, 1 link, 2 list item, 3 dims when pressed, 4 button (read-only).
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_set_flag(el: W, which: i32, value: bool) {
    let Some(el) = element(el) else { return };
    {
        let mut guard = el.text_state_mut();
        let Some(s) = guard.as_mut() else { return };
        match which {
            0 => s.is_anonymous = value,
            1 => s.is_link = value,
            2 => s.is_list_item = value,
            3 => s.dims_when_pressed = value,
            _ => {}
        }
    }
    if which == 2 {
        crate::aria::apply_role(&el);
    }
    el.queue_draw();
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_flag(el: W, which: i32) -> bool {
    let Some(el) = element(el) else { return false };
    let guard = el.text_state();
    let Some(s) = guard.as_ref() else {
        return false;
    };
    match which {
        0 => s.is_anonymous,
        1 => s.is_link,
        2 => s.is_list_item,
        3 => s.dims_when_pressed,
        _ => s.is_button,
    }
}

/// `box-shadow` (or with `text`, `text-shadow`) as written, resolved for drawing.
pub(crate) fn resolve_shadows_str(
    el: &Element,
    value: &str,
    text: bool,
    current_color: u32,
    em: f32,
    rem: f32,
) -> Vec<css::Shadow> {
    use mason_core::css::filter::LengthBasis;
    use mason_core::css::shadow::{parse_shadows, resolve_shadows};
    let viewport = el.root().map_or((0.0, 0.0), |r| (r.width() as f32, r.height() as f32));
    let basis = LengthBasis { em, rem, viewport };
    parse_shadows(value, text)
        .map(|s| resolve_shadows(&s, &basis, current_color))
        .unwrap_or_default()
        .into_iter()
        .filter(|s| s.argb >> 24 != 0)
        .map(|s| css::Shadow { inset: s.inset, dx: s.x, dy: s.y, blur: s.blur, spread: s.spread, argb: s.argb })
        .collect()
}

pub(crate) fn apply_text_shadow(el: &Element, value: &str, current_color: u32, em: f32, rem: f32) {
    let shadows = resolve_shadows_str(el, value, true, current_color, em, rem);
    let own = !shadows.is_empty() || value.trim() == "none";
    el.css().text_shadows = own.then_some(shadows);
    crate::text::text_shadow_changed(el);
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_set_shadow(el: W, value: *const c_char, current_color: u32, em: f32, rem: f32) {
    if let Some(el) = element(el) {
        apply_text_shadow(&el, &string(value), current_color, em, rem);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_set_feature_settings(el: W, value: *const c_char) {
    let Some(el) = element(el) else { return };
    let value = string(value);
    let features = if value.trim() == "normal" {
        String::new()
    } else {
        value.replace('"', "").replace('\'', "")
    };
    if let Some(s) = el.text_state_mut().as_mut() {
        s.feature_settings = features;
    }
    crate::text::request_rebuild(&el);
}

#[no_mangle]
pub extern "C" fn mason_gtk_text_node_new() -> *mut glib::gobject_ffi::GObject {
    TextNode::new().upcast::<glib::Object>().into_glib_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_node_set_data(
    run: *mut glib::gobject_ffi::GObject,
    data: *const c_char,
) {
    if let Some(run) = text_node(run) {
        run.set_data(&string(data));
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_node_data(
    run: *mut glib::gobject_ffi::GObject,
) -> *const c_char {
    ret(text_node(run).map(|r| r.data()).unwrap_or_default())
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_text_node_set_break(
    run: *mut glib::gobject_ffi::GObject,
    value: bool,
) {
    if let Some(run) = text_node(run) {
        run.set_break(value);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_image_set_source(el: W, src: *const c_char) {
    if let Some(el) = element(el) {
        crate::image::set_source(&el, &string(src));
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_image_source(el: W) -> *const c_char {
    ret(element(el)
        .map(|e| crate::image::source(&e))
        .unwrap_or_default())
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_set_type(el: W, kind: i32) {
    if let Some(el) = element(el) {
        crate::input::set_kind(&el, kind);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_type(el: W) -> i32 {
    element(el).map_or(0, |e| crate::input::kind(&e))
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_set_value(el: W, value: *const c_char) {
    if let Some(el) = element(el) {
        crate::input::set_value(&el, &string(value));
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_value(el: W) -> *const c_char {
    ret(element(el)
        .map(|e| crate::input::value(&e))
        .unwrap_or_default())
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_set_placeholder(el: W, value: *const c_char) {
    if let Some(el) = element(el) {
        crate::input::set_placeholder(&el, &string(value));
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_placeholder(el: W) -> *const c_char {
    ret(element(el)
        .map(|e| crate::input::placeholder(&e))
        .unwrap_or_default())
}

/// 0 checked, 1 appearance none, 2 multiple, 3 read only.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_set_flag(el: W, which: i32, value: bool) {
    let Some(el) = element(el) else { return };
    match which {
        0 => crate::input::set_checked(&el, value),
        1 => crate::input::set_appearance_none(&el, value),
        3 => crate::input::set_read_only(&el, value),
        _ => {
            if let Some(s) = el.input_state().as_ref() {
                s.multiple.set(value);
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_flag(el: W, which: i32) -> bool {
    let Some(el) = element(el) else { return false };
    let guard = el.input_state();
    let Some(s) = guard.as_ref() else {
        return false;
    };
    match which {
        0 => s.checked.get(),
        1 => s.appearance_none.get(),
        3 => s.read_only.get(),
        _ => s.multiple.get(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_set_accept(el: W, value: *const c_char) {
    if let Some(el) = element(el) {
        if let Some(s) = el.input_state().as_ref() {
            s.accept.replace(string(value));
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_set_bounds(
    el: W,
    min: *const c_char,
    max: *const c_char,
    step: *const c_char,
) {
    if let Some(el) = element(el) {
        crate::input::set_bounds(&el, &string(min), &string(max), &string(step));
    }
}

/// The lines of a `<select>`, split by U+001E: flags (`g` title, `i` in a group, `d` disabled), U+001F, label.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_set_options(el: W, value: *const c_char) {
    if let Some(el) = element(el) {
        crate::input::set_options(&el, &string(value));
    }
}

/// Toggles a check box or opens a picker, as a click does.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_activate(el: W) {
    if let Some(el) = element(el) {
        crate::input::activate(&el);
    }
}

/// 0 rows, 1 cols, 2 maxLength, 3 selected index.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_set_int(el: W, which: i32, value: i32) {
    if let Some(el) = element(el) {
        if which == 3 {
            return crate::input::set_selected(&el, value);
        }
        crate::input::set_int(
            &el,
            ["rows", "cols", "max"][which.clamp(0, 2) as usize],
            value,
        );
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_int(el: W, which: i32) -> i32 {
    let Some(el) = element(el) else { return 0 };
    match which {
        4 => return crate::input::selection(&el).0,
        5 => return crate::input::selection(&el).1,
        _ => {}
    }
    let guard = el.input_state();
    let Some(s) = guard.as_ref() else { return 0 };
    match which {
        0 => s.rows.get(),
        1 => s.cols.get(),
        3 => s.selected.get(),
        _ => s.max_length.get(),
    }
}

/// Selects from `start` to `end`, in UTF-16 units.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_select(el: W, start: i32, end: i32) {
    if let Some(el) = element(el) {
        crate::input::select(&el, start, end);
    }
}

/// `argb` >> 24 == 0 with `clear` resets it.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_set_placeholder_color(el: W, argb: u32, clear: bool) {
    if let Some(el) = element(el) {
        crate::input::set_placeholder_color(&el, (!clear).then_some(argb));
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_input_focus(el: W) {
    if let Some(el) = element(el) {
        crate::input::focus(&el);
    }
}

fn css_changed(el: &Element, layout: bool) {
    if layout {
        if let Some(p) = el.parent() {
            p.queue_allocate();
        }
    }
    el.queue_draw();
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_clear_background(el: W) {
    if let Some(el) = element(el) {
        el.css().brush = None;
        css_changed(&el, false);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_linear_gradient(
    el: W,
    angle: f64,
    corner_x: i32,
    corner_y: i32,
    stops: *const c_char,
    _interpolation: *const c_char,
) {
    let Some(el) = element(el) else { return };
    let corner = (corner_x != 0 || corner_y != 0).then_some((corner_x as f32, corner_y as f32));
    el.css().brush = Some(css::Image::Linear {
        angle: angle as f32,
        corner,
        stops: css::parse_stops(&string(stops)),
        lengths: Default::default(),
        repeating: false,
    });
    css_changed(&el, false);
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_radial_gradient(
    el: W,
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    stops: *const c_char,
    _interpolation: *const c_char,
) {
    let Some(el) = element(el) else { return };
    el.css().brush = Some(css::Image::Radial {
        center: (cx as f32, cy as f32),
        radius: (rx as f32, ry as f32),
        stops: css::parse_stops(&string(stops)),
        lengths: Default::default(),
        repeating: false,
    });
    css_changed(&el, false);
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_background_image(
    el: W,
    src: *const c_char,
    fit: i32,
    align_x: i32,
    align_y: i32,
) {
    let Some(el) = element(el) else { return };
    {
        let mut c = el.css();
        c.brush = Some(css::Image::Url { src: string(src) });
        c.brush_fit = fit;
        c.brush_align = (align_x, align_y);
    }
    css_changed(&el, false);
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_set_app_folder(path: *const c_char) {
    crate::background::set_app_folder(&string(path));
}

/// A `StyleWrite` property parsed into the element's style buffer, or with
/// `foreign` a plain widget's; false when the value is invalid. `currentColor` is the element's color.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_apply_style(
    w: W,
    foreign: bool,
    property: u32,
    value: *const c_char,
    em: f32,
    rem: f32,
) -> bool {
    use mason_core::css::box_values::BoxBasis;
    use mason_core::css::style_write::apply;
    use mason_core::css::filter::LengthBasis;
    let css = string(value);
    let (buf, viewport) = if foreign {
        let Some(w) = widget(w) else { return false };
        (engine::style_mut(&foreign_leaf(&w)), (0.0, 0.0))
    } else {
        let Some(el) = element(w) else { return false };
        // The viewport only for viewport units: the root lookup walks the tree.
        let viewport = if css.contains('v') { el.root().map_or((0.0, 0.0), |r| (r.width() as f32, r.height() as f32)) } else { (0.0, 0.0) };
        (engine::style_mut(&el.node()), viewport)
    };
    // GTK lengths are logical pixels, so CSS px are not scaled.
    let basis = BoxBasis { lengths: LengthBasis { em, rem, viewport }, scale: 1.0 };
    // currentColor is the element's own color, as TS reads it.
    let at = mason_core::style::StyleKeys::FONT_COLOR as usize;
    let current = buf.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
    apply(property as u8, &css, &basis, if current == 0 { 0xff00_0000 } else { current }, buf)
}

/// An inline style attribute written into the element's style buffer by mason-core. Returns the
/// committed state as four comma-separated words, a group separator (U+001D), then the
/// declarations it doesn't store as `name US value RS ...`. Valid until the next returned string.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_apply_declarations(w: W, block: *const c_char, em: f32, rem: f32) -> *const c_char {
    use mason_core::css::box_values::BoxBasis;
    use mason_core::css::declarations::{apply_block, join};
    use mason_core::css::filter::LengthBasis;
    let css = string(block);
    // Empty when `w` isn't a Mason element: the caller applies the block itself.
    let Some(el) = element(w) else { return ret(String::new()) };
    let viewport = if css.contains('v') { el.root().map_or((0.0, 0.0), |r| (r.width() as f32, r.height() as f32)) } else { (0.0, 0.0) };
    let buf = engine::style_mut(&el.node());
    let at = StyleKeys::FONT_COLOR as usize;
    let current = buf.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
    // GTK lengths are logical pixels, so CSS px are not scaled.
    let basis = BoxBasis { lengths: LengthBasis { em, rem, viewport }, scale: 1.0 };
    let applied = apply_block(&css, &basis, if current == 0 { 0xff00_0000 } else { current }, buf);
    let s = applied.state;
    ret(format!("{},{},{},{}\u{1d}{}", s as u32, (s >> 32) as u32, (s >> 64) as u32, (s >> 96) as u32, join(&applied.rest)))
}

pub(crate) fn apply_background_prop(
    el: &Element,
    prop: mason_core::css::background::BgProperty,
    value: &str,
) -> Option<(u32, u32)> {
    use mason_core::css::buffer_keys::header;
    let id = el.node_id()?;
    let engine = crate::engine::mason();
    let buffer = engine.set_background(id, prop, value)?;
    let mut bg = None;
    engine.with_style(id, |style| bg = style.background().cloned());
    let viewport = el.root().map_or((0.0, 0.0), |r| (r.width() as f32, r.height() as f32));
    {
        let mut c = el.css();
        c.brush = None;
        c.layers = crate::background::layers(&bg.unwrap_or_default(), viewport);
    }
    css_changed(el, false);
    let read_u32 = |at: usize| -> u32 {
        buffer
            .get(at..at + 4)
            .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    Some((read_u32(header::COLOR_FLAGS), read_u32(header::COLOR)))
}

pub(crate) fn apply_box_shadow(el: &Element, value: &str, current_color: u32, em: f32, rem: f32) {
    el.css().shadows = resolve_shadows_str(el, value, false, current_color, em, rem);
    css_changed(el, false);
}

pub(crate) fn apply_filter(
    el: &Element,
    value: &str,
    backdrop: bool,
    current_color: u32,
    em: f32,
    rem: f32,
) {
    use mason_core::css::filter::{filter_steps, parse_filter, FilterStep, LengthBasis};
    let viewport = el.root().map_or((0.0, 0.0), |r| (r.width() as f32, r.height() as f32));
    let basis = LengthBasis { em, rem, viewport };
    let filters: Vec<css::Filter> = parse_filter(value)
        .map(|fns| filter_steps(&fns, &basis, current_color))
        .unwrap_or_default()
        .into_iter()
        .map(|s| match s {
            FilterStep::Matrix(m) => css::Filter::Matrix(m),
            FilterStep::Blur(sigma) => css::Filter::Blur(sigma),
            FilterStep::Shadow { dx, dy, sigma, argb } => css::Filter::DropShadow { dx, dy, sigma, argb },
        })
        .collect();
    if backdrop {
        crate::backdrop::register(el, !filters.is_empty());
        el.css().backdrop = filters;
    } else {
        el.css().filters = filters;
    }
    css_changed(el, false);
}

pub(crate) fn apply_transform(el: &Element, value: &str, width: f64, height: f64, em: f32, rem: f32) {
    use mason_core::css::filter::LengthBasis;
    use mason_core::css::transform::{affine, parse_transform};
    let viewport = el.root().map_or((0.0, 0.0), |r| (r.width() as f32, r.height() as f32));
    let basis = LengthBasis { em, rem, viewport };
    let functions = parse_transform(value).unwrap_or_default();
    {
        let mut css = el.css();
        css.matrix = (!functions.is_empty())
            .then(|| affine(&functions, &basis, (width as f32, height as f32)).map(f64::from));
        css.functions = functions;
        css.basis = Some(basis);
    }
    crate::space::set_transform(el, value, basis);
    css_changed(el, true);
}

/// -1 when invalid, else the shorthand colour: `1 << 32 | argb`, `2 << 32` for currentColor, 0 for none.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_set_background(el: W, property: u32, value: *const c_char) -> f64 {
    use mason_core::css::background::BgProperty;
    use mason_core::css::buffer_keys::color_flag;
    let Some(el) = element(el) else { return -1.0 };
    let Some(prop) = BgProperty::from_u8(property as u8) else { return -1.0 };
    let Some((flags, color)) = apply_background_prop(&el, prop, &string(value)) else { return -1.0 };
    let packed: i64 = if flags & color_flag::SET as u32 == 0 {
        0
    } else if flags & color_flag::CURRENT_COLOR as u32 != 0 {
        2 << 32
    } else {
        (1 << 32) | color as i64
    };
    packed as f64
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_set_box_shadow(el: W, value: *const c_char, current_color: u32, em: f32, rem: f32) {
    let Some(el) = element(el) else { return };
    apply_box_shadow(&el, &string(value), current_color, em, rem);
}

/// The filter as written; lengths resolve against `em` and `rem`, drop-shadows default to `current_color`.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_set_filter(
    el: W,
    value: *const c_char,
    backdrop: bool,
    current_color: u32,
    em: f32,
    rem: f32,
) {
    let Some(el) = element(el) else { return };
    apply_filter(&el, &string(value), backdrop, current_color, em, rem);
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_set_mask(el: W, which: i32, spec: *const c_char) {
    let Some(el) = element(el) else { return };
    let viewport = el.root().map_or((0.0, 0.0), |r| (r.width() as f32, r.height() as f32));
    if which == 0 {
        el.css().mask = crate::mask::parse_mask(&string(spec), viewport);
    } else {
        el.css().border_image = crate::mask::parse_border_image(&string(spec), viewport);
    }
    css_changed(&el, false);
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn mason_gtk_css_set_transforms(
    el: W,
    sx: f64,
    sy: f64,
    angle: f64,
    tx: f64,
    ty: f64,
    ox: f64,
    oy: f64,
) {
    let Some(el) = element(el) else { return };
    el.css().transforms = Some(css::Transforms {
        scale: (sx, sy),
        angle,
        translate: (tx, ty),
        origin: (ox, oy),
    });
    css_changed(&el, true);
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_apply_transform(
    el: W,
    m11: f64,
    m12: f64,
    m21: f64,
    m22: f64,
    dx: f64,
    dy: f64,
) {
    let Some(el) = element(el) else { return };
    {
        let mut css = el.css();
        css.matrix = Some([m11, m12, m21, m22, dx, dy]);
        css.basis = None;
    }
    css_changed(&el, true);
}

/// A CSS transform as written, for a `width` x `height` box; lengths resolve against `em` and `rem`.
#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_set_transform(el: W, value: *const c_char, width: f64, height: f64, em: f32, rem: f32) {
    let Some(el) = element(el) else { return };
    apply_transform(&el, &string(value), width, height, em, rem);
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_clear_transform(el: W) {
    let Some(el) = element(el) else { return };
    el.css().matrix = None;
    let none = mason_core::css::filter::LengthBasis { em: 0.0, rem: 0.0, viewport: (0.0, 0.0) };
    crate::space::set_transform(&el, "", none);
    css_changed(&el, true);
}

#[no_mangle]
pub unsafe extern "C" fn mason_gtk_css_set_transform_origin(el: W, x: f64, y: f64) {
    let Some(el) = element(el) else { return };
    el.css().matrix_origin = (x, y);
    css_changed(&el, true);
}

#[cfg(not(target_env = "ohos"))]
#[link(name = "fontconfig")]
extern "C" {
    fn FcConfigGetCurrent() -> *mut std::ffi::c_void;
    fn FcConfigAppFontAddDir(config: *mut std::ffi::c_void, dir: *const c_char) -> i32;
}

#[cfg(not(target_env = "ohos"))]
#[link(name = "pangoft2-1.0")]
extern "C" {
    fn pango_fc_font_map_config_changed(fontmap: *mut std::ffi::c_void);
}

#[cfg(not(target_env = "ohos"))]
#[link(name = "pangocairo-1.0")]
extern "C" {
    fn pango_cairo_font_map_get_default() -> *mut std::ffi::c_void;
}

/// Makes the fonts in `dir` (the app's fonts folder) resolvable by family name.
#[no_mangle]
#[cfg(target_env = "ohos")]
pub unsafe extern "C" fn mason_gtk_register_fonts(dir: *const c_char) -> bool {
    crate::fonts::add_folder(&string(dir))
}

/// Makes the fonts in `dir` (the app's fonts folder) resolvable by family name.
#[no_mangle]
#[cfg(not(target_env = "ohos"))]
pub unsafe extern "C" fn mason_gtk_register_fonts(dir: *const c_char) -> bool {
    if dir.is_null() || FcConfigAppFontAddDir(FcConfigGetCurrent(), dir) == 0 {
        return false;
    }
    let fontmap = pango_cairo_font_map_get_default();
    if !fontmap.is_null() {
        pango_fc_font_map_config_changed(fontmap);
    }
    true
}

/// Fonts were added outside font-manager (fontconfig): every text lays out again.
#[no_mangle]
pub extern "C" fn mason_gtk_fonts_changed() {
    relayout_text();
}

pub fn relayout_text() {
    fn walk(widget: &gtk::Widget) {
        if let Some(el) = widget.downcast_ref::<Element>() {
            if el.kind().is_text() {
                crate::text::request_rebuild(el);
            } else if el.input_state().is_some() {
                el.invalidate_layout();
            }
        }
        let mut child = widget.first_child();
        while let Some(c) = child {
            walk(&c);
            child = c.next_sibling();
        }
    }
    for window in gtk::Window::list_toplevels() {
        walk(&window);
    }
}

// ---------------------------------------------------------------------------
// MASON_BATCH_PROTOCOL v1 C FFI exports
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "C" fn mason_linux_batch_version() -> u32 {
    mason_core::batch::MASON_BATCH_VERSION as u32
}

#[no_mangle]
pub extern "C" fn mason_linux_batch_new() -> *mut crate::batch::BatchContext {
    if !mason_gtk_init() {
        return std::ptr::null_mut();
    }
    Box::into_raw(Box::new(crate::batch::BatchContext::new()))
}

#[no_mangle]
pub unsafe extern "C" fn mason_linux_batch_destroy(ctx: *mut crate::batch::BatchContext) {
    if !ctx.is_null() {
        drop(Box::from_raw(ctx));
    }
}

#[no_mangle]
pub unsafe extern "C" fn mason_linux_batch_exec(
    ctx: *mut crate::batch::BatchContext,
    cmd_ptr: *const u8,
    cmd_len: usize,
    str_ptr: *const u8,
    str_len: usize,
) -> i32 {
    if ctx.is_null()
        || cmd_len > isize::MAX as usize
        || str_len > isize::MAX as usize
        || (cmd_len > 0 && cmd_ptr.is_null())
        || (str_len > 0 && str_ptr.is_null())
        || !mason_gtk_init()
    {
        return -1;
    }
    let cmds = if cmd_len == 0 {
        &[][..]
    } else {
        std::slice::from_raw_parts(cmd_ptr, cmd_len)
    };
    let strings = if str_len == 0 {
        &[][..]
    } else {
        std::slice::from_raw_parts(str_ptr, str_len)
    };
    (*ctx).exec(cmds, strings)
}

#[no_mangle]
pub unsafe extern "C" fn mason_linux_batch_widget(
    ctx: *mut crate::batch::BatchContext,
    node_id: u32,
) -> W {
    if ctx.is_null() {
        return std::ptr::null_mut();
    }
    (*ctx)
        .widget(node_id)
        .map_or(std::ptr::null_mut(), |w| w.as_ptr())
}

#[no_mangle]
pub unsafe extern "C" fn mason_linux_batch_register_foreign(
    ctx: *mut crate::batch::BatchContext,
    node_id: u32,
    w: W,
) -> bool {
    if ctx.is_null() {
        return false;
    }
    let Some(w) = widget(w) else {
        return false;
    };
    (*ctx).register_foreign(node_id, w);
    true
}

#[no_mangle]
pub unsafe extern "C" fn mason_linux_batch_get_rect(
    ctx: *mut crate::batch::BatchContext,
    node_id: u32,
    out_xywh4: *mut f32,
) -> bool {
    if ctx.is_null() || out_xywh4.is_null() {
        return false;
    }
    let Some(rect) = (*ctx).get_rect(node_id) else {
        return false;
    };
    std::ptr::copy_nonoverlapping(rect.as_ptr(), out_xywh4, 4);
    true
}
