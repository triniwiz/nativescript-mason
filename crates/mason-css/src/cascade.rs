//! Cascade resolution, top-down custom-property / font-size / color inheritance,
//! 920-byte StyleArena baseline capture & reset, and pseudo-element style computation.

use crate::dom::{CssNodeId, DomView};
use crate::engine::CssEngine;
use crate::index::IndexedSelector;
use crate::layer::{cascade_layer_key, UNLAYERED_RANK};
use crate::parser::Declaration;
use crate::selector::{matches_complex, PseudoElement};
use crate::values::{reset_grid_properties, ComputedStyle};
use crate::vars::{resolve_vars, CustomProps};
use mason_core::style::StateKeys;
use mason_core::{Id as MasonNodeId, Mason};
use rustc_hash::FxHashSet;
use smallvec::SmallVec;
use std::sync::Arc;

/// Cascade sort entry for a matched declaration on an element.
type MatchedDecl<'a> = (bool, u8, u32, u64, u32, u32, usize, &'a Declaration);

/// Cascade sort entry for a matched declaration on a pseudo-element.
type MatchedPseudoDecl<'a> = (bool, u32, u64, u32, u32, usize, &'a Declaration);

/// Result entry returned for each node restyled during `restyle_subtree`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestyledNode {
    pub node_id: CssNodeId,
    pub dirty_state: StateKeys,
}

impl CssEngine {
    /// Restyle all dirty nodes in the subtree rooted at `root_id`, inheriting
    /// `--*` custom properties, `font-size`, and `color` top-down, resetting
    /// stale style slots back to each node's baseline before re-applying, and
    /// writing resolved styles directly into `mason` (when provided).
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
        let Some((is_dirty, subtree_dirty, parent_id, children_snapshot)) = self
            .nodes
            .get(&node_id)
            .map(|n| (n.dirty, n.subtree_dirty, n.parent, n.children.clone()))
        else {
            return;
        };

        // Fast-path O(1) prune for clean subtrees!
        if !is_dirty && !subtree_dirty && !force_descendants {
            return;
        }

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

            let Some((new_vars, mut computed, mason_id)) =
                self.compute_node_style(node_id, &parent_vars, parent_font_size, parent_color)
            else {
                return;
            };

            let (prev_baseline, has_written, had_grid, prev_state) = self
                .nodes
                .get(&node_id)
                .map(|n| {
                    (
                        n.baseline_buf.clone(),
                        n.has_written_style,
                        n.had_grid_styles,
                        n.last_applied_state,
                    )
                })
                .unwrap_or((None, false, false, StateKeys::empty()));

            let viewport = (self.viewport_width, self.viewport_height);
            let root_fs = self.root_font_size;
            let scale = self.device_scale;

            let mut captured_baseline = prev_baseline;
            let mut next_has_written = has_written;
            let mut next_had_grid = false;
            let applied_state;

            if let (Some(m), Some(mid)) = (mason.as_deref_mut(), mason_id) {
                let mut mask = StateKeys::empty();
                let mut touched_grid = false;
                let default_baseline = &mut self.default_baseline;
                let will_write = !computed.ordered_declarations.is_empty();

                if will_write || has_written {
                    m.with_style_mut(mid, |style| {
                        // 1. Capture pristine baseline snapshot before the very first CSS write.
                        if captured_baseline.is_none() {
                            let shared = match default_baseline {
                                Some(def) if style.matches_snapshot_without_refcount(def) => {
                                    Arc::clone(def)
                                }
                                Some(_) => Arc::new(style.snapshot_without_refcount()),
                                None => {
                                    let arc = Arc::new(style.snapshot_without_refcount());
                                    *default_baseline = Some(Arc::clone(&arc));
                                    arc
                                }
                            };
                            captured_baseline = Some(shared);
                        }

                        // 2. Restore baseline before re-applying so removed rules/pseudos never leave stale bytes.
                        if has_written {
                            if let Some(base) = captured_baseline.as_deref() {
                                style.reset_from_snapshot(base);
                            }
                            if had_grid {
                                reset_grid_properties(style);
                            }
                        }

                        // 3. Apply freshly cascaded declarations (stylesheet + inline overrides).
                        if will_write {
                            let (bits, g) = computed.apply_to_mason_style_with_viewport(
                                Some(style),
                                viewport,
                                root_fs,
                                scale,
                            );
                            mask = bits;
                            touched_grid = g;
                            next_has_written = true;
                        } else {
                            next_has_written = false;
                        }
                    });
                }
                applied_state = mask;
                next_had_grid = touched_grid;
            } else {
                applied_state = computed
                    .apply_to_mason_style_with_viewport(None, viewport, root_fs, scale)
                    .0;
            }

            // Union previous applied state so host views know which cleared slots changed.
            let dirty_state = applied_state | prev_state;
            computed.dirty_state = dirty_state;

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
                n.baseline_buf = captured_baseline;
                n.has_written_style = next_has_written;
                n.had_grid_styles = next_had_grid;
                n.last_applied_state = applied_state;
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

        if let Some(n) = self.nodes.get_mut(&node_id) {
            n.subtree_dirty = false;
        }
    }

    fn compute_node_style<'a>(
        &'a self,
        node_id: CssNodeId,
        parent_vars: &Arc<CustomProps>,
        parent_font_size: f32,
        parent_color: Option<u32>,
    ) -> Option<(Arc<CustomProps>, ComputedStyle, Option<MasonNodeId>)> {
        let dom = DomView { nodes: &self.nodes };
        let node = self.nodes.get(&node_id)?;
        let mason_id = node.mason_id;

        // 1. Collect candidate rules from ONLY the node's rightmost index buckets.
        //    Tuple: (important, origin_inline, layer_key, specificity, sheet_order, rule_order, decl_idx, decl)
        //    origin: 0 = author stylesheet, 1 = inline style
        let mut matched: SmallVec<[MatchedDecl<'a>; 32]> = SmallVec::new();

        let env = self.media_env();
        let mut test_bucket = |bucket: &'a [IndexedSelector]| {
            for entry in bucket {
                if !entry.media.is_empty() && !entry.media.iter().all(|mql| mql.matches(&env)) {
                    continue;
                }
                if matches_complex(&dom, node_id, &entry.selector) {
                    let spec = entry.selector.specificity.packed();
                    for (di, decl) in entry.declarations.iter().enumerate() {
                        matched.push((
                            decl.important,
                            0,
                            cascade_layer_key(entry.layer_rank, decl.important),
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
        if let Some(b) = self.index.by_tag.get(&node.normalized_tag) {
            test_bucket(b);
        }
        if !self.index.universal.is_empty() {
            test_bucket(&self.index.universal);
        }

        // Inline style declarations (outside layers; beat all author rules at same importance).
        for (di, decl) in node.inline_decls.iter().enumerate() {
            matched.push((
                decl.important,
                1,
                UNLAYERED_RANK,
                u64::MAX,
                u32::MAX,
                u32::MAX,
                di,
                decl,
            ));
        }

        // 2. Sort ascending by Cascade Level 5 priority so later entries win.
        if matched.len() > 1 {
            matched.sort_unstable_by_key(|&(imp, origin, layer_key, spec, so, ro, di, _)| {
                (imp, origin, layer_key, spec, so, ro, di)
            });
        }

        // 3. Separate custom property overrides (`--*`) and deduplicate standard properties
        //    while preserving exact ascending cascade order for shorthand/longhand resolution.
        let mut custom_overrides: SmallVec<[(String, String); 4]> = SmallVec::new();
        for &(_, _, _, _, _, _, _, decl) in &matched {
            if decl.is_custom {
                custom_overrides.push((decl.property.clone(), decl.value.clone()));
            }
        }
        let winning = deduplicate_winning(matched.iter().rev().map(|m| m.7));

        // 4. Inherit `--*` custom properties (zero allocation when element declares none).
        let vars = CustomProps::inherit_with(parent_vars, custom_overrides.into_iter());

        // 5. Resolve `var(--name, fallback)` on winning declarations in cascade order.
        let mut computed = ComputedStyle::with_inherited(parent_font_size, parent_color);
        populate_computed_declarations(&mut computed, &winning, &vars);

        Some((vars, computed, mason_id))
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
        let env = self.media_env();

        let mut matched: SmallVec<[MatchedPseudoDecl<'_>; 16]> = SmallVec::new();
        for entry in bucket {
            if !entry.media.is_empty() && !entry.media.iter().all(|mql| mql.matches(&env)) {
                continue;
            }
            if matches_complex(&dom, node_id, &entry.selector) {
                let spec = entry.selector.specificity.packed();
                for (di, decl) in entry.declarations.iter().enumerate() {
                    matched.push((
                        decl.important,
                        cascade_layer_key(entry.layer_rank, decl.important),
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
        matched.sort_unstable_by_key(|&(imp, lk, spec, so, ro, di, _)| (imp, lk, spec, so, ro, di));

        let winning = deduplicate_winning(matched.iter().rev().map(|m| m.6));
        let mut computed =
            ComputedStyle::with_inherited(node.computed.font_size, node.computed.color);
        populate_computed_declarations(&mut computed, &winning, &node.custom_props);
        computed.apply_to_mason_style_with_viewport(
            None,
            (self.viewport_width, self.viewport_height),
            self.root_font_size,
            self.device_scale,
        );
        Some(computed)
    }
}

fn deduplicate_winning<'a>(
    rev_decls: impl ExactSizeIterator<Item = &'a Declaration>,
) -> SmallVec<[(&'a str, &'a str); 16]> {
    let mut winning: SmallVec<[(&'a str, &'a str); 16]> = SmallVec::new();
    if rev_decls.len() <= 8 {
        for decl in rev_decls {
            if !decl.is_custom && !winning.iter().any(|&(p, _)| p == decl.property.as_str()) {
                winning.push((decl.property.as_str(), decl.value.as_str()));
            }
        }
    } else {
        let mut seen: FxHashSet<&'a str> = FxHashSet::default();
        for decl in rev_decls {
            if !decl.is_custom && seen.insert(decl.property.as_str()) {
                winning.push((decl.property.as_str(), decl.value.as_str()));
            }
        }
    }
    winning.reverse();
    winning
}

fn populate_computed_declarations(
    computed: &mut ComputedStyle,
    winning: &[(&str, &str)],
    vars: &CustomProps,
) {
    if winning.is_empty() {
        return;
    }
    computed.properties.reserve(winning.len());
    computed.ordered_declarations.reserve(winning.len());
    for &(prop, raw_val) in winning {
        let resolved = resolve_vars(raw_val, vars);
        let trimmed = resolved.trim();
        if !trimmed.is_empty() {
            let k = prop.to_string();
            let v = trimmed.to_string();
            computed.properties.insert(k.clone(), v.clone());
            computed.ordered_declarations.push((k, v));
        }
    }
}
