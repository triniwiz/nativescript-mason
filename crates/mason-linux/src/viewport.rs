//! `mason:viewport`: the part of an element the user can see, raised after layout and before the
//! frame is drawn, so rows added for it are in the same frame.

use crate::element::{is_chrome, Element};
use crate::{engine, events};
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::graphene;
#[cfg(not(target_env = "ohos"))]
use gtk::{gdk, glib};
use std::cell::{Cell, RefCell};
use std::fmt::Write;

pub const VIEWPORT: &str = "mason:viewport";

/// GTK lays out four times a frame, and stops drawing when that isn't enough.
#[cfg(not(target_env = "ohos"))]
const PER_FRAME: u32 = 2;

#[derive(Default)]
pub struct ViewportState {
    watched: Cell<bool>,
    requested: Cell<bool>,
    /// Top and bottom of the visible part, and the element's size.
    last: Cell<[f32; 4]>,
    /// The frame it was last raised in, and how often.
    #[cfg(not(target_env = "ohos"))]
    frame: Cell<(i64, u32)>,
    #[cfg(not(target_env = "ohos"))]
    clock: RefCell<Option<(gdk::FrameClock, glib::SignalHandlerId)>>,
    #[cfg(target_env = "ohos")]
    layouts: RefCell<Option<gtk::Layouts>>,
}

fn state(el: &Element) -> &ViewportState {
    &el.imp().viewport
}

pub fn watch(el: &Element) {
    if state(el).watched.replace(true) {
        return;
    }
    state(el).requested.set(true);
    el.connect_map(attach);
    el.connect_unmap(detach);
    if el.is_mapped() {
        attach(el);
    }
}

/// Raises the event after the next layout even if nothing it reports changes.
pub fn request(el: &Element) {
    state(el).requested.set(true);
    el.queue_allocate();
}

#[cfg(not(target_env = "ohos"))]
fn attach(el: &Element) {
    detach(el);
    let Some(clock) = el.frame_clock() else { return };
    let weak = el.downgrade();
    // After GTK's own handler, which lays the window out.
    let id = clock.connect_local("layout", true, move |values| {
        let clock = values[0].get::<gdk::FrameClock>().ok()?;
        let el = weak.upgrade()?;
        let (frame, times) = state(&el).frame.get();
        let times = if frame == clock.frame_counter() { times } else { 0 };
        if times < PER_FRAME {
            if check(&el) {
                state(&el).frame.set((clock.frame_counter(), times + 1));
            }
        } else {
            glib::idle_add_local_once(move || el.queue_allocate());
        }
        None
    });
    clock.request_phase(gdk::FrameClockPhase::LAYOUT);
    state(el).clock.replace(Some((clock, id)));
}

#[cfg(not(target_env = "ohos"))]
fn detach(el: &Element) {
    if let Some((clock, id)) = state(el).clock.take() {
        clock.disconnect(id);
    }
}

#[cfg(target_env = "ohos")]
fn attach(el: &Element) {
    let layouts = el.after_layout(|el| {
        check(el);
    });
    state(el).layouts.replace(Some(layouts));
    el.queue_allocate();
}

#[cfg(target_env = "ohos")]
fn detach(el: &Element) {
    state(el).layouts.take();
}

fn check(el: &Element) -> bool {
    let (top, bottom) = visible(el);
    let (width, height) = el.layout_size();
    let now = [top, bottom, width, height];
    let before = state(el).last.replace(now);
    let requested = state(el).requested.replace(false);
    if !requested && before == now {
        return false;
    }
    let mut data = format!("{top} {bottom} {width} {height}");
    if requested || before[2..] != now[2..] {
        boxes(el, &mut data);
    }
    events::dispatch_quiet(el, VIEWPORT, &data);
    true
}

/// In the element's own coordinates, clipped by the scrollers above it and the window.
fn visible(el: &Element) -> (f32, f32) {
    let (mut top, mut bottom) = (f32::MIN, f32::MAX);
    let mut at = el.parent();
    while let Some(w) = at {
        at = w.parent();
        let clips = at.is_none()
            || w.is::<gtk::Viewport>()
            || w.downcast_ref::<Element>().is_some_and(|e| e.overflow_clips());
        if !clips {
            continue;
        }
        if let Some(m) = w.compute_transform(el) {
            let r = m.transform_bounds(&graphene::Rect::new(0.0, 0.0, w.width() as f32, w.height() as f32));
            top = top.max(r.y());
            bottom = bottom.min(r.y() + r.height());
        }
    }
    // The transforms leave noise that would read as scrolling.
    let tidy = |v: f32| (v * 16.0).round() / 16.0;
    (tidy(top), tidy(bottom.max(top)))
}

/// Each child's top, height and vertical margins.
fn boxes(el: &Element, out: &mut String) {
    for c in crate::order::children(el.upcast_ref()) {
        if is_chrome(&c) {
            continue;
        }
        if !c.is_visible() {
            out.push_str(" 0 0 0 0");
            continue;
        }
        let l = engine::layout(Element::child_node(&c).id());
        let _ = write!(out, " {} {} {} {}", l.location.y, l.size.height, l.margin.top, l.margin.bottom);
    }
}
