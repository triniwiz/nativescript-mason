//! `MASON_BATCH_PROTOCOL v1` executor for `mason-linux` (GTK4).
//!
//! Validates batches upfront with [`mason_core::batch::validate_batch`] so malformed inputs leave
//! zero partial mutations, then applies all 15 opcodes directly against GTK4 [`Element`] /
//! [`gtk::ScrolledWindow`] / [`TextNode`] / foreign widgets without per-property FFI crossings.

use crate::content;
use crate::element::{foreign_leaf, Element, Kind, LAYOUT_KEYS};
use crate::engine::{self, mason};
use crate::events;
use crate::textnode::TextNode;
use gtk::glib;
use gtk::prelude::*;
use mason_core::batch::{
    commit_state_u128, validate_batch, BatchCmd, BatchError, BatchIter, BatchNodeKind,
    MasonBatchAriaProp, EVENT_MASK_FOCUS_BLUR, EVENT_MASK_HOVER, EVENT_MASK_INPUT_CHANGE,
    EVENT_MASK_KEY, EVENT_MASK_LAYOUT, EVENT_MASK_POINTER, EVENT_MASK_SCROLL,
    EVENT_MASK_TAP_CLICK, INPUT_PROP_CHECKED, INPUT_PROP_DISABLED, INPUT_PROP_FOCUS,
    INPUT_PROP_MAX_LENGTH, INPUT_PROP_MULTILINE, INPUT_PROP_PLACEHOLDER, INPUT_PROP_READONLY,
    INPUT_PROP_SECURE, INPUT_PROP_VALUE, NODE_FLAG_ANONYMOUS, SCROLL_FLAG_SHOW_INDICATOR,
    SCROLL_FLAG_X, SCROLL_FLAG_Y,
};
use mason_core::css::background::BgProperty;
use mason_core::css::buffer_keys::color_flag;
use mason_core::style::{StateKeys, StyleKeys};
use mason_core::{AvailableSpace, Id};
use std::collections::HashMap;

const REF_COUNT_START: usize = StyleKeys::REF_COUNT as usize;
const REF_COUNT_END: usize = REF_COUNT_START + 4;

#[inline]
fn read_u32_le(buf: &[u8], offset: usize) -> u32 {
    buf.get(offset..offset + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

#[inline]
fn overlaps_ref_count(offset: u16, len: usize) -> bool {
    let start = offset as usize;
    let end = start.saturating_add(len);
    len > 0 && start < REF_COUNT_END && end > REF_COUNT_START
}

enum BatchEntry {
    Element(Element),
    Scroll {
        window: gtk::ScrolledWindow,
        content: Element,
    },
    TextNode(TextNode),
    Foreign(gtk::Widget),
}

impl BatchEntry {
    fn widget(&self) -> Option<gtk::Widget> {
        match self {
            Self::Element(el) => Some(el.clone().upcast()),
            Self::Scroll { window, .. } => Some(window.clone().upcast()),
            Self::TextNode(_) => None,
            Self::Foreign(w) => Some(w.clone()),
        }
    }

    fn element(&self) -> Option<&Element> {
        match self {
            Self::Element(el) => Some(el),
            Self::Scroll { content, .. } => Some(content),
            _ => None,
        }
    }

    fn object(&self) -> glib::Object {
        match self {
            Self::Element(el) => el.clone().upcast(),
            Self::Scroll { window, .. } => window.clone().upcast(),
            Self::TextNode(tn) => tn.clone().upcast(),
            Self::Foreign(w) => w.clone().upcast(),
        }
    }

    fn node_id(&self) -> Option<Id> {
        match self {
            Self::Element(el) | Self::Scroll { content: el, .. } => el.node_id(),
            Self::Foreign(w) => Some(foreign_leaf(w).id()),
            Self::TextNode(_) => None,
        }
    }

    fn style_mut(&self) -> Option<&'static mut [u8]> {
        match self {
            Self::Element(el) | Self::Scroll { content: el, .. } => {
                Some(engine::style_mut(&el.node()))
            }
            Self::Foreign(w) => Some(engine::style_mut(&foreign_leaf(w))),
            Self::TextNode(_) => None,
        }
    }

    fn sync_style(&self, dirty: u128) {
        match self {
            Self::Element(el) | Self::Scroll { content: el, .. } => el.style_synced(dirty),
            Self::Foreign(w) => {
                if dirty & LAYOUT_KEYS != 0 {
                    let leaf = foreign_leaf(w);
                    mason().mark_dirty(leaf.id());
                    content::foreign_synced(w);
                    if let Some(parent) = Element::mason_parent(w) {
                        parent.invalidate_layout();
                    }
                }
            }
            Self::TextNode(_) => {}
        }
    }

    fn set_text(&self, text: &str) {
        match self {
            Self::TextNode(tn) => tn.set_data(text),
            Self::Element(el) if el.kind().is_text() => crate::text::set_content(el, text),
            Self::Element(el)
                if matches!(el.kind(), Kind::Input | Kind::TextArea)
                    || el.input_state().is_some() =>
            {
                crate::input::set_value(el, text);
            }
            _ => {}
        }
    }

    fn apply_scroll_options(
        &self,
        apply_scroll_to: bool,
        scroll_flags: u32,
        scroll_x: f32,
        scroll_y: f32,
    ) {
        match self {
            Self::Scroll { window, content } => {
                #[cfg(not(target_env = "ohos"))]
                {
                    let sx = (scroll_flags & SCROLL_FLAG_X) != 0;
                    let sy = (scroll_flags & SCROLL_FLAG_Y) != 0;
                    let show_ind = (scroll_flags & SCROLL_FLAG_SHOW_INDICATOR) != 0;
                    let active_policy = if show_ind {
                        gtk::PolicyType::Automatic
                    } else {
                        gtk::PolicyType::External
                    };
                    window.set_policy(
                        if sx { active_policy } else { gtk::PolicyType::Never },
                        if sy { active_policy } else { gtk::PolicyType::Never },
                    );
                }
                #[cfg(target_env = "ohos")]
                let _ = (window, scroll_flags);
                if apply_scroll_to {
                    content.flush_layout();
                    let left = crate::scroll::web_left(content, scroll_x as f64, true);
                    crate::scroll::web_scroll_to(content, left, scroll_y as f64, false, false);
                }
            }
            Self::Element(el) if apply_scroll_to => {
                el.flush_layout();
                let left = crate::scroll::web_left(el, scroll_x as f64, true);
                crate::scroll::web_scroll_to(el, left, scroll_y as f64, false, false);
            }
            _ => {}
        }
    }
}

/// Stateful node table for executing `MASON_BATCH_PROTOCOL v1` batches on the GTK main thread.
#[derive(Default)]
pub struct BatchContext {
    nodes: HashMap<u32, BatchEntry>,
    /// Installed listener `(event_name, listener_id)` per node for `OP_SET_EVENT_MASK`.
    event_listeners: HashMap<u32, (u32, Vec<(&'static str, i32)>)>,
}

const EVENT_MASK_GROUPS: [(u32, &[&str]); 8] = [
    (EVENT_MASK_TAP_CLICK, &["click", "tap"]),
    (EVENT_MASK_POINTER, &["pointerdown", "pointermove", "pointerup", "pointercancel"]),
    (EVENT_MASK_HOVER, &["mouseenter", "mouseleave"]),
    (EVENT_MASK_INPUT_CHANGE, &["input", "change"]),
    (EVENT_MASK_FOCUS_BLUR, &["focus", "blur"]),
    (EVENT_MASK_SCROLL, &["scroll"]),
    (EVENT_MASK_LAYOUT, &["mason:layout"]),
    (EVENT_MASK_KEY, &["keydown", "keyup"]),
];

fn aria_prop_name(prop_id: u16) -> Option<&'static str> {
    MasonBatchAriaProp::from_u16(prop_id).map(MasonBatchAriaProp::as_attr_name)
}

fn parse_opacity(value: &str) -> Option<f64> {
    let trimmed = value.trim();
    let v = if let Some(pct) = trimmed.strip_suffix('%') {
        pct.trim().parse::<f64>().ok()? / 100.0
    } else {
        trimmed.parse::<f64>().ok()?
    };
    v.is_finite().then(|| v.clamp(0.0, 1.0))
}

impl BatchContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn widget(&self, node_id: u32) -> Option<gtk::Widget> {
        self.nodes.get(&node_id).and_then(BatchEntry::widget)
    }

    pub fn register_foreign(&mut self, node_id: u32, widget: gtk::Widget) {
        let _ = foreign_leaf(&widget);
        self.nodes.insert(node_id, BatchEntry::Foreign(widget));
    }

    /// Returns `(x, y, width, height)` for `node_id` from its latest Mason layout.
    pub fn get_rect(&self, node_id: u32) -> Option<[f32; 4]> {
        let id = self.nodes.get(&node_id).and_then(BatchEntry::node_id)?;
        let l = engine::layout(id);
        Some([l.location.x, l.location.y, l.size.width, l.size.height])
    }

    /// Validates and executes a `MASON_BATCH_PROTOCOL v1` command buffer atomically with respect
    /// to decode/protocol errors (zero partial mutations if any record is malformed).
    ///
    /// Returns the number of commands executed on success, or a negative error code on failure.
    pub fn exec(&mut self, cmds: &[u8], strings: &[u8]) -> i32 {
        if let Err(err) = validate_batch(cmds, strings) {
            return match err {
                BatchError::TruncatedHeader
                | BatchError::InvalidMagic(_)
                | BatchError::UnsupportedVersion(_) => -1,
                _ => -2,
            };
        }

        // Defense in depth: ensure no record writes into StyleKeys::REF_COUNT before mutating.
        let Ok(check_iter) = BatchIter::new(cmds, strings) else {
            return -1;
        };
        for item in check_iter {
            match item {
                Ok(BatchCmd::WriteStyleBytes {
                    style_offset,
                    bytes,
                    ..
                }) if overlaps_ref_count(style_offset, bytes.len()) => return -2,
                Ok(_) => {}
                Err(_) => return -2,
            }
        }

        let Ok(iter) = BatchIter::new(cmds, strings) else {
            return -1;
        };
        let mut count: i32 = 0;
        for item in iter {
            let Ok(cmd) = item else {
                return -2;
            };
            self.apply(cmd);
            count = count.saturating_add(1);
        }
        count
    }

    fn apply(&mut self, cmd: BatchCmd<'_>) {
        match cmd {
            BatchCmd::CreateNode {
                node_id,
                kind,
                subkind,
                node_flags,
                ..
            } => self.op_create_node(node_id, kind, subkind, node_flags),

            BatchCmd::DestroyNode { node_id } => self.op_destroy_node(node_id),

            BatchCmd::InsertChild {
                node_id,
                child_id,
                index,
            } => {
                let Some(parent_el) = self.nodes.get(&node_id).and_then(BatchEntry::element).cloned() else {
                    return;
                };
                let Some(child_obj) = self.nodes.get(&child_id).map(BatchEntry::object) else {
                    return;
                };
                content::insert(&parent_el, &child_obj, index);
            }

            BatchCmd::RemoveChild { node_id, child_id } => {
                let Some(parent_el) = self.nodes.get(&node_id).and_then(BatchEntry::element).cloned() else {
                    return;
                };
                let Some(child_obj) = self.nodes.get(&child_id).map(BatchEntry::object) else {
                    return;
                };
                content::remove(&parent_el, &child_obj);
            }

            BatchCmd::WriteStyleBytes {
                node_id,
                style_offset,
                bytes,
            } => {
                if overlaps_ref_count(style_offset, bytes.len()) {
                    return;
                }
                let Some(buf) = self.nodes.get(&node_id).and_then(BatchEntry::style_mut) else {
                    return;
                };
                let start = style_offset as usize;
                let end = start + bytes.len();
                if end <= buf.len() {
                    buf[start..end].copy_from_slice(bytes);
                }
            }

            BatchCmd::CommitStyle {
                node_id,
                state_low_lo,
                state_low_hi,
                state_high_lo,
                state_high_hi,
            } => {
                let dirty =
                    commit_state_u128(state_low_lo, state_low_hi, state_high_lo, state_high_hi);
                if let Some(entry) = self.nodes.get(&node_id) {
                    entry.sync_style(dirty);
                }
            }

            BatchCmd::ApplyCssDecls { node_id, decls } => self.op_apply_css_decls(node_id, decls),

            BatchCmd::SetText { node_id, text } => {
                if let Some(entry) = self.nodes.get(&node_id) {
                    entry.set_text(text);
                }
            }

            BatchCmd::SetImageSrc { node_id, src } => {
                if let Some(el) = self.nodes.get(&node_id).and_then(BatchEntry::element) {
                    crate::image::set_source(el, src);
                }
            }

            BatchCmd::SetScrollOptions {
                node_id,
                apply_scroll_to,
                scroll_flags,
                scroll_x,
                scroll_y,
            } => {
                if let Some(entry) = self.nodes.get(&node_id) {
                    entry.apply_scroll_options(apply_scroll_to, scroll_flags, scroll_x, scroll_y);
                }
            }

            BatchCmd::SetInputProp {
                node_id,
                prop_id,
                int_val,
                str_val,
            } => self.op_set_input_prop(node_id, prop_id, int_val, str_val),

            BatchCmd::SetEventMask {
                node_id,
                event_mask,
            } => self.op_set_event_mask(node_id, event_mask),

            BatchCmd::LayoutRoot {
                node_id,
                avail_width,
                avail_height,
                dpi_scale,
            } => {
                if dpi_scale > 0.0 && dpi_scale.is_finite() {
                    mason().set_device_scale(dpi_scale);
                }
                if let Some(el) = self.nodes.get(&node_id).and_then(BatchEntry::element) {
                    let w = if avail_width < 0.0 || !avail_width.is_finite() {
                        AvailableSpace::MaxContent
                    } else {
                        AvailableSpace::Definite(avail_width)
                    };
                    let h = if avail_height < 0.0 || !avail_height.is_finite() {
                        AvailableSpace::MaxContent
                    } else {
                        AvailableSpace::Definite(avail_height)
                    };
                    el.compute(w, h);
                }
            }

            BatchCmd::SetPseudoState {
                node_id,
                pseudo_mask,
            } => self.op_set_pseudo_state(node_id, pseudo_mask),

            BatchCmd::SetAria {
                node_id,
                prop_id,
                value,
            } => {
                if let (Some(el), Some(name)) = (
                    self.nodes.get(&node_id).and_then(BatchEntry::element),
                    aria_prop_name(prop_id),
                ) {
                    crate::aria::set(el, name, value);
                }
            }
        }
    }

    fn op_create_node(&mut self, node_id: u32, kind: u8, subkind: u8, node_flags: u16) {
        let Some(kind) = BatchNodeKind::from_u8(kind) else {
            return;
        };
        let entry = match kind {
            BatchNodeKind::View => BatchEntry::Element(Element::new(Kind::View)),
            BatchNodeKind::Text => {
                let el = Element::new(Kind::Text);
                if (node_flags & NODE_FLAG_ANONYMOUS) != 0 {
                    if let Some(s) = el.text_state_mut().as_mut() {
                        s.is_anonymous = true;
                    }
                }
                BatchEntry::Element(el)
            }
            BatchNodeKind::TextNode => BatchEntry::TextNode(TextNode::new()),
            BatchNodeKind::Image => BatchEntry::Element(Element::new(Kind::Image)),
            BatchNodeKind::Scroll => {
                let content = Element::new(Kind::View);
                let window = crate::ffi::create_scroll_window(content.upcast_ref());
                BatchEntry::Scroll { window, content }
            }
            BatchNodeKind::Button => BatchEntry::Element(Element::new(Kind::Button)),
            BatchNodeKind::Input => {
                let el = Element::new(Kind::Input);
                if subkind != 0 {
                    crate::input::set_kind(&el, subkind as i32);
                }
                BatchEntry::Element(el)
            }
            BatchNodeKind::TextArea => BatchEntry::Element(Element::new(Kind::TextArea)),
            BatchNodeKind::List => {
                let el = Element::new(Kind::List);
                if subkind != 0 {
                    el.set_list_ordered(true);
                }
                BatchEntry::Element(el)
            }
            BatchNodeKind::Li => BatchEntry::Element(Element::new(Kind::Li)),
            BatchNodeKind::Br => BatchEntry::Element(Element::new(Kind::Br)),
            BatchNodeKind::Foreign => return,
        };
        self.nodes.insert(node_id, entry);
    }

    fn op_destroy_node(&mut self, node_id: u32) {
        if let Some((_, listeners)) = self.event_listeners.remove(&node_id) {
            if let Some(el) = self.nodes.get(&node_id).and_then(BatchEntry::element) {
                for (name, id) in listeners {
                    events::remove_listener(el, name, id);
                }
            }
        }
        if let Some(entry) = self.nodes.remove(&node_id) {
            if let Some(w) = entry.widget() {
                Element::release_widget(&w);
            }
        }
    }

    fn op_apply_css_decls(&self, node_id: u32, decls: &str) {
        use mason_core::css::box_values::BoxBasis;
        use mason_core::css::declarations::apply_block;
        use mason_core::css::filter::LengthBasis;

        let Some(el) = self.nodes.get(&node_id).and_then(BatchEntry::element) else {
            return;
        };
        let viewport = if decls.contains('v') {
            el.root()
                .map_or((0.0, 0.0), |r| (r.width() as f32, r.height() as f32))
        } else {
            (0.0, 0.0)
        };
        let em = if decls.contains("em") {
            crate::text::resolve_style(el).size
        } else {
            16.0
        };
        let rem = 16.0;
        let buf = engine::style_mut(&el.node());
        let current = read_u32_le(buf, StyleKeys::FONT_COLOR as usize);
        let current = if current == 0 { 0xff00_0000 } else { current };
        let basis = BoxBasis {
            lengths: LengthBasis { em, rem, viewport },
            scale: 1.0,
        };
        let applied = apply_block(decls, &basis, current, buf);
        if applied.state != 0 {
            el.style_synced(applied.state);
        }
        let resolved_color = {
            let c = read_u32_le(engine::style(&el.node()), StyleKeys::FONT_COLOR as usize);
            if c == 0 { current } else { c }
        };
        for (prop, value) in &applied.rest {
            self.apply_rest_css_prop(el, prop, value, resolved_color, em, rem);
        }
    }

    fn apply_rest_css_prop(
        &self,
        el: &Element,
        prop: &str,
        value: &str,
        current_color: u32,
        em: f32,
        rem: f32,
    ) {
        if prop.eq_ignore_ascii_case("font-family") {
            if el.input_state().is_some() {
                crate::input::set_font_family(el, value);
            } else {
                if el.kind().is_text() {
                    crate::text::set_font_family(el, value);
                }
                content::set_font_family(el, value);
            }
        } else if prop.eq_ignore_ascii_case("cursor") {
            crate::hover::set_cursor(el, value);
        } else if prop.eq_ignore_ascii_case("opacity") {
            if let Some(op) = parse_opacity(value) {
                el.set_opacity(op);
                el.queue_draw();
            }
        } else if prop.eq_ignore_ascii_case("pointer-events") {
            let pe = if value.trim().eq_ignore_ascii_case("none") { 1 } else { 0 };
            el.set_pointer_events(pe);
        } else if prop.eq_ignore_ascii_case("background-color") {
            if let Some(c) = mason_core::css::color::parse_color_str(value) {
                let argb = match c {
                    mason_core::css::color::CssColor::Argb(v) => v,
                    mason_core::css::color::CssColor::CurrentColor => current_color,
                };
                let buf = engine::style_mut(&el.node());
                let at = StyleKeys::BACKGROUND_COLOR as usize;
                if at + 4 <= buf.len() {
                    buf[at..at + 4].copy_from_slice(&argb.to_le_bytes());
                    el.style_synced(StateKeys::BACKGROUND_COLOR.bits());
                }
            }
        } else if let Some(bg_prop) = background_prop_from_name(prop) {
            if let Some((flags, color)) = crate::ffi::apply_background_prop(el, bg_prop, value) {
                if bg_prop == BgProperty::Shorthand {
                    let argb = if flags & color_flag::SET as u32 == 0 {
                        0
                    } else if flags & color_flag::CURRENT_COLOR as u32 != 0 {
                        current_color
                    } else {
                        color
                    };
                    let buf = engine::style_mut(&el.node());
                    let at = StyleKeys::BACKGROUND_COLOR as usize;
                    if at + 4 <= buf.len() {
                        buf[at..at + 4].copy_from_slice(&argb.to_le_bytes());
                        el.style_synced(StateKeys::BACKGROUND_COLOR.bits());
                    }
                }
            }
        } else if prop.eq_ignore_ascii_case("box-shadow") {
            crate::ffi::apply_box_shadow(el, value, current_color, em, rem);
        } else if prop.eq_ignore_ascii_case("text-shadow") {
            crate::ffi::apply_text_shadow(el, value, current_color, em, rem);
        } else if prop.eq_ignore_ascii_case("filter") {
            crate::ffi::apply_filter(el, value, false, current_color, em, rem);
        } else if prop.eq_ignore_ascii_case("backdrop-filter") {
            crate::ffi::apply_filter(el, value, true, current_color, em, rem);
        } else if prop.eq_ignore_ascii_case("transform") {
            let (w, h) = el.layout_size();
            crate::ffi::apply_transform(el, value, w as f64, h as f64, em, rem);
        }
    }

    fn op_set_input_prop(&self, node_id: u32, prop_id: u16, int_val: u16, str_val: &str) {
        let Some(el) = self.nodes.get(&node_id).and_then(BatchEntry::element) else {
            return;
        };
        match prop_id {
            INPUT_PROP_VALUE => crate::input::set_value(el, str_val),
            INPUT_PROP_PLACEHOLDER => crate::input::set_placeholder(el, str_val),
            INPUT_PROP_DISABLED => el.set_sensitive(int_val == 0),
            INPUT_PROP_READONLY => crate::input::set_read_only(el, int_val != 0),
            INPUT_PROP_SECURE => {
                let kind = if int_val != 0 {
                    crate::controls::PASSWORD
                } else {
                    crate::controls::TEXT
                };
                crate::input::set_kind(el, kind);
            }
            INPUT_PROP_MULTILINE => {}
            INPUT_PROP_MAX_LENGTH => {
                let max_len = if int_val == 0xFFFF { -1 } else { int_val as i32 };
                crate::input::set_int(el, "max", max_len);
            }
            INPUT_PROP_CHECKED => crate::input::set_checked(el, int_val != 0),
            INPUT_PROP_FOCUS => {
                if int_val != 0 {
                    if el.input_state().is_some() {
                        crate::input::focus(el);
                    } else {
                        crate::focus::focus(el);
                    }
                } else {
                    crate::focus::blur(el);
                }
            }
            _ => {}
        }
    }

    fn op_set_event_mask(&mut self, node_id: u32, event_mask: u32) {
        let Some(el) = self.nodes.get(&node_id).and_then(BatchEntry::element).cloned() else {
            return;
        };
        if let Some((prev_mask, _)) = self.event_listeners.get(&node_id) {
            if *prev_mask == event_mask {
                return;
            }
        }
        if let Some((_, old)) = self.event_listeners.remove(&node_id) {
            for (name, id) in old {
                events::remove_listener(&el, name, id);
            }
        }
        if event_mask == 0 {
            return;
        }
        let mut installed = Vec::new();
        for &(bit, names) in &EVENT_MASK_GROUPS {
            if (event_mask & bit) != 0 {
                for &name in names {
                    let id = events::add_listener(&el, name);
                    if id != 0 {
                        installed.push((name, id));
                    }
                }
            }
        }
        self.event_listeners.insert(node_id, (event_mask, installed));
    }

    fn op_set_pseudo_state(&self, node_id: u32, pseudo_mask: u16) {
        let Some(el) = self.nodes.get(&node_id).and_then(BatchEntry::element) else {
            return;
        };
        let Some(id) = el.node_id() else {
            return;
        };
        let (ptr, len) = mason().node_state_data_raw_mut(id);
        if !ptr.is_null() && len >= 5 {
            unsafe {
                let slice = std::slice::from_raw_parts_mut(ptr, len);
                let prev = u16::from_le_bytes([slice[3], slice[4]]);
                if prev != pseudo_mask {
                    let bytes = pseudo_mask.to_le_bytes();
                    slice[3] = bytes[0];
                    slice[4] = bytes[1];
                    mason().mark_dirty(id);
                    el.queue_draw();
                }
            }
        }
    }
}

fn background_prop_from_name(prop: &str) -> Option<BgProperty> {
    if prop.eq_ignore_ascii_case("background") {
        Some(BgProperty::Shorthand)
    } else if prop.eq_ignore_ascii_case("background-image") {
        Some(BgProperty::Image)
    } else if prop.eq_ignore_ascii_case("background-size") {
        Some(BgProperty::Size)
    } else if prop.eq_ignore_ascii_case("background-position") {
        Some(BgProperty::Position)
    } else if prop.eq_ignore_ascii_case("background-repeat") {
        Some(BgProperty::Repeat)
    } else if prop.eq_ignore_ascii_case("background-origin") {
        Some(BgProperty::Origin)
    } else if prop.eq_ignore_ascii_case("background-clip") {
        Some(BgProperty::Clip)
    } else if prop.eq_ignore_ascii_case("background-attachment") {
        Some(BgProperty::Attachment)
    } else {
        None
    }
}
