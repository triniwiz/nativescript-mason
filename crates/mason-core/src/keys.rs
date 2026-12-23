//! DOM `KeyboardEvent.code` names of physical keys.

use std::ffi::CStr;

/// The name of a Linux evdev key code; empty when it has none.
pub fn code_from_evdev(code: u32) -> &'static CStr {
    lookup(code, &EVDEV_EXTENDED)
}

/// The name of a PC scan code (set 1), `extended` for those sent with an E0 prefix.
pub fn code_from_scan(scan: u32, extended: bool) -> &'static CStr {
    match (scan, extended) {
        (0x45, true) => c"NumLock",
        (0x45, false) => c"Pause",
        (_, true) => find(scan, &SCAN_EXTENDED),
        // the main block numbers its keys as evdev does
        _ => lookup(scan, &[]),
    }
}

fn lookup(code: u32, rest: &[(u32, &'static CStr)]) -> &'static CStr {
    CODES.get(code as usize).copied().unwrap_or_else(|| find(code, rest))
}

fn find(code: u32, table: &[(u32, &'static CStr)]) -> &'static CStr {
    table.iter().find(|(c, _)| *c == code).map_or(c"", |(_, name)| name)
}

#[rustfmt::skip]
const CODES: [&CStr; 89] = [
    c"", c"Escape", c"Digit1", c"Digit2", c"Digit3", c"Digit4", c"Digit5", c"Digit6", c"Digit7", c"Digit8", c"Digit9", c"Digit0",
    c"Minus", c"Equal", c"Backspace", c"Tab", c"KeyQ", c"KeyW", c"KeyE", c"KeyR", c"KeyT", c"KeyY", c"KeyU", c"KeyI", c"KeyO", c"KeyP",
    c"BracketLeft", c"BracketRight", c"Enter", c"ControlLeft", c"KeyA", c"KeyS", c"KeyD", c"KeyF", c"KeyG", c"KeyH", c"KeyJ", c"KeyK",
    c"KeyL", c"Semicolon", c"Quote", c"Backquote", c"ShiftLeft", c"Backslash", c"KeyZ", c"KeyX", c"KeyC", c"KeyV", c"KeyB", c"KeyN",
    c"KeyM", c"Comma", c"Period", c"Slash", c"ShiftRight", c"NumpadMultiply", c"AltLeft", c"Space", c"CapsLock", c"F1", c"F2", c"F3",
    c"F4", c"F5", c"F6", c"F7", c"F8", c"F9", c"F10", c"NumLock", c"ScrollLock", c"Numpad7", c"Numpad8", c"Numpad9", c"NumpadSubtract",
    c"Numpad4", c"Numpad5", c"Numpad6", c"NumpadAdd", c"Numpad1", c"Numpad2", c"Numpad3", c"Numpad0", c"NumpadDecimal", c"", c"",
    c"IntlBackslash", c"F11", c"F12",
];

const EVDEV_EXTENDED: [(u32, &CStr); 21] = [
    (96, c"NumpadEnter"),
    (97, c"ControlRight"),
    (98, c"NumpadDivide"),
    (99, c"PrintScreen"),
    (100, c"AltRight"),
    (102, c"Home"),
    (103, c"ArrowUp"),
    (104, c"PageUp"),
    (105, c"ArrowLeft"),
    (106, c"ArrowRight"),
    (107, c"End"),
    (108, c"ArrowDown"),
    (109, c"PageDown"),
    (110, c"Insert"),
    (111, c"Delete"),
    (117, c"NumpadEqual"),
    (119, c"Pause"),
    (125, c"MetaLeft"),
    (126, c"MetaRight"),
    (127, c"ContextMenu"),
    (121, c"NumpadComma"),
];

const SCAN_EXTENDED: [(u32, &CStr); 18] = [
    (0x1C, c"NumpadEnter"),
    (0x1D, c"ControlRight"),
    (0x35, c"NumpadDivide"),
    (0x37, c"PrintScreen"),
    (0x38, c"AltRight"),
    (0x47, c"Home"),
    (0x48, c"ArrowUp"),
    (0x49, c"PageUp"),
    (0x4B, c"ArrowLeft"),
    (0x4D, c"ArrowRight"),
    (0x4F, c"End"),
    (0x50, c"ArrowDown"),
    (0x51, c"PageDown"),
    (0x52, c"Insert"),
    (0x53, c"Delete"),
    (0x5B, c"MetaLeft"),
    (0x5C, c"MetaRight"),
    (0x5D, c"ContextMenu"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_the_physical_key() {
        assert_eq!(code_from_evdev(30), c"KeyA");
        assert_eq!(code_from_evdev(103), c"ArrowUp");
        assert_eq!(code_from_evdev(250), c"");
        assert_eq!(code_from_scan(0x1E, false), c"KeyA");
        assert_eq!(code_from_scan(0x58, false), c"F12");
        assert_eq!(code_from_scan(0x48, false), c"Numpad8");
        assert_eq!(code_from_scan(0x48, true), c"ArrowUp");
        assert_eq!(code_from_scan(0x1C, true), c"NumpadEnter");
        assert_eq!(code_from_scan(0x7F, true), c"");
    }
}
