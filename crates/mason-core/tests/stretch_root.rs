use mason_core::*;
use taffy::geometry::{Rect, Size};
use taffy::style::{Dimension, Display, FlexDirection, LengthPercentage, LengthPercentageAuto};

// A list row is laid out as a block-level box in a container as wide as the row.

fn row(mason: &mut Mason, display: Display) -> (Id, Id, [NodeRef; 2]) {
    let refs = [mason.create_node(), mason.create_node()];
    let (root, child) = (refs[0].id(), refs[1].id());
    mason.with_style_mut(root, |s| {
        s.set_display(display);
        s.set_flex_direction(FlexDirection::Column);
        s.set_margin(Rect {
            left: LengthPercentageAuto::length(12.0),
            right: LengthPercentageAuto::length(12.0),
            top: LengthPercentageAuto::length(6.0),
            bottom: LengthPercentageAuto::length(6.0),
        });
        s.set_padding(Rect {
            left: LengthPercentage::length(10.0),
            right: LengthPercentage::length(10.0),
            top: LengthPercentage::length(0.0),
            bottom: LengthPercentage::length(0.0),
        });
    });
    mason.with_style_mut(child, |s| {
        s.set_size(Size {
            width: Dimension::length(50.0),
            height: Dimension::length(20.0),
        });
    });
    mason.append_node(root, &[child]);
    (root, child, refs)
}

#[test]
fn a_flex_row_shrinks_to_fit_unless_stretched() {
    let mut mason = Mason::new();
    let (root, _, _refs) = row(&mut mason, Display::Flex);

    mason.compute_wh(root, 400.0, -2.0);
    assert_eq!(mason.layout_raw(root).size.width, 70.0);

    mason.set_stretch_root(root, true);
    mason.compute_wh(root, 400.0, -2.0);
    let layout = mason.layout_raw(root);
    assert_eq!(layout.size.width, 376.0);
    assert_eq!(layout.location.x, 12.0);
    assert_eq!(layout.location.y, 6.0);

    mason.set_stretch_root(root, false);
    mason.compute_wh(root, 400.0, -2.0);
    assert_eq!(mason.layout_raw(root).size.width, 70.0);
}

#[test]
fn a_stretched_grid_row_and_its_children_use_the_filled_width() {
    let mut mason = Mason::new();
    let (root, child, _refs) = row(&mut mason, Display::Grid);
    mason.with_style_mut(child, |s| {
        s.set_size(Size {
            width: Dimension::percent(1.0),
            height: Dimension::length(20.0),
        });
    });
    mason.set_stretch_root(root, true);
    mason.compute_wh(root, 300.0, -2.0);
    assert_eq!(mason.layout_raw(root).size.width, 276.0);
    assert_eq!(mason.layout_raw(child).size.width, 256.0);
}

#[test]
fn a_stretched_row_keeps_its_own_width_and_max_width() {
    let mut mason = Mason::new();
    let (root, _, _refs) = row(&mut mason, Display::Flex);
    mason.set_stretch_root(root, true);

    mason.with_style_mut(root, |s| {
        s.set_max_size(Size {
            width: Dimension::length(200.0),
            height: Dimension::auto(),
        });
    });
    mason.compute_wh(root, 400.0, -2.0);
    assert_eq!(mason.layout_raw(root).size.width, 200.0);

    mason.with_style_mut(root, |s| {
        s.set_size(Size {
            width: Dimension::length(150.0),
            height: Dimension::auto(),
        });
    });
    mason.compute_wh(root, 400.0, -2.0);
    assert_eq!(mason.layout_raw(root).size.width, 150.0);
}

#[test]
fn a_stretched_content_box_row_fills_with_its_border_box() {
    let mut mason = Mason::new();
    let (root, _, _refs) = row(&mut mason, Display::Flex);
    mason.with_style_mut(root, |s| s.set_box_sizing(taffy::BoxSizing::ContentBox));
    mason.set_stretch_root(root, true);
    mason.compute_wh(root, 400.0, -2.0);
    assert_eq!(mason.layout_raw(root).size.width, 376.0);
}

#[test]
fn a_stretched_row_offered_max_content_shrinks_to_fit() {
    let mut mason = Mason::new();
    let (root, _, _refs) = row(&mut mason, Display::Flex);
    mason.set_stretch_root(root, true);
    mason.compute_wh(root, -2.0, -2.0);
    assert_eq!(mason.layout_raw(root).size.width, 70.0);
}

#[test]
fn an_inline_level_root_keeps_its_content_width() {
    let mut mason = Mason::new();
    let (root, _, _refs) = row(&mut mason, Display::Flex);
    mason.with_style_mut(root, |s| s.set_display_mode(style::DisplayMode::Box));
    mason.set_stretch_root(root, true);
    mason.compute_wh(root, 400.0, -2.0);
    assert_eq!(mason.layout_raw(root).size.width, 70.0);
}
