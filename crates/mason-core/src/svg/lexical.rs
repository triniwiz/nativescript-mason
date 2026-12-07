//! SVG white space and numbers.

use crate::css::path::{is_wsp, Scanner};

/// SVG white space: space, tab, CR, LF and form feed.
pub(super) fn is_space(c: char) -> bool {
    c.is_ascii() && is_wsp(c as u8)
}

/// `s` without leading and trailing SVG white space.
pub(super) fn trim_space(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// `s` as one whole SVG number (sign, digits, optional fraction and exponent), else `None`.
pub(super) fn number(s: &str) -> Option<f64> {
    let mut sc = Scanner::new(s);
    let v = sc.number()?;
    sc.at_end().then_some(v)
}
