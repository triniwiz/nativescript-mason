use mason_core::style::DisplayMode;
use mason_core::*;
use std::ffi::{c_float, c_longlong, c_void};
use taffy::geometry::Rect;
use taffy::style::Display;
use taffy::style::LengthPercentage;

extern "C" fn measure_40x20(
    _data: *const c_void,
    _known_w: c_float,
    _known_h: c_float,
    _avail_w: c_float,
    _avail_h: c_float,
) -> c_longlong {
    MeasureOutput::make(40.0, 20.0)
}

extern "C" fn measure_60x30(
    _data: *const c_void,
    _known_w: c_float,
    _known_h: c_float,
    _avail_w: c_float,
    _avail_h: c_float,
) -> c_longlong {
    MeasureOutput::make(60.0, 30.0)
}

extern "C" fn measure_80x25(
    _data: *const c_void,
    _known_w: c_float,
    _known_h: c_float,
    _avail_w: c_float,
    _avail_h: c_float,
) -> c_longlong {
    MeasureOutput::make(80.0, 25.0)
}

// Helper approx
fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

#[test]
fn mixed_block_child_uses_parent_content_width() {
    let mut mason = Mason::new();

    let parent = mason.create_node();
    let pid = parent.id();
    mason.with_style_mut(pid, |s| {
        s.set_display(Display::Block);
        s.set_size(taffy::geometry::Size {
            width: taffy::style::Dimension::length(300.0),
            height: taffy::style::Dimension::auto(),
        });
        s.set_padding(Rect {
            left: LengthPercentage::length(16.0),
            right: LengthPercentage::length(16.0),
            top: LengthPercentage::length(0.0),
            bottom: LengthPercentage::length(0.0),
        });
        s.set_border(Rect {
            left: LengthPercentage::length(1.0),
            right: LengthPercentage::length(1.0),
            top: LengthPercentage::length(1.0),
            bottom: LengthPercentage::length(1.0),
        });
    });

    let label = mason.create_text_node();
    let label_id = label.id();
    mason.set_measure(label_id, Some(measure_40x20), std::ptr::null_mut());
    mason.with_style_mut(label_id, |s| {
        s.set_display(Display::Block);
        s.set_display_mode(DisplayMode::Inline);
    });

    let row = mason.create_node();
    let row_id = row.id();
    mason.with_style_mut(row_id, |s| {
        s.set_display(Display::Flex);
        s.set_display_mode(DisplayMode::None);
    });

    mason.append_node(pid, &[label_id, row_id]);
    mason.compute_wh(pid, 300.0, f32::NAN);

    let row_layout = mason.layout_raw(row_id);
    assert!(
        approx(row_layout.size.width, 266.0),
        "block child should fill the 266px content box, got {}",
        row_layout.size.width
    );
}

// Test: inline parent with an inline-block and an inline-grid child
#[test]
fn inline_mixed_inline_block_and_inline_grid() {
    let mut mason = Mason::new();

    let root = mason.create_node();
    let rid = root.id();
    mason.with_style_mut(rid, |s| {
        s.set_display(taffy::style::Display::Block);
        s.set_size(taffy::geometry::Size {
            width: taffy::style::Dimension::length(300.0),
            height: taffy::style::Dimension::auto(),
        });
    });

    // inline parent (text container)
    let parent = mason.create_text_node();
    let pid = parent.id();
    mason.with_style_mut(pid, |s| {
        s.set_display(taffy::style::Display::Block);
        s.set_display_mode(DisplayMode::Inline);
    });

    // inline-block child (measured)
    let ib = mason.create_node();
    let ibid = ib.id();
    mason.set_measure(ibid, Some(measure_40x20), std::ptr::null_mut());
    mason.with_style_mut(ibid, |s| {
        s.set_display(Display::Block);
        s.set_display_mode(DisplayMode::Box);
    });

    // inline-grid child (measured via direct measure on the grid box)
    let ig = mason.create_node();
    let igid = ig.id();
    mason.set_measure(igid, Some(measure_60x30), std::ptr::null_mut());
    mason.with_style_mut(igid, |s| {
        s.set_display(Display::Grid);
        s.set_display_mode(DisplayMode::Box);
    });

    // Place both as inline children in the parent's segments
    mason.set_segments(
        pid,
        vec![
            InlineSegment::InlineChild {
                id: Some(ibid),
                baseline: 0.0,
            },
            InlineSegment::InlineChild {
                id: Some(igid),
                baseline: 0.0,
            },
        ],
    );

    mason.append_node(pid, &[ibid, igid]);
    mason.append_node(rid, &[pid]);

    mason.compute_wh(pid, 300.0, f32::NAN);

    let pl = mason.layout_raw(pid);
    // Parent height should be at least the height of the taller inline child (30)
    assert!(
        pl.size.height + 1e-3 >= 30.0,
        "parent should accommodate taller inline child"
    );
}

// Test: inline parent mixing inline-flex (measured) and an inline-block child
#[test]
fn inline_mixed_inline_flex_and_inline_block() {
    let mut mason = Mason::new();

    let root = mason.create_node();
    let rid = root.id();
    mason.with_style_mut(rid, |s| {
        s.set_display(taffy::style::Display::Block);
        s.set_size(taffy::geometry::Size {
            width: taffy::style::Dimension::length(400.0),
            height: taffy::style::Dimension::auto(),
        });
    });

    let parent = mason.create_text_node();
    let pid = parent.id();
    mason.with_style_mut(pid, |s| {
        s.set_display(taffy::style::Display::Block);
        s.set_display_mode(DisplayMode::Inline);
    });

    // inline-flex child: give it an intrinsic measure
    let iflex = mason.create_node();
    let ifid = iflex.id();
    mason.set_measure(ifid, Some(measure_80x25), std::ptr::null_mut());
    mason.with_style_mut(ifid, |s| {
        s.set_display(Display::Flex);
        s.set_display_mode(DisplayMode::Box);
    });

    // inline-block child
    let ib = mason.create_node();
    let ibid = ib.id();
    mason.set_measure(ibid, Some(measure_60x30), std::ptr::null_mut());
    mason.with_style_mut(ibid, |s| {
        s.set_display(Display::Block);
        s.set_display_mode(DisplayMode::Box);
    });

    mason.set_segments(
        pid,
        vec![
            InlineSegment::InlineChild {
                id: Some(ifid),
                baseline: 0.0,
            },
            InlineSegment::InlineChild {
                id: Some(ibid),
                baseline: 0.0,
            },
        ],
    );

    mason.append_node(pid, &[ifid, ibid]);
    mason.append_node(rid, &[pid]);

    mason.compute_wh(pid, 400.0, f32::NAN);

    let pl = mason.layout_raw(pid);
    // Parent height should be at least 30 (taller child)
    assert!(
        pl.size.height + 1e-3 >= 30.0,
        "parent should accommodate taller inline child"
    );
}

// Test: inline replaced element and text run
#[test]
fn inline_replaced_and_text_runs() {
    let mut mason = Mason::new();

    let root = mason.create_node();
    let rid = root.id();
    mason.with_style_mut(rid, |s| {
        s.set_display(taffy::style::Display::Block);
        s.set_size(taffy::geometry::Size {
            width: taffy::style::Dimension::length(200.0),
            height: taffy::style::Dimension::auto(),
        });
    });

    let parent = mason.create_text_node();
    let pid = parent.id();
    mason.with_style_mut(pid, |s| {
        s.set_display(taffy::style::Display::Block);
        s.set_display_mode(DisplayMode::Inline);
    });

    // replaced element measured 40x20
    let repl = mason.create_node();
    let ridn = repl.id();
    mason.set_measure(ridn, Some(measure_40x20), std::ptr::null_mut());
    mason.with_style_mut(ridn, |s| {
        s.set_display(Display::Block);
        s.set_display_mode(DisplayMode::Box);
    });

    // text run tiny ascent/descent
    mason.set_segments(
        pid,
        vec![
            InlineSegment::InlineChild {
                id: Some(ridn),
                baseline: 0.0,
            },
            InlineSegment::Text {
                flags: 0,
                width: 10.0,
                ascent: 8.0,
                descent: 2.0,
            },
        ],
    );

    mason.append_node(pid, &[ridn]);
    mason.append_node(rid, &[pid]);

    mason.compute_wh(pid, 200.0, f32::NAN);

    let pl = mason.layout_raw(pid);
    // replaced element is taller (20) than text (10) so parent must be >=20
    assert!(
        pl.size.height + 1e-3 >= 20.0,
        "parent should accommodate replaced inline element"
    );
}

#[test]
fn inline_element_inside_text_lays_out_its_content() {
    let mut mason = Mason::new();

    let p = mason.create_text_node();
    let pid = p.id();
    mason.set_measure(pid, Some(measure_80x25), std::ptr::null_mut());
    mason.with_style_mut(pid, |s| {
        s.set_display(Display::Block);
        s.set_display_mode(DisplayMode::None);
    });

    let div = mason.create_node();
    let div_id = div.id();
    mason.with_style_mut(div_id, |s| {
        s.set_display(Display::Block);
        s.set_display_mode(DisplayMode::Inline);
    });

    let link = mason.create_text_node();
    let link_id = link.id();
    mason.set_measure(link_id, Some(measure_40x20), std::ptr::null_mut());
    mason.with_style_mut(link_id, |s| {
        s.set_display(Display::Block);
        s.set_display_mode(DisplayMode::Inline);
    });

    mason.append_node(div_id, &[link_id]);
    mason.append_node(pid, &[div_id]);
    mason.set_segments(
        pid,
        vec![
            InlineSegment::Text {
                flags: 0,
                width: 30.0,
                ascent: 16.0,
                descent: 4.0,
            },
            InlineSegment::InlineChild {
                id: Some(div_id),
                baseline: 0.0,
            },
        ],
    );

    mason.compute_wh(pid, 300.0, f32::NAN);

    let div_layout = mason.layout_raw(div_id);
    assert!(
        approx(div_layout.size.width, 40.0) && approx(div_layout.size.height, 20.0),
        "inline div should be sized by its link, got {}x{}",
        div_layout.size.width,
        div_layout.size.height
    );
    let link_layout = mason.layout_raw(link_id);
    assert!(
        approx(link_layout.size.width, 40.0) && approx(link_layout.size.height, 20.0),
        "link inside the inline div should be laid out, got {}x{}",
        link_layout.size.width,
        link_layout.size.height
    );
}

#[test]
fn block_beside_inline_content_reports_its_border_and_padding() {
    let mut mason = Mason::new();
    let parent = mason.create_node();
    let block = mason.create_node();
    let grandchild = mason.create_node();
    let inline = mason.create_node();
    let edges = |v: f32| Rect {
        left: LengthPercentage::length(v),
        right: LengthPercentage::length(v),
        top: LengthPercentage::length(v),
        bottom: LengthPercentage::length(v),
    };
    for id in [parent.id(), block.id(), grandchild.id()] {
        mason.with_style_mut(id, |s| s.set_display(Display::Block));
    }
    mason.with_style_mut(block.id(), |s| {
        s.set_border(edges(1.0));
        s.set_padding(edges(8.0));
    });
    mason.with_style_mut(grandchild.id(), |s| {
        s.set_size(taffy::geometry::Size {
            width: taffy::style::Dimension::length(20.0),
            height: taffy::style::Dimension::length(20.0),
        });
    });
    mason.with_style_mut(inline.id(), |s| s.set_display_mode(DisplayMode::Inline));
    mason.set_measure(inline.id(), Some(measure_40x20), std::ptr::null_mut());
    mason.append(block.id(), grandchild.id());
    mason.append(parent.id(), block.id());
    mason.append(parent.id(), inline.id());
    mason.compute_wh(parent.id(), 300.0, -2.0);

    let layout = mason.layout_raw(block.id());
    assert_eq!((layout.border.top, layout.border.left), (1.0, 1.0));
    assert_eq!((layout.padding.top, layout.padding.left), (8.0, 8.0));
    assert_eq!(layout.size.height, 38.0);
}
