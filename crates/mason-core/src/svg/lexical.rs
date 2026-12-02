//! White space and number literals as the platform parsers read them.

/// Java regex `\s`.
pub(super) fn is_java_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r')
}

/// JVM `Char.isWhitespace`: Unicode spaces plus U+001C..U+001F, without U+0085.
pub(super) fn is_jvm_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || ('\x1c'..='\x1f').contains(&c)
}

/// Trims [`is_jvm_space`] white space, as the platform parsers do.
pub(super) fn jvm_trim(s: &str) -> &str {
    s.trim_matches(is_jvm_space)
}

/// The number text of a JVM float literal (`1.5`, `.5e3`, `2f`, `NaN`), without its suffix.
fn jvm_float_text(s: &str) -> Option<&str> {
    let t = s.trim_matches(|c: char| c <= ' ');
    let b = t.as_bytes();
    let mut i = usize::from(matches!(b.first(), Some(b'+' | b'-')));
    if matches!(&t[i..], "NaN" | "Infinity") {
        return Some(t);
    }
    let mut digits = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if i < b.len() && matches!(b[i], b'e' | b'E') {
        i += 1;
        if i < b.len() && matches!(b[i], b'+' | b'-') {
            i += 1;
        }
        let exp = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp {
            return None;
        }
    }
    let end = i;
    if i < b.len() && matches!(b[i], b'f' | b'F' | b'd' | b'D') {
        i += 1;
    }
    (i == b.len()).then(|| &t[..end])
}

/// A JVM float literal as `f32`; `None` when invalid.
pub(super) fn to_float(s: &str) -> Option<f32> {
    jvm_float_text(s)?.parse().ok()
}

/// A JVM float literal as `f64`; `None` when invalid.
pub(super) fn to_double(s: &str) -> Option<f64> {
    jvm_float_text(s)?.parse().ok()
}
