//! W3C CSS Selectors Level 4 AST, specificity calculation, rightmost-key
//! indexing, NativeScript hyphen-stripped tag normalization, and right-to-left
//! matcher over Mason DOM elements.

pub use crate::selector_parse::{parse_selector_list, parse_selector_list_from_parser};
use bitflags::bitflags;
use smallvec::SmallVec;

/// Normalize an element or selector tag name for ASCII case-insensitive,
/// hyphen-stripped matching (e.g. `StackLayout` == `stack-layout` == `stacklayout`).
#[inline]
pub fn normalize_tag_name(tag: &str) -> String {
    let mut out = String::with_capacity(tag.len());
    for ch in tag.chars() {
        if ch != '-' {
            out.push(ch.to_ascii_lowercase());
        }
    }
    out
}

/// Compare two tag names ignoring ASCII case and hyphens (zero allocations).
#[inline]
pub fn tags_match_normalized(a: &str, b: &str) -> bool {
    if a.eq_ignore_ascii_case(b) {
        return true;
    }
    let mut ia = a
        .bytes()
        .filter(|&x| x != b'-')
        .map(|x| x.to_ascii_lowercase());
    let mut ib = b
        .bytes()
        .filter(|&x| x != b'-')
        .map(|x| x.to_ascii_lowercase());
    loop {
        match (ia.next(), ib.next()) {
            (Some(ca), Some(cb)) if ca == cb => continue,
            (None, None) => return true,
            _ => return false,
        }
    }
}

bitflags! {
    /// Dynamic interactive pseudo-class state bitflags on an element.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
    pub struct PseudoState: u32 {
        const HOVER             = 1 << 0;
        const FOCUS             = 1 << 1;
        const FOCUS_WITHIN      = 1 << 2;
        const FOCUS_VISIBLE     = 1 << 3;
        const ACTIVE            = 1 << 4;
        const DISABLED          = 1 << 5;
        const CHECKED           = 1 << 6;
        const READ_ONLY         = 1 << 7;
        const PLACEHOLDER_SHOWN = 1 << 8;
        const LINK              = 1 << 9;
        const VISITED           = 1 << 10;
    }
}

/// Supported pseudo-elements on a selector.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PseudoElement {
    Before,
    After,
    Placeholder,
    Selection,
    Backdrop,
    Marker,
    /// Vendor/other pseudo-element (e.g. `::-webkit-scrollbar`, `::-ms-clear`).
    Other(String),
}

/// W3C specificity triple `(id, class/attr/pseudo-class, type/pseudo-element)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
pub struct Specificity(pub u32, pub u32, pub u32);

impl Specificity {
    #[inline]
    pub const fn zero() -> Self {
        Self(0, 0, 0)
    }

    #[inline]
    pub const fn add(self, other: Self) -> Self {
        Self(self.0 + other.0, self.1 + other.1, self.2 + other.2)
    }

    #[inline]
    pub fn max_of(self, other: Self) -> Self {
        if self >= other {
            self
        } else {
            other
        }
    }

    /// Pack into a single comparable `u64` (`id << 32 | class << 16 | type`).
    #[inline]
    pub const fn packed(self) -> u64 {
        let b = if self.1 > 0xFFFF { 0xFFFF } else { self.1 } as u64;
        let c = if self.2 > 0xFFFF { 0xFFFF } else { self.2 } as u64;
        ((self.0 as u64) << 32) | (b << 16) | c
    }
}

/// Attribute operator in `[attr op value]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttrOp {
    Exists,
    Equals,
    Includes,
    DashMatch,
    Prefix,
    Suffix,
    Substring,
}

/// `An+B` expression for `:nth-child` / `:nth-last-child`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnPlusB {
    pub a: i32,
    pub b: i32,
}

impl AnPlusB {
    /// 1-based index match per CSS Syntax Level 3.
    #[inline]
    pub fn matches(self, index_1based: i32) -> bool {
        if self.a == 0 {
            return index_1based == self.b;
        }
        let diff = index_1based - self.b;
        if diff == 0 {
            return true;
        }
        (diff % self.a == 0) && ((diff / self.a) >= 0)
    }
}

/// Simple selector component inside a compound selector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimpleSelector {
    Universal,
    /// CSS Nesting `&` selector placeholder before parent expansion.
    NestingParent,
    /// Normalized tag name (ASCII lowercase, hyphens stripped).
    Tag(String),
    Id(String),
    Class(String),
    Attribute {
        name: String,
        op: AttrOp,
        value: Option<String>,
        case_insensitive: bool,
    },
    PseudoClass(PseudoClass),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PseudoClass {
    Hover,
    Focus,
    FocusWithin,
    FocusVisible,
    Active,
    Disabled,
    Enabled,
    Checked,
    ReadOnly,
    PlaceholderShown,
    Link,
    Visited,
    Empty,
    Root,
    FirstChild,
    LastChild,
    OnlyChild,
    FirstOfType,
    LastOfType,
    OnlyOfType,
    NthChild(AnPlusB),
    NthLastChild(AnPlusB),
    Not(Vec<ComplexSelector>),
    Is(Vec<ComplexSelector>),
    Where(Vec<ComplexSelector>),
    Has(Vec<RelativeSelector>),
    Unknown(String),
}

/// A relative selector used inside `:has(...)`, e.g. `:has(> .foo)` or `:has(.bar)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativeSelector {
    pub leading: Combinator,
    pub selector: ComplexSelector,
}

/// Combinator between compound selectors (stored left-to-right in `ComplexSelector`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combinator {
    Descendant,
    Child,
    NextSibling,
    SubsequentSibling,
}

/// A compound selector (no combinators), e.g. `div.monaco-editor.vs-dark:not(.disabled)`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CompoundSelector {
    pub simples: SmallVec<[SimpleSelector; 4]>,
}

/// A complex selector (sequence of compounds joined by combinators), plus optional trailing pseudo-element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComplexSelector {
    pub head: CompoundSelector,
    pub tail: SmallVec<[(Combinator, CompoundSelector); 4]>,
    pub pseudo_element: Option<PseudoElement>,
    pub specificity: Specificity,
}

/// Index bucket key derived from the rightmost compound selector for O(1) candidate lookup.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RuleBucketKey {
    Id(String),
    Class(String),
    /// Normalized tag name (ASCII lowercase, hyphens stripped).
    Tag(String),
    Universal,
}

impl ComplexSelector {
    /// Rightmost compound selector (the subject of matching).
    #[inline]
    pub fn rightmost(&self) -> &CompoundSelector {
        self.tail.last().map(|(_, c)| c).unwrap_or(&self.head)
    }

    /// Most selective index key on the rightmost compound: `#id` > `.class` > `tag` > `*`.
    pub fn bucket_key(&self) -> RuleBucketKey {
        let right = self.rightmost();
        for s in &right.simples {
            if let SimpleSelector::Id(id) = s {
                return RuleBucketKey::Id(id.clone());
            }
        }
        let mut chosen_class: Option<&str> = None;
        for s in &right.simples {
            if let SimpleSelector::Class(c) = s {
                chosen_class = Some(c.as_str());
            }
        }
        if let Some(c) = chosen_class {
            return RuleBucketKey::Class(c.to_string());
        }
        for s in &right.simples {
            if let SimpleSelector::Tag(t) = s {
                return RuleBucketKey::Tag(t.clone());
            }
        }
        RuleBucketKey::Universal
    }

    /// Compute W3C specificity for this complex selector.
    pub fn compute_specificity(&self) -> Specificity {
        let mut spec = compound_specificity(&self.head);
        for (_, c) in &self.tail {
            spec = spec.add(compound_specificity(c));
        }
        if self.pseudo_element.is_some() {
            spec = spec.add(Specificity(0, 0, 1));
        }
        spec
    }
}

fn compound_specificity(c: &CompoundSelector) -> Specificity {
    let mut spec = Specificity::zero();
    for s in &c.simples {
        spec = spec.add(match s {
            SimpleSelector::Universal | SimpleSelector::NestingParent => Specificity::zero(),
            SimpleSelector::Tag(_) => Specificity(0, 0, 1),
            SimpleSelector::Id(_) => Specificity(1, 0, 0),
            SimpleSelector::Class(_) | SimpleSelector::Attribute { .. } => Specificity(0, 1, 0),
            SimpleSelector::PseudoClass(pc) => match pc {
                PseudoClass::Where(_) => Specificity::zero(),
                PseudoClass::Not(list) | PseudoClass::Is(list) => list
                    .iter()
                    .map(|sel| sel.specificity)
                    .fold(Specificity::zero(), Specificity::max_of),
                PseudoClass::Has(list) => list
                    .iter()
                    .map(|rel| rel.selector.specificity)
                    .fold(Specificity::zero(), Specificity::max_of),
                _ => Specificity(0, 1, 0),
            },
        });
    }
    spec
}

/// Read-only DOM adapter trait allowing the matcher to run on any DOM representation.
pub trait MatchElement {
    type Id: Copy + Eq;

    fn tag_name(&self, id: Self::Id) -> &str;
    fn element_id(&self, id: Self::Id) -> Option<&str>;
    fn has_class(&self, id: Self::Id, class: &str) -> bool;
    fn attribute(&self, id: Self::Id, name: &str) -> Option<&str>;
    fn pseudo_state(&self, id: Self::Id) -> PseudoState;
    fn parent(&self, id: Self::Id) -> Option<Self::Id>;
    fn prev_element_sibling(&self, id: Self::Id) -> Option<Self::Id>;
    fn next_element_sibling(&self, id: Self::Id) -> Option<Self::Id> {
        let pid = self.parent(id)?;
        let siblings = self.children(pid);
        let pos = siblings.iter().position(|&c| c == id)?;
        siblings.get(pos + 1).copied()
    }
    fn has_children(&self, id: Self::Id) -> bool;
    fn children(&self, id: Self::Id) -> &[Self::Id];
    fn child_index_and_count(&self, id: Self::Id) -> (i32, i32);
    fn type_index_and_count(&self, id: Self::Id) -> (i32, i32);
}

/// Match `selector` against `node` (right-to-left). Ignores `selector.pseudo_element`.
pub fn matches_complex<E: MatchElement>(dom: &E, node: E::Id, selector: &ComplexSelector) -> bool {
    if selector.tail.is_empty() {
        return matches_compound(dom, node, &selector.head);
    }
    let last_idx = selector.tail.len() - 1;
    if !matches_compound(dom, node, &selector.tail[last_idx].1) {
        return false;
    }
    match_tail_rtl(dom, node, selector, last_idx)
}

fn match_tail_rtl<E: MatchElement>(
    dom: &E,
    node: E::Id,
    selector: &ComplexSelector,
    tail_idx: usize,
) -> bool {
    let combinator = selector.tail[tail_idx].0;
    let prev_compound = if tail_idx == 0 {
        &selector.head
    } else {
        &selector.tail[tail_idx - 1].1
    };

    match combinator {
        Combinator::Child => {
            let Some(parent) = dom.parent(node) else {
                return false;
            };
            if !matches_compound(dom, parent, prev_compound) {
                return false;
            }
            if tail_idx == 0 {
                true
            } else {
                match_tail_rtl(dom, parent, selector, tail_idx - 1)
            }
        }
        Combinator::Descendant => {
            let mut cur = dom.parent(node);
            while let Some(anc) = cur {
                if matches_compound(dom, anc, prev_compound)
                    && (tail_idx == 0 || match_tail_rtl(dom, anc, selector, tail_idx - 1))
                {
                    return true;
                }
                cur = dom.parent(anc);
            }
            false
        }
        Combinator::NextSibling => {
            let Some(prev) = dom.prev_element_sibling(node) else {
                return false;
            };
            if !matches_compound(dom, prev, prev_compound) {
                return false;
            }
            if tail_idx == 0 {
                true
            } else {
                match_tail_rtl(dom, prev, selector, tail_idx - 1)
            }
        }
        Combinator::SubsequentSibling => {
            let mut cur = dom.prev_element_sibling(node);
            while let Some(sib) = cur {
                if matches_compound(dom, sib, prev_compound)
                    && (tail_idx == 0 || match_tail_rtl(dom, sib, selector, tail_idx - 1))
                {
                    return true;
                }
                cur = dom.prev_element_sibling(sib);
            }
            false
        }
    }
}

pub fn matches_compound<E: MatchElement>(
    dom: &E,
    node: E::Id,
    compound: &CompoundSelector,
) -> bool {
    for simple in &compound.simples {
        if !matches_simple(dom, node, simple) {
            return false;
        }
    }
    true
}

fn matches_simple<E: MatchElement>(dom: &E, node: E::Id, simple: &SimpleSelector) -> bool {
    match simple {
        SimpleSelector::Universal | SimpleSelector::NestingParent => true,
        SimpleSelector::Tag(t) => tags_match_normalized(dom.tag_name(node), t),
        SimpleSelector::Id(id) => dom.element_id(node) == Some(id.as_str()),
        SimpleSelector::Class(c) => dom.has_class(node, c),
        SimpleSelector::Attribute {
            name,
            op,
            value,
            case_insensitive,
        } => {
            let Some(attr_val) = dom.attribute(node, name) else {
                return false;
            };
            let Some(expected) = value.as_deref() else {
                return matches!(op, AttrOp::Exists);
            };
            let eq = |a: &str, b: &str| {
                if *case_insensitive {
                    a.eq_ignore_ascii_case(b)
                } else {
                    a == b
                }
            };
            match op {
                AttrOp::Exists => true,
                AttrOp::Equals => eq(attr_val, expected),
                AttrOp::Includes => {
                    !expected.is_empty()
                        && attr_val.split_ascii_whitespace().any(|w| eq(w, expected))
                }
                AttrOp::DashMatch => {
                    eq(attr_val, expected)
                        || (attr_val.len() > expected.len()
                            && attr_val.is_char_boundary(expected.len())
                            && eq(&attr_val[..expected.len()], expected)
                            && attr_val.as_bytes()[expected.len()] == b'-')
                }
                AttrOp::Prefix => {
                    !expected.is_empty()
                        && attr_val.len() >= expected.len()
                        && attr_val.is_char_boundary(expected.len())
                        && eq(&attr_val[..expected.len()], expected)
                }
                AttrOp::Suffix => {
                    !expected.is_empty()
                        && attr_val.len() >= expected.len()
                        && attr_val.is_char_boundary(attr_val.len() - expected.len())
                        && eq(&attr_val[attr_val.len() - expected.len()..], expected)
                }
                AttrOp::Substring => {
                    if expected.is_empty() {
                        false
                    } else if *case_insensitive {
                        attr_val
                            .to_ascii_lowercase()
                            .contains(&expected.to_ascii_lowercase())
                    } else {
                        attr_val.contains(expected)
                    }
                }
            }
        }
        SimpleSelector::PseudoClass(pc) => matches_pseudo(dom, node, pc),
    }
}

fn matches_pseudo<E: MatchElement>(dom: &E, node: E::Id, pc: &PseudoClass) -> bool {
    let state = dom.pseudo_state(node);
    match pc {
        PseudoClass::Hover => state.contains(PseudoState::HOVER),
        PseudoClass::Focus => state.contains(PseudoState::FOCUS),
        PseudoClass::FocusWithin => {
            state.contains(PseudoState::FOCUS_WITHIN) || state.contains(PseudoState::FOCUS)
        }
        PseudoClass::FocusVisible => state.contains(PseudoState::FOCUS_VISIBLE),
        PseudoClass::Active => state.contains(PseudoState::ACTIVE),
        PseudoClass::Disabled => {
            state.contains(PseudoState::DISABLED) || dom.attribute(node, "disabled").is_some()
        }
        PseudoClass::Enabled => {
            !state.contains(PseudoState::DISABLED) && dom.attribute(node, "disabled").is_none()
        }
        PseudoClass::Checked => state.contains(PseudoState::CHECKED),
        PseudoClass::ReadOnly => state.contains(PseudoState::READ_ONLY),
        PseudoClass::PlaceholderShown => state.contains(PseudoState::PLACEHOLDER_SHOWN),
        PseudoClass::Link => state.contains(PseudoState::LINK),
        PseudoClass::Visited => state.contains(PseudoState::VISITED),
        PseudoClass::Empty => !dom.has_children(node),
        PseudoClass::Root => dom.parent(node).is_none(),
        PseudoClass::FirstChild => dom.child_index_and_count(node).0 == 1,
        PseudoClass::LastChild => {
            let (idx, total) = dom.child_index_and_count(node);
            idx == total && total > 0
        }
        PseudoClass::OnlyChild => dom.child_index_and_count(node).1 == 1,
        PseudoClass::FirstOfType => dom.type_index_and_count(node).0 == 1,
        PseudoClass::LastOfType => {
            let (idx, total) = dom.type_index_and_count(node);
            idx == total && total > 0
        }
        PseudoClass::OnlyOfType => dom.type_index_and_count(node).1 == 1,
        PseudoClass::NthChild(ab) => ab.matches(dom.child_index_and_count(node).0),
        PseudoClass::NthLastChild(ab) => {
            let (idx, total) = dom.child_index_and_count(node);
            ab.matches(total - idx + 1)
        }
        PseudoClass::Not(list) => !list.iter().any(|s| matches_complex(dom, node, s)),
        PseudoClass::Is(list) | PseudoClass::Where(list) => {
            list.iter().any(|s| matches_complex(dom, node, s))
        }
        PseudoClass::Has(list) => list.iter().any(|rel| matches_has(dom, node, rel)),
        PseudoClass::Unknown(_) => false,
    }
}

fn matches_has<E: MatchElement>(dom: &E, anchor: E::Id, rel: &RelativeSelector) -> bool {
    match_relative_ltr(dom, anchor, rel, 0)
}

/// Match a `:has(...)` relative selector strictly forward from `anchor` (`:scope`),
/// supporting arbitrary `>`, ` `, `+`, `~` chains without ever escaping above `anchor`.
fn match_relative_ltr<E: MatchElement>(
    dom: &E,
    current: E::Id,
    rel: &RelativeSelector,
    step_idx: usize,
) -> bool {
    let (combinator, compound) = if step_idx == 0 {
        (rel.leading, &rel.selector.head)
    } else if let Some(&(c, ref comp)) = rel.selector.tail.get(step_idx - 1) {
        (c, comp)
    } else {
        return true;
    };
    let is_last = step_idx == rel.selector.tail.len();

    match combinator {
        Combinator::Child => dom.children(current).iter().any(|&child| {
            matches_compound(dom, child, compound)
                && (is_last || match_relative_ltr(dom, child, rel, step_idx + 1))
        }),
        Combinator::Descendant => has_descendant_step(dom, current, compound, rel, step_idx, is_last),
        Combinator::NextSibling => dom.next_element_sibling(current).is_some_and(|next| {
            matches_compound(dom, next, compound)
                && (is_last || match_relative_ltr(dom, next, rel, step_idx + 1))
        }),
        Combinator::SubsequentSibling => {
            let mut cur = dom.next_element_sibling(current);
            while let Some(sib) = cur {
                if matches_compound(dom, sib, compound)
                    && (is_last || match_relative_ltr(dom, sib, rel, step_idx + 1))
                {
                    return true;
                }
                cur = dom.next_element_sibling(sib);
            }
            false
        }
    }
}

fn has_descendant_step<E: MatchElement>(
    dom: &E,
    parent: E::Id,
    compound: &CompoundSelector,
    rel: &RelativeSelector,
    step_idx: usize,
    is_last: bool,
) -> bool {
    for &child in dom.children(parent) {
        if (matches_compound(dom, child, compound)
            && (is_last || match_relative_ltr(dom, child, rel, step_idx + 1)))
            || has_descendant_step(dom, child, compound, rel, step_idx, is_last)
        {
            return true;
        }
    }
    false
}
