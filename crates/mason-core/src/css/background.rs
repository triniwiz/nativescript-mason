use super::color::{color_to_css, parse_color, CssColor};
use super::length::{len_from_token, parse_angle, parse_len, trim_float, Len, LenUnit};
use cssparser::{ParseError, Parser, ParserInput, Token};
use smallvec::SmallVec;

type PResult<'i, T> = Result<T, ParseError<'i, ()>>;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GradientKind {
    Linear = 0,
    Radial = 1,
    Conic = 2,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum InterpolationSpace {
    #[default]
    None = 0,
    Srgb = 1,
    SrgbLinear = 2,
    Oklab = 3,
    Oklch = 4,
    Lab = 5,
    Lch = 6,
    XyzD65 = 7,
    XyzD50 = 8,
    Hsl = 9,
    Hwb = 10,
    DisplayP3 = 11,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HueMethod {
    #[default]
    Shorter = 0,
    Longer = 1,
    Increasing = 2,
    Decreasing = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Interpolation {
    pub space: InterpolationSpace,
    pub hue: HueMethod,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LinearDirection {
    Angle(f32),
    Corner { x: i8, y: i8 },
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadialShape {
    Ellipse = 0,
    Circle = 1,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadialExtent {
    ClosestSide = 0,
    ClosestCorner = 1,
    FarthestSide = 2,
    FarthestCorner = 3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RadialSize {
    Extent(RadialExtent),
    Lengths(Len, Len),
}

/// `fraction * (area - image) + offset`; percentages fold into `fraction`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PosAxis {
    pub fraction: f32,
    pub offset: Len,
}

impl PosAxis {
    pub const START: PosAxis = PosAxis { fraction: 0.0, offset: Len::ZERO };
    pub const CENTER: PosAxis = PosAxis { fraction: 0.5, offset: Len::ZERO };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub x: PosAxis,
    pub y: PosAxis,
}

impl Position {
    pub const CENTER: Position = Position { x: PosAxis::CENTER, y: PosAxis::CENTER };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub color: CssColor,
    pub pos: Option<Len>,
    pub hint: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub kind: GradientKind,
    pub repeating: bool,
    pub interpolation: Interpolation,
    pub direction: LinearDirection,
    pub shape: RadialShape,
    pub size: RadialSize,
    pub position: Position,
    pub from_deg: f32,
    pub stops: Vec<Stop>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Image {
    #[default]
    None,
    Url(String),
    Gradient(Box<Gradient>),
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum BgSize {
    #[default]
    Auto,
    Cover,
    Contain,
    Explicit(Option<Len>, Option<Len>),
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RepeatStyle {
    #[default]
    Repeat = 0,
    NoRepeat = 1,
    Space = 2,
    Round = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Repeat {
    pub x: RepeatStyle,
    pub y: RepeatStyle,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Attachment {
    #[default]
    Scroll = 0,
    Fixed = 1,
    Local = 2,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BgBox {
    BorderBox = 0,
    PaddingBox = 1,
    ContentBox = 2,
    Text = 3,
    NoClip = 4,
}

pub const BLEND_MODES: [&str; 16] = [
    "normal", "multiply", "screen", "overlay", "darken", "lighten", "color-dodge", "color-burn",
    "hard-light", "soft-light", "difference", "exclusion", "hue", "saturation", "color", "luminosity",
];

pub type BlendMode = u8;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BgProperty {
    Shorthand = 0,
    Image = 1,
    Position = 2,
    PositionX = 3,
    PositionY = 4,
    Size = 5,
    Repeat = 6,
    Attachment = 7,
    Origin = 8,
    Clip = 9,
    BlendMode = 10,
}

impl BgProperty {
    pub fn from_u8(v: u8) -> Option<BgProperty> {
        use BgProperty::*;
        Some(match v {
            0 => Shorthand,
            1 => Image,
            2 => Position,
            3 => PositionX,
            4 => PositionY,
            5 => Size,
            6 => Repeat,
            7 => Attachment,
            8 => Origin,
            9 => Clip,
            10 => BlendMode,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer<'a> {
    pub image: &'a Image,
    pub position: Position,
    pub size: BgSize,
    pub repeat: Repeat,
    pub attachment: Attachment,
    pub origin: BgBox,
    pub clip: BgBox,
    pub blend: BlendMode,
}

pub type List<T> = SmallVec<[T; 1]>;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct BackgroundStyle {
    pub images: List<Image>,
    pub pos_x: List<PosAxis>,
    pub pos_y: List<PosAxis>,
    pub sizes: List<BgSize>,
    pub repeats: List<Repeat>,
    pub attachments: List<Attachment>,
    pub origins: List<BgBox>,
    pub clips: List<BgBox>,
    pub blends: List<BlendMode>,
    pub raw_shorthand: Option<String>,
    /// Longhands replayed after the shorthand, which core applies last.
    pub explicit: SmallVec<[(BgProperty, String); 2]>,
}

fn cycle<T: Copy>(list: &[T], i: usize, initial: T) -> T {
    if list.is_empty() {
        initial
    } else {
        list[i % list.len()]
    }
}

impl BackgroundStyle {
    pub fn is_initial(&self) -> bool {
        self.images.iter().all(|i| matches!(i, Image::None))
            && self.pos_x.is_empty()
            && self.pos_y.is_empty()
            && self.sizes.is_empty()
            && self.repeats.is_empty()
            && self.attachments.is_empty()
            && self.origins.is_empty()
            && self.clips.is_empty()
            && self.blends.is_empty()
    }

    pub fn layer_count(&self) -> usize {
        self.images.len().max(1)
    }

    pub fn layer(&self, i: usize) -> Layer<'_> {
        static NONE: Image = Image::None;
        Layer {
            image: self.images.get(i).unwrap_or(&NONE),
            position: Position {
                x: cycle(&self.pos_x, i, PosAxis::START),
                y: cycle(&self.pos_y, i, PosAxis::START),
            },
            size: cycle(&self.sizes, i, BgSize::Auto),
            repeat: cycle(&self.repeats, i, Repeat::default()),
            attachment: cycle(&self.attachments, i, Attachment::Scroll),
            origin: cycle(&self.origins, i, BgBox::PaddingBox),
            clip: cycle(&self.clips, i, BgBox::BorderBox),
            blend: cycle(&self.blends, i, 0),
        }
    }

    fn clear_layers(&mut self) {
        self.images.clear();
        self.pos_x.clear();
        self.pos_y.clear();
        self.sizes.clear();
        self.repeats.clear();
        self.attachments.clear();
        self.origins.clear();
        self.clips.clear();
    }

    pub fn set(&mut self, prop: BgProperty, css: &str) -> Result<Option<CssColor>, ()> {
        let trimmed = css.trim();
        let reset = trimmed.is_empty()
            || trimmed.eq_ignore_ascii_case("initial")
            || trimmed.eq_ignore_ascii_case("unset")
            || trimmed.eq_ignore_ascii_case("revert");
        if prop != BgProperty::Shorthand {
            self.apply_longhand(prop, trimmed, reset)?;
            self.explicit.retain(|(p, _)| {
                *p != prop
                    && !(prop == BgProperty::Position && matches!(p, BgProperty::PositionX | BgProperty::PositionY))
            });
            if !reset {
                self.explicit.push((prop, trimmed.to_string()));
            }
            return Ok(None);
        }
        if reset {
            self.clear_layers();
            self.blends.clear();
            self.explicit.clear();
            self.raw_shorthand = None;
            return Ok(Some(CssColor::TRANSPARENT));
        }
        let (layers, color) = parse_with(trimmed, parse_shorthand).ok_or(())?;
        self.clear_layers();
        for l in layers {
            self.images.push(l.image);
            self.pos_x.push(l.position.x);
            self.pos_y.push(l.position.y);
            self.sizes.push(l.size);
            self.repeats.push(l.repeat);
            self.attachments.push(l.attachment);
            self.origins.push(l.origin);
            self.clips.push(l.clip);
        }
        let explicit = std::mem::take(&mut self.explicit);
        for (p, v) in &explicit {
            let _ = self.apply_longhand(*p, v, false);
        }
        self.explicit = explicit;
        let raw = self.raw_shorthand.get_or_insert_with(String::new);
        raw.clear();
        raw.push_str(trimmed);
        Ok(Some(color.unwrap_or(CssColor::TRANSPARENT)))
    }

    fn apply_longhand(&mut self, prop: BgProperty, value: &str, reset: bool) -> Result<(), ()> {
        macro_rules! list {
            ($field:ident, $parse:expr) => {{
                if reset {
                    self.$field.clear();
                } else {
                    self.$field = parse_with(value, |i| i.parse_comma_separated($parse)).ok_or(())?.into();
                }
            }};
        }
        match prop {
            BgProperty::Shorthand => return Err(()),
            BgProperty::Image => {
                if reset {
                    self.images.clear();
                } else {
                    self.images = parse_image_list(value).ok_or(())?.into();
                }
            }
            BgProperty::Position => {
                if reset {
                    self.pos_x.clear();
                    self.pos_y.clear();
                } else {
                    let list: Vec<Position> = parse_with(value, |i| i.parse_comma_separated(parse_position)).ok_or(())?;
                    self.pos_x = list.iter().map(|p| p.x).collect();
                    self.pos_y = list.iter().map(|p| p.y).collect();
                }
            }
            BgProperty::PositionX => list!(pos_x, |i| parse_axis(i, true)),
            BgProperty::PositionY => list!(pos_y, |i| parse_axis(i, false)),
            BgProperty::Size => list!(sizes, parse_size),
            BgProperty::Repeat => list!(repeats, parse_repeat),
            BgProperty::Attachment => list!(attachments, parse_attachment),
            BgProperty::Origin => list!(origins, |i| parse_box(i, false)),
            BgProperty::Clip => list!(clips, |i| parse_box(i, true)),
            BgProperty::BlendMode => list!(blends, parse_blend),
        }
        Ok(())
    }

    pub fn to_css(&self, prop: BgProperty, color: CssColor) -> String {
        let n = self.layer_count();
        let join = |f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<Vec<_>>().join(", ");
        match prop {
            BgProperty::Shorthand => {
                if let Some(raw) = &self.raw_shorthand {
                    return raw.clone();
                }
                let layers = join(&|i| {
                    let l = self.layer(i);
                    let mut parts = vec![image_to_css(l.image)];
                    parts.push(format!("{} / {}", position_to_css(&l.position), size_to_css(&l.size)));
                    parts.push(repeat_to_css(&l.repeat));
                    parts.push(attachment_to_css(l.attachment).into());
                    parts.push(box_to_css(l.origin).into());
                    parts.push(box_to_css(l.clip).into());
                    parts.join(" ")
                });
                format!("{} {}", layers, color_to_css(color))
            }
            BgProperty::Image => join(&|i| image_to_css(self.layer(i).image)),
            BgProperty::Position => join(&|i| position_to_css(&self.layer(i).position)),
            BgProperty::PositionX => join(&|i| axis_to_css(&self.layer(i).position.x, true)),
            BgProperty::PositionY => join(&|i| axis_to_css(&self.layer(i).position.y, false)),
            BgProperty::Size => join(&|i| size_to_css(&self.layer(i).size)),
            BgProperty::Repeat => join(&|i| repeat_to_css(&self.layer(i).repeat)),
            BgProperty::Attachment => join(&|i| attachment_to_css(self.layer(i).attachment).into()),
            BgProperty::Origin => join(&|i| box_to_css(self.layer(i).origin).into()),
            BgProperty::Clip => join(&|i| box_to_css(self.layer(i).clip).into()),
            BgProperty::BlendMode => join(&|i| BLEND_MODES[self.layer(i).blend as usize].into()),
        }
    }
}

pub(super) fn parse_with<T>(css: &str, f: impl for<'i, 't> FnOnce(&mut Parser<'i, 't>) -> PResult<'i, T>) -> Option<T> {
    let mut input = ParserInput::new(css);
    let mut parser = Parser::new(&mut input);
    parser.parse_entirely(f).ok()
}

pub fn parse_image_list(css: &str) -> Option<Vec<Image>> {
    parse_with(css, |i| i.parse_comma_separated(parse_image_or_none))
}

pub fn parse_single_image(css: &str) -> Option<Image> {
    parse_with(css, parse_image_or_none)
}

pub(super) fn parse_image_or_none<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, Image> {
    if input.try_parse(|i| i.expect_ident_matching("none")).is_ok() {
        return Ok(Image::None);
    }
    parse_image(input)
}

fn parse_image<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, Image> {
    if let Ok(url) = input.try_parse(|i| i.expect_url().map(|u| u.as_ref().to_string())) {
        return Ok(Image::Url(url));
    }
    let location = input.current_source_location();
    let name = input.expect_function()?.clone();
    let (repeating, kind) = cssparser::match_ignore_ascii_case! { &name,
        "linear-gradient" | "-webkit-linear-gradient" => (false, GradientKind::Linear),
        "radial-gradient" => (false, GradientKind::Radial),
        "conic-gradient" => (false, GradientKind::Conic),
        "repeating-linear-gradient" => (true, GradientKind::Linear),
        "repeating-radial-gradient" => (true, GradientKind::Radial),
        "repeating-conic-gradient" => (true, GradientKind::Conic),
        _ => return Err(location.new_custom_error(())),
    };
    let g = input.parse_nested_block(|i| parse_gradient(i, kind, repeating))?;
    Ok(Image::Gradient(Box::new(g)))
}

fn parse_interpolation<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, Interpolation> {
    input.expect_ident_matching("in")?;
    let location = input.current_source_location();
    let ident = input.expect_ident()?.clone();
    let space = cssparser::match_ignore_ascii_case! { &ident,
        "srgb" => InterpolationSpace::Srgb,
        "srgb-linear" => InterpolationSpace::SrgbLinear,
        "oklab" => InterpolationSpace::Oklab,
        "oklch" => InterpolationSpace::Oklch,
        "lab" => InterpolationSpace::Lab,
        "lch" => InterpolationSpace::Lch,
        "xyz" | "xyz-d65" => InterpolationSpace::XyzD65,
        "xyz-d50" => InterpolationSpace::XyzD50,
        "hsl" => InterpolationSpace::Hsl,
        "hwb" => InterpolationSpace::Hwb,
        "display-p3" => InterpolationSpace::DisplayP3,
        _ => return Err(location.new_custom_error(())),
    };
    let polar = matches!(
        space,
        InterpolationSpace::Hsl | InterpolationSpace::Hwb | InterpolationSpace::Lch | InterpolationSpace::Oklch
    );
    let mut hue = HueMethod::Shorter;
    if polar {
        if let Ok(m) = input.try_parse(|i| -> PResult<'i, HueMethod> {
            let location = i.current_source_location();
            let ident = i.expect_ident()?.clone();
            let m = cssparser::match_ignore_ascii_case! { &ident,
                "shorter" => HueMethod::Shorter,
                "longer" => HueMethod::Longer,
                "increasing" => HueMethod::Increasing,
                "decreasing" => HueMethod::Decreasing,
                _ => return Err(location.new_custom_error(())),
            };
            i.expect_ident_matching("hue")?;
            Ok(m)
        }) {
            hue = m;
        }
    }
    Ok(Interpolation { space, hue })
}

fn parse_linear_direction<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, LinearDirection> {
    if let Ok(deg) = input.try_parse(|i| parse_angle(i, true)) {
        return Ok(LinearDirection::Angle(deg));
    }
    input.expect_ident_matching("to")?;
    let mut x = 0i8;
    let mut y = 0i8;
    for _ in 0..2 {
        let r = input.try_parse(|i| -> PResult<'i, ()> {
            let location = i.current_source_location();
            let ident = i.expect_ident()?.clone();
            cssparser::match_ignore_ascii_case! { &ident,
                "left" if x == 0 => x = -1,
                "right" if x == 0 => x = 1,
                "top" if y == 0 => y = -1,
                "bottom" if y == 0 => y = 1,
                _ => return Err(location.new_custom_error(())),
            }
            Ok(())
        });
        if r.is_err() {
            break;
        }
    }
    Ok(match (x, y) {
        (0, 0) => return Err(input.new_custom_error(())),
        (0, -1) => LinearDirection::Angle(0.0),
        (1, 0) => LinearDirection::Angle(90.0),
        (0, 1) => LinearDirection::Angle(180.0),
        (-1, 0) => LinearDirection::Angle(270.0),
        (x, y) => LinearDirection::Corner { x, y },
    })
}

fn parse_extent<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, RadialExtent> {
    let location = input.current_source_location();
    let ident = input.expect_ident()?.clone();
    Ok(cssparser::match_ignore_ascii_case! { &ident,
        "closest-side" => RadialExtent::ClosestSide,
        "closest-corner" => RadialExtent::ClosestCorner,
        "farthest-side" => RadialExtent::FarthestSide,
        "farthest-corner" => RadialExtent::FarthestCorner,
        _ => return Err(location.new_custom_error(())),
    })
}

fn parse_gradient<'i>(input: &mut Parser<'i, '_>, kind: GradientKind, repeating: bool) -> PResult<'i, Gradient> {
    let mut g = Gradient {
        kind,
        repeating,
        interpolation: Interpolation::default(),
        direction: LinearDirection::Angle(180.0),
        shape: RadialShape::Ellipse,
        size: RadialSize::Extent(RadialExtent::FarthestCorner),
        position: Position::CENTER,
        from_deg: 0.0,
        stops: Vec::new(),
    };
    let mut with_prelude = g.clone();
    let has_prelude = input
        .try_parse(|i| -> PResult<'i, ()> {
            parse_prelude(i, &mut with_prelude)?;
            i.expect_comma()?;
            Ok(())
        })
        .is_ok();
    if has_prelude {
        g = with_prelude;
    }
    g.stops = parse_stops(input, kind == GradientKind::Conic)?;
    Ok(g)
}

fn parse_prelude<'i>(input: &mut Parser<'i, '_>, g: &mut Gradient) -> PResult<'i, ()> {
    let mut any = false;
    let mut seen_interp = false;
    match g.kind {
        GradientKind::Linear => {
            let mut seen_dir = false;
            loop {
                if !seen_interp {
                    if let Ok(m) = input.try_parse(parse_interpolation) {
                        g.interpolation = m;
                        seen_interp = true;
                        any = true;
                        continue;
                    }
                }
                if !seen_dir {
                    if let Ok(d) = input.try_parse(parse_linear_direction) {
                        g.direction = d;
                        seen_dir = true;
                        any = true;
                        continue;
                    }
                }
                break;
            }
        }
        GradientKind::Radial => {
            let mut shape: Option<RadialShape> = None;
            let mut extent: Option<RadialExtent> = None;
            let mut lengths: Option<(Len, Option<Len>)> = None;
            let mut seen_at = false;
            loop {
                if !seen_interp {
                    if let Ok(m) = input.try_parse(parse_interpolation) {
                        g.interpolation = m;
                        seen_interp = true;
                        any = true;
                        continue;
                    }
                }
                if !seen_at {
                    if shape.is_none() {
                        if let Ok(s) = input.try_parse(|i| -> PResult<'i, RadialShape> {
                            let location = i.current_source_location();
                            let ident = i.expect_ident()?.clone();
                            cssparser::match_ignore_ascii_case! { &ident,
                                "circle" => Ok(RadialShape::Circle),
                                "ellipse" => Ok(RadialShape::Ellipse),
                                _ => Err(location.new_custom_error(())),
                            }
                        }) {
                            shape = Some(s);
                            any = true;
                            continue;
                        }
                    }
                    if extent.is_none() && lengths.is_none() {
                        if let Ok(e) = input.try_parse(parse_extent) {
                            extent = Some(e);
                            any = true;
                            continue;
                        }
                        if let Ok(a) = input.try_parse(|i| parse_len(i, true)) {
                            let b = input.try_parse(|i| parse_len(i, true)).ok();
                            lengths = Some((a, b));
                            any = true;
                            continue;
                        }
                    }
                    if input.try_parse(|i| i.expect_ident_matching("at")).is_ok() {
                        g.position = parse_position(input)?;
                        seen_at = true;
                        any = true;
                        continue;
                    }
                }
                break;
            }
            let circle = match (shape, &lengths) {
                (Some(s), _) => s == RadialShape::Circle,
                (None, Some((_, None))) => true,
                _ => false,
            };
            g.shape = if circle { RadialShape::Circle } else { RadialShape::Ellipse };
            if let Some((a, b)) = lengths {
                if a.value < 0.0 || b.map_or(false, |b| b.value < 0.0) {
                    return Err(input.new_custom_error(()));
                }
                g.size = match (circle, b) {
                    (true, None) if !a.is_percent() => RadialSize::Lengths(a, a),
                    (false, Some(b)) => RadialSize::Lengths(a, b),
                    _ => return Err(input.new_custom_error(())),
                };
            } else if let Some(e) = extent {
                g.size = RadialSize::Extent(e);
            }
        }
        GradientKind::Conic => {
            let mut seen_from = false;
            let mut seen_at = false;
            loop {
                if !seen_interp {
                    if let Ok(m) = input.try_parse(parse_interpolation) {
                        g.interpolation = m;
                        seen_interp = true;
                        any = true;
                        continue;
                    }
                }
                if !seen_from && !seen_at && input.try_parse(|i| i.expect_ident_matching("from")).is_ok() {
                    g.from_deg = parse_angle(input, true)?;
                    seen_from = true;
                    any = true;
                    continue;
                }
                if !seen_at && input.try_parse(|i| i.expect_ident_matching("at")).is_ok() {
                    g.position = parse_position(input)?;
                    seen_at = true;
                    any = true;
                    continue;
                }
                break;
            }
        }
    }
    if any {
        Ok(())
    } else {
        Err(input.new_custom_error(()))
    }
}

fn parse_stop_pos<'i>(input: &mut Parser<'i, '_>, conic: bool) -> PResult<'i, Len> {
    if conic {
        if let Ok(deg) = input.try_parse(|i| parse_angle(i, true)) {
            return Ok(Len::percent(deg / 360.0));
        }
        let location = input.current_source_location();
        return match input.next()? {
            Token::Percentage { unit_value, .. } => Ok(Len::percent(*unit_value)),
            _ => Err(location.new_custom_error(())),
        };
    }
    parse_len(input, true)
}

fn parse_stops<'i>(input: &mut Parser<'i, '_>, conic: bool) -> PResult<'i, Vec<Stop>> {
    let mut stops: Vec<Stop> = Vec::with_capacity(4);
    input.parse_comma_separated(|i| -> PResult<'i, ()> {
        let mut color = i.try_parse(parse_color).ok();
        let mut positions: [Option<Len>; 2] = [None, None];
        for slot in positions.iter_mut() {
            match i.try_parse(|i| parse_stop_pos(i, conic)) {
                Ok(p) => *slot = Some(p),
                Err(_) => break,
            }
        }
        if color.is_none() && positions[0].is_some() {
            color = i.try_parse(parse_color).ok();
        }
        match (color, positions) {
            (None, [Some(p), None]) => stops.push(Stop { color: CssColor::TRANSPARENT, pos: Some(p), hint: true }),
            (None, _) => return Err(i.new_custom_error(())),
            (Some(c), [a, b]) => {
                stops.push(Stop { color: c, pos: a, hint: false });
                if b.is_some() {
                    stops.push(Stop { color: c, pos: b, hint: false });
                }
            }
        }
        Ok(())
    })?;
    let mut prev_hint = true;
    for s in &stops {
        if s.hint && prev_hint {
            return Err(input.new_custom_error(()));
        }
        prev_hint = s.hint;
    }
    if stops.last().map_or(true, |s| s.hint) {
        return Err(input.new_custom_error(()));
    }
    Ok(stops)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PosKw {
    Left,
    Right,
    Top,
    Bottom,
    Center,
}

#[derive(Clone, Copy, Debug)]
enum PosComp {
    Kw(PosKw),
    Lp(Len),
}

fn parse_pos_comp<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, PosComp> {
    let location = input.current_source_location();
    let token = input.next()?;
    if let Some(len) = len_from_token(token, true) {
        return Ok(PosComp::Lp(len));
    }
    let Token::Ident(ident) = token else { return Err(location.new_custom_error(())) };
    Ok(PosComp::Kw(cssparser::match_ignore_ascii_case! { ident,
        "left" => PosKw::Left,
        "right" => PosKw::Right,
        "top" => PosKw::Top,
        "bottom" => PosKw::Bottom,
        "center" => PosKw::Center,
        _ => return Err(location.new_custom_error(())),
    }))
}

fn edge_axis(kw: PosKw, offset: Option<Len>) -> PosAxis {
    let far = matches!(kw, PosKw::Right | PosKw::Bottom);
    match (kw, offset) {
        (PosKw::Center, _) => PosAxis::CENTER,
        (_, None) => PosAxis { fraction: if far { 1.0 } else { 0.0 }, offset: Len::ZERO },
        (_, Some(o)) if o.is_percent() => PosAxis {
            fraction: if far { 1.0 - o.value } else { o.value },
            offset: Len::ZERO,
        },
        (_, Some(o)) => PosAxis { fraction: if far { 1.0 } else { 0.0 }, offset: if far { o.negate() } else { o } },
    }
}

fn lp_axis(len: Len) -> PosAxis {
    if len.is_percent() {
        PosAxis { fraction: len.value, offset: Len::ZERO }
    } else {
        PosAxis { fraction: 0.0, offset: len }
    }
}

fn is_x(kw: PosKw) -> bool {
    matches!(kw, PosKw::Left | PosKw::Right)
}

fn is_y(kw: PosKw) -> bool {
    matches!(kw, PosKw::Top | PosKw::Bottom)
}

pub fn parse_position<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, Position> {
    let mut comps: SmallVec<[PosComp; 4]> = smallvec::smallvec![parse_pos_comp(input)?];
    while comps.len() < 4 {
        match input.try_parse(parse_pos_comp) {
            Ok(c) => comps.push(c),
            Err(_) => break,
        }
    }
    let err = || input.new_custom_error(());
    let axis = |c: PosComp| match c {
        PosComp::Kw(k) => edge_axis(k, None),
        PosComp::Lp(l) => lp_axis(l),
    };
    match comps.as_slice() {
        [c] => Ok(match *c {
            PosComp::Kw(k) if is_y(k) => Position { x: PosAxis::CENTER, y: edge_axis(k, None) },
            c => Position { x: axis(c), y: PosAxis::CENTER },
        }),
        [a, b] => {
            let (mut a, mut b) = (*a, *b);
            if let (PosComp::Kw(ka), PosComp::Kw(kb)) = (a, b) {
                if is_y(ka) || is_x(kb) {
                    std::mem::swap(&mut a, &mut b);
                }
            }
            let ok_x = !matches!(a, PosComp::Kw(k) if is_y(k));
            let ok_y = !matches!(b, PosComp::Kw(k) if is_x(k));
            if !ok_x || !ok_y {
                return Err(err());
            }
            Ok(Position { x: axis(a), y: axis(b) })
        }
        comps => {
            let mut groups: SmallVec<[(PosKw, Option<Len>); 2]> = SmallVec::new();
            let mut i = 0;
            while i < comps.len() {
                let PosComp::Kw(k) = comps[i] else { return Err(err()) };
                let offset = match comps.get(i + 1) {
                    Some(PosComp::Lp(l)) if k != PosKw::Center => Some(*l),
                    _ => None,
                };
                i += if offset.is_some() { 2 } else { 1 };
                groups.push((k, offset));
            }
            if groups.len() != 2 {
                return Err(err());
            }
            let (g0, g1) = (groups[0], groups[1]);
            let (gx, gy) = if is_x(g0.0) || is_y(g1.0) || (g0.0 == PosKw::Center && is_y(g1.0)) {
                (g0, g1)
            } else {
                (g1, g0)
            };
            if is_y(gx.0) || is_x(gy.0) {
                return Err(err());
            }
            Ok(Position { x: edge_axis(gx.0, gx.1), y: edge_axis(gy.0, gy.1) })
        }
    }
}

fn parse_axis<'i>(input: &mut Parser<'i, '_>, horizontal: bool) -> PResult<'i, PosAxis> {
    if let Ok(len) = input.try_parse(|i| parse_len(i, true)) {
        return Ok(lp_axis(len));
    }
    let location = input.current_source_location();
    let ident = input.expect_ident()?.clone();
    let kw = cssparser::match_ignore_ascii_case! { &ident,
        "center" => return Ok(PosAxis::CENTER),
        "left" if horizontal => PosKw::Left,
        "right" if horizontal => PosKw::Right,
        "top" if !horizontal => PosKw::Top,
        "bottom" if !horizontal => PosKw::Bottom,
        _ => return Err(location.new_custom_error(())),
    };
    let offset = input.try_parse(|i| parse_len(i, true)).ok();
    Ok(edge_axis(kw, offset))
}

enum SizePart {
    Cover,
    Contain,
    Auto,
    Len(Len),
}

fn parse_size_part<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, SizePart> {
    let location = input.current_source_location();
    let token = input.next()?;
    if let Some(len) = len_from_token(token, true) {
        return if len.value < 0.0 { Err(location.new_custom_error(())) } else { Ok(SizePart::Len(len)) };
    }
    let Token::Ident(ident) = token else { return Err(location.new_custom_error(())) };
    Ok(cssparser::match_ignore_ascii_case! { ident,
        "cover" => SizePart::Cover,
        "contain" => SizePart::Contain,
        "auto" => SizePart::Auto,
        _ => return Err(location.new_custom_error(())),
    })
}

pub(super) fn parse_size<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, BgSize> {
    let w = match parse_size_part(input)? {
        SizePart::Cover => return Ok(BgSize::Cover),
        SizePart::Contain => return Ok(BgSize::Contain),
        SizePart::Auto => None,
        SizePart::Len(l) => Some(l),
    };
    let h = match input.try_parse(parse_size_part) {
        Ok(SizePart::Len(l)) => Some(l),
        Ok(SizePart::Auto) => None,
        Ok(_) => return Err(input.new_custom_error(())),
        Err(_) => None,
    };
    Ok(match (w, h) {
        (None, None) => BgSize::Auto,
        (w, h) => BgSize::Explicit(w, h),
    })
}

enum RepeatPart {
    X,
    Y,
    Style(RepeatStyle),
}

fn parse_repeat_part<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, RepeatPart> {
    let location = input.current_source_location();
    let ident = input.expect_ident()?;
    Ok(cssparser::match_ignore_ascii_case! { ident,
        "repeat-x" => RepeatPart::X,
        "repeat-y" => RepeatPart::Y,
        "repeat" => RepeatPart::Style(RepeatStyle::Repeat),
        "no-repeat" => RepeatPart::Style(RepeatStyle::NoRepeat),
        "space" => RepeatPart::Style(RepeatStyle::Space),
        "round" => RepeatPart::Style(RepeatStyle::Round),
        _ => return Err(location.new_custom_error(())),
    })
}

pub(super) fn parse_repeat<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, Repeat> {
    let x = match parse_repeat_part(input)? {
        RepeatPart::X => return Ok(Repeat { x: RepeatStyle::Repeat, y: RepeatStyle::NoRepeat }),
        RepeatPart::Y => return Ok(Repeat { x: RepeatStyle::NoRepeat, y: RepeatStyle::Repeat }),
        RepeatPart::Style(s) => s,
    };
    let y = match input.try_parse(parse_repeat_part) {
        Ok(RepeatPart::Style(s)) => s,
        Ok(_) => return Err(input.new_custom_error(())),
        Err(_) => x,
    };
    Ok(Repeat { x, y })
}

fn parse_attachment<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, Attachment> {
    let location = input.current_source_location();
    let ident = input.expect_ident()?.clone();
    Ok(cssparser::match_ignore_ascii_case! { &ident,
        "scroll" => Attachment::Scroll,
        "fixed" => Attachment::Fixed,
        "local" => Attachment::Local,
        _ => return Err(location.new_custom_error(())),
    })
}

fn parse_box<'i>(input: &mut Parser<'i, '_>, allow_text: bool) -> PResult<'i, BgBox> {
    let location = input.current_source_location();
    let ident = input.expect_ident()?.clone();
    Ok(cssparser::match_ignore_ascii_case! { &ident,
        "border-box" => BgBox::BorderBox,
        "padding-box" => BgBox::PaddingBox,
        "content-box" => BgBox::ContentBox,
        "text" if allow_text => BgBox::Text,
        _ => return Err(location.new_custom_error(())),
    })
}

fn parse_blend<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, BlendMode> {
    let location = input.current_source_location();
    let ident = input.expect_ident()?.clone();
    BLEND_MODES
        .iter()
        .position(|m| m.eq_ignore_ascii_case(&ident))
        .map(|i| i as u8)
        .ok_or_else(|| location.new_custom_error(()))
}

struct ParsedLayer {
    image: Image,
    position: Position,
    size: BgSize,
    repeat: Repeat,
    attachment: Attachment,
    origin: BgBox,
    clip: BgBox,
}

fn parse_shorthand<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, (SmallVec<[ParsedLayer; 1]>, Option<CssColor>)> {
    let mut color = None;
    let mut layers = SmallVec::new();
    loop {
        let (layer, c) = input.parse_until_before(cssparser::Delimiter::Comma, parse_layer)?;
        if c.is_some() {
            if !input.is_exhausted() {
                return Err(input.new_custom_error(()));
            }
            color = c;
        }
        layers.push(layer);
        if input.is_exhausted() {
            break;
        }
        input.expect_comma()?;
    }
    Ok((layers, color))
}

enum Part {
    Image,
    Position,
    Repeat,
    Attachment,
    Box,
    Color,
    Invalid,
}

fn classify(token: &Token) -> Part {
    match token {
        Token::UnquotedUrl(_) => Part::Image,
        Token::Function(name) => {
            let n = name.as_ref();
            if n.eq_ignore_ascii_case("url")
                || (n.len() > 9 && n.as_bytes()[n.len() - 9..].eq_ignore_ascii_case(b"-gradient"))
            {
                Part::Image
            } else {
                Part::Color
            }
        }
        Token::Hash(_) | Token::IDHash(_) => Part::Color,
        Token::Dimension { .. } | Token::Percentage { .. } | Token::Number { .. } => Part::Position,
        Token::Ident(ident) => cssparser::match_ignore_ascii_case! { ident,
            "none" => Part::Image,
            "left" | "right" | "top" | "bottom" | "center" => Part::Position,
            "repeat" | "repeat-x" | "repeat-y" | "no-repeat" | "space" | "round" => Part::Repeat,
            "scroll" | "fixed" | "local" => Part::Attachment,
            "border-box" | "padding-box" | "content-box" | "text" => Part::Box,
            _ => Part::Color,
        },
        _ => Part::Invalid,
    }
}

fn parse_layer<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, (ParsedLayer, Option<CssColor>)> {
    let mut image = None;
    let mut position = None;
    let mut size = None;
    let mut repeat = None;
    let mut attachment = None;
    let mut boxes: SmallVec<[BgBox; 2]> = SmallVec::new();
    let mut color = None;
    let mut any = false;
    while !input.is_exhausted() {
        let state = input.state();
        let kind = classify(input.next()?);
        input.reset(&state);
        match kind {
            Part::Image if image.is_none() => image = Some(parse_image_or_none(input)?),
            Part::Position if position.is_none() => {
                position = Some(parse_position(input)?);
                if input.try_parse(|i| i.expect_delim('/')).is_ok() {
                    size = Some(parse_size(input)?);
                }
            }
            Part::Repeat if repeat.is_none() => repeat = Some(parse_repeat(input)?),
            Part::Attachment if attachment.is_none() => attachment = Some(parse_attachment(input)?),
            Part::Box if boxes.len() < 2 => boxes.push(parse_box(input, true)?),
            Part::Color if color.is_none() => color = Some(parse_color(input)?),
            _ => return Err(input.new_custom_error(())),
        }
        any = true;
    }
    if !any {
        return Err(input.new_custom_error(()));
    }
    let text = boxes.iter().any(|b| *b == BgBox::Text);
    let plain: SmallVec<[BgBox; 2]> = boxes.iter().copied().filter(|b| *b != BgBox::Text).collect();
    let (origin, clip) = match (plain.as_slice(), text) {
        ([], false) => (BgBox::PaddingBox, BgBox::BorderBox),
        ([], true) => (BgBox::PaddingBox, BgBox::Text),
        ([b], false) => (*b, *b),
        ([b], true) => (*b, BgBox::Text),
        ([o, c], false) => (*o, *c),
        _ => return Err(input.new_custom_error(())),
    };
    Ok((
        ParsedLayer {
            image: image.unwrap_or(Image::None),
            position: position.unwrap_or(Position { x: PosAxis::START, y: PosAxis::START }),
            size: size.unwrap_or(BgSize::Auto),
            repeat: repeat.unwrap_or_default(),
            attachment: attachment.unwrap_or_default(),
            origin,
            clip,
        },
        color,
    ))
}

fn interpolation_to_css(m: &Interpolation) -> Option<String> {
    use InterpolationSpace::*;
    let space = match m.space {
        None => return Option::None,
        Srgb => "srgb",
        SrgbLinear => "srgb-linear",
        Oklab => "oklab",
        Oklch => "oklch",
        Lab => "lab",
        Lch => "lch",
        XyzD65 => "xyz-d65",
        XyzD50 => "xyz-d50",
        Hsl => "hsl",
        Hwb => "hwb",
        DisplayP3 => "display-p3",
    };
    let hue = match m.hue {
        HueMethod::Shorter => "",
        HueMethod::Longer => " longer hue",
        HueMethod::Increasing => " increasing hue",
        HueMethod::Decreasing => " decreasing hue",
    };
    Some(format!("in {space}{hue}"))
}

fn stop_pos_to_css(pos: &Len, conic: bool) -> String {
    if conic && pos.unit == LenUnit::Percent {
        format!("{}deg", trim_float(pos.value * 360.0))
    } else {
        pos.to_css()
    }
}

pub fn image_to_css(image: &Image) -> String {
    match image {
        Image::None => "none".into(),
        Image::Url(u) => format!("url(\"{}\")", u.replace('"', "\\\"")),
        Image::Gradient(g) => {
            let mut prelude: Vec<String> = Vec::new();
            match g.kind {
                GradientKind::Linear => match g.direction {
                    LinearDirection::Angle(a) if a == 180.0 => {}
                    LinearDirection::Angle(a) => prelude.push(format!("{}deg", trim_float(a))),
                    LinearDirection::Corner { x, y } => prelude.push(format!(
                        "to {} {}",
                        if y < 0 { "top" } else { "bottom" },
                        if x < 0 { "left" } else { "right" }
                    )),
                },
                GradientKind::Radial => {
                    prelude.push(match g.shape {
                        RadialShape::Circle => "circle".into(),
                        RadialShape::Ellipse => "ellipse".into(),
                    });
                    match g.size {
                        RadialSize::Extent(RadialExtent::FarthestCorner) => {}
                        RadialSize::Extent(e) => prelude.push(
                            ["closest-side", "closest-corner", "farthest-side", "farthest-corner"][e as usize].into(),
                        ),
                        RadialSize::Lengths(a, b) => {
                            prelude.push(a.to_css());
                            if g.shape == RadialShape::Ellipse {
                                prelude.push(b.to_css());
                            }
                        }
                    }
                    if g.position != Position::CENTER {
                        prelude.push(format!("at {}", position_to_css(&g.position)));
                    }
                }
                GradientKind::Conic => {
                    if g.from_deg != 0.0 {
                        prelude.push(format!("from {}deg", trim_float(g.from_deg)));
                    }
                    if g.position != Position::CENTER {
                        prelude.push(format!("at {}", position_to_css(&g.position)));
                    }
                }
            }
            if let Some(m) = interpolation_to_css(&g.interpolation) {
                prelude.push(m);
            }
            let conic = g.kind == GradientKind::Conic;
            let mut args: Vec<String> = Vec::new();
            if !prelude.is_empty() {
                args.push(prelude.join(" "));
            }
            for s in &g.stops {
                args.push(match (s.hint, s.pos) {
                    (true, Some(p)) => stop_pos_to_css(&p, conic),
                    (_, Some(p)) => format!("{} {}", color_to_css(s.color), stop_pos_to_css(&p, conic)),
                    (_, None) => color_to_css(s.color),
                });
            }
            let name = match g.kind {
                GradientKind::Linear => "linear-gradient",
                GradientKind::Radial => "radial-gradient",
                GradientKind::Conic => "conic-gradient",
            };
            format!("{}{}({})", if g.repeating { "repeating-" } else { "" }, name, args.join(", "))
        }
    }
}

fn axis_to_css(a: &PosAxis, _horizontal: bool) -> String {
    if a.offset.value == 0.0 {
        return Len::percent(a.fraction).to_css();
    }
    if a.fraction == 0.0 {
        return a.offset.to_css();
    }
    format!("calc({} + {})", Len::percent(a.fraction).to_css(), a.offset.to_css())
}

pub fn position_to_css(p: &Position) -> String {
    format!("{} {}", axis_to_css(&p.x, true), axis_to_css(&p.y, false))
}

fn size_to_css(s: &BgSize) -> String {
    let one = |l: &Option<Len>| l.map_or_else(|| "auto".to_string(), |l| l.to_css());
    match s {
        BgSize::Auto => "auto".into(),
        BgSize::Cover => "cover".into(),
        BgSize::Contain => "contain".into(),
        BgSize::Explicit(w, h) => format!("{} {}", one(w), one(h)),
    }
}

fn repeat_to_css(r: &Repeat) -> String {
    let one = |s: RepeatStyle| match s {
        RepeatStyle::Repeat => "repeat",
        RepeatStyle::NoRepeat => "no-repeat",
        RepeatStyle::Space => "space",
        RepeatStyle::Round => "round",
    };
    match (r.x, r.y) {
        (RepeatStyle::Repeat, RepeatStyle::NoRepeat) => "repeat-x".into(),
        (RepeatStyle::NoRepeat, RepeatStyle::Repeat) => "repeat-y".into(),
        (x, y) if x == y => one(x).into(),
        (x, y) => format!("{} {}", one(x), one(y)),
    }
}

fn attachment_to_css(a: Attachment) -> &'static str {
    match a {
        Attachment::Scroll => "scroll",
        Attachment::Fixed => "fixed",
        Attachment::Local => "local",
    }
}

fn box_to_css(b: BgBox) -> &'static str {
    match b {
        BgBox::BorderBox => "border-box",
        BgBox::PaddingBox => "padding-box",
        BgBox::ContentBox => "content-box",
        BgBox::Text => "text",
        BgBox::NoClip => "no-clip",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(css: &str) -> Gradient {
        match parse_single_image(css).unwrap_or_else(|| panic!("parse failed: {css}")) {
            Image::Gradient(g) => *g,
            other => panic!("not a gradient: {other:?}"),
        }
    }

    fn argb(c: CssColor) -> u32 {
        c.argb()
    }

    fn set(bg: &mut BackgroundStyle, prop: BgProperty, css: &str) -> Option<CssColor> {
        bg.set(prop, css).unwrap_or_else(|_| panic!("rejected: {css}"))
    }

    #[test]
    fn linear_directions() {
        assert_eq!(gradient("linear-gradient(red, blue)").direction, LinearDirection::Angle(180.0));
        assert_eq!(gradient("linear-gradient(to right, red, blue)").direction, LinearDirection::Angle(90.0));
        assert_eq!(gradient("linear-gradient(to top, red, blue)").direction, LinearDirection::Angle(0.0));
        assert_eq!(
            gradient("linear-gradient(to bottom right, red, blue)").direction,
            LinearDirection::Corner { x: 1, y: 1 }
        );
        assert_eq!(
            gradient("linear-gradient(to left top, red, blue)").direction,
            LinearDirection::Corner { x: -1, y: -1 }
        );
        assert_eq!(gradient("linear-gradient(0.25turn, red, blue)").direction, LinearDirection::Angle(90.0));
        assert!(parse_single_image("linear-gradient(to middle, red, blue)").is_none());
        assert!(parse_single_image("linear-gradient(to left right, red, blue)").is_none());
    }

    #[test]
    fn stops_positions_and_two_position_expansion() {
        let g = gradient("linear-gradient(red 10%, blue 20px 40px, rgb(0 0 0 / 50%))");
        assert_eq!(g.stops.len(), 4);
        assert_eq!(g.stops[0].pos, Some(Len::percent(0.1)));
        assert_eq!(g.stops[1].pos, Some(Len::px(20.0)));
        assert_eq!(g.stops[2].pos, Some(Len::px(40.0)));
        assert_eq!(argb(g.stops[2].color), 0xff0000ff);
        assert_eq!(argb(g.stops[3].color), 0x80000000);
        assert_eq!(g.stops[3].pos, None);
    }

    #[test]
    fn color_hints() {
        let g = gradient("linear-gradient(red, 30%, blue)");
        assert_eq!(g.stops.len(), 3);
        assert!(g.stops[1].hint);
        assert_eq!(g.stops[1].pos, Some(Len::percent(0.3)));
        assert!(parse_single_image("linear-gradient(red, 30%, 40%, blue)").is_none());
        assert!(parse_single_image("linear-gradient(30%, red, blue)").is_none());
        assert!(parse_single_image("linear-gradient(red, blue, 30%)").is_none());
    }

    #[test]
    fn single_stop_allowed() {
        assert_eq!(gradient("linear-gradient(red)").stops.len(), 1);
    }

    #[test]
    fn interpolation_any_order() {
        let a = gradient("linear-gradient(to right in oklch longer hue, red, blue)");
        let b = gradient("linear-gradient(in oklch longer hue to right, red, blue)");
        assert_eq!(a.interpolation, Interpolation { space: InterpolationSpace::Oklch, hue: HueMethod::Longer });
        assert_eq!(a, b);
        assert_eq!(gradient("linear-gradient(in xyz, red, blue)").interpolation.space, InterpolationSpace::XyzD65);
        assert!(parse_single_image("linear-gradient(in oklab longer hue, red, blue)").is_none());
    }

    #[test]
    fn radial_prelude() {
        let g = gradient("radial-gradient(red, blue)");
        assert_eq!(g.shape, RadialShape::Ellipse);
        assert_eq!(g.size, RadialSize::Extent(RadialExtent::FarthestCorner));
        assert_eq!(g.position, Position::CENTER);

        let g = gradient("radial-gradient(circle at top left, red, blue)");
        assert_eq!(g.shape, RadialShape::Circle);
        assert_eq!(g.position, Position { x: PosAxis::START, y: PosAxis::START });

        let g = gradient("radial-gradient(20px, red, blue)");
        assert_eq!(g.shape, RadialShape::Circle);
        assert_eq!(g.size, RadialSize::Lengths(Len::px(20.0), Len::px(20.0)));

        let g = gradient("radial-gradient(closest-side ellipse at 30% 70%, red, blue)");
        assert_eq!(g.size, RadialSize::Extent(RadialExtent::ClosestSide));
        assert_eq!(g.position.x.fraction, 0.3);
        assert_eq!(g.position.y.fraction, 0.7);

        let g = gradient("radial-gradient(40px 20%, red, blue)");
        assert_eq!(g.shape, RadialShape::Ellipse);
        assert_eq!(g.size, RadialSize::Lengths(Len::px(40.0), Len::percent(0.2)));

        let g = gradient("radial-gradient(at center, red, blue)");
        assert_eq!(g.position, Position::CENTER);

        assert!(parse_single_image("radial-gradient(circle 10px 20px, red, blue)").is_none());
        assert!(parse_single_image("radial-gradient(circle 10%, red, blue)").is_none());
        assert!(parse_single_image("radial-gradient(ellipse 10px, red, blue)").is_none());
    }

    #[test]
    fn conic() {
        let g = gradient("conic-gradient(from 90deg at 25% 50%, red, blue 0.5turn, green 75%)");
        assert_eq!(g.from_deg, 90.0);
        assert_eq!(g.position.x.fraction, 0.25);
        assert_eq!(g.stops[1].pos, Some(Len::percent(0.5)));
        assert_eq!(g.stops[2].pos, Some(Len::percent(0.75)));
        let g = gradient("repeating-conic-gradient(red 0 15deg, blue 15deg 30deg)");
        assert!(g.repeating);
        assert_eq!(g.stops.len(), 4);
        assert_eq!(g.stops[1].pos, Some(Len::percent(15.0 / 360.0)));
    }

    #[test]
    fn urls() {
        assert_eq!(parse_single_image("url(a.png)"), Some(Image::Url("a.png".into())));
        assert_eq!(parse_single_image("url(\"b c.png\")"), Some(Image::Url("b c.png".into())));
        let svg = "url(\"data:image/svg+xml;utf8,<svg><rect fill='url(#g)'/></svg>\")";
        assert!(matches!(parse_single_image(svg), Some(Image::Url(u)) if u.contains("url(#g)")));
    }

    #[test]
    fn positions() {
        let p = |s: &str| parse_with(s, parse_position);
        assert_eq!(p("center"), Some(Position::CENTER));
        assert_eq!(p("top"), Some(Position { x: PosAxis::CENTER, y: PosAxis::START }));
        assert_eq!(p("top left"), p("left top"));
        let r = p("right 10px bottom 20%").unwrap();
        assert_eq!(r.x, PosAxis { fraction: 1.0, offset: Len::px(-10.0) });
        assert!((r.y.fraction - 0.8).abs() < 1e-6);
        let r = p("10px 30%").unwrap();
        assert_eq!(r.x, PosAxis { fraction: 0.0, offset: Len::px(10.0) });
        assert_eq!(r.y.fraction, 0.3);
        let r = p("center bottom 5px").unwrap();
        assert_eq!(r.x, PosAxis::CENTER);
        assert_eq!(r.y, PosAxis { fraction: 1.0, offset: Len::px(-5.0) });
        assert_eq!(p("top 10px"), None);
        assert_eq!(p("left left"), None);
    }

    #[test]
    fn shorthand_layers_and_color() {
        let mut bg = BackgroundStyle::default();
        let color = set(
            &mut bg,
            BgProperty::Shorthand,
            "url(a.png) no-repeat right 10px top / 50% auto fixed content-box, linear-gradient(red, blue) padding-box border-box #123456",
        );
        assert_eq!(color, Some(CssColor::Argb(0xff123456)));
        assert_eq!(bg.layer_count(), 2);
        let l0 = bg.layer(0);
        assert_eq!(*l0.image, Image::Url("a.png".into()));
        assert_eq!(l0.repeat, Repeat { x: RepeatStyle::NoRepeat, y: RepeatStyle::NoRepeat });
        assert_eq!(l0.position.x, PosAxis { fraction: 1.0, offset: Len::px(-10.0) });
        assert_eq!(l0.size, BgSize::Explicit(Some(Len::percent(0.5)), None));
        assert_eq!(l0.attachment, Attachment::Fixed);
        assert_eq!((l0.origin, l0.clip), (BgBox::ContentBox, BgBox::ContentBox));
        let l1 = bg.layer(1);
        assert_eq!((l1.origin, l1.clip), (BgBox::PaddingBox, BgBox::BorderBox));
        assert!(matches!(l1.image, Image::Gradient(_)));
    }

    #[test]
    fn shorthand_color_only_on_last_layer() {
        let mut bg = BackgroundStyle::default();
        assert!(bg.set(BgProperty::Shorthand, "red url(a.png), url(b.png)").is_err());
        assert_eq!(set(&mut bg, BgProperty::Shorthand, "red"), Some(CssColor::Argb(0xffff0000)));
        assert_eq!(bg.layer_count(), 1);
        assert_eq!(*bg.layer(0).image, Image::None);
    }

    #[test]
    fn shorthand_text_clip() {
        let mut bg = BackgroundStyle::default();
        set(&mut bg, BgProperty::Shorthand, "linear-gradient(red, blue) text");
        assert_eq!(bg.layer(0).clip, BgBox::Text);
        set(&mut bg, BgProperty::Shorthand, "linear-gradient(red, blue) content-box text");
        assert_eq!((bg.layer(0).origin, bg.layer(0).clip), (BgBox::ContentBox, BgBox::Text));
    }

    #[test]
    fn invalid_rejected_whole() {
        let mut bg = BackgroundStyle::default();
        set(&mut bg, BgProperty::Shorthand, "url(a.png)");
        let before = bg.clone();
        assert!(bg.set(BgProperty::Shorthand, "url(b.png) bogus").is_err());
        assert!(bg.set(BgProperty::Size, "10px 20px 30px").is_err());
        assert!(bg.set(BgProperty::Repeat, "repeat-x repeat").is_err());
        assert!(bg.set(BgProperty::Origin, "text").is_err());
        assert_eq!(bg, before);
    }

    #[test]
    fn longhands_cycle_to_layer_count() {
        let mut bg = BackgroundStyle::default();
        set(&mut bg, BgProperty::Size, "10px, 20px");
        set(&mut bg, BgProperty::Image, "url(a.png), url(b.png), url(c.png)");
        assert_eq!(bg.layer(2).size, BgSize::Explicit(Some(Len::px(10.0)), None));
        assert_eq!(bg.layer(1).size, BgSize::Explicit(Some(Len::px(20.0)), None));
        set(&mut bg, BgProperty::BlendMode, "multiply");
        set(&mut bg, BgProperty::Shorthand, "url(a.png), url(b.png) no-repeat");
        assert_eq!(bg.layer(0).size, BgSize::Explicit(Some(Len::px(10.0)), None));
        assert_eq!(bg.layer(0).blend, 1);
        assert_eq!(bg.layer(1).repeat.x, RepeatStyle::NoRepeat);
        set(&mut bg, BgProperty::Size, "");
        set(&mut bg, BgProperty::Image, "");
        set(&mut bg, BgProperty::Shorthand, "url(a.png)");
        assert_eq!(bg.layer(0).size, BgSize::Auto);
        assert_eq!(bg.layer_count(), 1);
    }

    #[test]
    fn position_axes() {
        let mut bg = BackgroundStyle::default();
        set(&mut bg, BgProperty::Image, "url(a.png)");
        set(&mut bg, BgProperty::PositionX, "right 4px");
        set(&mut bg, BgProperty::PositionY, "75%");
        let p = bg.layer(0).position;
        assert_eq!(p.x, PosAxis { fraction: 1.0, offset: Len::px(-4.0) });
        assert_eq!(p.y.fraction, 0.75);
        assert!(bg.set(BgProperty::PositionX, "top").is_err());
    }

    #[test]
    fn reset_keywords() {
        let mut bg = BackgroundStyle::default();
        set(&mut bg, BgProperty::Shorthand, "url(a.png) red");
        assert_eq!(set(&mut bg, BgProperty::Shorthand, "initial"), Some(CssColor::TRANSPARENT));
        assert!(bg.is_initial());
        set(&mut bg, BgProperty::Image, "url(a.png)");
        set(&mut bg, BgProperty::Image, "");
        assert!(bg.is_initial());
    }

    #[test]
    fn serialize_round_trips() {
        let cases = [
            (BgProperty::Image, "linear-gradient(90deg, #ff0000 10%, 30%, #0000ff)"),
            (BgProperty::Image, "repeating-radial-gradient(circle 20px at 25% 75%, #ff0000, #0000ff 40px)"),
            (BgProperty::Image, "conic-gradient(from 45deg in oklch longer hue, #ff0000, #0000ff 180deg)"),
            (BgProperty::Image, "url(\"a.png\"), none"),
            (BgProperty::Size, "cover, 10px auto"),
            (BgProperty::Repeat, "repeat-x, space round"),
            (BgProperty::BlendMode, "multiply"),
        ];
        for (prop, css) in cases {
            let mut bg = BackgroundStyle::default();
            set(&mut bg, BgProperty::Image, "url(a.png), url(b.png)");
            set(&mut bg, prop, css);
            let out = bg.to_css(prop, CssColor::TRANSPARENT);
            let mut again = bg.clone();
            set(&mut again, prop, &out);
            assert_eq!(again.to_css(prop, CssColor::TRANSPARENT), out, "{css} -> {out}");
        }
    }

    #[test]
    fn shorthand_getter_returns_text() {
        let mut bg = BackgroundStyle::default();
        assert!(bg.to_css(BgProperty::Shorthand, CssColor::Argb(0xffff0000)).ends_with("#ff0000"));
        set(&mut bg, BgProperty::Shorthand, "url(a.png) red");
        set(&mut bg, BgProperty::Repeat, "no-repeat");
        assert_eq!(bg.to_css(BgProperty::Shorthand, CssColor::Argb(0xffff0000)), "url(a.png) red");
    }

    #[test]
    fn position_resets_axis_longhands() {
        let mut bg = BackgroundStyle::default();
        set(&mut bg, BgProperty::PositionX, "right");
        set(&mut bg, BgProperty::Position, "top");
        set(&mut bg, BgProperty::Shorthand, "url(a.png)");
        assert_eq!(bg.layer(0).position, Position { x: PosAxis::CENTER, y: PosAxis::START });
    }

    #[test]
    fn non_ascii_function_name_does_not_panic() {
        let mut bg = BackgroundStyle::default();
        assert!(bg.set(BgProperty::Shorthand, "aaaaééééé(red)").is_err());
    }
}
