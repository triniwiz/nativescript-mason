//! Text runs, nested texts and inline boxes as one Pango paragraph, the text node's measure.

use crate::element::{Element, Kind};
use crate::engine::{self, mason, StyleView};
use crate::paint::{rgba, BoxGeometry};
use crate::textnode::TextNode;
#[cfg(not(target_env = "ohos"))]
use crate::waves::append_layout;
use gtk::glib::translate::*;
use gtk::prelude::*;
use gtk::{glib, graphene, pango};
use mason_core::style::{Hyphens, ListStylePosition, StyleKeys};
use mason_core::{AvailableSpace, Size};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;

const OBJECT: char = '\u{FFFC}';
/// Stands for the room a nested element's margin takes: INVISIBLE PLUS has no ink and breaks lines
/// like a letter, so `margin-left` stays with the word after it.
const MARGIN: char = '\u{2064}';

/// `text` without the characters that stand for boxes and margins.
pub fn plain(text: &str) -> String {
    text.replace([OBJECT, MARGIN], "")
}

/// A nested element's margins along the line it is part of.
fn line_margins(el: &Element, avail: f32, vertical: bool) -> (f32, f32) {
    let Some(node) = el.try_node() else { return (0.0, 0.0) };
    let [top, right, bottom, left] = mason().inline_margins(node.id(), avail.max(0.0));
    if vertical { (top, bottom) } else { (left, right) }
}

/// As tall as the text around it: a line height is spread around the run's own height.
fn push_margin(b: &mut Built, host: &Element, width: f32) {
    if width == 0.0 {
        return;
    }
    let start = b.text.len() as u32;
    b.text.push(MARGIN);
    let metrics = host.pango_context().metrics(Some(&font_desc(&resolve_style(host))), None);
    let (ascent, descent) = (metrics.ascent(), metrics.descent());
    let room = pango::Rectangle::new(0, -ascent, (width * pango::SCALE as f32) as i32, ascent + descent);
    insert(&b.attrs, pango::AttrShape::new(&room, &room), start, b.text.len() as u32);
}
pub(crate) const BASELINE_QUERY: f32 = -4.0;
const FIRST_BASELINE: f32 = -5.0;
/// Between a marker and the text it is in, in em.
const MARKER_GAP: f32 = 0.25;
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
/// Upper bounds of font-stretch percentages (x 100) for each Pango width, as CSS rounds them.
const STRETCHES: [(i32, pango::Stretch); 8] = [
    (5625, pango::Stretch::UltraCondensed),
    (6875, pango::Stretch::ExtraCondensed),
    (8125, pango::Stretch::Condensed),
    (9375, pango::Stretch::SemiCondensed),
    (10624, pango::Stretch::Normal),
    (11875, pango::Stretch::SemiExpanded),
    (13750, pango::Stretch::Expanded),
    (17500, pango::Stretch::ExtraExpanded),
];

/// Vertical writing: Some(lr) for vertical-lr, Some(false) for vertical-rl.
pub(crate) fn vertical(el: &Element) -> Option<bool> {
    let node = el.try_node()?;
    match mason().resolved_writing_mode(node.id()) {
        mason_core::style::WritingMode::VerticalRl => Some(false),
        mason_core::style::WritingMode::VerticalLr => Some(true),
        _ => None,
    }
}

/// A vertical layout's lines as (top, bottom) in pango units, top to bottom.
fn line_bands(layout: &pango::Layout) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    let mut iter = layout.iter();
    loop {
        out.push(iter.line_yrange());
        if !iter.next_line() {
            return out;
        }
    }
}

/// Where layout point (lx, ly) is drawn in a vertical content box: lines run right to left
/// (rl) or left to right (lr), each line top to bottom.
fn vertical_point(
    lr: bool,
    bands: &[(i32, i32)],
    content: &graphene::Rect,
    lx: f32,
    ly: f32,
) -> (f32, f32) {
    let unit = pango::SCALE as f32;
    let x = if lr {
        let ly_units = (ly * unit) as i32;
        let (y0, y1) = bands
            .iter()
            .copied()
            .find(|(a, b)| ly_units >= *a && ly_units < *b)
            .or_else(|| bands.last().copied())
            .unwrap_or((0, 0));
        content.x() + (y0 + y1) as f32 / unit - ly
    } else {
        content.x() + content.width() - ly
    };
    (x, content.y() + lx)
}

#[derive(Clone)]
pub enum Entry {
    Run(TextNode),
    Text(Element),
    Box(gtk::Widget),
}

#[derive(Default)]
pub struct TextState {
    pub entries: Vec<Entry>,
    pub content: Option<TextNode>,
    pub font_family: String,
    pub feature_settings: String,
    pub is_button: bool,
    pub is_link: bool,
    pub is_list_item: bool,
    pub is_anonymous: bool,
    pub dims_when_pressed: bool,
    pub pressed: bool,
    /// Text it is drawn inside of, when nested.
    pub host: glib::WeakRef<Element>,
    layout: RefCell<Option<pango::Layout>>,
    layout_width: Cell<i32>,
    pub dirty: Cell<bool>,
    /// (byte index of the replacement char, widget, size)
    boxes: RefCell<Vec<BoxAt>>,
    /// Byte ranges of nested texts, outermost first, for hit testing.
    pub ranges: RefCell<Vec<(u32, u32, Element)>>,
}

pub fn init(el: &Element, button: bool) {
    let state = TextState {
        is_button: button,
        dims_when_pressed: button,
        ..Default::default()
    };
    state.dirty.set(true);
    el.text_state_mut().replace(state);
    let node = el.node();
    mason().set_measure(node.id(), Some(measure), el.as_ptr() as *mut _);
    if button {
        crate::events::attach_button(el);
        el.connect_sensitive_notify(request_rebuild);
    }
}

/// The outermost text this one draws inside of.
pub fn top_host(el: &Element) -> Element {
    let mut cur = el.clone();
    loop {
        let host = cur.text_state().as_ref().and_then(|t| t.host.upgrade());
        match host {
            Some(h) => cur = h,
            None => return cur,
        }
    }
}

/// Lays the paragraph out again and invalidates layout from the drawing text up.
pub fn request_rebuild(el: &Element) {
    let host = top_host(el);
    if let Some(state) = host.text_state().as_ref() {
        state.dirty.set(true);
    }
    host.invalidate_layout();
    host.queue_draw();
}

/// Text style keys that change appearance (paint/attributes) without affecting layout metrics.
const VISUAL_ONLY_TEXT_KEYS: u128 = mason_core::style::StateKeys::FONT_COLOR.bits()
    | mason_core::style::StateKeys::TEXT_SHADOWS.bits()
    | mason_core::style::StateKeys::DECORATION_LINE.bits()
    | mason_core::style::StateKeys::DECORATION_COLOR.bits()
    | mason_core::style::StateKeys::DECORATION_STYLE.bits()
    | mason_core::style::StateKeys::DECORATION_THICKNESS.bits()
    | mason_core::style::StateKeys::BACKGROUND_COLOR.bits();

/// Visual-only text keys baked into Pango's `AttrList` (requiring attr refresh on next paint).
const VISUAL_ATTR_TEXT_KEYS: u128 =
    VISUAL_ONLY_TEXT_KEYS & !mason_core::style::StateKeys::TEXT_SHADOWS.bits();

pub fn style_changed(el: &Element, dirty: u128) {
    if dirty == 0 {
        return;
    }
    if dirty & crate::element::LAYOUT_KEYS == 0 {
        if dirty & VISUAL_ONLY_TEXT_KEYS != 0 {
            let host = top_host(el);
            if dirty & VISUAL_ATTR_TEXT_KEYS != 0 {
                if let Some(state) = host.text_state().as_ref() {
                    state.dirty.set(true);
                }
            }
            host.queue_draw();
        }
        return;
    }
    request_rebuild(el);
}

fn clamp(index: i32, len: usize) -> usize {
    if index < 0 || index as usize > len {
        len
    } else {
        index as usize
    }
}

impl Entry {
    /// Kind and object: a text drawn as a box is another entry than the same one joined.
    fn key(&self) -> (u8, usize) {
        match self {
            Entry::Run(r) => (0, r.as_ptr() as usize),
            Entry::Text(t) => (1, t.as_ptr() as usize),
            Entry::Box(b) => (2, b.as_ptr() as usize),
        }
    }
}

fn with_state<R>(el: &Element, f: impl FnOnce(&mut TextState) -> R) -> Option<R> {
    let mut guard = el.text_state_mut();
    guard.as_mut().map(f)
}

fn insert_entry(el: &Element, entry: Entry, index: i32) {
    let key = entry.key();
    let added = entry.clone();
    let known = with_state(el, |s| {
        let before = s.entries.len();
        s.entries.retain(|e| e.key() != key);
        let known = s.entries.len() < before;
        let at = clamp(index, s.entries.len());
        s.entries.insert(at, entry);
        known
    });
    if known == Some(false) {
        attach(el, &added);
    }
    request_rebuild(el);
}

fn remove_entry(el: &Element, key: (u8, usize)) {
    let removed = with_state(el, |s| {
        let at = s.entries.iter().position(|e| e.key() == key)?;
        Some(s.entries.remove(at))
    });
    if let Some(entry) = removed.flatten() {
        release(el, &entry);
        request_rebuild(el);
    }
}

fn attach(el: &Element, entry: &Entry) {
    match entry {
        Entry::Run(run) => {
            if let Some(old) = run.owner().filter(|old| old != el) {
                remove_run(&old, run);
            }
            run.set_owner(Some(el));
        }
        Entry::Text(text) => {
            let old = text.text_state().as_ref().and_then(|s| s.host.upgrade());
            if let Some(old) = old.filter(|old| old != el) {
                remove_inline_text(&old, text);
            }
            Element::release_widget(text.upcast_ref());
            if let Some(s) = text.text_state().as_ref() {
                s.host.set(Some(el));
            }
            adopt(&top_host(el), text);
        }
        Entry::Box(widget) => {
            Element::release_widget(widget);
            let host = top_host(el);
            widget.set_parent(&host);
            host.mark_children_dirty();
        }
    }
}

fn release(el: &Element, entry: &Entry) {
    match entry {
        Entry::Run(run) => {
            if run.owner().as_ref() == Some(el) {
                run.set_owner(None);
            }
        }
        Entry::Text(text) => detach_text(text),
        Entry::Box(widget) => release_box(el, widget),
    }
}

pub fn set_run(el: &Element, run: &TextNode, index: i32) {
    insert_entry(el, Entry::Run(run.clone()), index);
}

pub fn remove_run(el: &Element, run: &TextNode) {
    remove_entry(el, Entry::Run(run.clone()).key());
}

pub fn clear_runs(el: &Element) {
    release_entries(el, &[]);
}

pub fn holds_any(el: &Element, entries: &[Entry]) -> bool {
    with_state(el, |s| {
        let keys: HashSet<_> = s.entries.iter().map(Entry::key).collect();
        entries.iter().any(|e| keys.contains(&e.key()))
    })
    .unwrap_or(false)
}

pub fn release_entries(el: &Element, keep: &[Entry]) {
    let keys: HashSet<_> = keep.iter().map(Entry::key).collect();
    let released = with_state(el, |s| {
        let (kept, released) = std::mem::take(&mut s.entries)
            .into_iter()
            .partition::<Vec<_>, _>(|e| keys.contains(&e.key()));
        s.entries = kept;
        released
    })
    .unwrap_or_default();
    if released.is_empty() {
        return;
    }
    for entry in &released {
        release(el, entry);
    }
    request_rebuild(el);
}

pub fn set_entries(el: &Element, entries: Vec<Entry>) {
    release_entries(el, &entries);
    let added = with_state(el, |s| {
        if s.entries.iter().map(Entry::key).eq(entries.iter().map(Entry::key)) {
            return None;
        }
        let known: HashSet<_> = s.entries.iter().map(Entry::key).collect();
        let added: Vec<Entry> = entries.iter().filter(|e| !known.contains(&e.key())).cloned().collect();
        s.entries = entries;
        Some(added)
    });
    let Some(added) = added.flatten() else { return };
    for entry in &added {
        attach(el, entry);
    }
    request_rebuild(el);
}

/// Boxes of a text and those nested in it are GTK children of the text that draws them.
fn detach_text(child: &Element) {
    crate::focus::nested_left(&top_host(child));
    if let Some(s) = child.text_state().as_ref() {
        s.host.set(None);
    }
    adopt(child, child);
    request_rebuild(child);
}

pub fn set_inline_text(el: &Element, child: &Element, index: i32) {
    if child != el {
        insert_entry(el, Entry::Text(child.clone()), index);
    }
}

pub fn remove_inline_text(el: &Element, child: &Element) {
    remove_entry(el, Entry::Text(child.clone()).key());
}

pub fn entries(el: &Element) -> Vec<Entry> {
    el.text_state().as_ref().map(|s| s.entries.clone()).unwrap_or_default()
}

/// Puts what `text` holds on the element that draws it now.
fn adopt(host: &Element, text: &Element) {
    crate::events::listen_on(text, host);
    for m in entries(text) {
        match m {
            Entry::Box(b) => {
                if b.parent().as_ref() != Some(host.upcast_ref()) {
                    if b.parent().is_some() {
                        b.unparent();
                    }
                    b.set_parent(host);
                    host.mark_children_dirty();
                }
            }
            Entry::Text(t) => adopt(host, &t),
            Entry::Run(_) => {}
        }
    }
}

pub fn set_inline_box(el: &Element, child: &gtk::Widget, index: i32) {
    insert_entry(el, Entry::Box(child.clone()), index);
}

pub fn has_inline_box(el: &Element, child: &gtk::Widget) -> bool {
    with_state(el, |s| s.entries.iter().any(|e| matches!(e, Entry::Box(b) if b == child)))
        .unwrap_or(false)
}

pub fn remove_inline_box(el: &Element, child: &gtk::Widget) {
    remove_entry(el, Entry::Box(child.clone()).key());
}

fn release_box(el: &Element, child: &gtk::Widget) {
    let host = top_host(el);
    if child.parent().as_ref() == Some(host.upcast_ref()) {
        child.unparent();
    }
}

pub fn set_font_family(el: &Element, family: &str) {
    with_state(el, |s| s.font_family = family.to_string());
    request_rebuild(el);
}

pub fn set_content(el: &Element, value: &str) {
    let run = with_state(el, |s| s.content.clone()).flatten();
    let run = match run {
        Some(r) => r,
        None => {
            let r = TextNode::new();
            with_state(el, |s| s.content = Some(r.clone()));
            set_run(el, &r, 0);
            r
        }
    };
    run.set_data(value);
}

pub fn content(el: &Element) -> String {
    let mut out = String::new();
    collect_plain(el, &mut out);
    out
}

fn collect_plain(el: &Element, out: &mut String) {
    if let Some(s) = el.text_state().as_ref() {
        for e in &s.entries {
            match e {
                Entry::Run(r) => {
                    if r.is_break() {
                        out.push('\n');
                    } else {
                        out.push_str(&r.data());
                    }
                }
                Entry::Text(t) => collect_plain(t, out),
                Entry::Box(_) => {}
            }
        }
    }
}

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
    /// 0 when no element sets one, 1 ltr, 2 rtl.
    pub direction: u8,
    pub text_overflow: u8,
    pub line_clamp: i32,
    pub indent: f32,
    pub hyphens: u8,
    pub background: u32,
    pub features: String,
}

fn ancestors(el: &Element) -> Vec<Element> {
    let mut out = vec![el.clone()];
    let mut cur = el.clone();
    loop {
        let next = cur
            .text_state()
            .as_ref()
            .and_then(|s| s.host.upgrade())
            .or_else(|| Element::mason_parent(cur.upcast_ref()));
        match next {
            Some(n) => {
                out.push(n.clone());
                cur = n;
            }
            None => return out,
        }
    }
}

/// The `color` of `el`'s text, which is also its `currentColor`.
pub fn text_color(el: &Element) -> u32 {
    chain_color(&ancestors(el))
}

fn chain_color(chain: &[Element]) -> u32 {
    const BLACK: u32 = 0xff00_0000;
    let mut faded = false;
    let mut color = BLACK;
    for el in chain {
        let style = el.style();
        let state = style.u8(StyleKeys::FONT_COLOR_STATE);
        // A disabled control fades its text unless its own CSS colors it.
        faded |= state != 1 && !el.is_sensitive() && el.is_control();
        if el.is_button() && (state == 0 || state != 1 && el.input_state().is_some()) {
            break;
        }
        if state != 0 {
            color = style.u32(StyleKeys::FONT_COLOR);
            break;
        }
    }
    if faded {
        color = ((color >> 24) * 2 / 5) << 24 | (color & 0x00ff_ffff);
    }
    color
}

/// text-overflow where it applies: a box that clips its lines. Loose text takes its block's.
fn text_overflow(el: &Element, own: &StyleView) -> u8 {
    use StyleKeys::*;
    let of = |s: &StyleView| if s.u8(OVERFLOW_X) != 0 { s.u8(TEXT_OVERFLOW) } else { 0 };
    if !el.is_anonymous() {
        return of(own);
    }
    Element::mason_parent(el.upcast_ref())
        .map(|p| p.style())
        .filter(|s| !matches!(s.i8(DISPLAY), 1 | 2))
        .map_or(0, |s| of(&s))
}

pub fn resolve_style(el: &Element) -> TextStyle {
    use StyleKeys::*;
    let chain = ancestors(el);
    let styles: Vec<StyleView<'static>> = chain.iter().map(|e| e.style()).collect();
    let first = |state: StyleKeys| styles.iter().find(|s| s.u8(state) != 0);
    let own = &styles[0];
    let family = chain
        .iter()
        .find_map(|e| {
            e.text_state()
                .as_ref()
                .map(|s| s.font_family.clone())
                .filter(|f| !f.is_empty())
        })
        .unwrap_or_default();
    let features = chain
        .iter()
        .find_map(|e| {
            e.text_state()
                .as_ref()
                .map(|s| s.feature_settings.clone())
                .filter(|f| !f.is_empty())
        })
        .unwrap_or_default();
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
        color: chain_color(&chain),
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
        word_spacing: first(WORD_SPACING_STATE).filter(|s| s.u8(WORD_SPACING_TYPE) == 0).map_or(0.0, |s| s.f32(WORD_SPACING)),
        stretch: first(FONT_STRETCH_STATE).map_or(0, |s| s.i32(FONT_STRETCH)),
        line_height: first(LINE_HEIGHT_STATE).map(|s| (s.u8(LINE_HEIGHT_TYPE), s.f32(LINE_HEIGHT))),
        white_space: first(WHITE_SPACE_STATE).map_or(0, |s| s.u8(WHITE_SPACE)),
        transform: first(TEXT_TRANSFORM_STATE).map_or(0, |s| s.u8(TEXT_TRANSFORM)),
        align: first(TEXT_ALIGN_STATE).map_or(0, |s| s.i8(TEXT_ALIGN)),
        direction: first(DIRECTION).map_or(0, |s| s.u8(DIRECTION)),
        text_overflow: text_overflow(el, own),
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
        hyphens: first(HYPHENS_STATE).map_or(Hyphens::Manual as u8, |s| s.u8(HYPHENS)),
        background: own.u32(BACKGROUND_COLOR),
        features: with_numeric_features(features, first(FONT_VARIANT_NUMERIC_STATE).map_or(0, |s| s.u8(FONT_VARIANT_NUMERIC))),
    }
}

/// font-feature-settings with the features font-variant-numeric asks for.
fn with_numeric_features(mut features: String, numeric: u8) -> String {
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

fn stretch_of(value: i32) -> pango::Stretch {
    if value <= 0 {
        return pango::Stretch::Normal;
    }
    STRETCHES.iter().find(|(max, _)| value <= *max).map_or(pango::Stretch::UltraExpanded, |(_, s)| *s)
}

fn is_word_separator(ch: char) -> bool {
    matches!(ch, ' ' | '\u{a0}' | '\u{1361}' | '\u{3000}')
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

pub(crate) fn font_desc(style: &TextStyle) -> pango::FontDescription {
    let mut desc = pango::FontDescription::new();
    desc.set_family(&crate::fonts::resolve(
        &style.family,
        style.weight,
        style.italic,
    ));
    desc.set_absolute_size(style.size as f64 * pango::SCALE as f64);
    desc.set_weight(pango_weight(style.weight));
    desc.set_style(if style.italic {
        pango::Style::Italic
    } else {
        pango::Style::Normal
    });
    desc.set_stretch(stretch_of(style.stretch));
    desc
}

/// Pango draws solid and double underlines; a wavy one is marked with Pango's error underline and
/// drawn by `append_layout`. Dotted and dashed draw solid there.
fn underline_of(style: u8) -> pango::Underline {
    match style {
        1 => pango::Underline::Double,
        #[cfg(target_env = "ohos")]
        2 => pango::Underline::Dotted,
        #[cfg(target_env = "ohos")]
        3 => pango::Underline::Dashed,
        4 => pango::Underline::Error,
        _ => pango::Underline::Single,
    }
}

fn rgb16(argb: u32) -> (u16, u16, u16, u16) {
    let c = |shift: u32| (((argb >> shift) & 0xff) as u16) * 257;
    (c(16), c(8), c(0), c(24))
}

fn insert(list: &pango::AttrList, attr: impl Into<pango::Attribute>, start: u32, end: u32) {
    let mut a: pango::Attribute = attr.into();
    a.set_start_index(start);
    a.set_end_index(end);
    list.insert(a);
}

/// Attributes of a nested element over its byte range of `text` (the host's are the layout defaults).
fn span_attrs(list: &pango::AttrList, text: &str, style: &TextStyle, start: u32, end: u32, nested: bool) {
    if start >= end {
        return;
    }
    insert(
        list,
        pango::AttrFontDesc::new(&font_desc(style)),
        start,
        end,
    );
    let (r, g, b, a) = rgb16(style.color);
    insert(list, pango::AttrColor::new_foreground(r, g, b), start, end);
    if a < 0xffff {
        insert(
            list,
            pango::AttrInt::new_foreground_alpha(a.max(1)),
            start,
            end,
        );
    }
    if style.decoration & 1 != 0 {
        insert(
            list,
            pango::AttrInt::new_underline(underline_of(style.decoration_style)),
            start,
            end,
        );
    }
    if style.decoration & 2 != 0 {
        insert(
            list,
            pango::AttrInt::new_overline(pango::Overline::Single),
            start,
            end,
        );
    }
    if style.decoration & 4 != 0 {
        insert(list, pango::AttrInt::new_strikethrough(true), start, end);
    }
    if let Some(c) = style.decoration_color {
        let (r, g, b, _) = rgb16(c);
        insert(
            list,
            pango::AttrColor::new_underline_color(r, g, b),
            start,
            end,
        );
        insert(
            list,
            pango::AttrColor::new_strikethrough_color(r, g, b),
            start,
            end,
        );
        insert(
            list,
            pango::AttrColor::new_overline_color(r, g, b),
            start,
            end,
        );
    }
    if style.letter_spacing != 0.0 {
        insert(
            list,
            pango::AttrInt::new_letter_spacing((style.letter_spacing * pango::SCALE as f32) as i32),
            start,
            end,
        );
    }
    // Pango has no word spacing: separators get it as extra letter spacing.
    if style.word_spacing != 0.0 {
        let spacing = ((style.letter_spacing + style.word_spacing) * pango::SCALE as f32) as i32;
        let range = text.get(start as usize..end as usize).unwrap_or_default();
        for (i, ch) in range.char_indices().filter(|(_, ch)| is_word_separator(*ch)) {
            let at = start + i as u32;
            insert(list, pango::AttrInt::new_letter_spacing(spacing), at, at + ch.len_utf8() as u32);
        }
    }
    match style.transform {
        1 => insert(
            list,
            pango::AttrInt::new_text_transform(pango::TextTransform::Capitalize),
            start,
            end,
        ),
        2 => insert(
            list,
            pango::AttrInt::new_text_transform(pango::TextTransform::Uppercase),
            start,
            end,
        ),
        3 => insert(
            list,
            pango::AttrInt::new_text_transform(pango::TextTransform::Lowercase),
            start,
            end,
        ),
        _ => {}
    }
    if !style.features.is_empty() {
        insert(
            list,
            pango::AttrFontFeatures::new(&style.features),
            start,
            end,
        );
    }
    if nested && style.background >> 24 != 0 {
        let (r, g, b, a) = rgb16(style.background);
        insert(list, pango::AttrColor::new_background(r, g, b), start, end);
        if a < 0xffff {
            insert(
                list,
                pango::AttrInt::new_background_alpha(a.max(1)),
                start,
                end,
            );
        }
    }
    if let Some((kind, value)) = style.line_height {
        let px = if kind == 0 { value * style.size } else { value };
        if px > 0.0 {
            insert(
                list,
                pango::AttrInt::new_line_height_absolute((px * pango::SCALE as f32) as i32),
                start,
                end,
            );
        }
    }
}

/// Collapses white space as `white-space` asks; `prev_space` carries across runs.
fn push_text(out: &mut String, text: &str, white_space: u8, prev_space: &mut bool) {
    match white_space {
        // pre, pre-wrap, break-spaces
        1 | 2 | 5 => {
            out.push_str(text);
            *prev_space = false;
        }
        _ => {
            let keep_newlines = white_space == 3;
            for ch in text.chars() {
                if ch == '\n' && keep_newlines {
                    while out.ends_with(' ') {
                        out.pop();
                    }
                    out.push('\n');
                    *prev_space = true;
                } else if ch.is_whitespace() {
                    if !*prev_space {
                        out.push(' ');
                        *prev_space = true;
                    }
                } else {
                    out.push(ch);
                    *prev_space = false;
                }
            }
        }
    }
}

/// A box in the text: its byte, its margin box, and how far its baseline is above the bottom.
#[derive(Clone)]
pub struct BoxAt {
    index: i32,
    widget: gtk::Widget,
    size: (f32, f32),
    descent: f32,
}

struct Built {
    text: String,
    attrs: pango::AttrList,
    boxes: Vec<BoxAt>,
    ranges: Vec<(u32, u32, Element)>,
    spans: Vec<(u32, u32, TextStyle)>,
}

fn box_size(widget: &gtk::Widget, avail: f32) -> ((f32, f32), f32) {
    let node = Element::child_node(widget);
    let width = if avail > 0.0 {
        AvailableSpace::Definite(avail)
    } else if avail == 0.0 {
        AvailableSpace::MinContent
    } else {
        AvailableSpace::MaxContent
    };
    if let Some(el) = widget.downcast_ref::<Element>() {
        el.compute(width, AvailableSpace::MaxContent);
    } else {
        mason().compute_size(
            node.id(),
            Size {
                width,
                height: AvailableSpace::MaxContent,
            },
        );
    }
    let l = engine::layout(node.id());
    let m = &l.margin;
    (
        (
            l.size.width + m.left + m.right,
            l.size.height + m.top + m.bottom,
        ),
        mason().inline_baseline(node.id()) + m.bottom,
    )
}

fn build(host: &Element, avail: f32) -> Built {
    let host_style = resolve_style(host);
    let mut b = Built {
        text: String::new(),
        attrs: pango::AttrList::new(),
        boxes: Vec::new(),
        ranges: Vec::new(),
        spans: Vec::new(),
    };
    let mut prev_space = true;
    fn walk(
        el: &Element,
        style: &TextStyle,
        host_ws: u8,
        b: &mut Built,
        prev_space: &mut bool,
        avail: f32,
        sideways: bool,
        nested: bool,
    ) {
        let start = b.text.len() as u32;
        let entries: Vec<Entry> = el
            .text_state()
            .as_ref()
            .map(|s| {
                s.entries
                    .iter()
                    .map(|e| match e {
                        Entry::Run(r) => Entry::Run(r.clone()),
                        Entry::Text(t) => Entry::Text(t.clone()),
                        Entry::Box(w) => Entry::Box(w.clone()),
                    })
                    .collect()
            })
            .unwrap_or_default();
        for e in entries {
            match e {
                Entry::Run(r) => {
                    if r.is_break() {
                        while b.text.ends_with(' ') && host_ws != 1 && host_ws != 2 {
                            b.text.pop();
                        }
                        b.text.push('\n');
                        *prev_space = true;
                    } else {
                        let mut data = r.data();
                        if style.hyphens == Hyphens::None as u8 {
                            data = data.replace('\u{ad}', "").into();
                        }
                        push_text(&mut b.text, &data, style.white_space, prev_space);
                    }
                }
                Entry::Text(t) => {
                    let child_style = resolve_style(&t);
                    let margins = line_margins(&t, avail, sideways);
                    push_margin(b, el, margins.0);
                    walk(&t, &child_style, host_ws, b, prev_space, avail, sideways, true);
                    push_margin(b, el, margins.1);
                }
                Entry::Box(w) => {
                    if !w.is_visible() || crate::content::is_out_of_flow(&w) {
                        continue;
                    }
                    let index = b.text.len() as i32;
                    b.text.push(OBJECT);
                    *prev_space = false;
                    let ((bw, bh), descent) = box_size(&w, avail);
                    let logical = pango::Rectangle::new(
                        0,
                        -((bh - descent) * pango::SCALE as f32) as i32,
                        (bw * pango::SCALE as f32) as i32,
                        (bh * pango::SCALE as f32) as i32,
                    );
                    insert(
                        &b.attrs,
                        pango::AttrShape::new(&logical, &logical),
                        index as u32,
                        index as u32 + OBJECT.len_utf8() as u32,
                    );
                    b.boxes.push(BoxAt {
                        index,
                        widget: w,
                        size: (bw, bh),
                        descent,
                    });
                }
            }
        }
        let end = b.text.len() as u32;
        if nested {
            b.spans.push((start, end, style.clone()));
            b.ranges.push((start, end, el.clone()));
        }
    }
    walk(
        host,
        &host_style,
        host_style.white_space,
        &mut b,
        &mut prev_space,
        avail,
        vertical(host).is_some(),
        false,
    );
    // The attribute inserted last wins, so inner spans follow the ones around them.
    for (start, end, style) in b.spans.iter().rev() {
        span_attrs(&b.attrs, &b.text, style, *start, *end, true);
    }
    // trailing collapsible space
    if !matches!(host_style.white_space, 1 | 2 | 5) {
        while b.text.ends_with(' ') {
            b.text.pop();
        }
    }
    b.ranges.reverse();
    b
}

/// An empty layout whose lines run in `direction` (see [`TextStyle::direction`]).
fn plain_layout(el: &Element, direction: u8) -> pango::Layout {
    if direction == 0 {
        return el.create_pango_layout(None);
    }
    let context = el.create_pango_context();
    context.set_base_dir(if direction == 2 { pango::Direction::Rtl } else { pango::Direction::Ltr });
    let layout = pango::Layout::new(&context);
    layout.set_auto_dir(false);
    layout
}

#[cfg(target_env = "ohos")]
fn append_layout(s: &gtk::Snapshot, layout: &pango::Layout, color: &gtk::gdk::RGBA) {
    s.append_layout(layout, color);
}

#[cfg(target_env = "ohos")]
fn word_boundaries(layout: &pango::Layout) -> Vec<bool> {
    layout.word_boundaries()
}

/// Draws `text` in the element's own font across the box `rect`.
#[cfg(not(target_env = "ohos"))]
pub fn snapshot_hint(el: &Element, s: &gtk::Snapshot, rect: &graphene::Rect, text: &str, argb: Option<u32>) {
    let style = resolve_style(el);
    let layout = plain_layout(el, style.direction);
    configure(&layout, &style, (rect.width() * pango::SCALE as f32) as i32);
    layout.set_text(text);
    // GTK shows an entry's placeholder at this opacity.
    let argb = argb.unwrap_or((style.color & 0x00ff_ffff) | ((style.color >> 24) * 55 / 100) << 24);
    s.push_clip(rect);
    s.save();
    s.translate(&rect.top_left());
    s.append_layout(&layout, &rgba(argb));
    s.restore();
    s.pop();
}

fn configure(layout: &pango::Layout, style: &TextStyle, width: i32) {
    layout.set_font_description(Some(&font_desc(style)));
    let wraps = !matches!(style.white_space, 1 | 4);
    let ellipsis = style.text_overflow == 1;
    layout.set_width(if (wraps || ellipsis) && width >= 0 { width } else { -1 });
    // overflow-wrap: normal breaks only between words
    layout.set_wrap(pango::WrapMode::Word);
    layout.set_alignment(match style.align {
        1 => pango::Alignment::Left,
        2 => pango::Alignment::Right,
        3 => pango::Alignment::Center,
        6 if style.direction != 2 => pango::Alignment::Right,
        6 => pango::Alignment::Left,
        _ if style.direction == 2 => pango::Alignment::Right,
        _ => pango::Alignment::Left,
    });
    layout.set_justify(style.align == 4);
    layout.set_indent((style.indent * pango::SCALE as f32) as i32);
    if style.line_clamp > 0 {
        layout.set_ellipsize(pango::EllipsizeMode::End);
        layout.set_height(-style.line_clamp);
    } else if ellipsis && !wraps {
        layout.set_ellipsize(pango::EllipsizeMode::End);
        layout.set_height(-1);
    } else {
        layout.set_ellipsize(pango::EllipsizeMode::None);
        layout.set_height(-1);
    }
}

/// The marker drawn before the text of a summary, or of a list item that has it inside.
fn inside_text(el: &Element) -> Option<String> {
    if let Some(triangle) = crate::details::marker(el) {
        return Some(triangle.into());
    }
    let item = if is_list_item(el) {
        el.clone()
    } else {
        Element::mason_parent(el.upcast_ref()).filter(|p| p.kind() == Kind::Li && crate::details::first_text(p).as_ref() == Some(el))?
    };
    list_marker(&item).filter(|_| is_marker_inside(&item))
}

/// That marker, and the room it takes.
fn inside_marker(el: &Element, style: &TextStyle) -> Option<(pango::Layout, f32)> {
    let layout = plain_layout(el, style.direction);
    layout.set_text(&inside_text(el)?);
    layout.set_font_description(Some(&font_desc(style)));
    let room = layout.pixel_size().0 as f32 + style.size * MARKER_GAP;
    Some((layout, room))
}

fn host_style(el: &Element) -> TextStyle {
    let mut style = resolve_style(el);
    style.indent += inside_marker(el, &style).map_or(0.0, |(_, room)| room);
    style
}

fn draw_inside_marker(el: &Element, s: &gtk::Snapshot, layout: &pango::Layout, style: &TextStyle) {
    let Some((marker, room)) = inside_marker(el, style) else { return };
    let unit = pango::SCALE as f32;
    let start = layout.index_to_pos(0).x() as f32 / unit;
    let x = if style.direction == 2 { start + style.size * MARKER_GAP } else { start - room };
    s.save();
    s.translate(&graphene::Point::new(x, (layout.baseline() - marker.baseline()) as f32 / unit));
    append_layout(s, &marker, &rgba(style.color));
    s.restore();
}

/// The paragraph laid out for `width` pango units (-1 unwrapped).
fn layout_for(el: &Element, width: i32, avail: f32) -> pango::Layout {
    let cached = el
        .text_state()
        .as_ref()
        // boxes are sized for the width they were built at
        .filter(|s| !s.dirty.get() && (s.layout_width.get() == width || s.boxes.borrow().is_empty()))
        .map(|s| (s.layout.borrow().clone(), s.layout_width.get()));
    if let Some((Some(layout), cached_width)) = cached {
        if cached_width != width {
            configure(&layout, &host_style(el), width);
            if let Some(s) = el.text_state().as_ref() {
                s.layout_width.set(width);
            }
        }
        return layout;
    }
    let built = build(el, avail);
    let style = host_style(el);
    let layout = match vertical(el) {
        Some(_) => {
            // East gravity: CJK stays upright, other scripts turn sideways
            let context = el.create_pango_context();
            context.set_base_gravity(pango::Gravity::East);
            let orientation = el
                .try_node()
                .map_or(0, |n| mason().resolved_text_orientation(n.id()));
            context.set_gravity_hint(if orientation == 2 {
                pango::GravityHint::Strong
            } else {
                pango::GravityHint::Natural
            });
            pango::Layout::new(&context)
        }
        None => plain_layout(el, style.direction),
    };
    let list = pango::AttrList::new();
    // host-level line height (font size etc. come from the description)
    if let Some((kind, value)) = style.line_height {
        let px = if kind == 0 { value * style.size } else { value };
        if px > 0.0 {
            insert(
                &list,
                pango::AttrInt::new_line_height_absolute((px * pango::SCALE as f32) as i32),
                0,
                u32::MAX,
            );
        }
    }
    if style.letter_spacing != 0.0 {
        insert(
            &list,
            pango::AttrInt::new_letter_spacing((style.letter_spacing * pango::SCALE as f32) as i32),
            0,
            u32::MAX,
        );
    }
    span_attrs(
        &list,
        &built.text,
        &TextStyle {
            background: 0,
            ..style.clone()
        },
        0,
        built.text.len() as u32,
        false,
    );
    // nested spans and shapes go last so they win
    for attr in built.attrs.attributes() {
        list.insert(attr);
    }
    layout.set_text(&built.text);
    layout.set_attributes(Some(&list));
    configure(&layout, &style, width);
    if let Some(state) = el.text_state().as_ref() {
        state.layout.replace(Some(layout.clone()));
        state.layout_width.set(width);
        state.dirty.set(false);
        state.boxes.replace(built.boxes);
        state.ranges.replace(built.ranges);
    }
    crate::aria::text_changed(el);
    crate::hover::laid_out(el);
    layout
}

/// Lines that wrap beside floats: one layout per line at the narrowed width, drawn clipped
/// to that line (Pango has one width per layout).
#[derive(Clone)]
pub struct Band {
    layout: pango::Layout,
    /// Byte offset of the band's first character in the paragraph.
    start: usize,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    /// Lines drawn from the layout; 0 draws all (the full-width rest).
    lines: i32,
}

/// The floats beside this text as (left, top, right, bottom, side) in its content box.
fn exclusions(el: &Element) -> Vec<(f32, f32, f32, f32, u8)> {
    let Some(node) = el.try_node() else {
        return Vec::new();
    };
    mason()
        .get_floats_beside(node.id())
        .chunks_exact(5)
        .map(|r| (r[0], r[1], r[0] + r[2], r[1] + r[3], r[4] as u8))
        .collect()
}

/// The span [start, end) left free at [top, bottom) by the floats.
fn clear_span(
    floats: &[(f32, f32, f32, f32, u8)],
    width: f32,
    top: f32,
    bottom: f32,
) -> (f32, f32) {
    let (mut start, mut end) = (0.0f32, width);
    for &(l, t, r, b, side) in floats {
        if b <= top || t >= bottom {
            continue;
        }
        if side == 1 {
            start = start.max(r);
        } else {
            end = end.min(l);
        }
    }
    (start, end)
}

fn band_layout(full: &pango::Layout, start: usize, width: f32) -> pango::Layout {
    let layout = full.copy();
    let text = full.text();
    layout.set_text(&text[start..]);
    if let Some(attrs) = full.attributes() {
        let Some(attrs) = attrs.copy() else {
            return layout;
        };
        attrs.update(0, start as i32, 0);
        layout.set_attributes(Some(&attrs));
    }
    layout.set_width((width * pango::SCALE as f32) as i32);
    // only a paragraph's first line is indented
    if start > 0 {
        layout.set_indent(0);
    }
    layout
}

/// Wraps the paragraph around the containing block's floats; None when none touch it.
fn flow(el: &Element, full: &pango::Layout, width: f32) -> Option<(Vec<Band>, f32)> {
    if width <= 0.0 || full.text().is_empty() {
        return None;
    }
    let floats = exclusions(el);
    if floats.is_empty() {
        return None;
    }
    let bottom = floats.iter().fold(0.0f32, |m, f| m.max(f.3));
    let unit = pango::SCALE as f32;
    let line_height = full
        .line_readonly(0)
        .map_or(16.0, |l| l.extents().1.height() as f32 / unit);
    let total = full.text().len();
    let (mut start, mut y, mut bands) = (0usize, 0.0f32, Vec::new());
    while start < total && bands.len() < 10_000 {
        if y >= bottom {
            let layout = band_layout(full, start, width);
            let height = layout.extents().1.height() as f32 / unit;
            bands.push(Band {
                layout,
                start,
                x: 0.0,
                y,
                width,
                height,
                lines: 0,
            });
            y += height;
            break;
        }
        let (s, e) = clear_span(&floats, width, y, y + line_height);
        if e - s < 1.0 {
            // no room beside the floats here: move below the nearest one
            y = floats
                .iter()
                .filter(|f| f.1 <= y + line_height && f.3 > y)
                .fold(bottom, |m, f| m.min(f.3))
                .max(y + 1.0);
            continue;
        }
        let layout = band_layout(full, start, e - s);
        let Some(line) = layout.line_readonly(0) else {
            break;
        };
        let height = line.extents().1.height() as f32 / unit;
        let len = line_advance(&full.text(), start, line.length() as usize);
        bands.push(Band {
            layout,
            start,
            x: s,
            y,
            width: e - s,
            height,
            lines: 1,
        });
        start += len;
        y += height;
    }
    Some((bands, y))
}

/// Bytes a band's first line consumes; an empty line (at a paragraph separator, maybe
/// multi-byte like U+2029) still moves on a whole char.
fn line_advance(text: &str, start: usize, line_len: usize) -> usize {
    match line_len {
        0 => text[start..].chars().next().map_or(1, char::len_utf8),
        n => n,
    }
}

/// The widest unbreakable run: the paragraph wrapped at every opportunity.
fn min_content_width(layout: &pango::Layout) -> f32 {
    let narrow = layout.copy();
    narrow.set_width(1);
    narrow.set_ellipsize(pango::EllipsizeMode::None);
    let (_, logical) = narrow.extents();
    logical.width() as f32 / pango::SCALE as f32
}

fn last_baseline(layout: &pango::Layout) -> f32 {
    let mut iter = layout.iter();
    let mut baseline = iter.baseline();
    while iter.next_line() {
        baseline = iter.baseline();
    }
    baseline as f32 / pango::SCALE as f32
}

extern "C" fn measure(data: *const std::ffi::c_void, kw: f32, kh: f32, aw: f32, ah: f32) -> i64 {
    let widget: gtk::Widget = unsafe { from_glib_none(data as *mut gtk::ffi::GtkWidget) };
    let Ok(el) = widget.downcast::<Element>() else {
        return engine::pack(0.0, 0.0);
    };
    // a vertical container measures its text in its own transposed frame: width is the inline axis
    if aw == BASELINE_QUERY {
        let width = if kw.is_nan() {
            -1
        } else {
            (kw * pango::SCALE as f32) as i32
        };
        let layout = layout_for(&el, width, kw);
        let baseline = if ah == FIRST_BASELINE {
            layout.baseline() as f32 / pango::SCALE as f32
        } else {
            last_baseline(&layout)
        };
        return engine::pack(baseline, BASELINE_QUERY);
    }
    let (w, h) = measure_inline(&el, kw, aw, kh);
    engine::pack(w, h)
}

/// Inline and block size for a known / available inline size and a known block size.
fn measure_inline(el: &Element, kw: f32, aw: f32, kh: f32) -> (f32, f32) {
    let el = el.clone();
    let (width, avail) = if !kw.is_nan() {
        ((kw * pango::SCALE as f32).ceil() as i32, kw)
    } else if aw == -1.0 {
        (1, 0.0)
    } else if aw >= 0.0 {
        ((aw * pango::SCALE as f32).ceil() as i32, aw)
    } else {
        (-1, -1.0)
    };
    let layout = layout_for(&el, width, avail);
    // empty (or fully collapsed) text takes no line, as in a browser
    if layout.text().is_empty() {
        return (
            if kw.is_nan() { 0.0 } else { kw },
            if kh.is_nan() { 0.0 } else { kh },
        );
    }
    let (_, logical) = layout.extents();
    let unit = pango::SCALE as f32;
    // whole pixels up: a width rounded down at layout would wrap the line when drawn
    let mut w = (logical.width() as f32 / unit).ceil();
    if width < 0 {
        // an unwrapped line still starts at text-indent
        w += (layout.indent() as f32 / unit).max(0.0);
    }
    if aw >= 0.0 && kw.is_nan() && w > aw {
        // A line wider than the space holds a word that can't break: the text overflows rather
        // than measuring narrower than its min-content (CSS, and Taffy's measure contract).
        // Unwrapped text (nowrap, pre) is one unbreakable run.
        let min = if layout.width() < 0 {
            w
        } else {
            min_content_width(&layout)
        };
        w = aw.max(min).min(w);
    }
    let mut h = logical.height() as f32 / unit;
    if width > 0 && vertical(&el).is_none() {
        if let Some((_, flowed)) = flow(&el, &layout, width as f32 / unit) {
            h = flowed;
        }
    }
    (
        if kw.is_nan() { w } else { kw },
        if kh.is_nan() { h } else { kh },
    )
}

/// Where the paragraph sits on each axis of its content box (0 start, 0.5 center, 1 end).
///
/// A browser wraps a flex or grid container's text in an anonymous item, which the container
/// aligns like any other item, and centers a button's content. The text node is that container
/// here, so it places the paragraph itself when its box is larger than the text.
fn container_alignment(el: &Element) -> (f32, f32) {
    let nested = el
        .text_state()
        .as_ref()
        .is_some_and(|s| s.host.upgrade().is_some());
    if nested || vertical(el).is_some() {
        return (0.0, 0.0);
    }
    let style = el.style();
    // justify-content / align-content: 0 start, 1 end, 2 center, 5 space-around, 6 space-evenly,
    // 8 flex-end. normal, stretch, space-between and flex-start pack at flex-start, which a
    // reverse direction moves to the other end.
    let content = |key: StyleKeys, reversed: bool| match style.i8(key) {
        0 => 0.0,
        1 => 1.0,
        2 | 5 | 6 => 0.5,
        8 if !reversed => 1.0,
        8 => 0.0,
        _ if reversed => 1.0,
        _ => 0.0,
    };
    // align-items / justify-items: 1 end, 2 center, 6 flex-end
    let items = |key: StyleKeys| match style.i8(key) {
        2 => Some(0.5),
        1 | 6 => Some(1.0),
        _ => None,
    };
    let cross = |key: StyleKeys| items(key).unwrap_or(0.0);
    let is_button = el.text_state().as_ref().is_some_and(|s| s.is_button);
    use StyleKeys::*;
    match style.i8(DISPLAY) {
        // flex: row, column, row-reverse, column-reverse
        1 => match style.i8(FLEX_DIRECTION) {
            1 => (cross(ALIGN_ITEMS), content(JUSTIFY_CONTENT, false)),
            2 => (content(JUSTIFY_CONTENT, true), cross(ALIGN_ITEMS)),
            3 => (cross(ALIGN_ITEMS), content(JUSTIFY_CONTENT, true)),
            _ => (content(JUSTIFY_CONTENT, false), cross(ALIGN_ITEMS)),
        },
        // grid: the item in its cell, else the (single) track in the container
        2 => (
            items(JUSTIFY_ITEMS).unwrap_or_else(|| content(JUSTIFY_CONTENT, false)),
            items(ALIGN_ITEMS).unwrap_or_else(|| content(ALIGN_CONTENT, false)),
        ),
        _ if is_button => (0.0, 0.5),
        _ => (0.0, 0.0),
    }
}

/// The paragraph's offset in a `width` x `height` content box, from `container_alignment`.
/// `flowed` is the height of lines wrapped around floats, which keep their own x.
fn paragraph_offset(
    el: &Element,
    layout: &pango::Layout,
    flowed: Option<f32>,
    width: f32,
    height: f32,
) -> (f32, f32) {
    let (fx, fy) = container_alignment(el);
    // Pango aligns only lines it wraps.
    let unwrapped = layout.width() < 0 && flowed.is_none() && vertical(el).is_none();
    if (fx == 0.0 && fy == 0.0 && !unwrapped) || layout.text().is_empty() {
        return (0.0, 0.0);
    }
    let unit = pango::SCALE as f32;
    let (_, logical) = layout.extents();
    let free = width - logical.width() as f32 / unit;
    let dx = if flowed.is_none() && fx > 0.0 && free > 0.0 {
        fx * free - logical.x() as f32 / unit
    } else if unwrapped && fx == 0.0 {
        // A line too long for its box runs out of its end side.
        let rtl = el.node_id().is_some_and(|id| mason().is_rtl(id));
        match layout.alignment() {
            _ if free < 0.0 => if rtl { free } else { 0.0 },
            pango::Alignment::Right => free,
            pango::Alignment::Center => free / 2.0,
            _ => 0.0,
        }
    } else {
        0.0
    };
    // A centered paragraph taller than its box overflows both edges, as a flex item does
    // (`center`, not `safe center`).
    let text_height = flowed.unwrap_or(logical.height() as f32 / unit);
    let dy = fy * (height - text_height);
    (dx, dy)
}

pub fn allocate(el: &Element, _width: f32, _height: f32) {
    let content = el.content_box();
    let vertical = vertical(el);
    let inline = if vertical.is_some() {
        content.height()
    } else {
        content.width()
    };
    let width = (inline * pango::SCALE as f32).ceil() as i32;
    let layout = layout_for(el, width, inline);
    let flowed = if vertical.is_some() {
        None
    } else {
        flow(el, &layout, inline)
    };
    let (dx, dy) = paragraph_offset(
        el,
        &layout,
        flowed.as_ref().map(|(_, h)| *h),
        content.width(),
        content.height(),
    );
    let bands = flowed.map(|(b, _)| b);
    let lines = vertical.map(|_| line_bands(&layout)).unwrap_or_default();
    let boxes = el
        .text_state()
        .as_ref()
        .map(|s| s.boxes.borrow().clone())
        .unwrap_or_default();
    for BoxAt {
        index,
        widget,
        size: (bw, bh),
        descent,
    } in boxes
    {
        if widget.parent().as_ref() != Some(el.upcast_ref()) {
            continue;
        }
        let (pos, ox, oy) = index_pos(&layout, bands.as_deref(), index);
        let unit = pango::SCALE as f32;
        // A box in right-to-left text runs from its position to the left.
        let left = pos.x() + pos.width().min(0);
        let (x, y) = match vertical {
            // the box's inline extent runs down the line; its right edge is the line's start
            Some(lr) => {
                let (px, py) = vertical_point(
                    lr,
                    &lines,
                    &content,
                    pos.x() as f32 / unit,
                    pos.y() as f32 / unit,
                );
                (px - bw, py)
            }
            None => (
                content.x() + dx + ox + left as f32 / unit,
                content.y()
                    + dy
                    + oy
                    + baseline_at(&layout, bands.as_deref(), index)
                    - (bh - descent),
            ),
        };
        let node = Element::child_node(&widget);
        let l = engine::layout(node.id());
        crate::element::allocate_widget(
            &widget,
            x + l.margin.left,
            y + l.margin.top,
            l.size.width.min(bw),
            l.size.height.min(bh),
            None,
        );
    }
}

pub fn snapshot(el: &Element, s: &gtk::Snapshot, g: &BoxGeometry) {
    let content = g.content_box();
    let rect = content.bounds();
    let vertical = vertical(el);
    let inline = if vertical.is_some() {
        rect.height()
    } else {
        rect.width()
    };
    let width = (inline * pango::SCALE as f32).ceil() as i32;
    let layout = layout_for(el, width, inline);
    let flowed = if vertical.is_some() {
        None
    } else {
        flow(el, &layout, inline)
    };
    let (dx, dy) = paragraph_offset(
        el,
        &layout,
        flowed.as_ref().map(|(_, h)| *h),
        rect.width(),
        rect.height(),
    );
    let bands = flowed.map(|(b, _)| b);
    let style = resolve_style(el);
    let pressed = el
        .text_state()
        .as_ref()
        .is_some_and(|t| t.pressed && t.dims_when_pressed);
    crate::selection::snapshot(el, s);
    s.save();
    match vertical {
        Some(_) => {
            // layout x runs down, layout y (line progression) leftwards
            s.translate(&graphene::Point::new(rect.x() + rect.width(), rect.y()));
            s.rotate(90.0);
        }
        None => s.translate(&graphene::Point::new(rect.x() + dx, rect.y() + dy)),
    }
    let lr = vertical
        .unwrap_or(false)
        .then(|| (line_bands(&layout), rect.width()));
    if pressed {
        s.push_opacity(0.6);
    }
    let shadows = text_shadows(el);
    for shadow in shadows.iter().rev() {
        s.save();
        s.translate(&graphene::Point::new(shadow.dx, shadow.dy));
        if shadow.blur > 0.0 {
            s.push_blur(shadow.blur as f64);
        }
        let (layout, bands) = shadow_layouts(&layout, bands.as_deref());
        draw_paragraph(
            s,
            &layout,
            bands.as_deref(),
            lr.as_ref(),
            &rgba(shadow.argb),
        );
        if shadow.blur > 0.0 {
            s.pop();
        }
        s.restore();
    }
    draw_paragraph(
        s,
        &layout,
        bands.as_deref(),
        lr.as_ref(),
        &rgba(style.color),
    );
    draw_inside_marker(el, s, bands.as_ref().and_then(|b| b.first()).map_or(&layout, |b| &b.layout), &style);
    if pressed {
        s.pop();
    }
    s.restore();
    if is_list_item(el) {
        snapshot_marker(el, s, g);
    }
}

/// Copies of the layouts without their own colours, so a shadow draws in its colour.
fn shadow_layouts(
    layout: &pango::Layout,
    bands: Option<&[Band]>,
) -> (pango::Layout, Option<Vec<Band>>) {
    let strip = |l: &pango::Layout| {
        let l = l.copy();
        if let Some(attrs) = l.attributes().and_then(|a| a.copy()) {
            let _ = attrs.filter(|a| {
                matches!(
                    a.type_(),
                    pango::AttrType::Foreground
                        | pango::AttrType::ForegroundAlpha
                        | pango::AttrType::Background
                        | pango::AttrType::BackgroundAlpha
                        | pango::AttrType::UnderlineColor
                        | pango::AttrType::StrikethroughColor
                        | pango::AttrType::OverlineColor
                )
            });
            l.set_attributes(Some(&attrs));
        }
        l
    };
    let bands = bands.map(|bands| {
        bands
            .iter()
            .map(|b| Band {
                layout: strip(&b.layout),
                ..b.clone()
            })
            .collect()
    });
    (strip(layout), bands)
}

fn draw_paragraph(
    s: &gtk::Snapshot,
    layout: &pango::Layout,
    bands: Option<&[Band]>,
    lr: Option<&(Vec<(i32, i32)>, f32)>,
    color: &gtk::gdk::RGBA,
) {
    if let Some((lines, block)) = lr {
        // vertical-lr: each line moves to the mirrored place, so lines run left to right
        let unit = pango::SCALE as f32;
        for &(y0, y1) in lines {
            let (y0, y1) = (y0 as f32 / unit, y1 as f32 / unit);
            s.save();
            s.translate(&graphene::Point::new(0.0, block - y0 - y1));
            s.push_clip(&graphene::Rect::new(-1e5, y0, 2e5, y1 - y0));
            append_layout(s, layout, color);
            s.pop();
            s.restore();
        }
        return;
    }
    let Some(bands) = bands else {
        append_layout(s, layout, color);
        return;
    };
    for band in bands {
        s.save();
        s.translate(&graphene::Point::new(band.x, band.y));
        if band.lines > 0 {
            s.push_clip(&graphene::Rect::new(
                -band.x,
                0.0,
                band.width + band.x.max(0.0) + 1e4,
                band.height,
            ));
        }
        append_layout(s, &band.layout, color);
        if band.lines > 0 {
            s.pop();
        }
        s.restore();
    }
}

/// Where a byte index lands: its rectangle in the band holding it, and that band's offset.
fn index_pos(
    layout: &pango::Layout,
    bands: Option<&[Band]>,
    index: i32,
) -> (pango::Rectangle, f32, f32) {
    match bands.and_then(|b| b.iter().rev().find(|band| band.start as i32 <= index)) {
        Some(band) => (
            band.layout.index_to_pos(index - band.start as i32),
            band.x,
            band.y,
        ),
        None => (layout.index_to_pos(index), 0.0, 0.0),
    }
}

/// The baseline of the line a byte is on, in the band holding it.
fn baseline_at(layout: &pango::Layout, bands: Option<&[Band]>, index: i32) -> f32 {
    let band = bands.and_then(|b| b.iter().rev().find(|band| band.start as i32 <= index));
    let (layout, index) = match band {
        Some(band) => (&band.layout, index - band.start as i32),
        None => (layout, index),
    };
    let mut iter = layout.iter();
    while iter
        .line_readonly()
        .is_some_and(|line| line.start_index() + line.length() <= index)
        && iter.next_line()
    {}
    iter.baseline() as f32 / pango::SCALE as f32
}

/// The paragraph as it was last laid out.
pub fn laid_out(el: &Element) -> Option<String> {
    let layout = el.text_state().as_ref()?.layout.borrow().clone();
    layout.map(|l| l.text().to_string())
}

/// The text in or under `text` that has `child` as an inline box.
pub fn holder(text: &Element, child: &gtk::Widget) -> Option<Element> {
    entries(text).iter().find_map(|entry| match entry {
        Entry::Box(b) => (b == child).then(|| text.clone()),
        Entry::Text(t) => holder(t, child),
        _ => None,
    })
}

/// Where `host` draws a text nested in it, in its own coordinates: a rectangle per line.
pub fn rects_of(host: &Element, nested: &Element) -> Vec<graphene::Rect> {
    let range = host.text_state().as_ref().and_then(|s| {
        let ranges = s.ranges.borrow();
        ranges.iter().find(|(_, _, t)| t == nested).map(|(a, b, _)| (*a as i32, *b as i32))
    });
    range.map_or_else(Vec::new, |(start, end)| range_rects(host, start, end))
}

/// Where `host` draws bytes `start..end` of its paragraph, a rectangle per line.
pub fn range_rects(host: &Element, start: i32, end: i32) -> Vec<graphene::Rect> {
    let content = host.content_box();
    let vertical = vertical(host);
    let inline = if vertical.is_some() { content.height() } else { content.width() };
    let layout = layout_for(host, (inline * pango::SCALE as f32).ceil() as i32, inline);
    if let Some(lr) = vertical {
        let lines = line_bands(&layout);
        return line_rects(&layout, start, end, 0)
            .iter()
            .map(|r| {
                let point = |x, y| vertical_point(lr, &lines, &content, x, y);
                let (x0, y0) = point(r.x(), r.y() + r.height() * 0.001);
                let (x1, y1) = point(r.x() + r.width(), r.y() + r.height() * 0.999);
                graphene::Rect::new(x0.min(x1), y0, (x1 - x0).abs(), y1 - y0)
            })
            .collect();
    }
    let flowed = flow(host, &layout, inline);
    let height = flowed.as_ref().map(|(_, h)| *h);
    let (dx, dy) = paragraph_offset(host, &layout, height, content.width(), content.height());
    let mut rects = match &flowed {
        Some((bands, _)) => bands
            .iter()
            .flat_map(|b| {
                let at = b.start as i32;
                let rects = line_rects(&b.layout, (start - at).max(0), end - at, b.lines);
                rects.into_iter().map(|r| r.offset_r(b.x, b.y))
            })
            .collect(),
        None => line_rects(&layout, start, end, 0),
    };
    for r in &mut rects {
        r.offset(content.x() + dx, content.y() + dy);
    }
    rects
}

/// The parts of bytes `start..end` on each of the first `count` lines (0 for all), in pixels.
fn line_rects(layout: &pango::Layout, start: i32, end: i32, count: i32) -> Vec<graphene::Rect> {
    let unit = pango::SCALE as f32;
    let mut out = Vec::new();
    let mut iter = layout.iter();
    let mut index = 0;
    loop {
        if let Some(line) = iter.line_readonly() {
            let from = start.max(line.start_index());
            let to = end.min(line.start_index() + line.length());
            if from < to {
                let (y0, y1) = iter.line_yrange();
                let ranges = line.x_ranges(from, to);
                let x0 = ranges.iter().copied().min().unwrap_or(0) as f32 / unit;
                let x1 = ranges.iter().copied().max().unwrap_or(0) as f32 / unit;
                out.push(graphene::Rect::new(x0, y0 as f32 / unit, x1 - x0, (y1 - y0) as f32 / unit));
            }
        }
        index += 1;
        if index == count || !iter.next_line() {
            return out;
        }
    }
}

/// The text elements drawn in a laid out paragraph.
pub fn inline_elements(host: &Element) -> Vec<Element> {
    let guard = host.text_state();
    guard.as_ref().map_or_else(Vec::new, |s| s.ranges.borrow().iter().map(|(_, _, t)| t.clone()).collect())
}

/// A point of `host` in its layout's coordinates; `flowed` is the height of text around floats.
fn layout_point(host: &Element, layout: &pango::Layout, x: f64, y: f64, flowed: Option<f32>) -> (f64, f64) {
    let content = host.content_box();
    match vertical(host) {
        Some(lr) => {
            let unit = pango::SCALE as f64;
            let ly = if lr {
                let px = x - content.x() as f64;
                line_bands(layout)
                    .into_iter()
                    .find(|(a, b)| px * unit >= *a as f64 && px * unit < *b as f64)
                    .map_or(px, |(a, b)| (a + b) as f64 / unit - px)
            } else {
                (content.x() + content.width()) as f64 - x
            };
            (y - content.y() as f64, ly)
        }
        None => {
            let (dx, dy) = paragraph_offset(host, layout, flowed, content.width(), content.height());
            (x - (content.x() + dx) as f64, y - (content.y() + dy) as f64)
        }
    }
}

/// The byte nearest a point, for a caret between characters.
pub fn index_at(host: &Element, x: f64, y: f64) -> usize {
    let content = host.content_box();
    let vertical = vertical(host);
    let inline = if vertical.is_some() { content.height() } else { content.width() };
    let layout = layout_for(host, (inline * pango::SCALE as f32).ceil() as i32, inline);
    let flowed = if vertical.is_some() { None } else { flow(host, &layout, inline) };
    let (mut lx, mut ly) = layout_point(host, &layout, x, y, flowed.as_ref().map(|(_, h)| *h));
    let mut at = &layout;
    let mut start = 0;
    if let Some((bands, _)) = &flowed {
        if let Some(band) = bands.iter().rev().find(|b| b.y as f64 <= ly).or(bands.first()) {
            (at, start) = (&band.layout, band.start);
            lx -= band.x as f64;
            ly = (ly - band.y as f64).min(if band.lines > 0 { band.height as f64 - 1.0 } else { f64::MAX });
        }
    }
    let unit = pango::SCALE as f64;
    let (_, index, trailing) = at.xy_to_index((lx * unit) as i32, (ly * unit).min(i32::MAX as f64) as i32);
    let text = at.text();
    let index = clamp(index, text.len());
    let after: usize = text[index..].chars().take(trailing.max(0) as usize).map(char::len_utf8).sum();
    start + index + after
}

/// For each character, whether a word starts or ends before it.
#[cfg(not(target_env = "ohos"))]
fn word_boundaries(layout: &pango::Layout) -> Vec<bool> {
    use glib::translate::ToGlibPtr;
    const IS_WORD_BOUNDARY: u32 = 1 << 12;
    let mut count = 0;
    let layout: *mut pango::ffi::PangoLayout = layout.to_glib_none().0;
    unsafe {
        let attrs = pango::ffi::pango_layout_get_log_attrs_readonly(layout, &mut count);
        (0..count.max(0) as usize).map(|i| *attrs.cast::<u32>().add(i) & IS_WORD_BOUNDARY != 0).collect()
    }
}

/// The word (or the space, or the mark) at a byte, or the word that ends there.
pub fn word_at(host: &Element, index: usize) -> (usize, usize) {
    let Some(layout) = host.text_state().as_ref().and_then(|s| s.layout.borrow().clone()) else {
        return (index, index);
    };
    let text = layout.text();
    let boundaries = word_boundaries(&layout);
    let bytes: Vec<usize> = text.char_indices().map(|(i, _)| i).chain([text.len()]).collect();
    if bytes.len() < 2 {
        return (0, text.len());
    }
    let edge = |i: usize| i == 0 || i >= bytes.len() - 1 || boundaries.get(i).is_none_or(|b| *b);
    let around = |at: usize| {
        let start = (0..=at).rev().find(|i| edge(*i)).unwrap_or(0);
        let end = (at + 1..bytes.len()).find(|i| edge(*i)).unwrap_or(bytes.len() - 1);
        (bytes[start], bytes[end])
    };
    let is_word = |(a, b): (usize, usize)| text[a..b].contains(char::is_alphanumeric);
    let at = bytes.partition_point(|b| *b <= index).clamp(1, bytes.len() - 1) - 1;
    let here = around(at);
    match at.checked_sub(1).map(around) {
        Some(before) if here.0 == index && !is_word(here) && is_word(before) => before,
        _ => here,
    }
}

/// The text element (host or a nested one) under a point in the host's coordinates.
pub fn hit_text(host: &Element, x: f64, y: f64) -> Element {
    let content = host.content_box();
    let guard = host.text_state();
    let Some(state) = guard.as_ref() else {
        return host.clone();
    };
    let Some(layout) = state.layout.borrow().clone() else {
        return host.clone();
    };
    let (lx, ly) = layout_point(host, &layout, x, y, None);
    let (inside, index, _) = layout.xy_to_index(
        (lx * pango::SCALE as f64) as i32,
        (ly * pango::SCALE as f64) as i32,
    );
    if !inside {
        return host.clone();
    }
    let ranges = state.ranges.borrow();
    // innermost: the shortest range containing the index, and the last of equal ones
    ranges
        .iter()
        .rev()
        .filter(|(s, e, _)| (*s as i32) <= index && index < *e as i32)
        .min_by_key(|(s, e, _)| e - s)
        .map_or(host.clone(), |(_, _, t)| t.clone())
}

/// An item's number: the one its recycling list gave it, or its place among its siblings.
pub fn list_index(el: &Element) -> i32 {
    let given = el.list_position().get();
    if given > 0 {
        return given;
    }
    let is_item = |w: &gtk::Widget| {
        w.downcast_ref::<Element>().is_some_and(|e| {
            e.kind() == Kind::Li || is_list_item(e)
        })
    };
    let me = el.upcast_ref::<gtk::Widget>();
    let siblings = crate::positioning::parent_of(me).map_or_else(Vec::new, |p| crate::order::children(&p));
    1 + siblings.iter().take_while(|w| *w != me).filter(|w| is_item(w)).count() as i32
}

fn is_list_item(el: &Element) -> bool {
    el.text_state().as_ref().is_some_and(|t| t.is_list_item)
}

fn is_marker_inside(item: &Element) -> bool {
    let style = item.style();
    style.u8(StyleKeys::LIST_STYLE_POSITION_STATE) != 0 && style.u8(StyleKeys::LIST_STYLE_POSITION) == ListStylePosition::Inside as u8
}

fn list_marker(el: &Element) -> Option<String> {
    let style = el.style();
    let mut kind = style.u8(StyleKeys::LIST_STYLE_TYPE);
    let parent = Element::mason_parent(el.upcast_ref());
    let ordered = parent.as_ref().is_some_and(|p| p.list_ordered());
    if style.u8(StyleKeys::LIST_STYLE_TYPE_STATE) == 0 {
        kind = if ordered { 5 } else { 2 };
    }
    match kind {
        0 => None,
        3 => Some("◦".to_string()),
        4 => Some("▪".to_string()),
        _ => Some(mason_core::css::list_marker::text(kind, list_index(el)).unwrap_or_else(|| "•".to_string())),
    }
}

pub fn snapshot_marker(el: &Element, s: &gtk::Snapshot, g: &BoxGeometry) {
    let Some(marker) = list_marker(el).filter(|_| !is_marker_inside(el)) else { return };
    let text_style = resolve_style(el);
    let layout = plain_layout(el, text_style.direction);
    layout.set_text(&marker);
    layout.set_font_description(Some(&font_desc(&text_style)));
    let (_, logical) = layout.pixel_extents();
    let content = g.content_box();
    let rect = content.bounds();
    let gap = text_style.size * 0.5;
    let x = if text_style.direction == 2 {
        rect.x() + rect.width() + gap
    } else {
        rect.x() - logical.width() as f32 - gap
    };
    s.save();
    s.translate(&graphene::Point::new(x, rect.y()));
    s.append_layout(&layout, &rgba(text_style.color));
    s.restore();
}

#[cfg(test)]
mod tests {
    #[test]
    fn underline_styles() {
        use pango::Underline;
        let styles: Vec<Underline> = (0..5).map(super::underline_of).collect();
        assert_eq!(
            styles,
            [
                Underline::Single,
                Underline::Double,
                Underline::Single,
                Underline::Single,
                Underline::Error
            ]
        );
    }

    #[test]
    fn empty_lines_advance_whole_chars() {
        let text = "x\u{2029}y";
        assert_eq!(super::line_advance(text, 1, 0), 3);
        assert_eq!(super::line_advance(text, 0, 1), 1);
        assert!(text.is_char_boundary(1 + super::line_advance(text, 1, 0)));
    }

    #[test]
    fn font_values() {
        assert_eq!(super::with_numeric_features(String::new(), 8 | 128), "\"tnum\", \"zero\"");
        assert_eq!(super::with_numeric_features("\"liga\" 0".into(), 2), "\"liga\" 0, \"onum\"");
        assert_eq!(super::stretch_of(0), pango::Stretch::Normal);
        assert_eq!(super::stretch_of(7500), pango::Stretch::Condensed);
        assert_eq!(super::stretch_of(8750), pango::Stretch::SemiCondensed);
        assert_eq!(super::stretch_of(20000), pango::Stretch::UltraExpanded);
    }

    #[test]
    fn word_spacing_widens_separators() {
        use gtk::prelude::*;
        crate::gtk_test::on_gtk(|| {
            let el = crate::element::Element::new(crate::element::Kind::Text);
            let text = "a b\u{a0}c";
            let width = |word_spacing: f32| {
                let style = super::TextStyle { word_spacing, ..super::resolve_style(&el) };
                let list = pango::AttrList::new();
                super::span_attrs(&list, text, &style, 0, text.len() as u32, false);
                let layout = el.create_pango_layout(Some(text));
                layout.set_attributes(Some(&list));
                layout.pixel_size().0
            };
            assert_eq!(width(10.0) - width(0.0), 20, "two separators, 10px each");
        });
    }
}

/// The element's text shadows, or those it inherits.
pub fn text_shadows(el: &Element) -> Vec<crate::css::Shadow> {
    let mut at = Some(el.clone());
    while let Some(e) = at {
        if let Some(shadows) = &e.css_ref().text_shadows {
            return shadows.clone();
        }
        at = Element::mason_parent(e.upcast_ref());
    }
    Vec::new()
}

pub fn text_shadow_changed(el: &Element) {
    crate::input::text_shadow_changed(el);
    el.queue_draw();
    fn inheriting(widget: &gtk::Widget) {
        for c in crate::order::children(widget) {
            match c.downcast_ref::<Element>() {
                Some(el) if el.css_ref().text_shadows.is_some() => {}
                Some(el) => text_shadow_changed(el),
                None => inheriting(&c),
            }
        }
    }
    inheriting(el.upcast_ref());
}
