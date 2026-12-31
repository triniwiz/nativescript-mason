//! Incremental CSS cascade engine (`CssEngine`): environment configuration,
//! stylesheet registry, DOM tree & metadata mutations, O(1) ancestor/sibling
//! combinator dirty pruning, and W3C `querySelector` / `querySelectorAll`.

use crate::dom::{query_all_dfs, query_first_dfs, CssNode, CssNodeId, DomView};
use crate::index::{MutationFlags, RuleIndex, StoredSheet};
use crate::media::{MediaEnv, MediaType};
use crate::parser::{
    parse_inline_declarations, parse_stylesheet, Declaration, FontFaceRule, KeyframesRule,
    Stylesheet,
};
use crate::selector::{matches_complex, parse_selector_list, PseudoState, RuleBucketKey};
use crate::vars::CustomProps;
use mason_core::style::arena::STYLE_BUFFER_SIZE;
use mason_core::Id as MasonNodeId;
use rustc_hash::{FxHashMap, FxHashSet};
use smallvec::SmallVec;
use std::sync::Arc;

/// Complete CSS Cascade Engine for a Mason document.
pub struct CssEngine {
    pub(crate) nodes: FxHashMap<CssNodeId, CssNode>,
    sheets: Vec<StoredSheet>,
    next_sheet_order: u32,
    pub(crate) index: RuleIndex,
    index_dirty: bool,
    pub is_dark_mode: bool,
    pub reduced_motion: bool,
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub root_font_size: f32,
    pub device_scale: f32,
    pub media_type: MediaType,
    pub(crate) empty_vars: Arc<CustomProps>,
    pub(crate) default_baseline: Option<Arc<[u8; STYLE_BUFFER_SIZE]>>,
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
            reduced_motion: false,
            viewport_width: 1024.0,
            viewport_height: 768.0,
            root_font_size: 16.0,
            device_scale: 1.0,
            media_type: MediaType::Screen,
            empty_vars: Arc::new(CustomProps::new()),
            default_baseline: None,
        }
    }

    // -----------------------------------------------------------------------
    // Environment configuration (Media Queries Level 4)
    // -----------------------------------------------------------------------

    pub fn media_env(&self) -> MediaEnv {
        MediaEnv {
            viewport_width: self.viewport_width,
            viewport_height: self.viewport_height,
            root_font_size: self.root_font_size,
            device_scale: self.device_scale,
            is_dark: self.is_dark_mode,
            reduced_motion: self.reduced_motion,
            media_type: self.media_type,
        }
    }

    fn on_env_changed(&mut self) {
        if self.index.has_media_gated_layers {
            self.index_dirty = true;
        }
        self.mark_all_dirty();
    }

    pub fn set_color_scheme(&mut self, is_dark: bool) {
        if self.is_dark_mode != is_dark {
            self.is_dark_mode = is_dark;
            self.on_env_changed();
        }
    }

    pub fn set_reduced_motion(&mut self, reduced: bool) {
        if self.reduced_motion != reduced {
            self.reduced_motion = reduced;
            self.on_env_changed();
        }
    }

    pub fn set_media_type(&mut self, media_type: MediaType) {
        if self.media_type != media_type {
            self.media_type = media_type;
            self.on_env_changed();
        }
    }

    pub fn set_root_font_size(&mut self, root_font_size: f32) {
        if root_font_size > 0.0 && (self.root_font_size - root_font_size).abs() > f32::EPSILON {
            self.root_font_size = root_font_size;
            self.on_env_changed();
        }
    }

    pub fn set_viewport(&mut self, width: f32, device_scale: f32) {
        self.set_viewport_size(width, self.viewport_height, device_scale);
    }

    pub fn set_viewport_size(&mut self, width: f32, height: f32, device_scale: f32) {
        let next_scale = if device_scale > 0.0 {
            device_scale
        } else {
            self.device_scale
        };
        let changed = (self.viewport_width - width).abs() > f32::EPSILON
            || (self.viewport_height - height).abs() > f32::EPSILON
            || (self.device_scale - next_scale).abs() > f32::EPSILON;
        self.viewport_width = width;
        self.viewport_height = height;
        self.device_scale = next_scale;
        if changed {
            self.on_env_changed();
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
        let old_info = self
            .sheets
            .iter()
            .find(|s| s.id == sheet_id)
            .map(|s| (collect_sheet_bucket_keys(&s.sheet), !s.sheet.layer_decls.is_empty()));
        let new_has_layers = !parsed.layer_decls.is_empty();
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

        let old_has_layers = old_info.as_ref().is_some_and(|(_, has)| *has);
        if new_has_layers || old_has_layers {
            self.mark_all_dirty();
        } else {
            let mut affected = new_keys;
            if let Some((old, _)) = old_info {
                affected.extend(old);
            }
            self.invalidate_by_buckets(&affected);
        }
        errs
    }

    /// Remove a stylesheet by `sheet_id`.
    pub fn remove_stylesheet(&mut self, sheet_id: &str) -> bool {
        if let Some(pos) = self.sheets.iter().position(|s| s.id == sheet_id) {
            let removed = self.sheets.remove(pos);
            self.index_dirty = true;
            if !removed.sheet.layer_decls.is_empty() {
                self.mark_all_dirty();
            } else {
                let affected = collect_sheet_bucket_keys(&removed.sheet);
                self.invalidate_by_buckets(&affected);
            }
            true
        } else {
            false
        }
    }

    /// W3C `CSSStyleSheet.insertRule(rule, index)` — creates the sheet if absent.
    pub fn insert_rule(
        &mut self,
        sheet_id: &str,
        rule_css: &str,
        index: usize,
    ) -> Result<usize, String> {
        let parsed = parse_stylesheet(rule_css);
        if parsed.rules.is_empty()
            && parsed.layer_decls.is_empty()
            && parsed.keyframes.is_empty()
            && parsed.font_faces.is_empty()
        {
            return Err("empty or invalid CSS rule".to_string());
        }
        let has_layers = !parsed.layer_decls.is_empty();
        let affected = collect_sheet_bucket_keys(&parsed);

        let sheet_idx = if let Some(pos) = self.sheets.iter().position(|s| s.id == sheet_id) {
            pos
        } else {
            let order = self.next_sheet_order;
            self.next_sheet_order += 1;
            self.sheets.push(StoredSheet {
                id: sheet_id.to_string(),
                order,
                sheet: Stylesheet::default(),
            });
            self.sheets.len() - 1
        };

        let stored = &mut self.sheets[sheet_idx];
        let insert_at = index.min(stored.sheet.rules.len());
        let added_rules = parsed.rules.len();
        for (cursor, r) in (insert_at..).zip(parsed.rules) {
            stored.sheet.rules.insert(cursor, r);
        }
        if !parsed.layer_decls.is_empty() || added_rules > 0 {
            let decl_pos = stored
                .sheet
                .layer_decls
                .iter()
                .position(|d| d.rule_pos >= insert_at)
                .unwrap_or(stored.sheet.layer_decls.len());
            for existing in &mut stored.sheet.layer_decls[decl_pos..] {
                existing.rule_pos += added_rules;
            }
            let shifted = parsed.layer_decls.into_iter().map(|mut ld| {
                ld.rule_pos += insert_at;
                ld
            });
            stored
                .sheet
                .layer_decls
                .splice(decl_pos..decl_pos, shifted);
        }
        stored.sheet.keyframes.extend(parsed.keyframes);
        stored.sheet.font_faces.extend(parsed.font_faces);
        self.index_dirty = true;
        if has_layers {
            self.mark_all_dirty();
        } else {
            self.invalidate_by_buckets(&affected);
        }
        Ok(insert_at)
    }

    /// W3C `CSSStyleSheet.deleteRule(index)`.
    pub fn delete_rule(&mut self, sheet_id: &str, index: usize) -> bool {
        if let Some(s) = self.sheets.iter_mut().find(|s| s.id == sheet_id) {
            if index < s.sheet.rules.len() {
                let removed = s.sheet.rules.remove(index);
                for ld in &mut s.sheet.layer_decls {
                    if ld.rule_pos > index {
                        ld.rule_pos -= 1;
                    }
                }
                let mut keys = FxHashSet::default();
                for sel in &removed.selectors {
                    keys.insert(sel.bucket_key());
                }
                self.index_dirty = true;
                if !removed.layer.is_empty() {
                    self.mark_all_dirty();
                } else {
                    self.invalidate_by_buckets(&keys);
                }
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
    // DOM tree & element metadata management (with O(1) dirty pruning)
    // -----------------------------------------------------------------------

    pub fn register_node(&mut self, node_id: CssNodeId, tag: &str, mason_id: Option<MasonNodeId>) {
        self.nodes
            .insert(node_id, CssNode::new(node_id, tag, mason_id));
    }

    fn would_create_cycle(&self, parent_id: CssNodeId, child_id: CssNodeId) -> bool {
        let mut cur = Some(parent_id);
        while let Some(id) = cur {
            if id == child_id {
                return true;
            }
            cur = self.nodes.get(&id).and_then(|n| n.parent);
        }
        false
    }

    pub fn unregister_node(&mut self, node_id: CssNodeId) {
        self.ensure_index();
        if let Some(node) = self.nodes.remove(&node_id) {
            if let Some(pid) = node.parent {
                let old_pos = self.nodes.get_mut(&pid).and_then(|p| {
                    let pos = p.children.iter().position(|&c| c == node_id)?;
                    p.children.remove(pos);
                    Some(pos)
                });
                if let Some(pos) = old_pos {
                    self.invalidate_parent_mutation(pid, pos, true);
                }
            }
            for cid in node.children {
                if let Some(c) = self.nodes.get_mut(&cid) {
                    c.parent = None;
                }
                self.mark_subtree_dirty(cid);
            }
        }
    }

    pub fn append_child(&mut self, parent_id: CssNodeId, child_id: CssNodeId) {
        self.insert_before(parent_id, child_id, None);
    }

    pub fn insert_before(
        &mut self,
        parent_id: CssNodeId,
        child_id: CssNodeId,
        before_id: Option<CssNodeId>,
    ) {
        if self.would_create_cycle(parent_id, child_id) {
            return;
        }
        self.ensure_index();
        self.detach_from_parent(child_id);
        if let Some(child) = self.nodes.get_mut(&child_id) {
            child.parent = Some(parent_id);
        }
        let inserted_pos = self.nodes.get_mut(&parent_id).map(|parent| {
            let pos = before_id
                .and_then(|bid| parent.children.iter().position(|&c| c == bid))
                .unwrap_or(parent.children.len());
            parent.children.insert(pos, child_id);
            pos
        });
        self.mark_subtree_dirty(child_id);
        if let Some(pos) = inserted_pos {
            self.invalidate_parent_mutation(parent_id, pos, false);
        }
    }

    pub fn remove_child(&mut self, parent_id: CssNodeId, child_id: CssNodeId) {
        self.ensure_index();
        let old_pos = self.nodes.get_mut(&parent_id).and_then(|parent| {
            let pos = parent.children.iter().position(|&c| c == child_id)?;
            parent.children.remove(pos);
            Some(pos)
        });
        if let Some(child) = self.nodes.get_mut(&child_id) {
            if child.parent == Some(parent_id) {
                child.parent = None;
            }
        }
        if let Some(pos) = old_pos {
            self.invalidate_parent_mutation(parent_id, pos, true);
        }
    }

    fn detach_from_parent(&mut self, child_id: CssNodeId) {
        let old_parent = self.nodes.get(&child_id).and_then(|n| n.parent);
        if let Some(pid) = old_parent {
            let old_pos = self.nodes.get_mut(&pid).and_then(|p| {
                let pos = p.children.iter().position(|&c| c == child_id)?;
                p.children.remove(pos);
                Some(pos)
            });
            if let Some(pos) = old_pos {
                self.invalidate_parent_mutation(pid, pos, true);
            }
        }
    }

    pub fn set_id(&mut self, node_id: CssNodeId, element_id: Option<&str>) {
        let next = element_id.filter(|s| !s.is_empty()).map(|s| s.to_string());
        let old = match self.nodes.get_mut(&node_id) {
            Some(n) if n.element_id != next => std::mem::replace(&mut n.element_id, next.clone()),
            _ => return,
        };
        self.ensure_index();
        let mut flags = self.index.combinators.flags_for_attr("id");
        if let Some(id) = old.as_deref() {
            flags = flags.or(self.index.combinators.flags_for_id(id));
        }
        if let Some(id) = next.as_deref() {
            flags = flags.or(self.index.combinators.flags_for_id(id));
        }
        self.invalidate_for_mutation(node_id, flags);
    }

    pub fn set_classes(&mut self, node_id: CssNodeId, class_list: &str) {
        let next: SmallVec<[String; 6]> = class_list
            .split_ascii_whitespace()
            .map(|s| s.to_string())
            .collect();
        let next_attr = if class_list.is_empty() {
            None
        } else {
            Some(class_list.to_string())
        };
        let old = match self.nodes.get_mut(&node_id) {
            Some(n) if n.classes != next || n.class_attr != next_attr => {
                n.class_attr = next_attr;
                std::mem::replace(&mut n.classes, next.clone())
            }
            _ => return,
        };
        self.ensure_index();
        let mut flags = self.index.combinators.flags_for_attr("class");
        for c in old
            .iter()
            .filter(|c| !next.contains(c))
            .chain(next.iter().filter(|c| !old.contains(c)))
        {
            flags = flags.or(self.index.combinators.flags_for_class(c));
        }
        self.invalidate_for_mutation(node_id, flags);
    }

    fn invalidate_class_change(&mut self, node_id: CssNodeId, class_name: &str) {
        self.ensure_index();
        let flags = self
            .index
            .combinators
            .flags_for_class(class_name)
            .or(self.index.combinators.flags_for_attr("class"));
        self.invalidate_for_mutation(node_id, flags);
    }

    pub fn add_class(&mut self, node_id: CssNodeId, class_name: &str) {
        if class_name.is_empty() {
            return;
        }
        let mut changed = false;
        if let Some(n) = self.nodes.get_mut(&node_id) {
            if !n.classes.iter().any(|c| c == class_name) {
                n.classes.push(class_name.to_string());
                n.class_attr = Some(n.classes.join(" "));
                changed = true;
            }
        }
        if changed {
            self.invalidate_class_change(node_id, class_name);
        }
    }

    pub fn remove_class(&mut self, node_id: CssNodeId, class_name: &str) {
        let mut changed = false;
        if let Some(n) = self.nodes.get_mut(&node_id) {
            let before = n.classes.len();
            n.classes.retain(|c| c != class_name);
            changed = n.classes.len() != before;
            if changed {
                n.class_attr = (!n.classes.is_empty()).then(|| n.classes.join(" "));
            }
        }
        if changed {
            self.invalidate_class_change(node_id, class_name);
        }
    }

    pub fn set_attribute(&mut self, node_id: CssNodeId, name: &str, value: &str) {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "id" => return self.set_id(node_id, Some(value)),
            "class" => return self.set_classes(node_id, value),
            "style" => return self.set_inline_style(node_id, value),
            _ => {}
        }
        let changed = self.nodes.get_mut(&node_id).is_some_and(|n| {
            if n.attrs.get(&lower).map(|s| s.as_str()) != Some(value) {
                n.attrs.insert(lower.clone(), value.to_string());
                true
            } else {
                false
            }
        });
        if changed {
            self.ensure_index();
            let flags = self.index.combinators.flags_for_attr(&lower);
            self.invalidate_for_mutation(node_id, flags);
        }
    }

    pub fn remove_attribute(&mut self, node_id: CssNodeId, name: &str) {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "id" => return self.set_id(node_id, None),
            "class" => return self.set_classes(node_id, ""),
            "style" => return self.set_inline_style(node_id, ""),
            _ => {}
        }
        if self.nodes.get_mut(&node_id).is_some_and(|n| n.attrs.remove(&lower).is_some()) {
            self.ensure_index();
            let flags = self.index.combinators.flags_for_attr(&lower);
            self.invalidate_for_mutation(node_id, flags);
        }
    }

    pub fn set_pseudo_state(&mut self, node_id: CssNodeId, state: PseudoState) {
        let delta = match self.nodes.get_mut(&node_id) {
            Some(n) if n.pseudo_state != state => {
                let d = n.pseudo_state ^ state;
                n.pseudo_state = state;
                d
            }
            _ => return,
        };
        self.ensure_index();
        let flags = self.index.combinators.flags_for_pseudo(delta);
        self.invalidate_for_mutation(node_id, flags);
    }

    pub fn set_inline_style(&mut self, node_id: CssNodeId, css_text: &str) {
        let decls = parse_inline_declarations(css_text);
        let inherits = |d: &Declaration| d.is_custom || d.property == "color" || d.property == "font-size";
        let mut has_inherited = false;
        if let Some(n) = self.nodes.get_mut(&node_id) {
            has_inherited = decls.iter().any(inherits) || n.inline_decls.iter().any(inherits);
            n.inline_decls = decls;
            n.style_attr = (!css_text.trim().is_empty()).then(|| css_text.to_string());
        }
        self.ensure_index();
        let mut flags = self.index.combinators.flags_for_attr("style");
        flags.ancestor |= has_inherited;
        self.invalidate_for_mutation(node_id, flags);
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
            n.style_attr = if n.inline_decls.is_empty() {
                None
            } else {
                Some(
                    n.inline_decls
                        .iter()
                        .map(|d| format!("{}: {}", d.property, d.value))
                        .collect::<Vec<_>>()
                        .join("; "),
                )
            };
        } else {
            prop_inherits = false;
        }
        self.ensure_index();
        let mut flags = self.index.combinators.flags_for_attr("style");
        flags.ancestor |= prop_inherits;
        self.invalidate_for_mutation(node_id, flags);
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
    // Invalidation (O(1) ancestor/sibling combinator dirty pruning)
    // -----------------------------------------------------------------------

    fn invalidate_for_mutation(&mut self, node_id: CssNodeId, flags: MutationFlags) {
        if flags.ancestor {
            self.mark_subtree_dirty(node_id);
        } else {
            self.mark_node_dirty(node_id);
        }
        if flags.sibling {
            self.mark_following_siblings_dirty(
                node_id,
                self.index.combinators.sibling_propagates_to_subtree,
            );
        }
        if flags.has {
            self.invalidate_has_dependents(node_id);
        }
    }

    fn invalidate_has_nodes(&mut self, nodes: &[CssNodeId]) {
        let prop_sub = self.index.combinators.has_propagates_to_subtree;
        let prop_sib = self.index.combinators.has_propagates_to_siblings;
        let sib_sub = self.index.combinators.sibling_propagates_to_subtree;
        for &sid in nodes {
            self.mark_dirty_opt_subtree(sid, prop_sub);
            if prop_sib {
                self.mark_following_siblings_dirty(sid, sib_sub);
            }
        }
    }

    fn invalidate_parent_mutation(&mut self, parent_id: CssNodeId, child_pos: usize, is_removal: bool) {
        if self.index.combinators.has_structural_pseudos {
            self.mark_subtree_dirty(parent_id);
        }
        if self.index.combinators.has_any_sibling {
            let start = if is_removal { child_pos } else { child_pos + 1 };
            let following: Vec<CssNodeId> = self
                .nodes
                .get(&parent_id)
                .map(|p| p.children.get(start..).unwrap_or(&[]).to_vec())
                .unwrap_or_default();
            let subtree = self.index.combinators.sibling_propagates_to_subtree;
            for sid in following {
                self.mark_dirty_opt_subtree(sid, subtree);
            }
        }
        if self.index.combinators.has_any_has {
            self.invalidate_has_from(parent_id);
            if self.index.combinators.has_sibling_has {
                let preceding: Vec<CssNodeId> = self
                    .nodes
                    .get(&parent_id)
                    .map(|p| p.children.get(..child_pos.min(p.children.len())).unwrap_or(&[]).to_vec())
                    .unwrap_or_default();
                self.invalidate_has_nodes(&preceding);
            }
        }
    }

    fn invalidate_has_dependents(&mut self, node_id: CssNodeId) {
        if let Some(pid) = self.nodes.get(&node_id).and_then(|n| n.parent) {
            self.invalidate_has_from(pid);
        }
        if self.index.combinators.has_sibling_has {
            let preceding: Vec<CssNodeId> = self
                .nodes
                .get(&node_id)
                .and_then(|n| n.parent)
                .and_then(|pid| self.nodes.get(&pid))
                .and_then(|p| {
                    let pos = p.children.iter().position(|&c| c == node_id)?;
                    Some(p.children[..pos].to_vec())
                })
                .unwrap_or_default();
            self.invalidate_has_nodes(&preceding);
        }
    }

    fn invalidate_has_from(&mut self, start_id: CssNodeId) {
        let prop_sub = self.index.combinators.has_propagates_to_subtree;
        let prop_sib = self.index.combinators.has_propagates_to_siblings;
        let sib_sub = self.index.combinators.sibling_propagates_to_subtree;
        let mut cur = Some(start_id);
        while let Some(id) = cur {
            let next_parent = self.nodes.get(&id).and_then(|n| n.parent);
            self.mark_dirty_opt_subtree(id, prop_sub);
            if prop_sib {
                self.mark_following_siblings_dirty(id, sib_sub);
            }
            cur = next_parent;
        }
    }

    #[inline]
    fn mark_dirty_opt_subtree(&mut self, node_id: CssNodeId, subtree: bool) {
        if subtree {
            self.mark_subtree_dirty(node_id);
        } else {
            self.mark_node_dirty(node_id);
        }
    }

    fn propagate_subtree_dirty_up(&mut self, start_parent: Option<CssNodeId>) {
        let mut cur = start_parent;
        while let Some(pid) = cur {
            let Some(p) = self.nodes.get_mut(&pid) else {
                break;
            };
            if p.subtree_dirty {
                break;
            }
            p.subtree_dirty = true;
            cur = p.parent;
        }
    }

    fn mark_node_dirty(&mut self, node_id: CssNodeId) {
        let parent = if let Some(n) = self.nodes.get_mut(&node_id) {
            n.dirty = true;
            n.subtree_dirty = true;
            n.parent
        } else {
            return;
        };
        self.propagate_subtree_dirty_up(parent);
    }

    fn mark_all_dirty(&mut self) {
        for n in self.nodes.values_mut() {
            n.dirty = true;
            n.subtree_dirty = true;
        }
    }

    fn mark_subtree_dirty(&mut self, root: CssNodeId) {
        let parent = self.nodes.get(&root).and_then(|n| n.parent);
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            if let Some(n) = self.nodes.get_mut(&id) {
                n.dirty = true;
                n.subtree_dirty = true;
                stack.extend_from_slice(&n.children);
            }
        }
        self.propagate_subtree_dirty_up(parent);
    }

    fn mark_following_siblings_dirty(&mut self, node_id: CssNodeId, subtree: bool) {
        let Some(pid) = self.nodes.get(&node_id).and_then(|n| n.parent) else {
            return;
        };
        let following: Vec<CssNodeId> = match self.nodes.get(&pid) {
            Some(parent) => match parent.children.iter().position(|&c| c == node_id) {
                Some(pos) => parent.children[pos + 1..].to_vec(),
                None => return,
            },
            None => return,
        };
        for sid in following {
            self.mark_dirty_opt_subtree(sid, subtree);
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
            if !hit && keys.contains(&RuleBucketKey::Tag(n.normalized_tag.clone())) {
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

    pub(crate) fn ensure_index(&mut self) {
        if !self.index_dirty {
            return;
        }
        let env = self.media_env();
        self.index.rebuild(&self.sheets, &env);
        self.index_dirty = false;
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

fn collect_sheet_bucket_keys(sheet: &Stylesheet) -> FxHashSet<RuleBucketKey> {
    let mut keys = FxHashSet::default();
    for rule in &sheet.rules {
        for sel in &rule.selectors {
            keys.insert(sel.bucket_key());
        }
    }
    keys
}
