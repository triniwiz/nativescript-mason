use super::*;
use crate::css::path::segments;
use crate::css::path::PathSegment::{self, Close, Cubic, Line, Move, Quad};

const EPS: f32 = 1e-3;

// Bootstrap Icons v1.11 (MIT), verbatim from github.com/twbs/icons.
const HOUSE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" fill="currentColor" class="bi bi-house" viewBox="0 0 16 16">
  <path d="M8.707 1.5a1 1 0 0 0-1.414 0L.646 8.146a.5.5 0 0 0 .708.708L2 8.207V13.5A1.5 1.5 0 0 0 3.5 15h9a1.5 1.5 0 0 0 1.5-1.5V8.207l.646.647a.5.5 0 0 0 .708-.708L13 5.793V2.5a.5.5 0 0 0-.5-.5h-1a.5.5 0 0 0-.5.5v1.293zM13 7.207V13.5a.5.5 0 0 1-.5.5h-9a.5.5 0 0 1-.5-.5V7.207l5-5z"/>
</svg>"#;
const GRID: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" fill="currentColor" class="bi bi-grid" viewBox="0 0 16 16">
  <path d="M1 2.5A1.5 1.5 0 0 1 2.5 1h3A1.5 1.5 0 0 1 7 2.5v3A1.5 1.5 0 0 1 5.5 7h-3A1.5 1.5 0 0 1 1 5.5zM2.5 2a.5.5 0 0 0-.5.5v3a.5.5 0 0 0 .5.5h3a.5.5 0 0 0 .5-.5v-3a.5.5 0 0 0-.5-.5zm6.5.5A1.5 1.5 0 0 1 10.5 1h3A1.5 1.5 0 0 1 15 2.5v3A1.5 1.5 0 0 1 13.5 7h-3A1.5 1.5 0 0 1 9 5.5zm1.5-.5a.5.5 0 0 0-.5.5v3a.5.5 0 0 0 .5.5h3a.5.5 0 0 0 .5-.5v-3a.5.5 0 0 0-.5-.5zM1 10.5A1.5 1.5 0 0 1 2.5 9h3A1.5 1.5 0 0 1 7 10.5v3A1.5 1.5 0 0 1 5.5 15h-3A1.5 1.5 0 0 1 1 13.5zm1.5-.5a.5.5 0 0 0-.5.5v3a.5.5 0 0 0 .5.5h3a.5.5 0 0 0 .5-.5v-3a.5.5 0 0 0-.5-.5zm6.5.5A1.5 1.5 0 0 1 10.5 9h3a1.5 1.5 0 0 1 1.5 1.5v3a1.5 1.5 0 0 1-1.5 1.5h-3A1.5 1.5 0 0 1 9 13.5zm1.5-.5a.5.5 0 0 0-.5.5v3a.5.5 0 0 0 .5.5h3a.5.5 0 0 0 .5-.5v-3a.5.5 0 0 0-.5-.5z"/>
</svg>"#;
const LAYERS: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" fill="currentColor" class="bi bi-layers" viewBox="0 0 16 16">
  <path d="M8.235 1.559a.5.5 0 0 0-.47 0l-7.5 4a.5.5 0 0 0 0 .882L3.188 8 .264 9.559a.5.5 0 0 0 0 .882l7.5 4a.5.5 0 0 0 .47 0l7.5-4a.5.5 0 0 0 0-.882L12.813 8l2.922-1.559a.5.5 0 0 0 0-.882zm3.515 7.008L14.438 10 8 13.433 1.562 10 4.25 8.567l3.515 1.874a.5.5 0 0 0 .47 0zM8 9.433 1.562 6 8 2.567 14.438 6z"/>
</svg>"#;
const CHECK_LG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" fill="currentColor" class="bi bi-check-lg" viewBox="0 0 16 16">
  <path d="M12.736 3.97a.733.733 0 0 1 1.047 0c.286.289.29.756.01 1.05L7.88 12.01a.733.733 0 0 1-1.065.02L3.217 8.384a.757.757 0 0 1 0-1.06.733.733 0 0 1 1.047 0l3.052 3.093 5.4-6.425z"/>
</svg>"#;
const CIRCLE_HALF: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" fill="currentColor" class="bi bi-circle-half" viewBox="0 0 16 16">
  <path d="M8 15A7 7 0 1 0 8 1zm0 1A8 8 0 1 1 8 0a8 8 0 0 1 0 16"/>
</svg>"#;

// Bootstrap 5.3's own CSS data URIs, percent-decoded.
const BS_SELECT_CHEVRON: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'><path fill='none' stroke='#343a40' stroke-linecap='round' stroke-linejoin='round' stroke-width='2' d='m2 5 6 6 6-6'/></svg>";
const BS_CHECK: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 20 20'><path fill='none' stroke='black' stroke-linecap='round' stroke-linejoin='round' stroke-width='2' d='m5.5 10 3 3 6-6'/></svg>";
const BS_ACCORDION: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'><path fill='none' stroke='#00000080' stroke-linecap='round' stroke-linejoin='round' stroke-width='2' d='m2 5 6 6 6-6'/></svg>";
const BS_NAVBAR_TOGGLER: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 30 30'><path stroke='rgba(33, 37, 41, 0.75)' stroke-linecap='round' stroke-miterlimit='10' stroke-width='2' d='M4 7h22M4 15h22M4 23h22'/></svg>";

/// Each character a 0.5em x 0.7em box sitting on the baseline; spaces draw nothing.
struct BoxShaper;

impl TextShaper for BoxShaper {
    fn shape(&mut self, text: &str, font: &SvgFont<'_>, letter_spacing: f32, word_spacing: f32) -> SvgTextRun {
        let mut commands = Vec::new();
        let mut pen = 0f32;
        let w = font.size * 0.5;
        let h = font.size * 0.7;
        for ch in text.chars() {
            if ch == ' ' {
                pen += w + word_spacing;
            } else {
                for s in [Move(pen, -h), Line(pen + w, -h), Line(pen + w, 0.0), Line(pen, 0.0), Close] {
                    s.push_to(&mut commands);
                }
                pen += w;
            }
            pen += letter_spacing;
        }
        SvgTextRun { commands, advance: pen, ascent: font.size * 0.8, descent: font.size * 0.2, x_height: font.size * 0.5 }
    }
}

fn doc(svg: &str) -> SvgDocument {
    parse_document(svg, &mut BoxShaper).expect("no document")
}

fn try_doc(svg: &str) -> Option<SvgDocument> {
    parse_document(svg, &mut BoxShaper)
}

fn shapes(d: &SvgDocument) -> Vec<&SvgShape> {
    d.shapes().collect()
}

fn shapes_in(ops: &[SvgOp]) -> Vec<&SvgShape> {
    ops.iter()
        .filter_map(|op| match op {
            SvgOp::Shape(s) => Some(s),
            _ => None,
        })
        .collect()
}

fn segs(c: &[f32]) -> Vec<PathSegment> {
    segments(c).collect()
}

fn path(d: &str) -> Vec<PathSegment> {
    segs(&parse_path_data(d))
}

/// Bounds of the drawn outline, sampling curves finely.
fn bounds(commands: &[f32]) -> Bounds {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f32::MAX, f32::MAX, -f32::MAX, -f32::MAX);
    let mut add = |x: f32, y: f32| {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    };
    let (mut px, mut py) = (0f32, 0f32);
    for s in segments(commands) {
        match s {
            Move(x, y) | Line(x, y) => {
                add(x, y);
                px = x;
                py = y;
            }
            Cubic(x1, y1, x2, y2, x, y) => {
                for i in 1..=64 {
                    let t = i as f32 / 64.0;
                    let u = 1.0 - t;
                    add(
                        u * u * u * px + 3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t * x,
                        u * u * u * py + 3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t * y,
                    );
                }
                px = x;
                py = y;
            }
            Quad(x1, y1, x, y) => {
                for i in 1..=64 {
                    let t = i as f32 / 64.0;
                    let u = 1.0 - t;
                    add(u * u * px + 2.0 * u * t * x1 + t * t * x, u * u * py + 2.0 * u * t * y1 + t * t * y);
                }
                px = x;
                py = y;
            }
            Close => {}
        }
    }
    [min_x, min_y, max_x, max_y]
}

fn cubic_at(p0x: f32, p0y: f32, c: PathSegment, t: f32) -> (f32, f32) {
    let Cubic(x1, y1, x2, y2, x, y) = c else { panic!("not a cubic: {c:?}") };
    let u = 1.0 - t;
    (
        u * u * u * p0x + 3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t * x,
        u * u * u * p0y + 3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t * y,
    )
}

#[track_caller]
fn assert_close(expected: f32, actual: f32, tol: f32) {
    assert!((expected - actual).abs() <= tol, "expected {expected}, got {actual} (tolerance {tol})");
}

#[track_caller]
fn assert_point(ex: f32, ey: f32, actual: Option<(f32, f32)>, tol: f32) {
    let (x, y) = actual.expect("no point");
    assert_close(ex, x, tol);
    assert_close(ey, y, tol);
}

#[track_caller]
fn assert_bounds(expected: Bounds, actual: Bounds, tol: f32) {
    for k in 0..4 {
        assert!((expected[k] - actual[k]).abs() <= tol, "bounds {actual:?} vs {expected:?} (tolerance {tol})");
    }
}

fn gradient_of(p: &SvgPaint) -> &SvgGradient {
    match p {
        SvgPaint::Gradient(g) => g,
        _ => panic!("not a gradient: {p:?}"),
    }
}

fn pattern_of(p: &SvgPaint) -> &SvgPattern {
    match p {
        SvgPaint::Pattern(p) => p,
        _ => panic!("not a pattern: {p:?}"),
    }
}

fn masked(op: &SvgOp) -> (&SvgMask, &[SvgOp]) {
    match op {
        SvgOp::Masked { mask, content } => (mask, content),
        _ => panic!("not masked: {op:?}"),
    }
}

fn begin_clip(op: &SvgOp) -> &SvgClip {
    match op {
        SvgOp::BeginClip(c) => c,
        _ => panic!("not a clip: {op:?}"),
    }
}

fn apply(t: &Affine, x: f32, y: f32) -> Option<(f32, f32)> {
    Some((t[0] * x + t[2] * y + t[4], t[1] * x + t[3] * y + t[5]))
}

#[test]
fn move_line_absolute_and_relative() {
    assert_eq!(path("M1 2 L3 4 m1 2 l1 1"), vec![Move(1.0, 2.0), Line(3.0, 4.0), Move(4.0, 6.0), Line(5.0, 7.0)]);
}

#[test]
fn implicit_lineto_after_moveto() {
    // Extra pairs after M are absolute linetos, after m relative ones.
    assert_eq!(path("m2 5 6 6 6-6"), vec![Move(2.0, 5.0), Line(8.0, 11.0), Line(14.0, 5.0)]);
    assert_eq!(path("M0 0 1 1 2 0"), vec![Move(0.0, 0.0), Line(1.0, 1.0), Line(2.0, 0.0)]);
}

#[test]
fn horizontal_vertical_and_implicit_repeats() {
    assert_eq!(
        path("M1 1H5V4h-2v-2-1"),
        vec![Move(1.0, 1.0), Line(5.0, 1.0), Line(5.0, 4.0), Line(3.0, 4.0), Line(3.0, 2.0), Line(3.0, 1.0)]
    );
}

#[test]
fn compact_numbers() {
    assert_eq!(path("M1.5.5L-1-2L1e1,2E-2L.5.25"), vec![Move(1.5, 0.5), Line(-1.0, -2.0), Line(10.0, 0.02), Line(0.5, 0.25)]);
}

#[test]
fn close_returns_to_subpath_start_and_next_segment_starts_there() {
    assert_eq!(path("M10 10 l5 0 z l0 5"), vec![Move(10.0, 10.0), Line(15.0, 10.0), Close, Move(10.0, 10.0), Line(10.0, 15.0)]);
}

#[test]
fn cubic_and_smooth_cubic() {
    let c = path("M0 0 C1 2 3 4 5 6 S9 10 11 12 s1 1 2 2");
    assert_eq!(c[0], Move(0.0, 0.0));
    assert_eq!(c[1], Cubic(1.0, 2.0, 3.0, 4.0, 5.0, 6.0));
    // First control point reflects (3,4) about (5,6).
    assert_eq!(c[2], Cubic(7.0, 8.0, 9.0, 10.0, 11.0, 12.0));
    // Relative: reflect (9,10) about (11,12) -> (13,14); ctrl2 = (12,13); end = (13,14).
    assert_eq!(c[3], Cubic(13.0, 14.0, 12.0, 13.0, 13.0, 14.0));
}

#[test]
fn smooth_cubic_without_previous_cubic_uses_current_point() {
    assert_eq!(path("M0 0S1 1 2 0"), vec![Move(0.0, 0.0), Cubic(0.0, 0.0, 1.0, 1.0, 2.0, 0.0)]);
}

#[test]
fn quadratic_and_smooth_quadratic() {
    let c = path("M0 0 Q5 10 10 0 T20 0 t10 0 q1 1 2 0");
    assert_eq!(c[1], Quad(5.0, 10.0, 10.0, 0.0));
    assert_eq!(c[2], Quad(15.0, -10.0, 20.0, 0.0));
    assert_eq!(c[3], Quad(25.0, 10.0, 30.0, 0.0));
    assert_eq!(c[4], Quad(31.0, 1.0, 32.0, 0.0));
}

#[test]
fn implicit_repeats_of_curves() {
    let c = path("M0 0c1 1 2 1 3 0 1 1 2 1 3 0");
    assert_eq!(c.len(), 3);
    assert_eq!(c[2], Cubic(4.0, 1.0, 5.0, 1.0, 6.0, 0.0));
}

#[test]
fn errors_keep_the_valid_prefix() {
    assert_eq!(path("M0 0 L10 10 L20"), vec![Move(0.0, 0.0), Line(10.0, 10.0)]);
    assert_eq!(path("L10 10"), vec![]);
    assert_eq!(path("M0 0 H1 Z 5 5"), vec![Move(0.0, 0.0), Line(1.0, 0.0), Close]);
    assert_eq!(path("M0 0 X 5"), vec![Move(0.0, 0.0)]);
}

#[test]
fn semicircle_arc_passes_through_the_top() {
    let d = parse_path_data("M0 0 A10 10 0 0 1 20 0");
    let c = segs(&d);
    assert_eq!(c.len(), 3); // move + two quarter cubics
    assert_point(10.0, -10.0, c[1].end(), EPS);
    assert_point(20.0, 0.0, c[2].end(), EPS);
    assert_bounds([0.0, -10.0, 20.0, 0.0], bounds(&d), 0.01);
}

#[test]
fn sweep_flag_picks_the_other_side() {
    assert_point(10.0, 10.0, path("M0 0 A10 10 0 0 0 20 0")[1].end(), EPS);
}

#[test]
fn compact_arc_flags() {
    // a rx ry rot large sweep x y with the flags and x run together: `0110` = 0, 1, 10.
    let c = path("M0 0a10 10 0 0110 10");
    assert_eq!(c.len(), 2);
    assert_point(10.0, 10.0, c[1].end(), EPS);
    // Quarter of the circle centred at (0, 10): midpoint at 45 degrees.
    let half = 0.5f32.sqrt() * 10.0;
    assert_point(half, 10.0 - half, Some(cubic_at(0.0, 0.0, c[1], 0.5)), 0.01);
}

#[test]
fn large_arc_flag() {
    // Same chord, large arc, negative sweep: three quarters of the circle centred at (0, 10).
    let d = parse_path_data("M0 0 A10 10 0 1 0 10 10");
    let c = segs(&d);
    assert_eq!(c.len(), 4);
    assert_point(-10.0, 10.0, c[1].end(), EPS);
    assert_point(0.0, 20.0, c[2].end(), EPS);
    assert_point(10.0, 10.0, c[3].end(), EPS);
    assert_bounds([-10.0, 0.0, 10.0, 20.0], bounds(&d), 0.01);
}

#[test]
fn too_small_radii_are_scaled_up() {
    let d = parse_path_data("M0 0 A1 1 0 0 1 20 0");
    assert_point(10.0, -10.0, segs(&d)[1].end(), 0.01);
    assert_bounds([0.0, -10.0, 20.0, 0.0], bounds(&d), 0.01);
}

#[test]
fn rotated_elliptical_arc() {
    // rx 20 turned 90 degrees runs along y; ry 10 along x.
    let d = parse_path_data("M0 0 A20 10 90 0 1 0 40");
    assert_point(0.0, 40.0, segs(&d).last().unwrap().end(), EPS);
    assert_bounds([0.0, 0.0, 10.0, 40.0], bounds(&d), 0.02);
}

#[test]
fn degenerate_arcs() {
    assert_eq!(path("M0 0 A0 4 0 0 1 5 5"), vec![Move(0.0, 0.0), Line(5.0, 5.0)]);
    assert_eq!(path("M3 3 A4 4 0 0 1 3 3"), vec![Move(3.0, 3.0)]);
}

#[test]
fn rect_circle_ellipse_line_polys() {
    let d = doc(r#"<svg viewBox="0 0 100 100">
        <rect x="1" y="2" width="10" height="20"/>
        <rect x="0" y="0" width="10" height="10" rx="20"/>
        <circle cx="50" cy="50" r="10"/>
        <ellipse cx="50" cy="50" rx="20" ry="5"/>
        <line x1="0" y1="0" x2="10" y2="10" stroke="red"/>
        <polyline points="0,0 10,0 10,10 5"/>
        <polygon points="0 0 10 0 10 10"/>
      </svg>"#);
    let s = shapes(&d);
    assert_eq!(s.len(), 7);
    assert_eq!(segs(&s[0].commands), vec![Move(1.0, 2.0), Line(11.0, 2.0), Line(11.0, 22.0), Line(1.0, 22.0), Close]);
    // rx alone also sets ry; both clamp to half the size, so this is a circle.
    assert_bounds([0.0, 0.0, 10.0, 10.0], bounds(&s[1].commands), 0.01);
    assert!(segs(&s[1].commands).iter().any(|c| matches!(c, Cubic(..))));
    assert_bounds([40.0, 40.0, 60.0, 60.0], bounds(&s[2].commands), 0.01);
    assert_bounds([30.0, 45.0, 70.0, 55.0], bounds(&s[3].commands), 0.01);
    assert_eq!(s[4].fill, SvgPaint::None); // a line is never filled
    assert_eq!(s[4].stroke, SvgPaint::Color(0xFFFF0000));
    // The odd coordinate is dropped; polylines stay open, polygons close.
    assert_eq!(segs(&s[5].commands), vec![Move(0.0, 0.0), Line(10.0, 0.0), Line(10.0, 10.0)]);
    assert_eq!(segs(&s[6].commands).last(), Some(&Close));
}

#[test]
fn rounded_rect_corners() {
    let d = rect_commands(0.0, 0.0, 20.0, 10.0, Some(4.0), None);
    let c = segs(&d);
    assert_eq!(c[0], Move(4.0, 0.0));
    assert_eq!(c[1], Line(16.0, 0.0));
    assert_point(20.0, 4.0, c[2].end(), EPS);
    assert_bounds([0.0, 0.0, 20.0, 10.0], bounds(&d), 0.01);
}

#[test]
fn empty_shapes_are_skipped() {
    let d = doc(r#"<svg viewBox="0 0 10 10"><rect width="0" height="5"/><circle r="0"/><path d=""/></svg>"#);
    assert_eq!(d.shapes().count(), 0);
}

#[test]
fn fill_rule_even_odd_and_nonzero() {
    let d = doc(r#"<svg viewBox="0 0 10 10" fill-rule="evenodd">
        <path d="M0 0h10v10H0z"/>
        <path fill-rule="nonzero" d="M0 0h10v10H0z"/>
        <g><path style="fill-rule: nonzero" d="M0 0h1v1H0z"/></g>
      </svg>"#);
    let s = shapes(&d);
    assert!(s[0].even_odd);
    assert!(!s[1].even_odd);
    assert!(!s[2].even_odd);
}

#[test]
fn groups_inherit_fill_and_stroke() {
    let d = doc(r#"<svg viewBox="0 0 10 10">
        <g fill="red" stroke="blue" stroke-width="3" stroke-linecap="square">
          <rect width="1" height="1"/>
          <g fill="none" stroke-linejoin="bevel"><rect width="1" height="1"/></g>
          <rect width="1" height="1" style="fill:#00ff00;stroke:none"/>
        </g>
        <rect width="1" height="1"/>
      </svg>"#);
    let s = shapes(&d);
    assert_eq!(s[0].fill, SvgPaint::Color(0xFFFF0000));
    assert_eq!(s[0].stroke, SvgPaint::Color(0xFF0000FF));
    assert_eq!(s[0].stroke_width, 3.0);
    assert_eq!(s[0].line_cap, SvgLineCap::Square);
    assert_eq!(s[1].fill, SvgPaint::None);
    assert_eq!(s[1].line_join, SvgLineJoin::Bevel);
    assert_eq!(s[2].fill, SvgPaint::Color(0xFF00FF00));
    assert!(!s[2].has_stroke());
    // Defaults outside the group: black fill, no stroke.
    assert_eq!(s[3].fill, SvgPaint::Color(0xFF000000));
    assert_eq!(s[3].stroke, SvgPaint::None);
}

#[test]
fn stroke_attributes() {
    let d = doc(r##"<svg viewBox="0 0 10 10"><path d="M0 0L5 5" fill="none" stroke="#123456" stroke-width="2.5"
        stroke-opacity=".5" stroke-linecap="round" stroke-linejoin="round" stroke-miterlimit="10"
        stroke-dasharray="1 2 3" stroke-dashoffset="1"/></svg>"##);
    let s = shapes(&d);
    assert_eq!(s.len(), 1);
    let s = s[0];
    assert!(!s.has_fill());
    assert_eq!(s.stroke, SvgPaint::Color(0xFF123456));
    assert_eq!(s.stroke_width, 2.5);
    assert_eq!(s.stroke_opacity, 0.5);
    assert_eq!(s.line_cap, SvgLineCap::Round);
    assert_eq!(s.line_join, SvgLineJoin::Round);
    assert_eq!(s.miter_limit, 10.0);
    // An odd dash list repeats to an even one.
    assert_eq!(s.dash_array, Some(vec![1.0, 2.0, 3.0, 1.0, 2.0, 3.0]));
    assert_eq!(s.dash_offset, 1.0);
}

#[test]
fn opacity_folds_into_a_single_paint_and_groups_otherwise() {
    let d = doc(r#"<svg viewBox="0 0 10 10">
        <rect width="1" height="1" opacity=".5" fill-opacity=".5"/>
        <rect width="1" height="1" opacity=".5" stroke="red"/>
        <g opacity="0.25"><rect width="1" height="1"/></g>
      </svg>"#);
    let ops = &d.ops;
    let SvgOp::Shape(first) = &ops[0] else { panic!() };
    assert_close(0.25, first.fill_opacity, 1e-6);
    assert_eq!(ops[1], SvgOp::BeginGroup(0.5));
    assert!(matches!(ops[2], SvgOp::Shape(_)));
    assert_eq!(ops[3], SvgOp::EndGroup);
    assert_eq!(ops[4], SvgOp::BeginGroup(0.25));
    assert!(matches!(ops[5], SvgOp::Shape(_)));
    assert_eq!(ops[6], SvgOp::EndGroup);
}

#[test]
fn current_color_is_left_for_the_element_unless_the_svg_sets_color() {
    let d = doc(HOUSE);
    assert!(d.uses_current_color);
    assert_eq!(shapes(&d)[0].fill, SvgPaint::CurrentColor);

    let own = doc(r##"<svg viewBox="0 0 1 1" color="#ff0000"><path fill="currentColor" stroke="currentColor" d="M0 0h1v1z"/></svg>"##);
    assert!(!own.uses_current_color);
    let s = shapes(&own);
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].fill, SvgPaint::Color(0xFFFF0000));
    assert_eq!(s[0].stroke, SvgPaint::Color(0xFFFF0000));
}

#[test]
fn url_paint_uses_its_fallback() {
    let d = doc(r##"<svg viewBox="0 0 1 1"><defs><pattern id="p"/></defs>
        <path fill="url(#p) blue" d="M0 0h1v1z"/><path fill="url(#p)" stroke="red" d="M0 0h1v1z"/></svg>"##);
    let s = shapes(&d);
    assert_eq!(s.len(), 2);
    assert_eq!(s[0].fill, SvgPaint::Color(0xFF0000FF));
    assert_eq!(s[1].fill, SvgPaint::None);
}

#[test]
fn invalid_paint_keeps_the_inherited_one() {
    let d = doc(r#"<svg viewBox="0 0 1 1" fill="red"><path fill="notacolor" d="M0 0h1v1z"/></svg>"#);
    assert_eq!(shapes(&d)[0].fill, SvgPaint::Color(0xFFFF0000));
}

#[test]
fn non_rendered_content_is_skipped() {
    let d = doc(r#"<?xml version="1.0"?><!DOCTYPE svg><!-- <path d="M0 0h9v9z"/> -->
      <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">
        <title>t</title><defs><path d="M0 0h1v1z"/></defs>
        <clipPath id="c"><rect width="5" height="5"/></clipPath>
        <path d="M0 0h2v2z"><title>has a child</title></path>
        <g display="none"><path d="M0 0h3v3z"/></g>
        <path visibility="hidden" d="M0 0h4v4z"/>
        <text> <tspan display="none">skip</tspan> </text>
      </svg>"#);
    let s = shapes(&d);
    assert_eq!(s.len(), 1);
    assert_eq!(segs(&s[0].commands)[1], Line(2.0, 0.0));
}

#[test]
fn transforms() {
    let d = doc(r#"<svg viewBox="0 0 10 10"><g transform="translate(2 3)"><rect width="1" height="1" transform="scale(2)"/></g>
        <rect width="1" height="1" transform="rotate(90 5 5)"/></svg>"#);
    let s = shapes(&d);
    assert_eq!(s[0].transform, [2.0, 0.0, 0.0, 2.0, 2.0, 3.0]);
    // rotate(90, 5, 5) maps (0,0) to (10,0).
    assert_point(10.0, 0.0, apply(&s[1].transform, 0.0, 0.0), 1e-4);
    assert_eq!(parse_transform("translate(1 2"), None);
    let skew = parse_transform("skewX(45)").unwrap().map(|v| (v * 1e4).round() / 1e4);
    assert_eq!(skew, [1.0, 0.0, 1.0, 1.0, 0.0, 0.0]);
}

#[test]
fn intrinsic_size_and_viewport() {
    assert_eq!(doc(HOUSE).width, 16.0);
    let vb_only = doc(r#"<svg viewBox="0 0 20 10"><path d="M0 0h1v1z"/></svg>"#);
    assert_eq!(vb_only.width, 20.0);
    assert_eq!(vb_only.height, 10.0);
    let width_only = doc(r#"<svg width="40px" viewBox="0 0 20 10"><path d="M0 0h1v1z"/></svg>"#);
    assert_eq!(width_only.height, 20.0);
    assert!(try_doc(r#"<svg><path d="M0 0h1v1z"/></svg>"#).is_none());
    assert!(try_doc("<div/>").is_none());

    // xMidYMid meet: 20x10 into 40x40 scales by 2 and centres vertically.
    assert_eq!(vb_only.viewport_transform(40.0, 40.0), [2.0, 0.0, 0.0, 2.0, 0.0, 10.0]);
    let none = doc(r#"<svg viewBox="0 0 20 10" preserveAspectRatio="none"><path d="M0 0h1v1z"/></svg>"#);
    assert_eq!(none.viewport_transform(40.0, 40.0), [2.0, 0.0, 0.0, 4.0, 0.0, 0.0]);
    let slice = doc(r#"<svg viewBox="0 0 20 10" preserveAspectRatio="xMinYMin slice"><path d="M0 0h1v1z"/></svg>"#);
    assert_eq!(slice.viewport_transform(40.0, 40.0), [4.0, 0.0, 0.0, 4.0, 0.0, 0.0]);
}

fn check_icon(svg: &str, subpaths: usize, closes: usize, expected: Bounds, tol: f32) {
    let d = doc(svg);
    assert_eq!(d.width, 16.0);
    assert!(d.view_box.is_some());
    let cmds: Vec<f32> = d.shapes().flat_map(|s| s.commands.iter().copied()).collect();
    let c = segs(&cmds);
    assert_eq!(c.iter().filter(|s| matches!(s, Move(..))).count(), subpaths, "subpaths");
    assert_eq!(c.iter().filter(|s| **s == Close).count(), closes, "closes");
    assert_bounds(expected, bounds(&cmds), tol);
}

#[test]
fn bootstrap_house() {
    check_icon(HOUSE, 2, 2, [0.5, 1.207, 15.5, 15.0], 0.02);
}

#[test]
fn bootstrap_grid() {
    check_icon(GRID, 8, 8, [1.0, 1.0, 15.0, 15.0], 0.01);
}

/// The 0.5-radius corner arcs reach just past x 0 / 16 and to y 1.5 / 14.5.
#[test]
fn bootstrap_layers() {
    check_icon(LAYERS, 3, 3, [0.0, 1.5, 16.0, 14.5], 0.01);
}

#[test]
fn bootstrap_check_lg() {
    let d = doc(CHECK_LG);
    let commands = &shapes(&d)[0].commands;
    let c = segs(commands);
    assert_eq!(c.iter().filter(|s| matches!(s, Move(..))).count(), 1);
    assert_eq!(c.last(), Some(&Close));
    // Two implicit arcs (`a.757.757 0 0 1 0-1.06.733.733 0 0 1 1.047 0`), then
    // `l3.052 3.093 5.4-6.425` ends at (12.716, 3.992), next to where the path began.
    assert_point(12.716, 3.992, c[c.len() - 2].end(), 0.001);
    let b = bounds(commands);
    assert!(b[0] > 2.9 && b[2] < 14.2 && b[1] > 3.4 && b[3] < 12.4);
}

#[test]
fn bootstrap_circle_half() {
    // Flags written `1 0` / `1 1` / `0 1` and a full circle from two arcs.
    check_icon(CIRCLE_HALF, 2, 1, [0.0, 0.0, 16.0, 16.0], 0.01);
    let d = doc(CIRCLE_HALF);
    assert_point(8.0, 16.0, segs(&shapes(&d)[0].commands).last().unwrap().end(), EPS);
}

#[test]
fn two_path_icon_keeps_both_shapes() {
    let d = doc(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" fill="currentColor" class="bi bi-bootstrap-fill" viewBox="0 0 16 16">
  <path d="M6.375 7.125V4.658h1.78c.973 0 1.542.457 1.542 1.237 0 .802-.604 1.23-1.764 1.23zm0 3.762h1.898c1.184 0 1.81-.48 1.81-1.377 0-.885-.65-1.348-1.886-1.348H6.375z"/>
  <path d="M4.002 0a4 4 0 0 0-4 4v8a4 4 0 0 0 4 4h8a4 4 0 0 0 4-4V4a4 4 0 0 0-4-4zm1.06 12V3.545h3.399c1.587 0 2.543.809 2.543 2.11 0 .884-.65 1.675-1.483 1.816v.1c1.143.117 1.904.931 1.904 2.033 0 1.488-1.084 2.396-2.888 2.396z"/>
</svg>"#,
    );
    let s = shapes(&d);
    assert_eq!(s.len(), 2);
    assert_bounds([0.002, 0.0, 16.002, 16.0], bounds(&s[1].commands), 0.01);
}

#[test]
fn bootstrap_chevron_is_a_stroke_not_a_fill() {
    let d = doc(BS_SELECT_CHEVRON);
    let s = shapes(&d);
    assert_eq!(s.len(), 1);
    let s = s[0];
    assert!(!s.has_fill());
    assert_eq!(s.stroke, SvgPaint::Color(0xFF343A40));
    assert_eq!(s.stroke_width, 2.0);
    assert_eq!(s.line_cap, SvgLineCap::Round);
    assert_eq!(s.line_join, SvgLineJoin::Round);
    assert_eq!(segs(&s.commands), vec![Move(2.0, 5.0), Line(8.0, 11.0), Line(14.0, 5.0)]);
    assert!(!d.uses_current_color);
}

#[test]
fn bootstrap_check_and_accordion_and_toggler() {
    let check = doc(BS_CHECK);
    let c = shapes(&check)[0];
    assert!(!c.has_fill());
    assert_eq!(c.stroke, SvgPaint::Color(0xFF000000));
    assert_eq!(segs(&c.commands), vec![Move(5.5, 10.0), Line(8.5, 13.0), Line(14.5, 7.0)]);

    // #RRGGBBAA
    let accordion = doc(BS_ACCORDION);
    assert_eq!(shapes(&accordion)[0].stroke, SvgPaint::Color(0x80000000));

    let toggler = doc(BS_NAVBAR_TOGGLER);
    let t = shapes(&toggler)[0];
    assert_eq!(toggler.width, 30.0);
    let SvgPaint::Color(argb) = t.stroke else { panic!("not a color: {:?}", t.stroke) };
    assert_eq!(argb & 0xFFFFFF, 0x00212529);
    assert_close(191.0, (argb >> 24) as f32, 1.0);
    assert_eq!(t.miter_limit, 10.0);
    assert_eq!(segs(&t.commands).iter().filter(|s| matches!(s, Move(..))).count(), 3);
}

#[test]
fn linear_gradient_in_bounding_box_units() {
    let d = doc(r#"<svg viewBox="0 0 20 30"><defs><linearGradient id="g"><stop offset="0" stop-color="red"/>
        <stop offset="100%" stop-color="blue" stop-opacity=".5"/></linearGradient></defs>
        <rect x="2" y="4" width="10" height="20" fill="url(#g)"/></svg>"#);
    let g = gradient_of(&shapes(&d)[0].fill);
    assert!(!g.radial);
    assert_eq!([g.x1, g.y1, g.x2, g.y2], [0.0, 0.0, 1.0, 0.0]);
    assert_eq!(g.transform, [10.0, 0.0, 0.0, 20.0, 2.0, 4.0]);
    assert_eq!(g.spread, SvgSpread::Pad);
    assert_eq!(
        g.stops,
        vec![
            SvgGradientStop { offset: 0.0, argb: 0xFFFF0000, current_color: false },
            SvgGradientStop { offset: 1.0, argb: 0x7F0000FF, current_color: false },
        ]
    );
}

#[test]
fn gradient_user_space_and_transform() {
    let d = doc(r#"<svg viewBox="0 0 200 100"><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="10%" y1="0" x2="50"
        y2="50%" gradientTransform="translate(1 2)" spreadMethod="repeat"><stop offset="0"/><stop offset="1" stop-color="white"/>
        </linearGradient><rect width="10" height="10" stroke="url(#g)" fill="none"/></svg>"#);
    let g = gradient_of(&shapes(&d)[0].stroke);
    assert_eq!([g.x1, g.y1, g.x2, g.y2], [20.0, 0.0, 50.0, 50.0]);
    assert_eq!(g.transform, [1.0, 0.0, 0.0, 1.0, 1.0, 2.0]);
    assert_eq!(g.spread, SvgSpread::Repeat);
}

#[test]
fn gradient_href_inherits_stops_and_attributes() {
    let d = doc(r##"<svg viewBox="0 0 10 10">
        <linearGradient id="a" gradientUnits="userSpaceOnUse" spreadMethod="reflect" x1="3"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient>
        <linearGradient id="b" href="#a" x2="1"/>
        <radialGradient id="c" xlink:href="#a" r="5"/>
        <rect width="1" height="1" fill="url(#b)"/><rect width="1" height="1" fill="url(#c)"/></svg>"##);
    let s = shapes(&d);
    let b = gradient_of(&s[0].fill);
    assert_eq!(b.stops.len(), 2);
    assert_eq!(b.spread, SvgSpread::Reflect);
    assert_eq!([b.x1, b.y1, b.x2, b.y2], [3.0, 0.0, 1.0, 0.0]);
    let c = gradient_of(&s[1].fill);
    assert!(c.radial);
    assert_eq!(c.stops.len(), 2);
    assert_eq!(c.spread, SvgSpread::Reflect);
    // User space: cx/cy default to 50% of the viewBox.
    assert_eq!([c.cx, c.cy, c.r, c.fx, c.fy], [5.0, 5.0, 5.0, 5.0, 5.0]);
}

#[test]
fn radial_gradient_focal_point() {
    let d = doc(r#"<svg viewBox="0 0 10 10"><radialGradient id="g" fx=".25"><stop offset="0"/><stop offset="1"/></radialGradient>
        <radialGradient id="o" fx="2"><stop offset="0"/><stop offset="1"/></radialGradient>
        <rect width="10" height="10" fill="url(#g)"/><rect width="10" height="10" fill="url(#o)"/></svg>"#);
    let s = shapes(&d);
    let g = gradient_of(&s[0].fill);
    assert_eq!([g.cx, g.cy, g.r, g.fx, g.fy], [0.5, 0.5, 0.5, 0.25, 0.5]);
    // Outside the end circle: moved onto it.
    assert_close(0.9995, gradient_of(&s[1].fill).fx, 1e-5);
}

#[test]
fn stop_offsets_clamp_and_stay_ordered() {
    let d =
        doc(r#"<svg viewBox="0 0 1 1"><linearGradient id="g"><stop offset="50%"/><stop offset="0.2"/><stop offset="1.5"/></linearGradient>
        <rect width="1" height="1" fill="url(#g)"/></svg>"#);
    let offsets: Vec<f32> = gradient_of(&shapes(&d)[0].fill).stops.iter().map(|s| s.offset).collect();
    assert_eq!(offsets, vec![0.5, 0.5, 1.0]);
}

#[test]
fn gradient_edge_cases() {
    let d = doc(r#"<svg viewBox="0 0 10 10">
        <linearGradient id="none"/>
        <linearGradient id="one"><stop offset="0" stop-color="red"/></linearGradient>
        <linearGradient id="flat" x2="0"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient>
        <pattern id="p"/>
        <rect width="1" height="1" fill="url(#none) red" stroke="black"/>
        <rect width="1" height="1" fill="url(#one)"/>
        <rect width="1" height="1" fill="url(#flat)"/>
        <rect width="1" height="1" fill="url(#missing) green"/>
        <rect width="1" height="1" fill="url('#p') blue"/>
        <line x2="5" stroke="url(#flat)"/>
      </svg>"#);
    let s = shapes(&d);
    assert_eq!(s.len(), 5);
    // A valid reference ignores the fallback; no stops paints nothing.
    assert_eq!(s[0].fill, SvgPaint::None);
    assert_eq!(s[1].fill, SvgPaint::Color(0xFFFF0000));
    // A zero-length vector paints the last stop.
    assert_eq!(s[2].fill, SvgPaint::Color(0xFF0000FF));
    assert_eq!(s[3].fill, SvgPaint::Color(0xFF008000));
    assert_eq!(s[4].fill, SvgPaint::Color(0xFF0000FF));
}

#[test]
fn gradient_current_color_stop() {
    let svg = |attrs: &str| {
        format!(
            r#"<svg viewBox="0 0 1 1" {attrs}><linearGradient id="g"><stop offset="0" stop-color="currentColor" stop-opacity=".5"/>
      <stop offset="1" stop-color="red"/></linearGradient><rect width="1" height="1" fill="url(#g)"/></svg>"#
        )
    };
    let open = doc(&svg(""));
    assert!(open.uses_current_color);
    let stop = gradient_of(&shapes(&open)[0].fill).stops[0];
    assert!(stop.current_color);
    assert_eq!(stop.argb >> 24, 127);

    let own = doc(&svg(r##"color="#00ff00""##));
    assert!(!own.uses_current_color);
    assert_eq!(gradient_of(&shapes(&own)[0].fill).stops[0], SvgGradientStop { offset: 0.0, argb: 0x7F00FF00, current_color: false });
}

#[test]
fn use_references_with_offset_and_inheritance() {
    let d = doc(r##"<svg viewBox="0 0 10 10"><defs><rect id="r" width="2" height="2"/></defs>
        <use href="#r" x="3" y="4" fill="red"/><use xlink:href="#r" transform="scale(2)"/></svg>"##);
    let s = shapes(&d);
    assert_eq!(s.len(), 2);
    assert_eq!(s[0].transform, [1.0, 0.0, 0.0, 1.0, 3.0, 4.0]);
    assert_eq!(s[0].fill, SvgPaint::Color(0xFFFF0000));
    assert_eq!(s[1].transform, [2.0, 0.0, 0.0, 2.0, 0.0, 0.0]);
    assert_eq!(s[1].fill, SvgPaint::Color(0xFF000000));
}

#[test]
fn use_is_cycle_safe() {
    let d = doc(r##"<svg viewBox="0 0 10 10"><g id="a"><use href="#a"/><rect width="1" height="1"/></g>
        <use href="#b"/><use id="b" href="#b"/><use id="c" href="#d"/><use id="d" href="#c"/></svg>"##);
    assert_eq!(d.shapes().count(), 1);
}

#[test]
fn symbol_view_box_and_clip() {
    let d = doc(r##"<svg viewBox="0 0 40 40"><symbol id="s" viewBox="0 0 10 10"><rect width="10" height="10"/></symbol>
        <use href="#s" x="5" y="5" width="20" height="20"/></svg>"##);
    let ops = &d.ops;
    assert_eq!(ops.len(), 3);
    let clip = begin_clip(&ops[0]);
    assert_eq!(clip.paths.len(), 1);
    assert_eq!(clip.paths[0].transform, [1.0, 0.0, 0.0, 1.0, 5.0, 5.0]);
    assert_bounds([0.0, 0.0, 20.0, 20.0], bounds(&clip.paths[0].commands), 1e-4);
    assert_eq!(shapes_in(ops)[0].transform, [2.0, 0.0, 0.0, 2.0, 5.0, 5.0]);
    assert_eq!(ops[2], SvgOp::EndClip);
}

#[test]
fn clip_path_user_space_and_rule() {
    let d = doc(
        r#"<svg viewBox="0 0 10 10"><clipPath id="c" clip-rule="evenodd"><rect width="5" height="5"/><circle r="1" clip-rule="nonzero"/></clipPath>
        <rect width="10" height="10" clip-path="url(#c)" transform="translate(1 1)"/></svg>"#,
    );
    let ops = &d.ops;
    assert_eq!(ops.len(), 3);
    let paths = &begin_clip(&ops[0]).paths;
    assert_eq!(paths.len(), 2);
    assert!(paths[0].even_odd);
    assert!(!paths[1].even_odd);
    assert_eq!(paths[0].transform, [1.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
    assert!(matches!(ops[1], SvgOp::Shape(_)));
    assert_eq!(ops[2], SvgOp::EndClip);
}

#[test]
fn clip_path_object_bounding_box() {
    let d = doc(r#"<svg viewBox="0 0 20 20"><clipPath id="c" clipPathUnits="objectBoundingBox"><rect width=".5" height="1"/></clipPath>
        <rect x="2" width="10" height="4" clip-path="url(#c)"/></svg>"#);
    let paths = &begin_clip(&d.ops[0]).paths;
    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0].transform, [10.0, 0.0, 0.0, 4.0, 2.0, 0.0]);
}

#[test]
fn clip_path_edge_cases() {
    let d = doc(r#"<svg viewBox="0 0 10 10"><clipPath id="empty"/><clipPath id="c"><rect width="5" height="5"/></clipPath>
        <rect width="1" height="1" clip-path="url(#missing)"/>
        <rect width="1" height="1" clip-path="url(#empty)"/>
        <g clip-path="url(#c)"><rect width="1" height="1"/><rect width="2" height="2"/></g></svg>"#);
    let ops = &d.ops;
    // A missing reference doesn't clip; an empty clip path hides the element.
    assert!(matches!(ops[0], SvgOp::Shape(_)));
    assert!(matches!(ops[1], SvgOp::BeginClip(_)));
    assert!(matches!(ops[2], SvgOp::Shape(_)) && matches!(ops[3], SvgOp::Shape(_)));
    assert_eq!(ops[4], SvgOp::EndClip);
    assert_eq!(ops.len(), 5);
}

#[test]
fn style_sheet_selectors_and_precedence() {
    let d = doc(r#"<svg viewBox="0 0 10 10"><style>
        /* comment {} */ @media print { rect { fill: black } }
        .a { fill: red } rect { fill: blue; stroke: green } #x { fill: #00ff00 } rect.b { stroke-width: 3 }
        .c { fill: yellow !important } g rect { fill: black } circle.a { fill: black } .d, .e { fill: white }
        </style>
        <rect class="a" width="1" height="1"/>
        <rect width="1" height="1"/>
        <rect id="x" class="a" width="1" height="1"/>
        <rect class="b" fill="purple" width="1" height="1"/>
        <rect class="a" style="fill: white" width="1" height="1"/>
        <rect class="c" style="fill: white" width="1" height="1"/>
        <rect class="e" width="1" height="1"/>
      </svg>"#);
    let s = shapes(&d);
    assert_eq!(s[0].fill, SvgPaint::Color(0xFFFF0000));
    assert_eq!(s[1].fill, SvgPaint::Color(0xFF0000FF));
    assert_eq!(s[1].stroke, SvgPaint::Color(0xFF008000));
    assert_eq!(s[2].fill, SvgPaint::Color(0xFF00FF00));
    // A style sheet beats a presentation attribute.
    assert_eq!(s[3].fill, SvgPaint::Color(0xFF0000FF));
    assert_eq!(s[3].stroke_width, 3.0);
    assert_eq!(s[4].fill, SvgPaint::Color(0xFFFFFFFF));
    assert_eq!(s[5].fill, SvgPaint::Color(0xFFFFFF00));
    assert_eq!(s[6].fill, SvgPaint::Color(0xFFFFFFFF));
}

#[test]
fn style_sheet_in_cdata_and_applies_to_stops() {
    let d = doc(r#"<svg viewBox="0 0 10 10"><defs><style type="text/css"><![CDATA[
        .st0{fill:url(#g);} .s1{stop-color:#ff0000} .s2{stop-color:#0000ff;stop-opacity:0}
        ]]></style><linearGradient id="g"><stop class="s1" offset="0"/><stop class="s2" offset="1"/></linearGradient></defs>
        <path class="st0" d="M0 0h10v10H0z"/></svg>"#);
    let g = gradient_of(&shapes(&d)[0].fill);
    assert_eq!(
        g.stops,
        vec![
            SvgGradientStop { offset: 0.0, argb: 0xFFFF0000, current_color: false },
            SvgGradientStop { offset: 1.0, argb: 0x000000FF, current_color: false },
        ]
    );
}

#[test]
fn image_data_url() {
    let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAADklEQVR4nGP4z8AAQv8BD/kD/YURmXYAAAAASUVORK5CYII=";
    let d = doc(&format!(
        r#"<svg viewBox="0 0 10 10"><image href="{png}" x="1" y="2" width="3" height="4" preserveAspectRatio="xMinYMax slice" opacity=".5"/>
        <image href="https://example.com/a.png" width="1" height="1"/><image href="data:image/svg+xml,&lt;svg/&gt;" width="1" height="1"/>
        <image xlink:href="{png}" transform="translate(5 0)"/></svg>"#
    ));
    let images: Vec<&SvgImage> = d
        .ops
        .iter()
        .filter_map(|op| match op {
            SvgOp::Image(i) => Some(i),
            _ => None,
        })
        .collect();
    assert_eq!(images.len(), 2);
    let a = images[0];
    assert_eq!(a.href, png);
    assert_eq!((a.x, a.y, a.width, a.height), (1.0, 2.0, Some(3.0), Some(4.0)));
    assert_eq!(a.align_x, Some(-1));
    assert_eq!(a.align_y, Some(1));
    assert!(a.slice);
    assert_eq!(a.opacity, 0.5);
    assert_eq!(images[1].width, None);
    assert_eq!(images[1].transform, [1.0, 0.0, 0.0, 1.0, 5.0, 0.0]);
}

#[test]
fn exact_path_bounds() {
    assert_eq!(path_bounds(&parse_path_data("M0 0C0 10 10 10 10 0")), Some([0.0, 0.0, 10.0, 7.5]));
    let q = path_bounds(&parse_path_data("M0 0Q5 10 10 0")).unwrap();
    assert_close(5.0, q[3], 1e-5);
    assert_eq!(path_bounds(&[]), None);
}

#[test]
fn pattern_user_space_tile_and_transform() {
    let d = doc(
        r##"<svg viewBox="0 0 20 20"><pattern id="p" x="1" width="4" height="5" patternUnits="userSpaceOnUse" patternTransform="translate(2 3)">
        <rect width="2" height="2" fill="#ff0000"/></pattern><rect width="20" height="20" fill="url(#p)" stroke="url(#p) blue"/></svg>"##,
    );
    let shape = shapes(&d)[0];
    let p = pattern_of(&shape.fill);
    assert_eq!(p.width, 4.0);
    assert_eq!(p.height, 5.0);
    assert_eq!(p.transform, [1.0, 0.0, 0.0, 1.0, 3.0, 3.0]);
    let tile = shapes_in(&p.ops);
    assert_eq!(tile.len(), 1);
    assert_eq!(tile[0].fill, SvgPaint::Color(0xFFFF0000));
    assert_eq!(tile[0].transform, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    // The same pattern resolves for the stroke too, so the fallback is unused.
    pattern_of(&shape.stroke);
}

#[test]
fn pattern_object_bounding_box_units_and_content() {
    let d = doc(r#"<svg viewBox="0 0 100 100"><pattern id="p" x=".25" width=".5" height="25%" patternContentUnits="objectBoundingBox">
        <rect width=".5" height=".5"/></pattern><rect x="10" y="20" width="40" height="80" fill="url(#p)"/></svg>"#);
    let p = pattern_of(&shapes(&d)[0].fill);
    assert_close(20.0, p.width, 1e-4);
    assert_close(20.0, p.height, 1e-4);
    assert_eq!(p.transform, [1.0, 0.0, 0.0, 1.0, 20.0, 20.0]);
    assert_eq!(shapes_in(&p.ops)[0].transform, [40.0, 0.0, 0.0, 80.0, 0.0, 0.0]);
}

#[test]
fn pattern_view_box_and_href_inheritance() {
    let d = doc(r##"<svg viewBox="0 0 100 100"><pattern id="base" viewBox="0 0 2 2" fill="#00ff00"><circle cx="1" cy="1" r="1"/></pattern>
        <pattern id="p" href="#base" width="10" height="20" patternUnits="userSpaceOnUse"/>
        <rect width="100" height="100" fill="url(#p)"/></svg>"##);
    let p = pattern_of(&shapes(&d)[0].fill);
    assert_eq!(p.width, 10.0);
    assert_eq!(p.height, 20.0);
    let tile = shapes_in(&p.ops);
    assert_eq!(tile.len(), 1);
    // Contents inherit the pattern's fill; viewBox 2x2 meets in 10x20, centred vertically.
    assert_eq!(tile[0].fill, SvgPaint::Color(0xFF00FF00));
    assert_eq!(tile[0].transform, [5.0, 0.0, 0.0, 5.0, 0.0, 5.0]);
}

#[test]
fn pattern_edge_cases() {
    let d = doc(r##"<svg viewBox="0 0 10 10"><pattern id="zero" width="0" height="1"><rect width="1" height="1"/></pattern>
        <pattern id="empty" width="1" height="1"/>
        <pattern id="self" width="1" height="1"><rect width="1" height="1" fill="url(#self) red"/></pattern>
        <rect width="1" height="1" fill="url(#zero) red"/><rect width="1" height="1" fill="url(#empty)"/>
        <rect width="1" height="1" fill="url(#self)"/></svg>"##);
    let s = shapes(&d);
    // A zero-sized, empty or self-referencing pattern takes the fallback, else paints nothing.
    assert_eq!(s.len(), 2);
    assert_eq!(s[0].fill, SvgPaint::Color(0xFFFF0000));
    let p = pattern_of(&s[1].fill);
    assert_eq!(shapes_in(&p.ops)[0].fill, SvgPaint::Color(0xFFFF0000));
}

#[test]
fn mask_region_content_and_type() {
    let d = doc(r#"<svg viewBox="0 0 100 100"><mask id="m"><rect width="50" height="100" fill="white"/></mask>
        <mask id="a" style="mask-type: alpha" maskUnits="userSpaceOnUse" x="0" y="0" width="30" height="40" maskContentUnits="objectBoundingBox">
        <rect width=".5" height="1"/></mask>
        <rect x="10" y="10" width="80" height="60" mask="url(#m)"/>
        <rect x="10" y="10" width="80" height="60" mask="url(#a)"/></svg>"#);
    assert_eq!(d.ops.len(), 2);
    let (m, content) = masked(&d.ops[0]);
    assert!(m.luminance);
    assert_eq!(shapes_in(content).len(), 1);
    assert_eq!(shapes_in(&m.ops)[0].fill, SvgPaint::Color(0xFFFFFFFF));
    // Default region: -10%/120% of the bounding box.
    let region = &m.region.paths[0];
    assert_eq!(region.transform, [80.0, 0.0, 0.0, 60.0, 10.0, 10.0]);
    assert_bounds([-0.1, -0.1, 1.1, 1.1], bounds(&region.commands), 1e-5);

    let (a, _) = masked(&d.ops[1]);
    assert!(!a.luminance);
    assert_bounds([0.0, 0.0, 30.0, 40.0], bounds(&a.region.paths[0].commands), 1e-5);
    assert_eq!(a.region.paths[0].transform, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    assert_eq!(shapes_in(&a.ops)[0].transform, [80.0, 0.0, 0.0, 60.0, 10.0, 10.0]);
}

#[test]
fn mask_edge_cases() {
    let d = doc(
        r#"<svg viewBox="0 0 10 10"><mask id="empty"/><mask id="self"><rect width="5" height="5" fill="white" mask="url(#self)"/></mask>
        <rect width="1" height="1" mask="url(#missing)"/><rect width="1" height="1" mask="url(#empty)"/>
        <line x2="5" stroke="black" mask="url(#self)"/></svg>"#,
    );
    // A missing mask doesn't mask; an empty one hides; a horizontal line has no box for the default units.
    assert_eq!(d.ops.len(), 1);
    assert!(matches!(d.ops[0], SvgOp::Shape(_)));
}

#[test]
fn marker_vertices_follow_the_path() {
    let open = marker_vertices(&parse_path_data("M0 0 L10 0 L10 10"), None);
    assert_eq!(open.len(), 3);
    assert_close(0.0, open[0].auto_angle(), 1e-4);
    assert_close(45.0, open[1].auto_angle(), 1e-4);
    assert_close(90.0, open[2].auto_angle(), 1e-4);

    // A closed square: the end sits on the start and both take the corner's bisector.
    let closed = marker_vertices(&parse_path_data("M0 0 H10 V10 H0 Z"), None);
    assert_eq!(closed.len(), 5);
    assert_eq!(closed[4].x, 0.0);
    assert_eq!(closed[4].y, 0.0);
    assert_close(-45.0, closed[0].auto_angle(), 1e-4);
    assert_close(-45.0, closed[4].auto_angle(), 1e-4);

    // Arc pieces are one segment; curves use their control points.
    let mut ends = Vec::new();
    let arc = parse_path_data_with_vertex_ends("M0 0 A10 10 0 0 1 20 0 C20 10 30 10 30 0", &mut ends);
    let v = marker_vertices(&arc, Some(&ends));
    assert_eq!(v.len(), 3);
    assert_close(-90.0, v[0].auto_angle(), 1e-3);
    assert_close(90.0, v[1].in_angle.unwrap(), 1e-3);
    assert_close(90.0, v[1].out_angle.unwrap(), 1e-3);
    assert_close(-90.0, v[2].auto_angle(), 1e-3);
}

#[test]
fn markers_placed_and_oriented() {
    let d = doc(
        r##"<svg viewBox="0 0 100 100"><marker id="m" markerWidth="4" markerHeight="4" refX="1" refY="2" orient="auto" fill="#00ff00">
        <rect width="2" height="2"/></marker><marker id="s" orient="auto-start-reverse" markerUnits="userSpaceOnUse" overflow="visible">
        <circle r="1"/></marker>
        <polyline points="10,10 50,10 50,50" fill="none" stroke="black" stroke-width="2" marker-start="url(#s)" marker-mid="url(#m)" marker-end="url(#m)"/></svg>"##,
    );
    // stroke, start marker (no clip), then mid and end each inside their clip.
    assert_eq!(d.ops.len(), 8);
    let s = shapes(&d);
    assert_eq!(s.len(), 4);
    // Start: reversed (180 deg), user space units.
    let t0 = s[1].transform;
    assert_close(-1.0, t0[0], 1e-5);
    assert_close(10.0, t0[4], 1e-5);
    assert_close(10.0, t0[5], 1e-5);
    // Mid at (50, 10) turning down: 45 deg, scaled by the stroke width, ref (1, 2) on the vertex.
    let t1 = s[2].transform;
    let c = ((std::f64::consts::PI / 4.0).cos() * 2.0) as f32;
    assert_close(c, t1[0], 1e-5);
    assert_close(c, t1[1], 1e-5);
    assert_point(50.0, 10.0, apply(&t1, 1.0, 2.0), 1e-4);
    assert_eq!(s[2].fill, SvgPaint::Color(0xFF00FF00));
    // End at (50, 50) pointing down.
    assert_point(50.0, 50.0, apply(&s[3].transform, 1.0, 2.0), 1e-4);
    assert_close(2.0, s[3].transform[1], 1e-5);
}

#[test]
fn marker_view_box_and_shorthand() {
    let d = doc(r#"<svg viewBox="0 0 100 100"><style>path { marker: url(#m) }</style>
        <marker id="m" viewBox="0 0 10 10" markerWidth="5" markerHeight="5" refX="center" refY="center"><rect width="10" height="10"/></marker>
        <path d="M10 10 h20" stroke="black" marker-mid="none"/></svg>"#);
    let s = shapes(&d);
    assert_eq!(s.len(), 3);
    // viewBox 10 -> 5 user units times stroke width 1, centred on each vertex.
    assert_eq!(s[1].transform, [0.5, 0.0, 0.0, 0.5, 7.5, 7.5]);
    assert_eq!(s[2].transform, [0.5, 0.0, 0.0, 0.5, 27.5, 7.5]);
}

#[test]
fn text_positions_white_space_and_anchor() {
    let d = doc(r#"<svg viewBox="0 0 200 100"><text x="10" y="50" font-size="20">
          Hi   <tspan fill="red" dy="5">there</tspan></text>
          <text x="100 120" y="80" font-size="10" text-anchor="middle">abc</text>
          <text x="190" y="20" font-size="10" text-anchor="end" xml:space="preserve"> a </text></svg>"#);
    let s = shapes(&d);
    assert_eq!(s.len(), 5);
    // "Hi " collapses to one space: 3 x 10 wide, then "there" 5 lower.
    assert_bounds([10.0, 36.0, 30.0, 50.0], bounds(&s[0].commands), 1e-4);
    assert_eq!(s[0].fill, SvgPaint::Color(0xFF000000));
    assert_bounds([40.0, 41.0, 90.0, 55.0], bounds(&s[1].commands), 1e-4);
    assert_eq!(s[1].fill, SvgPaint::Color(0xFFFF0000));
    // Two chunks: "a" centred on 100, "bc" centred on 120.
    assert_bounds([97.5, 73.0, 102.5, 80.0], bounds(&s[2].commands), 1e-4);
    assert_bounds([115.0, 73.0, 125.0, 80.0], bounds(&s[3].commands), 1e-4);
    // Preserved spaces count towards the end anchor: " a " is 15 wide.
    assert_bounds([180.0, 13.0, 185.0, 20.0], bounds(&s[4].commands), 1e-4);
}

#[test]
fn text_font_properties_and_baseline() {
    let d = doc(r#"<svg viewBox="0 0 100 100"><g style="font: italic bold 10px 'My Font', sans-serif">
          <text y="20" dominant-baseline="central" letter-spacing="2">ab</text>
          <text y="40" font-size="200%" dominant-baseline="hanging"><tspan font-size=".5em" dx="3 4">ab</tspan></text></g></svg>"#);
    let s = shapes(&d);
    assert_eq!(s.len(), 3);
    // central: baseline 3 lower (0.8 - 0.2) / 2 em; letter spacing 2 after each.
    assert_bounds([0.0, 16.0, 12.0, 23.0], bounds(&s[0].commands), 1e-4);
    // tspan at 10px inside a 20px text; hanging moves the baseline 0.8 x 0.8em down; each dx
    // starts its own run.
    assert_bounds([3.0, 39.4, 8.0, 46.4], bounds(&s[1].commands), 1e-4);
    assert_bounds([12.0, 39.4, 17.0, 46.4], bounds(&s[2].commands), 1e-4);
}

#[test]
fn text_font_parsing() {
    assert_eq!(parse_font_families(" 'Open Sans', \"Helvetica Neue\" ,serif"), vec!["Open Sans", "Helvetica Neue", "serif"]);
    assert_eq!(parse_font_size("150%", 10.0), Some(15.0));
    assert_eq!(parse_font_size("2em", 10.0), Some(20.0));
    assert_eq!(parse_font_size("large", 10.0), Some(18.0));
    assert_eq!(parse_font_size("-1px", 10.0), None);
    assert_eq!(parse_font_weight("bold", 400), Some(700));
    assert_eq!(parse_font_weight("bolder", 700), Some(900));
    assert_eq!(parse_font_weight("lighter", 400), Some(100));
    assert_eq!(parse_font_weight("heavy", 400), None);
    assert_eq!(parse_angle("0.5turn"), Some(180.0));
}

#[test]
fn text_as_clip_path() {
    let d = doc(r#"<svg viewBox="0 0 100 100"><clipPath id="c"><text x="10" y="50" font-size="20">AB</text></clipPath>
          <rect width="100" height="100" clip-path="url(#c)"/></svg>"#);
    let clip = begin_clip(&d.ops[0]);
    assert_eq!(clip.paths.len(), 1);
    assert_bounds([10.0, 36.0, 30.0, 50.0], bounds(&clip.paths[0].commands), 1e-4);
}

#[test]
fn entity_references() {
    assert_eq!(xml::decode_entities("a &amp; &lt;b&gt; &#65;&#x42; &bogus; & x;"), "a & <b> AB &bogus; & x;");
    // References to invalid code points stay as written.
    assert_eq!(xml::decode_entities("&#-1;&#x110000;&#xD800;"), "&#-1;&#x110000;&#xD800;");
}

#[test]
fn numbers_follow_the_svg_grammar() {
    assert_eq!(lexical::number("-.5e2"), Some(-50.0));
    assert_eq!(lexical::number("+2"), Some(2.0));
    for bad in ["0.5f", "1d", "NaN", "Infinity", "inf", "1e", " 1", "1 ", "0x10", ""] {
        assert_eq!(lexical::number(bad), None, "{bad}");
    }
}

#[test]
fn non_svg_numbers_are_invalid_values() {
    let d = doc(r#"<svg viewBox="0 0 10 10">
        <linearGradient id="g"><stop offset="0.5f" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient>
        <g fill-opacity=".5" stroke-miterlimit="8">
          <rect width="1" height="1" fill-opacity="0.25f" stroke-miterlimit="NaN" opacity="Infinity"/>
          <rect width="1" height="1" fill="url(#g)" stroke-opacity="1d" stroke="red"/>
        </g></svg>"#);
    let s = shapes(&d);
    // Each invalid value keeps the inherited or initial one; opacity stays 1, so no group or folding.
    assert!(matches!(d.ops[0], SvgOp::Shape(_)));
    assert_eq!(s[0].fill_opacity, 0.5);
    assert_eq!(s[0].miter_limit, 8.0);
    assert_eq!(s[1].stroke_opacity, 1.0);
    assert_eq!(gradient_of(&s[1].fill).stops[0].offset, 0.0);
    assert_eq!(parse_font_weight("700d", 400), None);
    assert_eq!(parse_font_weight("NaN", 400), None);
    assert_eq!(parse_font_weight("650", 400), Some(650));
}

#[test]
fn only_svg_white_space_is_trimmed() {
    let d = doc("<svg viewBox=\"0 0 10 10\" fill=\"red\">\
        <rect width=\"1\" height=\"1\" fill=\"\u{a0}blue\"/><rect width=\"1\" height=\"1\" fill=\"\x0c blue\t\"/>\
        <rect width=\"1\" height=\"1\" fill=\"blue;\"/></svg>");
    let s = shapes(&d);
    // A no-break space is not white space, so that paint is invalid and inherits red; so is a stray `;`.
    assert_eq!(s[0].fill, SvgPaint::Color(0xFFFF0000));
    assert_eq!(s[1].fill, SvgPaint::Color(0xFF0000FF));
    assert_eq!(s[2].fill, SvgPaint::Color(0xFFFF0000));
    assert_eq!(parse_font_weight("\u{a0}bold", 400), None);
}

#[test]
fn repeated_text_is_shaped_once() {
    struct Counting(usize);
    impl TextShaper for Counting {
        fn shape(&mut self, text: &str, font: &SvgFont<'_>, _: f32, _: f32) -> SvgTextRun {
            self.0 += 1;
            SvgTextRun { commands: vec![], advance: text.len() as f32 * font.size, ascent: 1.0, descent: 1.0, x_height: 1.0 }
        }
    }
    let mut shaper = Counting(0);
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><text y="1">a</text><text y="2">a</text><text y="3" font-size="20">a</text></svg>"#;
    parse_document(svg, &mut shaper).unwrap();
    assert_eq!(shaper.0, 2, "the same text in the same font is shaped once");
}
