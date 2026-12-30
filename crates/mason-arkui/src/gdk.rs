//! Colours, textures and input events.

use crate::glib::{translate::IntoGlib, Bytes};
pub use crate::image::Texture;
use crate::ops::Bitmap;
use crate::sys::*;
use std::cell::Cell;
use std::ffi::{c_void, CStr, CString, NulError};
use std::ops::{BitAnd, BitOr, BitOrAssign};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RGBA([f32; 4]);

impl RGBA {
    pub const BLACK: RGBA = RGBA([0.0, 0.0, 0.0, 1.0]);
    pub const TRANSPARENT: RGBA = RGBA([0.0; 4]);

    pub const fn new(red: f32, green: f32, blue: f32, alpha: f32) -> RGBA {
        RGBA([red, green, blue, alpha])
    }
    pub fn red(&self) -> f32 {
        self.0[0]
    }
    pub fn green(&self) -> f32 {
        self.0[1]
    }
    pub fn blue(&self) -> f32 {
        self.0[2]
    }
    pub fn alpha(&self) -> f32 {
        self.0[3]
    }
    pub fn argb(&self) -> u32 {
        let [r, g, b, a] = self.0.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u32);
        a << 24 | r << 16 | g << 8 | b
    }
    /// The colour `t` of the way to `to`, with colours counting by their opacity.
    pub(crate) fn mix(&self, to: &RGBA, t: f32) -> RGBA {
        let alpha = self.alpha() + (to.alpha() - self.alpha()) * t;
        if alpha <= 0.0 {
            return RGBA::TRANSPARENT;
        }
        let part =
            |i: usize| (self.0[i] * self.alpha() * (1.0 - t) + to.0[i] * to.alpha() * t) / alpha;
        RGBA([part(0), part(1), part(2), alpha])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryFormat {
    B8g8r8a8Premultiplied,
}

pub struct MemoryTexture;

impl MemoryTexture {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(
        width: i32,
        height: i32,
        _format: MemoryFormat,
        bytes: &Bytes,
        stride: usize,
    ) -> Texture {
        let bitmap = Bitmap::new(width, height);
        let row = bitmap.stride();
        for (y, line) in bytes
            .chunks(stride)
            .take(bitmap.height as usize)
            .enumerate()
        {
            let count = row.min(line.len());
            unsafe {
                std::ptr::copy_nonoverlapping(line.as_ptr(), bitmap.pixels().add(y * row), count)
            };
        }
        Texture::from_bitmap(bitmap)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModifierType(u32);

impl ModifierType {
    pub(crate) const NONE: ModifierType = ModifierType(0);
    pub const SHIFT_MASK: ModifierType = ModifierType(1);
    pub const CONTROL_MASK: ModifierType = ModifierType(1 << 2);
    pub const ALT_MASK: ModifierType = ModifierType(1 << 3);
    pub const BUTTON1_MASK: ModifierType = ModifierType(1 << 8);
    pub const BUTTON2_MASK: ModifierType = ModifierType(1 << 9);
    pub const BUTTON3_MASK: ModifierType = ModifierType(1 << 10);
    pub const SUPER_MASK: ModifierType = ModifierType(1 << 26);
    pub const META_MASK: ModifierType = ModifierType(1 << 28);

    pub fn contains(&self, other: ModifierType) -> bool {
        self.0 & other.0 == other.0
    }
    pub(crate) fn set(&mut self, other: ModifierType, on: bool) {
        self.0 = if on {
            self.0 | other.0
        } else {
            self.0 & !other.0
        };
    }
}

impl BitOr for ModifierType {
    type Output = ModifierType;
    fn bitor(self, other: ModifierType) -> ModifierType {
        ModifierType(self.0 | other.0)
    }
}

impl BitOrAssign for ModifierType {
    fn bitor_assign(&mut self, other: ModifierType) {
        self.0 |= other.0;
    }
}

impl BitAnd for ModifierType {
    type Output = ModifierType;
    fn bitand(self, other: ModifierType) -> ModifierType {
        ModifierType(self.0 & other.0)
    }
}

/// A character, or a key that has none by its X11 name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Named(&'static str),
}

#[allow(non_upper_case_globals)]
impl Key {
    pub const a: Key = Key::Char('a');
    pub const c: Key = Key::Char('c');

    pub fn to_unicode(&self) -> Option<char> {
        match self {
            Key::Char(c) => Some(*c),
            Key::Named(_) => None,
        }
    }
    pub fn name(&self) -> Option<&'static str> {
        match self {
            Key::Char(_) => None,
            Key::Named(name) => Some(name),
        }
    }
    pub fn to_lower(&self) -> Key {
        match self {
            Key::Char(c) => Key::Char(c.to_ascii_lowercase()),
            named => *named,
        }
    }
}

/// ArkUI's key codes with their evdev ones, and the names of those that aren't characters.
#[rustfmt::skip]
const NAMED_KEYS: [(ArkUI_KeyCode, u32, &str); 58] = [
    (ARKUI_KEYCODE_DPAD_UP, 103, "Up"), (ARKUI_KEYCODE_DPAD_DOWN, 108, "Down"),
    (ARKUI_KEYCODE_DPAD_LEFT, 105, "Left"), (ARKUI_KEYCODE_DPAD_RIGHT, 106, "Right"),
    (ARKUI_KEYCODE_ALT_LEFT, 56, "Alt_L"), (ARKUI_KEYCODE_ALT_RIGHT, 100, "Alt_R"),
    (ARKUI_KEYCODE_SHIFT_LEFT, 42, "Shift_L"), (ARKUI_KEYCODE_SHIFT_RIGHT, 54, "Shift_R"),
    (ARKUI_KEYCODE_CTRL_LEFT, 29, "Control_L"), (ARKUI_KEYCODE_CTRL_RIGHT, 97, "Control_R"),
    (ARKUI_KEYCODE_META_LEFT, 125, "Super_L"), (ARKUI_KEYCODE_META_RIGHT, 126, "Super_R"),
    (ARKUI_KEYCODE_TAB, 15, "Tab"), (ARKUI_KEYCODE_ENTER, 28, "Return"),
    (ARKUI_KEYCODE_DEL, 14, "BackSpace"), (ARKUI_KEYCODE_FORWARD_DEL, 111, "Delete"),
    (ARKUI_KEYCODE_MENU, 127, "Menu"), (ARKUI_KEYCODE_PAGE_UP, 104, "Page_Up"),
    (ARKUI_KEYCODE_PAGE_DOWN, 109, "Page_Down"), (ARKUI_KEYCODE_ESCAPE, 1, "Escape"),
    (ARKUI_KEYCODE_CAPS_LOCK, 58, "Caps_Lock"), (ARKUI_KEYCODE_SCROLL_LOCK, 70, "Scroll_Lock"),
    (ARKUI_KEYCODE_SYSRQ, 99, "Print"), (ARKUI_KEYCODE_BREAK, 119, "Pause"),
    (ARKUI_KEYCODE_MOVE_HOME, 102, "Home"), (ARKUI_KEYCODE_MOVE_END, 107, "End"),
    (ARKUI_KEYCODE_INSERT, 110, "Insert"), (ARKUI_KEYCODE_NUM_LOCK, 69, "Num_Lock"),
    (ARKUI_KEYCODE_NUMPAD_ENTER, 96, "Return"),
    (ARKUI_KEYCODE_F1, 59, "F1"), (ARKUI_KEYCODE_F2, 60, "F2"), (ARKUI_KEYCODE_F3, 61, "F3"),
    (ARKUI_KEYCODE_F4, 62, "F4"), (ARKUI_KEYCODE_F5, 63, "F5"), (ARKUI_KEYCODE_F6, 64, "F6"),
    (ARKUI_KEYCODE_F7, 65, "F7"), (ARKUI_KEYCODE_F8, 66, "F8"), (ARKUI_KEYCODE_F9, 67, "F9"),
    (ARKUI_KEYCODE_F10, 68, "F10"), (ARKUI_KEYCODE_F11, 87, "F11"), (ARKUI_KEYCODE_F12, 88, "F12"),
    (ARKUI_KEYCODE_NUMPAD_0, 82, "0"), (ARKUI_KEYCODE_NUMPAD_1, 79, "1"), (ARKUI_KEYCODE_NUMPAD_2, 80, "2"),
    (ARKUI_KEYCODE_NUMPAD_3, 81, "3"), (ARKUI_KEYCODE_NUMPAD_4, 75, "4"), (ARKUI_KEYCODE_NUMPAD_5, 76, "5"),
    (ARKUI_KEYCODE_NUMPAD_6, 77, "6"), (ARKUI_KEYCODE_NUMPAD_7, 71, "7"), (ARKUI_KEYCODE_NUMPAD_8, 72, "8"),
    (ARKUI_KEYCODE_NUMPAD_9, 73, "9"), (ARKUI_KEYCODE_NUMPAD_DIVIDE, 98, "/"),
    (ARKUI_KEYCODE_NUMPAD_MULTIPLY, 55, "*"), (ARKUI_KEYCODE_NUMPAD_SUBTRACT, 74, "-"),
    (ARKUI_KEYCODE_NUMPAD_ADD, 78, "+"), (ARKUI_KEYCODE_NUMPAD_DOT, 83, "."),
    (ARKUI_KEYCODE_NUMPAD_COMMA, 121, ","), (ARKUI_KEYCODE_NUMPAD_EQUALS, 117, "="),
];

/// Characters of a US keyboard, plain and with Shift.
#[rustfmt::skip]
const CHARACTER_KEYS: [(ArkUI_KeyCode, u32, char, char); 12] = [
    (ARKUI_KEYCODE_SPACE, 57, ' ', ' '), (ARKUI_KEYCODE_COMMA, 51, ',', '<'),
    (ARKUI_KEYCODE_PERIOD, 52, '.', '>'), (ARKUI_KEYCODE_GRAVE, 41, '`', '~'),
    (ARKUI_KEYCODE_MINUS, 12, '-', '_'), (ARKUI_KEYCODE_EQUALS, 13, '=', '+'),
    (ARKUI_KEYCODE_LEFT_BRACKET, 26, '[', '{'), (ARKUI_KEYCODE_RIGHT_BRACKET, 27, ']', '}'),
    (ARKUI_KEYCODE_BACKSLASH, 43, '\\', '|'), (ARKUI_KEYCODE_SEMICOLON, 39, ';', ':'),
    (ARKUI_KEYCODE_APOSTROPHE, 40, '\'', '"'), (ARKUI_KEYCODE_SLASH, 53, '/', '?'),
];

const LETTERS: [u32; 26] = [
    30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45,
    21, 44,
];
const SHIFTED_DIGITS: &[u8; 10] = b")!@#$%^&*(";

/// The key and its evdev code. `typed` is what the keyboard's own layout makes of it, if known.
pub(crate) fn key_of(code: ArkUI_KeyCode, typed: Option<char>, shift: bool) -> (Key, u32) {
    if let Some((_, evdev, name)) = NAMED_KEYS.iter().find(|k| k.0 == code) {
        let mut chars = name.chars();
        return match (chars.next(), chars.next()) {
            (Some(c), None) => (Key::Char(c), *evdev),
            _ => (Key::Named(name), *evdev),
        };
    }
    let known = |plain: char, shifted: char| {
        Key::Char(typed.unwrap_or(if shift { shifted } else { plain }))
    };
    if let Some((_, evdev, plain, shifted)) = CHARACTER_KEYS.iter().find(|k| k.0 == code) {
        return (known(*plain, *shifted), *evdev);
    }
    if (ARKUI_KEYCODE_A..=ARKUI_KEYCODE_Z).contains(&code) {
        let i = (code - ARKUI_KEYCODE_A) as usize;
        let c = (b'a' + i as u8) as char;
        return (known(c, c.to_ascii_uppercase()), LETTERS[i]);
    }
    if (ARKUI_KEYCODE_0..=ARKUI_KEYCODE_9).contains(&code) {
        let i = (code - ARKUI_KEYCODE_0) as usize;
        return (
            known((b'0' + i as u8) as char, SHIFTED_DIGITS[i] as char),
            if i == 0 { 11 } else { i as u32 + 1 },
        );
    }
    (typed.map_or(Key::Named("Unidentified"), Key::Char), 0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventType {
    MotionNotify,
    ButtonPress,
    ButtonRelease,
    KeyPress,
    KeyRelease,
    Scroll,
    TouchBegin,
    TouchUpdate,
    TouchEnd,
    TouchCancel,
}

impl IntoGlib for EventType {
    fn into_glib(self) -> i32 {
        self as i32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceToolType {
    Unknown,
    Pen,
    Eraser,
}

#[derive(Clone, Copy, Debug)]
pub struct DeviceTool(DeviceToolType);

impl DeviceTool {
    pub fn tool_type(&self) -> DeviceToolType {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxisUse {
    Pressure,
}

/// One touch, from when it begins until it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EventSequence(pub(crate) usize);

impl EventSequence {
    pub fn as_ptr(&self) -> *const () {
        self.0 as *const ()
    }
}

#[derive(Debug)]
pub(crate) struct EventData {
    pub kind: EventType,
    /// Milliseconds.
    pub time: u32,
    /// In the window.
    pub at: (f64, f64),
    pub modifiers: ModifierType,
    pub button: u32,
    pub pressure: Option<f64>,
    pub tool: DeviceToolType,
    pub sequence: Option<EventSequence>,
    pub scroll: (f64, f64),
}

#[derive(Clone, Debug)]
#[repr(transparent)]
pub struct Event(pub(crate) Rc<EventData>);

#[derive(Clone, Debug)]
#[repr(transparent)]
pub struct ButtonEvent(Event);

impl ButtonEvent {
    pub fn button(&self) -> u32 {
        self.0 .0.button
    }
}

pub trait EventKind {
    fn matches(kind: EventType) -> bool;
}

impl EventKind for ButtonEvent {
    fn matches(kind: EventType) -> bool {
        matches!(kind, EventType::ButtonPress | EventType::ButtonRelease)
    }
}

impl Event {
    pub fn as_ptr(&self) -> *const () {
        Rc::as_ptr(&self.0) as *const ()
    }
    pub fn event_type(&self) -> EventType {
        self.0.kind
    }
    pub fn time(&self) -> u32 {
        self.0.time
    }
    pub fn position(&self) -> Option<(f64, f64)> {
        Some(self.0.at)
    }
    pub fn modifier_state(&self) -> ModifierType {
        self.0.modifiers
    }
    pub fn axis(&self, _use: AxisUse) -> Option<f64> {
        self.0.pressure
    }
    pub fn device_tool(&self) -> Option<DeviceTool> {
        (self.0.tool != DeviceToolType::Unknown).then_some(DeviceTool(self.0.tool))
    }
    pub fn event_sequence(&self) -> EventSequence {
        self.0.sequence.unwrap_or(EventSequence(0))
    }
    pub(crate) fn is_touch(&self) -> bool {
        self.0.sequence.is_some()
    }
    pub fn downcast_ref<T: EventKind>(&self) -> Option<&T> {
        T::matches(self.0.kind).then(|| unsafe { &*(self as *const Event as *const T) })
    }
}

/// Counts frames for the callbacks run with them.
#[derive(Clone, Debug)]
pub struct FrameClock;

thread_local! {
    static FRAME: Cell<(i64, i64)> = const { Cell::new((0, 0)) };
}

impl FrameClock {
    pub(crate) fn next() {
        FRAME.with(|f| f.set((f.get().0 + 1, crate::glib::monotonic_time())));
    }
    /// Microseconds.
    pub fn frame_time(&self) -> i64 {
        FRAME.with(Cell::get).1
    }
    pub fn frame_counter(&self) -> i64 {
        FRAME.with(Cell::get).0
    }
}

pub struct Clipboard;

impl Clipboard {
    pub fn set_text(&self, text: &str) {
        let _ = copy(text);
    }
}

fn copy(text: &str) -> Result<(), NulError> {
    let text = CString::new(text)?;
    unsafe {
        let plain = OH_UdsPlainText_Create();
        OH_UdsPlainText_SetContent(plain, text.as_ptr());
        let record = OH_UdmfRecord_Create();
        OH_UdmfRecord_AddPlainText(record, plain);
        let data = OH_UdmfData_Create();
        OH_UdmfData_AddRecord(data, record);
        paste_in(data);
        OH_UdmfData_Destroy(data);
        OH_UdmfRecord_Destroy(record);
        OH_UdsPlainText_Destroy(plain);
    }
    Ok(())
}

unsafe fn paste_in(data: *mut OH_UdmfData) -> Option<()> {
    use crate::platform::symbol_in;
    const LIBRARY: &CStr = c"libpasteboard.so";
    let create =
        symbol_in::<unsafe extern "C" fn() -> *mut c_void>(LIBRARY, c"OH_Pasteboard_Create")?;
    let set_data = symbol_in::<unsafe extern "C" fn(*mut c_void, *mut OH_UdmfData) -> i32>(
        LIBRARY,
        c"OH_Pasteboard_SetData",
    )?;
    let destroy =
        symbol_in::<unsafe extern "C" fn(*mut c_void)>(LIBRARY, c"OH_Pasteboard_Destroy")?;
    let pasteboard = create();
    set_data(pasteboard, data);
    destroy(pasteboard);
    Some(())
}
