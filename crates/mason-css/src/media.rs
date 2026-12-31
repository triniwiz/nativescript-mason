//! CSS Media Queries Level 4 parser and evaluator.
//!
//! Supports:
//! - Media types (`all`, `screen`, `print`) with `not` / `only` modifiers
//! - Comma-separated OR media query lists
//! - Boolean combinators (`and`, `or`, `not`) and parenthesized grouping
//! - Legacy prefix features (`min-width`, `max-width`, `min-height`, `max-height`,
//!   `min-aspect-ratio`, `max-aspect-ratio`, `min-resolution`, `max-resolution`)
//! - Discrete features (`orientation: portrait|landscape`,
//!   `prefers-color-scheme: light|dark`,
//!   `prefers-reduced-motion: reduce|no-preference`)
//! - Level 4 range syntax (`(width >= 600px)`, `(600px <= width)`,
//!   `(400px <= width <= 900px)`, `(aspect-ratio >= 16/9)`)
//! - Length units (`px`, `em`, `rem`, `pt`, `in`, `cm`, `mm`, `vw`, `vh`, `0`)
//! - Kleene 3-valued logic for unknown/malformed features (zero panics)

use cssparser::{Parser, ParserInput, Token};

/// Target output media type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MediaType {
    #[default]
    Screen,
    Print,
    All,
}

/// Runtime viewport & user preference environment used to evaluate `@media`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MediaEnv {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub root_font_size: f32,
    pub device_scale: f32,
    pub is_dark: bool,
    pub reduced_motion: bool,
    pub media_type: MediaType,
}

impl Default for MediaEnv {
    fn default() -> Self {
        Self {
            viewport_width: 1024.0,
            viewport_height: 768.0,
            root_font_size: 16.0,
            device_scale: 1.0,
            is_dark: true,
            reduced_motion: false,
            media_type: MediaType::Screen,
        }
    }
}

/// A comma-separated list of media queries (matches if ANY query matches).
#[derive(Debug, Clone, PartialEq)]
pub struct MediaQueryList {
    pub queries: Vec<MediaQuery>,
}

impl MediaQueryList {
    /// A list that unconditionally matches every environment.
    pub fn all() -> Self {
        Self {
            queries: vec![MediaQuery::all()],
        }
    }

    /// Evaluate the comma-separated OR list against `env`.
    pub fn matches(&self, env: &MediaEnv) -> bool {
        if self.queries.is_empty() {
            return true;
        }
        self.queries.iter().any(|q| q.matches(env))
    }
}

/// One branch of a comma-separated `@media` prelude.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaQuery {
    pub negated: bool,
    pub media_type: QueryMediaType,
    pub condition: Option<MediaCondition>,
}

impl MediaQuery {
    pub fn all() -> Self {
        Self {
            negated: false,
            media_type: QueryMediaType::All,
            condition: None,
        }
    }

    pub fn never() -> Self {
        Self {
            negated: false,
            media_type: QueryMediaType::Invalid,
            condition: None,
        }
    }

    pub fn matches(&self, env: &MediaEnv) -> bool {
        let base = self.eval_tri(env);
        let result = if self.negated { base.not() } else { base };
        result == Tri::True
    }

    fn eval_tri(&self, env: &MediaEnv) -> Tri {
        let type_match = match self.media_type {
            QueryMediaType::All => Tri::True,
            QueryMediaType::Screen => match env.media_type {
                MediaType::Screen | MediaType::All => Tri::True,
                MediaType::Print => Tri::False,
            },
            QueryMediaType::Print => match env.media_type {
                MediaType::Print | MediaType::All => Tri::True,
                MediaType::Screen => Tri::False,
            },
            QueryMediaType::Unknown => Tri::False,
            QueryMediaType::Invalid => return Tri::False,
        };
        match &self.condition {
            None => type_match,
            Some(cond) => type_match.and(cond.eval(env)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryMediaType {
    All,
    Screen,
    Print,
    Unknown,
    Invalid,
}

/// Kleene 3-valued logic per Media Queries Level 4 §3.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tri {
    True,
    False,
    Unknown,
}

impl Tri {
    fn from_bool(b: bool) -> Self {
        if b {
            Tri::True
        } else {
            Tri::False
        }
    }

    fn not(self) -> Self {
        match self {
            Tri::True => Tri::False,
            Tri::False => Tri::True,
            Tri::Unknown => Tri::Unknown,
        }
    }

    fn and(self, rhs: Self) -> Self {
        match (self, rhs) {
            (Tri::False, _) | (_, Tri::False) => Tri::False,
            (Tri::True, Tri::True) => Tri::True,
            _ => Tri::Unknown,
        }
    }

    fn or(self, rhs: Self) -> Self {
        match (self, rhs) {
            (Tri::True, _) | (_, Tri::True) => Tri::True,
            (Tri::False, Tri::False) => Tri::False,
            _ => Tri::Unknown,
        }
    }
}

/// Boolean tree of media feature expressions.
#[derive(Debug, Clone, PartialEq)]
pub enum MediaCondition {
    Not(Box<MediaCondition>),
    And(Vec<MediaCondition>),
    Or(Vec<MediaCondition>),
    Feature(MediaFeature),
    Unknown,
}

impl MediaCondition {
    fn eval(&self, env: &MediaEnv) -> Tri {
        match self {
            MediaCondition::Not(inner) => inner.eval(env).not(),
            MediaCondition::And(items) => items
                .iter()
                .fold(Tri::True, |acc, item| acc.and(item.eval(env))),
            MediaCondition::Or(items) => items
                .iter()
                .fold(Tri::False, |acc, item| acc.or(item.eval(env))),
            MediaCondition::Feature(feat) => feat.eval(env),
            MediaCondition::Unknown => Tri::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeOp {
    Lt,
    Le,
    Eq,
    Ge,
    Gt,
}

impl RangeOp {
    fn flip(self) -> Self {
        match self {
            RangeOp::Lt => RangeOp::Gt,
            RangeOp::Le => RangeOp::Ge,
            RangeOp::Eq => RangeOp::Eq,
            RangeOp::Ge => RangeOp::Le,
            RangeOp::Gt => RangeOp::Lt,
        }
    }

    fn compare(self, lhs: f32, rhs: f32) -> bool {
        const EPS: f32 = 1e-4;
        match self {
            RangeOp::Lt => lhs < rhs - EPS,
            RangeOp::Le => lhs <= rhs + EPS,
            RangeOp::Eq => (lhs - rhs).abs() <= EPS,
            RangeOp::Ge => lhs >= rhs - EPS,
            RangeOp::Gt => lhs > rhs + EPS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MediaLength {
    Px(f32),
    Em(f32),
    Rem(f32),
    Vw(f32),
    Vh(f32),
}

impl MediaLength {
    fn to_px(self, env: &MediaEnv) -> f32 {
        match self {
            MediaLength::Px(v) => v,
            // Per W3C Media Queries L4 §1.3, `em` and `rem` both resolve against initial font size.
            MediaLength::Em(v) | MediaLength::Rem(v) => v * env.root_font_size,
            MediaLength::Vw(v) => v * env.viewport_width / 100.0,
            MediaLength::Vh(v) => v * env.viewport_height / 100.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Portrait,
    Landscape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorScheme {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReducedMotion {
    Reduce,
    NoPreference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LengthFeature {
    Width,
    Height,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MediaFeature {
    LengthCmp(LengthFeature, RangeOp, MediaLength),
    LengthRange {
        feat: LengthFeature,
        lo_op: RangeOp,
        lo: MediaLength,
        hi_op: RangeOp,
        hi: MediaLength,
    },
    AspectRatioCmp(RangeOp, f32),
    AspectRatioRange {
        lo_op: RangeOp,
        lo: f32,
        hi_op: RangeOp,
        hi: f32,
    },
    ResolutionCmp(RangeOp, f32),
    Orientation(Orientation),
    PrefersColorScheme(ColorScheme),
    PrefersReducedMotion(ReducedMotion),
    BooleanTrue,
    BooleanReducedMotion,
    Unknown,
}

impl MediaFeature {
    fn eval(&self, env: &MediaEnv) -> Tri {
        match *self {
            MediaFeature::LengthCmp(feat, op, len) => {
                let actual = match feat {
                    LengthFeature::Width => env.viewport_width,
                    LengthFeature::Height => env.viewport_height,
                };
                Tri::from_bool(op.compare(actual, len.to_px(env)))
            }
            MediaFeature::LengthRange {
                feat,
                lo_op,
                lo,
                hi_op,
                hi,
            } => {
                let actual = match feat {
                    LengthFeature::Width => env.viewport_width,
                    LengthFeature::Height => env.viewport_height,
                };
                let ok_lo = lo_op.compare(lo.to_px(env), actual);
                let ok_hi = hi_op.compare(actual, hi.to_px(env));
                Tri::from_bool(ok_lo && ok_hi)
            }
            MediaFeature::AspectRatioCmp(op, target) => {
                if env.viewport_height <= 0.0 || target <= 0.0 {
                    return Tri::False;
                }
                let actual = env.viewport_width / env.viewport_height;
                Tri::from_bool(op.compare(actual, target))
            }
            MediaFeature::AspectRatioRange {
                lo_op,
                lo,
                hi_op,
                hi,
            } => {
                if env.viewport_height <= 0.0 {
                    return Tri::False;
                }
                let actual = env.viewport_width / env.viewport_height;
                Tri::from_bool(lo_op.compare(lo, actual) && hi_op.compare(actual, hi))
            }
            MediaFeature::ResolutionCmp(op, target_dppx) => {
                Tri::from_bool(op.compare(env.device_scale, target_dppx))
            }
            MediaFeature::Orientation(orient) => {
                // W3C Media Queries L4: portrait when height >= width; landscape when width > height.
                let is_portrait = env.viewport_height >= env.viewport_width;
                Tri::from_bool(match orient {
                    Orientation::Portrait => is_portrait,
                    Orientation::Landscape => !is_portrait,
                })
            }
            MediaFeature::PrefersColorScheme(scheme) => Tri::from_bool(match scheme {
                ColorScheme::Dark => env.is_dark,
                ColorScheme::Light => !env.is_dark,
            }),
            MediaFeature::PrefersReducedMotion(rm) => Tri::from_bool(match rm {
                ReducedMotion::Reduce => env.reduced_motion,
                ReducedMotion::NoPreference => !env.reduced_motion,
            }),
            MediaFeature::BooleanTrue => Tri::True,
            MediaFeature::BooleanReducedMotion => Tri::from_bool(env.reduced_motion),
            MediaFeature::Unknown => Tri::Unknown,
        }
    }
}

/// Parse a complete `@media` prelude (comma-separated media query list).
///
/// Never panics on malformed CSS; invalid branches evaluate to false (`not all`).
pub fn parse_media_query_list(raw: &str) -> MediaQueryList {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return MediaQueryList::all();
    }
    let mut pi = ParserInput::new(trimmed);
    let mut parser = Parser::new(&mut pi);
    let mut queries = Vec::new();
    loop {
        let q = parser
            .parse_until_before(cssparser::Delimiter::Comma, parse_single_media_query)
            .unwrap_or_else(|_| MediaQuery::never());
        queries.push(q);
        if parser.try_parse(Parser::expect_comma).is_err() {
            break;
        }
    }
    MediaQueryList { queries }
}

const MAX_NESTING_DEPTH: usize = 64;

fn parse_single_media_query<'i, 't>(
    parser: &mut Parser<'i, 't>,
) -> Result<MediaQuery, cssparser::ParseError<'i, ()>> {
    parser.skip_whitespace();
    if parser.is_exhausted() {
        return Ok(MediaQuery::never());
    }

    // Check if the query begins with a parenthesized media condition (no media type),
    // or `not (...)`.
    let start = parser.state();
    let mut negated = false;
    let mut saw_only = false;

    if let Ok(ident) = parser.try_parse(Parser::expect_ident_cloned) {
        if ident.eq_ignore_ascii_case("not") {
            // Could be `not (<condition>)` OR `not screen [and <condition>]`.
            let after_not = parser.state();
            if matches!(parser.next(), Ok(Token::ParenthesisBlock)) {
                parser.reset(&start);
                let cond = parse_media_condition(parser, true, 0)?;
                return Ok(MediaQuery {
                    negated: false,
                    media_type: QueryMediaType::All,
                    condition: Some(cond),
                });
            }
            parser.reset(&after_not);
            negated = true;
        } else if ident.eq_ignore_ascii_case("only") {
            saw_only = true;
        } else {
            parser.reset(&start);
        }
    }

    // If next token is `(`, it's a pure media condition without media type.
    if !negated && !saw_only {
        let before_paren = parser.state();
        if matches!(parser.next(), Ok(Token::ParenthesisBlock)) {
            parser.reset(&before_paren);
            let cond = parse_media_condition(parser, true, 0)?;
            return Ok(MediaQuery {
                negated: false,
                media_type: QueryMediaType::All,
                condition: Some(cond),
            });
        }
        parser.reset(&before_paren);
    }

    // Parse media type identifier.
    let type_ident = parser.expect_ident_cloned()?;
    let media_type = if type_ident.eq_ignore_ascii_case("all") {
        QueryMediaType::All
    } else if type_ident.eq_ignore_ascii_case("screen") {
        QueryMediaType::Screen
    } else if type_ident.eq_ignore_ascii_case("print") {
        QueryMediaType::Print
    } else if type_ident.eq_ignore_ascii_case("only")
        || type_ident.eq_ignore_ascii_case("not")
        || type_ident.eq_ignore_ascii_case("and")
        || type_ident.eq_ignore_ascii_case("or")
    {
        return Ok(MediaQuery::never());
    } else {
        QueryMediaType::Unknown
    };

    if parser.is_exhausted() {
        return Ok(MediaQuery {
            negated,
            media_type,
            condition: None,
        });
    }

    // Expect `and <media-condition-without-or>`.
    let kw = parser.expect_ident_cloned()?;
    if !kw.eq_ignore_ascii_case("and") {
        return Ok(MediaQuery::never());
    }
    let cond = parse_media_condition(parser, false, 0)?;
    Ok(MediaQuery {
        negated,
        media_type,
        condition: Some(cond),
    })
}

fn parse_media_condition<'i, 't>(
    parser: &mut Parser<'i, 't>,
    allow_or: bool,
    depth: usize,
) -> Result<MediaCondition, cssparser::ParseError<'i, ()>> {
    parser.skip_whitespace();
    if parser
        .try_parse(|p| p.expect_ident_matching("not"))
        .is_ok()
    {
        let inner = parse_media_in_parens(parser, depth)?;
        if !parser.is_exhausted() {
            return Ok(MediaCondition::Unknown);
        }
        return Ok(MediaCondition::Not(Box::new(inner)));
    }

    let first = parse_media_in_parens(parser, depth)?;
    if parser.is_exhausted() {
        return Ok(first);
    }

    let mut items = vec![first];
    let mut is_or: Option<bool> = None;

    while !parser.is_exhausted() {
        let Ok(op_ident) = parser.expect_ident_cloned() else {
            return Ok(MediaCondition::Unknown);
        };
        let next_is_or = if op_ident.eq_ignore_ascii_case("and") {
            false
        } else if op_ident.eq_ignore_ascii_case("or") {
            if !allow_or {
                return Err(parser.new_custom_error(()));
            }
            true
        } else {
            return Ok(MediaCondition::Unknown);
        };
        // Per W3C Media Queries L4, mixing `and` and `or` at the same parenthesis level is invalid.
        if let Some(prev) = is_or {
            if prev != next_is_or {
                return Err(parser.new_custom_error(()));
            }
        } else {
            is_or = Some(next_is_or);
        }
        items.push(parse_media_in_parens(parser, depth)?);
    }

    Ok(if is_or == Some(true) {
        MediaCondition::Or(items)
    } else {
        MediaCondition::And(items)
    })
}

fn parse_media_in_parens<'i, 't>(
    parser: &mut Parser<'i, 't>,
    depth: usize,
) -> Result<MediaCondition, cssparser::ParseError<'i, ()>> {
    if depth >= MAX_NESTING_DEPTH {
        return Err(parser.new_custom_error(()));
    }
    parser.skip_whitespace();
    match parser.next()? {
        Token::ParenthesisBlock => parser.parse_nested_block(|p| {
            p.skip_whitespace();
            // Nested condition if it starts with `(` or `not`.
            let state = p.state();
            let starts_nested = match p.next() {
                Ok(Token::ParenthesisBlock) => true,
                Ok(Token::Ident(id)) if id.eq_ignore_ascii_case("not") => true,
                _ => false,
            };
            p.reset(&state);
            if starts_nested {
                parse_media_condition(p, true, depth + 1)
            } else {
                Ok(MediaCondition::Feature(parse_media_feature(p)))
            }
        }),
        _ => Ok(MediaCondition::Unknown),
    }
}

fn parse_media_feature<'i, 't>(parser: &mut Parser<'i, 't>) -> MediaFeature {
    parser.skip_whitespace();
    let start = parser.state();

    // 1. Check if it starts with a feature name `<ident>`:
    //    - `<name>` (boolean context)
    //    - `<name> : <value>` (legacy / discrete)
    //    - `<name> <op> <value>` (range syntax)
    if let Ok(name) = parser.try_parse(Parser::expect_ident_cloned) {
        let lower = name.to_ascii_lowercase();
        if parser.is_exhausted() {
            return parse_boolean_feature(&lower);
        }
        if parser.try_parse(Parser::expect_colon).is_ok() {
            return parse_colon_feature(&lower, parser);
        }
        if let Some(op) = parse_range_op(parser) {
            return parse_name_op_value(&lower, op, parser);
        }
        return MediaFeature::Unknown;
    }

    // 2. Otherwise it must be a range starting with a value:
    //    - `<val> <op> <name>`
    //    - `<val1> <op1> <name> <op2> <val2>`
    parser.reset(&start);
    parse_value_leading_range(parser)
}

fn parse_boolean_feature(name: &str) -> MediaFeature {
    match name {
        "color" | "hover" | "pointer" | "any-hover" | "any-pointer" => MediaFeature::BooleanTrue,
        "prefers-reduced-motion" => MediaFeature::BooleanReducedMotion,
        _ => MediaFeature::Unknown,
    }
}

fn parse_colon_feature<'i, 't>(name: &str, parser: &mut Parser<'i, 't>) -> MediaFeature {
    parser.skip_whitespace();
    let feat = match name {
        "width" | "device-width" => parse_length(parser)
            .map(|l| MediaFeature::LengthCmp(LengthFeature::Width, RangeOp::Eq, l)),
        "min-width" | "min-device-width" => parse_length(parser)
            .map(|l| MediaFeature::LengthCmp(LengthFeature::Width, RangeOp::Ge, l)),
        "max-width" | "max-device-width" => parse_length(parser)
            .map(|l| MediaFeature::LengthCmp(LengthFeature::Width, RangeOp::Le, l)),
        "height" | "device-height" => parse_length(parser)
            .map(|l| MediaFeature::LengthCmp(LengthFeature::Height, RangeOp::Eq, l)),
        "min-height" | "min-device-height" => parse_length(parser)
            .map(|l| MediaFeature::LengthCmp(LengthFeature::Height, RangeOp::Ge, l)),
        "max-height" | "max-device-height" => parse_length(parser)
            .map(|l| MediaFeature::LengthCmp(LengthFeature::Height, RangeOp::Le, l)),
        "aspect-ratio" | "device-aspect-ratio" => {
            parse_ratio(parser).map(|r| MediaFeature::AspectRatioCmp(RangeOp::Eq, r))
        }
        "min-aspect-ratio" | "min-device-aspect-ratio" => {
            parse_ratio(parser).map(|r| MediaFeature::AspectRatioCmp(RangeOp::Ge, r))
        }
        "max-aspect-ratio" | "max-device-aspect-ratio" => {
            parse_ratio(parser).map(|r| MediaFeature::AspectRatioCmp(RangeOp::Le, r))
        }
        "resolution" => parse_resolution(parser).map(|r| MediaFeature::ResolutionCmp(RangeOp::Eq, r)),
        "min-resolution" => {
            parse_resolution(parser).map(|r| MediaFeature::ResolutionCmp(RangeOp::Ge, r))
        }
        "max-resolution" => {
            parse_resolution(parser).map(|r| MediaFeature::ResolutionCmp(RangeOp::Le, r))
        }
        "orientation" => parser.expect_ident_cloned().ok().and_then(|v| {
            if v.eq_ignore_ascii_case("portrait") {
                Some(MediaFeature::Orientation(Orientation::Portrait))
            } else if v.eq_ignore_ascii_case("landscape") {
                Some(MediaFeature::Orientation(Orientation::Landscape))
            } else {
                None
            }
        }),
        "prefers-color-scheme" => parser.expect_ident_cloned().ok().and_then(|v| {
            if v.eq_ignore_ascii_case("dark") {
                Some(MediaFeature::PrefersColorScheme(ColorScheme::Dark))
            } else if v.eq_ignore_ascii_case("light") {
                Some(MediaFeature::PrefersColorScheme(ColorScheme::Light))
            } else {
                None
            }
        }),
        "prefers-reduced-motion" => parser.expect_ident_cloned().ok().and_then(|v| {
            if v.eq_ignore_ascii_case("reduce") {
                Some(MediaFeature::PrefersReducedMotion(ReducedMotion::Reduce))
            } else if v.eq_ignore_ascii_case("no-preference") {
                Some(MediaFeature::PrefersReducedMotion(
                    ReducedMotion::NoPreference,
                ))
            } else {
                None
            }
        }),
        _ => None,
    };

    match feat {
        Some(f) if parser.is_exhausted() => f,
        _ => MediaFeature::Unknown,
    }
}

fn parse_name_op_value<'i, 't>(
    name: &str,
    op: RangeOp,
    parser: &mut Parser<'i, 't>,
) -> MediaFeature {
    let feat = match name {
        "width" | "device-width" => {
            parse_length(parser).map(|l| MediaFeature::LengthCmp(LengthFeature::Width, op, l))
        }
        "height" | "device-height" => {
            parse_length(parser).map(|l| MediaFeature::LengthCmp(LengthFeature::Height, op, l))
        }
        "aspect-ratio" | "device-aspect-ratio" => {
            parse_ratio(parser).map(|r| MediaFeature::AspectRatioCmp(op, r))
        }
        "resolution" => parse_resolution(parser).map(|r| MediaFeature::ResolutionCmp(op, r)),
        _ => None,
    };
    match feat {
        Some(f) if parser.is_exhausted() => f,
        _ => MediaFeature::Unknown,
    }
}

fn parse_value_leading_range<'i, 't>(parser: &mut Parser<'i, 't>) -> MediaFeature {
    let start = parser.state();

    // Try length-leading range: `<len1> <op1> width|height [<op2> <len2>]`.
    if let Some(lo_len) = parse_length(parser) {
        if let Some(op1) = parse_range_op(parser) {
            if let Ok(ident) = parser.expect_ident_cloned() {
                let lower = ident.to_ascii_lowercase();
                let lf = match lower.as_str() {
                    "width" | "device-width" => Some(LengthFeature::Width),
                    "height" | "device-height" => Some(LengthFeature::Height),
                    _ => None,
                };
                if let Some(feat) = lf {
                    if parser.is_exhausted() {
                        // `lo_len <op1> feat` === `feat <op1.flip()> lo_len`
                        return MediaFeature::LengthCmp(feat, op1.flip(), lo_len);
                    }
                    if let Some(op2) = parse_range_op(parser) {
                        if !ops_same_direction(op1, op2) {
                            return MediaFeature::Unknown;
                        }
                        if let Some(hi_len) = parse_length(parser) {
                            if parser.is_exhausted() {
                                return MediaFeature::LengthRange {
                                    feat,
                                    lo_op: op1,
                                    lo: lo_len,
                                    hi_op: op2,
                                    hi: hi_len,
                                };
                            }
                        }
                    }
                    return MediaFeature::Unknown;
                }
            }
        }
    }

    // Try ratio-leading range: `<r1> <op1> aspect-ratio [<op2> <r2>]`.
    parser.reset(&start);
    if let Some(lo_r) = parse_ratio(parser) {
        if let Some(op1) = parse_range_op(parser) {
            if let Ok(ident) = parser.expect_ident_cloned() {
                let lower = ident.to_ascii_lowercase();
                if lower == "aspect-ratio" || lower == "device-aspect-ratio" {
                    if parser.is_exhausted() {
                        return MediaFeature::AspectRatioCmp(op1.flip(), lo_r);
                    }
                    if let Some(op2) = parse_range_op(parser) {
                        if !ops_same_direction(op1, op2) {
                            return MediaFeature::Unknown;
                        }
                        if let Some(hi_r) = parse_ratio(parser) {
                            if parser.is_exhausted() {
                                return MediaFeature::AspectRatioRange {
                                    lo_op: op1,
                                    lo: lo_r,
                                    hi_op: op2,
                                    hi: hi_r,
                                };
                            }
                        }
                    }
                }
            }
        }
    }

    MediaFeature::Unknown
}

fn ops_same_direction(a: RangeOp, b: RangeOp) -> bool {
    matches!(
        (a, b),
        (RangeOp::Lt | RangeOp::Le, RangeOp::Lt | RangeOp::Le)
            | (RangeOp::Gt | RangeOp::Ge, RangeOp::Gt | RangeOp::Ge)
    )
}

fn parse_range_op<'i, 't>(parser: &mut Parser<'i, 't>) -> Option<RangeOp> {
    parser.skip_whitespace();
    let tok = parser.next_including_whitespace().ok()?.clone();
    match tok {
        Token::Delim('=') => Some(RangeOp::Eq),
        Token::Delim('<') => {
            let after = parser.state();
            if matches!(parser.next_including_whitespace(), Ok(Token::Delim('='))) {
                Some(RangeOp::Le)
            } else {
                parser.reset(&after);
                Some(RangeOp::Lt)
            }
        }
        Token::Delim('>') => {
            let after = parser.state();
            if matches!(parser.next_including_whitespace(), Ok(Token::Delim('='))) {
                Some(RangeOp::Ge)
            } else {
                parser.reset(&after);
                Some(RangeOp::Gt)
            }
        }
        _ => None,
    }
}

fn parse_length<'i, 't>(parser: &mut Parser<'i, 't>) -> Option<MediaLength> {
    parser.skip_whitespace();
    let tok = parser.next().ok()?.clone();
    match tok {
        Token::Number { value: 0.0, .. } => Some(MediaLength::Px(0.0)),
        Token::Dimension { value, unit, .. } if value.is_finite() => {
            match unit.to_ascii_lowercase().as_str() {
                "px" => Some(MediaLength::Px(value)),
                "em" => Some(MediaLength::Em(value)),
                "rem" => Some(MediaLength::Rem(value)),
                "vw" => Some(MediaLength::Vw(value)),
                "vh" => Some(MediaLength::Vh(value)),
                "pt" => Some(MediaLength::Px(value * (96.0 / 72.0))),
                "pc" => Some(MediaLength::Px(value * 16.0)),
                "in" => Some(MediaLength::Px(value * 96.0)),
                "cm" => Some(MediaLength::Px(value * (96.0 / 2.54))),
                "mm" => Some(MediaLength::Px(value * (96.0 / 25.4))),
                _ => None,
            }
        }
        _ => None,
    }
}

fn parse_ratio<'i, 't>(parser: &mut Parser<'i, 't>) -> Option<f32> {
    parser.skip_whitespace();
    let num = match parser.next().ok()? {
        Token::Number { value, .. } if value.is_finite() && *value > 0.0 => *value,
        _ => return None,
    };
    let after = parser.state();
    if matches!(parser.next(), Ok(Token::Delim('/'))) {
        let den = match parser.next().ok()? {
            Token::Number { value, .. } if value.is_finite() && *value > 0.0 => *value,
            _ => return None,
        };
        let r = num / den;
        r.is_finite().then_some(r)
    } else {
        parser.reset(&after);
        Some(num)
    }
}

fn parse_resolution<'i, 't>(parser: &mut Parser<'i, 't>) -> Option<f32> {
    parser.skip_whitespace();
    match parser.next().ok()?.clone() {
        Token::Dimension { value, unit, .. } if value.is_finite() && value >= 0.0 => {
            match unit.to_ascii_lowercase().as_str() {
                "dppx" | "x" => Some(value),
                "dpi" => Some(value / 96.0),
                "dpcm" => Some(value * 2.54 / 96.0),
                _ => None,
            }
        }
        _ => None,
    }
}
