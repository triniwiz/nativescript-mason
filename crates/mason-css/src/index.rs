//! Rightmost-key rule index, Cascade Level 5 layer ranking table, and
//! ancestor/sibling combinator dependency tracking for O(1) dirty pruning.

use crate::layer::{scope_layer_path, LayerPath, LayerRegistry, UNLAYERED_RANK};
use crate::media::{MediaEnv, MediaQueryList};
use crate::parser::{Declaration, FontFaceRule, KeyframesRule, StyleRule, Stylesheet};
use crate::selector::{
    Combinator, ComplexSelector, CompoundSelector, PseudoClass, PseudoElement, PseudoState,
    RuleBucketKey, SimpleSelector,
};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

/// Which invalidation paths a DOM metadata mutation triggers.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct MutationFlags {
    pub ancestor: bool,
    pub sibling: bool,
    pub has: bool,
}

impl MutationFlags {
    #[inline]
    pub fn or(self, other: Self) -> Self {
        Self {
            ancestor: self.ancestor || other.ancestor,
            sibling: self.sibling || other.sibling,
            has: self.has || other.has,
        }
    }
}

/// Feature buckets collected for one combinator relationship (ancestor, sibling, or `:has()`).
#[derive(Debug, Default, Clone)]
pub(crate) struct FeatureSet {
    pub pseudos: PseudoState,
    pub classes: FxHashSet<String>,
    pub ids: FxHashSet<String>,
    pub attrs: FxHashSet<String>,
    pub tags: FxHashSet<String>,
}

impl FeatureSet {
    pub fn clear(&mut self) {
        self.pseudos = PseudoState::empty();
        self.classes.clear();
        self.ids.clear();
        self.attrs.clear();
        self.tags.clear();
    }
}

/// Collected features from non-rightmost compounds used for O(1) dirty pruning.
#[derive(Debug, Default, Clone)]
pub(crate) struct CombinatorDeps {
    pub ancestor: FeatureSet,
    pub sibling: FeatureSet,
    pub has: FeatureSet,
    /// True if any selector uses `+` or `~` combinators.
    pub has_any_sibling: bool,
    /// True if any selector combines a sibling combinator (`+`/`~`) with a later
    /// descendant/child combinator (e.g. `.a:hover + .b .c`), meaning a sibling
    /// invalidation must dirty that sibling's subtree too.
    pub sibling_propagates_to_subtree: bool,
    /// True if any selector contains `:has(...)`.
    pub has_any_has: bool,
    /// True if any `:has(...)` uses a leading `+` or `~` sibling combinator.
    pub has_sibling_has: bool,
    /// True if a compound containing `:has(...)` precedes a descendant/child combinator.
    pub has_propagates_to_subtree: bool,
    /// True if a compound containing `:has(...)` precedes a sibling combinator.
    pub has_propagates_to_siblings: bool,
    pub has_structural_pseudos: bool,
}

impl CombinatorDeps {
    pub fn clear(&mut self) {
        self.ancestor.clear();
        self.sibling.clear();
        self.has.clear();
        self.has_any_sibling = false;
        self.sibling_propagates_to_subtree = false;
        self.has_any_has = false;
        self.has_sibling_has = false;
        self.has_propagates_to_subtree = false;
        self.has_propagates_to_siblings = false;
        self.has_structural_pseudos = false;
    }

    #[inline]
    pub fn flags_for_id(&self, id: &str) -> MutationFlags {
        MutationFlags {
            ancestor: self.ancestor.ids.contains(id),
            sibling: self.sibling.ids.contains(id),
            has: self.has.ids.contains(id),
        }
    }

    #[inline]
    pub fn flags_for_class(&self, cls: &str) -> MutationFlags {
        MutationFlags {
            ancestor: self.ancestor.classes.contains(cls),
            sibling: self.sibling.classes.contains(cls),
            has: self.has.classes.contains(cls),
        }
    }

    #[inline]
    pub fn flags_for_attr(&self, attr: &str) -> MutationFlags {
        MutationFlags {
            ancestor: self.ancestor.attrs.contains(attr),
            sibling: self.sibling.attrs.contains(attr),
            has: self.has.attrs.contains(attr),
        }
    }

    #[inline]
    pub fn flags_for_pseudo(&self, delta: PseudoState) -> MutationFlags {
        MutationFlags {
            ancestor: delta.intersects(self.ancestor.pseudos),
            sibling: delta.intersects(self.sibling.pseudos),
            has: delta.intersects(self.has.pseudos),
        }
    }

    /// Record ancestor, sibling, and `:has()` dependencies from `selector`.
    pub fn record_selector(&mut self, selector: &ComplexSelector) {
        self.scan_compound_for_has_and_structural(&selector.head);
        for (_, comp) in &selector.tail {
            self.scan_compound_for_has_and_structural(comp);
        }

        if selector.tail.is_empty() {
            return;
        }

        let n_combs = selector.tail.len();
        for idx in 0..n_combs {
            let compound = if idx == 0 {
                &selector.head
            } else {
                &selector.tail[idx - 1].1
            };
            let comb = selector.tail[idx].0;
            if compound_contains_has(compound) {
                for &(c, _) in &selector.tail[idx..] {
                    match c {
                        Combinator::Descendant | Combinator::Child => {
                            self.has_propagates_to_subtree = true;
                        }
                        Combinator::NextSibling | Combinator::SubsequentSibling => {
                            self.has_propagates_to_siblings = true;
                        }
                    }
                }
            }
            match comb {
                Combinator::Descendant | Combinator::Child => {
                    collect_compound_features(compound, &mut self.ancestor);
                }
                Combinator::NextSibling | Combinator::SubsequentSibling => {
                    self.has_any_sibling = true;
                    collect_compound_features(compound, &mut self.sibling);
                    if selector.tail[idx + 1..]
                        .iter()
                        .any(|(c, _)| matches!(c, Combinator::Descendant | Combinator::Child))
                    {
                        self.sibling_propagates_to_subtree = true;
                    }
                }
            }
        }
    }

    fn scan_compound_for_has_and_structural(&mut self, compound: &CompoundSelector) {
        for simple in &compound.simples {
            if let SimpleSelector::PseudoClass(pc) = simple {
                match pc {
                    PseudoClass::Empty
                    | PseudoClass::FirstChild
                    | PseudoClass::LastChild
                    | PseudoClass::OnlyChild
                    | PseudoClass::FirstOfType
                    | PseudoClass::LastOfType
                    | PseudoClass::OnlyOfType
                    | PseudoClass::NthChild(_)
                    | PseudoClass::NthLastChild(_) => {
                        self.has_structural_pseudos = true;
                    }
                    PseudoClass::Not(list) | PseudoClass::Is(list) | PseudoClass::Where(list) => {
                        for sub in list {
                            self.record_selector(sub);
                        }
                    }
                    PseudoClass::Has(rels) => {
                        self.has_any_has = true;
                        for rel in rels {
                            if matches!(
                                rel.leading,
                                Combinator::NextSibling | Combinator::SubsequentSibling
                            ) {
                                self.has_sibling_has = true;
                            }
                            collect_complex_features(&rel.selector, &mut self.has);
                            self.scan_compound_for_has_and_structural(&rel.selector.head);
                            for (_, comp) in &rel.selector.tail {
                                self.scan_compound_for_has_and_structural(comp);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

fn compound_contains_has(compound: &CompoundSelector) -> bool {
    compound.simples.iter().any(|simple| match simple {
        SimpleSelector::PseudoClass(PseudoClass::Has(_)) => true,
        SimpleSelector::PseudoClass(
            PseudoClass::Not(list) | PseudoClass::Is(list) | PseudoClass::Where(list),
        ) => list.iter().any(|sel| {
            compound_contains_has(&sel.head)
                || sel.tail.iter().any(|(_, c)| compound_contains_has(c))
        }),
        _ => false,
    })
}

fn collect_complex_features(sel: &ComplexSelector, set: &mut FeatureSet) {
    collect_compound_features(&sel.head, set);
    for (_, comp) in &sel.tail {
        collect_compound_features(comp, set);
    }
}

fn collect_compound_features(compound: &CompoundSelector, set: &mut FeatureSet) {
    for simple in &compound.simples {
        match simple {
            SimpleSelector::Class(c) => {
                set.classes.insert(c.clone());
            }
            SimpleSelector::Id(id) => {
                set.ids.insert(id.clone());
            }
            SimpleSelector::Tag(tag) => {
                set.tags.insert(tag.clone());
            }
            SimpleSelector::Attribute { name, .. } => {
                set.attrs.insert(name.clone());
            }
            SimpleSelector::PseudoClass(pc) => match pc {
                PseudoClass::Hover => set.pseudos |= PseudoState::HOVER,
                PseudoClass::Focus => set.pseudos |= PseudoState::FOCUS,
                PseudoClass::FocusWithin => {
                    set.pseudos |= PseudoState::FOCUS_WITHIN | PseudoState::FOCUS;
                }
                PseudoClass::FocusVisible => set.pseudos |= PseudoState::FOCUS_VISIBLE,
                PseudoClass::Active => set.pseudos |= PseudoState::ACTIVE,
                PseudoClass::Disabled | PseudoClass::Enabled => {
                    set.pseudos |= PseudoState::DISABLED;
                    set.attrs.insert("disabled".to_string());
                }
                PseudoClass::Checked => set.pseudos |= PseudoState::CHECKED,
                PseudoClass::ReadOnly => set.pseudos |= PseudoState::READ_ONLY,
                PseudoClass::PlaceholderShown => set.pseudos |= PseudoState::PLACEHOLDER_SHOWN,
                PseudoClass::Link => set.pseudos |= PseudoState::LINK,
                PseudoClass::Visited => set.pseudos |= PseudoState::VISITED,
                PseudoClass::Not(list) | PseudoClass::Is(list) | PseudoClass::Where(list) => {
                    for sub in list {
                        collect_complex_features(sub, set);
                    }
                }
                PseudoClass::Has(rels) => {
                    for rel in rels {
                        collect_complex_features(&rel.selector, set);
                    }
                }
                _ => {}
            },
            SimpleSelector::Universal | SimpleSelector::NestingParent => {}
        }
    }
}

/// One indexed selector entry pointing back to its rule's declarations, media queries,
/// source order, and precomputed Cascade Level 5 layer rank.
#[derive(Debug, Clone)]
pub(crate) struct IndexedSelector {
    pub sheet_order: u32,
    pub rule_order: u32,
    pub layer_rank: u32,
    pub selector: ComplexSelector,
    pub declarations: Arc<Vec<Declaration>>,
    pub media: Arc<Vec<MediaQueryList>>,
}

/// Stored stylesheet entry in document order.
pub(crate) struct StoredSheet {
    pub id: String,
    pub order: u32,
    pub sheet: Stylesheet,
}

/// Compiled rule lookup index rebuilt lazily after stylesheet mutations.
#[derive(Debug, Default)]
pub(crate) struct RuleIndex {
    pub by_id: FxHashMap<String, Vec<IndexedSelector>>,
    pub by_class: FxHashMap<String, Vec<IndexedSelector>>,
    pub by_tag: FxHashMap<String, Vec<IndexedSelector>>,
    pub universal: Vec<IndexedSelector>,
    pub pseudo_elements: FxHashMap<PseudoElement, Vec<IndexedSelector>>,
    pub keyframes: FxHashMap<String, KeyframesRule>,
    pub font_faces: Vec<FontFaceRule>,
    pub combinators: CombinatorDeps,
    pub layer_ranks: FxHashMap<LayerPath, u32>,
    pub has_media_gated_layers: bool,
}

impl RuleIndex {
    pub fn clear(&mut self) {
        self.by_id.clear();
        self.by_class.clear();
        self.by_tag.clear();
        self.universal.clear();
        self.pseudo_elements.clear();
        self.keyframes.clear();
        self.font_faces.clear();
        self.combinators.clear();
        self.layer_ranks.clear();
        self.has_media_gated_layers = false;
    }

    /// Rebuild the entire index from `sheets` (in document sheet order),
    /// computing global Cascade Level 5 post-order layer ranks (gating `@layer`
    /// inside `@media` against `env`) and combinator dirty-pruning tables.
    pub fn rebuild(&mut self, sheets: &[StoredSheet], env: &MediaEnv) {
        self.clear();

        // 1. Register all declared layers in exact document order across all stylesheets,
        //    gating declarations inside `@media` blocks so non-matching `@media` cannot
        //    declare global layer order.
        let mut registry = LayerRegistry::new();
        for stored in sheets {
            let decls = &stored.sheet.layer_decls;
            let mut di = 0usize;
            for (r_idx, rule) in stored.sheet.rules.iter().enumerate() {
                while di < decls.len() && decls[di].rule_pos <= r_idx {
                    let ld = &decls[di];
                    di += 1;
                    if !ld.media.is_empty() {
                        self.has_media_gated_layers = true;
                        if !ld.media.iter().all(|mql| mql.matches(env)) {
                            continue;
                        }
                    }
                    let scoped = scope_layer_path(stored.order, &ld.path);
                    registry.register(&scoped);
                }
                if !rule.layer.is_empty() {
                    if !rule.media.is_empty() {
                        self.has_media_gated_layers = true;
                        if !rule.media.iter().all(|mql| mql.matches(env)) {
                            continue;
                        }
                    }
                    let scoped = scope_layer_path(stored.order, &rule.layer);
                    registry.register(&scoped);
                }
            }
            while di < decls.len() {
                let ld = &decls[di];
                di += 1;
                if !ld.media.is_empty() {
                    self.has_media_gated_layers = true;
                    if !ld.media.iter().all(|mql| mql.matches(env)) {
                        continue;
                    }
                }
                let scoped = scope_layer_path(stored.order, &ld.path);
                registry.register(&scoped);
            }
        }
        self.layer_ranks = registry.compute_ranks();

        // 2. Insert all rules into rightmost-key buckets + combinator dependency sets.
        for stored in sheets {
            for (r_idx, rule) in stored.sheet.rules.iter().enumerate() {
                let layer_rank = if rule.layer.is_empty() {
                    UNLAYERED_RANK
                } else {
                    let scoped = scope_layer_path(stored.order, &rule.layer);
                    self.layer_ranks
                        .get(&scoped)
                        .copied()
                        .unwrap_or(UNLAYERED_RANK)
                };
                self.insert_rule(stored.order, r_idx as u32, layer_rank, rule);
            }
            for kf in &stored.sheet.keyframes {
                self.keyframes.insert(kf.name.clone(), kf.clone());
            }
            self.font_faces
                .extend(stored.sheet.font_faces.iter().cloned());
        }
    }

    fn insert_rule(
        &mut self,
        sheet_order: u32,
        rule_order: u32,
        layer_rank: u32,
        rule: &StyleRule,
    ) {
        let decls = Arc::new(rule.declarations.clone());
        let media = Arc::new(rule.media.clone());
        for sel in &rule.selectors {
            self.combinators.record_selector(sel);
            let entry = IndexedSelector {
                sheet_order,
                rule_order,
                layer_rank,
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
