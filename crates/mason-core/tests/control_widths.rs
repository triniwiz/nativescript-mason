use mason_core::style::DisplayMode;
use mason_core::{Mason, NodeRef};
use std::ffi::{c_float, c_longlong, c_void};
use taffy::geometry::{Rect, Size};
use taffy::style::{AvailableSpace, Dimension, Display, FlexDirection, LengthPercentageAuto, Position};

extern "C" fn measure_60x20(
    _: *const c_void,
    known_width: c_float,
    known_height: c_float,
    _: c_float,
    _: c_float,
) -> c_longlong {
    let or = |known: f32, own: f32| if known.is_nan() || known < 0.0 { own } else { known };
    mason_core::MeasureOutput::make(or(known_width, 60.0), or(known_height, 20.0))
}

fn size_in(container: Display, make: fn(&mut Mason) -> NodeRef, position: Position) -> [f32; 2] {
    let mut mason = Mason::new();
    let root = mason.create_node();
    mason.with_style_mut(root.id(), |s| {
        s.set_display(container);
        s.set_position(Position::Relative);
        s.set_flex_direction(FlexDirection::Column);
        s.set_size(Size {
            width: Dimension::length(400.0),
            height: Dimension::length(200.0),
        });
    });
    let control = make(&mut mason);
    mason.set_measure(control.id(), Some(measure_60x20), std::ptr::null_mut());
    mason.with_style_mut(control.id(), |s| {
        s.set_display(Display::Block);
        s.set_display_mode(DisplayMode::None);
        s.set_position(position);
        if position == Position::Absolute {
            s.set_inset(Rect {
                left: LengthPercentageAuto::length(0.0),
                right: LengthPercentageAuto::length(0.0),
                top: LengthPercentageAuto::auto(),
                bottom: LengthPercentageAuto::auto(),
            });
        }
    });
    mason.append(root.id(), control.id());
    mason.compute_wh(root.id(), 400.0, 200.0);
    let layout = mason.layout(control.id());
    [layout[3], layout[4]]
}

#[test]
fn a_block_button_is_as_wide_as_its_content() {
    let make = |m: &mut Mason| m.create_button_node();
    assert_eq!(size_in(Display::Block, make, Position::Static), [60.0, 20.0]);
    assert_eq!(size_in(Display::Flex, make, Position::Static), [400.0, 20.0]);
    assert_eq!(size_in(Display::Block, make, Position::Absolute), [400.0, 20.0]);
}

#[test]
fn a_block_image_is_its_own_size() {
    let make = |m: &mut Mason| m.create_image_node();
    assert_eq!(size_in(Display::Block, make, Position::Static), [60.0, 20.0]);
    assert_eq!(size_in(Display::Block, make, Position::Absolute), [60.0, 20.0]);
}

#[test]
fn a_shrink_to_fit_block_counts_its_childs_margins() {
    let mut mason = Mason::new();
    let root = mason.create_node();
    let row = mason.create_node();
    let item = mason.create_node();
    let text = mason.create_text_node();
    mason.set_measure(text.id(), Some(measure_60x20), std::ptr::null_mut());
    mason.with_style_mut(root.id(), |s| {
        s.set_display(Display::Block);
        s.set_size(Size {
            width: Dimension::length(400.0),
            height: Dimension::auto(),
        });
    });
    mason.with_style_mut(row.id(), |s| s.set_display(Display::Flex));
    mason.with_style_mut(item.id(), |s| s.set_display(Display::Block));
    mason.with_style_mut(text.id(), |s| {
        s.set_display(Display::Block);
        s.set_display_mode(DisplayMode::None);
        let side = LengthPercentageAuto::length(40.0);
        s.set_margin(Rect {
            left: side,
            right: side,
            top: side,
            bottom: side,
        });
    });
    mason.append(root.id(), row.id());
    mason.append(row.id(), item.id());
    mason.append(item.id(), text.id());
    mason.compute_wh(root.id(), 400.0, 200.0);
    assert_eq!(mason.layout(item.id())[1..5], [0.0, 0.0, 140.0, 100.0]);
    assert_eq!(mason.layout(text.id())[1..5], [40.0, 40.0, 60.0, 20.0]);
}

#[test]
fn an_inline_level_root_shrinks_to_its_content() {
    let width = |mode: DisplayMode| {
        let mut mason = Mason::new();
        let root = mason.create_node();
        mason.with_style_mut(root.id(), |s| {
            s.set_display(Display::Block);
            s.set_display_mode(mode);
        });
        let child = mason.create_node();
        mason.with_style_mut(child.id(), |s| {
            s.set_size(Size {
                width: Dimension::length(50.0),
                height: Dimension::length(20.0),
            })
        });
        mason.append(root.id(), child.id());
        let space = Size {
            width: AvailableSpace::Definite(400.0),
            height: AvailableSpace::MaxContent,
        };
        mason.compute_size(root.id(), space);
        mason.layout(root.id())[3]
    };
    assert_eq!(width(DisplayMode::Box), 50.0);
    assert_eq!(width(DisplayMode::Inline), 50.0);
    assert_eq!(width(DisplayMode::None), 400.0);
}
