//! Input from ArkUI, given to the controllers of the widgets it is for.

use crate::gdk::{
    self, DeviceToolType, Event, EventData, EventSequence, EventType, Key, ModifierType,
};
use crate::glib::{
    self, Cast, Instance, IsA, ObjectExt, ObjectType, Private, Propagation, WeakRef,
};
use crate::graphene::Point;
use crate::platform::{density, symbol};
use crate::sys::*;
use crate::widget::{DirectionType, Widget, WidgetExt};
use crate::window::{cursor_changed, Window};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::BitOr;
use std::rc::Rc;
use std::time::Duration;

pub const DOUBLE_PRESS_MS: u32 = 400;
const LONG_PRESS_MS: u64 = 500;
const TAP_SLOP: f64 = 10.0;
const DOUBLE_PRESS_REACH: f64 = 24.0;
const WHEEL_DEGREES: f64 = 15.0;

crate::class!(pub struct EventController: crate::glib::gobject_ffi::GObject);
crate::class!(pub struct Gesture: crate::glib::gobject_ffi::GObject, EventController);
crate::class!(pub struct GestureClick: crate::glib::gobject_ffi::GObject, Gesture, EventController);
crate::class!(pub struct GestureDrag: crate::glib::gobject_ffi::GObject, Gesture, EventController);
crate::class!(pub struct GestureLongPress: crate::glib::gobject_ffi::GObject, Gesture, EventController);
crate::class!(pub struct EventControllerMotion: crate::glib::gobject_ffi::GObject, EventController);
crate::class!(pub struct EventControllerScroll: crate::glib::gobject_ffi::GObject, EventController);
crate::class!(pub struct EventControllerKey: crate::glib::gobject_ffi::GObject, EventController);
crate::class!(pub struct EventControllerLegacy: crate::glib::gobject_ffi::GObject, EventController);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropagationPhase {
    Capture,
    Bubble,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventSequenceState {
    Claimed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventControllerScrollFlags(u32);

impl EventControllerScrollFlags {
    pub const BOTH_AXES: Self = Self(3);
    pub const KINETIC: Self = Self(8);
}

impl BitOr for EventControllerScrollFlags {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

type Signal = Rc<dyn Fn(&EventController, &[f64]) -> Propagation>;
type KeySignal = Rc<dyn Fn(&EventController, Key, u32, ModifierType) -> Propagation>;
type RawSignal = Rc<dyn Fn(&EventController, &Event) -> Propagation>;

struct ControllerState {
    widget: WeakRef<Widget>,
    phase: Cell<PropagationPhase>,
    touch_only: Cell<bool>,
    /// 0 for any.
    button: Cell<u32>,
    event: RefCell<Option<Event>>,
    /// What a gesture follows: a touch, or a button that is down.
    follows: Cell<Option<EventSequence>>,
    start: Cell<(f64, f64)>,
    presses: Cell<u32>,
    last_press: Cell<(u32, (f64, f64), u32)>,
    signals: RefCell<HashMap<&'static str, Vec<Signal>>>,
    keys: RefCell<HashMap<&'static str, Vec<KeySignal>>>,
    raw: RefCell<Vec<RawSignal>>,
}

impl Private for ControllerState {
    fn any(&self) -> &dyn Any {
        self
    }
}

fn create<T: ObjectType>() -> T {
    T::from_object(Instance::create(
        T::static_class(),
        Box::new(ControllerState {
            widget: WeakRef::new(),
            phase: Cell::new(PropagationPhase::Bubble),
            touch_only: Cell::new(false),
            button: Cell::new(1),
            event: RefCell::new(None),
            follows: Cell::new(None),
            start: Cell::new((0.0, 0.0)),
            presses: Cell::new(0),
            last_press: Cell::new((0, (0.0, 0.0), 0)),
            signals: RefCell::default(),
            keys: RefCell::default(),
            raw: RefCell::default(),
        }),
        None,
    ))
}

/// The mouse's buttons are one sequence.
const MOUSE: EventSequence = EventSequence(0);

struct Touch {
    sequence: EventSequence,
    target: WeakRef<Widget>,
    at: (f64, f64),
}

const MODIFIER_KEYS: [(ArkUI_KeyCode, ModifierType); 6] = [
    (ARKUI_KEYCODE_SHIFT_LEFT, ModifierType::SHIFT_MASK),
    (ARKUI_KEYCODE_SHIFT_RIGHT, ModifierType::SHIFT_MASK),
    (ARKUI_KEYCODE_CTRL_LEFT, ModifierType::CONTROL_MASK),
    (ARKUI_KEYCODE_CTRL_RIGHT, ModifierType::CONTROL_MASK),
    (ARKUI_KEYCODE_ALT_LEFT, ModifierType::ALT_MASK),
    (ARKUI_KEYCODE_ALT_RIGHT, ModifierType::ALT_MASK),
];

thread_local! {
    /// Modifier keys that are down: the states ArkUI gives with a key can be older.
    static HELD: RefCell<Vec<ArkUI_KeyCode>> = const { RefCell::new(Vec::new()) };
    static TOUCHES: RefCell<HashMap<i32, Touch>> = RefCell::new(HashMap::new());
    static NEXT_SEQUENCE: Cell<usize> = const { Cell::new(1) };
    static CLAIMS: RefCell<HashMap<EventSequence, WeakRef<Widget>>> = RefCell::new(HashMap::new());
    /// Where the mouse is, from the innermost widget out.
    static HOVERED: RefCell<Vec<WeakRef<Widget>>> = const { RefCell::new(Vec::new()) };
    static MOUSE_TARGET: RefCell<Option<WeakRef<Widget>>> = const { RefCell::new(None) };
    static BUTTONS: Cell<ModifierType> = const { Cell::new(ModifierType::NONE) };
    static SEEN: Cell<(i64, i32, ArkUI_NodeEventType)> = const { Cell::new((0, 0, 0)) };
}

impl EventController {
    fn state(&self) -> &ControllerState {
        self.as_object().private()
    }

    pub(crate) fn set_widget(&self, widget: Option<&Widget>) {
        self.state().widget.set(widget);
        self.state().follows.set(None);
    }

    fn emit(&self, name: &str, values: &[f64]) -> Propagation {
        let signals = self
            .state()
            .signals
            .borrow()
            .get(name)
            .cloned()
            .unwrap_or_default();
        let stops = signals.iter().any(|s| s(self, values) == Propagation::Stop);
        if stops {
            Propagation::Stop
        } else {
            Propagation::Proceed
        }
    }

    fn listen(&self, name: &'static str, run: Signal) {
        self.state()
            .signals
            .borrow_mut()
            .entry(name)
            .or_default()
            .push(run);
    }

    fn local(&self, at: (f64, f64)) -> (f64, f64) {
        let widget = self.state().widget.upgrade();
        let point = widget
            .and_then(|w| Window::main().compute_point(&w, &Point::new(at.0 as f32, at.1 as f32)));
        point.map_or(at, |p| (p.x() as f64, p.y() as f64))
    }

    fn is_claimed(&self, sequence: EventSequence) -> bool {
        let claim = CLAIMS.with(|c| c.borrow().get(&sequence).and_then(WeakRef::upgrade));
        claim.is_some() && claim == self.state().widget.upgrade()
    }

    fn cancel(&self) {
        if self.state().follows.take().is_none() {
            return;
        }
        if self.is::<GestureClick>() {
            self.emit("cancel", &[]);
        } else if self.is::<GestureDrag>() {
            self.emit("drag-end", &[]);
        }
    }

    /// Returns whether the event goes no further.
    fn handle(&self, event: &Event) -> bool {
        let s = self.state();
        let before = s.event.replace(Some(event.clone()));
        let stops = if self.is::<Gesture>() {
            self.gesture(event);
            self.is_claimed(sequence_of(event))
        } else if self.is::<EventControllerLegacy>() {
            let raw = s.raw.borrow().clone();
            raw.iter().any(|r| r(self, event) == Propagation::Stop)
        } else if self.is::<EventControllerMotion>() {
            if matches!(
                event.event_type(),
                EventType::MotionNotify | EventType::TouchUpdate
            ) {
                let (x, y) = self.local(event.0.at);
                self.emit("motion", &[x, y]);
            }
            false
        } else if self.is::<EventControllerScroll>() {
            event.event_type() == EventType::Scroll && {
                let (x, y) = event.0.scroll;
                self.emit("scroll", &[x, y]) == Propagation::Stop
            }
        } else {
            false
        };
        s.event.replace(before);
        stops
    }

    fn gesture(&self, event: &Event) {
        use EventType as T;
        let s = self.state();
        let sequence = sequence_of(event);
        let at = event.0.at;
        let far = |reach: f64| (at.0 - s.start.get().0).hypot(at.1 - s.start.get().1) > reach;
        match event.event_type() {
            T::ButtonPress | T::TouchBegin => {
                let is_wanted = event.is_touch()
                    || !s.touch_only.get() && [0, event.0.button].contains(&s.button.get());
                if is_wanted && s.follows.get().is_none() {
                    s.follows.set(Some(sequence));
                    s.start.set(at);
                    self.begin(event);
                }
            }
            _ if s.follows.get() != Some(sequence) => {}
            T::MotionNotify | T::TouchUpdate => {
                if self.is::<GestureDrag>() {
                    let (from, to) = (self.local(s.start.get()), self.local(at));
                    self.emit("drag-update", &[to.0 - from.0, to.1 - from.1]);
                } else if event.is_touch() && far(TAP_SLOP) {
                    self.cancel();
                }
            }
            T::ButtonRelease | T::TouchEnd => {
                s.follows.set(None);
                let (x, y) = self.local(at);
                if self.is::<GestureClick>() {
                    self.emit("released", &[s.presses.get() as f64, x, y]);
                } else if self.is::<GestureDrag>() {
                    self.emit("drag-end", &[]);
                }
            }
            T::TouchCancel => self.cancel(),
            _ => {}
        }
    }

    fn begin(&self, event: &Event) {
        let s = self.state();
        let (x, y) = self.local(event.0.at);
        if self.is::<GestureClick>() {
            let (time, place, button) = s.last_press.get();
            let pressed = if event.is_touch() { 1 } else { event.0.button };
            let near = (event.0.at.0 - place.0).hypot(event.0.at.1 - place.1) <= DOUBLE_PRESS_REACH;
            let follows = s.presses.get() > 0
                && near
                && button == pressed
                && event.time().wrapping_sub(time) <= DOUBLE_PRESS_MS;
            s.presses.set(if follows { s.presses.get() + 1 } else { 1 });
            s.last_press.set((event.time(), event.0.at, pressed));
            self.emit("pressed", &[s.presses.get() as f64, x, y]);
        } else if self.is::<GestureDrag>() {
            self.emit("drag-begin", &[x, y]);
        } else {
            let (weak, follows) = (self.downgrade(), s.follows.get());
            glib::timeout_add_local_once(Duration::from_millis(LONG_PRESS_MS), move || {
                if let Some(hold) = weak
                    .upgrade()
                    .filter(|c| c.state().follows.get() == follows)
                {
                    hold.emit("pressed", &[x, y]);
                }
            });
        }
    }
}

fn sequence_of(event: &Event) -> EventSequence {
    event.0.sequence.unwrap_or(MOUSE)
}

pub trait EventControllerExt: IsA<EventController> {
    fn widget(&self) -> Option<Widget> {
        self.upcast_ref::<EventController>()
            .state()
            .widget
            .upgrade()
    }
    fn set_propagation_phase(&self, phase: PropagationPhase) {
        self.upcast_ref::<EventController>()
            .state()
            .phase
            .set(phase);
    }
    fn current_event(&self) -> Option<Event> {
        self.upcast_ref::<EventController>()
            .state()
            .event
            .borrow()
            .clone()
    }
    fn current_event_state(&self) -> ModifierType {
        self.upcast_ref::<EventController>()
            .state()
            .event
            .borrow()
            .as_ref()
            .map_or(ModifierType::NONE, Event::modifier_state)
    }
}

impl<T: IsA<EventController>> EventControllerExt for T {}

pub trait GestureExt: IsA<Gesture> + IsA<EventController> {
    fn set_button(&self, button: u32) {
        self.upcast_ref::<EventController>()
            .state()
            .button
            .set(button);
    }
    fn set_touch_only(&self, on: bool) {
        self.upcast_ref::<EventController>()
            .state()
            .touch_only
            .set(on);
    }
    fn current_button(&self) -> u32 {
        self.upcast_ref::<EventController>()
            .state()
            .last_press
            .get()
            .2
    }
    /// Takes the touch or press from the gestures of other widgets.
    fn set_state(&self, _state: EventSequenceState) {
        let me: &EventController = self.upcast_ref();
        let (Some(widget), Some(sequence)) = (
            me.state().widget.upgrade(),
            me.state()
                .follows
                .get()
                .or_else(|| me.state().event.borrow().as_ref().map(sequence_of)),
        ) else {
            return;
        };
        if CLAIMS
            .with(|c| c.borrow_mut().insert(sequence, widget.downgrade()))
            .and_then(|w| w.upgrade())
            .as_ref()
            == Some(&widget)
        {
            return;
        }
        for other in target_of(sequence)
            .iter()
            .flat_map(path)
            .filter(|w| *w != widget)
        {
            for gesture in other
                .controllers()
                .iter()
                .filter(|c| c.is::<Gesture>() && c.state().follows.get() == Some(sequence))
            {
                gesture.cancel();
            }
        }
    }
}

impl<T: IsA<Gesture> + IsA<EventController>> GestureExt for T {}

fn target_of(sequence: EventSequence) -> Option<Widget> {
    if sequence == MOUSE {
        return MOUSE_TARGET.with(|t| t.borrow().as_ref().and_then(WeakRef::upgrade));
    }
    TOUCHES.with(|t| {
        t.borrow()
            .values()
            .find(|t| t.sequence == sequence)
            .and_then(|t| t.target.upgrade())
    })
}

macro_rules! signals {
    ($($class:ident { $($method:ident => $name:literal ($($value:ident: $ty:ty),*)),* $(,)? })*) => {
        $(impl $class {
            $(pub fn $method(&self, run: impl Fn(&Self $(, $ty)*) + 'static) {
                #[allow(unused_mut, unused_variables)]
                self.upcast_ref::<EventController>().listen($name, Rc::new(move |c, values| {
                    let mut values = values.iter();
                    run(c.downcast_ref::<Self>().expect("the same controller") $(, { let $value = *values.next().unwrap_or(&0.0); $value as $ty })*);
                    Propagation::Proceed
                }));
            })*
        })*
    };
}

signals! {
    GestureClick {
        connect_pressed => "pressed"(n: i32, x: f64, y: f64),
        connect_released => "released"(n: i32, x: f64, y: f64),
    }
    GestureDrag {
        connect_drag_begin => "drag-begin"(x: f64, y: f64),
        connect_drag_update => "drag-update"(x: f64, y: f64),
        connect_drag_end => "drag-end"(x: f64, y: f64),
    }
    GestureLongPress {
        connect_pressed => "pressed"(x: f64, y: f64),
    }
    EventControllerMotion {
        connect_enter => "enter"(x: f64, y: f64),
        connect_motion => "motion"(x: f64, y: f64),
        connect_leave => "leave"(),
    }
    EventControllerScroll {
        connect_scroll_begin => "scroll-begin"(),
        connect_scroll_end => "scroll-end"(),
        connect_decelerate => "decelerate"(x: f64, y: f64),
    }
}

macro_rules! constructors {
    ($($class:ident),*) => {
        $(impl $class {
            #[allow(clippy::new_without_default)]
            pub fn new() -> $class {
                create()
            }
        })*
    };
}

constructors!(
    GestureClick,
    GestureDrag,
    GestureLongPress,
    EventControllerMotion,
    EventControllerKey,
    EventControllerLegacy
);

impl GestureClick {
    pub fn connect_cancel(&self, run: impl Fn(&Self, Option<&EventSequence>) + 'static) {
        self.upcast_ref::<EventController>().listen(
            "cancel",
            Rc::new(move |c, _| {
                run(c.downcast_ref::<Self>().expect("the same controller"), None);
                Propagation::Proceed
            }),
        );
    }
}

impl EventControllerScroll {
    pub fn new(_flags: EventControllerScrollFlags) -> EventControllerScroll {
        create()
    }
    /// In wheel notches.
    pub fn connect_scroll(&self, run: impl Fn(&Self, f64, f64) -> Propagation + 'static) {
        let run = move |c: &EventController, v: &[f64]| {
            run(
                c.downcast_ref::<Self>().expect("the same controller"),
                v[0],
                v[1],
            )
        };
        self.upcast_ref::<EventController>()
            .listen("scroll", Rc::new(run));
    }
}

impl EventControllerKey {
    pub fn connect_key_pressed(
        &self,
        run: impl Fn(&Self, Key, u32, ModifierType) -> Propagation + 'static,
    ) {
        self.listen_keys("pressed", move |c, key, code, mods| run(c, key, code, mods));
    }
    pub fn connect_key_released(&self, run: impl Fn(&Self, Key, u32, ModifierType) + 'static) {
        self.listen_keys("released", move |c, key, code, mods| {
            run(c, key, code, mods);
            Propagation::Proceed
        });
    }
    fn listen_keys(
        &self,
        name: &'static str,
        run: impl Fn(&Self, Key, u32, ModifierType) -> Propagation + 'static,
    ) {
        let run = move |c: &EventController, key: Key, code: u32, mods: ModifierType| {
            run(
                c.downcast_ref::<Self>().expect("the same controller"),
                key,
                code,
                mods,
            )
        };
        self.upcast_ref::<EventController>()
            .state()
            .keys
            .borrow_mut()
            .entry(name)
            .or_default()
            .push(Rc::new(run));
    }
}

impl EventControllerLegacy {
    pub fn connect_event(&self, run: impl Fn(&Self, &Event) -> Propagation + 'static) {
        let run = move |c: &EventController, event: &Event| {
            run(
                c.downcast_ref::<Self>().expect("the same controller"),
                event,
            )
        };
        self.upcast_ref::<EventController>()
            .state()
            .raw
            .borrow_mut()
            .push(Rc::new(run));
    }
}

fn path(widget: &Widget) -> Vec<Widget> {
    std::iter::successors(Some(widget.clone()), |w| w.parent()).collect()
}

fn run_controllers(widget: &Widget, phase: PropagationPhase, event: &Event) -> bool {
    let mut is_handled = false;
    for controller in widget
        .controllers()
        .iter()
        .filter(|c| c.state().phase.get() == phase)
    {
        is_handled |= controller.handle(event);
        if is_handled && !controller.is::<Gesture>() {
            break;
        }
    }
    is_handled
}

fn deliver(target: &Widget, event: &Event) -> bool {
    let path = path(target);
    path.iter()
        .rev()
        .any(|w| run_controllers(w, PropagationPhase::Capture, event))
        || path
            .iter()
            .any(|w| run_controllers(w, PropagationPhase::Bubble, event))
}

pub(crate) fn hovered() -> Option<Widget> {
    HOVERED.with(|h| h.borrow().first().and_then(WeakRef::upgrade))
}

fn hover(target: Option<&Widget>, at: (f64, f64), event: Option<&Event>) {
    if hovered().as_ref() == target {
        return;
    }
    let old: Vec<Widget> =
        HOVERED.with(|h| h.borrow().iter().filter_map(WeakRef::upgrade).collect());
    let new = target.map(path).unwrap_or_default();
    HOVERED.with(|h| *h.borrow_mut() = new.iter().map(ObjectExt::downgrade).collect());
    let motions = |w: &Widget| {
        w.controllers()
            .into_iter()
            .filter(|c| c.is::<EventControllerMotion>())
            .collect::<Vec<_>>()
    };
    for left in old.iter().filter(|w| !new.contains(w)) {
        motions(left).iter().for_each(|c| {
            c.emit("leave", &[]);
        });
    }
    for entered in new.iter().rev().filter(|w| !old.contains(w)) {
        for controller in motions(entered) {
            let (x, y) = controller.local(at);
            controller.state().event.replace(event.cloned());
            controller.emit("enter", &[x, y]);
            controller.state().event.replace(None);
        }
    }
    cursor_changed();
}

pub(crate) fn pointer_left() {
    if BUTTONS.with(Cell::get) == ModifierType::NONE {
        hover(None, (0.0, 0.0), None);
    }
}

pub(crate) fn widget_left(widget: &Widget) {
    for controller in widget.controllers() {
        controller.cancel();
    }
}

fn modifiers(input: *const ArkUI_UIInputEvent) -> ModifierType {
    type States = unsafe extern "C" fn(*const ArkUI_UIInputEvent, *mut u64) -> i32;
    let mut mods = BUTTONS.with(Cell::get);
    let mut keys = 0;
    if let Some(states) = symbol::<States>(c"OH_ArkUI_UIInputEvent_GetModifierKeyStates") {
        unsafe { states(input, &mut keys) };
    }
    mods.set(
        ModifierType::CONTROL_MASK,
        keys & ARKUI_MODIFIER_KEY_CTRL as u64 != 0,
    );
    mods.set(
        ModifierType::SHIFT_MASK,
        keys & ARKUI_MODIFIER_KEY_SHIFT as u64 != 0,
    );
    mods.set(
        ModifierType::ALT_MASK,
        keys & ARKUI_MODIFIER_KEY_ALT as u64 != 0,
    );
    mods
}

/// An event ArkUI gives to `top`, and to every other top around the place it is at.
pub(crate) fn input(top: &Widget, kind: ArkUI_NodeEventType, input: *const ArkUI_UIInputEvent) {
    let (time, action) = unsafe {
        (
            OH_ArkUI_UIInputEvent_GetEventTime(input),
            OH_ArkUI_UIInputEvent_GetAction(input),
        )
    };
    let action = if kind == NODE_ON_KEY_EVENT {
        pressed_key(input).map_or(action, |(kind, code)| code * 2 + kind)
    } else {
        action
    };
    if SEEN.with(|s| s.replace((time, action, kind))) == (time, action, kind) {
        return;
    }
    Window::main().set_current_top(top);
    match kind {
        NODE_TOUCH_EVENT => touch(input, action),
        NODE_ON_MOUSE => mouse(input),
        NODE_ON_AXIS => axis(input),
        NODE_ON_KEY_EVENT => key(top, input),
        _ => {}
    }
}

fn data(input: *const ArkUI_UIInputEvent, kind: EventType, at: (f64, f64)) -> EventData {
    let time = unsafe { OH_ArkUI_UIInputEvent_GetEventTime(input) } / 1_000_000;
    EventData {
        kind,
        time: time as u32,
        at,
        modifiers: modifiers(input),
        button: 0,
        pressure: None,
        tool: match unsafe { OH_ArkUI_UIInputEvent_GetToolType(input) } as u32 {
            UI_INPUT_EVENT_TOOL_TYPE_PEN => DeviceToolType::Pen,
            _ => DeviceToolType::Unknown,
        },
        sequence: None,
        scroll: (0.0, 0.0),
    }
}

fn touch(input: *const ArkUI_UIInputEvent, action: i32) {
    if unsafe { OH_ArkUI_UIInputEvent_GetSourceType(input) } as u32
        == UI_INPUT_EVENT_SOURCE_TYPE_MOUSE
    {
        return;
    }
    let d = density() as f64;
    let count = unsafe { OH_ArkUI_PointerEvent_GetPointerCount(input) };
    let points = (0..count).map(|i| unsafe {
        let at = (
            OH_ArkUI_PointerEvent_GetWindowXByIndex(input, i) as f64 / d,
            OH_ArkUI_PointerEvent_GetWindowYByIndex(input, i) as f64 / d,
        );
        (
            OH_ArkUI_PointerEvent_GetPointerId(input, i),
            at,
            OH_ArkUI_PointerEvent_GetPressure(input, i) as f64,
        )
    });
    let points: Vec<_> = points.collect();
    match action as u32 {
        UI_TOUCH_EVENT_ACTION_MOVE => {
            for (id, at, pressure) in points {
                let moved = TOUCHES.with(|t| t.borrow().get(&id).is_some_and(|t| t.at != at));
                if moved {
                    send_touch(input, id, EventType::TouchUpdate, at, pressure);
                }
            }
        }
        UI_TOUCH_EVENT_ACTION_CANCEL => {
            let ids: Vec<(i32, (f64, f64))> =
                TOUCHES.with(|t| t.borrow().iter().map(|(id, t)| (*id, t.at)).collect());
            for (id, at) in ids {
                send_touch(input, id, EventType::TouchCancel, at, 0.0);
            }
        }
        _ => {
            let is_down = action as u32 == UI_TOUCH_EVENT_ACTION_DOWN;
            let known = |id: &i32| TOUCHES.with(|t| t.borrow().contains_key(id));
            let Some((id, at, pressure)) = changed(input)
                .and_then(|id| points.iter().find(|p| p.0 == id))
                .or_else(|| points.iter().find(|p| known(&p.0) != is_down))
                .copied()
            else {
                return;
            };
            send_touch(
                input,
                id,
                if is_down {
                    EventType::TouchBegin
                } else {
                    EventType::TouchEnd
                },
                at,
                pressure,
            );
        }
    }
}

pub(crate) fn has_touches() -> bool {
    TOUCHES.with(|t| !t.borrow().is_empty())
}

/// Who holds the touches after a move, which ArkUI's gestures get before the nodes do.
pub(crate) fn claims_after(moved: *const ArkUI_UIInputEvent) -> Vec<Widget> {
    touch(moved, UI_TOUCH_EVENT_ACTION_MOVE as i32);
    CLAIMS.with(|c| c.borrow().values().filter_map(WeakRef::upgrade).collect())
}

fn changed(input: *const ArkUI_UIInputEvent) -> Option<i32> {
    type Changed = unsafe extern "C" fn(*const ArkUI_UIInputEvent, *mut u32) -> i32;
    let mut index = 0;
    let read = symbol::<Changed>(c"OH_ArkUI_PointerEvent_GetChangedPointerId")?;
    (unsafe { read(input, &mut index) } == 0)
        .then(|| unsafe { OH_ArkUI_PointerEvent_GetPointerId(input, index) })
}

fn send_touch(
    input: *const ArkUI_UIInputEvent,
    id: i32,
    kind: EventType,
    at: (f64, f64),
    pressure: f64,
) {
    if kind == EventType::TouchBegin {
        let Some(target) = Window::main().pick_at(at.0, at.1) else {
            return;
        };
        let sequence = EventSequence(NEXT_SEQUENCE.with(|n| n.replace(n.get() + 1)));
        TOUCHES.with(|t| {
            t.borrow_mut().insert(
                id,
                Touch {
                    sequence,
                    target: target.downgrade(),
                    at,
                },
            )
        });
    }
    let found = TOUCHES.with(|t| {
        let mut touches = t.borrow_mut();
        let touch = touches.get_mut(&id)?;
        touch.at = at;
        Some((touch.sequence, touch.target.upgrade()))
    });
    let Some((sequence, target)) = found else {
        return;
    };
    let event = Event(Rc::new(EventData {
        sequence: Some(sequence),
        pressure: Some(pressure).filter(|p| *p > 0.0),
        ..data(input, kind, at)
    }));
    if let Some(target) = target {
        deliver(&target, &event);
    }
    if matches!(kind, EventType::TouchEnd | EventType::TouchCancel) {
        TOUCHES.with(|t| t.borrow_mut().remove(&id));
        CLAIMS.with(|c| c.borrow_mut().remove(&sequence));
    }
}

fn pointer_at(input: *const ArkUI_UIInputEvent) -> (f64, f64) {
    let d = density() as f64;
    unsafe {
        (
            OH_ArkUI_PointerEvent_GetWindowX(input) as f64 / d,
            OH_ArkUI_PointerEvent_GetWindowY(input) as f64 / d,
        )
    }
}

fn mouse(input: *const ArkUI_UIInputEvent) {
    let at = pointer_at(input);
    let (action, button) = unsafe {
        (
            OH_ArkUI_MouseEvent_GetMouseAction(input) as u32,
            OH_ArkUI_MouseEvent_GetMouseButton(input) as u32,
        )
    };
    let (button, mask) = match button {
        UI_MOUSE_EVENT_BUTTON_RIGHT => (3, ModifierType::BUTTON3_MASK),
        UI_MOUSE_EVENT_BUTTON_MIDDLE => (2, ModifierType::BUTTON2_MASK),
        UI_MOUSE_EVENT_BUTTON_BACK => (8, ModifierType::NONE),
        UI_MOUSE_EVENT_BUTTON_FORWARD => (9, ModifierType::NONE),
        _ => (1, ModifierType::BUTTON1_MASK),
    };
    let kind = match action {
        UI_MOUSE_EVENT_ACTION_PRESS => EventType::ButtonPress,
        UI_MOUSE_EVENT_ACTION_RELEASE | UI_MOUSE_EVENT_ACTION_CANCEL => EventType::ButtonRelease,
        _ => EventType::MotionNotify,
    };
    let button = if kind == EventType::MotionNotify {
        0
    } else {
        button
    };
    let event = Event(Rc::new(EventData {
        button,
        ..data(input, kind, at)
    }));
    let picked = Window::main().pick_at(at.0, at.1);
    let is_held = BUTTONS.with(Cell::get) != ModifierType::NONE;
    if !is_held {
        hover(picked.as_ref(), at, Some(&event));
        MOUSE_TARGET.with(|t| *t.borrow_mut() = picked.as_ref().map(ObjectExt::downgrade));
    }
    if let Some(target) = target_of(MOUSE).or(picked) {
        deliver(&target, &event);
    }
    BUTTONS.with(|b| {
        let mut buttons = b.get();
        match kind {
            EventType::ButtonPress => buttons.set(mask, true),
            EventType::ButtonRelease => buttons.set(mask, false),
            _ => {}
        }
        b.set(buttons);
    });
    if kind == EventType::ButtonRelease && BUTTONS.with(Cell::get) == ModifierType::NONE {
        CLAIMS.with(|c| c.borrow_mut().remove(&MOUSE));
        hover(
            Window::main().pick_at(at.0, at.1).as_ref(),
            at,
            Some(&event),
        );
    }
}

fn axis(input: *const ArkUI_UIInputEvent) {
    let at = pointer_at(input);
    let Some(target) = Window::main().pick_at(at.0, at.1) else {
        return;
    };
    let (dx, dy) = unsafe {
        (
            OH_ArkUI_AxisEvent_GetHorizontalAxisValue(input),
            OH_ArkUI_AxisEvent_GetVerticalAxisValue(input),
        )
    };
    type AxisAction = unsafe extern "C" fn(*const ArkUI_UIInputEvent) -> i32;
    let action = symbol::<AxisAction>(c"OH_ArkUI_AxisEvent_GetAxisAction")
        .map_or(0, |f| unsafe { f(input) });
    let is_touchpad = unsafe { OH_ArkUI_UIInputEvent_GetToolType(input) } as u32
        == UI_INPUT_EVENT_TOOL_TYPE_TOUCHPAD;
    let mark = |name: &str| {
        for controller in path(&target)
            .iter()
            .flat_map(Widget::controllers)
            .filter(|c| c.is::<EventControllerScroll>())
        {
            controller.emit(name, &[]);
        }
    };
    if is_touchpad && action as u32 == UI_AXIS_EVENT_ACTION_BEGIN {
        mark("scroll-begin");
    }
    if (dx, dy) != (0.0, 0.0) {
        let event = EventData {
            scroll: (dx / WHEEL_DEGREES, dy / WHEEL_DEGREES),
            ..data(input, EventType::Scroll, at)
        };
        if deliver(&target, &Event(Rc::new(event))) {
            type Propagate = unsafe extern "C" fn(*const ArkUI_UIInputEvent, bool) -> i32;
            if let Some(propagate) = symbol::<Propagate>(c"OH_ArkUI_AxisEvent_SetPropagation") {
                unsafe { propagate(input, false) };
            }
        }
    }
    if is_touchpad
        && [UI_AXIS_EVENT_ACTION_END, UI_AXIS_EVENT_ACTION_CANCEL].contains(&(action as u32))
    {
        mark("scroll-end");
    }
}

fn pressed_key(input: *const ArkUI_UIInputEvent) -> Option<(ArkUI_KeyEventType, ArkUI_KeyCode)> {
    type Int = unsafe extern "C" fn(*const ArkUI_UIInputEvent) -> i32;
    let (kind, code) = (
        symbol::<Int>(c"OH_ArkUI_KeyEvent_GetType")?,
        symbol::<Int>(c"OH_ArkUI_KeyEvent_GetKeyCode")?,
    );
    Some(unsafe { (kind(input), code(input)) })
}

/// Their release can go to another window.
pub(crate) fn forget_keys() {
    HELD.with(|held| held.borrow_mut().clear());
}

fn has_caps_lock(input: *const ArkUI_UIInputEvent) -> bool {
    type Lock = unsafe extern "C" fn(*const ArkUI_UIInputEvent, *mut bool) -> i32;
    let mut is_on = false;
    if let Some(read) = symbol::<Lock>(c"OH_ArkUI_KeyEvent_IsCapsLockOn") {
        unsafe { read(input, &mut is_on) };
    }
    is_on
}

fn key(top: &Widget, input: *const ArkUI_UIInputEvent) {
    type Unicode = unsafe extern "C" fn(*const ArkUI_UIInputEvent) -> u32;
    type Consume = unsafe extern "C" fn(*const ArkUI_UIInputEvent, bool);
    let Some((kind, code)) = pressed_key(input) else {
        return;
    };
    let mut mods = modifiers(input);
    let held = HELD.with(|held| {
        let mut held = held.borrow_mut();
        held.retain(|k| *k != code);
        if kind == ARKUI_KEY_EVENT_DOWN && MODIFIER_KEYS.iter().any(|(k, _)| *k == code) {
            held.push(code);
        }
        held.clone()
    });
    for (_, mask) in MODIFIER_KEYS.iter().filter(|(k, _)| held.contains(k)) {
        mods.set(*mask, true);
    }
    let typed = symbol::<Unicode>(c"OH_ArkUI_KeyEvent_GetUnicode").map(|f| unsafe { f(input) });
    let shift = mods.contains(ModifierType::SHIFT_MASK);
    // It is in upper case whatever is typed.
    let is_capital = shift != has_caps_lock(input);
    let cased = |c: char| {
        if is_capital {
            c.to_ascii_uppercase()
        } else {
            c.to_ascii_lowercase()
        }
    };
    let typed = typed
        .and_then(char::from_u32)
        .filter(|c| !c.is_control())
        .map(cased);
    let (key, evdev) = gdk::key_of(code, typed, shift);
    let name = match kind {
        ARKUI_KEY_EVENT_DOWN => "pressed",
        ARKUI_KEY_EVENT_UP => "released",
        _ => return,
    };
    let target = Window::main().focus_widget().unwrap_or_else(|| top.clone());
    // X11 numbers keys from 8.
    let is_handled = path(&target)
        .iter()
        .rev()
        .flat_map(Widget::controllers)
        .any(|c| {
            let signals = c
                .state()
                .keys
                .borrow()
                .get(name)
                .cloned()
                .unwrap_or_default();
            signals
                .iter()
                .any(|s| s(&c, key, evdev + 8, mods) == Propagation::Stop)
        });
    let is_handled =
        is_handled || (name == "pressed" && key == Key::Named("Tab") && move_by_tab(top, shift));
    if is_handled {
        if let Some(consume) = symbol::<Consume>(c"OH_ArkUI_KeyEvent_SetConsumed") {
            unsafe { consume(input, true) };
        }
    }
}

fn move_by_tab(top: &Widget, back: bool) -> bool {
    let direction = if back {
        DirectionType::TabBackward
    } else {
        DirectionType::TabForward
    };
    top.child_focus(direction)
        || (top.focus_child().is_some() && {
            Window::main().move_focus_to(None);
            top.child_focus(direction)
        })
}
