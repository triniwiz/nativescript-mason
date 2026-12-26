use mason_core::style::DisplayMode;
use mason_core::{Id, InlineSegment, Mason, NodeRef};
use std::ffi::{c_float, c_longlong, c_void};
use taffy::geometry::{Rect, Size};
use taffy::style::{Dimension, Display, LengthPercentageAuto, Position};

// `Mason::layout` gives a box's place in its tree parent, whichever ancestor it was laid out against.
#[test]
fn an_absolute_box_is_placed_in_its_parent_not_its_containing_block() {
    let mut mason = Mason::new();
    let root = mason.create_node();
    let middle = mason.create_node();
    let inner = mason.create_node();
    let pin = mason.create_node();
    mason.with_style_mut(root.id(), |s| {
        s.set_display(Display::Block);
        s.set_position(Position::Relative);
        s.set_size(Size {
            width: Dimension::length(200.0),
            height: Dimension::length(100.0),
        });
    });
    for id in [middle.id(), inner.id()] {
        mason.with_style_mut(id, |s| {
            s.set_display(Display::Block);
            s.set_position(Position::Static);
            let side = LengthPercentageAuto::length(20.0);
            s.set_margin(Rect {
                left: side,
                right: LengthPercentageAuto::length(0.0),
                top: LengthPercentageAuto::length(0.0),
                bottom: LengthPercentageAuto::length(0.0),
            });
            s.set_size(Size {
                width: Dimension::auto(),
                height: Dimension::length(30.0),
            });
        });
    }
    mason.with_style_mut(pin.id(), |s| {
        s.set_position(Position::Absolute);
        let zero = LengthPercentageAuto::length(0.0);
        s.set_inset(Rect {
            left: zero,
            right: zero,
            top: zero,
            bottom: zero,
        });
    });
    mason.append(root.id(), middle.id());
    mason.append(middle.id(), inner.id());
    mason.append(inner.id(), pin.id());
    mason.compute_wh(root.id(), 200.0, 100.0);

    let layout = mason.layout(pin.id());
    assert_eq!(layout[1..5], [-40.0, 0.0, 200.0, 100.0]);
}

extern "C" fn measure_60x20(
    _: *const c_void,
    _: c_float,
    _: c_float,
    _: c_float,
    _: c_float,
) -> c_longlong {
    mason_core::MeasureOutput::make(60.0, 20.0)
}

fn text(mason: &mut Mason, display: Display, mode: DisplayMode) -> NodeRef {
    let node = mason.create_text_node();
    mason.set_measure(node.id(), Some(measure_60x20), std::ptr::null_mut());
    mason.with_style_mut(node.id(), |s| {
        s.set_display(display);
        s.set_display_mode(mode);
        s.set_position(Position::Static);
    });
    mason.set_segments(
        node.id(),
        vec![InlineSegment::Text {
            width: 60.0,
            ascent: 15.0,
            descent: 5.0,
            flags: 0,
        }],
    );
    node
}

fn cover(mason: &mut Mason, position: Position) -> NodeRef {
    let node = mason.create_node();
    mason.with_style_mut(node.id(), |s| {
        s.set_position(position);
        let zero = LengthPercentageAuto::length(0.0);
        s.set_inset(Rect {
            left: zero,
            right: zero,
            top: zero,
            bottom: zero,
        });
    });
    node
}

fn card(mason: &mut Mason) -> NodeRef {
    let card = mason.create_node();
    mason.with_style_mut(card.id(), |s| {
        s.set_display(Display::Block);
        s.set_position(Position::Relative);
        s.set_size(Size {
            width: Dimension::length(200.0),
            height: Dimension::length(100.0),
        });
        s.set_padding(Rect::length(10.0));
    });
    card
}

fn rect(mason: &Mason, id: Id) -> Vec<f32> {
    mason.layout(id)[1..5].to_vec()
}

#[test]
fn text_leaves_out_of_flow_boxes_to_a_positioned_ancestor() {
    for position in [Position::Absolute, Position::Fixed] {
        let mut mason = Mason::new();
        let card = card(&mut mason);
        let title = text(&mut mason, Display::Block, DisplayMode::None);
        let link = text(&mut mason, Display::Flex, DisplayMode::Inline);
        let area = cover(&mut mason, position);
        mason.append(card.id(), title.id());
        mason.append(title.id(), link.id());
        mason.append(link.id(), area.id());
        mason.compute_wh(card.id(), 200.0, 100.0);
        assert_eq!(rect(&mason, title.id()), [10.0, 10.0, 180.0, 20.0]);
        let origin = if position == Position::Fixed { 0.0 } else { -10.0 };
        assert_eq!(rect(&mason, area.id()), [origin, origin, 200.0, 100.0]);
    }
}

#[test]
fn positioned_text_holds_its_own_out_of_flow_boxes() {
    let mut mason = Mason::new();
    let card = card(&mut mason);
    let title = text(&mut mason, Display::Block, DisplayMode::None);
    let badge = text(&mut mason, Display::Block, DisplayMode::Box);
    let area = cover(&mut mason, Position::Absolute);
    mason.with_style_mut(badge.id(), |s| s.set_position(Position::Relative));
    mason.append(card.id(), title.id());
    mason.append(title.id(), badge.id());
    mason.append(badge.id(), area.id());
    mason.compute_wh(card.id(), 200.0, 100.0);
    assert_eq!(rect(&mason, area.id()), [0.0, 0.0, 60.0, 20.0]);
}

#[test]
fn text_with_only_an_out_of_flow_box_keeps_its_line() {
    let mut mason = Mason::new();
    let card = card(&mut mason);
    let title = text(&mut mason, Display::Block, DisplayMode::None);
    let area = cover(&mut mason, Position::Absolute);
    mason.append(card.id(), title.id());
    mason.append(title.id(), area.id());
    mason.compute_wh(card.id(), 200.0, 100.0);
    assert_eq!(rect(&mason, title.id()), [10.0, 10.0, 180.0, 20.0]);
}
