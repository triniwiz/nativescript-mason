//! The app's window as the root of every widget tree, with the focus and the input it gets.

use crate::controls::focus_target;
use crate::events;
use crate::gdk::Clipboard;
use crate::glib::{Cast, Instance, IsA, Object, ObjectExt, ObjectType, Private, WeakRef};
use crate::platform::{self, Node};
use crate::sys::*;
use crate::widget::{state, top_attached, Widget, WidgetExt, WidgetState};
use std::any::Any;
use std::cell::{Cell, OnceCell, RefCell};
use std::ptr;
use std::rc::Rc;

crate::class!(pub struct Window: crate::ffi::GtkWidget, Widget);

type Handler = Rc<dyn Fn(&Window)>;

struct WindowState {
    focus: WeakRef<Widget>,
    is_active: Cell<bool>,
    tops: RefCell<Vec<WeakRef<Widget>>>,
    current: WeakRef<Widget>,
    on_focus: RefCell<Vec<Handler>>,
    on_active: RefCell<Vec<Handler>>,
}

impl Private for WindowState {
    fn any(&self) -> &dyn Any {
        self
    }
}

pub type CursorHandler = extern "C" fn(*const std::ffi::c_char);

thread_local! {
    static MAIN: OnceCell<Window> = const { OnceCell::new() };
    static CURSOR: RefCell<(Option<CursorHandler>, String)> = const { RefCell::new((None, String::new())) };
}

pub struct Settings;

impl Settings {
    /// Milliseconds.
    pub fn gtk_double_click_time(&self) -> i32 {
        events::DOUBLE_PRESS_MS as i32
    }
}

impl Window {
    /// There is one: what the app shows in others keeps its place in them.
    pub fn main() -> Window {
        MAIN.with(|w| w.get_or_init(Window::make).clone())
    }

    fn make() -> Window {
        let private = WindowState {
            focus: WeakRef::new(),
            is_active: Cell::new(true),
            tops: RefCell::default(),
            current: WeakRef::new(),
            on_focus: RefCell::default(),
            on_active: RefCell::default(),
        };
        let state = WidgetState::new(ptr::null_mut(), false);
        state.is_mapped.set(true);
        Window::from_object(Instance::create(
            Window::static_class(),
            Box::new(private),
            Some(state),
        ))
    }

    fn state(&self) -> &WindowState {
        self.as_object().private()
    }

    pub fn list_toplevels() -> Vec<Widget> {
        Window::main()
            .state()
            .tops
            .borrow()
            .iter()
            .filter_map(WeakRef::upgrade)
            .collect()
    }

    /// In CSS pixels.
    pub fn set_size(&self, width: f32, height: f32) {
        state(self).size.set((width, height));
    }

    pub fn is_active(&self) -> bool {
        self.state().is_active.get()
    }

    pub fn set_active(&self, on: bool) {
        if self.state().is_active.replace(on) != on {
            events::forget_keys();
            call(self, &self.state().on_active);
        }
    }

    pub fn surface_transform(&self) -> (f64, f64) {
        (0.0, 0.0)
    }

    pub fn settings(&self) -> Settings {
        Settings
    }

    pub fn clipboard(&self) -> Clipboard {
        Clipboard
    }

    pub(crate) fn focus_widget(&self) -> Option<Widget> {
        self.state().focus.upgrade()
    }

    pub(crate) fn move_focus_to(&self, widget: Option<&Widget>) {
        let s = self.state();
        let before = s.focus.upgrade();
        if before.as_ref() == widget {
            return;
        }
        s.focus.set(widget);
        match widget {
            Some(widget) => {
                focus_node(focus_target(widget, || top_of(widget)));
            }
            None => {
                if let Some(before) = before.filter(|b| !state(b).paints.get()) {
                    platform::set_i32(before.node(), NODE_FOCUS_STATUS, &[0]);
                }
            }
        }
        call(self, &s.on_focus);
    }

    /// A control got the focus or lost it without this window's doing.
    pub fn focus_moved(&self, widget: &Widget, has_focus: bool) {
        let s = self.state();
        let is_focus = s.focus.upgrade().as_ref() == Some(widget);
        if has_focus == is_focus {
            return;
        }
        s.focus.set(has_focus.then_some(widget));
        call(self, &s.on_focus);
    }

    pub(crate) fn widget_left(&self, widget: &Widget) {
        if self.state().focus.upgrade().as_ref() == Some(widget) {
            self.move_focus_to(None);
        }
        events::widget_left(widget);
    }

    pub fn connect_focus_widget_notify(&self, run: impl Fn(&Window) + 'static) {
        self.state().on_focus.borrow_mut().push(Rc::new(run));
    }

    pub fn connect_is_active_notify(&self, run: impl Fn(&Window) + 'static) {
        self.state().on_active.borrow_mut().push(Rc::new(run));
    }

    pub(crate) fn set_current_top(&self, top: &Widget) {
        self.state().current.set(Some(top));
    }

    pub(crate) fn pick_at(&self, x: f64, y: f64) -> Option<Widget> {
        let s = self.state();
        let mut tops: Vec<Widget> = s
            .tops
            .borrow()
            .iter()
            .rev()
            .filter_map(WeakRef::upgrade)
            .collect();
        if let Some(current) = s.current.upgrade() {
            tops.insert(0, current);
        }
        tops.iter().filter(|t| t.is_mapped()).find_map(|top| {
            let (left, up) = platform::position_in_window(top.node());
            top.picks(x - left as f64, y - up as f64)
        })
    }
}

fn call(window: &Window, handlers: &RefCell<Vec<Handler>>) {
    let handlers = handlers.borrow().clone();
    handlers.iter().for_each(|h| h(window));
}

pub(crate) fn top_of(widget: &Widget) -> Widget {
    std::iter::successors(Some(widget.clone()), Widget::inner_parent)
        .last()
        .expect("itself at least")
}

fn focus_node(node: Node) {
    if platform::get_i32(node, NODE_FOCUSABLE, 0) != Some(1) {
        platform::set_i32(node, NODE_FOCUSABLE, &[1]);
    }
    platform::set_i32(node, NODE_FOCUS_STATUS, &[1]);
}

pub trait RootExt: IsA<Window> {
    fn focus(&self) -> Option<Widget> {
        self.upcast_ref::<Window>().focus_widget()
    }
    fn set_focus(&self, widget: Option<&impl IsA<Widget>>) {
        self.upcast_ref::<Window>()
            .move_focus_to(widget.map(|w| w.upcast_ref()));
    }
}

impl<T: IsA<Window>> RootExt for T {}

const EVENTS: [ArkUI_NodeEventType; 7] = [
    NODE_TOUCH_EVENT,
    NODE_ON_MOUSE,
    NODE_ON_HOVER,
    NODE_ON_KEY_EVENT,
    NODE_ON_AXIS,
    NODE_EVENT_ON_ATTACH,
    NODE_EVENT_ON_DETACH,
];

pub(crate) fn watch_top(widget: &Widget) {
    Window::main()
        .state()
        .tops
        .borrow_mut()
        .push(widget.downgrade());
    let node = widget.node();
    unsafe {
        node!(addNodeEventReceiver(node, Some(on_event)));
        for event in EVENTS {
            node!(registerNodeEvent(node, event, event as i32, node as *mut _));
        }
    }
}

extern "C" fn on_event(event: *mut ArkUI_NodeEvent) {
    unsafe {
        let node = OH_ArkUI_NodeEvent_GetUserData(event);
        let Some(top) =
            Object::from_address(node as usize).and_then(|o| o.downcast::<Widget>().ok())
        else {
            return;
        };
        let kind = OH_ArkUI_NodeEvent_GetEventType(event);
        match kind {
            NODE_EVENT_ON_ATTACH => top_attached(&top, true),
            NODE_EVENT_ON_DETACH => top_attached(&top, false),
            NODE_ON_HOVER => {
                let info = OH_ArkUI_NodeEvent_GetNodeComponentEvent(event);
                if !info.is_null() && (*info).data[0].i32_ == 0 {
                    events::pointer_left();
                }
            }
            _ => {
                let input = OH_ArkUI_NodeEvent_GetInputEvent(event);
                if !input.is_null() {
                    events::input(&top, kind, input);
                }
            }
        }
    }
}

/// Called with the CSS name of the cursor to show.
pub fn set_cursor_handler(handler: Option<CursorHandler>) {
    CURSOR.with(|c| c.borrow_mut().0 = handler);
}

pub(crate) fn cursor_changed() {
    let Some(at) = events::hovered() else { return };
    let name = std::iter::successors(Some(at), Widget::inner_parent)
        .find_map(|w| w.cursor())
        .unwrap_or_default();
    let handler = CURSOR.with(|c| {
        let mut c = c.borrow_mut();
        (std::mem::replace(&mut c.1, name.clone()) != name)
            .then_some(c.0)
            .flatten()
    });
    if let (Some(handler), Ok(name)) = (handler, std::ffi::CString::new(name)) {
        handler(name.as_ptr());
    }
}
