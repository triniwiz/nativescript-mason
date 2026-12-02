// Generated from tools/scripts/style-keys/background-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
#![allow(dead_code)]

pub mod header {
    pub const STRIDE: usize = 24;
    pub const VERSION: usize = 0; // bumped on every change
    pub const LAYER_COUNT: usize = 4;
    pub const STOP_COUNT: usize = 8;
    pub const URL_BYTES: usize = 12;
    pub const COLOR: usize = 16; // shorthand background-color, ARGB
    pub const COLOR_FLAGS: usize = 20; // COLOR_FLAG bits
}

pub mod layer {
    pub const STRIDE: usize = 96;
    pub const IMAGE_KIND: usize = 0; // IMAGE_KIND
    pub const REPEATING: usize = 1;
    pub const INTERPOLATION: usize = 2; // INTERPOLATION
    pub const HUE: usize = 3; // HUE
    pub const REPEAT_X: usize = 4; // REPEAT
    pub const REPEAT_Y: usize = 5; // REPEAT
    pub const ATTACHMENT: usize = 6; // ATTACHMENT
    pub const ORIGIN: usize = 7; // BG_BOX
    pub const CLIP: usize = 8; // BG_BOX
    pub const BLEND: usize = 9; // index into the CSS blend-mode list
    pub const SIZE_KIND: usize = 10; // SIZE
    pub const SIZE_W_UNIT: usize = 11; // UNIT
    pub const SIZE_H_UNIT: usize = 12; // UNIT
    pub const POS_X_UNIT: usize = 13; // UNIT of the offset
    pub const POS_Y_UNIT: usize = 14; // UNIT of the offset
    pub const DIRECTION: usize = 15; // DIRECTION
    pub const SIZE_W: usize = 16;
    pub const SIZE_H: usize = 20;
    pub const POS_X_FRACTION: usize = 24; // position: fraction * (area - image) + offset
    pub const POS_X_OFFSET: usize = 28;
    pub const POS_Y_FRACTION: usize = 32;
    pub const POS_Y_OFFSET: usize = 36;
    pub const ANGLE: usize = 40; // linear angle or conic start, CSS degrees
    pub const CORNER_X: usize = 44; // -1 left, 1 right (DIRECTION corner)
    pub const CORNER_Y: usize = 45; // -1 top, 1 bottom
    pub const SHAPE: usize = 46; // SHAPE
    pub const RADIAL_SIZE: usize = 47; // RADIAL_SIZE
    pub const CENTER_X_FRACTION: usize = 48; // radial and conic centre
    pub const CENTER_X_OFFSET: usize = 52;
    pub const CENTER_Y_FRACTION: usize = 56;
    pub const CENTER_Y_OFFSET: usize = 60;
    pub const CENTER_X_UNIT: usize = 64; // UNIT of the offset
    pub const CENTER_Y_UNIT: usize = 65;
    pub const RADIUS_X_UNIT: usize = 66; // UNIT (RADIAL_SIZE lengths)
    pub const RADIUS_Y_UNIT: usize = 67;
    pub const RADIUS_X: usize = 68;
    pub const RADIUS_Y: usize = 72;
    pub const STOP_START: usize = 76; // index of the first stop record
    pub const STOP_COUNT: usize = 80;
    pub const URL_OFFSET: usize = 84; // byte offset into the url bytes
    pub const URL_LENGTH: usize = 88;
    pub const MASK_MODE: usize = 92; // MASK_MODE (mask layers)
    pub const COMPOSITE: usize = 93; // COMPOSITE (mask layers)
}

pub mod stop {
    pub const STRIDE: usize = 12;
    pub const ARGB: usize = 0;
    pub const POSITION: usize = 4; // fraction or length; conic angles are fractions of a turn
    pub const POSITION_UNIT: usize = 8; // UNIT
    pub const FLAGS: usize = 9; // STOP_FLAG bits
}

pub mod image_kind {
    pub const NONE: u8 = 0;
    pub const URL: u8 = 1;
    pub const LINEAR: u8 = 2;
    pub const RADIAL: u8 = 3;
    pub const CONIC: u8 = 4;
}

pub mod interpolation {
    pub const NONE: u8 = 0; // legacy sRGB blend
    pub const SRGB: u8 = 1;
    pub const SRGB_LINEAR: u8 = 2;
    pub const OKLAB: u8 = 3;
    pub const OKLCH: u8 = 4;
    pub const LAB: u8 = 5;
    pub const LCH: u8 = 6;
    pub const XYZ_D65: u8 = 7;
    pub const XYZ_D50: u8 = 8;
    pub const HSL: u8 = 9;
    pub const HWB: u8 = 10;
    pub const DISPLAY_P3: u8 = 11;
}

pub mod hue {
    pub const SHORTER: u8 = 0;
    pub const LONGER: u8 = 1;
    pub const INCREASING: u8 = 2;
    pub const DECREASING: u8 = 3;
}

pub mod repeat {
    pub const REPEAT: u8 = 0;
    pub const NO_REPEAT: u8 = 1;
    pub const SPACE: u8 = 2;
    pub const ROUND: u8 = 3;
}

pub mod attachment {
    pub const SCROLL: u8 = 0;
    pub const FIXED: u8 = 1;
    pub const LOCAL: u8 = 2;
}

pub mod bg_box {
    pub const BORDER_BOX: u8 = 0;
    pub const PADDING_BOX: u8 = 1;
    pub const CONTENT_BOX: u8 = 2;
    pub const TEXT: u8 = 3;
    pub const NO_CLIP: u8 = 4; // mask-clip only
}

pub mod size {
    pub const AUTO: u8 = 0;
    pub const COVER: u8 = 1;
    pub const CONTAIN: u8 = 2;
    pub const EXPLICIT: u8 = 3;
}

pub mod unit {
    pub const PX: u8 = 0; // CSS pixel
    pub const PERCENT: u8 = 1; // stored as a fraction
    pub const EM: u8 = 2;
    pub const REM: u8 = 3;
    pub const VW: u8 = 4;
    pub const VH: u8 = 5;
    pub const VMIN: u8 = 6;
    pub const VMAX: u8 = 7;
    pub const DPPX: u8 = 8; // device pixel
    pub const ABSENT: u8 = 255;
}

pub mod direction {
    pub const ANGLE: u8 = 0;
    pub const CORNER: u8 = 1;
}

pub mod shape {
    pub const ELLIPSE: u8 = 0;
    pub const CIRCLE: u8 = 1;
}

pub mod radial_size {
    pub const CLOSEST_SIDE: u8 = 0;
    pub const CLOSEST_CORNER: u8 = 1;
    pub const FARTHEST_SIDE: u8 = 2;
    pub const FARTHEST_CORNER: u8 = 3;
    pub const LENGTHS: u8 = 4;
}

pub mod stop_flag {
    pub const HINT: u8 = 1;
    pub const CURRENT_COLOR: u8 = 2;
}

pub mod color_flag {
    pub const SET: u8 = 1; // the shorthand set background-color
    pub const CURRENT_COLOR: u8 = 2;
}

pub mod mask_mode {
    pub const MATCH_SOURCE: u8 = 0;
    pub const ALPHA: u8 = 1;
    pub const LUMINANCE: u8 = 2;
}

pub mod composite {
    pub const ADD: u8 = 0;
    pub const SUBTRACT: u8 = 1;
    pub const INTERSECT: u8 = 2;
    pub const EXCLUDE: u8 = 3;
}

pub mod property {
    pub const SHORTHAND: u8 = 0;
    pub const IMAGE: u8 = 1;
    pub const POSITION: u8 = 2;
    pub const POSITION_X: u8 = 3;
    pub const POSITION_Y: u8 = 4;
    pub const SIZE: u8 = 5;
    pub const REPEAT: u8 = 6;
    pub const ATTACHMENT: u8 = 7;
    pub const ORIGIN: u8 = 8;
    pub const CLIP: u8 = 9;
    pub const BLEND_MODE: u8 = 10;
}
