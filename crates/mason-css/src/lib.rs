//! `mason-css`: W3C CSS stylesheet parser, selector matcher, cascade,
//! custom-property (`--*`) inheritance, `@keyframes` / `@font-face` extraction,
//! and direct `mason_core::Style` buffer writer.

pub mod engine;
pub mod parser;
pub mod selector;
pub mod values;
pub mod vars;

pub use engine::{CssEngine, CssNode, CssNodeId, RestyledNode};
pub use parser::{
    parse_inline_declarations, parse_stylesheet, Declaration, FontFaceRule, KeyframeStop,
    KeyframesRule, MediaQuery, StyleRule, Stylesheet,
};
pub use selector::{
    parse_selector_list, Combinator, ComplexSelector, CompoundSelector, MatchElement,
    PseudoClass, PseudoElement, PseudoState, RuleBucketKey, SimpleSelector, Specificity,
};
pub use values::{parse_color, ComputedStyle, ExtraComputedStyle};
pub use vars::{eval_calc, resolve_vars, CustomProps};
