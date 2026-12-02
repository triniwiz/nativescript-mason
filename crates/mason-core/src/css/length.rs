use cssparser::{ParseError, Parser, Token};

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LenUnit {
    #[default]
    Px = 0,
    Percent = 1,
    Em = 2,
    Rem = 3,
    Vw = 4,
    Vh = 5,
    Vmin = 6,
    Vmax = 7,
    Dppx = 8,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Len {
    pub unit: LenUnit,
    pub value: f32,
}

impl Len {
    pub const ZERO: Len = Len { unit: LenUnit::Px, value: 0.0 };

    pub const fn px(value: f32) -> Len {
        Len { unit: LenUnit::Px, value }
    }

    pub const fn percent(fraction: f32) -> Len {
        Len { unit: LenUnit::Percent, value: fraction }
    }

    pub fn is_percent(&self) -> bool {
        self.unit == LenUnit::Percent
    }

    pub fn negate(self) -> Len {
        Len { unit: self.unit, value: -self.value }
    }

    pub fn to_css(&self) -> String {
        let v = |n: f32| trim_float(n);
        match self.unit {
            LenUnit::Px => format!("{}px", v(self.value)),
            LenUnit::Percent => format!("{}%", v(self.value * 100.0)),
            LenUnit::Em => format!("{}em", v(self.value)),
            LenUnit::Rem => format!("{}rem", v(self.value)),
            LenUnit::Vw => format!("{}vw", v(self.value)),
            LenUnit::Vh => format!("{}vh", v(self.value)),
            LenUnit::Vmin => format!("{}vmin", v(self.value)),
            LenUnit::Vmax => format!("{}vmax", v(self.value)),
            LenUnit::Dppx => format!("{}dppx", v(self.value)),
        }
    }
}

pub(crate) fn trim_float(n: f32) -> String {
    let rounded = (n * 10000.0).round() / 10000.0;
    if rounded == rounded.trunc() {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded}")
    }
}

const PX_PER_IN: f32 = 96.0;

pub(crate) fn len_from_dimension(value: f32, unit: &str) -> Option<Len> {
    let (unit, value) = cssparser::match_ignore_ascii_case! { unit,
        "px" | "dip" => (LenUnit::Px, value),
        "dppx" => (LenUnit::Dppx, value),
        "em" => (LenUnit::Em, value),
        "rem" => (LenUnit::Rem, value),
        // Dynamic, small and large viewports are the one viewport here.
        "vw" | "dvw" | "svw" | "lvw" => (LenUnit::Vw, value),
        "vh" | "dvh" | "svh" | "lvh" => (LenUnit::Vh, value),
        "vmin" | "dvmin" | "svmin" | "lvmin" => (LenUnit::Vmin, value),
        "vmax" | "dvmax" | "svmax" | "lvmax" => (LenUnit::Vmax, value),
        "in" => (LenUnit::Px, value * PX_PER_IN),
        "cm" => (LenUnit::Px, value * PX_PER_IN / 2.54),
        "mm" => (LenUnit::Px, value * PX_PER_IN / 25.4),
        "q" => (LenUnit::Px, value * PX_PER_IN / 101.6),
        "pt" => (LenUnit::Px, value * PX_PER_IN / 72.0),
        "pc" => (LenUnit::Px, value * PX_PER_IN / 6.0),
        _ => return None,
    };
    Some(Len { unit, value })
}

pub(crate) fn len_from_token(token: &Token, percent: bool) -> Option<Len> {
    match *token {
        Token::Dimension { value, ref unit, .. } => len_from_dimension(value, unit),
        Token::Percentage { unit_value, .. } if percent => Some(Len::percent(unit_value)),
        Token::Number { value, .. } if value == 0.0 => Some(Len::ZERO),
        _ => None,
    }
}

pub fn parse_len<'i>(input: &mut Parser<'i, '_>, percent: bool) -> Result<Len, ParseError<'i, ()>> {
    let location = input.current_source_location();
    len_from_token(input.next()?, percent).ok_or_else(|| location.new_custom_error(()))
}

pub fn parse_angle<'i>(input: &mut Parser<'i, '_>, allow_zero: bool) -> Result<f32, ParseError<'i, ()>> {
    let location = input.current_source_location();
    let token = input.next()?.clone();
    match token {
        Token::Dimension { value, ref unit, .. } => {
            angle_degrees(value, unit).ok_or_else(|| location.new_custom_error(()))
        }
        Token::Number { value, .. } if allow_zero && value == 0.0 => Ok(0.0),
        _ => Err(location.new_custom_error(())),
    }
}

fn angle_degrees(value: f32, unit: &str) -> Option<f32> {
    cssparser::match_ignore_ascii_case! { unit,
        "deg" => Some(value),
        "grad" => Some(value * 0.9),
        "rad" => Some(value.to_degrees()),
        "turn" => Some(value * 360.0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cssparser::ParserInput;

    fn len(s: &str) -> Option<Len> {
        let mut input = ParserInput::new(s);
        let mut p = Parser::new(&mut input);
        p.parse_entirely(|p| parse_len(p, true)).ok()
    }

    fn angle(s: &str) -> Option<f32> {
        let mut input = ParserInput::new(s);
        let mut p = Parser::new(&mut input);
        p.parse_entirely(|p| parse_angle(p, true)).ok()
    }

    #[test]
    fn lengths() {
        assert_eq!(len("10px"), Some(Len::px(10.0)));
        assert_eq!(len("10dip"), Some(Len::px(10.0)));
        assert_eq!(len("25%"), Some(Len::percent(0.25)));
        assert_eq!(len("0"), Some(Len::ZERO));
        assert_eq!(len("1in"), Some(Len::px(96.0)));
        assert_eq!(len("2em"), Some(Len { unit: LenUnit::Em, value: 2.0 }));
        assert_eq!(len("3dppx"), Some(Len { unit: LenUnit::Dppx, value: 3.0 }));
        assert_eq!(len("10"), None);
        assert_eq!(len("10qq"), None);
    }

    #[test]
    fn angles() {
        assert_eq!(angle("90deg"), Some(90.0));
        assert_eq!(angle("0.5turn"), Some(180.0));
        assert_eq!(angle("100grad"), Some(90.0));
        assert!((angle("3.14159265rad").unwrap() - 180.0).abs() < 1e-3);
        assert_eq!(angle("0"), Some(0.0));
        assert_eq!(angle("90"), None);
    }

    #[test]
    fn css_round_trip() {
        assert_eq!(Len::percent(0.333333).to_css(), "33.3333%");
        assert_eq!(Len::px(12.0).to_css(), "12px");
    }
}
