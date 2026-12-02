//! Static SVG documents (as in `data:image/svg+xml`) parsed into draw ops. No filters, `<textPath>`,
//! nested `<svg>` or remote references.

mod geometry;
mod lexical;
mod model;

pub use geometry::{
    ellipse_commands, marker_vertices, multiply, parse_length, parse_number_list, parse_preserve_aspect_ratio, parse_transform,
    path_bounds, poly_commands, rect_commands, MarkerVertex, IDENTITY,
};
pub use model::*;

pub use crate::css::path::{path_commands as parse_path_data, path_commands_with_vertex_ends as parse_path_data_with_vertex_ends};
