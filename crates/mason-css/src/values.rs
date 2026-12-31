//! Thin adapter bridging resolved CSS declarations into `mason_core::css::declarations::apply_block()`
//! (920-byte `StyleArena`, CSS Color 4/5 + `color-mix()`, interned `calc`/`min`/`max`/`clamp`,
//! outlines, scroll-snap, tables, 3D perspective) plus `Style` CSS Grid setters and
//! `ExtraComputedStyle` / `rest` extraction for platform layers.

use mason_core::css::box_values::BoxBasis;
use mason_core::css::color::{parse_color_str, CssColor};
use mason_core::css::declarations::apply_entries;
use mason_core::css::filter::LengthBasis;
use mason_core::style::{StateKeys, StyleKeys};
use mason_core::{GridAutoFlow, Style};
use rustc_hash::FxHashMap;
use serde::Serialize;

/// Parse any CSS Color 4/5 color string (hex, rgb/rgba, hsl/hsla, hwb, lab, lch,
/// oklab, oklch, `color()`, all 148 named colors, nested `color-mix()`, and `currentColor`)
/// into `0xAARRGGBB`.
pub fn parse_color(raw: &str, current_color: Option<u32>) -> Option<u32> {
    match parse_color_str(raw.trim())? {
        CssColor::Argb(argb) => Some(argb),
        CssColor::CurrentColor => current_color,
    }
}

/// Non-buffer / platform-layer computed properties kept alongside Mason's 920-byte
/// style buffer for host view layers (Swift/UIKit, Kotlin/Android, Windows, Linux).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ExtraComputedStyle {
    pub opacity: Option<f32>,
    pub font_family: Option<String>,
    pub box_shadow: Option<String>,
    pub cursor: Option<String>,
    pub pointer_events: Option<String>,
    pub user_select: Option<String>,
    pub animation_name: Option<String>,
    pub animation_duration: Option<String>,
    pub animation_timing_function: Option<String>,
    pub animation_iteration_count: Option<String>,
    pub transition: Option<String>,
    pub content: Option<String>,
    pub background_raw: Option<String>,
    pub outline: Option<String>,
    pub transform_raw: Option<String>,
    pub filter: Option<String>,
    /// All non-buffer declarations returned by `mason_core::css::declarations::apply_block()`.
    pub rest: Vec<(String, String)>,
}

/// Resolved computed style produced for a single element after cascade & `var()` expansion.
#[derive(Debug, Clone)]
pub struct ComputedStyle {
    /// Final resolved `(property -> value)` map (after layers, specificity, order, `!important`, and `var()` expansion).
    pub properties: FxHashMap<String, String>,
    /// Winning declarations in ascending cascade order (preserves shorthand/longhand source ordering).
    pub(crate) ordered_declarations: Vec<(String, String)>,
    /// Extra platform-layer properties not encoded in the 920-byte buffer.
    pub extra: ExtraComputedStyle,
    /// Resolved `color` (`0xAARRGGBB`) for `currentColor` inheritance.
    pub color: Option<u32>,
    /// Resolved `background-color` (`0xAARRGGBB`).
    pub background_color: Option<u32>,
    /// Resolved `font-size` in CSS px (inherited by children for `em` resolution).
    pub font_size: f32,
    /// Dirty `StateKeys` mask produced when applying to a `mason_core::Style`.
    pub dirty_state: StateKeys,
}

impl Default for ComputedStyle {
    fn default() -> Self {
        Self::with_inherited(16.0, None)
    }
}

impl ComputedStyle {
    pub fn with_inherited(parent_font_size: f32, parent_color: Option<u32>) -> Self {
        Self {
            properties: FxHashMap::default(),
            ordered_declarations: Vec::new(),
            extra: ExtraComputedStyle::default(),
            color: parent_color,
            background_color: None,
            font_size: parent_font_size,
            dirty_state: StateKeys::empty(),
        }
    }

    /// Apply all resolved CSS declarations directly into a 920-byte `mason_core::Style`
    /// via `mason_core::css::declarations::apply_block()`, populating `self.extra` & `self.dirty_state`.
    pub fn apply_to_mason_style(
        &mut self,
        style: Option<&mut Style>,
        root_font_size: f32,
        device_scale: f32,
    ) -> StateKeys {
        self.apply_to_mason_style_with_viewport(style, (1024.0, 768.0), root_font_size, device_scale)
            .0
    }

    /// Same as [`Self::apply_to_mason_style`], with explicit `(viewport_width, viewport_height)`
    /// for `vw`/`vh`/`vmin`/`vmax` resolution. Returns `(dirty_state, touched_grid)`.
    pub fn apply_to_mason_style_with_viewport(
        &mut self,
        style: Option<&mut Style>,
        viewport: (f32, f32),
        root_font_size: f32,
        device_scale: f32,
    ) -> (StateKeys, bool) {
        let scale = if device_scale > 0.0 { device_scale } else { 1.0 };

        // Ensure ordered_declarations is populated even if a caller inserted directly into `self.properties`.
        if self.ordered_declarations.is_empty() && !self.properties.is_empty() {
            self.ordered_declarations = self
                .properties
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
        }

        // 1. Resolve `font-size` first so `em` in `apply_block()` sees this element's font size.
        if let Some(fs_raw) = self.properties.get("font-size") {
            if let Some(px) = parse_font_size_px(fs_raw, self.font_size, root_font_size, viewport) {
                self.font_size = px;
            }
        }

        let inherited_argb = self.color.unwrap_or(0xFF00_0000);
        self.extra = ExtraComputedStyle::default();
        self.background_color = None;

        // 2. When we have a Mason `Style` buffer, delegate parsing & encoding directly to
        //    `apply_block()` in one pass (avoiding redundant `parse_color` calls!).
        if let Some(style) = style {
            let mut dirty = StateKeys::empty();
            let mut touched_grid = false;

            if !self.ordered_declarations.is_empty() {
                let mut entries: smallvec::SmallVec<[(&str, &str); 16]> =
                    smallvec::SmallVec::with_capacity(self.ordered_declarations.len());
                let mut grid_decls: smallvec::SmallVec<[(&str, &str); 4]> =
                    smallvec::SmallVec::new();

                for (prop, val) in &self.ordered_declarations {
                    let p = prop.as_str();
                    let v = val.trim();
                    if v.is_empty() {
                        continue;
                    }
                    if is_grid_property(p) {
                        grid_decls.push((p, v));
                        continue;
                    }
                    record_extra_property(&mut self.extra, p, v);
                    if p == "background" && parse_color_str(v).is_some() {
                        // Forward pure CSS Color 4/5 values (including `currentColor`) written via `background:`.
                        entries.push(("background-color", v));
                    }
                    entries.push((p, v));
                }

                let basis = BoxBasis {
                    lengths: LengthBasis {
                        em: self.font_size,
                        rem: root_font_size,
                        viewport,
                    },
                    scale,
                };

                if !entries.is_empty() {
                    style.prepare_mut();
                    let buf = style.data_mut();
                    let applied = apply_entries(entries, &basis, inherited_argb, buf);
                    let bits = StateKeys::from_bits_truncate(applied.state);
                    dirty |= bits;
                    self.extra.rest = applied.rest;

                    // Read resolved ARGB colors straight back from the 920B buffer (0 extra parses!).
                    if bits.contains(StateKeys::FONT_COLOR)
                        && buf[StyleKeys::FONT_COLOR_STATE as usize] == 1
                    {
                        let off = StyleKeys::FONT_COLOR as usize;
                        if let Ok(bytes) = buf[off..off + 4].try_into() {
                            self.color = Some(u32::from_le_bytes(bytes));
                        }
                    }
                    if bits.contains(StateKeys::BACKGROUND_COLOR)
                        && buf[StyleKeys::BACKGROUND_COLOR_STATE as usize] == 1
                    {
                        let off = StyleKeys::BACKGROUND_COLOR as usize;
                        if let Ok(bytes) = buf[off..off + 4].try_into() {
                            self.background_color = Some(u32::from_le_bytes(bytes));
                        }
                    }
                }

                for (gp, gv) in grid_decls {
                    let gbits = apply_grid_property(style, gp, gv);
                    if !gbits.is_empty() {
                        dirty |= gbits;
                        touched_grid = true;
                    }
                }
            }

            self.dirty_state = dirty;
            return (dirty, touched_grid);
        }

        // 3. Headless mode (no Mason Style buffer): resolve color, background-color, and extra props.
        if let Some(col_raw) = self.properties.get("color") {
            if let Some(c) = parse_color(col_raw, self.color) {
                self.color = Some(c);
            }
        }
        let resolved_current = self.color.or(Some(inherited_argb));
        for (prop, val) in &self.ordered_declarations {
            let p = prop.as_str();
            let v = val.trim();
            if v.is_empty() {
                continue;
            }
            record_extra_property(&mut self.extra, p, v);
            if p == "background-color" || p == "background" {
                if let Some(c) = parse_color(v, resolved_current) {
                    self.background_color = Some(c);
                }
            }
        }
        self.extra.rest = self.ordered_declarations.clone();
        self.dirty_state = StateKeys::empty();
        (StateKeys::empty(), false)
    }
}

fn is_grid_property(prop: &str) -> bool {
    matches!(
        prop,
        "grid-template-columns"
            | "grid-template-rows"
            | "grid-auto-columns"
            | "grid-auto-rows"
            | "grid-template-areas"
            | "grid-column"
            | "grid-column-start"
            | "grid-column-end"
            | "grid-row"
            | "grid-row-start"
            | "grid-row-end"
            | "grid-area"
            | "grid-auto-flow"
    )
}

fn apply_grid_property(style: &mut Style, prop: &str, val: &str) -> StateKeys {
    match prop {
        "grid-template-columns" => {
            style.set_grid_template_columns_css(val);
            StateKeys::DISPLAY
        }
        "grid-template-rows" => {
            style.set_grid_template_rows_css(val);
            StateKeys::DISPLAY
        }
        "grid-auto-columns" => {
            style.set_grid_auto_columns_css(val);
            StateKeys::DISPLAY
        }
        "grid-auto-rows" => {
            style.set_grid_auto_rows_css(val);
            StateKeys::DISPLAY
        }
        "grid-template-areas" => {
            style.set_grid_template_areas_css(val);
            StateKeys::DISPLAY
        }
        "grid-column" => {
            style.set_grid_column_css(val);
            StateKeys::GRID_COLUMN
        }
        "grid-column-start" => {
            style.set_grid_column_start_css(val);
            StateKeys::GRID_COLUMN
        }
        "grid-column-end" => {
            style.set_grid_column_end_css(val);
            StateKeys::GRID_COLUMN
        }
        "grid-row" => {
            style.set_grid_row_css(val);
            StateKeys::GRID_ROW
        }
        "grid-row-start" => {
            style.set_grid_row_start_css(val);
            StateKeys::GRID_ROW
        }
        "grid-row-end" => {
            style.set_grid_row_end_css(val);
            StateKeys::GRID_ROW
        }
        "grid-area" => {
            style.set_grid_area(val);
            StateKeys::GRID_COLUMN | StateKeys::GRID_ROW
        }
        "grid-auto-flow" => {
            let flow = match val.to_ascii_lowercase().as_str() {
                "row" => GridAutoFlow::Row,
                "column" => GridAutoFlow::Column,
                "row dense" | "dense row" | "dense" => GridAutoFlow::RowDense,
                "column dense" | "dense column" => GridAutoFlow::ColumnDense,
                _ => return StateKeys::empty(),
            };
            style.set_grid_auto_flow(flow);
            StateKeys::GRID_AUTO_FLOW
        }
        _ => StateKeys::empty(),
    }
}

/// Reset non-buffer CSS Grid fields on `style` back to defaults before re-applying.
pub(crate) fn reset_grid_properties(style: &mut Style) {
    style.set_grid_template_columns(None);
    style.set_grid_template_rows(None);
    style.set_grid_auto_columns(Vec::new());
    style.set_grid_auto_rows(Vec::new());
    style.set_grid_template_areas(Vec::new());
    style.set_grid_column(taffy::Line::default());
    style.set_grid_row(taffy::Line::default());
    style.set_grid_area("");
    style.set_grid_auto_flow(GridAutoFlow::Row);
}

#[inline]
fn record_extra_property(extra: &mut ExtraComputedStyle, prop: &str, val: &str) {
    match prop {
        "opacity" => {
            if let Ok(n) = val.parse::<f32>() {
                if n.is_finite() {
                    extra.opacity = Some(n.clamp(0.0, 1.0));
                }
            }
        }
        "font-family" => extra.font_family = Some(val.to_string()),
        "box-shadow" => extra.box_shadow = Some(val.to_string()),
        "cursor" => extra.cursor = Some(val.to_string()),
        "pointer-events" => extra.pointer_events = Some(val.to_string()),
        "user-select" | "-webkit-user-select" => extra.user_select = Some(val.to_string()),
        "animation-name" => extra.animation_name = Some(val.to_string()),
        "animation-duration" => extra.animation_duration = Some(val.to_string()),
        "animation-timing-function" => extra.animation_timing_function = Some(val.to_string()),
        "animation-iteration-count" => extra.animation_iteration_count = Some(val.to_string()),
        "transition" => extra.transition = Some(val.to_string()),
        "content" => extra.content = Some(val.to_string()),
        "background" | "background-image" => extra.background_raw = Some(val.to_string()),
        "outline" => extra.outline = Some(val.to_string()),
        "transform" => extra.transform_raw = Some(val.to_string()),
        "filter" => extra.filter = Some(val.to_string()),
        _ => {}
    }
}

/// Resolve CSS `font-size` to CSS px so descendants inherit accurate `em` units.
fn parse_font_size_px(
    raw: &str,
    parent_em: f32,
    root_rem: f32,
    viewport: (f32, f32),
) -> Option<f32> {
    let t = raw.trim();
    let lower = t.to_ascii_lowercase();
    match lower.as_str() {
        "xx-small" => return Some(9.0),
        "x-small" => return Some(10.0),
        "small" => return Some(13.0),
        "medium" => return Some(16.0),
        "large" => return Some(18.0),
        "x-large" => return Some(24.0),
        "xx-large" => return Some(32.0),
        "smaller" => return Some(parent_em * 0.833),
        "larger" => return Some(parent_em * 1.2),
        _ => {}
    }
    if let Some(num) = lower.strip_suffix("px") {
        return num.trim().parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0);
    }
    if let Some(num) = lower.strip_suffix("rem") {
        return num
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| v * root_rem);
    }
    if let Some(num) = lower.strip_suffix("em") {
        return num
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| v * parent_em);
    }
    if let Some(num) = lower.strip_suffix('%') {
        return num
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| (v / 100.0) * parent_em);
    }
    if let Some(num) = lower.strip_suffix("pt") {
        return num
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| v * (96.0 / 72.0));
    }
    if let Some(num) = lower.strip_suffix("vw") {
        return num
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| v * viewport.0 / 100.0);
    }
    if let Some(num) = lower.strip_suffix("vh") {
        return num
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| v * viewport.1 / 100.0);
    }
    None
}
