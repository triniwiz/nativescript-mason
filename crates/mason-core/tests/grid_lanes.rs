use mason_core::*;
use std::ffi::{c_float, c_longlong, c_void};

// The item's height is its measure data pointer.
extern "C" fn measure_height(
    data: *const c_void,
    _known_w: c_float,
    _known_h: c_float,
    _avail_w: c_float,
    _avail_h: c_float,
) -> c_longlong {
    MeasureOutput::make(10.0, data as usize as f32)
}

/// A 300px grid-lanes container with three 100px columns and items of the given heights.
fn lanes(heights: &[usize], style: impl FnOnce(&mut Style)) -> Vec<(f32, f32)> {
    let mut mason = Mason::new();
    let root_node = mason.create_node();
    let root = root_node.id();
    mason.with_style_mut(root, |s| {
        s.set_display(Display::GridLanes);
        s.set_size(Size { width: Dimension::length(300.0), height: Dimension::auto() });
        s.set_grid_template_columns_css("100px 100px 100px");
        style(s);
    });
    let nodes: Vec<_> = heights.iter().map(|_| mason.create_node()).collect();
    let items: Vec<_> = nodes.iter().map(|n| n.id()).collect();
    for (&id, &h) in items.iter().zip(heights) {
        mason.set_measure(id, Some(measure_height), h as *mut c_void);
    }
    mason.append_node(root, &items);
    mason.compute_wh(root, 300.0, f32::NAN);
    items
        .iter()
        .map(|&id| {
            let l = mason.layout_raw(id);
            (l.location.x, l.location.y)
        })
        .collect()
}

#[test]
fn items_go_to_the_shortest_column() {
    let at = lanes(&[50, 30, 40, 20, 10], |s| s.set_fit_tolerance(Some(FitTolerance::ZERO)));
    assert_eq!(at, vec![(0.0, 0.0), (100.0, 0.0), (200.0, 0.0), (100.0, 30.0), (200.0, 40.0)]);
}

#[test]
fn row_direction_stacks_along_the_inline_axis() {
    let mut mason = Mason::new();
    let root_node = mason.create_node();
    let root = root_node.id();
    mason.with_style_mut(root, |s| {
        s.set_display(Display::GridLanes);
        s.set_grid_lanes_direction(GridLanesDirection::Row);
        s.set_grid_template_rows_css("40px 40px");
        s.set_fit_tolerance(Some(FitTolerance::ZERO));
    });
    let nodes: Vec<_> = (0..3).map(|_| mason.create_node()).collect();
    let items: Vec<_> = nodes.iter().map(|n| n.id()).collect();
    for (id, w) in items.iter().zip([30.0, 20.0, 10.0]) {
        mason.with_style_mut(*id, |s| {
            s.set_size(Size { width: Dimension::length(w), height: Dimension::auto() })
        });
    }
    mason.append_node(root, &items);
    mason.compute_wh(root, 300.0, f32::NAN);
    let at: Vec<_> = items
        .iter()
        .map(|&id| {
            let l = mason.layout_raw(id);
            (l.location.x, l.location.y)
        })
        .collect();
    // Third item joins the shorter (second) row after its 20px item.
    assert_eq!(at, vec![(0.0, 0.0), (0.0, 40.0), (20.0, 40.0)]);
}

#[test]
fn normal_fit_tolerance_is_one_em() {
    // Columns end at 45, 50 and 40 before the last item, cursor on the second: a 16px
    // tolerance ties all three and takes the second, an exact one takes the third.
    let heights = [35, 50, 40, 10, 10];
    let explicit = |px: f32| lanes(&heights, |s| s.set_fit_tolerance(Some(FitTolerance::length(px))));
    let normal = |font: Option<f32>| {
        lanes(&heights, |s| {
            if let Some(px) = font {
                s.set_font_size(px, false);
            }
        })
    };
    assert_eq!(explicit(0.0)[4], (200.0, 40.0));
    assert_eq!(explicit(16.0)[4], (100.0, 50.0));
    assert_eq!(normal(None), explicit(16.0));
    assert_eq!(normal(Some(5.0)), explicit(5.0));
}

/// A 300px container with 6px gaps and children of the given sizes; `item` styles child i
/// further. Returns each child's (x, y, w, h) and the container's (w, h).
fn chrome_case(
    container: impl FnOnce(&mut Style),
    items: &[Size<Dimension>],
    item: impl Fn(usize, &mut Style),
) -> (Vec<[f32; 4]>, [f32; 2]) {
    let mut mason = Mason::new();
    let root_node = mason.create_node();
    let root = root_node.id();
    mason.with_style_mut(root, |s| {
        s.set_display(Display::GridLanes);
        s.set_size(Size { width: Dimension::length(300.0), height: Dimension::auto() });
        s.set_gap(Size { width: LengthPercentage::length(6.0), height: LengthPercentage::length(6.0) });
        container(s);
    });
    let nodes: Vec<_> = items.iter().map(|_| mason.create_node()).collect();
    let ids: Vec<_> = nodes.iter().map(|n| n.id()).collect();
    for (i, (&id, size)) in ids.iter().zip(items).enumerate() {
        mason.with_style_mut(id, |s| {
            s.set_size(*size);
            item(i, s);
        });
    }
    mason.append_node(root, &ids);
    mason.compute_wh(root, 300.0, f32::NAN);
    let rect = |id| {
        let l = mason.layout_raw(id);
        [l.location.x, l.location.y, l.size.width, l.size.height]
    };
    let root_rect = rect(root);
    (ids.iter().map(|&id| rect(id)).collect(), [root_rect[2], root_rect[3]])
}

fn tall(h: f32) -> Size<Dimension> {
    Size { width: Dimension::auto(), height: Dimension::length(h) }
}

fn wide(w: f32) -> Size<Dimension> {
    Size { width: Dimension::length(w), height: Dimension::auto() }
}

const HEIGHTS: [f32; 10] = [60.0, 100.0, 40.0, 80.0, 50.0, 120.0, 70.0, 30.0, 90.0, 45.0];

fn assert_rects(actual: &[[f32; 4]], expected: &[[f32; 4]]) {
    assert_eq!(actual.len(), expected.len());
    for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
        assert!(a.iter().zip(e).all(|(a, e)| (a - e).abs() < 0.6), "item {i}: {a:?} != {e:?}");
    }
}

// Expected rects are Chrome 159's (--enable-experimental-web-platform-features) for the same CSS.
#[test]
fn matches_chrome_columns_exact_tolerance() {
    let (rects, size) = chrome_case(
        |s| {
            s.set_grid_template_columns_css("repeat(3, 1fr)");
            s.set_fit_tolerance(Some(FitTolerance::ZERO));
        },
        &HEIGHTS.map(tall),
        |_, _| {},
    );
    assert_rects(&rects, &[
        [0.0, 0.0, 96.0, 60.0], [102.0, 0.0, 96.0, 100.0], [204.0, 0.0, 96.0, 40.0], [204.0, 46.0, 96.0, 80.0],
        [0.0, 66.0, 96.0, 50.0], [102.0, 106.0, 96.0, 120.0], [0.0, 122.0, 96.0, 70.0], [204.0, 132.0, 96.0, 30.0],
        [204.0, 168.0, 96.0, 90.0], [0.0, 198.0, 96.0, 45.0],
    ]);
    assert_eq!(size, [300.0, 258.0]);
}

#[test]
fn matches_chrome_columns_normal_tolerance() {
    let (rects, size) = chrome_case(|s| s.set_grid_template_columns_css("repeat(3, 1fr)"), &HEIGHTS.map(tall), |_, _| {});
    assert_rects(&rects, &[
        [0.0, 0.0, 96.0, 60.0], [102.0, 0.0, 96.0, 100.0], [204.0, 0.0, 96.0, 40.0], [204.0, 46.0, 96.0, 80.0],
        [0.0, 66.0, 96.0, 50.0], [102.0, 106.0, 96.0, 120.0], [204.0, 132.0, 96.0, 70.0], [0.0, 122.0, 96.0, 30.0],
        [0.0, 158.0, 96.0, 90.0], [204.0, 208.0, 96.0, 45.0],
    ]);
    assert_eq!(size, [300.0, 253.0]);
}

#[test]
fn matches_chrome_spanning_item() {
    let mut items = vec![tall(50.0)];
    items.extend(HEIGHTS[1..8].iter().map(|&h| tall(h)));
    let (rects, size) = chrome_case(
        |s| {
            s.set_grid_template_columns_css("repeat(4, 1fr)");
            s.set_fit_tolerance(Some(FitTolerance::ZERO));
        },
        &items,
        |i, s| {
            if i == 0 {
                s.set_grid_column_css("span 2");
            }
        },
    );
    assert_rects(&rects, &[
        [0.0, 0.0, 147.0, 50.0], [153.0, 0.0, 70.5, 100.0], [229.5, 0.0, 70.5, 40.0], [229.5, 46.0, 70.5, 80.0],
        [0.0, 56.0, 70.5, 50.0], [76.5, 56.0, 70.5, 120.0], [153.0, 106.0, 70.5, 70.0], [0.0, 112.0, 70.5, 30.0],
    ]);
    assert_eq!(size, [300.0, 176.0]);
}

#[test]
fn matches_chrome_row_lanes() {
    let (rects, size) = chrome_case(
        |s| {
            s.set_grid_lanes_direction(GridLanesDirection::Row);
            s.set_grid_template_rows_css("30px 30px 30px");
            s.set_fit_tolerance(Some(FitTolerance::ZERO));
        },
        &[80.0, 50.0, 120.0, 40.0, 90.0, 60.0, 70.0].map(wide),
        |_, _| {},
    );
    assert_rects(&rects, &[
        [0.0, 0.0, 80.0, 30.0], [0.0, 36.0, 50.0, 30.0], [0.0, 72.0, 120.0, 30.0], [56.0, 36.0, 40.0, 30.0],
        [86.0, 0.0, 90.0, 30.0], [102.0, 36.0, 60.0, 30.0], [126.0, 72.0, 70.0, 30.0],
    ]);
    assert_eq!(size, [300.0, 102.0]);
}
