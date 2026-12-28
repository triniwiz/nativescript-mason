//! Expected offsets are Chrome's for the same boxes.

use mason_core::css::box_values::BoxBasis;
use mason_core::css::declarations::apply_block;
use mason_core::css::filter::LengthBasis;
use mason_core::{Mason, NodeRef, SnapScroll};

const BASIS: BoxBasis = BoxBasis {
    lengths: LengthBasis {
        em: 16.0,
        rem: 16.0,
        viewport: (400.0, 800.0),
    },
    scale: 1.0,
};

struct Page {
    mason: Mason,
    scroller: NodeRef,
    children: Vec<NodeRef>,
    max: (f32, f32),
}

fn css(mason: &mut Mason, node: &NodeRef, css: &str) {
    mason.with_style_mut(node.id(), |s| {
        apply_block(css, &BASIS, 0, s.data_mut());
    });
    mason.mark_dirty(node.id());
}

fn page(scroller: &str, children: &[&str], max: (f32, f32)) -> Page {
    let mut mason = Mason::new();
    let node = mason.create_node();
    css(&mut mason, &node, scroller);
    let children: Vec<_> = children
        .iter()
        .map(|style| {
            let child = mason.create_node();
            css(&mut mason, &child, style);
            mason.append(node.id(), child.id());
            child
        })
        .collect();
    mason.compute(node.id());
    Page {
        mason,
        scroller: node,
        children,
        max,
    }
}

impl Page {
    fn scroll(&mut self, from: (f32, f32), to: (f32, f32), directional: bool) -> (f32, f32) {
        let scroll = SnapScroll {
            from,
            to,
            max: self.max,
            directional,
            port: None,
        };
        self.mason
            .snap_scroll(self.scroller.id(), scroll)
            .unwrap_or(to)
    }

    fn to_y(&mut self, list: &[f32]) -> Vec<f32> {
        list.iter()
            .map(|y| self.scroll((0.0, 0.0), (0.0, *y), false).1)
            .collect()
    }

    fn to_x(&mut self, list: &[f32]) -> Vec<f32> {
        list.iter()
            .map(|x| self.scroll((0.0, 0.0), (*x, 0.0), false).0)
            .collect()
    }

    fn by_x(&mut self, list: &[(f32, f32)]) -> Vec<f32> {
        list.iter()
            .map(|(at, by)| self.scroll((*at, 0.0), (at + by, 0.0), true).0)
            .collect()
    }
}

const PAGER: &str =
    "display:flex;width:300px;height:100px;overflow:auto;scroll-snap-type:x mandatory";
const PAGE: &str = "flex:0 0 300px;height:80px;scroll-snap-align:start";

#[test]
fn a_pager_rests_on_whole_pages() {
    let mut a = page(PAGER, &[PAGE; 4], (900.0, 0.0));
    assert_eq!(
        a.to_x(&[100.0, 160.0, 449.0, 451.0, 899.0, 2000.0]),
        [0.0, 300.0, 300.0, 600.0, 900.0, 900.0]
    );
    assert_eq!(
        a.by_x(&[
            (0.0, 10.0),
            (0.0, 100.0),
            (300.0, -10.0),
            (300.0, 310.0),
            (0.0, 900.0)
        ]),
        [300.0, 300.0, 0.0, 600.0, 900.0]
    );
}

#[test]
fn centered_items() {
    let item = "flex:0 0 200px;height:80px;scroll-snap-align:center";
    let mut b = page(PAGER, &[item; 4], (500.0, 0.0));
    assert_eq!(
        b.to_x(&[0.0, 90.0, 160.0, 250.0, 340.0, 500.0]),
        [0.0, 150.0, 150.0, 150.0, 350.0, 500.0]
    );
}

#[test]
fn a_stop_ends_a_fling() {
    let stop = format!("{PAGE};scroll-snap-stop:always");
    let mut f = page(PAGER, &[PAGE, &stop, PAGE, PAGE], (900.0, 0.0));
    assert_eq!(
        f.by_x(&[
            (0.0, 900.0),
            (0.0, 500.0),
            (900.0, -900.0),
            (300.0, 600.0)
        ]),
        [300.0, 300.0, 300.0, 900.0]
    );
}

#[test]
fn proximity_only_reaches_so_far() {
    let item = "height:150px;scroll-snap-align:start";
    let mut c = page(
        "width:200px;height:200px;overflow:auto;scroll-snap-type:y",
        &[item; 4],
        (0.0, 400.0),
    );
    assert_eq!(
        c.to_y(&[40.0, 60.0, 70.0, 80.0, 90.0, 110.0, 300.0, 360.0]),
        [0.0, 0.0, 70.0, 80.0, 150.0, 150.0, 300.0, 400.0]
    );
}

#[test]
fn padding_margins_and_tall_items() {
    let mut d = page(
        "width:200px;height:200px;overflow:auto;scroll-snap-type:y mandatory;scroll-padding:20px",
        &[
            "height:150px;scroll-snap-align:start;scroll-margin-top:10px",
            "height:150px;scroll-snap-align:start",
            "height:150px;scroll-snap-align:end",
            "height:500px;scroll-snap-align:start",
            "height:150px;scroll-snap-align:start",
        ],
        (0.0, 900.0),
    );
    assert_eq!(
        d.to_y(&[0.0, 60.0, 130.0, 200.0, 250.0, 300.0, 420.0, 500.0, 700.0, 800.0, 900.0]),
        [0.0, 0.0, 130.0, 130.0, 270.0, 270.0, 430.0, 500.0, 700.0, 770.0, 900.0]
    );
}

#[test]
fn both_axes_keep_the_item_in_sight() {
    let mut g = page(
        "width:200px;height:200px;overflow:auto;scroll-snap-type:both mandatory",
        &["width:600px;height:600px;position:relative"],
        (400.0, 400.0),
    );
    for (x, y) in [(0, 0), (300, 300), (300, 0)] {
        let item = g.mason.create_node();
        let style = format!(
            "position:absolute;left:{x}px;top:{y}px;width:150px;height:150px;scroll-snap-align:start"
        );
        css(&mut g.mason, &item, &style);
        g.mason.append(g.children[0].id(), item.id());
        g.children.push(item);
    }
    g.mason.compute(g.scroller.id());
    for (to, rest) in [
        ((0.0, 0.0), (0.0, 0.0)),
        ((200.0, 0.0), (300.0, 0.0)),
        ((0.0, 200.0), (0.0, 0.0)),
        ((200.0, 200.0), (300.0, 300.0)),
        ((160.0, 140.0), (300.0, 300.0)),
        ((140.0, 160.0), (300.0, 300.0)),
    ] {
        assert_eq!(g.scroll((0.0, 0.0), to, false), rest, "{to:?}");
    }
}

#[test]
fn a_layout_keeps_the_snapped_item() {
    let mut a = page(PAGER, &[PAGE; 4], (900.0, 0.0));
    let id = a.scroller.id();
    a.to_x(&[300.0]);
    let first = a.children[0].clone();
    css(&mut a.mason, &first, "flex-basis:350px");
    a.mason.compute(id);
    let max = (950.0, 0.0);
    assert_eq!(a.mason.resnap_scroll(id, (300.0, 0.0), max, None), Some((350.0, 0.0)));
    a.mason.remove_child(id, first.id());
    a.mason.compute(id);
    let max = (600.0, 0.0);
    assert_eq!(a.mason.resnap_scroll(id, (350.0, 0.0), max, None), Some((0.0, 0.0)));
    assert_eq!(
        a.mason.resnap_scroll(id, (310.0, 0.0), max, None),
        Some((300.0, 0.0)),
        "scrolled away, it takes the nearest"
    );
    css(&mut a.mason, &a.scroller.clone(), "scroll-snap-type:none");
    assert_eq!(a.mason.resnap_scroll(id, (50.0, 0.0), max, None), None);
}

#[test]
fn a_nested_scroller_keeps_its_items() {
    let mut a = page(PAGER, &["flex:0 0 300px;overflow:hidden", PAGE], (300.0, 0.0));
    let item = a.mason.create_node();
    css(&mut a.mason, &item, "width:100px;margin-left:120px;scroll-snap-align:start");
    a.mason.append(a.children[0].id(), item.id());
    a.mason.compute(a.scroller.id());
    assert_eq!(a.to_x(&[120.0]), [300.0]);
}

#[test]
fn tiny_directional_scroll_preserves_snapped_item() {
    let mut a = page(PAGER, &[PAGE; 4], (900.0, 0.0));
    let id = a.scroller.id();
    a.to_x(&[300.0]);
    a.scroll((300.0, 0.0), (300.005, 0.0), true);
    let first = a.children[0].clone();
    css(&mut a.mason, &first, "flex-basis:350px");
    a.mason.compute(id);
    assert_eq!(a.mason.resnap_scroll(id, (300.0, 0.0), (950.0, 0.0), None), Some((350.0, 0.0)));
}

#[test]
fn scrollport_size_clamps_non_negative() {
    let mut a = page(
        "display:flex;width:20px;height:20px;border:30px solid black;box-sizing:border-box;overflow:auto;scroll-snap-type:x proximity;scroll-padding:50%",
        &[PAGE; 2],
        (300.0, 0.0),
    );
    let id = a.scroller.id();
    assert_eq!(a.mason.scroll_padding(id, None), [0.0; 4]);
    assert_eq!(a.mason.scroll_padding(id, Some((-10.0, -20.0))), [0.0; 4]);
    let rest = a.mason.snap_scroll(
        id,
        SnapScroll {
            from: (0.0, 0.0),
            to: (50.0, 0.0),
            max: (300.0, 0.0),
            directional: false,
            port: None,
        },
    );
    assert_eq!(rest, Some((50.0, 0.0)));
}
