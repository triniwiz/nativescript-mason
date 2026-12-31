//! Mason for the NativeScript Linux runtime: GTK 4 widgets over the Mason engine.

mod aria;
#[cfg(test)]
mod aria_tests;
mod backdrop;
mod background;
mod batch;
mod content;
#[cfg(test)]
mod content_tests;
mod controls;
mod css;
#[cfg(test)]
mod css_ffi_tests;
mod details;
#[cfg(test)]
mod direction_tests;
mod element;
mod engine;
mod events;
mod ffi;
mod focus;
mod geometry;
#[cfg(test)]
mod geometry_tests;
#[cfg(test)]
mod scroll_snap_tests;
#[cfg(test)]
mod focus_tests;
mod fonts;
#[cfg(test)]
mod gtk_test;
mod hover;
#[cfg(test)]
mod hover_tests;
mod image;
#[cfg_attr(target_env = "ohos", path = "ohos/input.rs")]
mod input;
#[cfg(test)]
mod item_tests;
#[cfg(test)]
mod input_tests;
#[cfg(test)]
mod marker_tests;
mod mask;
#[cfg_attr(target_env = "ohos", path = "ohos/menu.rs")]
mod menu;
#[cfg(target_env = "ohos")]
mod ohos {
    pub mod dialogs;
    mod ffi;
}
mod order;
mod paint;
mod pointer;
mod positioning;
#[cfg(test)]
mod positioning_tests;
mod scroll;
mod selection;
#[cfg(test)]
mod selection_tests;
mod space;
#[cfg(test)]
mod space_tests;
mod stacking;
#[cfg(test)]
mod stacking_tests;
mod svg;
#[cfg_attr(target_env = "ohos", path = "ohos/svg_text.rs")]
mod svg_text;
mod text;
mod textnode;
mod viewport;
#[cfg(test)]
mod viewport_tests;
#[cfg(not(target_env = "ohos"))]
mod waves;
