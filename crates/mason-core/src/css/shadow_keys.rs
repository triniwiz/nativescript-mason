// Generated from tools/scripts/style-keys/shadow-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
#![allow(dead_code)]

pub mod header {
    pub const STRIDE: usize = 4;
    pub const COUNT: usize = 0;
}

pub mod shadow {
    pub const STRIDE: usize = 28;
    pub const FLAGS: usize = 0; // FLAG bits
    pub const X_UNIT: usize = 1;
    pub const Y_UNIT: usize = 2;
    pub const BLUR_UNIT: usize = 3;
    pub const SPREAD_UNIT: usize = 4;
    pub const RESERVED_0: usize = 5;
    pub const RESERVED_1: usize = 6;
    pub const RESERVED_2: usize = 7;
    pub const X: usize = 8;
    pub const Y: usize = 12;
    pub const BLUR: usize = 16; // a radius: twice the Gaussian's deviation
    pub const SPREAD: usize = 20;
    pub const ARGB: usize = 24; // unless CURRENT_COLOR
}

pub mod flag {
    pub const INSET: u8 = 1;
    pub const CURRENT_COLOR: u8 = 2;
}
