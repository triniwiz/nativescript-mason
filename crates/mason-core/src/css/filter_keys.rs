// Generated from tools/scripts/style-keys/filter-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
#![allow(dead_code)]

pub mod header {
    pub const STRIDE: usize = 4;
    pub const COUNT: usize = 0;
}

pub mod func {
    pub const STRIDE: usize = 24;
    pub const KIND: usize = 0; // KIND
    pub const FLAGS: usize = 1; // FLAG bits
    pub const UNIT_0: usize = 2; // blur and drop-shadow x: UNIT of VALUE_0
    pub const UNIT_1: usize = 3; // drop-shadow y
    pub const UNIT_2: usize = 4; // drop-shadow blur
    pub const RESERVED_0: usize = 5;
    pub const RESERVED_1: usize = 6;
    pub const RESERVED_2: usize = 7;
    pub const VALUE_0: usize = 8; // amount (1 = 100%), degrees, or a length
    pub const VALUE_1: usize = 12;
    pub const VALUE_2: usize = 16;
    pub const ARGB: usize = 20; // drop-shadow colour unless CURRENT_COLOR
}

pub mod kind {
    pub const BLUR: u8 = 0;
    pub const BRIGHTNESS: u8 = 1;
    pub const CONTRAST: u8 = 2;
    pub const GRAYSCALE: u8 = 3;
    pub const HUE_ROTATE: u8 = 4;
    pub const INVERT: u8 = 5;
    pub const OPACITY: u8 = 6;
    pub const SATURATE: u8 = 7;
    pub const SEPIA: u8 = 8;
    pub const DROP_SHADOW: u8 = 9;
}

pub mod flag {
    pub const CURRENT_COLOR: u8 = 1;
}
