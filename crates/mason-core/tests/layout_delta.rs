use mason_core::style::{DisplayMode, Overflow, WritingMode};
use mason_core::*;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

fn flex_col(mason: &mut Mason, width: Option<f32>, height: Option<f32>) -> NodeRef {
    let node = mason.create_node();
    mason.with_style_mut(node.id(), |s| {
        s.set_display(Display::Flex);
        s.set_flex_direction(FlexDirection::Column);
        s.set_size(Size {
            width: width.map_or(Dimension::auto(), Dimension::length),
            height: height.map_or(Dimension::auto(), Dimension::length),
        });
    });
    node
}

fn block(mason: &mut Mason, width: Option<f32>, height: Option<f32>) -> NodeRef {
    let node = mason.create_node();
    mason.with_style_mut(node.id(), |s| {
        s.set_display(Display::Block);
        s.set_size(Size {
            width: width.map_or(Dimension::auto(), Dimension::length),
            height: height.map_or(Dimension::auto(), Dimension::length),
        });
    });
    node
}

fn delta_map(mason: &Mason, root: Id, since_epoch: u64) -> (u64, HashMap<Id, LayoutDeltaRecord>) {
    let (epoch, records) = mason.layout_delta_records(root, since_epoch);
    let map = records.into_iter().collect();
    (epoch, map)
}

#[test]
fn sibling_shift_exports_shifted_sibling_without_clean_descendants() {
    let mut mason = Mason::new();
    let root = flex_col(&mut mason, Some(200.0), None);
    let sibling_a = block(&mut mason, Some(200.0), Some(40.0));
    let sibling_b = flex_col(&mut mason, Some(200.0), None);
    let b_child_1 = block(&mut mason, Some(100.0), Some(20.0));
    let b_child_2 = block(&mut mason, Some(100.0), Some(30.0));
    let b_grandchild = block(&mut mason, Some(50.0), Some(15.0));

    mason.append(b_child_1.id(), b_grandchild.id());
    mason.append_node(sibling_b.id(), &[b_child_1.id(), b_child_2.id()]);
    mason.append_node(root.id(), &[sibling_a.id(), sibling_b.id()]);

    mason.compute_wh(root.id(), 200.0, 600.0);
    let (epoch1, cold) = delta_map(&mason, root.id(), 0);
    assert_eq!(cold.len(), 6);
    assert_eq!(cold[&sibling_b.id()].y, 40.0);

    // Grow sibling A -> sibling B shifts from y=40 to y=90, but B's subtree stays clean.
    mason.with_style_mut(sibling_a.id(), |s| {
        s.set_size(Size {
            width: Dimension::length(200.0),
            height: Dimension::length(90.0),
        });
    });
    mason.compute_wh(root.id(), 200.0, 600.0);
    let (epoch2, delta) = delta_map(&mason, root.id(), epoch1);
    assert!(epoch2 > epoch1);
    assert!(delta.contains_key(&root.id()));
    assert!(delta.contains_key(&sibling_a.id()));
    assert!(delta.contains_key(&sibling_b.id()));
    assert_eq!(delta[&sibling_b.id()].y, 90.0);
    assert!(
        !delta.contains_key(&b_child_1.id()),
        "clean child of shifted sibling must not be re-exported"
    );
    assert!(
        !delta.contains_key(&b_child_2.id()),
        "clean child of shifted sibling must not be re-exported"
    );
    assert!(
        !delta.contains_key(&b_grandchild.id()),
        "clean grandchild of shifted sibling must not be re-exported"
    );

    // Repeating compute with no changes yields an empty delta.
    mason.compute_wh(root.id(), 200.0, 600.0);
    let (_, empty) = delta_map(&mason, root.id(), epoch2);
    assert!(empty.is_empty());
}

#[test]
fn deep_leaf_mutation_prunes_clean_sibling_branches() {
    let mut mason = Mason::new();
    let root = flex_col(&mut mason, Some(400.0), Some(600.0));

    let clean_branch = flex_col(&mut mason, Some(400.0), Some(120.0));
    let mut clean_leaves = Vec::new();
    for _ in 0..8 {
        let leaf = block(&mut mason, Some(80.0), Some(10.0));
        mason.append(clean_branch.id(), leaf.id());
        clean_leaves.push(leaf);
    }

    let dirty_branch = flex_col(&mut mason, Some(400.0), Some(300.0));
    let wrapper = flex_col(&mut mason, Some(400.0), None);
    let target = block(&mut mason, Some(40.0), Some(20.0));
    mason.append(wrapper.id(), target.id());
    mason.append(dirty_branch.id(), wrapper.id());
    mason.append_node(root.id(), &[clean_branch.id(), dirty_branch.id()]);

    mason.compute_wh(root.id(), 400.0, 600.0);
    let (epoch1, cold) = delta_map(&mason, root.id(), 0);
    assert_eq!(cold.len(), 13);

    // Mutate deep leaf inside fixed-height dirty_branch.
    mason.with_style_mut(target.id(), |s| {
        s.set_size(Size {
            width: Dimension::length(40.0),
            height: Dimension::length(60.0),
        });
    });
    mason.compute_wh(root.id(), 400.0, 600.0);
    let (_, delta) = delta_map(&mason, root.id(), epoch1);

    assert!(delta.contains_key(&target.id()));
    assert_eq!(delta[&target.id()].height, 60.0);
    assert!(delta.contains_key(&wrapper.id()));
    assert_eq!(delta[&wrapper.id()].height, 60.0);
    assert!(!delta.contains_key(&clean_branch.id()));
    for leaf in &clean_leaves {
        assert!(!delta.contains_key(&leaf.id()));
    }
}

#[test]
fn scroll_container_clamping_is_tracked_in_delta() {
    let mut mason = Mason::new();
    let root = block(&mut mason, Some(200.0), Some(100.0));
    let scroller = block(&mut mason, Some(200.0), None);
    mason.with_style_mut(scroller.id(), |s| {
        s.set_overflow(Point {
            x: Overflow::Visible,
            y: Overflow::Scroll,
        });
    });
    let tall_child = block(&mut mason, Some(200.0), Some(150.0));
    mason.append(scroller.id(), tall_child.id());
    mason.append(root.id(), scroller.id());

    mason.compute_wh(root.id(), 200.0, 100.0);
    let (epoch1, cold) = delta_map(&mason, root.id(), 0);
    assert_eq!(cold[&scroller.id()].height, 100.0);
    assert!(cold[&scroller.id()].content_height >= 150.0);

    // Grow tall_child further -> scroller stays clamped at 100, content_height grows to 260.
    mason.with_style_mut(tall_child.id(), |s| {
        s.set_size(Size {
            width: Dimension::length(200.0),
            height: Dimension::length(260.0),
        });
    });
    mason.compute_wh(root.id(), 200.0, 100.0);
    let (_, delta) = delta_map(&mason, root.id(), epoch1);
    assert!(delta.contains_key(&scroller.id()));
    assert_eq!(delta[&scroller.id()].height, 100.0);
    assert!(delta[&scroller.id()].content_height >= 260.0);
}

#[test]
fn inline_run_writebacks_are_tracked_in_delta() {
    let mut mason = Mason::new();
    let root = block(&mut mason, Some(300.0), None);
    let para = block(&mut mason, Some(300.0), None);

    let span1 = mason.create_text_node();
    mason.with_style_mut(span1.id(), |s| {
        s.set_display(Display::Block);
        s.set_display_mode(DisplayMode::Inline);
    });
    mason.set_segments(
        span1.id(),
        vec![InlineSegment::Text {
            width: 50.0,
            ascent: 12.0,
            descent: 4.0,
            flags: 0,
        }],
    );

    let span2 = mason.create_text_node();
    mason.with_style_mut(span2.id(), |s| {
        s.set_display(Display::Block);
        s.set_display_mode(DisplayMode::Inline);
    });
    mason.set_segments(
        span2.id(),
        vec![InlineSegment::Text {
            width: 60.0,
            ascent: 12.0,
            descent: 4.0,
            flags: 0,
        }],
    );

    let clean_sibling = block(&mut mason, Some(300.0), Some(20.0));
    mason.append_node(para.id(), &[span1.id(), span2.id()]);
    mason.append_node(root.id(), &[clean_sibling.id(), para.id()]);

    mason.compute_wh(root.id(), 300.0, 400.0);
    let (epoch1, cold) = delta_map(&mason, root.id(), 0);
    assert_eq!(cold.len(), 5);
    let span2_x_before = cold[&span2.id()].x;

    // Widen span1 so span2 shifts horizontally inside the inline run.
    mason.set_segments(
        span1.id(),
        vec![InlineSegment::Text {
            width: 120.0,
            ascent: 12.0,
            descent: 4.0,
            flags: 0,
        }],
    );
    mason.compute_wh(root.id(), 300.0, 400.0);
    let (_, delta) = delta_map(&mason, root.id(), epoch1);

    assert!(delta.contains_key(&span1.id()));
    assert!(delta.contains_key(&span2.id()));
    assert!(delta[&span2.id()].x > span2_x_before);
    assert!(!delta.contains_key(&clean_sibling.id()));
}

#[test]
fn vertical_writing_mode_physicalization_is_tracked_in_delta() {
    let mut mason = Mason::new();
    let root = block(&mut mason, Some(200.0), Some(200.0));
    let vert = block(&mut mason, Some(200.0), Some(200.0));
    mason.with_style_mut(vert.id(), |s| {
        s.set_writing_mode(WritingMode::VerticalRl);
    });
    let first = block(&mut mason, Some(30.0), Some(100.0));
    let second = block(&mut mason, Some(40.0), Some(100.0));
    mason.append_node(vert.id(), &[first.id(), second.id()]);
    mason.append(root.id(), vert.id());

    mason.compute_wh(root.id(), 200.0, 200.0);
    let (epoch1, cold) = delta_map(&mason, root.id(), 0);
    let second_x_before = cold[&second.id()].x;

    // Widen `first` along the physical X axis (block axis in vertical-rl), shifting `second` left.
    mason.with_style_mut(first.id(), |s| {
        s.set_size(Size {
            width: Dimension::length(70.0),
            height: Dimension::length(100.0),
        });
    });
    mason.compute_wh(root.id(), 200.0, 200.0);
    let (_, delta) = delta_map(&mason, root.id(), epoch1);
    assert!(delta.contains_key(&first.id()));
    assert!(delta.contains_key(&second.id()));
    assert!(delta[&second.id()].x < second_x_before);
}

#[test]
fn details_toggle_exports_hidden_and_revealed_children() {
    let mut mason = Mason::new();
    let root = block(&mut mason, Some(200.0), None);
    let details = block(&mut mason, Some(200.0), None);
    let summary = block(&mut mason, Some(200.0), Some(20.0));
    // Zero-height body ensures IS_HIDDEN toggle still exports even if geometry were 0x0.
    let body = block(&mut mason, Some(200.0), Some(0.0));
    let sibling = block(&mut mason, Some(200.0), Some(25.0));

    mason.append_node(details.id(), &[summary.id(), body.id()]);
    mason.append_node(root.id(), &[sibling.id(), details.id()]);
    mason.set_details(details.id(), DETAILS_ROLE_DETAILS, false);
    mason.set_details(summary.id(), DETAILS_ROLE_SUMMARY, false);

    mason.compute_wh(root.id(), 200.0, 400.0);
    let (epoch1, _) = delta_map(&mason, root.id(), 0);
    assert!(mason.is_hidden(body.id()));

    // Open details: body's IS_HIDDEN flips from true to false -> must appear in delta.
    mason.set_details(details.id(), DETAILS_ROLE_DETAILS, true);
    mason.compute_wh(root.id(), 200.0, 400.0);
    let (epoch2, delta_open) = delta_map(&mason, root.id(), epoch1);
    assert!(!mason.is_hidden(body.id()));
    assert!(delta_open.contains_key(&body.id()));
    assert!(!delta_open.contains_key(&sibling.id()));

    // Close details again: body's IS_HIDDEN flips back -> must appear in delta.
    mason.set_details(details.id(), DETAILS_ROLE_DETAILS, false);
    mason.compute_wh(root.id(), 200.0, 400.0);
    let (_, delta_close) = delta_map(&mason, root.id(), epoch2);
    assert!(mason.is_hidden(body.id()));
    assert!(delta_close.contains_key(&body.id()));
}

#[test]
fn structural_add_and_remove_export_affected_nodes() {
    let mut mason = Mason::new();
    let root = flex_col(&mut mason, Some(200.0), None);
    let clean = block(&mut mason, Some(200.0), Some(20.0));
    let container = flex_col(&mut mason, Some(200.0), None);
    let item1 = block(&mut mason, Some(100.0), Some(30.0));
    mason.append(container.id(), item1.id());
    mason.append_node(root.id(), &[clean.id(), container.id()]);

    mason.compute_wh(root.id(), 200.0, 500.0);
    let (epoch1, _) = delta_map(&mason, root.id(), 0);

    // Add a new 0x0 child (same as default layout) -> must still be exported!
    let item2 = block(&mut mason, Some(0.0), Some(0.0));
    mason.append(container.id(), item2.id());
    mason.compute_wh(root.id(), 200.0, 500.0);
    let (epoch2, delta_add) = delta_map(&mason, root.id(), epoch1);
    assert!(delta_add.contains_key(&container.id()));
    assert_eq!(delta_add[&container.id()].child_count, 2);
    assert!(delta_add.contains_key(&item2.id()));
    assert!(!delta_add.contains_key(&clean.id()));

    // Remove item2 -> container must be exported with child_count = 1.
    mason.remove_child(container.id(), item2.id());
    mason.compute_wh(root.id(), 200.0, 500.0);
    let (_, delta_rem) = delta_map(&mason, root.id(), epoch2);
    assert!(delta_rem.contains_key(&container.id()));
    assert_eq!(delta_rem[&container.id()].child_count, 1);
    assert!(!delta_rem.contains_key(&clean.id()));
}

#[test]
fn use_rounding_tracks_cumulative_subpixel_changes_and_mode_flips() {
    let mut mason = Mason::new();
    mason.set_use_rounding(true);
    let root = flex_col(&mut mason, Some(200.0), None);
    let top = block(&mut mason, Some(200.0), Some(10.0));
    let box_b = flex_col(&mut mason, Some(200.0), None);
    let child_c = block(&mut mason, Some(100.0), Some(10.4));
    let child_d = block(&mut mason, Some(100.0), Some(10.4));

    mason.append_node(box_b.id(), &[child_c.id(), child_d.id()]);
    mason.append_node(root.id(), &[top.id(), box_b.id()]);

    mason.compute_wh(root.id(), 200.0, 400.0);
    let (epoch1, cold) = delta_map(&mason, root.id(), 0);

    // Shift `top` by +0.4: top goes 10.0 -> 10.4 (rounds to 10), box_b goes y=10.4 (rounds to 10),
    // child_c at abs_y=10.4..20.8 (rounds 10..21 -> h=11 vs previous 10..20 -> h=10!).
    mason.with_style_mut(top.id(), |s| {
        s.set_size(Size {
            width: Dimension::length(200.0),
            height: Dimension::length(10.4),
        });
    });
    mason.compute_wh(root.id(), 200.0, 400.0);
    let (epoch2, delta_subpixel) = delta_map(&mason, root.id(), epoch1);
    let final_c = mason.layout_raw(child_c.id());
    assert_ne!(
        final_c.size.height,
        cold[&child_c.id()].height,
        "test setup must trigger a subpixel rounding change on child_c"
    );
    assert!(
        delta_subpixel.contains_key(&child_c.id()),
        "rounded final_layout change must be exported when use_rounding=true"
    );

    // Shift `top` by an exact integer (+10.0 -> 20.4): box_b moves by +10, but child_c/child_d
    // have identical rounded local coordinates and sizes -> must NOT be re-exported.
    mason.with_style_mut(top.id(), |s| {
        s.set_size(Size {
            width: Dimension::length(200.0),
            height: Dimension::length(20.4),
        });
    });
    mason.compute_wh(root.id(), 200.0, 400.0);
    let (epoch3, delta_integer) = delta_map(&mason, root.id(), epoch2);
    assert!(delta_integer.contains_key(&box_b.id()));
    assert!(!delta_integer.contains_key(&child_c.id()));
    assert!(!delta_integer.contains_key(&child_d.id()));

    // Flipping use_rounding from true to false forces a full export on the next delta.
    mason.set_use_rounding(false);
    mason.compute_wh(root.id(), 200.0, 400.0);
    let (_, delta_flip) = delta_map(&mason, root.id(), epoch3);
    assert_eq!(delta_flip.len(), 5);
}

#[test]
fn multiple_computes_accumulate_deltas_since_last_export() {
    let mut mason = Mason::new();
    let root = flex_col(&mut mason, Some(200.0), Some(400.0));
    let a = block(&mut mason, Some(100.0), Some(20.0));
    let b = block(&mut mason, Some(100.0), Some(20.0));
    let c = block(&mut mason, Some(100.0), Some(20.0));
    mason.append_node(root.id(), &[a.id(), b.id(), c.id()]);

    mason.compute_wh(root.id(), 200.0, 400.0);
    let (epoch1, _) = delta_map(&mason, root.id(), 0);

    // Compute #1 mutates `a` (no export yet).
    mason.with_style_mut(a.id(), |s| {
        s.set_size(Size {
            width: Dimension::length(120.0),
            height: Dimension::length(20.0),
        });
    });
    mason.compute_wh(root.id(), 200.0, 400.0);

    // Compute #2 mutates `c` (no export yet).
    mason.with_style_mut(c.id(), |s| {
        s.set_size(Size {
            width: Dimension::length(140.0),
            height: Dimension::length(20.0),
        });
    });
    mason.compute_wh(root.id(), 200.0, 400.0);

    // Single export since epoch1 must contain both `a` and `c`, and not `b`.
    let (_, delta) = delta_map(&mason, root.id(), epoch1);
    assert!(delta.contains_key(&a.id()));
    assert_eq!(delta[&a.id()].width, 120.0);
    assert!(delta.contains_key(&c.id()));
    assert_eq!(delta[&c.id()].width, 140.0);
    assert!(!delta.contains_key(&b.id()));
}

fn inline_span(mason: &mut Mason) -> NodeRef {
    let node = mason.create_text_node();
    mason.with_style_mut(node.id(), |s| {
        s.set_display(Display::Block);
        s.set_display_mode(DisplayMode::Inline);
    });
    node
}

extern "C" fn measure_atomic_height(
    ctx: *const c_void,
    _kw: f32,
    _kh: f32,
    _aw: f32,
    _ah: f32,
) -> i64 {
    let atomic = unsafe { &*(ctx as *const AtomicU32) };
    MeasureOutput::make(100.0, f32::from_bits(atomic.load(Ordering::Relaxed)))
}

#[test]
fn nested_inline_spans_propagate_dirty_to_root() {
    let mut mason = Mason::new();
    let root = flex_col(&mut mason, Some(300.0), None);
    let para_h = Arc::new(AtomicU32::new(20f32.to_bits()));
    let para = mason.create_text_node();
    mason.with_style_mut(para.id(), |s| s.set_display(Display::Block));
    mason.set_measure(
        para.id(),
        Some(measure_atomic_height),
        Arc::as_ptr(&para_h) as *mut c_void,
    );

    let outer_span = inline_span(&mut mason);
    let inner_leaf = inline_span(&mut mason);
    mason.set_segments(
        inner_leaf.id(),
        vec![InlineSegment::Text {
            width: 40.0,
            ascent: 16.0,
            descent: 4.0,
            flags: 0,
        }],
    );
    mason.append(outer_span.id(), inner_leaf.id());
    mason.append(para.id(), outer_span.id());
    mason.append(root.id(), para.id());

    mason.compute_wh(root.id(), 300.0, 400.0);
    let (epoch1, cold) = delta_map(&mason, root.id(), 0);
    assert_eq!(cold[&root.id()].height, 20.0);

    para_h.store(80f32.to_bits(), Ordering::Relaxed);
    mason.set_segments(
        inner_leaf.id(),
        vec![InlineSegment::Text {
            width: 40.0,
            ascent: 70.0,
            descent: 10.0,
            flags: 0,
        }],
    );
    assert!(mason.dirty(root.id()));
    mason.compute_wh(root.id(), 300.0, 400.0);
    let (_, delta) = delta_map(&mason, root.id(), epoch1);
    assert_eq!(mason.layout_raw(root.id()).size.height, 80.0);
    assert!(delta.contains_key(&root.id()));
}

#[test]
fn inline_box_under_span_relayouts_on_style_mutation() {
    let mut mason = Mason::new();
    let root = flex_col(&mut mason, Some(300.0), None);
    let para_h = Arc::new(AtomicU32::new(20f32.to_bits()));
    let para = mason.create_text_node();
    mason.with_style_mut(para.id(), |s| s.set_display(Display::Block));
    mason.set_measure(
        para.id(),
        Some(measure_atomic_height),
        Arc::as_ptr(&para_h) as *mut c_void,
    );

    let outer_span = inline_span(&mut mason);
    let inner_box = mason.create_node();
    mason.with_style_mut(inner_box.id(), |s| {
        s.set_display(Display::Block);
        s.set_display_mode(DisplayMode::Box);
        s.set_size(Size {
            width: Dimension::length(40.0),
            height: Dimension::length(20.0),
        });
    });

    mason.append(outer_span.id(), inner_box.id());
    mason.append(para.id(), outer_span.id());
    mason.append(root.id(), para.id());

    mason.compute_wh(root.id(), 300.0, 400.0);
    let (epoch1, _) = delta_map(&mason, root.id(), 0);
    assert_eq!(mason.layout_raw(inner_box.id()).size.height, 20.0);

    mason.with_style_mut(inner_box.id(), |s| {
        s.set_size(Size {
            width: Dimension::length(40.0),
            height: Dimension::length(90.0),
        });
    });

    mason.compute_wh(root.id(), 300.0, 400.0);
    let (_, delta) = delta_map(&mason, root.id(), epoch1);
    assert_eq!(mason.layout_raw(inner_box.id()).size.height, 90.0);
    assert!(delta.contains_key(&inner_box.id()));
}

#[test]
fn unchanged_inline_sibling_is_not_falsely_exported_in_delta() {
    let mut mason = Mason::new();
    let root = block(&mut mason, Some(400.0), None);
    let para = block(&mut mason, Some(400.0), None);

    let make_span = |m: &mut Mason, w: f32| {
        let s = inline_span(m);
        m.set_segments(
            s.id(),
            vec![InlineSegment::Text {
                width: w,
                ascent: 12.0,
                descent: 4.0,
                flags: 0,
            }],
        );
        s
    };

    let span1 = make_span(&mut mason, 50.0);
    let span2 = make_span(&mut mason, 50.0);
    let span3 = make_span(&mut mason, 50.0);
    mason.append_node(para.id(), &[span1.id(), span2.id(), span3.id()]);
    mason.append(root.id(), para.id());

    mason.compute_wh(root.id(), 400.0, 400.0);
    let (epoch1, cold) = delta_map(&mason, root.id(), 0);
    assert_eq!((cold[&span2.id()].x, cold[&span2.id()].y), (50.0, 0.0));

    mason.set_segments(
        span3.id(),
        vec![InlineSegment::Text {
            width: 80.0,
            ascent: 12.0,
            descent: 4.0,
            flags: 0,
        }],
    );
    mason.compute_wh(root.id(), 400.0, 400.0);
    let (_, delta) = delta_map(&mason, root.id(), epoch1);

    let span2_after = mason.layout_raw(span2.id());
    assert_eq!((span2_after.location.x, span2_after.location.y), (50.0, 0.0));
    assert!(!delta.contains_key(&span2.id()));
}

#[test]
fn compute_size_probe_does_not_corrupt_cached_inline_box_or_emit_delta() {
    let edges = |v: f32| Rect {
        left: LengthPercentage::length(v),
        right: LengthPercentage::length(v),
        top: LengthPercentage::length(v),
        bottom: LengthPercentage::length(v),
    };
    let mut mason = Mason::new();
    let root = mason.create_node();
    mason.with_style_mut(root.id(), |s| {
        s.set_display(Display::Flex);
        s.set_flex_direction(FlexDirection::Row);
        s.set_flex_wrap(FlexWrap::Wrap);
        s.set_size(Size {
            width: Dimension::length(708.0),
            height: Dimension::auto(),
        });
    });
    let col = mason.create_node();
    mason.with_style_mut(col.id(), |s| {
        s.set_flex_shrink(0.0);
        s.set_size(Size {
            width: Dimension::percent(0.5),
            height: Dimension::auto(),
        });
    });
    let card = mason.create_node();
    mason.with_style_mut(card.id(), |s| {
        s.set_display(Display::Flex);
        s.set_flex_direction(FlexDirection::Column);
        s.set_border(edges(1.0));
    });
    let card_body = mason.create_node();
    mason.with_style_mut(card_body.id(), |s| {
        s.set_display(Display::Flex);
        s.set_flex_direction(FlexDirection::Column);
        s.set_align_items(Some(AlignItems::STRETCH));
        s.set_flex_grow(1.0);
        s.set_padding(edges(11.0));
    });
    let accordion = mason.create_node();

    let item0 = block(&mut mason, None, None);
    mason.with_style_mut(item0.id(), |s| s.set_border(edges(1.0)));
    let header0 = block(&mut mason, None, Some(24.0));
    mason.append(item0.id(), header0.id());

    let item1 = block(&mut mason, None, None);
    mason.with_style_mut(item1.id(), |s| s.set_border(edges(1.0)));
    let header1 = block(&mut mason, None, Some(24.0));
    mason.append(item1.id(), header1.id());

    let item2 = block(&mut mason, None, None);
    mason.with_style_mut(item2.id(), |s| s.set_border(edges(1.0)));
    let para2 = block(&mut mason, None, None);
    let span1 = inline_span(&mut mason);
    mason.set_segments(
        span1.id(),
        vec![InlineSegment::Text {
            width: 40.0,
            ascent: 12.0,
            descent: 4.0,
            flags: 0,
        }],
    );
    let inline_box = mason.create_node();
    mason.with_style_mut(inline_box.id(), |s| {
        s.set_display(Display::Block);
        s.set_display_mode(DisplayMode::Box);
        s.set_size(Size {
            width: Dimension::percent(0.5),
            height: Dimension::length(20.0),
        });
    });
    mason.append_node(para2.id(), &[span1.id(), inline_box.id()]);
    mason.append(item2.id(), para2.id());

    let body0 = block(&mut mason, Some(150.0), Some(30.0));
    let body1 = block(&mut mason, Some(190.0), Some(30.0));
    mason.append(item0.id(), body0.id());

    mason.append_node(accordion.id(), &[item0.id(), item1.id(), item2.id()]);
    mason.append(card_body.id(), accordion.id());
    mason.append(card.id(), card_body.id());
    mason.append(col.id(), card.id());
    mason.append(root.id(), col.id());

    mason.compute_wh(root.id(), 708.0, 1200.0);
    let (epoch1, cold) = delta_map(&mason, root.id(), 0);
    let box_before = cold[&inline_box.id()];
    assert!(box_before.width > 100.0);

    let _removed = mason.remove_node(item0.id(), body0.id());
    mason.add_child_at_index(item1.id(), body1.id(), 1);
    mason.compute_wh(root.id(), 708.0, 1200.0);
    let (_, delta) = delta_map(&mason, root.id(), epoch1);

    assert_eq!(mason.layout_raw(inline_box.id()).size.width, box_before.width);
    assert!(!delta.contains_key(&inline_box.id()));
}

#[test]
fn vertical_writing_mode_clean_sibling_is_not_falsely_exported() {
    let mut mason = Mason::new();
    let root = block(&mut mason, Some(200.0), Some(200.0));
    let vert = block(&mut mason, Some(200.0), Some(200.0));
    mason.with_style_mut(vert.id(), |s| {
        s.set_writing_mode(WritingMode::VerticalRl);
    });
    let first = block(&mut mason, Some(30.0), Some(100.0));
    let second = block(&mut mason, Some(40.0), Some(100.0));
    let third = block(&mut mason, Some(20.0), Some(100.0));
    mason.append_node(vert.id(), &[first.id(), second.id(), third.id()]);
    mason.append(root.id(), vert.id());

    mason.compute_wh(root.id(), 200.0, 200.0);
    let (epoch1, cold) = delta_map(&mason, root.id(), 0);
    let second_before = cold[&second.id()];

    mason.with_style_mut(third.id(), |s| {
        s.set_size(Size {
            width: Dimension::length(50.0),
            height: Dimension::length(100.0),
        });
    });
    mason.compute_wh(root.id(), 200.0, 200.0);
    let (_, delta) = delta_map(&mason, root.id(), epoch1);

    assert_eq!(mason.layout_raw(second.id()).location.x, second_before.x);
    assert!(!delta.contains_key(&second.id()));
}
