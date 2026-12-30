//! ArkUI's own controls as widgets, and dialogs made of them.

use crate::glib::{Cast, Object, ObjectExt};
use crate::platform::{self, symbol, Node};
use crate::sys::*;
use crate::widget::{state, Widget, WidgetExt};
use crate::window::Window;
use std::ffi::{c_char, CStr};
use std::ptr;
use std::rc::Rc;

pub struct ControlEvent(*mut ArkUI_NodeEvent);

impl ControlEvent {
    fn component(&self, index: usize) -> Option<ArkUI_NumberValue> {
        unsafe {
            OH_ArkUI_NodeEvent_GetNodeComponentEvent(self.0)
                .as_ref()
                .map(|e| e.data[index])
        }
    }
    pub fn int(&self, index: usize) -> i32 {
        self.component(index).map_or(0, |v| unsafe { v.i32_ })
    }
    pub fn float(&self, index: usize) -> f32 {
        self.component(index).map_or(0.0, |v| unsafe { v.f32_ })
    }
    pub fn asked_int(&self, index: i32) -> i32 {
        let mut value = ArkUI_NumberValue { i32_: 0 };
        unsafe {
            OH_ArkUI_NodeEvent_GetNumberValue(self.0, index, &mut value);
            value.i32_
        }
    }
    pub fn asked_text(&self) -> String {
        const STEPS: [usize; 3] = [256, 16 << 10, 4 << 20];
        for size in STEPS {
            let mut buffer = vec![0u8; size];
            let (mut at, mut length) = (buffer.as_mut_ptr() as *mut c_char, size as i32);
            // It can report an error although it copied the text.
            unsafe { OH_ArkUI_NodeEvent_GetStringValue(self.0, 0, &mut at, &mut length) };
            let end = buffer.iter().position(|b| *b == 0).unwrap_or(size);
            if end + 1 < size {
                return String::from_utf8_lossy(&buffer[..end]).into_owned();
            }
        }
        String::new()
    }
    pub fn answer(&self, yes: bool) {
        let mut value = ArkUI_NumberValue { i32_: yes as i32 };
        unsafe { OH_ArkUI_NodeEvent_SetReturnNumberValue(self.0, &mut value, 1) };
    }
    pub fn text(&self) -> String {
        unsafe {
            OH_ArkUI_NodeEvent_GetStringAsyncEvent(self.0)
                .as_ref()
                .map_or_else(String::new, |e| copy(e.pStr))
        }
    }
    /// The text a keyboard shows that isn't committed yet.
    pub fn preview(&self) -> String {
        type Get = unsafe extern "C" fn(*mut ArkUI_NodeEvent) -> *mut ArkUI_TextChangeEvent;
        let Some(get) = symbol::<Get>(c"OH_ArkUI_NodeEvent_GetTextChangeEvent") else {
            return String::new();
        };
        unsafe {
            get(self.0)
                .as_ref()
                .map_or_else(String::new, |e| copy(e.pExtendStr))
        }
    }
}

unsafe fn copy(text: *const c_char) -> String {
    if text.is_null() {
        return String::new();
    }
    CStr::from_ptr(text).to_string_lossy().into_owned()
}

pub(crate) type Listener = (ArkUI_NodeEventType, Rc<dyn Fn(&ControlEvent)>);

impl Widget {
    pub fn control(kind: ArkUI_NodeType) -> Widget {
        let control = Widget::owning(platform::create(kind));
        control.set_focusable(true);
        control
    }

    /// Leaves its input to the widgets around it.
    pub fn set_passive(&self) {
        state(self).is_passive.set(true);
        platform::set_i32(
            self.node(),
            NODE_HIT_TEST_BEHAVIOR,
            &[ARKUI_HIT_TEST_MODE_NONE as i32],
        );
        platform::set_i32(self.node(), NODE_FOCUSABLE, &[0]);
    }

    /// Tells the window when it gets the focus or loses it, and of the keys it would take for itself.
    pub fn follow_focus(&self) {
        let weak = self.downgrade();
        self.on(NODE_ON_KEY_PRE_IME, move |event| {
            let input = unsafe { OH_ArkUI_NodeEvent_GetInputEvent(event.0) };
            if let Some(widget) = weak.upgrade().filter(|_| !input.is_null()) {
                crate::events::input(&crate::window::top_of(&widget), NODE_ON_KEY_EVENT, input);
            }
        });
        for (kind, has_focus) in [(NODE_ON_FOCUS, true), (NODE_ON_BLUR, false)] {
            let weak = self.downgrade();
            self.on(kind, move |_| {
                if let Some(widget) = weak.upgrade() {
                    Window::main().focus_moved(&widget, has_focus);
                }
            });
        }
    }

    pub fn on(&self, kind: ArkUI_NodeEventType, run: impl Fn(&ControlEvent) + 'static) {
        let mut listeners = state(self).listeners.borrow_mut();
        let node = self.node();
        unsafe {
            if listeners.is_empty() {
                node!(addNodeEventReceiver(node, Some(on_event)));
            }
            node!(registerNodeEvent(node, kind, kind as i32, node as *mut _));
        }
        listeners.push((kind, Rc::new(run)));
    }
}

extern "C" fn on_event(event: *mut ArkUI_NodeEvent) {
    let (node, kind) = unsafe {
        (
            OH_ArkUI_NodeEvent_GetUserData(event),
            OH_ArkUI_NodeEvent_GetEventType(event),
        )
    };
    let Some(widget) =
        Object::from_address(node as usize).and_then(|o| o.downcast::<Widget>().ok())
    else {
        return;
    };
    let listeners: Vec<_> = state(&widget)
        .listeners
        .borrow()
        .iter()
        .filter(|l| l.0 == kind)
        .map(|l| l.1.clone())
        .collect();
    if listeners.is_empty() {
        return;
    }
    listeners.iter().for_each(|l| l(&ControlEvent(event)));
    crate::widget::flush();
}

/// A modal dialog that is gone once it's closed or dismissed.
pub struct Dialog {
    handle: ArkUI_NativeDialogHandle,
    /// Its nodes are used while it closes.
    content: Vec<Widget>,
}

/// Longer than a dialog takes to fade away.
const CLOSING: std::time::Duration = std::time::Duration::from_secs(1);

fn dialogs() -> &'static ArkUI_NativeDialogAPI_1 {
    unsafe {
        let found = OH_ArkUI_QueryModuleInterfaceByName(
            ARKUI_NATIVE_DIALOG,
            c"ArkUI_NativeDialogAPI_1".as_ptr(),
        );
        &*(found as *const ArkUI_NativeDialogAPI_1)
    }
}

pub enum Place {
    Middle,
    /// With its corner here, in the CSS pixels of the window.
    At(f32, f32),
}

impl Dialog {
    /// Shows `parts`, the first of which holds the others.
    pub fn show(parts: Vec<Widget>, place: Place) -> Option<Dialog> {
        let api = dialogs();
        unsafe {
            let handle = api.create.unwrap()();
            if handle.is_null() {
                return None;
            }
            api.setContent.unwrap()(handle, parts.first()?.node());
            match place {
                Place::Middle => {
                    api.setContentAlignment.unwrap()(
                        handle,
                        ARKUI_ALIGNMENT_CENTER as i32,
                        0.0,
                        0.0,
                    );
                }
                Place::At(x, y) => {
                    api.enableCustomStyle.unwrap()(handle, true);
                    api.setMask.unwrap()(handle, 0, ptr::null());
                    api.setContentAlignment.unwrap()(
                        handle,
                        ARKUI_ALIGNMENT_TOP_START as i32,
                        x,
                        y,
                    );
                }
            }
            api.setModalMode.unwrap()(handle, true);
            api.setAutoCancel.unwrap()(handle, true);
            api.show.unwrap()(handle, false);
            Some(Dialog {
                handle,
                content: parts,
            })
        }
    }
}

impl Drop for Dialog {
    fn drop(&mut self) {
        let (handle, content) = (self.handle as usize, std::mem::take(&mut self.content));
        let api = dialogs();
        unsafe { api.close.unwrap()(self.handle) };
        crate::glib::timeout_add_local_once(CLOSING, move || {
            unsafe {
                api.removeContent.unwrap()(handle as ArkUI_NativeDialogHandle);
                api.dispose.unwrap()(handle as ArkUI_NativeDialogHandle);
            }
            drop(content);
        });
    }
}

pub fn fill(parent: &Widget, children: &[Widget]) {
    children.iter().for_each(|c| unsafe {
        node!(addChild(parent.node(), c.node()));
    });
}

/// Takes the keys for `top`: a text, as ArkUI passes a container's focus on to a control inside, or drops it.
fn key_node(top: &Widget) -> Node {
    let known = &state(top).key_node;
    if known.get().is_null() {
        let node = platform::create(ARKUI_NODE_TEXT);
        platform::set_i32(
            node,
            NODE_HIT_TEST_BEHAVIOR,
            &[ARKUI_HIT_TEST_MODE_NONE as i32],
        );
        platform::set_i32(
            node,
            NODE_ACCESSIBILITY_MODE,
            &[ARKUI_ACCESSIBILITY_MODE_DISABLED as i32],
        );
        unsafe { node!(addChild(top.node(), node)) };
        known.set(node);
    }
    known.get()
}

pub(crate) fn focus_target(widget: &Widget, top: impl FnOnce() -> Widget) -> Node {
    let s = state(widget);
    if s.paints.get() || s.is_passive.get() {
        key_node(&top())
    } else {
        widget.node()
    }
}
