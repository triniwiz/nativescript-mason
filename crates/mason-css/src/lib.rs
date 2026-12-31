//! `mason-css`: W3C CSS stylesheet parser, selector matcher, Cascade Level 5
//! `@layer` resolution, Media Queries Level 4 evaluation, custom-property
//! (`--*`) inheritance, `@keyframes` / `@font-face` extraction, and direct
//! 920-byte `mason_core::Style` buffer adapter via `apply_block()`.

pub mod cascade;
pub mod dom;
pub mod engine;
pub mod index;
pub mod layer;
pub mod media;
pub mod parser;
pub mod selector;
mod selector_parse;
pub mod values;
pub mod vars;

pub use cascade::RestyledNode;
pub use dom::{CssNode, CssNodeId};
pub use engine::CssEngine;
pub use layer::{LayerPath, LayerRegistry, UNLAYERED_RANK};
pub use media::{parse_media_query_list, MediaEnv, MediaQuery, MediaQueryList, MediaType};
pub use parser::{
    parse_inline_declarations, parse_stylesheet, Declaration, FontFaceRule, KeyframeStop,
    KeyframesRule, LayerDecl, StyleRule, Stylesheet,
};
pub use selector::{
    normalize_tag_name, parse_selector_list, tags_match_normalized, Combinator, ComplexSelector,
    CompoundSelector, MatchElement, PseudoClass, PseudoElement, PseudoState, RuleBucketKey,
    SimpleSelector, Specificity,
};
pub use values::{parse_color, ComputedStyle, ExtraComputedStyle};
pub use vars::{resolve_vars, CustomProps};
