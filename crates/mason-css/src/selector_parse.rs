//! CSS Selectors Level 4 parser built on `cssparser = 0.36`.

use crate::selector::{
    normalize_tag_name, AnPlusB, AttrOp, Combinator, ComplexSelector, CompoundSelector,
    PseudoClass, PseudoElement, RelativeSelector, SimpleSelector, Specificity,
};
use cssparser::{ParseError, Parser, ParserInput, Token};
use smallvec::SmallVec;

const MAX_NESTING_DEPTH: usize = 64;

/// Parse a comma-separated selector list, e.g. `.monaco-editor .view-line, .mtk1`.
pub fn parse_selector_list(input_str: &str) -> Result<Vec<ComplexSelector>, String> {
    let mut pi = ParserInput::new(input_str);
    let mut parser = Parser::new(&mut pi);
    parse_selector_list_from_parser(&mut parser).map_err(|e| format!("selector error: {:?}", e))
}

pub fn parse_selector_list_from_parser<'i, 't>(
    parser: &mut Parser<'i, 't>,
) -> Result<Vec<ComplexSelector>, ParseError<'i, ()>> {
    parse_selector_list_with_depth(parser, 0)
}

fn parse_selector_list_with_depth<'i, 't>(
    parser: &mut Parser<'i, 't>,
    depth: usize,
) -> Result<Vec<ComplexSelector>, ParseError<'i, ()>> {
    let mut list = Vec::new();
    loop {
        let sel = parse_complex_selector(parser, depth)?;
        list.push(sel);
        if parser.try_parse(Parser::expect_comma).is_err() {
            break;
        }
        if parser.is_exhausted() {
            break;
        }
    }
    Ok(list)
}

fn parse_complex_selector<'i, 't>(
    parser: &mut Parser<'i, 't>,
    depth: usize,
) -> Result<ComplexSelector, ParseError<'i, ()>> {
    let (head, mut pseudo_element) = parse_compound_selector(parser, depth)?;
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
        if saw_whitespace {
            parser.skip_whitespace();
        }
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
        let (next_compound, next_pe) = parse_compound_selector(parser, depth)?;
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
    depth: usize,
) -> Result<(CompoundSelector, Option<PseudoElement>), ParseError<'i, ()>> {
    parser.skip_whitespace();
    let mut simples = SmallVec::new();
    let mut pseudo_element = None;

    let start = parser.state();
    match parser.next_including_whitespace() {
        Ok(Token::Ident(tag)) => {
            simples.push(SimpleSelector::Tag(normalize_tag_name(tag)));
        }
        Ok(Token::Delim('*')) => {
            simples.push(SimpleSelector::Universal);
        }
        Ok(Token::Delim('&')) => {
            simples.push(SimpleSelector::NestingParent);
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
            Token::Delim('&') => {
                simples.push(SimpleSelector::NestingParent);
            }
            Token::IDHash(id) | Token::Hash(id) => {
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
                let after_first_colon = parser.state();
                let is_double = matches!(parser.next_including_whitespace(), Ok(Token::Colon));
                if !is_double {
                    parser.reset(&after_first_colon);
                }
                let ptok = parser.next_including_whitespace()?.clone();
                match ptok {
                    Token::Ident(name) => {
                        let lower = name.to_ascii_lowercase();
                        if is_double
                            || matches!(
                                lower.as_str(),
                                "before" | "after" | "first-line" | "first-letter"
                            )
                        {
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
                                "link" => PseudoClass::Link,
                                "visited" => PseudoClass::Visited,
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
                            let _ = parser.parse_nested_block(|p| -> Result<(), ParseError<'i, ()>> {
                                while p.next().is_ok() {}
                                Ok(())
                            });
                            pseudo_element = Some(PseudoElement::Other(lower));
                        } else {
                            let pc = parser
                                .parse_nested_block(|p| parse_functional_pseudo(&lower, p, depth))?;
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
    if let Ok(flag) = parser.try_parse(Parser::expect_ident_cloned) {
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
    depth: usize,
) -> Result<PseudoClass, ParseError<'i, ()>> {
    if depth >= MAX_NESTING_DEPTH {
        return Err(parser.new_custom_error(()));
    }
    let next_depth = depth + 1;
    match name {
        "not" => {
            let list = parse_selector_list_with_depth(parser, next_depth)?;
            Ok(PseudoClass::Not(list))
        }
        "is" => {
            let list = parse_selector_list_with_depth(parser, next_depth)?;
            Ok(PseudoClass::Is(list))
        }
        "where" => {
            let list = parse_selector_list_with_depth(parser, next_depth)?;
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
                let selector = parse_complex_selector(parser, next_depth)?;
                rels.push(RelativeSelector { leading, selector });
                if parser.try_parse(Parser::expect_comma).is_err() {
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
