//! W3C CSS stylesheet parser built on `cssparser = 0.36`.
//!
//! Handles style rules, nested rules (`&`), `@media`, `@supports`, `@layer`,
//! `@keyframes`, `@font-face`, declarations with `!important`, and `--*`
//! custom properties.

use crate::selector::{
    parse_selector_list_from_parser, Combinator, ComplexSelector, CompoundSelector, SimpleSelector,
    Specificity,
};
use cssparser::{
    AtRuleParser, CowRcStr, DeclarationParser, ParseError, Parser, ParserInput, ParserState,
    QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser, StyleSheetParser, Token,
};

/// A single parsed CSS declaration (`property: raw_value [!important]`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Declaration {
    pub property: String,
    pub value: String,
    pub important: bool,
    pub is_custom: bool,
}

/// Optional `@media` condition attached to a style rule.
#[derive(Debug, Clone, PartialEq)]
pub enum MediaQuery {
    All,
    PrefersColorSchemeDark,
    PrefersColorSchemeLight,
    PrefersReducedMotion,
    MinWidth(f32),
    MaxWidth(f32),
    /// Unrecognized or print-only media query.
    Print,
}

impl MediaQuery {
    pub fn matches(&self, is_dark: bool, viewport_width: f32) -> bool {
        match self {
            MediaQuery::All => true,
            MediaQuery::PrefersColorSchemeDark => is_dark,
            MediaQuery::PrefersColorSchemeLight => !is_dark,
            MediaQuery::PrefersReducedMotion => false,
            MediaQuery::MinWidth(w) => viewport_width >= *w,
            MediaQuery::MaxWidth(w) => viewport_width <= *w,
            MediaQuery::Print => false,
        }
    }
}

/// A parsed CSS style rule (one selector list + declarations + optional media conditions).
#[derive(Debug, Clone, PartialEq)]
pub struct StyleRule {
    pub selectors: Vec<ComplexSelector>,
    pub declarations: Vec<Declaration>,
    pub media: Vec<MediaQuery>,
}

/// One stop inside `@keyframes` (e.g. `0%`, `50%`, `100%`).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct KeyframeStop {
    pub offset: f32,
    pub declarations: Vec<Declaration>,
}

/// Parsed `@keyframes <name>` rule (used by Monaco for cursor blink & message fade).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct KeyframesRule {
    pub name: String,
    pub stops: Vec<KeyframeStop>,
}

/// Parsed `@font-face` rule (used by Monaco for `codicon.ttf`).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct FontFaceRule {
    pub font_family: String,
    pub src: String,
    pub font_weight: Option<String>,
    pub font_style: Option<String>,
}

/// Complete parsed stylesheet.
#[derive(Debug, Clone, Default)]
pub struct Stylesheet {
    pub rules: Vec<StyleRule>,
    pub keyframes: Vec<KeyframesRule>,
    pub font_faces: Vec<FontFaceRule>,
    /// Number of rules skipped due to unparseable syntax (should be 0 for all Monaco CSS).
    pub parse_errors: usize,
}

/// Parse a complete CSS stylesheet string.
pub fn parse_stylesheet(css: &str) -> Stylesheet {
    let mut sheet = Stylesheet::default();
    let mut input = ParserInput::new(css);
    let mut parser = Parser::new(&mut input);
    let mut rule_parser = TopLevelParser {
        media: Vec::new(),
    };
    let iter = StyleSheetParser::new(&mut parser, &mut rule_parser);
    for item in iter {
        match item {
            Ok(ParsedItem::Rules(rules)) => sheet.rules.extend(rules),
            Ok(ParsedItem::Keyframes(kf)) => sheet.keyframes.push(kf),
            Ok(ParsedItem::FontFace(ff)) => sheet.font_faces.push(ff),
            Ok(ParsedItem::Bundle {
                rules,
                keyframes,
                font_faces,
            }) => {
                sheet.rules.extend(rules);
                sheet.keyframes.extend(keyframes);
                sheet.font_faces.extend(font_faces);
            }
            Ok(ParsedItem::Ignored) => {}
            Err(_) => {
                sheet.parse_errors += 1;
            }
        }
    }
    sheet
}

/// Parse a single CSS declaration list (e.g. inline `element.style.cssText`).
pub fn parse_inline_declarations(css: &str) -> Vec<Declaration> {
    let mut input = ParserInput::new(css);
    let mut parser = Parser::new(&mut input);
    let mut decl_parser = DeclAndNestedParser;
    let mut out = Vec::new();
    for item in RuleBodyParser::new(&mut parser, &mut decl_parser) {
        if let Ok(BodyItem::Decl(d)) = item {
            out.push(d);
        }
    }
    out
}

enum ParsedItem {
    Rules(Vec<StyleRule>),
    Keyframes(KeyframesRule),
    FontFace(FontFaceRule),
    Bundle {
        rules: Vec<StyleRule>,
        keyframes: Vec<KeyframesRule>,
        font_faces: Vec<FontFaceRule>,
    },
    Ignored,
}

enum TopPrelude {
    Media(Vec<MediaQuery>),
    Supports,
    Layer,
    Keyframes(String),
    FontFace,
    Ignore,
}

struct TopLevelParser {
    media: Vec<MediaQuery>,
}

impl<'i> QualifiedRuleParser<'i> for TopLevelParser {
    type Prelude = Vec<ComplexSelector>;
    type QualifiedRule = ParsedItem;
    type Error = ();

    fn parse_prelude<'t>(
        &mut self,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::Prelude, ParseError<'i, ()>> {
        parse_selector_list_from_parser(input)
    }

    fn parse_block<'t>(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::QualifiedRule, ParseError<'i, ()>> {
        let mut decls = Vec::new();
        let mut nested_rules = Vec::new();
        let mut nested_keyframes = Vec::new();
        let mut body_parser = DeclAndNestedParser;
        for item in RuleBodyParser::new(input, &mut body_parser) {
            match item {
                Ok(BodyItem::Decl(d)) => decls.push(d),
                Ok(BodyItem::Nested(mut sub, kfs)) => {
                    for sr in &mut sub {
                        sr.selectors = expand_nested_selectors(&prelude, &sr.selectors);
                        sr.media.extend(self.media.iter().cloned());
                    }
                    nested_rules.extend(sub);
                    nested_keyframes.extend(kfs);
                }
                Ok(BodyItem::Keyframes(kf)) => nested_keyframes.push(kf),
                Err(_) => {}
            }
        }
        let mut rules = Vec::with_capacity(1 + nested_rules.len());
        if !decls.is_empty() {
            rules.push(StyleRule {
                selectors: prelude,
                declarations: decls,
                media: self.media.clone(),
            });
        }
        rules.extend(nested_rules);
        if nested_keyframes.is_empty() {
            Ok(ParsedItem::Rules(rules))
        } else {
            Ok(ParsedItem::Bundle {
                rules,
                keyframes: nested_keyframes,
                font_faces: Vec::new(),
            })
        }
    }
}

impl<'i> AtRuleParser<'i> for TopLevelParser {
    type Prelude = TopPrelude;
    type AtRule = ParsedItem;
    type Error = ();

    fn parse_prelude<'t>(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::Prelude, ParseError<'i, ()>> {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "media" => {
                let raw = consume_to_end(input);
                Ok(TopPrelude::Media(parse_media_queries(&raw)))
            }
            "supports" => {
                let _ = consume_to_end(input);
                Ok(TopPrelude::Supports)
            }
            "layer" => {
                let _ = consume_to_end(input);
                Ok(TopPrelude::Layer)
            }
            "keyframes" | "-webkit-keyframes" | "-moz-keyframes" => {
                let kf_name = match input.next()?.clone() {
                    Token::Ident(s) | Token::QuotedString(s) => s.to_string(),
                    _ => return Err(input.new_custom_error(())),
                };
                Ok(TopPrelude::Keyframes(kf_name))
            }
            "font-face" => Ok(TopPrelude::FontFace),
            _ => {
                let _ = consume_to_end(input);
                Ok(TopPrelude::Ignore)
            }
        }
    }

    fn rule_without_block(
        &mut self,
        _prelude: Self::Prelude,
        _start: &ParserState,
    ) -> Result<Self::AtRule, ()> {
        Ok(ParsedItem::Ignored)
    }

    fn parse_block<'t>(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::AtRule, ParseError<'i, ()>> {
        match prelude {
            TopPrelude::Media(mqs) => {
                let mut combined_media = self.media.clone();
                combined_media.extend(mqs);
                let mut sub = TopLevelParser {
                    media: combined_media,
                };
                let mut rules = Vec::new();
                let mut keyframes = Vec::new();
                let mut font_faces = Vec::new();
                for item in StyleSheetParser::new(input, &mut sub) {
                    match item {
                        Ok(ParsedItem::Rules(r)) => rules.extend(r),
                        Ok(ParsedItem::Keyframes(k)) => keyframes.push(k),
                        Ok(ParsedItem::FontFace(f)) => font_faces.push(f),
                        Ok(ParsedItem::Bundle {
                            rules: r,
                            keyframes: k,
                            font_faces: f,
                        }) => {
                            rules.extend(r);
                            keyframes.extend(k);
                            font_faces.extend(f);
                        }
                        _ => {}
                    }
                }
                Ok(ParsedItem::Bundle {
                    rules,
                    keyframes,
                    font_faces,
                })
            }
            TopPrelude::Supports | TopPrelude::Layer => {
                let mut sub = TopLevelParser {
                    media: self.media.clone(),
                };
                let mut rules = Vec::new();
                let mut keyframes = Vec::new();
                let mut font_faces = Vec::new();
                for item in StyleSheetParser::new(input, &mut sub) {
                    match item {
                        Ok(ParsedItem::Rules(r)) => rules.extend(r),
                        Ok(ParsedItem::Keyframes(k)) => keyframes.push(k),
                        Ok(ParsedItem::FontFace(f)) => font_faces.push(f),
                        Ok(ParsedItem::Bundle {
                            rules: r,
                            keyframes: k,
                            font_faces: f,
                        }) => {
                            rules.extend(r);
                            keyframes.extend(k);
                            font_faces.extend(f);
                        }
                        _ => {}
                    }
                }
                Ok(ParsedItem::Bundle {
                    rules,
                    keyframes,
                    font_faces,
                })
            }
            TopPrelude::Keyframes(name) => {
                let mut kf_parser = KeyframeStopParser;
                let mut stops = Vec::new();
                for item in StyleSheetParser::new(input, &mut kf_parser) {
                    if let Ok(mut s) = item {
                        stops.append(&mut s);
                    }
                }
                Ok(ParsedItem::Keyframes(KeyframesRule { name, stops }))
            }
            TopPrelude::FontFace => {
                let mut body = DeclAndNestedParser;
                let mut font_family = String::new();
                let mut src = String::new();
                let mut font_weight = None;
                let mut font_style = None;
                for item in RuleBodyParser::new(input, &mut body) {
                    if let Ok(BodyItem::Decl(d)) = item {
                        match d.property.as_str() {
                            "font-family" => {
                                font_family = d.value.trim_matches(&['"', '\''][..]).to_string();
                            }
                            "src" => src = d.value,
                            "font-weight" => font_weight = Some(d.value),
                            "font-style" => font_style = Some(d.value),
                            _ => {}
                        }
                    }
                }
                Ok(ParsedItem::FontFace(FontFaceRule {
                    font_family,
                    src,
                    font_weight,
                    font_style,
                }))
            }
            TopPrelude::Ignore => {
                while input.next().is_ok() {}
                Ok(ParsedItem::Ignored)
            }
        }
    }
}

enum BodyItem {
    Decl(Declaration),
    Nested(Vec<StyleRule>, Vec<KeyframesRule>),
    Keyframes(KeyframesRule),
}

struct DeclAndNestedParser;

impl<'i> DeclarationParser<'i> for DeclAndNestedParser {
    type Declaration = BodyItem;
    type Error = ();

    fn parse_value<'t>(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i, 't>,
        _state: &ParserState,
    ) -> Result<Self::Declaration, ParseError<'i, ()>> {
        let is_custom = name.starts_with("--");
        let property = if is_custom {
            name.to_string()
        } else {
            name.to_ascii_lowercase()
        };
        let start_pos = input.position();
        let mut important = false;
        let mut important_cut = None;
        loop {
            let before = input.position();
            match input.next() {
                Ok(Token::Delim('!')) => {
                    let saved = input.state();
                    if let Ok(ident) = input.expect_ident() {
                        if ident.eq_ignore_ascii_case("important") && input.is_exhausted() {
                            important = true;
                            important_cut = Some(before);
                            break;
                        }
                    }
                    input.reset(&saved);
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        let raw = if let Some(cut) = important_cut {
            input.slice(start_pos..cut)
        } else {
            input.slice_from(start_pos)
        }
        .trim()
        .to_string();
        Ok(BodyItem::Decl(Declaration {
            property,
            value: raw,
            important,
            is_custom,
        }))
    }
}

impl<'i> QualifiedRuleParser<'i> for DeclAndNestedParser {
    type Prelude = Vec<ComplexSelector>;
    type QualifiedRule = BodyItem;
    type Error = ();

    fn parse_prelude<'t>(
        &mut self,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::Prelude, ParseError<'i, ()>> {
        parse_selector_list_from_parser(input)
    }

    fn parse_block<'t>(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::QualifiedRule, ParseError<'i, ()>> {
        let mut decls = Vec::new();
        let mut nested = Vec::new();
        let mut kfs = Vec::new();
        let mut sub_parser = DeclAndNestedParser;
        for item in RuleBodyParser::new(input, &mut sub_parser) {
            match item {
                Ok(BodyItem::Decl(d)) => decls.push(d),
                Ok(BodyItem::Nested(mut sub, sub_kfs)) => {
                    for sr in &mut sub {
                        sr.selectors = expand_nested_selectors(&prelude, &sr.selectors);
                    }
                    nested.extend(sub);
                    kfs.extend(sub_kfs);
                }
                Ok(BodyItem::Keyframes(kf)) => kfs.push(kf),
                Err(_) => {}
            }
        }
        let mut rules = Vec::new();
        if !decls.is_empty() {
            rules.push(StyleRule {
                selectors: prelude,
                declarations: decls,
                media: Vec::new(),
            });
        }
        rules.extend(nested);
        Ok(BodyItem::Nested(rules, kfs))
    }
}

enum NestedAtPrelude {
    Keyframes(String),
    Media(Vec<MediaQuery>),
    Ignore,
}

impl<'i> AtRuleParser<'i> for DeclAndNestedParser {
    type Prelude = NestedAtPrelude;
    type AtRule = BodyItem;
    type Error = ();

    fn parse_prelude<'t>(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::Prelude, ParseError<'i, ()>> {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "keyframes" | "-webkit-keyframes" | "-moz-keyframes" => {
                let kf_name = match input.next()?.clone() {
                    Token::Ident(s) | Token::QuotedString(s) => s.to_string(),
                    _ => return Err(input.new_custom_error(())),
                };
                Ok(NestedAtPrelude::Keyframes(kf_name))
            }
            "media" => {
                let raw = consume_to_end(input);
                Ok(NestedAtPrelude::Media(parse_media_queries(&raw)))
            }
            _ => {
                let _ = consume_to_end(input);
                Ok(NestedAtPrelude::Ignore)
            }
        }
    }

    fn parse_block<'t>(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::AtRule, ParseError<'i, ()>> {
        match prelude {
            NestedAtPrelude::Keyframes(name) => {
                let mut kf_parser = KeyframeStopParser;
                let mut stops = Vec::new();
                for item in StyleSheetParser::new(input, &mut kf_parser) {
                    if let Ok(mut s) = item {
                        stops.append(&mut s);
                    }
                }
                Ok(BodyItem::Keyframes(KeyframesRule { name, stops }))
            }
            NestedAtPrelude::Media(media) => {
                let mut decls = Vec::new();
                let mut nested = Vec::new();
                let mut kfs = Vec::new();
                let mut sub = DeclAndNestedParser;
                for item in RuleBodyParser::new(input, &mut sub) {
                    match item {
                        Ok(BodyItem::Decl(d)) => decls.push(d),
                        Ok(BodyItem::Nested(mut rules, sub_kfs)) => {
                            for r in &mut rules {
                                r.media.extend(media.iter().cloned());
                            }
                            nested.extend(rules);
                            kfs.extend(sub_kfs);
                        }
                        Ok(BodyItem::Keyframes(kf)) => kfs.push(kf),
                        Err(_) => {}
                    }
                }
                if !decls.is_empty() {
                    nested.push(StyleRule {
                        selectors: vec![ComplexSelector {
                            head: CompoundSelector {
                                simples: smallvec::smallvec![SimpleSelector::Universal],
                            },
                            tail: smallvec::SmallVec::new(),
                            pseudo_element: None,
                            specificity: Specificity::zero(),
                        }],
                        declarations: decls,
                        media,
                    });
                }
                Ok(BodyItem::Nested(nested, kfs))
            }
            NestedAtPrelude::Ignore => {
                while input.next().is_ok() {}
                Ok(BodyItem::Nested(Vec::new(), Vec::new()))
            }
        }
    }
}

impl<'i> RuleBodyItemParser<'i, BodyItem, ()> for DeclAndNestedParser {
    fn parse_declarations(&self) -> bool {
        true
    }
    fn parse_qualified(&self) -> bool {
        true
    }
}

struct KeyframeStopParser;

impl<'i> QualifiedRuleParser<'i> for KeyframeStopParser {
    type Prelude = Vec<f32>;
    type QualifiedRule = Vec<KeyframeStop>;
    type Error = ();

    fn parse_prelude<'t>(
        &mut self,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::Prelude, ParseError<'i, ()>> {
        let mut offsets = Vec::new();
        loop {
            match input.next()?.clone() {
                Token::Ident(s) if s.eq_ignore_ascii_case("from") => offsets.push(0.0),
                Token::Ident(s) if s.eq_ignore_ascii_case("to") => offsets.push(1.0),
                Token::Percentage { unit_value, .. } => offsets.push(unit_value.clamp(0.0, 1.0)),
                _ => return Err(input.new_custom_error(())),
            }
            if input.try_parse(|p| p.expect_comma()).is_err() {
                break;
            }
        }
        Ok(offsets)
    }

    fn parse_block<'t>(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::QualifiedRule, ParseError<'i, ()>> {
        let mut decls = Vec::new();
        let mut body = DeclAndNestedParser;
        for item in RuleBodyParser::new(input, &mut body) {
            if let Ok(BodyItem::Decl(d)) = item {
                decls.push(d);
            }
        }
        Ok(prelude
            .into_iter()
            .map(|offset| KeyframeStop {
                offset,
                declarations: decls.clone(),
            })
            .collect())
    }
}

impl<'i> AtRuleParser<'i> for KeyframeStopParser {
    type Prelude = ();
    type AtRule = Vec<KeyframeStop>;
    type Error = ();
}

fn consume_to_end<'i, 't>(input: &mut Parser<'i, 't>) -> String {
    let start = input.position();
    while input.next().is_ok() {}
    input.slice_from(start).trim().to_string()
}

fn parse_media_queries(raw: &str) -> Vec<MediaQuery> {
    let lower = raw.to_ascii_lowercase();
    let mut out = Vec::new();
    if lower.contains("print") && !lower.contains("screen") && !lower.contains("all") {
        out.push(MediaQuery::Print);
        return out;
    }
    if lower.contains("prefers-color-scheme") {
        if lower.contains("dark") {
            out.push(MediaQuery::PrefersColorSchemeDark);
        } else if lower.contains("light") {
            out.push(MediaQuery::PrefersColorSchemeLight);
        }
    }
    if lower.contains("prefers-reduced-motion") && lower.contains("reduce") {
        out.push(MediaQuery::PrefersReducedMotion);
    }
    if let Some(px) = extract_media_px(&lower, "min-width:") {
        out.push(MediaQuery::MinWidth(px));
    }
    if let Some(px) = extract_media_px(&lower, "max-width:") {
        out.push(MediaQuery::MaxWidth(px));
    }
    if out.is_empty() {
        out.push(MediaQuery::All);
    }
    out
}

fn extract_media_px(haystack: &str, key: &str) -> Option<f32> {
    let idx = haystack.find(key)?;
    let rest = haystack[idx + key.len()..].trim_start();
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.')?;
    rest[..end].parse::<f32>().ok()
}

/// Expand CSS nesting (`& .child` or `&.active` or implicit descendant `.child`) against parent selectors.
fn expand_nested_selectors(
    parents: &[ComplexSelector],
    children: &[ComplexSelector],
) -> Vec<ComplexSelector> {
    let mut out = Vec::with_capacity(parents.len() * children.len());
    for p in parents {
        for c in children {
            let mut combined = p.clone();
            let starts_with_amp = c
                .head
                .simples
                .first()
                .map(|s| matches!(s, SimpleSelector::Universal))
                .unwrap_or(false);
            if starts_with_amp {
                // Merge remaining simples from `c.head` onto `combined.rightmost()`
                let extra: Vec<SimpleSelector> = c.head.simples.iter().skip(1).cloned().collect();
                if let Some((_, last)) = combined.tail.last_mut() {
                    last.simples.extend(extra);
                } else {
                    combined.head.simples.extend(extra);
                }
                combined.tail.extend(c.tail.iter().cloned());
            } else {
                combined.tail.push((Combinator::Descendant, c.head.clone()));
                combined.tail.extend(c.tail.iter().cloned());
            }
            if c.pseudo_element.is_some() {
                combined.pseudo_element = c.pseudo_element.clone();
            }
            combined.specificity = combined.compute_specificity();
            out.push(combined);
        }
    }
    out
}
