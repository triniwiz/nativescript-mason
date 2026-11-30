use mason_core::style::Overflow;
use mason_core::{Dimension, Mason, Point, Size};
use taffy::{Display, FlexDirection};

fn column_with_scroll_main(
    main_display: Display,
    overflow_y: Overflow,
    child_height: Option<f32>,
) -> (mason_core::Layout, mason_core::Layout) {
    let mut mason = Mason::new();
    let root = mason.create_node();
    let root_id = root.id();
    mason.with_style_mut(root_id, |s| {
        s.set_display(Display::Flex);
        s.set_flex_direction(FlexDirection::Column);
        s.set_size(Size {
            width: Dimension::length(300.0),
            height: Dimension::length(220.0),
        });
    });

    let header = mason.create_node();
    let header_id = header.id();
    mason.with_style_mut(header_id, |s| {
        s.set_size(Size {
            width: Dimension::percent(1.0),
            height: Dimension::length(36.0),
        });
        s.set_flex_shrink(0.0);
    });

    let main = mason.create_node();
    let main_id = main.id();
    mason.with_style_mut(main_id, |s| {
        s.set_display(main_display);
        s.set_flex_grow(1.0);
        s.set_flex_shrink(1.0);
        s.set_min_size(Size {
            width: Dimension::auto(),
            height: Dimension::length(0.0),
        });
        s.set_overflow(Point {
            x: Overflow::Visible,
            y: overflow_y,
        });
    });

    if let Some(ch) = child_height {
        let item = mason.create_node();
        let item_id = item.id();
        mason.with_style_mut(item_id, |s| {
            s.set_size(Size {
                width: Dimension::percent(1.0),
                height: Dimension::length(ch),
            });
        });
        mason.append_node(main_id, &[item_id]);
    }

    let footer = mason.create_node();
    let footer_id = footer.id();
    mason.with_style_mut(footer_id, |s| {
        s.set_size(Size {
            width: Dimension::percent(1.0),
            height: Dimension::length(36.0),
        });
        s.set_flex_shrink(0.0);
    });

    mason.append_node(root_id, &[header_id, main_id, footer_id]);
    mason.compute_wh(root_id, 300.0, 220.0);

    (mason.layout_raw(main_id), mason.layout_raw(footer_id))
}

#[test]
fn block_scroll_container_preserves_flex_grow_height_when_content_is_shorter() {
    let (main, footer) = column_with_scroll_main(Display::Block, Overflow::Auto, Some(24.0));
    assert_eq!(main.size.height, 148.0);
    assert_eq!(footer.location.y, 184.0);
}

#[test]
fn flex_scroll_container_preserves_flex_grow_height_when_content_is_shorter() {
    let (main, footer) = column_with_scroll_main(Display::Flex, Overflow::Scroll, Some(24.0));
    assert_eq!(main.size.height, 148.0);
    assert_eq!(footer.location.y, 184.0);
}

#[test]
fn grid_scroll_container_preserves_flex_grow_height_when_content_is_shorter() {
    let (main, footer) = column_with_scroll_main(Display::Grid, Overflow::Auto, Some(24.0));
    assert_eq!(main.size.height, 148.0);
    assert_eq!(footer.location.y, 184.0);
}

#[test]
fn empty_scroll_container_preserves_flex_grow_height() {
    let (main, footer) = column_with_scroll_main(Display::Block, Overflow::Auto, None);
    assert_eq!(main.size.height, 148.0);
    assert_eq!(footer.location.y, 184.0);
}

#[test]
fn overflowing_scroll_container_clamps_visible_height_and_preserves_content_size() {
    let (main, footer) = column_with_scroll_main(Display::Block, Overflow::Auto, Some(400.0));
    assert_eq!(main.size.height, 148.0);
    assert_eq!(footer.location.y, 184.0);
    assert!(
        main.scrollable_overflow_rect.bottom() >= 400.0,
        "expected scrollable content height >= 400.0, got {}",
        main.scrollable_overflow_rect.bottom()
    );
}

#[test]
fn horizontal_scroll_container_preserves_flex_grow_width() {
    let mut mason = Mason::new();
    let root = mason.create_node();
    let root_id = root.id();
    mason.with_style_mut(root_id, |s| {
        s.set_display(Display::Flex);
        s.set_flex_direction(FlexDirection::Row);
        s.set_size(Size {
            width: Dimension::length(300.0),
            height: Dimension::length(100.0),
        });
    });

    let left = mason.create_node();
    let left_id = left.id();
    mason.with_style_mut(left_id, |s| {
        s.set_size(Size {
            width: Dimension::length(40.0),
            height: Dimension::percent(1.0),
        });
        s.set_flex_shrink(0.0);
    });

    let middle = mason.create_node();
    let middle_id = middle.id();
    mason.with_style_mut(middle_id, |s| {
        s.set_display(Display::Block);
        s.set_flex_grow(1.0);
        s.set_flex_shrink(1.0);
        s.set_min_size(Size {
            width: Dimension::length(0.0),
            height: Dimension::auto(),
        });
        s.set_overflow(Point {
            x: Overflow::Auto,
            y: Overflow::Visible,
        });
    });

    let narrow_child = mason.create_node();
    let narrow_child_id = narrow_child.id();
    mason.with_style_mut(narrow_child_id, |s| {
        s.set_size(Size {
            width: Dimension::length(30.0),
            height: Dimension::length(20.0),
        });
    });
    mason.append_node(middle_id, &[narrow_child_id]);

    let right = mason.create_node();
    let right_id = right.id();
    mason.with_style_mut(right_id, |s| {
        s.set_size(Size {
            width: Dimension::length(40.0),
            height: Dimension::percent(1.0),
        });
        s.set_flex_shrink(0.0);
    });

    mason.append_node(root_id, &[left_id, middle_id, right_id]);
    mason.compute_wh(root_id, 300.0, 100.0);

    let middle_layout = mason.layout_raw(middle_id);
    let right_layout = mason.layout_raw(right_id);
    assert_eq!(middle_layout.size.width, 220.0);
    assert_eq!(right_layout.location.x, 260.0);
}

#[test]
fn non_flex_auto_height_scroll_container_still_shrinks_to_content() {
    let mut mason = Mason::new();
    let root = mason.create_node();
    let root_id = root.id();
    mason.with_style_mut(root_id, |s| {
        s.set_display(Display::Block);
        s.set_size(Size {
            width: Dimension::length(300.0),
            height: Dimension::length(220.0),
        });
    });

    let scroller = mason.create_node();
    let scroller_id = scroller.id();
    mason.with_style_mut(scroller_id, |s| {
        s.set_display(Display::Block);
        s.set_overflow(Point {
            x: Overflow::Visible,
            y: Overflow::Auto,
        });
    });

    let child = mason.create_node();
    let child_id = child.id();
    mason.with_style_mut(child_id, |s| {
        s.set_size(Size {
            width: Dimension::percent(1.0),
            height: Dimension::length(24.0),
        });
    });
    mason.append_node(scroller_id, &[child_id]);
    mason.append_node(root_id, &[scroller_id]);
    mason.compute_wh(root_id, 300.0, 220.0);

    assert_eq!(mason.layout_raw(scroller_id).size.height, 24.0);
}
