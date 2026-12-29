//! Paragraphs. Lengths are in 1/`SCALE` px, and places in the text are UTF-8 bytes.

use crate::gdk::RGBA;
use crate::ops::Canvas;
use crate::sys::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::CString;
use std::rc::Rc;

pub const SCALE: i32 = 1024;
const UNIT: f64 = SCALE as f64;
/// The width of lines that don't wrap.
const UNBOUNDED: f64 = 1e7;
/// Keeps a line as wide as its box from wrapping over a rounding error.
const SLACK: f64 = 0.01;
const DEFAULT_SIZE: f64 = 16.0;
const SOFT_HYPHEN: char = '\u{ad}';
/// The typography rounds lines to whole units, so it works in units this many times smaller than a px.
const FINE: f64 = 16.0;

macro_rules! plain_enum {
    ($(#[$meta:meta])* $name:ident { $first:ident $(, $variant:ident)* }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
        pub enum $name { #[default] $first $(, $variant)* }
    };
}

plain_enum!(Alignment {
    Left,
    Center,
    Right
});
plain_enum!(EllipsizeMode { None, End });
plain_enum!(WrapMode { Word });
plain_enum!(Style { Normal, Italic });
plain_enum!(Direction {
    Neutral,
    Ltr,
    Rtl,
    WeakLtr,
    WeakRtl
});
plain_enum!(Gravity { South, East });
plain_enum!(GravityHint { Natural, Strong });
plain_enum!(Underline {
    None,
    Single,
    Double,
    Error,
    Dotted,
    Dashed
});
plain_enum!(Overline { None, Single });
plain_enum!(TextTransform {
    None,
    Capitalize,
    Uppercase,
    Lowercase
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Weight {
    Thin = 0,
    Ultralight,
    Light,
    #[default]
    Normal,
    Medium,
    Semibold,
    Bold,
    Ultrabold,
    Heavy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Stretch {
    UltraCondensed = 1,
    ExtraCondensed,
    Condensed,
    SemiCondensed,
    #[default]
    Normal,
    SemiExpanded,
    Expanded,
    ExtraExpanded,
    UltraExpanded,
}

/// The direction of the first letter that has one.
pub fn find_base_dir(text: &str) -> Direction {
    text.chars()
        .find_map(direction_of)
        .unwrap_or(Direction::Neutral)
}

fn direction_of(ch: char) -> Option<Direction> {
    match ch as u32 {
        0x0590..=0x08FF
        | 0xFB1D..=0xFDFF
        | 0xFE70..=0xFEFF
        | 0x10800..=0x10FFF
        | 0x1E800..=0x1EFFF => Some(Direction::Rtl),
        _ if ch.is_alphabetic() => Some(Direction::Ltr),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rectangle {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl Rectangle {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Rectangle {
        Rectangle {
            x,
            y,
            width,
            height,
        }
    }
    pub fn x(&self) -> i32 {
        self.x
    }
    pub fn y(&self) -> i32 {
        self.y
    }
    pub fn width(&self) -> i32 {
        self.width
    }
    pub fn height(&self) -> i32 {
        self.height
    }
}

fn units(px: f64) -> i32 {
    (px * UNIT).round() as i32
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FontDescription {
    family: String,
    size: f64,
    weight: Weight,
    style: Style,
    stretch: Stretch,
}

impl FontDescription {
    pub fn new() -> FontDescription {
        FontDescription {
            size: DEFAULT_SIZE,
            ..FontDescription::default()
        }
    }
    pub fn set_family(&mut self, family: &str) {
        self.family = family.to_string();
    }
    pub fn set_absolute_size(&mut self, size: f64) {
        self.size = size / UNIT;
    }
    pub fn set_weight(&mut self, weight: Weight) {
        self.weight = weight;
    }
    pub fn set_style(&mut self, style: Style) {
        self.style = style;
    }
    pub fn set_stretch(&mut self, stretch: Stretch) {
        self.stretch = stretch;
    }

    fn key(&self) -> (String, u64, Weight, Style, Stretch) {
        (
            self.family.clone(),
            self.size.to_bits(),
            self.weight,
            self.style,
            self.stretch,
        )
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FontMetrics {
    ascent: i32,
    descent: i32,
    x_height: i32,
}

impl FontMetrics {
    pub fn ascent(&self) -> i32 {
        self.ascent
    }
    pub fn descent(&self) -> i32 {
        self.descent
    }
    pub fn x_height(&self) -> i32 {
        self.x_height
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(u16, u16, u16);

impl Color {
    pub fn red(&self) -> u16 {
        self.0
    }
    pub fn green(&self) -> u16 {
        self.1
    }
    pub fn blue(&self) -> u16 {
        self.2
    }
    fn argb(&self, alpha: u16) -> u32 {
        let c = |v: u16| (v >> 8) as u32;
        c(alpha) << 24 | c(self.0) << 16 | c(self.1) << 8 | c(self.2)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttrType {
    Foreground,
    ForegroundAlpha,
    Background,
    BackgroundAlpha,
    Underline,
    UnderlineColor,
    Overline,
    OverlineColor,
    Strikethrough,
    StrikethroughColor,
    LetterSpacing,
    LineHeight,
    TextTransform,
    Weight,
    FontDesc,
    FontFeatures,
    Shape,
}

#[derive(Clone, Debug)]
enum Value {
    Int(i32),
    Color(Color),
    Font(FontDescription),
    Text(String),
    Shape(Rectangle),
}

#[derive(Clone, Debug)]
pub struct Attribute {
    kind: AttrType,
    value: Value,
    start: u32,
    end: u32,
}

pub type AttrInt = Attribute;
pub type AttrColor = Attribute;
pub struct AttrFontDesc;
pub struct AttrFontFeatures;
pub struct AttrShape;

impl Attribute {
    fn of(kind: AttrType, value: Value) -> Attribute {
        Attribute {
            kind,
            value,
            start: 0,
            end: u32::MAX,
        }
    }
    pub fn set_start_index(&mut self, start: u32) {
        self.start = start;
    }
    pub fn set_end_index(&mut self, end: u32) {
        self.end = end;
    }
    pub fn type_(&self) -> AttrType {
        self.kind
    }
    fn int(&self) -> i32 {
        if let Value::Int(v) = self.value {
            v
        } else {
            0
        }
    }

    pub fn new_foreground(r: u16, g: u16, b: u16) -> Attribute {
        Attribute::of(AttrType::Foreground, Value::Color(Color(r, g, b)))
    }
    pub fn new_background(r: u16, g: u16, b: u16) -> Attribute {
        Attribute::of(AttrType::Background, Value::Color(Color(r, g, b)))
    }
    pub fn new_underline_color(r: u16, g: u16, b: u16) -> Attribute {
        Attribute::of(AttrType::UnderlineColor, Value::Color(Color(r, g, b)))
    }
    pub fn new_overline_color(r: u16, g: u16, b: u16) -> Attribute {
        Attribute::of(AttrType::OverlineColor, Value::Color(Color(r, g, b)))
    }
    pub fn new_strikethrough_color(r: u16, g: u16, b: u16) -> Attribute {
        Attribute::of(AttrType::StrikethroughColor, Value::Color(Color(r, g, b)))
    }
    pub fn new_foreground_alpha(alpha: u16) -> Attribute {
        Attribute::of(AttrType::ForegroundAlpha, Value::Int(alpha as i32))
    }
    pub fn new_background_alpha(alpha: u16) -> Attribute {
        Attribute::of(AttrType::BackgroundAlpha, Value::Int(alpha as i32))
    }
    pub fn new_underline(underline: Underline) -> Attribute {
        Attribute::of(AttrType::Underline, Value::Int(underline as i32))
    }
    pub fn new_overline(overline: Overline) -> Attribute {
        Attribute::of(AttrType::Overline, Value::Int(overline as i32))
    }
    pub fn new_strikethrough(on: bool) -> Attribute {
        Attribute::of(AttrType::Strikethrough, Value::Int(on as i32))
    }
    pub fn new_letter_spacing(spacing: i32) -> Attribute {
        Attribute::of(AttrType::LetterSpacing, Value::Int(spacing))
    }
    pub fn new_line_height_absolute(height: i32) -> Attribute {
        Attribute::of(AttrType::LineHeight, Value::Int(height))
    }
    pub fn new_text_transform(transform: TextTransform) -> Attribute {
        Attribute::of(AttrType::TextTransform, Value::Int(transform as i32))
    }
}

impl AttrFontDesc {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(desc: &FontDescription) -> Attribute {
        Attribute::of(AttrType::FontDesc, Value::Font(desc.clone()))
    }
}

impl AttrFontFeatures {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(features: &str) -> Attribute {
        Attribute::of(AttrType::FontFeatures, Value::Text(features.to_string()))
    }
}

impl AttrShape {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(_ink: &Rectangle, logical: &Rectangle) -> Attribute {
        Attribute::of(AttrType::Shape, Value::Shape(*logical))
    }
}

/// Of attributes that overlap, the one that starts last wins, then the one inserted last.
#[derive(Clone, Default)]
pub struct AttrList(Rc<RefCell<Vec<Attribute>>>);

impl AttrList {
    pub fn new() -> AttrList {
        AttrList::default()
    }
    pub fn insert(&self, attr: impl Into<Attribute>) {
        let attr = attr.into();
        let mut list = self.0.borrow_mut();
        let at = list.partition_point(|a| a.start <= attr.start);
        list.insert(at, attr);
    }
    pub fn copy(&self) -> Option<AttrList> {
        Some(AttrList(Rc::new(RefCell::new(self.0.borrow().clone()))))
    }
    /// Text at `pos` had `remove` bytes replaced by `add` others.
    pub fn update(&self, pos: i32, remove: i32, add: i32) {
        let (pos, removed_to, add) = (pos as u32, (pos + remove) as u32, add as u32);
        let moved = |at: u32| match at {
            u32::MAX => at,
            _ if at <= pos => at,
            _ if at <= removed_to => pos + add,
            _ => at - (removed_to - pos) + add,
        };
        let mut list = self.0.borrow_mut();
        for a in list.iter_mut() {
            (a.start, a.end) = (moved(a.start), moved(a.end));
        }
        list.retain(|a| a.start < a.end);
    }
    /// Removes those `takes` answers true for.
    pub fn filter(&self, mut takes: impl FnMut(&Attribute) -> bool) -> Option<AttrList> {
        self.0.borrow_mut().retain(|a| !takes(a));
        None
    }
    pub fn attributes(&self) -> Vec<Attribute> {
        self.0.borrow().clone()
    }
}

#[derive(Clone, Default)]
pub struct Context(Rc<Setting>);

#[derive(Default)]
struct Setting {
    base_dir: Cell<Direction>,
    gravity: Cell<Gravity>,
    hint: Cell<GravityHint>,
}

thread_local! {
    static METRICS: RefCell<HashMap<(String, u64, Weight, Style, Stretch), FontMetrics>> = RefCell::default();
}

impl Context {
    pub fn set_base_dir(&self, direction: Direction) {
        self.0.base_dir.set(direction);
    }
    pub fn set_base_gravity(&self, gravity: Gravity) {
        self.0.gravity.set(gravity);
    }
    pub fn set_gravity_hint(&self, hint: GravityHint) {
        self.0.hint.set(hint);
    }

    pub fn metrics(&self, desc: Option<&FontDescription>, _language: Option<&()>) -> FontMetrics {
        let desc = desc.cloned().unwrap_or_else(FontDescription::new);
        if let Some(found) = METRICS.with(|m| m.borrow().get(&desc.key()).copied()) {
            return found;
        }
        let run = Run {
            font: desc.clone(),
            ..Run::default()
        };
        let text = Typography::build(
            &[(run.clone(), Piece::Text("x".into()))],
            &Shape::default(),
            0xff00_0000,
        );
        let mut raw = OH_Drawing_Font_Metrics::default();
        let style = run.style(0xff00_0000);
        unsafe {
            OH_Drawing_TypographyLayout(text.0, UNBOUNDED);
            OH_Drawing_TextStyleGetFontMetrics(text.0, style.0, &mut raw);
        }
        let metrics = FontMetrics {
            ascent: units(-raw.ascent as f64 / FINE),
            descent: units(raw.descent as f64 / FINE),
            x_height: units(raw.xHeight.abs() as f64 / FINE),
        };
        METRICS.with(|m| m.borrow_mut().insert(desc.key(), metrics));
        metrics
    }
}

#[derive(Clone, Debug, Default)]
struct Run {
    font: FontDescription,
    color: Option<Color>,
    alpha: Option<u16>,
    background: Option<Color>,
    background_alpha: Option<u16>,
    underline: Underline,
    overline: bool,
    strikethrough: bool,
    decoration_color: Option<Color>,
    letter_spacing: f64,
    line_height: f64,
    transform: TextTransform,
    features: String,
    shape: Option<Rectangle>,
}

struct TextStyle(*mut OH_Drawing_TextStyle);

impl Drop for TextStyle {
    fn drop(&mut self) {
        unsafe { OH_Drawing_DestroyTextStyle(self.0) };
    }
}

type AddDecoration = unsafe extern "C" fn(*mut OH_Drawing_TextStyle, i32);

/// Before API 18 a run has one decoration.
fn add_decoration() -> Option<AddDecoration> {
    crate::platform::symbol(c"OH_Drawing_AddTextStyleDecoration")
}

impl Run {
    fn set(&mut self, attr: &Attribute) {
        let color = || {
            if let Value::Color(c) = attr.value {
                Some(c)
            } else {
                None
            }
        };
        match (attr.kind, &attr.value) {
            (AttrType::Foreground, _) => (self.color, self.alpha) = (color(), None),
            (AttrType::ForegroundAlpha, _) => self.alpha = Some(attr.int() as u16),
            (AttrType::Background, _) => (self.background, self.background_alpha) = (color(), None),
            (AttrType::BackgroundAlpha, _) => self.background_alpha = Some(attr.int() as u16),
            (AttrType::Underline, _) => {
                let all = [
                    Underline::None,
                    Underline::Single,
                    Underline::Double,
                    Underline::Error,
                    Underline::Dotted,
                    Underline::Dashed,
                ];
                self.underline = all[attr.int() as usize % all.len()];
            }
            (AttrType::Overline, _) => self.overline = attr.int() != 0,
            (AttrType::Strikethrough, _) => self.strikethrough = attr.int() != 0,
            (
                AttrType::UnderlineColor | AttrType::OverlineColor | AttrType::StrikethroughColor,
                _,
            ) => self.decoration_color = color(),
            (AttrType::LetterSpacing, _) => self.letter_spacing = attr.int() as f64 / UNIT,
            (AttrType::LineHeight, _) => self.line_height = attr.int() as f64 / UNIT,
            (AttrType::TextTransform, _) => {
                let all = [
                    TextTransform::None,
                    TextTransform::Capitalize,
                    TextTransform::Uppercase,
                    TextTransform::Lowercase,
                ];
                self.transform = all[attr.int() as usize % all.len()];
            }
            (_, Value::Font(font)) => self.font = font.clone(),
            (_, Value::Text(features)) => self.features = features.clone(),
            (_, Value::Shape(shape)) => self.shape = Some(*shape),
            _ => {}
        }
    }

    fn argb(&self, default: u32) -> u32 {
        match (&self.color, self.alpha) {
            (Some(color), alpha) => color.argb(alpha.unwrap_or(u16::MAX)),
            (None, _) => default,
        }
    }

    fn style(&self, default: u32) -> TextStyle {
        let style = TextStyle(unsafe { OH_Drawing_CreateTextStyle() });
        let raw = style.0;
        let color = self.argb(default);
        unsafe {
            OH_Drawing_SetTextStyleColor(raw, color);
            OH_Drawing_SetTextStyleFontSize(raw, self.font.size * FINE);
            OH_Drawing_SetTextStyleFontStyleStruct(
                raw,
                OH_Drawing_FontStyleStruct {
                    weight: self.font.weight as OH_Drawing_FontWeight,
                    width: self.font.stretch as OH_Drawing_FontWidth,
                    slant: if self.font.style == Style::Italic {
                        FONT_STYLE_ITALIC
                    } else {
                        FONT_STYLE_NORMAL
                    },
                },
            );
            let families: Vec<CString> = self
                .font
                .family
                .split(',')
                .filter_map(|f| CString::new(f.trim().trim_matches(['"', '\''])).ok())
                .filter(|f| !f.is_empty())
                .collect();
            let mut names: Vec<_> = families.iter().map(|f| f.as_ptr()).collect();
            if !names.is_empty() {
                OH_Drawing_SetTextStyleFontFamilies(raw, names.len() as i32, names.as_mut_ptr());
            }
            if self.letter_spacing != 0.0 {
                OH_Drawing_SetTextStyleLetterSpacing(raw, self.letter_spacing * FINE);
            }
            if self.line_height > 0.0 {
                OH_Drawing_SetTextStyleFontHeight(raw, self.line_height / self.font.size);
                OH_Drawing_SetTextStyleHalfLeading(raw, true);
            }
            if let Some(background) = &self.background {
                let brush = OH_Drawing_BrushCreate();
                OH_Drawing_BrushSetColor(
                    brush,
                    background.argb(self.background_alpha.unwrap_or(u16::MAX)),
                );
                OH_Drawing_SetTextStyleBackgroundBrush(raw, brush);
                OH_Drawing_BrushDestroy(brush);
            }
            self.decorate(raw, color);
            for (tag, value) in features(&self.features) {
                OH_Drawing_TextStyleAddFontFeature(raw, tag.as_ptr(), value);
            }
        }
        style
    }

    unsafe fn decorate(&self, raw: *mut OH_Drawing_TextStyle, color: u32) {
        let lines = [
            (self.underline != Underline::None, TEXT_DECORATION_UNDERLINE),
            (self.overline, TEXT_DECORATION_OVERLINE),
            (self.strikethrough, TEXT_DECORATION_LINE_THROUGH),
        ];
        let mut drawn = lines
            .into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, line)| line as i32);
        let Some(first) = drawn.next() else { return };
        OH_Drawing_SetTextStyleDecoration(raw, first);
        if let Some(add) = add_decoration() {
            drawn.for_each(|line| add(raw, line));
        }
        let alpha = (color >> 24) as u16 * 257;
        OH_Drawing_SetTextStyleDecorationColor(
            raw,
            self.decoration_color.map_or(color, |c| c.argb(alpha)),
        );
        let kind = match self.underline {
            Underline::Double => TEXT_DECORATION_STYLE_DOUBLE,
            Underline::Error => TEXT_DECORATION_STYLE_WAVY,
            Underline::Dotted => TEXT_DECORATION_STYLE_DOTTED,
            Underline::Dashed => TEXT_DECORATION_STYLE_DASHED,
            _ => TEXT_DECORATION_STYLE_SOLID,
        };
        OH_Drawing_SetTextStyleDecorationStyle(raw, kind as i32);
    }
}

/// `"tnum", "ss01" 2, "kern" off` as tags and values.
fn features(css: &str) -> Vec<(CString, i32)> {
    let one = |part: &str| {
        let part = part.trim().replace(['"', '\''], " ");
        let mut words = part.split([' ', '=']).filter(|w| !w.is_empty());
        let tag = CString::new(words.next()?).ok()?;
        let value = match words.next() {
            None | Some("on") => 1,
            Some("off") => 0,
            Some(n) => n.parse().ok()?,
        };
        Some((tag, value))
    };
    css.split(',').filter_map(one).collect()
}

enum Piece {
    Text(String),
    Room { width: f64, above: f64, height: f64 },
}

#[derive(Clone, Default)]
struct Shape {
    direction: Direction,
    align: Alignment,
    justify: bool,
    /// 0 for any number.
    lines: usize,
    ellipsizes: bool,
    base: Run,
}

struct Typography(*mut OH_Drawing_Typography);

impl Drop for Typography {
    fn drop(&mut self) {
        unsafe { OH_Drawing_DestroyTypography(self.0) };
    }
}

fn fonts() -> *mut OH_Drawing_FontCollection {
    thread_local!(static FONTS: *mut OH_Drawing_FontCollection = {
        let global = crate::platform::symbol::<unsafe extern "C" fn() -> *mut OH_Drawing_FontCollection>(c"OH_Drawing_GetFontCollectionGlobalInstance");
        unsafe { global.map_or_else(|| OH_Drawing_CreateSharedFontCollection(), |get| get()) }
    });
    FONTS.with(|f| *f)
}

pub fn add_font_file(path: &str) -> Option<String> {
    thread_local!(static ADDED: RefCell<HashMap<String, Option<String>>> = RefCell::new(HashMap::new()));
    if let Some(known) = ADDED.with(|a| a.borrow().get(path).cloned()) {
        return known;
    }
    let name = format!("mason{}", ADDED.with(|a| a.borrow().len()));
    let (family, file) = (CString::new(name.clone()).ok()?, CString::new(path).ok()?);
    let added = (unsafe { OH_Drawing_RegisterFont(fonts(), family.as_ptr(), file.as_ptr()) } == 0)
        .then_some(name);
    ADDED.with(|a| a.borrow_mut().insert(path.to_string(), added.clone()));
    added
}

/// Whether a placeholder's baseline offset counts from its bottom, as ArkUI's do, or from its top, as Skia's do.
fn rooms_hang_from_bottom() -> bool {
    thread_local!(static FROM_BOTTOM: Cell<Option<bool>> = const { Cell::new(None) });
    if let Some(known) = FROM_BOTTOM.with(Cell::get) {
        return known;
    }
    const SIDE: f64 = 1000.0;
    FROM_BOTTOM.with(|f| f.set(Some(false)));
    let text = Typography::build(
        &[(
            Run::default(),
            Piece::Room {
                width: SIDE,
                above: SIDE,
                height: SIDE,
            },
        )],
        &Shape::default(),
        TINT,
    );
    let height = unsafe {
        OH_Drawing_TypographyLayout(text.0, UNBOUNDED);
        OH_Drawing_TypographyGetHeight(text.0) / FINE
    };
    let is_from_bottom = height > SIDE * 1.5;
    FROM_BOTTOM.with(|f| f.set(Some(is_from_bottom)));
    is_from_bottom
}

impl Typography {
    fn build(pieces: &[(Run, Piece)], shape: &Shape, color: u32) -> Typography {
        unsafe {
            let style = OH_Drawing_CreateTypographyStyle();
            let rtl = shape.direction == Direction::Rtl;
            OH_Drawing_SetTypographyTextDirection(
                style,
                if rtl {
                    TEXT_DIRECTION_RTL
                } else {
                    TEXT_DIRECTION_LTR
                } as i32,
            );
            let align = match shape.align {
                _ if shape.justify => TEXT_ALIGN_JUSTIFY,
                Alignment::Left => TEXT_ALIGN_LEFT,
                Alignment::Center => TEXT_ALIGN_CENTER,
                Alignment::Right => TEXT_ALIGN_RIGHT,
            };
            OH_Drawing_SetTypographyTextAlign(style, align as i32);
            OH_Drawing_SetTypographyTextWordBreakType(style, WORD_BREAK_TYPE_NORMAL as i32);
            OH_Drawing_SetTypographyTextBreakStrategy(style, BREAK_STRATEGY_GREEDY as i32);
            if shape.ellipsizes {
                OH_Drawing_SetTypographyTextMaxLines(style, shape.lines.max(1) as i32);
                OH_Drawing_SetTypographyTextEllipsis(style, c"\u{2026}".as_ptr());
                OH_Drawing_SetTypographyTextEllipsisModal(style, ELLIPSIS_MODAL_TAIL as i32);
            }
            let base = shape.base.style(color);
            OH_Drawing_SetTypographyTextStyle(style, base.0);
            let handler = OH_Drawing_CreateTypographyHandler(style, fonts());
            for (run, piece) in pieces {
                let run = run.style(color);
                OH_Drawing_TypographyHandlerPushTextStyle(handler, run.0);
                match piece {
                    Piece::Text(text) => {
                        let text = CString::new(text.replace('\0', " ")).unwrap_or_default();
                        OH_Drawing_TypographyHandlerAddText(handler, text.as_ptr());
                    }
                    Piece::Room {
                        width,
                        above,
                        height,
                    } => {
                        let from = if rooms_hang_from_bottom() {
                            *height
                        } else {
                            0.0
                        };
                        let mut span = OH_Drawing_PlaceholderSpan {
                            width: *width * FINE,
                            height: *height * FINE,
                            alignment: ALIGNMENT_OFFSET_AT_BASELINE,
                            baseline: 0,
                            baselineOffset: (*above - from) * FINE,
                        };
                        OH_Drawing_TypographyHandlerAddPlaceholder(handler, &mut span);
                    }
                }
                OH_Drawing_TypographyHandlerPopTextStyle(handler);
            }
            let typography = OH_Drawing_CreateTypography(handler);
            OH_Drawing_DestroyTypographyHandler(handler);
            OH_Drawing_DestroyTypographyStyle(style);
            Typography(typography)
        }
    }
}

/// A character drawn upright in a vertical line, turned back from the line's direction.
struct Upright {
    byte: usize,
    glyph: Typography,
    /// Its height, and how far its box is from the left of an em square.
    height: f64,
    inset: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Line {
    start: usize,
    end: usize,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    baseline: f64,
}

/// A paragraph with its lines; it no longer changes.
struct Laid {
    text: Typography,
    lines: Vec<Line>,
    /// Bytes of the source and UTF-16 units of what is drawn, for the start of each character.
    places: Vec<(usize, usize)>,
    uprights: Vec<Upright>,
    /// Whether some text takes the colour it is drawn in.
    is_tinted: bool,
}

fn paint(text: &Typography, canvas: &Canvas, x: f64) {
    canvas.save();
    unsafe {
        OH_Drawing_CanvasScale(canvas.raw, (1.0 / FINE) as f32, (1.0 / FINE) as f32);
        OH_Drawing_TypographyPaint(text.0, canvas.raw, x * FINE, 0.0);
    }
    canvas.restore();
}

impl Laid {
    fn unit(&self, byte: usize) -> usize {
        let at = self.places.partition_point(|(b, _)| *b < byte);
        self.places
            .get(at)
            .or(self.places.last())
            .map_or(0, |(_, u)| *u)
    }

    fn byte(&self, unit: usize) -> usize {
        let at = self.places.partition_point(|(_, u)| *u <= unit);
        self.places.get(at.max(1) - 1).map_or(0, |(b, _)| *b)
    }

    /// Left and right of the boxes of these characters, with whether each is right to left.
    fn boxes(&self, start: usize, end: usize) -> Vec<([f64; 4], bool)> {
        unsafe {
            let raw = OH_Drawing_TypographyGetRectsForRange(
                self.text.0,
                self.unit(start),
                self.unit(end),
                RECT_HEIGHT_STYLE_MAX,
                RECT_WIDTH_STYLE_TIGHT,
            );
            if raw.is_null() {
                return Vec::new();
            }
            let out = (0..OH_Drawing_GetSizeOfTextBox(raw) as i32)
                .map(|i| {
                    let sides = [
                        OH_Drawing_GetLeftFromTextBox(raw, i),
                        OH_Drawing_GetTopFromTextBox(raw, i),
                        OH_Drawing_GetRightFromTextBox(raw, i),
                        OH_Drawing_GetBottomFromTextBox(raw, i),
                    ];
                    (
                        sides.map(|side| side as f64 / FINE),
                        OH_Drawing_GetTextDirectionFromTextBox(raw, i) == TEXT_DIRECTION_RTL as i32,
                    )
                })
                .collect();
            OH_Drawing_TypographyDestroyTextBox(raw);
            out
        }
    }

    fn line_of(&self, byte: usize) -> usize {
        self.lines
            .iter()
            .rposition(|l| l.start <= byte)
            .unwrap_or(0)
    }

    fn draw(&self, canvas: &Canvas) {
        paint(&self.text, canvas, 0.0);
        for upright in &self.uprights {
            let line = self.lines[self.line_of(upright.byte)];
            let Some(([x, ..], _)) = self.boxes(upright.byte, upright.byte + 1).first().copied()
            else {
                continue;
            };
            canvas.save();
            canvas.translate(
                x as f32,
                (line.y + line.height / 2.0 + upright.height / 2.0) as f32,
            );
            unsafe { OH_Drawing_CanvasRotate(canvas.raw, -90.0, 0.0, 0.0) };
            paint(&upright.glyph, canvas, upright.inset);
            canvas.restore();
        }
    }
}

fn stays_upright(ch: char) -> bool {
    matches!(ch as u32, 0x1100..=0x11FF | 0x2E80..=0x9FFF | 0xA960..=0xA97F | 0xAC00..=0xD7FF | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F | 0xFF01..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1FAFF | 0x20000..=0x3FFFD)
}

struct Paragraph {
    context: Context,
    text: RefCell<String>,
    attributes: RefCell<Option<AttrList>>,
    font: RefCell<Option<FontDescription>>,
    width: Cell<i32>,
    height: Cell<i32>,
    indent: Cell<i32>,
    alignment: Cell<Alignment>,
    justify: Cell<bool>,
    ellipsize: Cell<EllipsizeMode>,
    auto_dir: Cell<bool>,
    laid: RefCell<Option<Rc<Laid>>>,
}

#[derive(Clone)]
pub struct Layout(Rc<Paragraph>);

const TINT: u32 = 0xff00_0000;

impl Layout {
    pub fn new(context: &Context) -> Layout {
        Layout(Rc::new(Paragraph {
            context: context.clone(),
            text: RefCell::default(),
            attributes: RefCell::default(),
            font: RefCell::default(),
            width: Cell::new(-1),
            height: Cell::new(-1),
            indent: Cell::new(0),
            alignment: Cell::default(),
            justify: Cell::new(false),
            ellipsize: Cell::default(),
            auto_dir: Cell::new(true),
            laid: RefCell::default(),
        }))
    }

    pub fn copy(&self) -> Layout {
        let p = &*self.0;
        Layout(Rc::new(Paragraph {
            context: p.context.clone(),
            text: p.text.clone(),
            attributes: RefCell::new(p.attributes.borrow().as_ref().and_then(AttrList::copy)),
            font: p.font.clone(),
            width: p.width.clone(),
            height: p.height.clone(),
            indent: p.indent.clone(),
            alignment: p.alignment.clone(),
            justify: p.justify.clone(),
            ellipsize: p.ellipsize.clone(),
            auto_dir: p.auto_dir.clone(),
            laid: RefCell::default(),
        }))
    }

    fn changed(&self) {
        self.0.laid.take();
    }

    fn update<T: Copy + PartialEq>(&self, cell: &Cell<T>, value: T) {
        if cell.replace(value) != value {
            self.changed();
        }
    }

    pub fn text(&self) -> String {
        self.0.text.borrow().clone()
    }
    pub fn set_text(&self, text: &str) {
        self.0.text.replace(text.to_string());
        self.changed();
    }
    pub fn attributes(&self) -> Option<AttrList> {
        self.0.attributes.borrow().clone()
    }
    pub fn set_attributes(&self, attributes: Option<&AttrList>) {
        self.0.attributes.replace(attributes.cloned());
        self.changed();
    }
    pub fn set_font_description(&self, desc: Option<&FontDescription>) {
        if self.0.font.borrow().as_ref() != desc {
            self.0.font.replace(desc.cloned());
            self.changed();
        }
    }
    pub fn width(&self) -> i32 {
        self.0.width.get()
    }
    pub fn set_width(&self, width: i32) {
        self.update(&self.0.width, width);
    }
    /// Negative: that many lines.
    pub fn set_height(&self, height: i32) {
        self.update(&self.0.height, height);
    }
    pub fn indent(&self) -> i32 {
        self.0.indent.get()
    }
    pub fn set_indent(&self, indent: i32) {
        self.update(&self.0.indent, indent);
    }
    pub fn alignment(&self) -> Alignment {
        self.0.alignment.get()
    }
    pub fn set_alignment(&self, alignment: Alignment) {
        self.update(&self.0.alignment, alignment);
    }
    pub fn set_justify(&self, justify: bool) {
        self.update(&self.0.justify, justify);
    }
    pub fn set_ellipsize(&self, ellipsize: EllipsizeMode) {
        self.update(&self.0.ellipsize, ellipsize);
    }
    pub fn set_wrap(&self, _wrap: WrapMode) {}
    pub fn set_auto_dir(&self, auto_dir: bool) {
        self.update(&self.0.auto_dir, auto_dir);
    }

    fn runs(&self, text: &str) -> Vec<(usize, usize, Run)> {
        let base = Run {
            font: self
                .0
                .font
                .borrow()
                .clone()
                .unwrap_or_else(FontDescription::new),
            ..Run::default()
        };
        let attributes = self
            .0
            .attributes
            .borrow()
            .as_ref()
            .map(AttrList::attributes)
            .unwrap_or_default();
        let mut cuts = vec![0, text.len()];
        for a in &attributes {
            cuts.extend([a.start as usize, a.end as usize].map(|at| at.min(text.len())));
        }
        cuts.sort_unstable();
        cuts.dedup();
        let mut out = Vec::new();
        for pair in cuts.windows(2) {
            let mut run = base.clone();
            for a in attributes
                .iter()
                .filter(|a| a.start as usize <= pair[0] && a.end as usize > pair[0])
            {
                run.set(a);
            }
            out.push((pair[0], pair[1], run));
        }
        out
    }

    fn laid(&self) -> Rc<Laid> {
        if let Some(laid) = self.0.laid.borrow().as_ref() {
            return laid.clone();
        }
        let laid = Rc::new(self.lay_out(TINT));
        self.0.laid.replace(Some(laid.clone()));
        laid
    }

    fn lay_out(&self, color: u32) -> Laid {
        let mut shown = Vec::new();
        loop {
            let laid = self.lay_out_with(&shown, color);
            let text = self.0.text.borrow();
            let broken = laid
                .lines
                .iter()
                .skip(1)
                .filter(|l| text[..l.start].ends_with(SOFT_HYPHEN));
            let broken: Vec<usize> = broken
                .map(|l| l.start - SOFT_HYPHEN.len_utf8())
                .filter(|at| !shown.contains(at))
                .collect();
            if broken.is_empty() {
                return laid;
            }
            shown.extend(broken);
        }
    }

    /// Lays the text out with the soft hyphens at these places shown.
    fn lay_out_with(&self, shown: &[usize], color: u32) -> Laid {
        let p = &*self.0;
        let text = p.text.borrow();
        let vertical = p.context.0.gravity.get() == Gravity::East;
        let all_upright = p.context.0.hint.get() == GravityHint::Strong;
        let mut pieces: Vec<(Run, Piece)> = Vec::new();
        let (mut places, mut uprights) = (Vec::with_capacity(text.len() + 1), Vec::new());
        let (mut unit, mut starts_word, mut is_tinted) = (0, true, false);
        for (start, end, run) in self.runs(&text) {
            is_tinted |= run.color.is_none();
            if let Some(shape) = &run.shape {
                for (at, ch) in text[start..end].char_indices() {
                    places.push((start + at, unit));
                    unit += 1;
                    let [width, above, height] =
                        [shape.width, -shape.y, shape.height].map(|v| v as f64 / UNIT);
                    pieces.push((
                        run.clone(),
                        Piece::Room {
                            width,
                            above,
                            height,
                        },
                    ));
                    starts_word = ch.is_whitespace();
                }
                continue;
            }
            let mut out = String::new();
            for (at, ch) in text[start..end].char_indices() {
                let ch = if ch == SOFT_HYPHEN && shown.contains(&(start + at)) {
                    '-'
                } else {
                    ch
                };
                places.push((start + at, unit));
                if vertical && !ch.is_whitespace() && (all_upright || stays_upright(ch)) {
                    if !out.is_empty() {
                        pieces.push((run.clone(), Piece::Text(std::mem::take(&mut out))));
                    }
                    let em = run.font.size;
                    let glyph = Typography::build(
                        &[(run.clone(), Piece::Text(ch.to_string()))],
                        &Shape {
                            base: run.clone(),
                            ..Shape::default()
                        },
                        color,
                    );
                    let (width, height) = unsafe {
                        OH_Drawing_TypographyLayout(glyph.0, UNBOUNDED);
                        (
                            OH_Drawing_TypographyGetLongestLine(glyph.0) / FINE,
                            OH_Drawing_TypographyGetHeight(glyph.0) / FINE,
                        )
                    };
                    pieces.push((
                        run.clone(),
                        Piece::Room {
                            width: height,
                            above: em * 0.88,
                            height: em,
                        },
                    ));
                    uprights.push(Upright {
                        byte: start + at,
                        glyph,
                        height: width,
                        inset: 0.0,
                    });
                    unit += 1;
                    continue;
                }
                let before = out.len();
                match run.transform {
                    TextTransform::Uppercase => out.extend(ch.to_uppercase()),
                    TextTransform::Lowercase => out.extend(ch.to_lowercase()),
                    TextTransform::Capitalize if starts_word => out.extend(ch.to_uppercase()),
                    _ => out.push(ch),
                }
                starts_word = !(ch.is_alphanumeric() || ch == '\'' || ch == '\u{2019}');
                unit += out[before..].encode_utf16().count();
            }
            if !out.is_empty() {
                pieces.push((run, Piece::Text(out)));
            }
        }
        places.push((text.len(), unit));

        let direction = match p.context.0.base_dir.get() {
            Direction::Neutral => Direction::Ltr,
            _ if p.auto_dir.get() => find_base_dir(&text),
            given => given,
        };
        let wraps = p.width.get() >= 0;
        let ellipsizes = p.ellipsize.get() != EllipsizeMode::None && wraps;
        let base = match self.runs(" ").into_iter().next() {
            Some((_, _, run)) => Run { shape: None, ..run },
            None => Run::default(),
        };
        let shape = Shape {
            direction,
            align: if wraps {
                p.alignment.get()
            } else {
                Alignment::Left
            },
            justify: p.justify.get() && wraps,
            lines: if p.height.get() < 0 {
                -p.height.get() as usize
            } else {
                1
            },
            ellipsizes,
            base,
        };
        let typography = Typography::build(&pieces, &shape, color);
        unsafe {
            if p.indent.get() != 0 {
                let indents = [(p.indent.get() as f64 / UNIT * FINE) as f32, 0.0];
                OH_Drawing_TypographySetIndents(typography.0, 2, indents.as_ptr());
            }
            let width = if wraps {
                (p.width.get() as f64 / UNIT + SLACK) * FINE
            } else {
                UNBOUNDED
            };
            OH_Drawing_TypographyLayout(typography.0, width);
            // A word that is wider than the paragraph runs out of it.
            if wraps && !ellipsizes {
                let widest = OH_Drawing_TypographyGetMinIntrinsicWidth(typography.0);
                if widest > width {
                    OH_Drawing_TypographyLayout(typography.0, widest.ceil());
                }
            }
        }
        let mut laid = Laid {
            text: typography,
            lines: Vec::new(),
            places,
            uprights,
            is_tinted,
        };
        laid.lines = laid.read_lines(text.len());
        laid
    }

    pub(crate) fn drawing(&self, color: &RGBA) -> Rc<dyn Fn(&Canvas)> {
        let laid = self.laid();
        let laid = match laid.is_tinted && color.argb() != TINT {
            true => Rc::new(self.lay_out(color.argb())),
            false => laid,
        };
        Rc::new(move |canvas| laid.draw(canvas))
    }

    /// The ink's extents are given as those of the lines.
    pub fn extents(&self) -> (Rectangle, Rectangle) {
        let laid = self.laid();
        let left = laid
            .lines
            .iter()
            .map(|l| l.x)
            .reduce(f64::min)
            .unwrap_or(0.0);
        let right = laid
            .lines
            .iter()
            .map(|l| l.x + l.width)
            .reduce(f64::max)
            .unwrap_or(0.0);
        let height = laid.lines.last().map_or(0.0, |l| l.y + l.height);
        let all = Rectangle::new(units(left), 0, units(right - left), units(height));
        (all, all)
    }

    /// In whole pixels, rounded outwards.
    pub fn pixel_extents(&self) -> (Rectangle, Rectangle) {
        let (_, all) = self.extents();
        let (from, to) = (
            |v: i32| (v as f64 / UNIT).floor() as i32,
            |v: i32| (v as f64 / UNIT).ceil() as i32,
        );
        let (x, y) = (from(all.x), from(all.y));
        let all = Rectangle::new(x, y, to(all.x + all.width) - x, to(all.y + all.height) - y);
        (all, all)
    }

    pub fn pixel_size(&self) -> (i32, i32) {
        let (_, all) = self.extents();
        let px = |v: i32| (v as f64 / UNIT).ceil() as i32;
        (px(all.width), px(all.height))
    }

    pub fn baseline(&self) -> i32 {
        self.laid().lines.first().map_or(0, |l| units(l.baseline))
    }

    /// Width is negative where text runs to the left.
    pub fn index_to_pos(&self, index: i32) -> Rectangle {
        let laid = self.laid();
        let index = (index.max(0) as usize).min(self.0.text.borrow().len());
        let Some(line) = laid.lines.get(laid.line_of(index)).copied() else {
            return Rectangle::default();
        };
        let next = laid.places.iter().map(|(b, _)| *b).find(|b| *b > index);
        let at = next.and_then(|next| laid.boxes(index, next).first().copied());
        let (x, width) = match at {
            Some(([left, _, right, _], true)) => (right, left - right),
            Some(([left, _, right, _], false)) => (left, right - left),
            None => (line.x + line.width, 0.0),
        };
        Rectangle::new(units(x), units(line.y), units(width), units(line.height))
    }

    /// Whether the point is in the text, the character there, and 1 on its far half.
    pub fn xy_to_index(&self, x: i32, y: i32) -> (bool, i32, i32) {
        let laid = self.laid();
        let (x, y) = (x as f64 / UNIT, y as f64 / UNIT);
        let Some(line) = laid
            .lines
            .iter()
            .rev()
            .find(|l| l.y <= y)
            .or(laid.lines.first())
        else {
            return (false, 0, 0);
        };
        let inside =
            y >= line.y && y < line.y + line.height && x >= line.x && x < line.x + line.width;
        let middle = line.y + line.height / 2.0;
        let unit = unsafe {
            let found = OH_Drawing_TypographyGetGlyphPositionAtCoordinateWithCluster(
                laid.text.0,
                x * FINE,
                middle * FINE,
            );
            OH_Drawing_GetPositionFromPositionAndAffinity(found)
        };
        let byte = laid.byte(unit).clamp(line.start, line.end);
        // The position is the nearest edge between characters; the character is the one under the point.
        let before = laid
            .places
            .iter()
            .rev()
            .map(|(b, _)| *b)
            .find(|b| *b < byte && *b >= line.start);
        if let Some(before) = before {
            if laid
                .boxes(before, byte)
                .iter()
                .any(|([l, _, r, _], _)| x >= *l && x < *r)
            {
                return (inside, before as i32, 1);
            }
        }
        (inside, byte as i32, 0)
    }

    /// For each character, and the end, whether a word starts or ends before it.
    pub fn word_boundaries(&self) -> Vec<bool> {
        let laid = self.laid();
        let mut edges = std::collections::HashSet::from([0]);
        let last = laid.places.last().map_or(0, |p| p.1);
        let mut unit = 0;
        while unit < last {
            let end = unsafe {
                let range = OH_Drawing_TypographyGetWordBoundary(laid.text.0, unit);
                if range.is_null() {
                    break;
                }
                edges.insert(OH_Drawing_GetStartFromRange(range));
                OH_Drawing_GetEndFromRange(range)
            };
            edges.insert(end);
            unit = end.max(unit + 1);
        }
        laid.places
            .iter()
            .map(|(_, unit)| edges.contains(unit))
            .collect()
    }

    pub fn line_readonly(&self, line: i32) -> Option<LayoutLine> {
        let laid = self.laid();
        ((line as usize) < laid.lines.len()).then_some(LayoutLine {
            laid,
            index: line as usize,
        })
    }

    pub fn iter(&self) -> LayoutIter {
        LayoutIter {
            laid: self.laid(),
            index: 0,
        }
    }
}

impl Laid {
    fn read_lines(&self, length: usize) -> Vec<Line> {
        let count = unsafe { OH_Drawing_TypographyGetLineCount(self.text.0) };
        let mut out: Vec<Line> = Vec::with_capacity(count);
        let mut y = 0.0;
        for i in 0..count as i32 {
            let mut raw = OH_Drawing_LineMetrics::default();
            unsafe { OH_Drawing_TypographyGetLineMetricsAt(self.text.0, i, &mut raw) };
            let line = Line {
                start: out.last().map_or(0, |l| l.end),
                end: if i as usize + 1 == count {
                    length
                } else {
                    self.byte(raw.endIndex)
                },
                x: raw.x / FINE,
                y,
                width: raw.width / FINE,
                height: raw.height / FINE,
                baseline: y + raw.ascender.abs() / FINE,
            };
            y += raw.height / FINE;
            out.push(line);
        }
        out
    }
}

pub struct LayoutLine {
    laid: Rc<Laid>,
    index: usize,
}

impl LayoutLine {
    fn line(&self) -> &Line {
        &self.laid.lines[self.index]
    }
    pub fn start_index(&self) -> i32 {
        self.line().start as i32
    }
    pub fn length(&self) -> i32 {
        let line = self.line();
        (line.end - line.start) as i32
    }
    /// The ink's and the line's own, from its baseline.
    pub fn extents(&self) -> (Rectangle, Rectangle) {
        let line = self.line();
        let all = Rectangle::new(
            units(line.x),
            units(line.y - line.baseline),
            units(line.width),
            units(line.height),
        );
        (all, all)
    }
    /// Left and right of each stretch between two bytes, in turn.
    pub fn x_ranges(&self, start: i32, end: i32) -> Vec<i32> {
        let line = self.line();
        let (start, end) = (
            (start as usize).max(line.start),
            (end as usize).min(line.end),
        );
        self.laid
            .boxes(start, end)
            .iter()
            .flat_map(|([l, _, r, _], _)| [units(*l), units(*r)])
            .collect()
    }
}

pub struct LayoutIter {
    laid: Rc<Laid>,
    index: usize,
}

impl LayoutIter {
    fn line(&self) -> Line {
        self.laid.lines.get(self.index).copied().unwrap_or_default()
    }
    pub fn baseline(&self) -> i32 {
        units(self.line().baseline)
    }
    pub fn line_yrange(&self) -> (i32, i32) {
        let line = self.line();
        (units(line.y), units(line.y + line.height))
    }
    pub fn line_readonly(&self) -> Option<LayoutLine> {
        (self.index < self.laid.lines.len()).then(|| LayoutLine {
            laid: self.laid.clone(),
            index: self.index,
        })
    }
    pub fn next_line(&mut self) -> bool {
        let more = self.index + 1 < self.laid.lines.len();
        self.index += more as usize;
        more
    }
}
