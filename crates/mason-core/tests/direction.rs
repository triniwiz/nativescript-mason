use mason_core::style::{Overflow, WritingMode};
use mason_core::*;
use taffy::style::Direction;

// `direction` is inherited, and a right-to-left scroll container scrolls to what overflows it
// on the left.

extern "C" fn measure(
    _data: *const std::ffi::c_void,
    _known_w: std::ffi::c_float,
    _known_h: std::ffi::c_float,
    _avail_w: std::ffi::c_float,
    _avail_h: std::ffi::c_float,
) -> std::ffi::c_longlong {
    MeasureOutput::make(300.0, 10.0)
}

fn div(mason: &mut Mason, parent: Option<Id>, f: impl FnMut(&mut style::Style)) -> NodeRef {
    let node = mason.create_node();
    mason.with_style_mut(node.id(), f);
    if let Some(parent) = parent {
        mason.append(parent, node.id());
    }
    node
}

fn sized(width: f32, height: f32) -> impl FnMut(&mut style::Style) {
    move |s| {
        s.set_display(Display::Block);
        s.set_size(Size {
            width: Dimension::length(width),
            height: Dimension::length(height),
        });
    }
}

fn block(s: &mut style::Style) {
    s.set_display(Display::Block);
}

fn x(mason: &Mason, node: &NodeRef) -> f32 {
    mason.layout(node.id())[1]
}

#[test]
fn descendants_take_the_direction() {
    let mut mason = Mason::new();
    let root = div(&mut mason, None, sized(200.0, 100.0));
    let outer = div(&mut mason, Some(root.id()), block);
    let inner = div(&mut mason, Some(outer.id()), block);
    let leaf = div(&mut mason, Some(inner.id()), sized(50.0, 10.0));
    mason.compute_wh(root.id(), 200.0, 100.0);
    assert_eq!(x(&mason, &leaf), 0.0);

    mason.with_style_mut(root.id(), |s| s.set_direction(Direction::Rtl));
    mason.compute_wh(root.id(), 200.0, 100.0);
    assert_eq!(x(&mason, &leaf), 150.0);

    mason.with_style_mut(inner.id(), |s| s.set_direction(Direction::Ltr));
    mason.compute_wh(root.id(), 200.0, 100.0);
    assert_eq!(x(&mason, &leaf), 0.0, "an own direction wins");
}

#[test]
fn a_moved_box_takes_its_new_parent_s_direction() {
    let mut mason = Mason::new();
    let root = div(&mut mason, None, sized(200.0, 100.0));
    let rtl = div(&mut mason, Some(root.id()), |s| {
        s.set_display(Display::Block);
        s.set_direction(Direction::Rtl);
    });
    let ltr = div(&mut mason, Some(root.id()), block);
    let row = div(&mut mason, Some(rtl.id()), |s| s.set_display(Display::Flex));
    let item = div(&mut mason, Some(row.id()), sized(50.0, 10.0));
    mason.compute_wh(root.id(), 200.0, 100.0);
    assert_eq!(x(&mason, &item), 150.0);
    mason.append(ltr.id(), row.id());
    mason.compute_wh(root.id(), 200.0, 100.0);
    assert_eq!(x(&mason, &item), 0.0);
}

fn scroller(s: &mut style::Style) {
    sized(200.0, 50.0)(s);
    s.set_direction(Direction::Rtl);
    s.set_overflow(taffy::Point {
        x: Overflow::Auto,
        y: Overflow::Auto,
    });
}

#[test]
fn a_right_to_left_scroller_reaches_its_left_overflow() {
    let mut mason = Mason::new();
    let root = div(&mut mason, None, sized(400.0, 100.0));
    let scroll = div(&mut mason, Some(root.id()), scroller);
    let wide = div(&mut mason, Some(scroll.id()), sized(500.0, 10.0));
    let narrow = div(&mut mason, Some(scroll.id()), sized(50.0, 10.0));
    let placed = div(&mut mason, Some(scroll.id()), |s| {
        sized(20.0, 10.0)(s);
        s.set_position(Position::Absolute);
    });
    mason.compute_wh(root.id(), 400.0, 100.0);
    assert_eq!(x(&mason, &wide), 0.0);
    assert_eq!(x(&mason, &narrow), 450.0);
    assert_eq!(x(&mason, &placed), 480.0);
    assert_eq!(mason.layout(scroll.id())[17], 500.0, "content width");
    // A second pass from the caches keeps the places.
    mason.mark_dirty(root.id());
    mason.compute_wh(root.id(), 400.0, 100.0);
    assert_eq!(x(&mason, &narrow), 450.0);
}

#[test]
fn text_overflows_a_right_to_left_box_on_its_left() {
    let mut mason = Mason::new();
    let root = div(&mut mason, None, sized(400.0, 100.0));
    let scroll = div(&mut mason, Some(root.id()), scroller);
    let text = div(&mut mason, Some(scroll.id()), block);
    mason.set_measure(text.id(), Some(measure), std::ptr::null_mut());
    mason.compute_wh(root.id(), 400.0, 100.0);
    assert_eq!(mason.layout(scroll.id())[17], 300.0, "content width");
}

#[test]
fn a_clipped_box_keeps_its_content_in_place() {
    let mut mason = Mason::new();
    let root = div(&mut mason, None, sized(400.0, 100.0));
    let clip = div(&mut mason, Some(root.id()), |s| {
        scroller(s);
        s.set_overflow(taffy::Point {
            x: Overflow::Hidden,
            y: Overflow::Hidden,
        });
    });
    let wide = div(&mut mason, Some(clip.id()), sized(500.0, 10.0));
    mason.compute_wh(root.id(), 400.0, 100.0);
    assert_eq!(x(&mason, &wide), -300.0);
}

#[test]
fn vertical_text_keeps_its_own_scroll_side() {
    let mut mason = Mason::new();
    let root = div(&mut mason, None, sized(400.0, 100.0));
    let scroll = div(&mut mason, Some(root.id()), |s| {
        scroller(s);
        s.set_writing_mode(WritingMode::VerticalLr);
    });
    let wide = div(&mut mason, Some(scroll.id()), sized(500.0, 10.0));
    mason.compute_wh(root.id(), 400.0, 100.0);
    assert_eq!(x(&mason, &wide), 0.0);
}
