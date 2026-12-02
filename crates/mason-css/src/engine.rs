//! Incremental CSS cascade engine (`CssEngine`) with rightmost-key rule indexing,
//! targeted class/id/tag invalidation, custom-property inheritance, DOM
//! `querySelector`/`querySelectorAll`, and direct `mason_core::Mason` style sync.

use crate::parser::{
    parse_inline_declarations, parse_stylesheet, Declaration, FontFaceRule, KeyframesRule,
    MediaQuery, StyleRule, Stylesheet,
};
use crate::selector::{
    matches_complex, parse_selector_list, ComplexSelector, MatchElement, PseudoElement,
    PseudoState, RuleBucketKey,
};
use crate::values::ComputedStyle;
use crate::vars::{resolve_vars, CustomProps};
use mason_core::style::StateKeys;
use mason_core::{Id as MasonNodeId, Mason};
use rustc_hash::{FxHashMap, FxHashSet};
use smallvec::SmallVec;
use std::sync::Arc;

/// Stable node identifier within a `CssEngine` (typically matches the host DOM/Mason node ID).
pub type CssNodeId = u64;

/// Result entry returned for each node restyled during `restyle_dirty` / `restyle_tree`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestyledNode {
    pub node_id: CssNodeId,
    pub dirty_state: StateKeys,
}

/// Element metadata stored inside `CssEngine`.
#[derive(Debug, Clone)]
pub struct CssNode {
    pub id: CssNodeId,
    pub mason_id: Option<MasonNodeId>,
    pub tag: String,
    pub element_id: Option<String>,
    pub classes: SmallVec<[String; 6]>,
    pub attrs: FxHashMap<String, String>,
    pub pseudo_state: PseudoState,
    pub parent: Option<CssNodeId>,
    pub children: Vec<CssNodeId>,
    pub inline_decls: Vec<Declaration>,
    pub custom_props: Arc<CustomProps>,
    pub computed: ComputedStyle,
    pub dirty: bool,
}

impl CssNode {
    fn new(id: CssNodeId, tag: &str, mason_id: Option<MasonNodeId>) -> Self {
        Self {
            id,
            mason_id,
            tag: tag.to_ascii_lowercase(),
            element_id: None,
            classes: SmallVec::new(),
            attrs: FxHashMap::default(),
            pseudo_state: PseudoState::empty(),
            parent: None,
            children: Vec::new(),
            inline_decls: Vec::new(),
            custom_props: Arc::new(CustomProps::new()),
            computed: ComputedStyle::with_inherited(16.0, None),
            dirty: true,
        }
    }
}

/// One indexed selector entry pointing back to its rule's declarations & source order.
#[derive(Debug, Clone)]
struct IndexedSelector {
    sheet_order: u32,
    rule_order: u32,
    selector: ComplexSelector,
    declarations: Arc<Vec<Declaration>>,
    media: Arc<Vec<MediaQuery>>,
}

#[derive(Debug, Default)]
struct RuleIndex {
    by_id: FxHashMap<String, Vec<IndexedSelector>>,
    by_class: FxHashMap<String, Vec<IndexedSelector>>,
    by_tag: FxHashMap<String, Vec<IndexedSelector>>,
    universal: Vec<IndexedSelector>,
    pseudo_elements: FxHashMap<PseudoElement, Vec<IndexedSelector>>,
    keyframes: FxHashMap<String, KeyframesRule>,
    font_faces: Vec<FontFaceRule>,
}

impl RuleIndex {
    fn clear(&mut self) {
        self.by_id.clear();
        self.by_class.clear();
        self.by_tag.clear();
        self.universal.clear();
        self.pseudo_elements.clear();
        self.keyframes.clear();
        self.font_faces.clear();
    }

    fn insert_rule(
        &mut self,
        sheet_order: u32,
        rule_order: u32,
        rule: &StyleRule,
    ) {
        let decls = Arc::new(rule.declarations.clone());
        let media = Arc::new(rule.media.clone());
        for sel in &rule.selectors {
            let entry = IndexedSelector {
                sheet_order,
                rule_order,
                selector: sel.clone(),
                declarations: Arc::clone(&decls),
                media: Arc::clone(&media),
            };
            if let Some(pe) = &sel.pseudo_element {
                self.pseudo_elements
                    .entry(pe.clone())
                    .or_default()
                    .push(entry);
                continue;
            }
            match sel.bucket_key() {
                RuleBucketKey::Id(id) => self.by_id.entry(id).or_default().push(entry),
                RuleBucketKey::Class(c) => self.by_class.entry(c).or_default().push(entry),
                RuleBucketKey::Tag(t) => self.by_tag.entry(t).or_default().push(entry),
                RuleBucketKey::Universal => self.universal.push(entry),
            }
        }
    }
}

struct StoredSheet {
    id: String,
    order: u32,
    sheet: Stylesheet,
}

/// Complete CSS Cascade Engine for a Mason document.
pub struct CssEngine {
    nodes: FxHashMap<CssNodeId, CssNode>,
    sheets: Vec<StoredSheet>,
    next_sheet_order: u32,
    index: RuleIndex,
    index_dirty: bool,
    pub is_dark_mode: bool,
    pub viewport_width: f32,
    pub root_font_size: f32,
    pub device_scale: f32,
    empty_vars: Arc<CustomProps>,
}

impl Default for CssEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl CssEngine {
    pub fn new() -> Self {
        Self {
            nodes: FxHashMap::default(),
            sheets: Vec::new(),
            next_sheet_order: 0,
            index: RuleIndex::default(),
            index_dirty: false,
            is_dark_mode: true,
            viewport_width: 1024.0,
            root_font_size: 16.0,
            device_scale: 1.0,
            empty_vars: Arc::new(CustomProps::new()),
        }
    }

    // -----------------------------------------------------------------------
    // Environment configuration
    // -----------------------------------------------------------------------

    pub fn set_color_scheme(&mut self, is_dark: bool) {
        if self.is_dark_mode != is_dark {
            self.is_dark_mode = is_dark;
            self.mark_all_dirty();
        }
    }

    pub fn set_viewport(&mut self, width: f32, device_scale: f32) {
        let changed = (self.viewport_width - width).abs() > f32::EPSILON
            || (self.device_scale - device_scale).abs() > f32::EPSILON;
        self.viewport_width = width;
        if device_scale > 0.0 {
            self.device_scale = device_scale;
        }
        if changed {
            self.mark_all_dirty();
        }
    }

    // -----------------------------------------------------------------------
    // Stylesheet registry (W3C CSSStyleSheet API)
    // -----------------------------------------------------------------------

    /// Add or replace a stylesheet by logical `sheet_id`. Returns the number of
    /// parse errors encountered (0 for valid CSS).
    pub fn set_stylesheet(&mut self, sheet_id: &str, css: &str) -> usize {
        let parsed = parse_stylesheet(css);
        let errs = parsed.parse_errors;
        let old_keys = self
            .sheets
            .iter()
            .find(|s| s.id == sheet_id)
            .map(|s| collect_sheet_bucket_keys(&s.sheet));
        let new_keys = collect_sheet_bucket_keys(&parsed);

        if let Some(existing) = self.sheets.iter_mut().find(|s| s.id == sheet_id) {
            existing.sheet = parsed;
        } else {
            let order = self.next_sheet_order;
            self.next_sheet_order += 1;
            self.sheets.push(StoredSheet {
                id: sheet_id.to_string(),
                order,
                sheet: parsed,
            });
        }
        self.index_dirty = true;

        // Targeted invalidation: only dirty nodes affected by the changed buckets.
        let mut affected = new_keys;
        if let Some(old) = old_keys {
            affected.extend(old);
        }
        self.invalidate_by_buckets(&affected);
        errs
    }

    /// Remove a stylesheet by `sheet_id`.
    pub fn remove_stylesheet(&mut self, sheet_id: &str) -> bool {
        if let Some(pos) = self.sheets.iter().position(|s| s.id == sheet_id) {
            let removed = self.sheets.remove(pos);
            let affected = collect_sheet_bucket_keys(&removed.sheet);
            self.index_dirty = true;
            self.invalidate_by_buckets(&affected);
            true
        } else {
            false
        }
    }

    /// W3C `CSSStyleSheet.insertRule(rule, index)` — creates the sheet if absent.
    pub fn insert_rule(&mut self, sheet_id: &str, rule_css: &str, index: usize) -> Result<usize, String> {
        let parsed = parse_stylesheet(rule_css);
        if parsed.rules.is_empty() && parsed.keyframes.is_empty() && parsed.font_faces.is_empty() {
            return Err("empty or invalid CSS rule".to_string());
        }
        let affected = collect_sheet_bucket_keys(&parsed);
        let stored = if let Some(s) = self.sheets.iter_mut().find(|s| s.id == sheet_id) {
            s
        } else {
            let order = self.next_sheet_order;
            self.next_sheet_order += 1;
            self.sheets.push(StoredSheet {
                id: sheet_id.to_string(),
                order,
                sheet: Stylesheet::default(),
            });
            self.sheets.last_mut().unwrap()
        };

        let insert_at = index.min(stored.sheet.rules.len());
        let mut cursor = insert_at;
        for r in parsed.rules {
            stored.sheet.rules.insert(cursor, r);
            cursor += 1;
        }
        stored.sheet.keyframes.extend(parsed.keyframes);
        stored.sheet.font_faces.extend(parsed.font_faces);
        self.index_dirty = true;
        self.invalidate_by_buckets(&affected);
        Ok(insert_at)
    }

    /// W3C `CSSStyleSheet.deleteRule(index)`.
    pub fn delete_rule(&mut self, sheet_id: &str, index: usize) -> bool {
        if let Some(s) = self.sheets.iter_mut().find(|s| s.id == sheet_id) {
            if index < s.sheet.rules.len() {
                let removed = s.sheet.rules.remove(index);
                let mut keys = FxHashSet::default();
                for sel in &removed.selectors {
                    keys.insert(sel.bucket_key());
                }
                self.index_dirty = true;
                self.invalidate_by_buckets(&keys);
                return true;
            }
        }
        false
    }

    pub fn sheet_rule_count(&self, sheet_id: &str) -> usize {
        self.sheets
            .iter()
            .find(|s| s.id == sheet_id)
            .map(|s| s.sheet.rules.len())
            .unwrap_or(0)
    }

    pub fn total_rule_count(&self) -> usize {
        self.sheets.iter().map(|s| s.sheet.rules.len()).sum()
    }

    pub fn keyframes(&mut self, name: &str) -> Option<&KeyframesRule> {
        self.ensure_index();
        self.index.keyframes.get(name)
    }

    pub fn all_keyframes(&mut self) -> Vec<&KeyframesRule> {
        self.ensure_index();
        self.index.keyframes.values().collect()
    }

    pub fn font_faces(&mut self) -> &[FontFaceRule] {
        self.ensure_index();
        &self.index.font_faces
    }

    // -----------------------------------------------------------------------
    // DOM tree & element metadata management
    // -----------------------------------------------------------------------

    pub fn register_node(&mut self, node_id: CssNodeId, tag: &str, mason_id: Option<MasonNodeId>) {
        self.nodes
            .insert(node_id, CssNode::new(node_id, tag, mason_id));
    }

    pub fn unregister_node(&mut self, node_id: CssNodeId) {
        if let Some(node) = self.nodes.remove(&node_id) {
            if let Some(pid) = node.parent {
                if let Some(p) = self.nodes.get_mut(&pid) {
                    p.children.retain(|&c| c != node_id);
                }
            }
            for cid in node.children {
                if let Some(c) = self.nodes.get_mut(&cid) {
                    c.parent = None;
                }
            }
        }
    }

    pub fn append_child(&mut self, parent_id: CssNodeId, child_id: CssNodeId) {
        self.detach_from_parent(child_id);
        if let Some(child) = self.nodes.get_mut(&child_id) {
            child.parent = Some(parent_id);
        }
        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            parent.children.push(child_id);
        }
        self.mark_subtree_dirty(child_id);
    }

    pub fn insert_before(
        &mut self,
        parent_id: CssNodeId,
        child_id: CssNodeId,
        before_id: Option<CssNodeId>,
    ) {
        self.detach_from_parent(child_id);
        if let Some(child) = self.nodes.get_mut(&child_id) {
            child.parent = Some(parent_id);
        }
        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            if let Some(bid) = before_id {
                if let Some(pos) = parent.children.iter().position(|&c| c == bid) {
                    parent.children.insert(pos, child_id);
                } else {
                    parent.children.push(child_id);
                }
            } else {
                parent.children.push(child_id);
            }
        }
        self.mark_subtree_dirty(child_id);
    }

    pub fn remove_child(&mut self, parent_id: CssNodeId, child_id: CssNodeId) {
        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            parent.children.retain(|&c| c != child_id);
        }
        if let Some(child) = self.nodes.get_mut(&child_id) {
            if child.parent == Some(parent_id) {
                child.parent = None;
            }
        }
    }

    fn detach_from_parent(&mut self, child_id: CssNodeId) {
        let old_parent = self.nodes.get(&child_id).and_then(|n| n.parent);
        if let Some(pid) = old_parent {
            if let Some(p) = self.nodes.get_mut(&pid) {
                p.children.retain(|&c| c != child_id);
            }
        }
    }

    pub fn set_id(&mut self, node_id: CssNodeId, element_id: Option<&str>) {
        if let Some(n) = self.nodes.get_mut(&node_id) {
            let next = element_id.filter(|s| !s.is_empty()).map(|s| s.to_string());
            if n.element_id != next {
                n.element_id = next;
                self.mark_subtree_dirty(node_id);
            }
        }
    }

    pub fn set_classes(&mut self, node_id: CssNodeId, class_list: &str) {
        let next: SmallVec<[String; 6]> = class_list
            .split_ascii_whitespace()
            .map(|s| s.to_string())
            .collect();
        if let Some(n) = self.nodes.get_mut(&node_id) {
            if n.classes != next {
                n.classes = next;
                self.mark_subtree_dirty(node_id);
            }
        }
    }

    pub fn add_class(&mut self, node_id: CssNodeId, class_name: &str) {
        let mut changed = false;
        if let Some(n) = self.nodes.get_mut(&node_id) {
            if !class_name.is_empty() && !n.classes.iter().any(|c| c == class_name) {
                n.classes.push(class_name.to_string());
                changed = true;
            }
        }
        if changed {
            self.mark_subtree_dirty(node_id);
        }
    }

    pub fn remove_class(&mut self, node_id: CssNodeId, class_name: &str) {
        let mut changed = false;
        if let Some(n) = self.nodes.get_mut(&node_id) {
            let before = n.classes.len();
            n.classes.retain(|c| c != class_name);
            changed = n.classes.len() != before;
        }
        if changed {
            self.mark_subtree_dirty(node_id);
        }
    }

    pub fn set_attribute(&mut self, node_id: CssNodeId, name: &str, value: &str) {
        let lower = name.to_ascii_lowercase();
        if lower == "id" {
            self.set_id(node_id, Some(value));
            return;
        }
        if lower == "class" {
            self.set_classes(node_id, value);
            return;
        }
        if lower == "style" {
            self.set_inline_style(node_id, value);
            return;
        }
        let mut changed = false;
        if let Some(n) = self.nodes.get_mut(&node_id) {
            if n.attrs.get(&lower).map(|s| s.as_str()) != Some(value) {
                n.attrs.insert(lower, value.to_string());
                changed = true;
            }
        }
        if changed {
            self.mark_subtree_dirty(node_id);
        }
    }

    pub fn remove_attribute(&mut self, node_id: CssNodeId, name: &str) {
        let lower = name.to_ascii_lowercase();
        if lower == "id" {
            self.set_id(node_id, None);
            return;
        }
        if lower == "class" {
            self.set_classes(node_id, "");
            return;
        }
        if lower == "style" {
            self.set_inline_style(node_id, "");
            return;
        }
        let mut changed = false;
        if let Some(n) = self.nodes.get_mut(&node_id) {
            changed = n.attrs.remove(&lower).is_some();
        }
        if changed {
            self.mark_subtree_dirty(node_id);
        }
    }

    pub fn set_pseudo_state(&mut self, node_id: CssNodeId, state: PseudoState) {
        let mut changed = false;
        if let Some(n) = self.nodes.get_mut(&node_id) {
            if n.pseudo_state != state {
                n.pseudo_state = state;
                changed = true;
            }
        }
        if changed {
            self.mark_subtree_dirty(node_id);
        }
    }

    pub fn set_inline_style(&mut self, node_id: CssNodeId, css_text: &str) {
        let decls = parse_inline_declarations(css_text);
        let mut has_custom = false;
        if let Some(n) = self.nodes.get_mut(&node_id) {
            has_custom = decls.iter().any(|d| d.is_custom)
                || n.inline_decls.iter().any(|d| d.is_custom)
                || decls.iter().any(|d| d.property == "color" || d.property == "font-size");
            n.inline_decls = decls;
            n.dirty = true;
        }
        if has_custom {
            self.mark_subtree_dirty(node_id);
        }
    }

    pub fn set_inline_property(&mut self, node_id: CssNodeId, property: &str, value: &str) {
        let is_custom = property.starts_with("--");
        let prop = if is_custom {
            property.to_string()
        } else {
            property.to_ascii_lowercase()
        };
        let mut prop_inherits = is_custom || prop == "color" || prop == "font-size";
        if let Some(n) = self.nodes.get_mut(&node_id) {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                n.inline_decls.retain(|d| d.property != prop);
            } else if let Some(existing) = n.inline_decls.iter_mut().find(|d| d.property == prop) {
                existing.value = trimmed.to_string();
                existing.important = false;
            } else {
                n.inline_decls.push(Declaration {
                    property: prop,
                    value: trimmed.to_string(),
                    important: false,
                    is_custom,
                });
            }
            n.dirty = true;
        } else {
            prop_inherits = false;
        }
        if prop_inherits {
            self.mark_subtree_dirty(node_id);
        }
    }

    pub fn node(&self, node_id: CssNodeId) -> Option<&CssNode> {
        self.nodes.get(&node_id)
    }

    pub fn computed_property(&self, node_id: CssNodeId, property: &str) -> Option<&str> {
        let n = self.nodes.get(&node_id)?;
        if property.starts_with("--") {
            return n.custom_props.get(property);
        }
        let lower = property.to_ascii_lowercase();
        n.computed.properties.get(&lower).map(|s| s.as_str())
    }

    // -----------------------------------------------------------------------
    // Invalidation
    // -----------------------------------------------------------------------

    fn mark_all_dirty(&mut self) {
        for n in self.nodes.values_mut() {
            n.dirty = true;
        }
    }

    fn mark_subtree_dirty(&mut self, root: CssNodeId) {
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            if let Some(n) = self.nodes.get_mut(&id) {
                n.dirty = true;
                stack.extend_from_slice(&n.children);
            }
        }
    }

    fn invalidate_by_buckets(&mut self, keys: &FxHashSet<RuleBucketKey>) {
        if keys.is_empty() {
            return;
        }
        if keys.contains(&RuleBucketKey::Universal) {
            self.mark_all_dirty();
            return;
        }
        let mut to_dirty = Vec::new();
        for n in self.nodes.values() {
            let mut hit = false;
            if let Some(eid) = &n.element_id {
                if keys.contains(&RuleBucketKey::Id(eid.clone())) {
                    hit = true;
                }
            }
            if !hit {
                for c in &n.classes {
                    if keys.contains(&RuleBucketKey::Class(c.clone())) {
                        hit = true;
                        break;
                    }
                }
            }
            if !hit && keys.contains(&RuleBucketKey::Tag(n.tag.clone())) {
                hit = true;
            }
            if hit {
                to_dirty.push(n.id);
            }
        }
        for id in to_dirty {
            self.mark_subtree_dirty(id);
        }
    }

    fn ensure_index(&mut self) {
        if !self.index_dirty {
            return;
        }
        self.index.clear();
        for stored in &self.sheets {
            for (r_idx, rule) in stored.sheet.rules.iter().enumerate() {
                self.index.insert_rule(stored.order, r_idx as u32, rule);
            }
            for kf in &stored.sheet.keyframes {
                self.index.keyframes.insert(kf.name.clone(), kf.clone());
            }
            self.index.font_faces.extend(stored.sheet.font_faces.iter().cloned());
        }
        self.index_dirty = false;
    }

    // -----------------------------------------------------------------------
    // Cascade & StyleArena sync
    // -----------------------------------------------------------------------

    /// Restyle all dirty nodes in the subtree rooted at `root_id`, inheriting
    /// `--*` custom properties, `font-size`, and `color` top-down, and writing
    /// resolved styles directly into `mason` (when provided).
    pub fn restyle_subtree(
        &mut self,
        root_id: CssNodeId,
        mut mason: Option<&mut Mason>,
    ) -> Vec<RestyledNode> {
        self.ensure_index();
        let mut results = Vec::new();
        self.restyle_walk(root_id, false, &mut mason, &mut results);
        results
    }

    fn restyle_walk(
        &mut self,
        node_id: CssNodeId,
        force_descendants: bool,
        mason: &mut Option<&mut Mason>,
        results: &mut Vec<RestyledNode>,
    ) {
        let Some((is_dirty, parent_id, children_snapshot)) = self
            .nodes
            .get(&node_id)
            .map(|n| (n.dirty, n.parent, n.children.clone()))
        else {
            return;
        };

        let mut propagate_to_children = force_descendants;

        if is_dirty || force_descendants {
            let (parent_vars, parent_font_size, parent_color) = parent_id
                .and_then(|pid| self.nodes.get(&pid))
                .map(|p| {
                    (
                        Arc::clone(&p.custom_props),
                        p.computed.font_size,
                        p.computed.color,
                    )
                })
                .unwrap_or_else(|| (Arc::clone(&self.empty_vars), self.root_font_size, None));

            let (new_vars, mut computed, mason_id) =
                self.compute_node_style(node_id, &parent_vars, parent_font_size, parent_color);

            let dirty_state = if let (Some(m), Some(mid)) = (mason.as_deref_mut(), mason_id) {
                let mut mask = StateKeys::empty();
                let root_fs = self.root_font_size;
                let scale = self.device_scale;
                m.with_style_mut(mid, |style| {
                    mask = computed.apply_to_mason_style(Some(style), root_fs, scale);
                });
                mask
            } else {
                computed.apply_to_mason_style(None, self.root_font_size, self.device_scale)
            };

            if let Some(n) = self.nodes.get_mut(&node_id) {
                if !Arc::ptr_eq(&n.custom_props, &new_vars) && *n.custom_props != *new_vars {
                    propagate_to_children = true;
                }
                if (n.computed.font_size - computed.font_size).abs() > f32::EPSILON
                    || n.computed.color != computed.color
                {
                    propagate_to_children = true;
                }
                n.custom_props = new_vars;
                n.computed = computed;
                n.dirty = false;
            }

            results.push(RestyledNode {
                node_id,
                dirty_state,
            });
        }

        for child_id in children_snapshot {
            self.restyle_walk(child_id, propagate_to_children, mason, results);
        }
    }

    fn compute_node_style<'a>(
        &'a self,
        node_id: CssNodeId,
        parent_vars: &Arc<CustomProps>,
        parent_font_size: f32,
        parent_color: Option<u32>,
    ) -> (Arc<CustomProps>, ComputedStyle, Option<MasonNodeId>) {
        let dom = DomView { nodes: &self.nodes };
        let node = &self.nodes[&node_id];
        let mason_id = node.mason_id;

        // 1. Collect candidate rules from ONLY the node's rightmost index buckets.
        //    Tuple: (important, origin_inline, specificity, sheet_order, rule_order, decl_idx, decl)
        //    origin: 0 = stylesheet, 1 = inline
        let mut matched: SmallVec<[(bool, u8, u64, u32, u32, usize, &Declaration); 32]> =
            SmallVec::new();

        let is_dark = self.is_dark_mode;
        let vw = self.viewport_width;
        let mut test_bucket = |bucket: &'a [IndexedSelector]| {
            for entry in bucket {
                if !entry.media.is_empty()
                    && !entry.media.iter().all(|mq| mq.matches(is_dark, vw))
                {
                    continue;
                }
                if matches_complex(&dom, node_id, &entry.selector) {
                    let spec = entry.selector.specificity.packed();
                    for (di, decl) in entry.declarations.iter().enumerate() {
                        matched.push((
                            decl.important,
                            0,
                            spec,
                            entry.sheet_order,
                            entry.rule_order,
                            di,
                            decl,
                        ));
                    }
                }
            }
        };

        if let Some(eid) = &node.element_id {
            if let Some(b) = self.index.by_id.get(eid) {
                test_bucket(b);
            }
        }
        for cls in &node.classes {
            if let Some(b) = self.index.by_class.get(cls) {
                test_bucket(b);
            }
        }
        if let Some(b) = self.index.by_tag.get(&node.tag) {
            test_bucket(b);
        }
        if !self.index.universal.is_empty() {
            test_bucket(&self.index.universal);
        }

        // Inline style declarations (higher origin than author rules).
        for (di, decl) in node.inline_decls.iter().enumerate() {
            matched.push((decl.important, 1, u64::MAX, u32::MAX, u32::MAX, di, decl));
        }

        // 2. Sort ascending by cascade priority so later writes overwrite earlier ones.
        matched.sort_unstable_by_key(|&(imp, origin, spec, so, ro, di, _)| {
            (imp, origin, spec, so, ro, di)
        });

        // 3. Separate custom property overrides (`--*`) from standard properties.
        let mut custom_overrides: SmallVec<[(String, String); 4]> = SmallVec::new();
        let mut raw_props: FxHashMap<&str, &str> = FxHashMap::default();
        for (_, _, _, _, _, _, decl) in &matched {
            if decl.is_custom {
                custom_overrides.push((decl.property.clone(), decl.value.clone()));
            } else {
                raw_props.insert(decl.property.as_str(), decl.value.as_str());
            }
        }

        // 4. Inherit `--*` custom properties (zero allocation when element declares none).
        let vars = CustomProps::inherit_with(parent_vars, custom_overrides.into_iter());

        // 5. Resolve `var(--name, fallback)` on winning declarations.
        let mut computed = ComputedStyle::with_inherited(parent_font_size, parent_color);
        for (prop, raw_val) in raw_props {
            let resolved = resolve_vars(raw_val, &vars);
            let trimmed = resolved.trim();
            if !trimmed.is_empty() {
                computed
                    .properties
                    .insert(prop.to_string(), trimmed.to_string());
            }
        }

        (vars, computed, mason_id)
    }

    /// Compute resolved style for a pseudo-element (e.g. `::before` or `::after`) on `node_id`.
    pub fn compute_pseudo_element_style(
        &mut self,
        node_id: CssNodeId,
        pseudo: &PseudoElement,
    ) -> Option<ComputedStyle> {
        self.ensure_index();
        let bucket = self.index.pseudo_elements.get(pseudo)?;
        let node = self.nodes.get(&node_id)?;
        let dom = DomView { nodes: &self.nodes };

        let mut matched: SmallVec<[(bool, u64, u32, u32, usize, &Declaration); 16]> =
            SmallVec::new();
        for entry in bucket {
            if !entry.media.is_empty()
                && !entry
                    .media
                    .iter()
                    .all(|mq| mq.matches(self.is_dark_mode, self.viewport_width))
            {
                continue;
            }
            if matches_complex(&dom, node_id, &entry.selector) {
                let spec = entry.selector.specificity.packed();
                for (di, decl) in entry.declarations.iter().enumerate() {
                    matched.push((
                        decl.important,
                        spec,
                        entry.sheet_order,
                        entry.rule_order,
                        di,
                        decl,
                    ));
                }
            }
        }
        if matched.is_empty() {
            return None;
        }
        matched.sort_unstable_by_key(|&(imp, spec, so, ro, di, _)| (imp, spec, so, ro, di));
        let mut computed = ComputedStyle::with_inherited(node.computed.font_size, node.computed.color);
        for (_, _, _, _, _, decl) in matched {
            if !decl.is_custom {
                let resolved = resolve_vars(&decl.value, &node.custom_props);
                if !resolved.trim().is_empty() {
                    computed
                        .properties
                        .insert(decl.property.clone(), resolved.trim().to_string());
                }
            }
        }
        computed.apply_to_mason_style(None, self.root_font_size, self.device_scale);
        Some(computed)
    }

    // -----------------------------------------------------------------------
    // W3C `querySelector` / `querySelectorAll`
    // -----------------------------------------------------------------------

    pub fn query_selector(
        &self,
        root_id: CssNodeId,
        selector_str: &str,
    ) -> Result<Option<CssNodeId>, String> {
        let selectors = parse_selector_list(selector_str)?;
        let dom = DomView { nodes: &self.nodes };
        Ok(query_first_dfs(&dom, root_id, &selectors, true))
    }

    pub fn query_selector_all(
        &self,
        root_id: CssNodeId,
        selector_str: &str,
    ) -> Result<Vec<CssNodeId>, String> {
        let selectors = parse_selector_list(selector_str)?;
        let dom = DomView { nodes: &self.nodes };
        let mut out = Vec::new();
        query_all_dfs(&dom, root_id, &selectors, true, &mut out);
        Ok(out)
    }

    pub fn matches_selector(
        &self,
        node_id: CssNodeId,
        selector_str: &str,
    ) -> Result<bool, String> {
        if !self.nodes.contains_key(&node_id) {
            return Ok(false);
        }
        let selectors = parse_selector_list(selector_str)?;
        let dom = DomView { nodes: &self.nodes };
        Ok(selectors.iter().any(|s| matches_complex(&dom, node_id, s)))
    }
}

fn query_first_dfs(
    dom: &DomView<'_>,
    node_id: CssNodeId,
    selectors: &[ComplexSelector],
    is_root: bool,
) -> Option<CssNodeId> {
    if !is_root && selectors.iter().any(|s| matches_complex(dom, node_id, s)) {
        return Some(node_id);
    }
    for &child in dom.children(node_id) {
        if let Some(found) = query_first_dfs(dom, child, selectors, false) {
            return Some(found);
        }
    }
    None
}

fn query_all_dfs(
    dom: &DomView<'_>,
    node_id: CssNodeId,
    selectors: &[ComplexSelector],
    is_root: bool,
    out: &mut Vec<CssNodeId>,
) {
    if !is_root && selectors.iter().any(|s| matches_complex(dom, node_id, s)) {
        out.push(node_id);
    }
    for &child in dom.children(node_id) {
        query_all_dfs(dom, child, selectors, false, out);
    }
}

fn collect_sheet_bucket_keys(sheet: &Stylesheet) -> FxHashSet<RuleBucketKey> {
    let mut keys = FxHashSet::default();
    for rule in &sheet.rules {
        for sel in &rule.selectors {
            keys.insert(sel.bucket_key());
        }
    }
    keys
}

struct DomView<'a> {
    nodes: &'a FxHashMap<CssNodeId, CssNode>,
}

impl<'a> MatchElement for DomView<'a> {
    type Id = CssNodeId;

    #[inline]
    fn tag_name(&self, id: Self::Id) -> &str {
        self.nodes.get(&id).map(|n| n.tag.as_str()).unwrap_or("")
    }

    #[inline]
    fn element_id(&self, id: Self::Id) -> Option<&str> {
        self.nodes.get(&id).and_then(|n| n.element_id.as_deref())
    }

    #[inline]
    fn has_class(&self, id: Self::Id, class: &str) -> bool {
        self.nodes
            .get(&id)
            .map(|n| n.classes.iter().any(|c| c == class))
            .unwrap_or(false)
    }

    #[inline]
    fn attribute(&self, id: Self::Id, name: &str) -> Option<&str> {
        let n = self.nodes.get(&id)?;
        if name.eq_ignore_ascii_case("id") {
            return n.element_id.as_deref();
        }
        n.attrs.get(&name.to_ascii_lowercase()).map(|s| s.as_str())
    }

    #[inline]
    fn pseudo_state(&self, id: Self::Id) -> PseudoState {
        self.nodes
            .get(&id)
            .map(|n| n.pseudo_state)
            .unwrap_or_default()
    }

    #[inline]
    fn parent(&self, id: Self::Id) -> Option<Self::Id> {
        self.nodes.get(&id).and_then(|n| n.parent)
    }

    fn prev_element_sibling(&self, id: Self::Id) -> Option<Self::Id> {
        let pid = self.parent(id)?;
        let parent = self.nodes.get(&pid)?;
        let pos = parent.children.iter().position(|&c| c == id)?;
        if pos > 0 {
            Some(parent.children[pos - 1])
        } else {
            None
        }
    }

    #[inline]
    fn has_children(&self, id: Self::Id) -> bool {
        self.nodes
            .get(&id)
            .map(|n| !n.children.is_empty())
            .unwrap_or(false)
    }

    #[inline]
    fn children(&self, id: Self::Id) -> &[Self::Id] {
        self.nodes
            .get(&id)
            .map(|n| n.children.as_slice())
            .unwrap_or(&[])
    }

    fn child_index_and_count(&self, id: Self::Id) -> (i32, i32) {
        let Some(pid) = self.parent(id) else {
            return (1, 1);
        };
        let Some(parent) = self.nodes.get(&pid) else {
            return (1, 1);
        };
        let total = parent.children.len() as i32;
        let idx = parent
            .children
            .iter()
            .position(|&c| c == id)
            .map(|i| (i + 1) as i32)
            .unwrap_or(0);
        (idx, total)
    }

    fn type_index_and_count(&self, id: Self::Id) -> (i32, i32) {
        let tag = self.tag_name(id);
        let Some(pid) = self.parent(id) else {
            return (1, 1);
        };
        let Some(parent) = self.nodes.get(&pid) else {
            return (1, 1);
        };
        let mut idx = 0i32;
        let mut total = 0i32;
        for &cid in &parent.children {
            if self.tag_name(cid) == tag {
                total += 1;
                if cid == id {
                    idx = total;
                }
            }
        }
        (idx, total)
    }
}
