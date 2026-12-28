use crate::css::box_values::{encode_calc, math_value, BoxBasis, LPA_PERCENT};
use crate::css::filter::LengthBasis;
use crate::style::utils::{calc_handle, CALC_TYPE};
use cssparser::{ParseError, Parser, ParserInput, Token};
use std::collections::HashMap;
use style_atoms::Atom;
use taffy::style_helpers::*;
use taffy::{
    style_helpers::fit_content, style_helpers::fr, style_helpers::length, style_helpers::percent,
    CheapCloneStr, GridPlacement, GridTemplateArea, GridTemplateComponent, GridTemplateRepetition,
    LengthPercentage, MaxTrackSizingFunction, MinMax, MinTrackSizingFunction, RepetitionCount,
    SubgridTemplate, TrackSizingFunction,
};

fn parse_repeat_inner<'i, 't, S: CheapCloneStr>(
    parser: &mut Parser<'i, 't>,
    device_scale: f32,
) -> Result<GridTemplateRepetition<S>, ParseError<'i, ()>> {
    // Parse repetition count (number, string, or ident for auto-fit/auto-fill)
    let count = if let Ok(num) = parser.try_parse(|p| p.expect_integer()) {
        if num <= 0 {
            return Err(parser.new_custom_error(()));
        }
        // Valid however large; layout has its own limit on tracks.
        RepetitionCount::Count(num.min(u16::MAX as i32) as u16)
    } else if let Ok(ident) = parser.try_parse(|p| p.expect_ident_cloned()) {
        match ident.as_ref() {
            "auto-fit" => RepetitionCount::AutoFit,
            "auto-fill" => RepetitionCount::AutoFill,
            _ => {
                // Try to parse as number from ident
                if let Ok(num) = ident.parse::<u16>() {
                    if num == 0 {
                        return Err(parser.new_custom_error(()));
                    }
                    RepetitionCount::Count(num)
                } else {
                    return Err(parser.new_custom_error(()));
                }
            }
        }
    } else if let Ok(string) = parser.try_parse(|p| p.expect_string_cloned()) {
        // Handle string case like "4"
        if let Ok(num) = string.parse::<u16>() {
            if num == 0 {
                return Err(parser.new_custom_error(()));
            }
            RepetitionCount::Count(num)
        } else {
            match string.as_ref() {
                "auto-fit" => RepetitionCount::AutoFit,
                "auto-fill" => RepetitionCount::AutoFill,
                _ => return Err(parser.new_custom_error(())),
            }
        }
    } else {
        return Err(parser.new_custom_error(()));
    };

    parser.expect_comma()?;

    // Parse tracks inside repeat()
    let mut tracks = vec![];
    let mut line_names = vec![vec![]]; // Start with empty line names before first track

    // The repeat() must contain at least one track
    loop {
        // Try to parse optional line names [name1 name2 ...]
        while let Ok(()) = parser.try_parse(|p| p.expect_square_bracket_block()) {
            parser.parse_nested_block(|p| {
                let mut names = vec![];
                while let Ok(name) = p.try_parse(|p| p.expect_ident_cloned()) {
                    names.push(name.as_ref().into());
                }
                // Add names to the last line_names entry
                if let Some(last) = line_names.last_mut() {
                    last.extend(names);
                }
                Ok(())
            })?;
        }

        // Try to parse a track sizing function
        if let Ok(track) = parser.try_parse(|p| parse_track_size(p, device_scale)) {
            tracks.push(track);
            // Add new empty vec for line names after this track
            line_names.push(vec![]);
        } else {
            // No more tracks to parse
            break;
        }
    }

    // Must have parsed at least one track
    if tracks.is_empty() {
        return Err(parser.new_custom_error(()));
    }

    Ok(GridTemplateRepetition {
        count,
        tracks,
        line_names,
    })
}

/// A `calc()`, `min()`, `max()` or `clamp()` track size; relative units arrive resolved to px.
fn parse_math<'i, 't>(
    parser: &mut Parser<'i, 't>,
    device_scale: f32,
) -> Result<LengthPercentage, ParseError<'i, ()>> {
    parser.skip_whitespace();
    let basis = BoxBasis {
        lengths: LengthBasis { em: 0.0, rem: 0.0, viewport: (0.0, 0.0) },
        scale: device_scale,
    };
    let (kind, value, length) = encode_calc(math_value(parser)?, &basis);
    Ok(match kind {
        CALC_TYPE => LengthPercentage::calc(calc_handle(value, length)),
        LPA_PERCENT => LengthPercentage::percent(value),
        _ => LengthPercentage::length(value),
    })
}

pub fn parse_track_size<'i, 't>(
    parser: &mut Parser<'i, 't>,
    device_scale: f32,
) -> Result<TrackSizingFunction, ParseError<'i, ()>> {
    // Skip any leading whitespace
    parser.skip_whitespace();

    if let Ok(size) = parser.try_parse(|p| parse_math(p, device_scale)) {
        return Ok(size.into());
    }

    // Try auto keyword
    if parser
        .try_parse(|p| p.expect_ident_matching("auto"))
        .is_ok()
    {
        return Ok(MinMax::AUTO);
    }

    // Try minmax(...)
    if parser
        .try_parse(|p| p.expect_function_matching("minmax"))
        .is_ok()
    {
        return parser.parse_nested_block(|parser| {
            let min = parse_min_track_size(parser, device_scale)?;
            parser.expect_comma()?;
            let max = parse_max_track_size(parser, device_scale)?;
            Ok(minmax(min, max))
        });
    }

    // Try fit-content(...)
    if parser
        .try_parse(|p| p.expect_function_matching("fit-content"))
        .is_ok()
    {
        let lp =
            parser.parse_nested_block(|parser| parse_length_percentage(parser, device_scale))?;
        return Ok(fit_content(lp));
    }

    // Try min-content / max-content keywords
    if let Ok(ident) = parser.try_parse(|p| p.expect_ident_cloned()) {
        return match ident.as_ref() {
            "min-content" => Ok(MinMax::MIN_CONTENT),
            "max-content" => Ok(MinMax::MAX_CONTENT),
            _ => Err(parser.new_custom_error(())),
        };
    }

    // Try dimensions (px, fr, dip, number) or percentage
    // Use next() instead of next_including_whitespace() - it automatically skips whitespace
    let token = parser.next()?;
    match token {
        Token::Dimension {
            value, ref unit, ..
        } => match &**unit {
            // `px` is a CSS pixel — the same size as a dip — matching the web.
            // `dppx` is the escape hatch for a literal device pixel.
            "dppx" => Ok(length(*value)),
            "px" | "dip" => Ok(length(*value * device_scale)),
            "fr" => Ok(fr(*value)),
            _ => Err(parser.new_custom_error(())),
        },
        Token::Number { value, .. } => Ok(length(*value * device_scale)),
        Token::Percentage { unit_value, .. } => Ok(percent(*unit_value)),
        _ => Err(parser.new_custom_error(())),
    }
}

// Helper to parse just length/percentage (for fit-content argument)
fn parse_length_percentage<'i, 't>(
    parser: &mut Parser<'i, 't>,
    device_scale: f32,
) -> Result<LengthPercentage, ParseError<'i, ()>> {
    parser.skip_whitespace();

    if let Ok(size) = parser.try_parse(|p| parse_math(p, device_scale)) {
        return Ok(size);
    }
    let token = parser.next()?;
    match token {
        Token::Dimension {
            value, ref unit, ..
        } => match &**unit {
            "dppx" => Ok(LengthPercentage::length(*value)),
            "px" | "dip" => Ok(LengthPercentage::length(*value * device_scale)),
            _ => Err(parser.new_custom_error(())),
        },
        Token::Number { value, .. } => Ok(LengthPercentage::length(*value * device_scale)),
        Token::Percentage { unit_value, .. } => Ok(LengthPercentage::percent(*unit_value)),
        _ => Err(parser.new_custom_error(())),
    }
}

// Helper to parse MinTrackSizingFunction (for minmax min value)
fn parse_min_track_size<'i, 't>(
    parser: &mut Parser<'i, 't>,
    device_scale: f32,
) -> Result<MinTrackSizingFunction, ParseError<'i, ()>> {
    parser.skip_whitespace();

    if let Ok(size) = parser.try_parse(|p| parse_math(p, device_scale)) {
        return Ok(size.into());
    }

    // Try auto keyword
    if parser
        .try_parse(|p| p.expect_ident_matching("auto"))
        .is_ok()
    {
        return Ok(MinTrackSizingFunction::AUTO);
    }

    // Try min-content / max-content keywords
    if let Ok(ident) = parser.try_parse(|p| p.expect_ident_cloned()) {
        return match ident.as_ref() {
            "min-content" => Ok(MinTrackSizingFunction::MIN_CONTENT),
            "max-content" => Ok(MinTrackSizingFunction::MAX_CONTENT),
            _ => Err(parser.new_custom_error(())),
        };
    }

    // Try dimensions or percentage
    let token = parser.next()?;
    match token {
        Token::Dimension {
            value, ref unit, ..
        } => match &**unit {
            "dppx" => Ok(MinTrackSizingFunction::length(*value)),
            "px" => Ok(MinTrackSizingFunction::length(*value * device_scale)),
            "dip" => Ok(MinTrackSizingFunction::length(*value * device_scale)),
            _ => Err(parser.new_custom_error(())),
        },
        Token::Number { value, .. } => Ok(MinTrackSizingFunction::length(*value * device_scale)),
        Token::Percentage { unit_value, .. } => Ok(MinTrackSizingFunction::percent(*unit_value)),
        _ => Err(parser.new_custom_error(())),
    }
}

// Helper to parse MaxTrackSizingFunction (for minmax max value)
fn parse_max_track_size<'i, 't>(
    parser: &mut Parser<'i, 't>,
    device_scale: f32,
) -> Result<MaxTrackSizingFunction, ParseError<'i, ()>> {
    parser.skip_whitespace();

    if let Ok(size) = parser.try_parse(|p| parse_math(p, device_scale)) {
        return Ok(size.into());
    }

    // Try auto keyword
    if parser
        .try_parse(|p| p.expect_ident_matching("auto"))
        .is_ok()
    {
        return Ok(MaxTrackSizingFunction::AUTO);
    }

    // Try min-content / max-content keywords
    if let Ok(ident) = parser.try_parse(|p| p.expect_ident_cloned()) {
        return match ident.as_ref() {
            "min-content" => Ok(MaxTrackSizingFunction::MIN_CONTENT),
            "max-content" => Ok(MaxTrackSizingFunction::MAX_CONTENT),
            _ => Err(parser.new_custom_error(())),
        };
    }

    // Try dimensions, fr, or percentage
    let token = parser.next()?;
    match token {
        Token::Dimension {
            value, ref unit, ..
        } => match &**unit {
            "dppx" => Ok(MaxTrackSizingFunction::length(*value)),
            "px" => Ok(MaxTrackSizingFunction::length(*value * device_scale)),
            "dip" => Ok(MaxTrackSizingFunction::length(*value * device_scale)),
            "fr" => Ok(MaxTrackSizingFunction::fr(*value)),
            _ => Err(parser.new_custom_error(())),
        },
        Token::Number { value, .. } => Ok(MaxTrackSizingFunction::length(*value * device_scale)),
        Token::Percentage { unit_value, .. } => Ok(MaxTrackSizingFunction::percent(*unit_value)),
        _ => Err(parser.new_custom_error(())),
    }
}

/// Whether a grid template takes its tracks from the parent grid.
pub fn is_subgrid_template(input: &str) -> bool {
    let word = input.trim_start().as_bytes();
    word.len() >= 7
        && word[..7].eq_ignore_ascii_case(b"subgrid")
        && !word
            .get(7)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'-' || *c == b'_')
}

/// Appends the names of each line in a `subgrid` line name list; `None` when it is invalid.
fn parse_subgrid_lines<S: CheapCloneStr>(
    parser: &mut Parser<'_, '_>,
    template: &mut SubgridTemplate<S>,
) -> Option<()> {
    while !parser.is_exhausted() {
        if parser
            .try_parse(|p| p.expect_square_bracket_block())
            .is_ok()
        {
            let names = parser
                .parse_nested_block(|p| -> Result<Vec<S>, ParseError<'_, ()>> {
                    let mut names = Vec::new();
                    while !p.is_exhausted() {
                        names.push(p.expect_ident()?.as_ref().into());
                    }
                    Ok(names)
                })
                .ok()?;
            template.line_names.push(names);
            continue;
        }
        parser.expect_function_matching("repeat").ok()?;
        let (count, names) = parser
            .parse_nested_block(|p| -> Result<_, ParseError<'_, ()>> {
                let count = match p.try_parse(|p| p.expect_integer()) {
                    Ok(count) if count > 0 => Some(count as usize),
                    Ok(_) => return Err(p.new_custom_error(())),
                    Err(_) => {
                        p.expect_ident_matching("auto-fill")?;
                        None
                    }
                };
                p.expect_comma()?;
                let mut inner = SubgridTemplate::default();
                match parse_subgrid_lines(p, &mut inner) {
                    Some(()) if inner.auto_fill.is_none() && !inner.line_names.is_empty() => {
                        Ok((count, inner.line_names))
                    }
                    _ => Err(p.new_custom_error(())),
                }
            })
            .ok()?;
        match count {
            Some(count) => {
                for _ in 0..count.min(MAX_NAMED_LINES / names.len()) {
                    template.line_names.extend_from_slice(&names);
                }
            }
            None if template.auto_fill.is_none() => {
                let start = template.line_names.len();
                template.line_names.extend(names);
                template.auto_fill = Some(start..template.line_names.len());
            }
            None => return None,
        }
    }
    Some(())
}

const MAX_NAMED_LINES: usize = 10_000;

/// Parses `subgrid <line-name-list>?`.
pub fn parse_subgrid<S: CheapCloneStr>(input: &str) -> Option<SubgridTemplate<S>> {
    let mut input = ParserInput::new(input);
    let mut parser = Parser::new(&mut input);
    parser.expect_ident_matching("subgrid").ok()?;
    let mut template = SubgridTemplate::default();
    parse_subgrid_lines(&mut parser, &mut template)?;
    Some(template)
}

/// Parses a full grid-template string (rows or columns)
pub fn parse_grid_template<S: CheapCloneStr>(
    input: &str,
    device_scale: f32,
) -> Result<(Vec<GridTemplateComponent<S>>, Vec<Vec<S>>), ParseError<'_, ()>> {
    let mut input = ParserInput::new(input);
    let mut parser = Parser::new(&mut input);
    let mut components: Vec<GridTemplateComponent<S>> = Vec::new();
    let mut all_line_names: Vec<Vec<S>> = Vec::new(); // NEW: Track all line names

    // One line name set per line between components, plus the final line; the repeat()
    // and single-track components carry no names of their own outside repeat().
    loop {
        parser.skip_whitespace();
        let mut names = Vec::<S>::new();
        while parser
            .try_parse(|p| p.expect_square_bracket_block())
            .is_ok()
        {
            let parsed_names = parser.parse_nested_block(|p| {
                let mut inner = Vec::new();
                while let Ok(name) = p.expect_ident_cloned() {
                    inner.push(name.as_ref().into());
                }
                Ok(inner)
            })?;
            names.extend(parsed_names);
            parser.skip_whitespace();
        }

        if parser.is_exhausted() {
            all_line_names.push(names);
            break;
        }

        if parser
            .try_parse(|p| p.expect_function_matching("repeat"))
            .is_ok()
        {
            let repetition = parser.parse_nested_block(|p| parse_repeat_inner(p, device_scale))?;
            all_line_names.push(names);
            components.push(GridTemplateComponent::Repeat(repetition));
            continue;
        }

        let track = parse_track_size(&mut parser, device_scale)?;
        all_line_names.push(names);
        // A repeat of one keeps every component the same shape.
        components.push(GridTemplateComponent::Repeat(GridTemplateRepetition {
            count: RepetitionCount::Count(1),
            tracks: vec![track],
            line_names: Vec::new(),
        }));
    }

    Ok((components, all_line_names))
}

#[derive(Debug, Clone, PartialEq)]
pub struct GridTemplateAreasParseResult<S: CheapCloneStr> {
    pub areas: Vec<GridTemplateArea<S>>,
    pub row_count: u16,
    pub column_count: u16,
}

pub fn parse_grid_template_areas<S: CheapCloneStr>(
    input: &str,
) -> Result<GridTemplateAreasParseResult<S>, ParseError<'_, ()>>
where
    S: std::hash::Hash,
{
    let mut input = ParserInput::new(input);
    let mut parser = Parser::new(&mut input);
    let mut areas: Vec<GridTemplateArea<S>> = Vec::new();
    let mut map: HashMap<S, (u16, u16, u16, u16)> = HashMap::new();

    let mut row_index: u16 = 0;
    let mut column_count: u16 = 0;

    while let Ok(token) = parser.next_including_whitespace() {
        match token {
            Token::Ident(ref ident) if ident.eq_ignore_ascii_case("none") => {
                return Ok(GridTemplateAreasParseResult {
                    areas: vec![],
                    row_count: 0,
                    column_count: 0,
                });
            }

            Token::QuotedString(row) => {
                let cols: Vec<&str> = row.split_whitespace().collect();
                if cols.is_empty() {
                    continue;
                }

                let cols_len = cols.len() as u16;
                if column_count == 0 {
                    column_count = cols_len;
                } else if column_count != cols_len {
                    return Err(parser.new_custom_error(()));
                }

                for (col_index, &name) in cols.iter().enumerate() {
                    if name == "." {
                        continue;
                    }

                    let key: S = name.into();
                    let row_start = row_index + 1;
                    let row_end = row_start + 1;
                    let col_start = col_index as u16 + 1;
                    let col_end = col_start + 1;

                    map.entry(key.clone())
                        .and_modify(|e| {
                            e.0 = e.0.min(row_start);
                            e.1 = e.1.max(row_end);
                            e.2 = e.2.min(col_start);
                            e.3 = e.3.max(col_end);
                        })
                        .or_insert((row_start, row_end, col_start, col_end));
                }

                row_index += 1;
            }

            Token::WhiteSpace(_) => {}

            Token::Semicolon => break, // declaration ends here (correct!)

            _ => return Err(parser.new_custom_error(())),
        }
    }

    for (name, (row_start, row_end, col_start, col_end)) in map {
        areas.push(GridTemplateArea {
            name,
            row_start,
            row_end,
            column_start: col_start,
            column_end: col_end,
        });
    }

    Ok(GridTemplateAreasParseResult {
        areas,
        row_count: row_index,
        column_count,
    })
}

/// Parses `grid-auto-columns` or `grid-auto-rows`: a whitespace-separated track list,
/// e.g. "100px 1fr minmax(50px, 200px)". Commas between tracks are accepted too.
pub fn parse_grid_auto_tracks(
    input: &str,
    device_scale: f32,
) -> Result<Vec<TrackSizingFunction>, ParseError<'_, ()>> {
    let mut input = ParserInput::new(input);
    let mut parser = Parser::new(&mut input);
    let mut tracks = Vec::new();

    loop {
        parser.skip_whitespace();
        if parser.is_exhausted() {
            break;
        }
        tracks.push(parse_track_size(&mut parser, device_scale)?);
        parser.skip_whitespace();
        let _ = parser.try_parse(|p| p.expect_comma());
    }

    if tracks.is_empty() {
        return Err(parser.new_custom_error(()));
    }
    Ok(tracks)
}

// Parse a single `grid-placement` value (used for grid-column-start, etc.)
// Names are kept as written: taffy matches the exact line name first, then the
// implicit `<name>-start` / `<name>-end` lines of a grid area.
fn parse_grid_placement_with_parser<'i, 't, S: CheapCloneStr>(
    parser: &mut Parser<'i, 't>,
) -> Result<GridPlacement<S>, ParseError<'i, ()>> {
    parser.skip_whitespace();

    // auto
    if parser
        .try_parse(|p| p.expect_ident_matching("auto"))
        .is_ok()
    {
        return Ok(GridPlacement::Auto);
    }

    // span <integer>? | span <ident> <integer>?
    if parser
        .try_parse(|p| p.expect_ident_matching("span"))
        .is_ok()
    {
        parser.skip_whitespace();

        // span 3
        if let Ok(num) = parser.try_parse(|p| p.expect_integer()) {
            return Ok(GridPlacement::Span(num as u16));
        }

        // span <name> [<integer>]?
        if let Ok(ident) = parser.try_parse(|p| p.expect_ident_cloned()) {
            let name = ident.as_ref().into();

            if let Ok(num) = parser.try_parse(|p| p.expect_integer()) {
                return Ok(GridPlacement::NamedSpan(name, num as u16));
            }

            // default = 0
            return Ok(GridPlacement::NamedSpan(name, 0));
        }

        // span "string" [<integer>]?
        if let Ok(string) = parser.try_parse(|p| p.expect_string_cloned()) {
            let name = string.as_ref().into();

            if let Ok(num) = parser.try_parse(|p| p.expect_integer()) {
                return Ok(GridPlacement::NamedSpan(name, num as u16));
            }

            return Ok(GridPlacement::NamedSpan(name, 0));
        }

        return Ok(GridPlacement::Span(1));
    }

    // <integer>
    if let Ok(num) = parser.try_parse(|p| p.expect_integer()) {
        return Ok(GridPlacement::from_line_index(num as i16));
    }

    // <ident> [<integer>]?
    if let Ok(ident) = parser.try_parse(|p| p.expect_ident_cloned()) {
        let name = ident.as_ref().into();

        if let Ok(num) = parser.try_parse(|p| p.expect_integer()) {
            return Ok(GridPlacement::NamedLine(name, num as i16));
        }

        // default = 0 (correct)
        return Ok(GridPlacement::NamedLine(name, 0));
    }

    // "string" [<integer>]?
    if let Ok(string) = parser.try_parse(|p| p.expect_string_cloned()) {
        let name = string.as_ref().into();

        if let Ok(num) = parser.try_parse(|p| p.expect_integer()) {
            return Ok(GridPlacement::NamedLine(name, num as i16));
        }

        // default = 0 (correct)
        return Ok(GridPlacement::NamedLine(name, 0));
    }

    Ok(GridPlacement::Auto)
}

pub fn parse_grid_placement<S: CheapCloneStr>(
    input: &str,
) -> Result<GridPlacement<S>, ParseError<'_, ()>> {
    let mut input = ParserInput::new(input);
    let mut parser = Parser::new(&mut input);
    parse_grid_placement_with_parser(&mut parser)
}

/// The value an omitted end takes: a lone `<custom-ident>` start repeats, anything else is `auto`.
fn omitted_end<S: CheapCloneStr>(start: &GridPlacement<S>) -> GridPlacement<S> {
    match start {
        GridPlacement::NamedLine(_, 0) => start.clone(),
        _ => GridPlacement::Auto,
    }
}

/// Parse `grid-column` or `grid-row` shorthand
pub fn parse_grid_placement_shorthand<S: CheapCloneStr>(
    input: &str,
) -> Result<(GridPlacement<S>, GridPlacement<S>), ParseError<'_, ()>> {
    let mut input = ParserInput::new(input);
    let mut parser = Parser::new(&mut input);
    let start = parse_grid_placement_with_parser(&mut parser)?;
    parser.skip_whitespace();
    let end = if parser.try_parse(|p| p.expect_delim('/')).is_ok() {
        parser.skip_whitespace();
        parse_grid_placement_with_parser(&mut parser)?
    } else {
        omitted_end(&start)
    };
    Ok((start, end))
}

#[derive(Debug, Clone, PartialEq)]
pub struct GridAreaPosition {
    pub row_start: GridPlacement<Atom>,
    pub column_start: GridPlacement<Atom>,
    pub row_end: GridPlacement<Atom>,
    pub column_end: GridPlacement<Atom>,
}

/// Parse `grid-area` shorthand (row-start / column-start / row-end / column-end)
pub fn parse_grid_area(input: &str) -> Result<GridAreaPosition, ParseError<'_, ()>> {
    let mut input = ParserInput::new(input);
    let mut parser = Parser::new(&mut input);
    let mut parts: Vec<GridPlacement<Atom>> = Vec::new();

    loop {
        parser.skip_whitespace();
        if parser.is_exhausted() {
            break;
        }

        parts.push(parse_grid_placement_with_parser(&mut parser)?);
        parser.skip_whitespace();

        // placements are separated by '/', stop if there's no more separator
        if parser.try_parse(|p| p.expect_delim('/')).is_ok() {
            continue;
        } else {
            break;
        }
    }

    if parts.is_empty() || parts.len() > 4 {
        return Ok(GridAreaPosition {
            row_start: GridPlacement::Auto,
            column_start: GridPlacement::Auto,
            row_end: GridPlacement::Auto,
            column_end: GridPlacement::Auto,
        });
    }
    // Omitted values copy their start counterpart (row-end from row-start, ...).
    let row_start = parts[0].clone();
    let column_start = parts
        .get(1)
        .cloned()
        .unwrap_or_else(|| omitted_end(&row_start));
    let row_end = parts
        .get(2)
        .cloned()
        .unwrap_or_else(|| omitted_end(&row_start));
    let column_end = parts
        .get(3)
        .cloned()
        .unwrap_or_else(|| omitted_end(&column_start));
    Ok(GridAreaPosition {
        row_start,
        column_start,
        row_end,
        column_end,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::utils::resolve_calc;

    fn min_of(css: &str, basis: f32) -> f32 {
        let mut input = ParserInput::new(css);
        let size = parse_track_size(&mut Parser::new(&mut input), 2.0).unwrap();
        size.min.definite_value(Some(basis), resolve_calc).unwrap()
    }

    #[test]
    fn math_functions_size_tracks() {
        let track = "minmax(min(100%, 300px), 1fr)";
        assert_eq!([400.0, 1000.0].map(|w| min_of(track, w)), [400.0, 600.0]);
        assert_eq!(min_of("calc(50% - 10px)", 100.0), 30.0);
        assert_eq!(min_of("max(10px, 20px)", 100.0), 40.0);
        let list = parse_grid_template::<Atom>("repeat(auto-fit, minmax(min(100%, 300px), 1fr)) clamp(10px, 5%, 40px)", 2.0);
        assert_eq!(list.unwrap().0.len(), 2);
    }

    #[test]
    fn subgrid_line_names() {
        let names = |css: &str| {
            parse_subgrid::<Atom>(css).map(|template| {
                let lines: Vec<String> = template
                    .line_names
                    .iter()
                    .map(|names| names.iter().map(|n| n.as_ref()).collect::<Vec<_>>().join(" "))
                    .collect();
                (lines.join("|"), template.auto_fill)
            })
        };
        assert_eq!(names(" subgrid "), Some((String::new(), None)));
        assert_eq!(names("SUBGRID [a b] [] [c]"), Some(("a b||c".into(), None)));
        assert_eq!(
            names("subgrid [a] repeat(2, [b] [c]) repeat(auto-fill, [d]) [e]"),
            Some(("a|b|c|b|c|d|e".into(), Some(5..6)))
        );
        for invalid in [
            "subgrid 1fr",
            "subgrid repeat(0, [a])",
            "subgrid repeat(auto-fit, [a])",
            "subgrid repeat(auto-fill, [a]) repeat(auto-fill, [b])",
            "subgrid repeat(2)",
            "subgrid [1px]",
        ] {
            assert_eq!(names(invalid), None, "{invalid}");
        }
        assert!(is_subgrid_template("subgrid[a]") && !is_subgrid_template("subgrid-x"));
    }

    #[test]
    fn repeat_count_rejects_non_positive_and_clamps_large() {
        for bad in [
            "repeat(-1, 100px)",
            "repeat(0, 100px)",
            "repeat(\"0\", 100px)",
        ] {
            assert!(parse_grid_template::<Atom>(bad, 1.0).is_err(), "{bad}");
        }
        let ok = parse_grid_template::<Atom>("repeat(3, 100px)", 1.0).unwrap();
        assert_eq!(ok.0.len(), 1);
        for large in ["repeat(65535, 100px)", "repeat(65536, 100px)", "repeat(99999999999, 100px)"] {
            let (tracks, _) = parse_grid_template::<Atom>(large, 1.0).unwrap();
            let [GridTemplateComponent::Repeat(repeat)] = &tracks[..] else { panic!("{large}") };
            assert_eq!(repeat.count, RepetitionCount::Count(u16::MAX), "{large}");
        }
    }
}
