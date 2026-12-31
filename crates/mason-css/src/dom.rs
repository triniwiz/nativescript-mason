//! DOM node storage (`CssNode`), read-only `MatchElement` adapter (`DomView`),
//! and DFS `querySelector` / `querySelectorAll` traversal helpers.

use crate::parser::Declaration;
use crate::selector::{
    matches_complex, normalize_tag_name, ComplexSelector, MatchElement, PseudoState,
};
use crate::values::ComputedStyle;
use crate::vars::CustomProps;
use mason_core::style::arena::STYLE_BUFFER_SIZE;
use mason_core::style::StateKeys;
use mason_core::Id as MasonNodeId;
use rustc_hash::FxHashMap;
use smallvec::SmallVec;
use std::sync::Arc;

/// Stable node identifier within a `CssEngine` (typically matches the host DOM/Mason node ID).
pub type CssNodeId = u64;

/// Element metadata stored inside `CssEngine`.
#[derive(Debug, Clone)]
pub struct CssNode {
    pub id: CssNodeId,
    pub mason_id: Option<MasonNodeId>,
    pub tag: String,
    pub(crate) normalized_tag: String,
    pub element_id: Option<String>,
    pub classes: SmallVec<[String; 6]>,
    pub(crate) class_attr: Option<String>,
    pub(crate) style_attr: Option<String>,
    pub attrs: FxHashMap<String, String>,
    pub pseudo_state: PseudoState,
    pub parent: Option<CssNodeId>,
    pub children: Vec<CssNodeId>,
    pub inline_decls: Vec<Declaration>,
    pub custom_props: Arc<CustomProps>,
    pub computed: ComputedStyle,
    pub dirty: bool,
    pub(crate) subtree_dirty: bool,
    /// Pristine 920-byte StyleArena baseline captured before first CSS write (shared via Arc when default).
    pub(crate) baseline_buf: Option<Arc<[u8; STYLE_BUFFER_SIZE]>>,
    /// True once CSS has written to this node's Mason Style buffer (triggers baseline reset on subsequent restyles).
    pub(crate) has_written_style: bool,
    /// True if the previous restyle wrote non-buffer CSS Grid fields onto `mason_core::Style`.
    pub(crate) had_grid_styles: bool,
    /// `StateKeys` written on the previous restyle, unioned into `dirty_state` when properties are cleared.
    pub(crate) last_applied_state: StateKeys,
}

impl CssNode {
    pub(crate) fn new(id: CssNodeId, tag: &str, mason_id: Option<MasonNodeId>) -> Self {
        Self {
            id,
            mason_id,
            tag: tag.to_ascii_lowercase(),
            normalized_tag: normalize_tag_name(tag),
            element_id: None,
            classes: SmallVec::new(),
            class_attr: None,
            style_attr: None,
            attrs: FxHashMap::default(),
            pseudo_state: PseudoState::empty(),
            parent: None,
            children: Vec::new(),
            inline_decls: Vec::new(),
            custom_props: Arc::new(CustomProps::new()),
            computed: ComputedStyle::with_inherited(16.0, None),
            dirty: true,
            subtree_dirty: true,
            baseline_buf: None,
            has_written_style: false,
            had_grid_styles: false,
            last_applied_state: StateKeys::empty(),
        }
    }
}

pub(crate) struct DomView<'a> {
    pub(crate) nodes: &'a FxHashMap<CssNodeId, CssNode>,
}

impl MatchElement for DomView<'_> {
    type Id = CssNodeId;

    #[inline]
    fn tag_name(&self, id: Self::Id) -> &str {
        self.nodes
            .get(&id)
            .map(|n| n.normalized_tag.as_str())
            .unwrap_or("")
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
        if name.eq_ignore_ascii_case("class") {
            return n.class_attr.as_deref();
        }
        if name.eq_ignore_ascii_case("style") {
            return n.style_attr.as_deref();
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

pub(crate) fn query_first_dfs(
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

pub(crate) fn query_all_dfs(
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
