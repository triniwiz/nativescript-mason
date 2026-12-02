use super::background::{parse_position, PosAxis, Position};
use super::clip_keys::{geometry_box as clip_box, header, point, radius, shape};
use super::buffer_keys::unit;
use super::length::{len_from_dimension, Len};
use super::path::path_commands;
use cssparser::{ParseError, Parser, ParserInput, Token};

type PResult<'i, T> = Result<T, ParseError<'i, ()>>;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GeometryBox {
    #[default]
    BorderBox = 0,
    PaddingBox = 1,
    ContentBox = 2,
    MarginBox = 3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShapeRadius {
    ClosestSide,
    FarthestSide,
    ClosestCorner,
    FarthestCorner,
    Length(Len),
}

/// Corner radii: top-left x y, top-right x y, bottom-right x y, bottom-left x y.
pub type Radii = [Len; 8];

#[derive(Clone, Debug, PartialEq)]
pub enum BasicShape {
    /// Insets top, right, bottom, left.
    Inset([Len; 4], Option<Radii>),
    /// Edges top, right, bottom, left from the top/left; `None` is `auto`.
    Rect([Option<Len>; 4], Option<Radii>),
    /// x, y, width, height.
    Xywh([Len; 4], Option<Radii>),
    Circle(ShapeRadius, Position),
    Ellipse(ShapeRadius, ShapeRadius, Position),
    Polygon { even_odd: bool, points: Vec<(Len, Len)> },
    Path { even_odd: bool, data: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClipPath {
    pub shape: Option<BasicShape>,
    pub reference: GeometryBox,
}

const CENTER: Position = Position { x: PosAxis::CENTER, y: PosAxis::CENTER };

/// `none`, `url()` (no SVG `<clipPath>` here) and invalid values give `None`.
pub fn parse_clip_path(css: &str) -> Option<ClipPath> {
    let mut input = ParserInput::new(css);
    let mut parser = Parser::new(&mut input);
    parser.parse_entirely(parse_value).ok().flatten()
}

fn parse_value<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, Option<ClipPath>> {
    if input.try_parse(|i| i.expect_ident_matching("none")).is_ok() {
        return Ok(None);
    }
    let mut shape = None;
    let mut reference = None;
    while !input.is_exhausted() {
        if reference.is_none() {
            if let Ok(b) = input.try_parse(parse_geometry_box) {
                reference = Some(b);
                continue;
            }
        }
        if shape.is_none() {
            shape = Some(parse_basic_shape(input)?);
            continue;
        }
        return Err(input.new_custom_error(()));
    }
    if shape.is_none() && reference.is_none() {
        return Err(input.new_custom_error(()));
    }
    Ok(Some(ClipPath { shape, reference: reference.unwrap_or_default() }))
}

fn parse_geometry_box<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, GeometryBox> {
    let location = input.current_source_location();
    let ident = input.expect_ident()?;
    Ok(cssparser::match_ignore_ascii_case! { ident,
        "border-box" | "fill-box" | "stroke-box" | "view-box" => GeometryBox::BorderBox,
        "padding-box" => GeometryBox::PaddingBox,
        "content-box" => GeometryBox::ContentBox,
        "margin-box" => GeometryBox::MarginBox,
        _ => return Err(location.new_custom_error(())),
    })
}

/// A length-percentage; a bare number is px, as elsewhere in Mason.
fn shape_len<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, Len> {
    let location = input.current_source_location();
    match *input.next()? {
        Token::Dimension { value, ref unit, .. } => len_from_dimension(value, unit),
        Token::Percentage { unit_value, .. } => Some(Len::percent(unit_value)),
        Token::Number { value, .. } => Some(Len::px(value)),
        _ => None,
    }
    .ok_or_else(|| location.new_custom_error(()))
}

fn non_negative<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, Len> {
    let location = input.current_source_location();
    let len = shape_len(input)?;
    if len.value < 0.0 {
        return Err(location.new_custom_error(()));
    }
    Ok(len)
}

fn parse_basic_shape<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, BasicShape> {
    let location = input.current_source_location();
    let name = input.expect_function()?.clone();
    input.parse_nested_block(|i| {
        cssparser::match_ignore_ascii_case! { &name,
            "inset" => parse_inset(i),
            "rect" => parse_rect(i),
            "xywh" => parse_xywh(i),
            "circle" => parse_circle(i),
            "ellipse" => parse_ellipse(i),
            "polygon" => parse_polygon(i),
            "path" => parse_path(i),
            _ => Err(location.new_custom_error(())),
        }
    })
}

fn expand<T: Copy>(list: &[T]) -> [T; 4] {
    match *list {
        [a] => [a, a, a, a],
        [a, b] => [a, b, a, b],
        [a, b, c] => [a, b, c, b],
        [a, b, c, d] => [a, b, c, d],
        _ => unreachable!(),
    }
}

fn parse_round<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, Option<Radii>> {
    if input.try_parse(|i| i.expect_ident_matching("round")).is_err() {
        return Ok(None);
    }
    let side = |input: &mut Parser<'i, '_>| -> PResult<'i, [Len; 4]> {
        let mut list = vec![non_negative(input)?];
        while list.len() < 4 {
            match input.try_parse(non_negative) {
                Ok(l) => list.push(l),
                Err(_) => break,
            }
        }
        Ok(expand(&list))
    };
    let h = side(input)?;
    let v = if input.try_parse(|i| i.expect_delim('/')).is_ok() { side(input)? } else { h };
    Ok(Some([h[0], v[0], h[1], v[1], h[2], v[2], h[3], v[3]]))
}

fn parse_inset<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, BasicShape> {
    let mut list = vec![shape_len(input)?];
    while list.len() < 4 {
        match input.try_parse(shape_len) {
            Ok(l) => list.push(l),
            Err(_) => break,
        }
    }
    Ok(BasicShape::Inset(expand(&list), parse_round(input)?))
}

fn parse_rect<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, BasicShape> {
    let mut edges = [None; 4];
    for (n, edge) in edges.iter_mut().enumerate() {
        if n > 0 {
            let _ = input.try_parse(|i| i.expect_comma());
        }
        if input.try_parse(|i| i.expect_ident_matching("auto")).is_err() {
            *edge = Some(shape_len(input)?);
        }
    }
    Ok(BasicShape::Rect(edges, parse_round(input)?))
}

fn parse_xywh<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, BasicShape> {
    let v = [shape_len(input)?, shape_len(input)?, non_negative(input)?, non_negative(input)?];
    Ok(BasicShape::Xywh(v, parse_round(input)?))
}

fn parse_radius<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, ShapeRadius> {
    if let Ok(r) = input.try_parse(|i| -> PResult<'i, ShapeRadius> {
        let location = i.current_source_location();
        let ident = i.expect_ident()?;
        Ok(cssparser::match_ignore_ascii_case! { ident,
            "closest-side" => ShapeRadius::ClosestSide,
            "farthest-side" => ShapeRadius::FarthestSide,
            "closest-corner" => ShapeRadius::ClosestCorner,
            "farthest-corner" => ShapeRadius::FarthestCorner,
            _ => return Err(location.new_custom_error(())),
        })
    }) {
        return Ok(r);
    }
    Ok(ShapeRadius::Length(non_negative(input)?))
}

fn parse_at<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, Position> {
    if input.try_parse(|i| i.expect_ident_matching("at")).is_ok() {
        parse_position(input)
    } else {
        Ok(CENTER)
    }
}

fn parse_circle<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, BasicShape> {
    let r = input.try_parse(parse_radius).unwrap_or(ShapeRadius::ClosestSide);
    Ok(BasicShape::Circle(r, parse_at(input)?))
}

fn parse_ellipse<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, BasicShape> {
    let radii = input.try_parse(|i| Ok::<_, ParseError<'i, ()>>((parse_radius(i)?, parse_radius(i)?)));
    let (rx, ry) = radii.unwrap_or((ShapeRadius::ClosestSide, ShapeRadius::ClosestSide));
    Ok(BasicShape::Ellipse(rx, ry, parse_at(input)?))
}

fn parse_fill_rule<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, bool> {
    let location = input.current_source_location();
    let ident = input.expect_ident()?;
    Ok(cssparser::match_ignore_ascii_case! { ident,
        "nonzero" => false,
        "evenodd" => true,
        _ => return Err(location.new_custom_error(())),
    })
}

fn leading_fill_rule<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, bool> {
    Ok(input
        .try_parse(|i| {
            let rule = parse_fill_rule(i)?;
            i.expect_comma()?;
            Ok::<_, ParseError<'i, ()>>(rule)
        })
        .unwrap_or(false))
}

fn parse_polygon<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, BasicShape> {
    let even_odd = leading_fill_rule(input)?;
    let points = input.parse_comma_separated(|i| Ok((shape_len(i)?, shape_len(i)?)))?;
    Ok(BasicShape::Polygon { even_odd, points })
}

fn parse_path<'i>(input: &mut Parser<'i, '_>) -> PResult<'i, BasicShape> {
    let even_odd = leading_fill_rule(input)?;
    let data = input.expect_string()?.to_string();
    Ok(BasicShape::Path { even_odd, data })
}

fn put_u8(b: &mut [u8], at: usize, v: u8) {
    b[at] = v;
}

fn put_u32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_f32(b: &mut [u8], at: usize, v: f32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_len(b: &mut [u8], unit_at: usize, value_at: usize, len: Option<Len>) {
    match len {
        Some(l) => {
            put_u8(b, unit_at, l.unit as u8);
            put_f32(b, value_at, l.value);
        }
        None => put_u8(b, unit_at, unit::ABSENT),
    }
}

const EDGE_UNITS: [usize; 4] = [header::EDGE_0_UNIT, header::EDGE_1_UNIT, header::EDGE_2_UNIT, header::EDGE_3_UNIT];
const EDGES: [usize; 4] = [header::EDGE_0, header::EDGE_1, header::EDGE_2, header::EDGE_3];
const CORNER_UNITS: [usize; 8] = [
    header::CORNER_0_UNIT, header::CORNER_1_UNIT, header::CORNER_2_UNIT, header::CORNER_3_UNIT,
    header::CORNER_4_UNIT, header::CORNER_5_UNIT, header::CORNER_6_UNIT, header::CORNER_7_UNIT,
];
const CORNERS: [usize; 8] = [
    header::CORNER_0, header::CORNER_1, header::CORNER_2, header::CORNER_3,
    header::CORNER_4, header::CORNER_5, header::CORNER_6, header::CORNER_7,
];

fn put_edges(b: &mut [u8], edges: [Option<Len>; 4], radii: &Option<Radii>) {
    for (i, e) in edges.into_iter().enumerate() {
        put_len(b, EDGE_UNITS[i], EDGES[i], e);
    }
    if let Some(r) = radii {
        put_u8(b, header::ROUND, 1);
        for (i, l) in r.iter().enumerate() {
            put_len(b, CORNER_UNITS[i], CORNERS[i], Some(*l));
        }
    }
}

fn put_radius(b: &mut [u8], kind_at: usize, unit_at: usize, value_at: usize, r: ShapeRadius) {
    let (kind, len) = match r {
        ShapeRadius::ClosestSide => (radius::CLOSEST_SIDE, None),
        ShapeRadius::FarthestSide => (radius::FARTHEST_SIDE, None),
        ShapeRadius::ClosestCorner => (radius::CLOSEST_CORNER, None),
        ShapeRadius::FarthestCorner => (radius::FARTHEST_CORNER, None),
        ShapeRadius::Length(l) => (radius::LENGTH, Some(l)),
    };
    put_u8(b, kind_at, kind);
    put_len(b, unit_at, value_at, len);
}

fn put_center(b: &mut [u8], p: &Position) {
    put_f32(b, header::CENTER_X_FRACTION, p.x.fraction);
    put_len(b, header::CENTER_X_UNIT, header::CENTER_X_OFFSET, Some(p.x.offset));
    put_f32(b, header::CENTER_Y_FRACTION, p.y.fraction);
    put_len(b, header::CENTER_Y_UNIT, header::CENTER_Y_OFFSET, Some(p.y.offset));
}

pub fn encode_clip_path(clip: &ClipPath) -> Vec<u8> {
    let (points, commands, data): (&[(Len, Len)], Vec<f32>, &str) = match &clip.shape {
        Some(BasicShape::Polygon { points, .. }) => (points, Vec::new(), ""),
        Some(BasicShape::Path { data, .. }) => (&[], path_commands(data), data),
        _ => (&[], Vec::new(), ""),
    };
    let points_at = header::STRIDE;
    let commands_at = points_at + points.len() * point::STRIDE;
    let data_at = commands_at + commands.len() * 4;
    let mut b = vec![0u8; data_at + data.len()];
    put_u8(&mut b, header::BOX, match clip.reference {
        GeometryBox::BorderBox => clip_box::BORDER_BOX,
        GeometryBox::PaddingBox => clip_box::PADDING_BOX,
        GeometryBox::ContentBox => clip_box::CONTENT_BOX,
        GeometryBox::MarginBox => clip_box::MARGIN_BOX,
    });
    put_u8(&mut b, header::RADIUS_X_UNIT, unit::ABSENT);
    put_u8(&mut b, header::RADIUS_Y_UNIT, unit::ABSENT);
    let kind = match &clip.shape {
        None => shape::NONE,
        Some(BasicShape::Inset(e, r)) => {
            put_edges(&mut b, e.map(Some), r);
            shape::INSET
        }
        Some(BasicShape::Rect(e, r)) => {
            put_edges(&mut b, *e, r);
            shape::RECT
        }
        Some(BasicShape::Xywh(e, r)) => {
            put_edges(&mut b, e.map(Some), r);
            shape::XYWH
        }
        Some(BasicShape::Circle(r, at)) => {
            put_radius(&mut b, header::RADIUS_X_KIND, header::RADIUS_X_UNIT, header::RADIUS_X, *r);
            put_center(&mut b, at);
            shape::CIRCLE
        }
        Some(BasicShape::Ellipse(rx, ry, at)) => {
            put_radius(&mut b, header::RADIUS_X_KIND, header::RADIUS_X_UNIT, header::RADIUS_X, *rx);
            put_radius(&mut b, header::RADIUS_Y_KIND, header::RADIUS_Y_UNIT, header::RADIUS_Y, *ry);
            put_center(&mut b, at);
            shape::ELLIPSE
        }
        Some(BasicShape::Polygon { even_odd, .. }) => {
            put_u8(&mut b, header::EVEN_ODD, *even_odd as u8);
            shape::POLYGON
        }
        Some(BasicShape::Path { even_odd, .. }) => {
            put_u8(&mut b, header::EVEN_ODD, *even_odd as u8);
            shape::PATH
        }
    };
    put_u8(&mut b, header::SHAPE, kind);
    put_u32(&mut b, header::POINT_COUNT, points.len() as u32);
    put_u32(&mut b, header::COMMAND_COUNT, commands.len() as u32);
    put_u32(&mut b, header::PATH_BYTES, data.len() as u32);
    for (i, (x, y)) in points.iter().enumerate() {
        let p = &mut b[points_at + i * point::STRIDE..points_at + (i + 1) * point::STRIDE];
        put_len(p, point::X_UNIT, point::X, Some(*x));
        put_len(p, point::Y_UNIT, point::Y, Some(*y));
    }
    for (i, c) in commands.iter().enumerate() {
        put_f32(&mut b, commands_at + i * 4, *c);
    }
    b[data_at..].copy_from_slice(data.as_bytes());
    b
}

/// The clip-path buffer for a value; empty when nothing clips.
pub fn clip_path_buffer(css: &str) -> Vec<u8> {
    parse_clip_path(css).map(|c| encode_clip_path(&c)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::super::length::LenUnit;
    use super::*;

    fn shape_of(css: &str) -> BasicShape {
        parse_clip_path(css).unwrap().shape.unwrap()
    }

    fn f32_at(b: &[u8], at: usize) -> f32 {
        f32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn none_url_and_invalid() {
        assert_eq!(parse_clip_path("none"), None);
        assert_eq!(parse_clip_path("url(#c)"), None);
        assert_eq!(parse_clip_path("inset(10px) inset(5px)"), None);
        assert_eq!(parse_clip_path("border-box padding-box"), None);
        assert_eq!(parse_clip_path("blob(1px)"), None);
        assert_eq!(parse_clip_path(""), None);
        assert!(clip_path_buffer("none").is_empty());
    }

    #[test]
    fn box_alone_and_order() {
        let c = parse_clip_path("padding-box").unwrap();
        assert_eq!(c, ClipPath { shape: None, reference: GeometryBox::PaddingBox });
        let c = parse_clip_path("content-box circle()").unwrap();
        assert_eq!(c.reference, GeometryBox::ContentBox);
        assert_eq!(parse_clip_path("circle() view-box").unwrap().reference, GeometryBox::BorderBox);
    }

    #[test]
    fn inset_expands_and_rounds() {
        let BasicShape::Inset(e, r) = shape_of("inset(10px 20% round 5px / 2px 3px)") else { panic!() };
        assert_eq!(e, [Len::px(10.0), Len::percent(0.2), Len::px(10.0), Len::percent(0.2)]);
        let r = r.unwrap();
        assert_eq!(r[0], Len::px(5.0));
        assert_eq!(r[1], Len::px(2.0));
        assert_eq!(r[3], Len::px(3.0));
        assert_eq!(r[7], Len::px(3.0));
        assert_eq!(parse_clip_path("inset(1px 2px 3px 4px 5px)"), None);
        assert_eq!(parse_clip_path("inset(1px round -2px)"), None);
    }

    #[test]
    fn bare_numbers_are_px() {
        let BasicShape::Inset(e, _) = shape_of("inset(10)") else { panic!() };
        assert_eq!(e[0], Len::px(10.0));
    }

    #[test]
    fn rect_auto_and_xywh() {
        let BasicShape::Rect(e, _) = shape_of("rect(auto 50% 2em auto)") else { panic!() };
        assert_eq!(e, [None, Some(Len::percent(0.5)), Some(Len { unit: LenUnit::Em, value: 2.0 }), None]);
        let BasicShape::Rect(e, _) = shape_of("rect(1px, 2px, 3px, 4px)") else { panic!() };
        assert_eq!(e[3], Some(Len::px(4.0)));
        let BasicShape::Xywh(v, r) = shape_of("xywh(1px 2px 50% 3px round 4px)") else { panic!() };
        assert_eq!(v[2], Len::percent(0.5));
        assert!(r.is_some());
        assert_eq!(parse_clip_path("xywh(1px 2px -3px 4px)"), None);
    }

    #[test]
    fn circle_and_ellipse() {
        assert_eq!(shape_of("circle()"), BasicShape::Circle(ShapeRadius::ClosestSide, CENTER));
        let BasicShape::Circle(r, at) = shape_of("circle(50px at right 10px top)") else { panic!() };
        assert_eq!(r, ShapeRadius::Length(Len::px(50.0)));
        assert_eq!(at.x.fraction, 1.0);
        assert_eq!(at.x.offset, Len::px(-10.0));
        assert_eq!(at.y.fraction, 0.0);
        let BasicShape::Ellipse(rx, ry, _) = shape_of("ellipse(farthest-side 20% at 0 0)") else { panic!() };
        assert_eq!(rx, ShapeRadius::FarthestSide);
        assert_eq!(ry, ShapeRadius::Length(Len::percent(0.2)));
        assert_eq!(parse_clip_path("ellipse(10px)"), None);
        assert_eq!(parse_clip_path("circle(-1px)"), None);
    }

    #[test]
    fn polygon_and_path() {
        let BasicShape::Polygon { even_odd, points } = shape_of("polygon(evenodd, 0 0, 100% 0, 50% 100%)") else { panic!() };
        assert!(even_odd);
        assert_eq!(points.len(), 3);
        assert_eq!(points[2], (Len::percent(0.5), Len::percent(1.0)));
        assert_eq!(parse_clip_path("polygon(0 0, 1px)"), None);
        let BasicShape::Path { even_odd, data } = shape_of("path(nonzero, 'M0 0 L10 0 Z')") else { panic!() };
        assert!(!even_odd);
        assert_eq!(data, "M0 0 L10 0 Z");
        assert_eq!(parse_clip_path("path(M0 0)"), None);
    }

    #[test]
    fn buffer_layout() {
        let b = clip_path_buffer("inset(1px 2em round 10%) margin-box");
        assert_eq!(b[header::SHAPE], shape::INSET);
        assert_eq!(b[header::BOX], clip_box::MARGIN_BOX);
        assert_eq!(b[header::ROUND], 1);
        assert_eq!(b[header::EDGE_1_UNIT], unit::EM);
        assert_eq!(f32_at(&b, header::EDGE_1), 2.0);
        assert_eq!(b[header::CORNER_5_UNIT], unit::PERCENT);
        assert_eq!(f32_at(&b, header::CORNER_5), 0.1);

        let b = clip_path_buffer("rect(auto 1px 2px auto)");
        assert_eq!(b[header::EDGE_0_UNIT], unit::ABSENT);
        assert_eq!(b[header::ROUND], 0);

        let b = clip_path_buffer("polygon(1px 2px, 3% 4px)");
        assert_eq!(u32_at(&b, header::POINT_COUNT), 2);
        let p1 = &b[header::STRIDE + point::STRIDE..];
        assert_eq!(p1[point::X_UNIT], unit::PERCENT);
        assert_eq!(f32_at(p1, point::Y), 4.0);

        let b = clip_path_buffer("path(evenodd, \"M1 2 Z\")");
        assert_eq!(b[header::EVEN_ODD], 1);
        assert_eq!(u32_at(&b, header::COMMAND_COUNT), 4);
        assert_eq!(f32_at(&b, header::STRIDE + 4), 1.0);
        assert_eq!(&b[b.len() - 6..], b"M1 2 Z");

        let b = clip_path_buffer("ellipse(closest-corner 5px)");
        assert_eq!(b[header::RADIUS_X_KIND], radius::CLOSEST_CORNER);
        assert_eq!(b[header::RADIUS_X_UNIT], unit::ABSENT);
        assert_eq!(b[header::RADIUS_Y_KIND], radius::LENGTH);
        assert_eq!(f32_at(&b, header::CENTER_X_FRACTION), 0.5);
    }
}
