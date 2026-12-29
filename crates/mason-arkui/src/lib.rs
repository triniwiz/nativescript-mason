//! The parts of GTK 4 that Mason's desktop library uses, over ArkUI nodes and native drawing.
#![cfg(target_env = "ohos")]

#[macro_use]
pub mod platform;
#[macro_use]
mod object;
pub mod cairo;
pub mod controls;
mod events;
pub mod gdk;
pub mod glib;
pub mod graphene;
pub mod gsk;
mod image;
mod ops;
pub mod pango;
mod picture;
mod scrolled;
mod snapshot;
#[allow(warnings)]
pub mod sys;
#[doc(hidden)]
pub mod widget;
mod window;

pub mod ffi {
    pub enum GtkWidget {}
}

pub use events::{
    EventController, EventControllerKey, EventControllerLegacy, EventControllerMotion,
    EventControllerScroll, EventControllerScrollFlags, EventSequenceState, Gesture, GestureClick,
    GestureDrag, GestureLongPress, PropagationPhase,
};
pub use image::declared_size;
pub use scrolled::{Adjustment, ScrolledWindow, Viewport};
pub use snapshot::Snapshot;
pub use widget::{
    flush, layout_top, run, set_resize_handler, set_view, DirectionType, Layouts, Orientation,
    Overflow, PickFlags, SizeRequestMode, TextDirection, Widget,
};
pub use window::{set_cursor_handler, CursorHandler, Window};

pub mod prelude {
    pub use crate::events::{EventControllerExt, GestureExt};
    pub use crate::glib::{Cast, CastNone, IsA, ObjectExt, ObjectType};
    pub use crate::widget::WidgetExt;
    pub use crate::window::RootExt;
}

pub mod subclass {
    pub mod prelude {
        pub use crate::glib::{
            ObjectImpl, ObjectImplExt, ObjectSubclass, ObjectSubclassExt, ObjectSubclassIsExt,
        };
        pub use crate::widget::{WidgetImpl, WidgetImplExt};
    }
}
