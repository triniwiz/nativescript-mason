use crate::{element::Element, engine::StyleView};
use gtk::prelude::*;
use mason_core::style::StyleKeys;

/// font-variant-numeric bits and the OpenType features they turn on.
const NUMERIC_FEATURES: [(u8, &str); 8] = [
    (1, "lnum"),
    (2, "onum"),
    (4, "pnum"),
    (8, "tnum"),
    (16, "frac"),
    (32, "afrc"),
    (64, "ordn"),
    (128, "zero"),
];

/// Text styles of an element; unset values come from the nearest element that sets them.
#[derive(Clone)]
pub struct TextStyle {
    pub color: u32,
    pub size: f32,
    pub weight: i32,
    pub italic: bool,
    pub family: String,
    pub decoration: u8,
    pub decoration_style: u8,
    pub decoration_color: Option<u32>,
    pub letter_spacing: f32,
    /// Extra advance after each word separator.
    pub word_spacing: f32,
    /// font-stretch as a percentage x 100, 0 when unset.
    pub stretch: i32,
    pub line_height: Option<(u8, f32)>,
    pub white_space: u8,
    pub transform: u8,
    pub align: i8,
    pub text_overflow: u8,
    pub line_clamp: i32,
    pub indent: f32,
    pub background: u32,
    pub features: String,
}

fn ancestors(el: &Element) -> Vec<Element> {
    let mut out = vec![el.clone()];
    let mut cur = el.clone();
    loop {
        #[cfg(feature = "rich-text")]
        let host = cur.text_state().as_ref().and_then(|s| s.host.upgrade());
        #[cfg(not(feature = "rich-text"))]
        let host: Option<Element> = None;
        let next = host.or_else(|| Element::mason_parent(cur.upcast_ref()));
        match next {
            Some(n) => {
                out.push(n.clone());
                cur = n;
            }
            None => return out,
        }
    }
}

pub fn resolve_style(el: &Element) -> TextStyle {
    use StyleKeys::*;
    let chain = ancestors(el);
    let styles: Vec<StyleView<'static>> = chain.iter().map(|e| e.style()).collect();
    let first = |state: StyleKeys| styles.iter().find(|s| s.u8(state) != 0);
    let own = &styles[0];
    #[cfg(feature = "rich-text")]
    let family = chain
        .iter()
        .find_map(|e| {
            e.text_state()
                .as_ref()
                .map(|s| s.font_family.clone())
                .filter(|f| !f.is_empty())
        })
        .unwrap_or_default();
    #[cfg(feature = "rich-text")]
    let features = chain
        .iter()
        .find_map(|e| {
            e.text_state()
                .as_ref()
                .map(|s| s.feature_settings.clone())
                .filter(|f| !f.is_empty())
        })
        .unwrap_or_default();
    #[cfg(not(feature = "rich-text"))]
    let (family, features) = (String::new(), String::new());
    // A percentage resolves against the nearest absolute size above it: core hands the same raw
    // percentage down the tree, so percent ancestors are skipped rather than compounded.
    let absolute = |from: usize| {
        styles[from..]
            .iter()
            .find(|s| s.u8(FONT_SIZE_STATE) != 0 && s.u8(FONT_SIZE_TYPE) != 1)
            .map_or(16.0, |s| s.f32(FONT_SIZE))
    };
    let size = match styles.iter().position(|s| s.u8(FONT_SIZE_STATE) != 0) {
        Some(i) if styles[i].u8(FONT_SIZE_TYPE) == 1 => {
            absolute(i + 1) * styles[i].f32(FONT_SIZE) / 100.0
        }
        Some(i) => styles[i].f32(FONT_SIZE),
        None => 16.0,
    };
    TextStyle {
        color: first(FONT_COLOR_STATE).map_or(0xff00_0000, |s| s.u32(FONT_COLOR)),
        size: if size > 0.0 { size } else { 16.0 },
        weight: first(FONT_WEIGHT_STATE).map_or(400, |s| s.i32(FONT_WEIGHT)),
        italic: first(FONT_STYLE_STATE).is_some_and(|s| s.i8(FONT_STYLE_TYPE) != 0),
        family,
        decoration: own.u8(DECORATION_LINE),
        decoration_style: own.u8(DECORATION_STYLE),
        decoration_color: (own.u8(DECORATION_COLOR_STATE) != 0
            && own.u32(DECORATION_COLOR) != 0xdead_beef)
            .then(|| own.u32(DECORATION_COLOR)),
        letter_spacing: first(LETTER_SPACING_STATE).map_or(0.0, |s| s.f32(LETTER_SPACING)),
        // Type 0 is px; a percentage (1) isn't modelled and normal (2) is none.
        word_spacing: first(WORD_SPACING_STATE)
            .filter(|s| s.u8(WORD_SPACING_TYPE) == 0)
            .map_or(0.0, |s| s.f32(WORD_SPACING)),
        stretch: first(FONT_STRETCH_STATE).map_or(0, |s| s.i32(FONT_STRETCH)),
        line_height: first(LINE_HEIGHT_STATE).map(|s| (s.u8(LINE_HEIGHT_TYPE), s.f32(LINE_HEIGHT))),
        white_space: first(WHITE_SPACE_STATE).map_or(0, |s| s.u8(WHITE_SPACE)),
        transform: first(TEXT_TRANSFORM_STATE).map_or(0, |s| s.u8(TEXT_TRANSFORM)),
        align: first(TEXT_ALIGN_STATE).map_or(0, |s| s.i8(TEXT_ALIGN)),
        text_overflow: own.u8(TEXT_OVERFLOW),
        line_clamp: if own.u8(LINE_CLAMP_STATE) != 0 {
            own.i32(LINE_CLAMP)
        } else {
            0
        },
        indent: if own.u8(TEXT_INDENT_STATE) != 0 {
            own.f32(TEXT_INDENT)
        } else {
            0.0
        },
        background: own.u32(BACKGROUND_COLOR),
        features: with_numeric_features(
            features,
            first(FONT_VARIANT_NUMERIC_STATE).map_or(0, |s| s.u8(FONT_VARIANT_NUMERIC)),
        ),
    }
}

/// font-feature-settings with the features font-variant-numeric asks for.
pub(crate) fn with_numeric_features(mut features: String, numeric: u8) -> String {
    for (bit, tag) in NUMERIC_FEATURES {
        if numeric & bit != 0 {
            if !features.is_empty() {
                features.push_str(", ");
            }
            features.push('"');
            features.push_str(tag);
            features.push('"');
        }
    }
    features
}

/// The Pango weight nearest a CSS font-weight.
pub(crate) fn pango_weight(weight: i32) -> pango::Weight {
    match weight {
        w if w <= 150 => pango::Weight::Thin,
        w if w <= 250 => pango::Weight::Ultralight,
        w if w <= 350 => pango::Weight::Light,
        w if w <= 450 => pango::Weight::Normal,
        w if w <= 550 => pango::Weight::Medium,
        w if w <= 650 => pango::Weight::Semibold,
        w if w <= 750 => pango::Weight::Bold,
        w if w <= 850 => pango::Weight::Ultrabold,
        _ => pango::Weight::Heavy,
    }
}
