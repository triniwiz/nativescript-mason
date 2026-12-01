// Generated from tools/scripts/style-keys/clip-path-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
#![allow(dead_code)]

pub mod header {
    pub const STRIDE: usize = 108;
    pub const SHAPE: usize = 0; // SHAPE
    pub const BOX: usize = 1; // GEOMETRY_BOX
    pub const EVEN_ODD: usize = 2; // 1 for the evenodd fill rule
    pub const ROUND: usize = 3; // 1 when the shape has `round` corner radii
    pub const RADIUS_X_KIND: usize = 4; // RADIUS
    pub const RADIUS_Y_KIND: usize = 5; // RADIUS
    pub const RADIUS_X_UNIT: usize = 6;
    pub const RADIUS_Y_UNIT: usize = 7;
    pub const CENTER_X_UNIT: usize = 8; // UNIT of the offset
    pub const CENTER_Y_UNIT: usize = 9;
    pub const EDGE_0_UNIT: usize = 10; // inset and rect: top right bottom left; xywh: x y width height
    pub const EDGE_1_UNIT: usize = 11;
    pub const EDGE_2_UNIT: usize = 12;
    pub const EDGE_3_UNIT: usize = 13;
    pub const CORNER_0_UNIT: usize = 14; // corners: top-left x y, top-right x y, bottom-right x y, bottom-left x y
    pub const CORNER_1_UNIT: usize = 15;
    pub const CORNER_2_UNIT: usize = 16;
    pub const CORNER_3_UNIT: usize = 17;
    pub const CORNER_4_UNIT: usize = 18;
    pub const CORNER_5_UNIT: usize = 19;
    pub const CORNER_6_UNIT: usize = 20;
    pub const CORNER_7_UNIT: usize = 21;
    pub const RESERVED_0: usize = 22;
    pub const RESERVED_1: usize = 23;
    pub const RADIUS_X: usize = 24;
    pub const RADIUS_Y: usize = 28;
    pub const CENTER_X_FRACTION: usize = 32; // centre: fraction * size + offset
    pub const CENTER_X_OFFSET: usize = 36;
    pub const CENTER_Y_FRACTION: usize = 40;
    pub const CENTER_Y_OFFSET: usize = 44;
    pub const EDGE_0: usize = 48;
    pub const EDGE_1: usize = 52;
    pub const EDGE_2: usize = 56;
    pub const EDGE_3: usize = 60;
    pub const CORNER_0: usize = 64;
    pub const CORNER_1: usize = 68;
    pub const CORNER_2: usize = 72;
    pub const CORNER_3: usize = 76;
    pub const CORNER_4: usize = 80;
    pub const CORNER_5: usize = 84;
    pub const CORNER_6: usize = 88;
    pub const CORNER_7: usize = 92;
    pub const POINT_COUNT: usize = 96;
    pub const COMMAND_COUNT: usize = 100; // f32 values after the points
    pub const PATH_BYTES: usize = 104; // UTF-8 path data after the commands
}

pub mod point {
    pub const STRIDE: usize = 12;
    pub const X: usize = 0;
    pub const Y: usize = 4;
    pub const X_UNIT: usize = 8;
    pub const Y_UNIT: usize = 9;
}

pub mod shape {
    pub const NONE: u8 = 0; // the reference box alone
    pub const INSET: u8 = 1;
    pub const RECT: u8 = 2;
    pub const XYWH: u8 = 3;
    pub const CIRCLE: u8 = 4;
    pub const ELLIPSE: u8 = 5;
    pub const POLYGON: u8 = 6;
    pub const PATH: u8 = 7;
}

pub mod geometry_box {
    pub const BORDER_BOX: u8 = 0;
    pub const PADDING_BOX: u8 = 1;
    pub const CONTENT_BOX: u8 = 2;
    pub const MARGIN_BOX: u8 = 3;
}

pub mod radius {
    pub const CLOSEST_SIDE: u8 = 0;
    pub const FARTHEST_SIDE: u8 = 1;
    pub const CLOSEST_CORNER: u8 = 2;
    pub const FARTHEST_CORNER: u8 = 3;
    pub const LENGTH: u8 = 4;
}

pub mod path_op {
    pub const MOVE: u8 = 0; // x y
    pub const LINE: u8 = 1; // x y
    pub const CUBIC: u8 = 2; // x1 y1 x2 y2 x y
    pub const QUAD: u8 = 3; // x1 y1 x y
    pub const CLOSE: u8 = 4;
}
