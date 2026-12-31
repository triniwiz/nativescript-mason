//! A native scroller. Its viewport holds the content at the offset ArkUI scrolled it to.

use crate::events::{self, EventSequenceState, GestureDrag, GestureExt};
use crate::glib::{Cast, Instance, ObjectExt, ObjectType, Private, WeakRef};
use crate::graphene::{Matrix, Rect};
use crate::platform::{self, density};
use crate::snapshot::Snapshot;
use crate::sys::*;
use crate::widget::{
    state, DirectionType, NodePlace, Orientation, Virtual, Widget, WidgetExt, WidgetState,
};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

crate::class!(pub struct ScrolledWindow: crate::ffi::GtkWidget, Widget);
crate::class!(pub struct Viewport: crate::ffi::GtkWidget, Widget);
crate::class!(pub struct Adjustment: crate::glib::gobject_ffi::GObject);

type Handler = Rc<dyn Fn(&Adjustment)>;

#[derive(Default)]
struct AdjustmentState {
    window: WeakRef<ScrolledWindow>,
    value: Cell<f64>,
    upper: Cell<f64>,
    page: Cell<f64>,
    on_value: RefCell<Vec<Handler>>,
    on_change: RefCell<Vec<Handler>>,
}

impl Private for AdjustmentState {
    fn any(&self) -> &dyn Any {
        self
    }
}

impl Adjustment {
    fn make() -> Adjustment {
        Adjustment::from_object(Instance::create(
            Adjustment::static_class(),
            Box::<AdjustmentState>::default(),
            None,
        ))
    }
    fn state(&self) -> &AdjustmentState {
        self.as_object().private()
    }
    pub fn value(&self) -> f64 {
        self.state().value.get()
    }
    pub fn upper(&self) -> f64 {
        self.state().upper.get()
    }
    pub fn page_size(&self) -> f64 {
        self.state().page.get()
    }
    pub fn set_value(&self, value: f64) {
        let value = value.clamp(0.0, (self.upper() - self.page_size()).max(0.0));
        if (value - self.value()).abs() < 0.01 {
            return;
        }
        self.state().value.set(value);
        if let Some(window) = self.state().window.upgrade() {
            window.scroll_node();
        }
        self.moved();
    }
    fn moved(&self) {
        if let Some(window) = self.state().window.upgrade() {
            window.viewport().place_child();
        }
        let handlers = self.state().on_value.borrow().clone();
        handlers.iter().for_each(|h| h(self));
    }
    fn configure(&self, upper: f64, page: f64) {
        let s = self.state();
        if (s.upper.replace(upper), s.page.replace(page)) != (upper, page) {
            let handlers = s.on_change.borrow().clone();
            handlers.iter().for_each(|h| h(self));
        }
    }
    pub fn connect_value_changed(&self, run: impl Fn(&Adjustment) + 'static) {
        self.state().on_value.borrow_mut().push(Rc::new(run));
    }
    pub fn connect_changed(&self, run: impl Fn(&Adjustment) + 'static) {
        self.state().on_change.borrow_mut().push(Rc::new(run));
    }
}

struct WindowState {
    viewport: Viewport,
    horizontal: Adjustment,
    vertical: Adjustment,
    owner: WeakRef<ScrolledWindow>,
    is_held: Cell<bool>,
    may_pan: RefCell<Option<Rc<MayPan>>>,
}

type MayPan = dyn Fn(&ScrolledWindow, f64, f64) -> bool;

impl Private for WindowState {
    fn any(&self) -> &dyn Any {
        self
    }
    fn widget(&self) -> Option<&dyn Virtual> {
        Some(self)
    }
}

impl Virtual for WindowState {
    fn map(&self) {}
    fn unmap(&self) {}
    fn root(&self) {}
    fn unroot(&self) {}
    fn focus(&self, direction: DirectionType) -> bool {
        self.viewport
            .child()
            .is_some_and(|c| c.child_focus(direction))
    }
    fn measure(&self, orientation: Orientation, for_size: i32) -> (i32, i32, i32, i32) {
        self.viewport
            .child()
            .map_or((0, 0, -1, -1), |c| c.measure(orientation, for_size))
    }
    fn size_allocate(&self, width: i32, height: i32) {
        let size = self
            .owner
            .upgrade()
            .map_or((width as f32, height as f32), |w| w.exact_size());
        self.viewport
            .allocate_exact(size.0, size.1, Default::default());
    }
    fn contains(&self, x: f64, y: f64) -> bool {
        self.owner
            .upgrade()
            .is_some_and(|w| x >= 0.0 && y >= 0.0 && x < w.width() as f64 && y < w.height() as f64)
    }
    fn snapshot(&self, snapshot: &Snapshot) {
        if let Some(window) = self.owner.upgrade() {
            let (w, h) = window.exact_size();
            snapshot.push_clip(&Rect::new(0.0, 0.0, w, h));
            window.snapshot_child(&self.viewport, snapshot);
            snapshot.pop();
        }
    }
}

struct ViewportState {
    owner: WeakRef<Viewport>,
}

impl Private for ViewportState {
    fn any(&self) -> &dyn Any {
        self
    }
    fn widget(&self) -> Option<&dyn Virtual> {
        Some(self)
    }
}

impl Virtual for ViewportState {
    fn map(&self) {}
    fn unmap(&self) {}
    fn root(&self) {}
    fn unroot(&self) {}
    fn focus(&self, direction: DirectionType) -> bool {
        self.owner
            .upgrade()
            .and_then(|v| v.child())
            .is_some_and(|c| c.child_focus(direction))
    }
    fn measure(&self, _orientation: Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
        (0, 0, -1, -1)
    }
    fn size_allocate(&self, _width: i32, _height: i32) {
        if let Some(viewport) = self.owner.upgrade() {
            viewport.allocate_child();
        }
    }
    fn contains(&self, _x: f64, _y: f64) -> bool {
        false
    }
    fn snapshot(&self, snapshot: &Snapshot) {
        if let Some(viewport) = self.owner.upgrade() {
            if let Some(child) = viewport.child() {
                viewport.snapshot_child(&child, snapshot);
            }
        }
    }
}

impl Viewport {
    fn make() -> Viewport {
        let state = WidgetState::new(platform::create(ARKUI_NODE_CUSTOM), true);
        state.paints.set(true);
        state.place.set(NodePlace::Elsewhere);
        let private = ViewportState {
            owner: WeakRef::new(),
        };
        let viewport = Viewport::from_object(Instance::create(
            Viewport::static_class(),
            Box::new(private),
            Some(state),
        ));
        viewport
            .as_object()
            .private::<ViewportState>()
            .owner
            .set(Some(&viewport));
        viewport.as_ptr();
        viewport
    }
    fn window(&self) -> Option<ScrolledWindow> {
        self.upcast_ref::<Widget>().inner_parent()?.downcast().ok()
    }
    pub fn child(&self) -> Option<Widget> {
        self.first_child()
    }
    pub fn hadjustment(&self) -> Option<Adjustment> {
        self.window().map(|w| w.hadjustment())
    }
    pub fn vadjustment(&self) -> Option<Adjustment> {
        self.window().map(|w| w.vadjustment())
    }

    fn allocate_child(&self) {
        let (Some(window), Some(child)) = (self.window(), self.child()) else {
            return;
        };
        let (w, h) = self.exact_size();
        let (_, natural, ..) = child.measure(Orientation::Vertical, w.round() as i32);
        let height = h.max(natural as f32);
        let d = density();
        // A layout rectangle would hold it where it is.
        let node = self.upcast_ref::<Widget>().node();
        platform::set_f32(node, NODE_WIDTH, &[(w * d).round()]);
        platform::set_f32(node, NODE_HEIGHT, &[(height * d).round()]);
        let (x, y) = (window.hadjustment(), window.vadjustment());
        x.configure(w as f64, w as f64);
        y.configure(height as f64, h as f64);
        child.allocate_exact(w, height, self.offset(&window));
        let furthest = (height - h).max(0.0) as f64;
        let can_scroll = ArkUI_NumberValue {
            i32_: (furthest > 0.0) as i32,
        };
        platform::set_values(
            window.upcast_ref::<Widget>().node(),
            NODE_SCROLL_ENABLE_SCROLL_INTERACTION,
            &[can_scroll],
            None,
            std::ptr::null_mut(),
        );
        if y.value() > furthest {
            y.set_value(furthest);
        }
    }

    fn offset(&self, window: &ScrolledWindow) -> crate::gsk::Transform {
        let at = Matrix::translate(
            -window.hadjustment().value() as f32,
            -window.vadjustment().value() as f32,
        );
        crate::gsk::Transform::new().matrix(&at)
    }

    fn place_child(&self) {
        if let (Some(window), Some(child)) = (self.window(), self.child()) {
            let (w, h) = child.exact_size();
            if w > 0.0 {
                child.allocate_exact(w, h, self.offset(&window));
            }
        }
    }
}

/// Less than the distance ArkUI starts to pan at.
const PAN_SLOP: f64 = 4.0;

const SCROLL_EVENTS: [ArkUI_NodeEventType; 3] = [
    NODE_SCROLL_EVENT_ON_DID_SCROLL,
    NODE_SCROLL_EVENT_ON_SCROLL_START,
    NODE_SCROLL_EVENT_ON_SCROLL_STOP,
];

impl ScrolledWindow {
    /// Scrolls vertically.
    #[allow(clippy::new_without_default)]
    pub fn new() -> ScrolledWindow {
        let node = platform::create(ARKUI_NODE_SCROLL);
        let private = WindowState {
            viewport: Viewport::make(),
            horizontal: Adjustment::make(),
            vertical: Adjustment::make(),
            owner: WeakRef::new(),
            is_held: Cell::new(false),
            may_pan: RefCell::new(None),
        };
        let object = Instance::create(
            ScrolledWindow::static_class(),
            Box::new(private),
            Some(WidgetState::new(node, true)),
        );
        let window = ScrolledWindow::from_object(object);
        let s = window.state();
        s.owner.set(Some(&window));
        s.horizontal.state().window.set(Some(&window));
        s.vertical.state().window.set(Some(&window));
        s.viewport.set_parent(&window);
        window.as_ptr();
        unsafe {
            node!(addChild(node, s.viewport.upcast_ref::<Widget>().node()));
            node!(addNodeEventReceiver(node, Some(on_scroll)));
            for event in SCROLL_EVENTS {
                node!(registerNodeEvent(node, event, event as i32, node as *mut _));
            }
        }
        ask_before_panning(node);
        window.add_controller(window.pan());
        window
    }

    /// Takes the touches that move it from the gestures around it, as they do from it.
    fn pan(&self) -> GestureDrag {
        let pan = GestureDrag::new();
        pan.set_touch_only(true);
        let is_decided = Rc::new(Cell::new(false));
        let (begun, weak) = (is_decided.clone(), self.downgrade());
        pan.connect_drag_begin(move |_, x, y| {
            let Some(window) = weak.upgrade() else { return };
            let may_pan = window.state().may_pan.borrow().clone();
            begun.set(may_pan.is_some_and(|may| !may(&window, x, y)));
        });
        let weak = self.downgrade();
        pan.connect_drag_update(move |pan, dx, dy| {
            if is_decided.get() || dx.hypot(dy) < PAN_SLOP {
                return;
            }
            is_decided.set(true);
            let Some(window) = weak.upgrade().filter(|_| dy.abs() >= dx.abs()) else {
                return;
            };
            let y = window.vadjustment();
            let furthest = y.upper() - y.page_size();
            if if dy > 0.0 {
                y.value() > 0.01
            } else {
                y.value() < furthest - 0.01
            } {
                pan.set_state(EventSequenceState::Claimed);
            }
        });
        pan
    }

    /// `may` is asked whether a touch that begins at a point of the window can scroll it.
    pub fn set_may_pan(&self, may: impl Fn(&ScrolledWindow, f64, f64) -> bool + 'static) {
        self.state().may_pan.replace(Some(Rc::new(may)));
    }

    fn state(&self) -> &WindowState {
        self.as_object().private()
    }
    fn viewport(&self) -> Viewport {
        self.state().viewport.clone()
    }
    pub fn hadjustment(&self) -> Adjustment {
        self.state().horizontal.clone()
    }
    pub fn vadjustment(&self) -> Adjustment {
        self.state().vertical.clone()
    }
    pub fn child(&self) -> Option<Widget> {
        Some(self.viewport().upcast())
    }
    pub fn is_held(&self) -> bool {
        self.state().is_held.get()
    }

    pub fn set_child(&self, child: Option<&Widget>) {
        let viewport = self.viewport();
        if let Some(old) = viewport.child() {
            state(&old).place.set(NodePlace::Transform);
            old.unparent();
        }
        if let Some(child) = child {
            child.set_parent(&viewport);
            state(child).place.set(NodePlace::Origin);
        }
    }

    fn scroll_node(&self) {
        let d = density();
        let (x, y) = (
            self.hadjustment().value() as f32 * d,
            self.vadjustment().value() as f32 * d,
        );
        // Without a duration of 0 it is animated.
        let place = [
            ArkUI_NumberValue { f32_: x },
            ArkUI_NumberValue { f32_: y },
            ArkUI_NumberValue { i32_: 0 },
        ];
        platform::set_values(
            self.upcast_ref::<Widget>().node(),
            NODE_SCROLL_OFFSET,
            &place,
            None,
            std::ptr::null_mut(),
        );
    }

    fn read_node(&self) {
        let node = self.upcast_ref::<Widget>().node();
        // Read in vp, although it is set in the node's unit.
        let Some(y) = platform::get_f32(node, NODE_SCROLL_OFFSET, 1).map(f64::from) else {
            return;
        };
        let value = self.vadjustment();
        if (value.state().value.replace(y) - y).abs() > 0.01 {
            value.moved();
        }
    }
}

fn ask_before_panning(node: ArkUI_NodeHandle) {
    unsafe {
        // From API 18 on it tells whose pan it is.
        let newer = OH_ArkUI_QueryModuleInterfaceByName(
            ARKUI_NATIVE_GESTURE,
            c"ArkUI_NativeGestureAPI_2".as_ptr(),
        ) as *const ArkUI_NativeGestureAPI_2;
        if let Some(set) = newer.as_ref().and_then(|g| g.setGestureInterrupterToNode) {
            set(node, node as *mut _, Some(may_pan_node));
            return;
        }
        let older = OH_ArkUI_QueryModuleInterfaceByName(
            ARKUI_NATIVE_GESTURE,
            c"ArkUI_NativeGestureAPI_1".as_ptr(),
        ) as *const ArkUI_NativeGestureAPI_1;
        if let Some(set) = older.as_ref().and_then(|g| g.setGestureInterrupterToNode) {
            set(node, Some(may_pan_any));
        }
    }
}

fn window_at(node: *mut std::ffi::c_void) -> Option<ScrolledWindow> {
    crate::glib::Object::from_address(node as usize)?
        .downcast()
        .ok()
}

unsafe extern "C" fn may_pan_node(
    info: *mut ArkUI_GestureInterruptInfo,
) -> ArkUI_GestureInterruptResult {
    type Data = unsafe extern "C" fn(*mut ArkUI_GestureInterruptInfo) -> *mut std::ffi::c_void;
    let window = platform::symbol::<Data>(c"OH_ArkUI_GestureInterrupter_GetUserData")
        .and_then(|data| window_at(data(info)));
    may_pan(info, |claimed| window.as_ref() == Some(claimed))
}

unsafe extern "C" fn may_pan_any(
    info: *mut ArkUI_GestureInterruptInfo,
) -> ArkUI_GestureInterruptResult {
    may_pan(info, |_| true)
}

unsafe fn may_pan(
    info: *mut ArkUI_GestureInterruptInfo,
    is_asking: impl Fn(&ScrolledWindow) -> bool,
) -> ArkUI_GestureInterruptResult {
    let input =
        OH_ArkUI_GestureEvent_GetRawInputEvent(OH_ArkUI_GestureInterruptInfo_GetGestureEvent(info));
    if input.is_null() || !events::has_touches() {
        return GESTURE_INTERRUPT_RESULT_CONTINUE;
    }
    let is_ours = events::claims_after(input)
        .iter()
        .any(|w| w.downcast_ref().is_some_and(&is_asking));
    crate::widget::flush();
    if is_ours {
        GESTURE_INTERRUPT_RESULT_CONTINUE
    } else {
        GESTURE_INTERRUPT_RESULT_REJECT
    }
}

extern "C" fn on_scroll(event: *mut ArkUI_NodeEvent) {
    unsafe {
        let node = OH_ArkUI_NodeEvent_GetUserData(event);
        let Some(window) = window_at(node) else {
            return;
        };
        match OH_ArkUI_NodeEvent_GetEventType(event) {
            NODE_SCROLL_EVENT_ON_SCROLL_START => window.state().is_held.set(true),
            NODE_SCROLL_EVENT_ON_SCROLL_STOP => {
                window.state().is_held.set(false);
                window.vadjustment().moved();
            }
            _ => window.read_node(),
        }
    }
    crate::widget::flush();
}
