// Generated from tools/scripts/style-keys/transform-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
#![allow(dead_code)]

pub mod header {
    pub const STRIDE: usize = 4;
    pub const COUNT: usize = 0;
}

pub mod func {
    pub const STRIDE: usize = 24;
    pub const KIND: usize = 0; // KIND
    pub const UNIT_0: usize = 1; // translate x, perspective
    pub const UNIT_1: usize = 2; // translate y
    pub const UNIT_2: usize = 3; // translate z
    pub const VALUE_0: usize = 4; // translate x, scale x, rotate axis x, skew x, perspective
    pub const VALUE_1: usize = 8; // translate y, scale y, rotate axis y, skew y
    pub const VALUE_2: usize = 12; // translate z, scale z, rotate axis z
    pub const VALUE_3: usize = 16; // rotate degrees
    pub const MATRIX: usize = 20; // index of the matrix after the functions
}

pub mod kind {
    pub const TRANSLATE: u8 = 0;
    pub const SCALE: u8 = 1;
    pub const ROTATE: u8 = 2;
    pub const SKEW: u8 = 3; // degrees
    pub const MATRIX: u8 = 4;
    pub const PERSPECTIVE: u8 = 5; // UNIT_0 ABSENT is none
}
