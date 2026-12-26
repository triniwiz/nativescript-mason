//! `list-style-type` keywords and the counters they number items with.

pub const TYPES: [(&str, u8); 13] = [
    ("none", 0),
    ("disc", 2),
    ("circle", 3),
    ("square", 4),
    ("decimal", 5),
    ("decimal-leading-zero", 6),
    ("lower-alpha", 7),
    ("lower-latin", 7),
    ("upper-alpha", 8),
    ("upper-latin", 8),
    ("lower-roman", 9),
    ("upper-roman", 10),
    ("lower-greek", 11),
];

const GREEK: [char; 24] = [
    'α', 'β', 'γ', 'δ', 'ε', 'ζ', 'η', 'θ', 'ι', 'κ', 'λ', 'μ', 'ν', 'ξ', 'ο', 'π', 'ρ', 'σ', 'τ',
    'υ', 'φ', 'χ', 'ψ', 'ω',
];

const ROMAN: [(i32, &str); 13] = [
    (1000, "m"),
    (900, "cm"),
    (500, "d"),
    (400, "cd"),
    (100, "c"),
    (90, "xc"),
    (50, "l"),
    (40, "xl"),
    (10, "x"),
    (9, "ix"),
    (5, "v"),
    (4, "iv"),
    (1, "i"),
];

fn alphabetic(index: i32, letters: &[char]) -> Option<String> {
    let mut rest = usize::try_from(index).ok().filter(|&n| n > 0)?;
    let mut out = Vec::new();
    while rest > 0 {
        rest -= 1;
        out.push(letters[rest % letters.len()]);
        rest /= letters.len();
    }
    Some(out.iter().rev().collect())
}

fn latin(index: i32) -> Option<String> {
    alphabetic(index, &('a'..='z').collect::<Vec<_>>())
}

fn roman(index: i32) -> Option<String> {
    if !(1..=3999).contains(&index) {
        return None;
    }
    let mut rest = index;
    let mut out = String::new();
    for (value, digits) in ROMAN {
        while rest >= value {
            out.push_str(digits);
            rest -= value;
        }
    }
    Some(out)
}

/// The text of a numbered marker, `None` for the types drawn as a shape. A number its counter
/// can't show is written in decimal.
pub fn text(kind: u8, index: i32) -> Option<String> {
    let counter = match kind {
        5 => None,
        6 if index < 0 => Some(format!("-{:02}", index.unsigned_abs())),
        6 => Some(format!("{index:02}")),
        7 => latin(index),
        8 => latin(index).map(|s| s.to_uppercase()),
        9 => roman(index),
        10 => roman(index).map(|s| s.to_uppercase()),
        11 => alphabetic(index, &GREEK),
        _ => return None,
    };
    Some(counter.unwrap_or_else(|| index.to_string()) + ".")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(kind: u8, indices: &[i32]) -> Vec<String> {
        indices.iter().map(|&i| text(kind, i).unwrap()).collect()
    }

    #[test]
    fn counters() {
        assert_eq!(all(5, &[1, 12]), ["1.", "12."]);
        assert_eq!(all(6, &[1, 9, 10, 100, -3]), ["01.", "09.", "10.", "100.", "-03."]);
        assert_eq!(all(7, &[1, 26, 27, 52, 703]), ["a.", "z.", "aa.", "az.", "aaa."]);
        assert_eq!(all(8, &[2, 28]), ["B.", "AB."]);
        assert_eq!(all(9, &[4, 9, 14, 1994]), ["iv.", "ix.", "xiv.", "mcmxciv."]);
        assert_eq!(all(10, &[3, 40]), ["III.", "XL."]);
        assert_eq!(all(11, &[1, 18, 24, 25]), ["α.", "σ.", "ω.", "αα."]);
    }

    #[test]
    fn a_number_out_of_range_is_decimal() {
        assert_eq!(all(7, &[0, -1]), ["0.", "-1."]);
        assert_eq!(all(9, &[0, 4000]), ["0.", "4000."]);
    }

    #[test]
    fn shapes_have_no_text() {
        assert!((0..=4).all(|kind| text(kind, 1).is_none()));
        assert_eq!(text(12, 1), None);
    }
}
