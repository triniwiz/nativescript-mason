use mason_core::css::box_values::BoxBasis;
use mason_core::css::declarations::apply_block;
use mason_core::css::filter::LengthBasis;
use mason_core::style::utils::calc_handle;
use mason_core::*;
use taffy::geometry::Size;
use taffy::style::{Dimension, Display, LengthPercentageAuto, Position};

// calc() mixing a percentage with a length resolves against the containing block at layout.

const BASIS: BoxBasis = BoxBasis {
    lengths: LengthBasis { em: 16.0, rem: 16.0, viewport: (400.0, 800.0) },
    scale: 1.0,
};

fn assert_rect(mason: &Mason, id: Id, label: &str, x: f32, y: f32, w: f32, h: f32) {
    let l = mason.layout_raw(id);
    assert!(
        (l.location.x - x).abs() < 0.01
            && (l.location.y - y).abs() < 0.01
            && (l.size.width - w).abs() < 0.01
            && (l.size.height - h).abs() < 0.01,
        "{label}: expected x={x} y={y} w={w} h={h}, got x={} y={} w={} h={}",
        l.location.x,
        l.location.y,
        l.size.width,
        l.size.height
    );
}

fn container(mason: &mut Mason, display: Display) -> (NodeRef, Id) {
    let parent = mason.create_node();
    let id = parent.id();
    mason.with_style_mut(id, |s| {
        s.set_display(display);
        s.set_position(Position::Relative);
        s.set_size(Size { width: Dimension::length(300.0), height: Dimension::length(200.0) });
    });
    (parent, id)
}

fn styled(mason: &mut Mason, css: &str) -> (NodeRef, Id) {
    let child = mason.create_node();
    let id = child.id();
    mason.with_style_mut(id, |s| {
        s.set_display(Display::Block);
        apply_block(css, &BASIS, 0, s.data_mut());
    });
    (child, id)
}

#[test]
fn absolute_insets_mix_percent_and_length() {
    let mut mason = Mason::new();
    let (_parent, pid) = container(&mut mason, Display::Block);
    let (_dot, dot) =
        styled(&mut mason, "position: absolute; width: 16px; height: 16px; left: calc(50% - 8px); top: calc(25% + 2px)");
    let (_end, end) =
        styled(&mut mason, "position: absolute; width: 10px; height: 10px; right: calc(10% + 5px); bottom: calc((100% - 20px) / 2)");
    mason.add_children(pid, &[dot, end]);
    mason.compute_wh(pid, 300.0, 200.0);

    assert_rect(&mason, dot, "left/top", 142.0, 52.0, 16.0, 16.0);
    // right 35, bottom 90.
    assert_rect(&mason, end, "right/bottom", 255.0, 100.0, 10.0, 10.0);
}

#[test]
fn sizes_margins_padding_and_basis_mix_percent_and_length() {
    let mut mason = Mason::new();
    let (_parent, pid) = container(&mut mason, Display::Flex);
    mason.with_style_mut(pid, |s| {
        apply_block("align-items: flex-start; gap: calc(10% - 10px)", &BASIS, 0, s.data_mut());
    });
    let (_a, a) = styled(
        &mut mason,
        "flex: 0 0 calc(50% - 20px); height: calc(50% + 4px); margin-left: calc(10% - 20px); padding-top: calc(5% + 1px)",
    );
    let (_b, b) = styled(&mut mason, "width: calc(20% + 10px); min-height: calc(25% - 10px); flex-shrink: 0");
    mason.add_children(pid, &[a, b]);
    mason.compute_wh(pid, 300.0, 200.0);

    // basis 130, height 104 (border-box: content height includes nothing else), margin-left 10.
    assert_rect(&mason, a, "basis/height/margin", 10.0, 0.0, 130.0, 104.0);
    // gap 20 after a's 140 px; width 70, min-height 40.
    assert_rect(&mason, b, "width/min-height", 160.0, 0.0, 70.0, 40.0);
}

#[test]
fn typed_setters_round_trip_calc() {
    let mut mason = Mason::new();
    let (_parent, pid) = container(&mut mason, Display::Block);
    let child = mason.create_node();
    let id = child.id();
    mason.with_style_mut(id, |s| {
        s.set_position(Position::Absolute);
        s.set_size(Size { width: Dimension::length(4.0), height: Dimension::length(4.0) });
        s.set_left_inset(LengthPercentageAuto::calc(calc_handle(0.5, -2.0)));
        s.set_top_inset(LengthPercentageAuto::length(0.0));
    });
    mason.add_children(pid, &[id]);
    mason.compute_wh(pid, 300.0, 200.0);
    assert_rect(&mason, id, "typed calc", 148.0, 0.0, 4.0, 4.0);

    // A plain value afterwards clears the calc length.
    mason.with_style_mut(id, |s| s.set_left_inset(LengthPercentageAuto::percent(0.5)));
    mason.compute_wh(pid, 300.0, 200.0);
    assert_rect(&mason, id, "plain percent", 150.0, 0.0, 4.0, 4.0);
}
