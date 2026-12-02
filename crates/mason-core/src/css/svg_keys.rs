// Generated from tools/scripts/style-keys/svg-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
#![allow(dead_code)]

pub mod header {
    pub const STRIDE: usize = 32;
    pub const WIDTH: usize = 0; // intrinsic size, CSS px
    pub const HEIGHT: usize = 4;
    pub const VIEWBOX_X: usize = 8;
    pub const VIEWBOX_Y: usize = 12;
    pub const VIEWBOX_WIDTH: usize = 16;
    pub const VIEWBOX_HEIGHT: usize = 20;
    pub const HAS_VIEWBOX: usize = 24;
    pub const ALIGN_X: usize = 25; // -1, 0 or 1; ALIGN_NONE for preserveAspectRatio none
    pub const ALIGN_Y: usize = 26;
    pub const SLICE: usize = 27;
    pub const USES_CURRENT_COLOR: usize = 28;
}

pub mod op {
    pub const SHAPE: u8 = 0;
    pub const BEGIN_GROUP: u8 = 1;
    pub const END_GROUP: u8 = 2;
    pub const BEGIN_CLIP: u8 = 3;
    pub const END_CLIP: u8 = 4;
    pub const IMAGE: u8 = 5;
    pub const MASKED: u8 = 6;
}

pub mod paint {
    pub const NONE: u8 = 0;
    pub const CURRENT_COLOR: u8 = 1;
    pub const COLOR: u8 = 2;
    pub const GRADIENT: u8 = 3;
    pub const PATTERN: u8 = 4;
}

pub mod cap {
    pub const BUTT: u8 = 0;
    pub const ROUND: u8 = 1;
    pub const SQUARE: u8 = 2;
}

pub mod join {
    pub const MITER: u8 = 0;
    pub const ROUND: u8 = 1;
    pub const BEVEL: u8 = 2;
}

pub mod spread {
    pub const PAD: u8 = 0;
    pub const REFLECT: u8 = 1;
    pub const REPEAT: u8 = 2;
}

pub mod align {
    pub const NONE: u8 = 127;
}
