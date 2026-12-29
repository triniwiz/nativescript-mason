//! What `<input>` and `<select>` hold, whichever controls show them.

pub const TEXT: i32 = 0;
pub const BUTTON: i32 = 1;
pub const CHECKBOX: i32 = 2;
pub const PASSWORD: i32 = 4;
pub const RADIO: i32 = 6;
pub const NUMBER: i32 = 7;
pub const RANGE: i32 = 8;
pub const COLOR: i32 = 11;
pub const FILE: i32 = 12;
pub const SUBMIT: i32 = 13;
pub const RESET: i32 = 19;
pub const HIDDEN: i32 = 20;
pub const SELECT: i32 = 21;

pub const HIDDEN_KEY: &str = "mason-input-hidden";

/// `min`, `max` and `step` of a range unless given.
pub const BOUNDS: (f64, f64, f64) = (0.0, 100.0, 1.0);

/// A line of a `<select>`'s menu.
#[derive(Clone)]
pub struct Choice {
    pub label: String,
    pub title: bool,
    pub grouped: bool,
    pub disabled: bool,
}

/// Lines split by U+001E, each `flags U+001F label`: see `Select._push`.
pub fn parse_choices(text: &str) -> Vec<Choice> {
    text.split('\u{1e}')
        .filter_map(|line| line.split_once('\u{1f}'))
        .map(|(flags, label)| Choice {
            label: label.to_string(),
            title: flags.contains('g'),
            grouped: flags.contains('i'),
            disabled: flags.contains('d'),
        })
        .collect()
}

/// The menu line of option `index`, whose count leaves out group titles.
pub fn line_of(choices: &[Choice], index: i32) -> Option<usize> {
    let index = usize::try_from(index).ok()?;
    let mut options = choices.iter().enumerate().filter(|(_, c)| !c.title);
    options.nth(index).map(|(line, _)| line)
}

pub fn index_of(choices: &[Choice], line: u32) -> i32 {
    match choices.get(line as usize) {
        Some(c) if !c.title => choices[..line as usize].iter().filter(|c| !c.title).count() as i32,
        _ => -1,
    }
}

pub fn is_text(kind: i32) -> bool {
    !matches!(
        kind,
        BUTTON | CHECKBOX | RADIO | RANGE | COLOR | FILE | SUBMIT | RESET | HIDDEN | SELECT
    )
}

/// `min`, `max` and `step` as written; empty or invalid ones take HTML's defaults.
pub fn bounds(min: &str, max: &str, step: &str) -> (f64, f64, f64) {
    let number = |v: &str| v.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    let min = number(min).unwrap_or(0.0);
    let max = number(max).unwrap_or(100.0);
    let step = match number(step) {
        Some(step) if step > 0.0 => step,
        _ if step.trim().eq_ignore_ascii_case("any") => 0.0,
        _ => 1.0,
    };
    (min, max, step)
}

/// A range value inside the limits and on a step.
pub fn snap((min, max, step): (f64, f64, f64), value: f64) -> f64 {
    let max = max.max(min);
    let value = value.clamp(min, max);
    if step <= 0.0 {
        return value;
    }
    let mut steps = ((value - min) / step).round();
    if min + steps * step > max + step * 1e-9 {
        steps -= 1.0;
    }
    // Steps such as 0.1 add up with an error in the last digits.
    ((min + steps * step) * 1e10).round() / 1e10
}
