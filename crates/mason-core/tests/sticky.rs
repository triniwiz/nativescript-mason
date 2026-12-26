//! Expected positions are Chrome's for the same boxes.

use mason_core::css::box_values::BoxBasis;
use mason_core::css::declarations::apply_block;
use mason_core::css::filter::LengthBasis;
use mason_core::{Mason, NodeRef, StickyScroll};

const BASIS: BoxBasis = BoxBasis {
    lengths: LengthBasis {
        em: 16.0,
        rem: 16.0,
        viewport: (400.0, 800.0),
    },
    scale: 1.0,
};

fn add(mason: &mut Mason, parent: Option<&NodeRef>, css: &str) -> NodeRef {
    let node = mason.create_node();
    mason.with_style_mut(node.id(), |s| {
        apply_block(css, &BASIS, 0, s.data_mut());
    });
    if let Some(parent) = parent {
        mason.append(parent.id(), node.id());
    }
    node
}

struct Case<'a> {
    scroller: &'a str,
    parent: Option<&'a str>,
    sticky: &'a str,
    before: u32,
    after: u32,
}

impl Case<'_> {
    /// Where the sticky box is seen in the scroller at each offset.
    fn seen(&self, offsets: &[f32]) -> Vec<f32> {
        let mut mason = Mason::new();
        let m = &mut mason;
        let css = format!(
            "display:block;box-sizing:content-box;overflow:auto;width:200px;height:200px;{}",
            self.scroller
        );
        let scroller = add(m, None, &css);
        let mut nodes = vec![add(
            m,
            Some(&scroller),
            &format!("height:{}px", self.before),
        )];
        let parent = self.parent.map(|css| add(m, Some(&scroller), css));
        let host = parent.as_ref().unwrap_or(&scroller);
        if self.parent.is_some() {
            nodes.push(add(m, Some(host), "height:40px"));
        }
        let css = format!("position:sticky;height:30px;{}", self.sticky);
        let sticky = add(m, Some(host), &css);
        if self.parent.is_some() {
            nodes.push(add(m, Some(host), "height:150px"));
        }
        nodes.push(add(m, Some(&scroller), &format!("height:{}px", self.after)));
        mason.compute(scroller.id());
        let mut origin = mason.layout_raw(sticky.id()).location.y;
        if let Some(parent) = &parent {
            origin += mason.layout_raw(parent.id()).location.y;
        }
        let at = |y: f32| {
            let scroll = StickyScroll {
                origin: (0.0, origin),
                offset: (0.0, y),
                port: None,
            };
            origin + mason.sticky_shift(sticky.id(), scroller.id(), scroll).1 - y
        };
        offsets.iter().map(|y| at(*y)).collect()
    }
}

fn check(scroller: &str, parent: Option<&str>, sticky: &str, expected: [f32; 4]) {
    let (before, after) = if sticky.contains("bottom:0") {
        (500, 300)
    } else {
        (100, 600)
    };
    let case = Case {
        scroller,
        parent,
        sticky,
        before,
        after,
    };
    assert_eq!(
        case.seen(&[0.0, 50.0, 150.0, 400.0]),
        expected,
        "{scroller} {parent:?} {sticky}"
    );
}

#[test]
fn a_box_is_held_in_the_scrollers_content_box() {
    check("", None, "top:0", [100.0, 50.0, 0.0, 0.0]);
    check(
        "padding:10px;border:5px solid black",
        None,
        "top:0",
        [115.0, 65.0, 15.0, 15.0],
    );
    check("", None, "bottom:0", [170.0, 170.0, 170.0, 100.0]);
    check(
        "padding:10px;border:5px solid black",
        None,
        "bottom:0",
        [185.0, 185.0, 185.0, 115.0],
    );
    check("", None, "", [100.0, 50.0, -50.0, -300.0]);
}

#[test]
fn percentages_are_of_the_scrollers_content_box() {
    check("", None, "top:10%", [100.0, 50.0, 20.0, 20.0]);
    check("padding:10px", None, "top:10%", [110.0, 60.0, 30.0, 30.0]);
    check("", Some(""), "top:10%", [140.0, 90.0, 20.0, -110.0]);
}

#[test]
fn a_box_stays_in_its_parents_content_box() {
    check("", Some(""), "top:0", [140.0, 90.0, 0.0, -110.0]);
    check(
        "",
        Some("padding:20px;border:3px solid black"),
        "top:0",
        [163.0, 113.0, 13.0, -87.0],
    );
    check(
        "",
        Some("display:flow-root"),
        "top:0;margin:7px 0 9px",
        [147.0, 97.0, 0.0, -103.0],
    );
    check(
        "",
        Some("padding:20px"),
        "bottom:0",
        [520.0, 470.0, 370.0, 160.0],
    );
    check(
        "",
        Some("display:flow-root"),
        "bottom:0;margin:7px 0 9px",
        [507.0, 457.0, 357.0, 147.0],
    );
}

#[test]
fn the_start_edge_wins_over_the_end() {
    let seen = |sticky| {
        let case = Case {
            scroller: "",
            parent: None,
            sticky,
            before: 300,
            after: 600,
        };
        case.seen(&[0.0, 150.0, 400.0])
    };
    assert_eq!(seen("top:20px;bottom:20px"), [150.0, 150.0, 20.0]);
    assert_eq!(seen("top:100px;bottom:100px"), [100.0, 100.0, 100.0]);
}

#[test]
fn a_direct_child_is_held_by_all_the_scrollers_content() {
    let case = Case {
        scroller: "padding:10px",
        parent: None,
        sticky: "top:0;height:260px",
        before: 100,
        after: 600,
    };
    assert_eq!(case.seen(&[0.0, 150.0, 760.0]), [110.0, 10.0, -50.0]);
}
