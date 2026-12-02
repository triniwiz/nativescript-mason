//! W3C CSS Selectors Level 4 parser, specificity calculation, rightmost-key
//! indexing, and matcher over Mason DOM elements.

use bitflags::bitflags;
use cssparser::{ParseError, Parser, ParserInput, Token};
use smallvec::SmallVec;

bitflags! {
    /// Dynamic interactive pseudo-class state bitflags on an element.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
    pub struct PseudoState: u32 {
        const HOVER         = 1 << 0;
        const FOCUS         = 1 << 1;
        const FOCUS_WITHIN  = 1 << 2;
        const FOCUS_VISIBLE = 1 << 3;
        const ACTIVE        = 1 << 4;
        const DISABLED      = 1 << 5;
        const CHECKED       = 1 << 6;
        const READ_ONLY     = 1 << 7;
        const PLACEHOLDER_SHOWN = 1 << 8;
        const LINK          = 1 << 9;
        const VISITED       = 1 << 10;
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
    /// `[attr]`
    Exists,
    /// `[attr=val]`
    Equals,
    /// `[attr~=val]` (whitespace-separated word)
    Includes,
    /// `[attr|=val]` (exact or prefix followed by `-`)
    DashMatch,
    /// `[attr^=val]`
    Prefix,
    /// `[attr$=val]`
    Suffix,
    /// `[attr*=val]`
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
    /// Unknown or browser-specific pseudo-class (never matches by default, does not fail parsing).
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
    /// `A B`
    Descendant,
    /// `A > B`
    Child,
    /// `A + B`
    NextSibling,
    /// `A ~ B`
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
    /// First (leftmost) compound selector.
    pub head: CompoundSelector,
    /// Subsequent `(combinator, compound)` pairs going left-to-right.
    pub tail: SmallVec<[(Combinator, CompoundSelector); 4]>,
    pub pseudo_element: Option<PseudoElement>,
    pub specificity: Specificity,
}

/// Index bucket key derived from the rightmost compound selector for O(1) candidate lookup.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RuleBucketKey {
    Id(String),
    Class(String),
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
        // Prefer the last class in the compound (e.g. `.monaco-editor.vs-dark` or `.mtk12` — more specific).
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
            SimpleSelector::Universal => Specificity::zero(),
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
    fn has_children(&self, id: Self::Id) -> bool;
    fn children(&self, id: Self::Id) -> &[Self::Id];
    /// 1-based index among parent's element children, and total element sibling count.
    fn child_index_and_count(&self, id: Self::Id) -> (i32, i32);
    /// 1-based index among parent's element children with the same tag, and total same-tag count.
    fn type_index_and_count(&self, id: Self::Id) -> (i32, i32);
}

/// Match `selector` against `node` (right-to-left). Ignores `selector.pseudo_element`
/// (callers filter pseudo-element rules explicitly).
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
                if matches_compound(dom, anc, prev_compound) {
                    if tail_idx == 0 || match_tail_rtl(dom, anc, selector, tail_idx - 1) {
                        return true;
                    }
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
                if matches_compound(dom, sib, prev_compound) {
                    if tail_idx == 0 || match_tail_rtl(dom, sib, selector, tail_idx - 1) {
                        return true;
                    }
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
        SimpleSelector::Universal => true,
        SimpleSelector::Tag(t) => dom.tag_name(node).eq_ignore_ascii_case(t),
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
                            && eq(&attr_val[..expected.len()], expected)
                            && attr_val.as_bytes()[expected.len()] == b'-')
                }
                AttrOp::Prefix => {
                    !expected.is_empty()
                        && attr_val.len() >= expected.len()
                        && eq(&attr_val[..expected.len()], expected)
                }
                AttrOp::Suffix => {
                    !expected.is_empty()
                        && attr_val.len() >= expected.len()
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
    match rel.leading {
        Combinator::Child => dom
            .children(anchor)
            .iter()
            .any(|&child| matches_complex(dom, child, &rel.selector)),
        Combinator::Descendant => has_descendant(dom, anchor, &rel.selector),
        Combinator::NextSibling | Combinator::SubsequentSibling => false,
    }
}

fn has_descendant<E: MatchElement>(dom: &E, parent: E::Id, sel: &ComplexSelector) -> bool {
    for &child in dom.children(parent) {
        if matches_complex(dom, child, sel) || has_descendant(dom, child, sel) {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Selector list parser (cssparser-based)
// ---------------------------------------------------------------------------

/// Parse a comma-separated selector list, e.g. `.monaco-editor .view-line, .mtk1`.
pub fn parse_selector_list(input_str: &str) -> Result<Vec<ComplexSelector>, String> {
    let mut pi = ParserInput::new(input_str);
    let mut parser = Parser::new(&mut pi);
    parse_selector_list_from_parser(&mut parser).map_err(|e| format!("selector error: {:?}", e))
}

pub fn parse_selector_list_from_parser<'i, 't>(
    parser: &mut Parser<'i, 't>,
) -> Result<Vec<ComplexSelector>, ParseError<'i, ()>> {
    let mut list = Vec::new();
    loop {
        let sel = parse_complex_selector(parser)?;
        list.push(sel);
        if parser.try_parse(|p| p.expect_comma()).is_err() {
            break;
        }
        // Tolerate trailing comma or empty segment inside forgiving lists if exhausted.
        if parser.is_exhausted() {
            break;
        }
    }
    Ok(list)
}

fn parse_complex_selector<'i, 't>(
    parser: &mut Parser<'i, 't>,
) -> Result<ComplexSelector, ParseError<'i, ()>> {
    // Skip leading whitespace.
    let (head, mut pseudo_element) = parse_compound_selector(parser)?;
    let mut tail = SmallVec::new();

    loop {
        let state_before_ws = parser.state();
        let mut saw_whitespace = false;
        while let Ok(tok) = parser.next_including_whitespace() {
            match tok {
                Token::WhiteSpace(_) => saw_whitespace = true,
                _ => {
                    parser.reset(&state_before_ws);
                    break;
                }
            }
        }
        // Advance past whitespace properly.
        if saw_whitespace {
            let _ = parser.try_parse(|p| -> Result<(), ParseError<'i, ()>> {
                while matches!(p.next_including_whitespace(), Ok(Token::WhiteSpace(_))) {}
                Err(p.new_custom_error(()))
            });
            // Re-consume whitespace via next() peek:
        }
        // Check what follows.
        let before_comb = parser.state();
        let next_tok = match parser.next() {
            Ok(t) => t.clone(),
            Err(_) => break,
        };
        let combinator = match next_tok {
            Token::Comma => {
                parser.reset(&before_comb);
                break;
            }
            Token::Delim('>') => Combinator::Child,
            Token::Delim('+') => Combinator::NextSibling,
            Token::Delim('~') => Combinator::SubsequentSibling,
            _ => {
                parser.reset(&before_comb);
                if saw_whitespace {
                    Combinator::Descendant
                } else {
                    break;
                }
            }
        };
        let (next_compound, next_pe) = parse_compound_selector(parser)?;
        if next_pe.is_some() {
            pseudo_element = next_pe;
        }
        tail.push((combinator, next_compound));
    }

    let mut sel = ComplexSelector {
        head,
        tail,
        pseudo_element,
        specificity: Specificity::zero(),
    };
    sel.specificity = sel.compute_specificity();
    Ok(sel)
}

fn parse_compound_selector<'i, 't>(
    parser: &mut Parser<'i, 't>,
) -> Result<(CompoundSelector, Option<PseudoElement>), ParseError<'i, ()>> {
    // Consume leading whitespace before the first simple selector.
    parser.skip_whitespace();
    let mut simples = SmallVec::new();
    let mut pseudo_element = None;

    // Optional leading type or universal selector (also tolerate CSS nesting `&` as universal).
    let start = parser.state();
    match parser.next_including_whitespace() {
        Ok(Token::Ident(tag)) => {
            simples.push(SimpleSelector::Tag(tag.to_ascii_lowercase()));
        }
        Ok(Token::Delim('*')) | Ok(Token::Delim('&')) => {
            simples.push(SimpleSelector::Universal);
        }
        _ => {
            parser.reset(&start);
        }
    }

    loop {
        let pos = parser.state();
        let tok = match parser.next_including_whitespace() {
            Ok(t) => t.clone(),
            Err(_) => break,
        };
        match tok {
            Token::IDHash(id) => {
                simples.push(SimpleSelector::Id(id.to_string()));
            }
            Token::Hash(id) => {
                simples.push(SimpleSelector::Id(id.to_string()));
            }
            Token::Delim('.') => {
                let class = parser.expect_ident_cloned()?;
                simples.push(SimpleSelector::Class(class.to_string()));
            }
            Token::SquareBracketBlock => {
                let attr = parser.parse_nested_block(parse_attribute_selector)?;
                simples.push(attr);
            }
            Token::Colon => {
                // Single colon `:foo` or double colon `::foo`.
                let after_first_colon = parser.state();
                let is_double = matches!(
                    parser.next_including_whitespace(),
                    Ok(Token::Colon)
                );
                if !is_double {
                    parser.reset(&after_first_colon);
                }
                let ptok = parser.next_including_whitespace()?.clone();
                match ptok {
                    Token::Ident(name) => {
                        let lower = name.to_ascii_lowercase();
                        if is_double || matches!(lower.as_str(), "before" | "after" | "first-line" | "first-letter") {
                            pseudo_element = Some(match lower.as_str() {
                                "before" => PseudoElement::Before,
                                "after" => PseudoElement::After,
                                "placeholder" => PseudoElement::Placeholder,
                                "selection" => PseudoElement::Selection,
                                "backdrop" => PseudoElement::Backdrop,
                                "marker" => PseudoElement::Marker,
                                _ => PseudoElement::Other(lower),
                            });
                        } else {
                            simples.push(SimpleSelector::PseudoClass(match lower.as_str() {
                                "hover" => PseudoClass::Hover,
                                "focus" => PseudoClass::Focus,
                                "focus-within" => PseudoClass::FocusWithin,
                                "focus-visible" => PseudoClass::FocusVisible,
                                "active" => PseudoClass::Active,
                                "disabled" => PseudoClass::Disabled,
                                "enabled" => PseudoClass::Enabled,
                                "checked" => PseudoClass::Checked,
                                "read-only" => PseudoClass::ReadOnly,
                                "placeholder-shown" => PseudoClass::PlaceholderShown,
                                "empty" => PseudoClass::Empty,
                                "root" => PseudoClass::Root,
                                "first-child" => PseudoClass::FirstChild,
                                "last-child" => PseudoClass::LastChild,
                                "only-child" => PseudoClass::OnlyChild,
                                "first-of-type" => PseudoClass::FirstOfType,
                                "last-of-type" => PseudoClass::LastOfType,
                                "only-of-type" => PseudoClass::OnlyOfType,
                                _ => PseudoClass::Unknown(lower),
                            }));
                        }
                    }
                    Token::Function(func_name) => {
                        let lower = func_name.to_ascii_lowercase();
                        if is_double {
                            // Functional pseudo-element like `::part(...)`, `::slotted(...)`
                            let _ = parser.parse_nested_block(|p| -> Result<(), ParseError<'i, ()>> {
                                while p.next().is_ok() {}
                                Ok(())
                            });
                            pseudo_element = Some(PseudoElement::Other(lower));
                        } else {
                            let pc = parser.parse_nested_block(|p| parse_functional_pseudo(&lower, p))?;
                            simples.push(SimpleSelector::PseudoClass(pc));
                        }
                    }
                    _ => return Err(parser.new_custom_error(())),
                }
            }
            _ => {
                parser.reset(&pos);
                break;
            }
        }
    }

    if simples.is_empty() && pseudo_element.is_none() {
        return Err(parser.new_custom_error(()));
    }

    Ok((CompoundSelector { simples }, pseudo_element))
}

fn parse_attribute_selector<'i, 't>(
    parser: &mut Parser<'i, 't>,
) -> Result<SimpleSelector, ParseError<'i, ()>> {
    let name = parser.expect_ident_cloned()?.to_ascii_lowercase();
    if parser.is_exhausted() {
        return Ok(SimpleSelector::Attribute {
            name,
            op: AttrOp::Exists,
            value: None,
            case_insensitive: false,
        });
    }
    let op = match parser.next()?.clone() {
        Token::Delim('=') => AttrOp::Equals,
        Token::IncludeMatch => AttrOp::Includes,
        Token::DashMatch => AttrOp::DashMatch,
        Token::PrefixMatch => AttrOp::Prefix,
        Token::SuffixMatch => AttrOp::Suffix,
        Token::SubstringMatch => AttrOp::Substring,
        _ => return Err(parser.new_custom_error(())),
    };
    let val = match parser.next()?.clone() {
        Token::QuotedString(s) | Token::Ident(s) => s.to_string(),
        _ => return Err(parser.new_custom_error(())),
    };
    let mut case_insensitive = false;
    if let Ok(flag) = parser.try_parse(|p| p.expect_ident_cloned()) {
        if flag.eq_ignore_ascii_case("i") {
            case_insensitive = true;
        }
    }
    Ok(SimpleSelector::Attribute {
        name,
        op,
        value: Some(val),
        case_insensitive,
    })
}

fn parse_functional_pseudo<'i, 't>(
    name: &str,
    parser: &mut Parser<'i, 't>,
) -> Result<PseudoClass, ParseError<'i, ()>> {
    match name {
        "not" => {
            let list = parse_selector_list_from_parser(parser)?;
            Ok(PseudoClass::Not(list))
        }
        "is" => {
            let list = parse_selector_list_from_parser(parser)?;
            Ok(PseudoClass::Is(list))
        }
        "where" => {
            let list = parse_selector_list_from_parser(parser)?;
            Ok(PseudoClass::Where(list))
        }
        "has" => {
            let mut rels = Vec::new();
            loop {
                parser.skip_whitespace();
                let before = parser.state();
                let leading = match parser.next() {
                    Ok(Token::Delim('>')) => Combinator::Child,
                    Ok(Token::Delim('+')) => Combinator::NextSibling,
                    Ok(Token::Delim('~')) => Combinator::SubsequentSibling,
                    _ => {
                        parser.reset(&before);
                        Combinator::Descendant
                    }
                };
                let selector = parse_complex_selector(parser)?;
                rels.push(RelativeSelector { leading, selector });
                if parser.try_parse(|p| p.expect_comma()).is_err() {
                    break;
                }
            }
            Ok(PseudoClass::Has(rels))
        }
        "nth-child" => {
            let (a, b) = cssparser::parse_nth(parser)?;
            Ok(PseudoClass::NthChild(AnPlusB { a, b }))
        }
        "nth-last-child" => {
            let (a, b) = cssparser::parse_nth(parser)?;
            Ok(PseudoClass::NthLastChild(AnPlusB { a, b }))
        }
        _ => {
            while parser.next().is_ok() {}
            Ok(PseudoClass::Unknown(name.to_string()))
        }
    }
}
