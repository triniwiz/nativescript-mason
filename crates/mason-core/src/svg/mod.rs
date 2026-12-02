//! Static SVG documents (as in `data:image/svg+xml`) parsed into draw ops. No filters, `<textPath>`,
//! nested `<svg>` or remote references.

mod builder;
mod encode;
mod geometry;
mod lexical;
mod model;
mod paint;
mod structure;
mod style;
mod text;
mod xml;

#[cfg(test)]
mod tests;

pub use geometry::{
    ellipse_commands, marker_vertices, multiply, parse_length, parse_number_list, parse_preserve_aspect_ratio, parse_transform,
    path_bounds, poly_commands, rect_commands, MarkerVertex, IDENTITY,
};
pub use encode::encode_document;
pub use model::*;
pub use style::{parse_angle, parse_font_families, parse_font_size, parse_font_weight};
pub use text::{SvgFont, SvgTextRun, TextShaper};

pub use crate::css::path::{path_commands as parse_path_data, path_commands_with_vertex_ends as parse_path_data_with_vertex_ends};

use builder::Builder;

/// Parses an SVG document, laying out text with `shaper`; `None` without a root `<svg>` or a usable size.
pub fn parse_document(svg: &str, shaper: &mut dyn TextShaper) -> Option<SvgDocument> {
    let tree = xml::build_tree(svg)?;
    let root = tree.node(xml::Tree::ROOT);
    let view_box = root
        .attr("viewBox")
        .map(parse_number_list)
        .filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0)
        .map(|v| [v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32]);
    let mut vb_w = view_box.map_or(0.0, |v| v[2]);
    let mut vb_h = view_box.map_or(0.0, |v| v[3]);
    let size = |k: &str| {
        root.attr(k).filter(|v| !lexical::trim_space(v).ends_with('%')).and_then(|v| parse_length(Some(v), 0.0)).filter(|v| *v > 0.0)
    };
    let (w, h) = (size("width"), size("height"));
    let ratio = (vb_w > 0.0 && vb_h > 0.0).then(|| vb_w / vb_h);
    let width = w.unwrap_or(match (h, ratio) {
        (Some(h), Some(r)) => h * r,
        _ => vb_w,
    });
    let height = h.unwrap_or(match (w, ratio) {
        (Some(w), Some(r)) => w / r,
        _ => vb_h,
    });
    if vb_w <= 0.0 {
        vb_w = width;
    }
    if vb_h <= 0.0 {
        vb_h = height;
    }
    let (align_x, align_y, slice) = parse_preserve_aspect_ratio(root.attr("preserveAspectRatio"));
    if width <= 0.0 || height <= 0.0 {
        return None;
    }

    let mut shaper = text::CachedShaper::new(shaper);
    let mut builder = Builder::new(&tree, &mut shaper, vb_w, vb_h);
    let initial = builder.initial_style();
    builder.walk(xml::Tree::ROOT, &initial, &IDENTITY, 0);
    let uses_current_color = builder.uses_current_color;
    Some(SvgDocument { width, height, view_box, align_x, align_y, slice, ops: builder.ops, uses_current_color })
}
