//! ArkUI nodes, and the callbacks that let the app run what is queued here.

use crate::ops::Backdrop;
use crate::sys::*;
use std::cell::{Cell, OnceCell};
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr;

pub type Node = ArkUI_NodeHandle;

const RTLD_LAZY: i32 = 1;

extern "C" {
    fn dlopen(name: *const c_char, flags: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// A system function that came after the oldest supported version.
pub fn symbol<F: Copy>(name: &CStr) -> Option<F> {
    find(ptr::null_mut(), name)
}

pub fn symbol_in<F: Copy>(library: &CStr, name: &CStr) -> Option<F> {
    let library = unsafe { dlopen(library.as_ptr(), RTLD_LAZY) };
    if library.is_null() {
        None
    } else {
        find(library, name)
    }
}

fn find<F: Copy>(library: *mut c_void, name: &CStr) -> Option<F> {
    let found = unsafe { dlsym(library, name.as_ptr()) };
    (!found.is_null()).then(|| unsafe { std::mem::transmute_copy(&found) })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wake {
    /// Once the running script is done.
    Draw = 0,
    /// With the next frame.
    Frame = 1,
    /// After some milliseconds.
    Timer = 2,
}

pub type WakeCallback = extern "C" fn(kind: i32, milliseconds: f64);

thread_local! {
    static API: OnceCell<&'static ArkUI_NativeNodeAPI_1> = const { OnceCell::new() };
    static DENSITY: Cell<f32> = const { Cell::new(1.0) };
    static WAKE: Cell<Option<WakeCallback>> = const { Cell::new(None) };
    static AWAKE: Cell<[bool; 2]> = const { Cell::new([false; 2]) };
}

pub fn set_wake(callback: Option<WakeCallback>) {
    WAKE.with(|w| w.set(callback));
}

pub fn wake(kind: Wake, milliseconds: f64) {
    if kind != Wake::Timer {
        let mut awake = AWAKE.with(Cell::get);
        if std::mem::replace(&mut awake[kind as usize], true) {
            return;
        }
        AWAKE.with(|a| a.set(awake));
    }
    if let Some(callback) = WAKE.with(Cell::get) {
        callback(kind as i32, milliseconds);
    }
}

pub fn woken(kind: Wake) {
    if kind != Wake::Timer {
        let mut awake = AWAKE.with(Cell::get);
        awake[kind as usize] = false;
        AWAKE.with(|a| a.set(awake));
    }
}

/// Pixels in a CSS pixel.
pub fn density() -> f32 {
    DENSITY.with(Cell::get)
}

pub fn set_density(density: f32) {
    if density > 0.0 {
        DENSITY.with(|d| d.set(density));
    }
}

pub fn api() -> &'static ArkUI_NativeNodeAPI_1 {
    API.with(|api| {
        *api.get_or_init(|| unsafe {
            let found = OH_ArkUI_QueryModuleInterfaceByName(
                ARKUI_NATIVE_NODE,
                c"ArkUI_NativeNodeAPI_1".as_ptr(),
            );
            &*(found as *const ArkUI_NativeNodeAPI_1)
        })
    })
}

#[macro_export]
macro_rules! node {
    ($name:ident($($arg:expr),*)) => {
        ($crate::platform::api().$name.unwrap())($($arg),*)
    };
}

/// A node whose lengths are in px.
pub fn create(kind: ArkUI_NodeType) -> Node {
    unsafe {
        let node = node!(createNode(kind));
        node!(setLengthMetricUnit(node, ARKUI_LENGTH_METRIC_UNIT_PX));
        node
    }
}

pub fn set_values(
    node: Node,
    attribute: ArkUI_NodeAttributeType,
    values: &[ArkUI_NumberValue],
    string: Option<&str>,
    object: *mut c_void,
) -> bool {
    let string = string.map(|s| CString::new(s.replace('\0', "")).unwrap_or_default());
    let item = ArkUI_AttributeItem {
        value: values.as_ptr(),
        size: values.len() as i32,
        string: string.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
        object,
    };
    unsafe { node!(setAttribute(node, attribute, &item)) == 0 }
}

pub fn set_f32(node: Node, attribute: ArkUI_NodeAttributeType, values: &[f32]) -> bool {
    let values: Vec<ArkUI_NumberValue> = values
        .iter()
        .map(|v| ArkUI_NumberValue { f32_: *v })
        .collect();
    set_values(node, attribute, &values, None, ptr::null_mut())
}

pub fn set_i32(node: Node, attribute: ArkUI_NodeAttributeType, values: &[i32]) -> bool {
    let values: Vec<ArkUI_NumberValue> = values
        .iter()
        .map(|v| ArkUI_NumberValue { i32_: *v })
        .collect();
    set_values(node, attribute, &values, None, ptr::null_mut())
}

pub fn set_u32(node: Node, attribute: ArkUI_NodeAttributeType, values: &[u32]) -> bool {
    let values: Vec<ArkUI_NumberValue> = values
        .iter()
        .map(|v| ArkUI_NumberValue { u32_: *v })
        .collect();
    set_values(node, attribute, &values, None, ptr::null_mut())
}

pub fn set_string(node: Node, attribute: ArkUI_NodeAttributeType, value: &str) -> bool {
    set_values(node, attribute, &[], Some(value), ptr::null_mut())
}

pub fn blurs_backdrops() -> bool {
    thread_local! {
        static BLURS: OnceCell<bool> = const { OnceCell::new() };
    }
    BLURS.with(|blurs| {
        *blurs.get_or_init(|| {
            let node = create(ARKUI_NODE_CUSTOM);
            let is_set = set_f32(node, NODE_BACKDROP_BLUR, &[1.0]);
            unsafe { node!(disposeNode(node)) };
            is_set
        })
    })
}

pub(crate) fn set_backdrop(node: Node, backdrop: Option<Backdrop>) {
    let Some(Backdrop { sigma, corners }) = backdrop else {
        reset(node, NODE_BACKDROP_BLUR);
        reset(node, NODE_BORDER_RADIUS);
        return;
    };
    let d = density();
    let [tl, tr, br, bl] = corners.map(|c| c * d);
    set_f32(node, NODE_BORDER_RADIUS, &[tl, tr, bl, br]);
    let radius = ((sigma * d - 0.5) * 3f32.sqrt()).max(0.0);
    set_f32(node, NODE_BACKDROP_BLUR, &[radius]);
}

pub fn reset(node: Node, attribute: ArkUI_NodeAttributeType) {
    unsafe { node!(resetAttribute(node, attribute)) };
}

fn item<'a>(node: Node, attribute: ArkUI_NodeAttributeType) -> Option<&'a ArkUI_AttributeItem> {
    unsafe { node!(getAttribute(node, attribute)).as_ref() }
}

fn number(
    node: Node,
    attribute: ArkUI_NodeAttributeType,
    index: usize,
) -> Option<ArkUI_NumberValue> {
    let item = item(node, attribute)?;
    (index < item.size.max(0) as usize && !item.value.is_null())
        .then(|| unsafe { *item.value.add(index) })
}

pub fn get_f32(node: Node, attribute: ArkUI_NodeAttributeType, index: usize) -> Option<f32> {
    number(node, attribute, index).map(|v| unsafe { v.f32_ })
}

pub fn get_i32(node: Node, attribute: ArkUI_NodeAttributeType, index: usize) -> Option<i32> {
    number(node, attribute, index).map(|v| unsafe { v.i32_ })
}

pub fn get_string(node: Node, attribute: ArkUI_NodeAttributeType) -> Option<String> {
    let string = item(node, attribute)?.string;
    (!string.is_null()).then(|| unsafe { CStr::from_ptr(string).to_string_lossy().into_owned() })
}

/// The size ArkUI gives a node of its own, in CSS pixels; a negative limit is none.
pub fn natural_size(node: Node, max_width: f32, max_height: f32) -> (f32, f32) {
    let px = |v: f32| {
        if v < 0.0 {
            i32::MAX
        } else {
            (v * density()).round() as i32
        }
    };
    unsafe {
        let constraint = OH_ArkUI_LayoutConstraint_Create();
        OH_ArkUI_LayoutConstraint_SetMinWidth(constraint, 0);
        OH_ArkUI_LayoutConstraint_SetMinHeight(constraint, 0);
        OH_ArkUI_LayoutConstraint_SetMaxWidth(constraint, px(max_width));
        OH_ArkUI_LayoutConstraint_SetMaxHeight(constraint, px(max_height));
        OH_ArkUI_LayoutConstraint_SetPercentReferenceWidth(constraint, px(max_width));
        OH_ArkUI_LayoutConstraint_SetPercentReferenceHeight(constraint, px(max_height));
        node!(measureNode(node, constraint));
        OH_ArkUI_LayoutConstraint_Dispose(constraint);
        let size = node!(getMeasuredSize(node));
        (
            size.width as f32 / density(),
            size.height as f32 / density(),
        )
    }
}

/// A node's place in its window, in CSS pixels.
pub fn position_in_window(node: Node) -> (f32, f32) {
    let mut at = ArkUI_IntOffset { x: 0, y: 0 };
    unsafe { OH_ArkUI_NodeUtils_GetPositionWithTranslateInWindow(node, &mut at) };
    (at.x as f32 / density(), at.y as f32 / density())
}

/// The height of the screen, in CSS pixels.
pub fn screen_height() -> f32 {
    let mut height = 0;
    unsafe { OH_NativeDisplayManager_GetDefaultDisplayHeight(&mut height) };
    height as f32 / density()
}
