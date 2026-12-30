//! overflow: scroll / auto on Mason elements: the element offsets its children itself, with wheel,
//! touchpad (kinetic) and touch-drag input and overlay indicators.

use crate::element::Element;
use crate::engine::mason;
use crate::events::{self, EventInit};
use crate::paint::BoxGeometry;
use gtk::prelude::*;
use gtk::{glib, graphene, gsk};
use mason_core::style::StyleKeys;
use mason_core::SnapScroll;
use std::cell::Cell;

const SCROLL: u8 = 2;
const AUTO: u8 = 4;
const INDICATOR_MS: i64 = 900;
/// A wheel has no end of its own: this long without a step is one.
const WHEEL_IDLE_MS: u64 = 150;
const SMOOTH_SECONDS: f64 = 0.3;
/// Exponential friction, per second.
const FRICTION: f64 = 4.0;
const MIN_FLING: f64 = 50.0;
/// How far a finger goes before the drag belongs to a scroller.
const DRAG_SLOP: f64 = 4.0;

pub struct ScrollState {
    x: Cell<f64>,
    y: Cell<f64>,
    /// The largest horizontal offset at the last layout.
    end: Cell<f64>,
    /// Monotonic time of the last scroll, for the indicators.
    last: Cell<i64>,
    /// Until the content is allocated at the new offset.
    pub moved: Cell<bool>,
    velocity: Cell<(f64, f64)>,
    ticking: Cell<bool>,
    drag_origin: Cell<(f64, f64)>,
    drag_speed: Cell<DragSpeed>,
    /// The axes a drag from where it began may scroll.
    drag_axes: Cell<(bool, bool)>,
    /// Whether the drag scrolls this element, once it has gone far enough.
    drags: Cell<Option<bool>>,
    /// A touchpad gesture is under way; a wheel never is.
    gesture: Cell<bool>,
    controllers: Vec<gtk::EventController>,
}

#[derive(Clone, Copy, Default)]
struct DragSpeed {
    at: (f64, f64),
    time: i64,
    velocity: (f64, f64),
}

/// Axes the element scrolls itself: a `<scroll>`'s content leaves the vertical one to its GtkScrolledWindow.
fn axes(el: &Element) -> (bool, bool) {
    let in_window = el.parent().is_some_and(|p| p.is::<gtk::Viewport>());
    let s = el.style();
    let scrolls = |v: u8| v == SCROLL || v == AUTO;
    (
        scrolls(s.u8(StyleKeys::OVERFLOW_X)),
        !in_window && scrolls(s.u8(StyleKeys::OVERFLOW_Y)),
    )
}

pub fn active(el: &Element) -> bool {
    el.scroll_state().is_some()
}

pub fn offset(el: &Element) -> (f32, f32) {
    el.scroll_state()
        .as_ref()
        .map_or((0.0, 0.0), |s| (s.x.get() as f32, s.y.get() as f32))
}

/// Largest offsets: the scrollable overflow beyond the padding box.
pub fn max_offset(el: &Element) -> (f64, f64) {
    let (ew, eh) = el.scroll_extent();
    let (w, h) = el.layout_size();
    ((ew - w).max(0.0) as f64, (eh - h).max(0.0) as f64)
}

/// Padding box size: what the user sees of the content.
pub fn client_size(el: &Element) -> (f64, f64) {
    let g = BoxGeometry::of(el);
    let [t, r, b, l] = g.border;
    ((g.w - l - r).max(0.0) as f64, (g.h - t - b).max(0.0) as f64)
}

/// Creates or drops the scrolling state as the overflow style says; called on allocation.
pub fn sync(el: &Element) {
    let (h, v) = axes(el);
    let has = el.scroll_state().is_some();
    if (h || v) == has {
        if has {
            keep_place(el);
            snap_after_layout(el);
        }
        return;
    }
    if has {
        if let Some(state) = el.scroll_state_mut().take() {
            for c in state.controllers {
                el.remove_controller(&c);
            }
        }
        return;
    }
    let controllers = vec![wheel(el), touch_drag(el)];
    for c in &controllers {
        el.add_controller(c.clone());
    }
    el.scroll_state_mut().replace(ScrollState {
        x: Cell::new(0.0),
        y: Cell::new(0.0),
        end: Cell::new(0.0),
        last: Cell::new(0),
        moved: Cell::new(false),
        velocity: Cell::new((0.0, 0.0)),
        ticking: Cell::new(false),
        drag_origin: Cell::new((0.0, 0.0)),
        drag_speed: Cell::default(),
        drag_axes: Cell::new((true, true)),
        drags: Cell::new(None),
        gesture: Cell::new(false),
        controllers,
    });
    keep_place(el);
    snap_after_layout(el);
}

/// The content may have shrunk, and content that starts at the right keeps its place from there.
fn keep_place(el: &Element) {
    let (mx, my) = max_offset(el);
    let from_right = from_right(el);
    if let Some(s) = el.scroll_state().as_ref() {
        let grown = if from_right { mx - s.end.get() } else { 0.0 };
        s.x.set((s.x.get() + grown).clamp(0.0, mx));
        s.y.set(s.y.get().clamp(0.0, my));
        s.end.set(mx);
    }
}

pub fn from_right(el: &Element) -> bool {
    el.node_id().is_some_and(|id| mason().scrolls_from_right(id))
}

/// Starts a `<scroll>` whose content starts at the right there, and keeps its place from there.
pub fn keep_window_place(el: &Element) {
    const KEPT: &str = "mason-from-right";
    let Some(window) = window_of(el).filter(|_| from_right(el)) else {
        return;
    };
    if unsafe { window.data::<bool>(KEPT) }.is_some() {
        return;
    }
    unsafe { window.set_data(KEPT, true) };
    let end = Cell::new(0.0);
    let weak = el.downgrade();
    window.hadjustment().connect_changed(move |a| {
        let max = (a.upper() - a.page_size()).max(0.0);
        let grown = max - end.replace(max);
        if grown != 0.0 && weak.upgrade().is_some_and(|el| from_right(&el)) {
            a.set_value(a.value() + grown);
        }
    });
}

/// The web's scrollLeft for a physical offset, and back with `to_physical`.
pub fn web_left(el: &Element, x: f64, to_physical: bool) -> f64 {
    if !from_right(el) {
        return x;
    }
    let max = range(el).1 .0;
    if to_physical { x + max } else { x - max }
}

/// Moves the content; returns whether it moved. NaN keeps an axis.
pub fn scroll_to(el: &Element, x: f64, y: f64) -> bool {
    let (mx, my) = max_offset(el);
    let (h, v) = axes(el);
    let moved = {
        let guard = el.scroll_state();
        let Some(s) = guard.as_ref() else {
            return false;
        };
        let nx = if x.is_nan() || !h {
            s.x.get()
        } else {
            x.clamp(0.0, mx)
        };
        let ny = if y.is_nan() || !v {
            s.y.get()
        } else {
            y.clamp(0.0, my)
        };
        let moved = (nx - s.x.get()).abs() > 0.01 || (ny - s.y.get()).abs() > 0.01;
        s.x.set(nx);
        s.y.set(ny);
        if moved {
            s.moved.set(true);
            s.last.set(glib::monotonic_time() / 1000);
        }
        moved
    };
    if moved {
        crate::positioning::restick(el);
        el.queue_allocate();
        el.queue_draw();
        // hide the indicators once scrolling stops
        let weak = el.downgrade();
        glib::timeout_add_local_once(
            std::time::Duration::from_millis(INDICATOR_MS as u64 + 50),
            move || {
                if let Some(el) = weak.upgrade() {
                    el.queue_draw();
                }
            },
        );
        events::dispatch(
            el,
            EventInit {
                kind: "scroll".into(),
                ..Default::default()
            },
        );
    }
    moved
}

pub fn scroll_by(el: &Element, dx: f64, dy: f64) -> bool {
    let (x, y) = offset(el);
    scroll_to(el, x as f64 + dx, y as f64 + dy)
}

/// The GtkScrolledWindow that scrolls a `<scroll>`'s content element.
/// What its parent holds: the window that scrolls it, or the element.
pub fn outer(el: &Element) -> gtk::Widget {
    window_of(el).map_or_else(|| el.clone().upcast(), Cast::upcast)
}

pub fn window_of(el: &Element) -> Option<gtk::ScrolledWindow> {
    el.parent()
        .and_downcast::<gtk::Viewport>()?
        .parent()
        .and_downcast()
}

/// Offset, largest offset and scrollport of the element, or of the window that scrolls it.
pub fn range(el: &Element) -> ((f64, f64), (f64, f64), Option<(f32, f32)>) {
    if let Some(w) = window_of(el) {
        let (h, v) = (w.hadjustment(), w.vadjustment());
        let max = |a: &gtk::Adjustment| (a.upper() - a.page_size()).max(0.0);
        let (x, max_x) = if active(el) { (offset(el).0 as f64, max_offset(el).0) } else { (h.value(), max(&h)) };
        return (
            (x, v.value()),
            (max_x, max(&v)),
            Some((h.page_size() as f32, v.page_size() as f32)),
        );
    }
    let (x, y) = offset(el);
    ((x as f64, y as f64), max_offset(el), None)
}

fn move_to(el: &Element, x: f64, y: f64) {
    match window_of(el) {
        Some(w) => {
            if !scroll_to(el, x, y) {
                w.hadjustment().set_value(x);
            }
            w.vadjustment().set_value(y);
        }
        None => {
            scroll_to(el, x, y);
        }
    }
}

fn snaps(el: &Element) -> bool {
    el.style().u8(StyleKeys::SCROLL_SNAP_TYPE) != 0
}

/// Where a scroll to `to` comes to rest; none when the element doesn't snap.
fn rest(el: &Element, to: (f64, f64), directional: bool) -> Option<(f64, f64)> {
    rest_from(el, range(el).0, to, directional)
}

fn rest_from(el: &Element, from: (f64, f64), to: (f64, f64), directional: bool) -> Option<(f64, f64)> {
    if !snaps(el) {
        return None;
    }
    let (_, max, port) = range(el);
    let f = |p: (f64, f64)| (p.0 as f32, p.1 as f32);
    let scroll = SnapScroll {
        from: f(from),
        to: f(to),
        max: f(max),
        directional,
        port,
    };
    mason()
        .snap_scroll(el.node().id(), scroll)
        .map(|(x, y)| (x as f64, y as f64))
}

/// `scrollTo`, and `scrollBy` when `relative`. NaN keeps an axis.
pub fn web_scroll_to(el: &Element, x: f64, y: f64, smooth: bool, relative: bool) {
    stop_kinetic(el);
    stop_motion(el);
    let (at, max, _) = range(el);
    let to = (
        if x.is_nan() { at.0 } else { x },
        if y.is_nan() { at.1 } else { y },
    );
    let (x, y) = rest(el, to, relative)
        .unwrap_or((to.0.clamp(0.0, max.0), to.1.clamp(0.0, max.1)));
    if smooth && el.is_mapped() {
        animate(el, (x, y), None);
    } else {
        move_to(el, x, y);
    }
}

/// A gesture or a fling is moving the element.
fn held(el: &Element) -> bool {
    #[cfg(target_env = "ohos")]
    if window_of(el).is_some_and(|w| w.is_held()) {
        return true;
    }
    el.scroll_state()
        .as_ref()
        .is_some_and(|s| s.gesture.get() || s.velocity.get() != (0.0, 0.0))
}

/// A wheel starts to move the element, or goes on to. A notch is often less than half an item, so it
/// snaps the way the wheel turned, not to the nearest item.
pub fn wheel_turned(el: &Element) {
    if snaps(el) && el.wheel_start().is_none() {
        el.set_wheel_start(Some(range(el).0));
    }
}

/// Goes to the snap position the user's scroll ended near.
pub fn settle(el: &Element) {
    let (at, _, _) = range(el);
    let start = el.wheel_start();
    el.set_wheel_start(None);
    if el.motion().1 {
        return;
    }
    let turned = start.filter(|s| (s.0 - at.0).hypot(s.1 - at.1) > 0.5);
    if let Some(to) = rest_from(el, turned.unwrap_or(at), at, turned.is_some()) {
        spring_to(el, to, (0.0, 0.0));
    }
}

/// Settles once no wheel step, touchpad gesture or fling has moved the element for a moment.
pub fn settle_when_idle(el: &Element) {
    if !snaps(el) {
        return;
    }
    let turn = el.idle().0.wrapping_add(1);
    el.set_idle(turn, true);
    let weak = el.downgrade();
    glib::timeout_add_local_once(std::time::Duration::from_millis(WHEEL_IDLE_MS), move || {
        let Some(el) = weak.upgrade().filter(|el| el.idle().0 == turn) else {
            return;
        };
        el.set_idle(turn, false);
        if !held(&el) {
            settle(&el);
        }
    });
}

/// Ends a fling on a snap position; one that already does, or doesn't snap, keeps its own motion.
fn snap_fling(el: &Element, vx: f64, vy: f64) -> bool {
    let (at, max, _) = range(el);
    let end = (at.0 + vx / FRICTION, at.1 + vy / FRICTION);
    let Some(to) = rest(el, end, vx.hypot(vy) > MIN_FLING) else {
        return false;
    };
    let near = |a: f64, b: f64| (a - b).abs() < 0.5;
    if near(to.0, end.0.clamp(0.0, max.0)) && near(to.1, end.1.clamp(0.0, max.1)) {
        return false;
    }
    spring_to(el, to, (vx, vy));
    true
}

/// Keeps what the element was snapped to snapped after a layout.
pub fn snap_after_layout(el: &Element) {
    if !snaps(el) || el.motion().1 || el.idle().1 || held(el) {
        return;
    }
    let (at, max, port) = range(el);
    let f = |p: (f64, f64)| (p.0 as f32, p.1 as f32);
    let Some((x, y)) = mason().resnap_scroll(el.node().id(), f(at), f(max), port) else {
        return;
    };
    if (x as f64 - at.0).abs() < 0.01 && (y as f64 - at.1).abs() < 0.01 {
        return;
    }
    if let Some(s) = el.scroll_state().as_ref().filter(|_| window_of(el).is_none()) {
        s.x.set(x as f64);
        s.y.set(y as f64);
        return;
    }
    // the window's own allocation is still running
    let weak = el.downgrade();
    glib::idle_add_local_once(move || {
        if let Some(el) = weak.upgrade().filter(|el| !el.motion().1 && !el.idle().1) {
            move_to(&el, x as f64, y as f64);
        }
    });
}

/// A critically damped spring that carries on at the speed the finger left off.
#[derive(Clone, Copy)]
struct Spring {
    frequency: f64,
    speed: f64,
    seconds: f64,
}

impl Spring {
    fn new(distance: f64, velocity: f64) -> Self {
        let speed = velocity.max(0.0) / distance;
        let frequency = (1.5 * speed).max((4000.0 / distance).clamp(3.0, 12.0));
        Self {
            frequency,
            speed,
            seconds: ((distance * 2.0 + 1.0).ln() + 2.0) / frequency,
        }
    }

    fn at(&self, t: f64) -> f64 {
        1.0 - (1.0 + (self.frequency - self.speed) * t) * (-self.frequency * t).exp()
    }
}

fn spring_to(el: &Element, to: (f64, f64), velocity: (f64, f64)) {
    let (at, _, _) = range(el);
    let (dx, dy) = (to.0 - at.0, to.1 - at.1);
    let (distance, v) = if dx.abs() > dy.abs() {
        (dx, velocity.0)
    } else {
        (dy, velocity.1)
    };
    stop_kinetic(el);
    if distance.abs() > 0.01 {
        animate(el, to, Some(Spring::new(distance.abs(), v * distance.signum())));
    }
}

fn stop_motion(el: &Element) {
    el.set_motion(el.motion().0.wrapping_add(1), false);
}

/// Moves to `to` over the next frames, until another motion or the user takes over.
fn animate(el: &Element, to: (f64, f64), spring: Option<Spring>) {
    let turn = el.motion().0.wrapping_add(1);
    el.set_motion(turn, true);
    let (from, _, _) = range(el);
    let start = Cell::new(0i64);
    el.add_tick_callback(move |widget, clock| {
        let Some(el) = widget
            .downcast_ref::<Element>()
            .filter(|el| el.motion() == (turn, true))
        else {
            return glib::ControlFlow::Break;
        };
        let now = clock.frame_time();
        if start.get() == 0 {
            start.set(now);
        }
        let t = (now - start.get()) as f64 / 1_000_000.0;
        let seconds = spring.map_or(SMOOTH_SECONDS, |s| s.seconds);
        let done = t >= seconds;
        let k = match spring {
            _ if done => 1.0,
            Some(s) => s.at(t),
            None => 1.0 - (1.0 - t / seconds).powi(3),
        };
        move_to(
            el,
            from.0 + (to.0 - from.0) * k,
            from.1 + (to.1 - from.1) * k,
        );
        if done {
            el.set_motion(turn, false);
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}

/// block / inline: 0 start, 1 center, 2 end, 3 nearest.
pub fn into_view(el: &Element, block: i32, inline: i32, smooth: bool) {
    let start_at_right = |mode: i32, scroller: &Element| match mode {
        0 if from_right(scroller) => 2,
        2 if from_right(scroller) => 0,
        mode => mode,
    };
    let target = |value: f64, page: f64, start: f64, size: f64, mode: i32| match mode {
        1 => start - (page - size) / 2.0,
        2 => start + size - page,
        3 if start >= value && start + size <= value + page => value,
        3 if start < value => start,
        3 => start + size - page,
        _ => start,
    };
    let host = events::anchor(el);
    let [mt, mr, mb, ml] = mason().scroll_margin(el.node().id());
    let with_margin = |b: graphene::Rect| {
        graphene::Rect::new(
            b.x() - ml,
            b.y() - mt,
            b.width() + ml + mr,
            b.height() + mt + mb,
        )
    };
    let nested = (host != *el).then(|| {
        let rects = crate::text::rects_of(&host, el);
        rects.into_iter().reduce(|a, b| a.union(&b)).unwrap_or_else(graphene::Rect::zero)
    });
    let bounds_in = |to: &gtk::Widget| match &nested {
        Some(r) => host.compute_transform(to).map(|m| m.transform_bounds(r)),
        None => el.compute_bounds(to),
    }
    .map(with_margin);
    let mut cur = host.parent();
    while let Some(w) = cur {
        if let Some(scroller) = w
            .downcast_ref::<Element>()
            .filter(|e| active(e) && window_of(e).is_none())
        {
            if let Some(b) = bounds_in(scroller.upcast_ref()) {
                let (ox, oy) = offset(scroller);
                let (cw, ch) = client_size(scroller);
                let [bt, _, _, bl] = BoxGeometry::of(scroller).border;
                let [pt, pr, pb, pl] = mason()
                    .scroll_padding(scroller.node().id(), None)
                    .map(|v| v as f64);
                // bounds are in the scroller's (scrolled) coordinates
                let y = target(
                    oy as f64,
                    ch - pt - pb,
                    b.y() as f64 - bt as f64 + oy as f64 - pt,
                    b.height() as f64,
                    block,
                );
                let x = target(
                    ox as f64,
                    cw - pl - pr,
                    b.x() as f64 - bl as f64 + ox as f64 - pl,
                    b.width() as f64,
                    start_at_right(inline, scroller),
                );
                web_scroll_to(scroller, x, y, smooth, false);
            }
        } else if let Ok(s) = w.clone().downcast::<gtk::ScrolledWindow>() {
            let viewport = s.child().and_downcast::<gtk::Viewport>();
            if let Some(content) = viewport.and_then(|v| v.child()) {
                if let Some(b) = bounds_in(&content) {
                    let (v, h) = (s.vadjustment(), s.hadjustment());
                    let content = content.downcast_ref::<Element>();
                    let port = (h.page_size() as f32, v.page_size() as f32);
                    let [pt, pr, pb, pl] = content
                        .map_or([0.0; 4], |c| {
                            mason().scroll_padding(c.node().id(), Some(port))
                        })
                        .map(|v| v as f64);
                    let y = target(
                        v.value(),
                        v.page_size() - pt - pb,
                        b.y() as f64 - pt,
                        b.height() as f64,
                        block,
                    );
                    let aside = content.map_or(0.0, |c| offset(c).0 as f64);
                    let x = target(
                        h.value() + aside,
                        h.page_size() - pl - pr,
                        b.x() as f64 + aside - pl,
                        b.width() as f64,
                        inline,
                    );
                    match content {
                        Some(c) => web_scroll_to(c, x, y, smooth, false),
                        None => {
                            v.set_value(y);
                            h.set_value(x);
                        }
                    }
                }
            }
        }
        cur = w.parent();
    }
}

impl DragSpeed {
    fn moved(self, dx: f64, dy: f64, time: i64) -> Self {
        let seconds = (time - self.time) as f64 / 1_000_000.0;
        let velocity = if self.time == 0 || seconds <= 0.0 {
            self.velocity
        } else {
            let mix = |old: f64, new: f64| old * 0.4 + new / seconds * 0.6;
            (
                mix(self.velocity.0, dx - self.at.0),
                mix(self.velocity.1, dy - self.at.1),
            )
        };
        Self {
            at: (dx, dy),
            time,
            velocity,
        }
    }
}

/// How far a GtkScrolledWindow has scrolled the content element it holds, whose own box stays put.
pub fn viewport_offset(el: &Element) -> (f32, f32) {
    match el.parent().and_downcast::<gtk::Viewport>() {
        Some(v) => {
            let value = |a: Option<gtk::Adjustment>| a.map_or(0.0, |a| a.value() as f32);
            (value(v.hadjustment()), value(v.vadjustment()))
        }
        None => (0.0, 0.0),
    }
}

/// GtkScrolledWindow's step: the page size to the power 2/3.
fn step(el: &Element) -> (f64, f64) {
    let (w, h) = client_size(el);
    (w.max(1.0).powf(2.0 / 3.0), h.max(1.0).powf(2.0 / 3.0))
}

/// Notes the wheel's turns for an element a GtkScrolledWindow scrolls.
pub fn watch_wheel(window: &gtk::ScrolledWindow, el: &Element) {
    let c = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
    c.set_propagation_phase(gtk::PropagationPhase::Capture);
    let gesture = std::rc::Rc::new(Cell::new(false));
    let (begins, ends) = (gesture.clone(), gesture.clone());
    c.connect_scroll_begin(move |_| begins.set(true));
    c.connect_scroll_end(move |_| ends.set(false));
    let weak = el.downgrade();
    c.connect_scroll(move |_, _, _| {
        if let Some(el) = weak.upgrade().filter(|_| !gesture.get()) {
            wheel_turned(&el);
        }
        glib::Propagation::Proceed
    });
    window.add_controller(c);
}

fn wheel(el: &Element) -> gtk::EventController {
    let c = gtk::EventControllerScroll::new(
        gtk::EventControllerScrollFlags::BOTH_AXES | gtk::EventControllerScrollFlags::KINETIC,
    );
    let weak = el.downgrade();
    c.connect_scroll(move |_, dx, dy| {
        let Some(el) = weak.upgrade() else {
            return glib::Propagation::Proceed;
        };
        if !held(&el) {
            wheel_turned(&el);
        }
        stop_kinetic(&el);
        stop_motion(&el);
        let (sx, sy) = step(&el);
        settle_when_idle(&el);
        // an element that can't move further lets its parent scroll
        if scroll_by(&el, dx * sx, dy * sy) {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    for begins in [true, false] {
        let weak = el.downgrade();
        let mark = move |_: &gtk::EventControllerScroll| {
            if let Some(el) = weak.upgrade() {
                if let Some(s) = el.scroll_state().as_ref() {
                    s.gesture.set(begins);
                }
                if !begins {
                    settle_when_idle(&el);
                }
            }
        };
        if begins {
            c.connect_scroll_begin(mark);
        } else {
            c.connect_scroll_end(mark);
        }
    }
    let weak = el.downgrade();
    c.connect_decelerate(move |_, vx, vy| {
        if let Some(el) = weak.upgrade() {
            let (sx, sy) = step(&el);
            start_kinetic(&el, vx * sx, vy * sy);
        }
    });
    c.upcast()
}

/// The axes `touch-action` lets a touch at a point of `widget` scroll `scroller` along.
pub fn touch_axes(widget: &gtk::Widget, scroller: &Element, x: f64, y: f64) -> (bool, bool) {
    let Some(touched) = events::element_at(widget, x, y) else { return (true, true) };
    let chain = events::chain(&touched);
    let last = chain.iter().position(|el| el == scroller).unwrap_or(chain.len() - 1);
    let fixed = chain[..=last].iter().fold(0, |axes, el| axes | el.fixed_axes());
    (fixed & 1 == 0, fixed & 2 == 0)
}

fn touch_drag(el: &Element) -> gtk::EventController {
    let drag = gtk::GestureDrag::new();
    drag.set_touch_only(true);
    let weak = el.downgrade();
    drag.connect_drag_begin(move |_, start_x, start_y| {
        if let Some(el) = weak.upgrade() {
            let axes = touch_axes(el.upcast_ref(), &el, start_x, start_y);
            stop_kinetic(&el);
            stop_motion(&el);
            let (x, y) = offset(&el);
            if let Some(s) = el.scroll_state().as_ref() {
                s.gesture.set(true);
                s.drag_speed.set(DragSpeed::default());
                s.drag_axes.set(axes);
                s.drags.set(None);
                s.drag_origin.set((x as f64, y as f64));
            }
        }
    });
    let weak = el.downgrade();
    drag.connect_drag_update(move |g, dx, dy| {
        if let Some(el) = weak.upgrade() {
            let Some((origin, drags, axes)) = el.scroll_state().as_ref().map(|s| {
                s.drag_speed.set(s.drag_speed.get().moved(dx, dy, glib::monotonic_time()));
                (s.drag_origin.get(), s.drags.get(), s.drag_axes.get())
            }) else {
                return;
            };
            let x = if axes.0 { origin.0 - dx } else { f64::NAN };
            let y = if axes.1 { origin.1 - dy } else { f64::NAN };
            match drags {
                Some(true) => {
                    scroll_to(&el, x, y);
                }
                None if dx.hypot(dy) >= DRAG_SLOP => {
                    let moved = if dx.abs() > dy.abs() { scroll_to(&el, x, f64::NAN) } else { scroll_to(&el, f64::NAN, y) };
                    if let Some(s) = el.scroll_state().as_ref() {
                        s.drags.set(Some(moved));
                    }
                    if moved {
                        g.set_state(gtk::EventSequenceState::Claimed);
                    }
                }
                _ => {}
            }
        }
    });
    let weak = el.downgrade();
    drag.connect_drag_end(move |_, _, _| {
        let Some(el) = weak.upgrade() else { return };
        let speed = el.scroll_state().as_ref().and_then(|s| {
            s.gesture.set(false);
            (s.drags.get() == Some(true)).then(|| s.drag_speed.get())
        });
        let still = |s: &DragSpeed| glib::monotonic_time() - s.time > 50_000;
        let (vx, vy) = speed.filter(|s| !still(s)).map_or((0.0, 0.0), |s| s.velocity);
        if vx.hypot(vy) > MIN_FLING {
            start_kinetic(&el, -vx, -vy);
        } else {
            settle(&el);
        }
    });
    drag.upcast()
}

fn stop_kinetic(el: &Element) {
    if let Some(s) = el.scroll_state().as_ref() {
        s.velocity.set((0.0, 0.0));
    }
}

fn start_kinetic(el: &Element, vx: f64, vy: f64) {
    if snap_fling(el, vx, vy) {
        return;
    }
    let start = {
        let guard = el.scroll_state();
        let Some(s) = guard.as_ref() else { return };
        s.velocity.set((vx, vy));
        !s.ticking.replace(true)
    };
    if !start {
        return;
    }
    let last = Cell::new(0i64);
    el.add_tick_callback(move |widget, clock| {
        let Ok(el) = widget.clone().downcast::<Element>() else {
            return glib::ControlFlow::Break;
        };
        let now = clock.frame_time();
        let dt = if last.get() == 0 {
            1.0 / 60.0
        } else {
            (now - last.get()) as f64 / 1_000_000.0
        };
        last.set(now);
        let (vx, vy) = el
            .scroll_state()
            .as_ref()
            .map_or((0.0, 0.0), |s| s.velocity.get());
        let moved = scroll_by(&el, vx * dt, vy * dt);
        // exponential friction
        let k = (-FRICTION * dt).exp();
        let (vx, vy) = (vx * k, vy * k);
        let done = !moved || vx.hypot(vy) < 10.0;
        if let Some(s) = el.scroll_state().as_ref() {
            s.velocity.set(if done { (0.0, 0.0) } else { (vx, vy) });
            if done {
                s.ticking.set(false);
            }
        }
        if done {
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

/// Overlay indicators while the content moves.
pub fn snapshot_indicators(el: &Element, s: &gtk::Snapshot, g: &BoxGeometry) {
    let Some(last) = el.scroll_state().as_ref().map(|st| st.last.get()) else {
        return;
    };
    if glib::monotonic_time() / 1000 - last > INDICATOR_MS {
        return;
    }
    let (x, y) = offset(el);
    let (mx, my) = max_offset(el);
    let (cw, ch) = client_size(el);
    let [bt, br, bb, bl] = g.border;
    let window = window_of(el);
    let my = if window.is_some() { 0.0 } else { my };
    let bottom = window.map_or(g.h, |w| (w.vadjustment().value() + w.vadjustment().page_size()) as f32);
    let color = gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 0.45);
    let thickness = 4.0f32;
    let bar = |rect: graphene::Rect| {
        let r = thickness / 2.0;
        s.push_rounded_clip(&gsk::RoundedRect::new(
            rect,
            graphene::Size::new(r, r),
            graphene::Size::new(r, r),
            graphene::Size::new(r, r),
            graphene::Size::new(r, r),
        ));
        s.append_color(&color, &rect);
        s.pop();
    };
    if my > 0.0 && ch > 0.0 {
        let len = (ch * ch / (ch + my)).max(24.0) as f32;
        let pos = bt + ((ch as f32 - len) * (y / my as f32)).max(0.0);
        bar(graphene::Rect::new(
            g.w - br - thickness - 2.0,
            pos,
            thickness,
            len,
        ));
    }
    if mx > 0.0 && cw > 0.0 {
        let len = (cw * cw / (cw + mx)).max(24.0) as f32;
        let pos = bl + ((cw as f32 - len) * (x / mx as f32)).max(0.0);
        bar(graphene::Rect::new(
            pos,
            bottom - bb - thickness - 2.0,
            len,
            thickness,
        ));
    }
}
