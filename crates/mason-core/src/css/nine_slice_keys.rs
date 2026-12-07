// Generated from tools/scripts/style-keys/nine-slice-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
#![allow(dead_code)]

pub mod header {
    pub const STRIDE: usize = 12;
    pub const FILL: usize = 0; // 1 when the slice keeps the middle
    pub const REPEAT_X: usize = 1; // REPEAT
    pub const REPEAT_Y: usize = 2; // REPEAT
    pub const LUMINANCE: usize = 3; // 1 for mask-border-mode: luminance
    pub const IMAGE_BYTES: usize = 4;
    pub const SOURCE_BYTES: usize = 8;
}

pub mod value {
    pub const STRIDE: usize = 8;
    pub const VALUE: usize = 0;
    pub const KIND: usize = 4; // KIND
    pub const UNIT: usize = 5; // background buffer UNIT for LENGTH
}

pub mod kind {
    pub const NUMBER: u8 = 0; // slice: image units; width and outset: multiple of the border width
    pub const LENGTH: u8 = 1;
    pub const AUTO: u8 = 2;
}

pub mod repeat {
    pub const STRETCH: u8 = 0;
    pub const REPEAT: u8 = 1;
    pub const ROUND: u8 = 2;
    pub const SPACE: u8 = 3;
}
