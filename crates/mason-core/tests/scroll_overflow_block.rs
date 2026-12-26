use mason_core::css::box_values::BoxBasis;
use mason_core::css::declarations::apply_block;
use mason_core::css::filter::LengthBasis;
use mason_core::*;

fn boxed(mason: &mut Mason, css: &str) -> NodeRef {
    let node = mason.create_node();
    let basis = BoxBasis {
        lengths: LengthBasis {
            em: 16.0,
            rem: 16.0,
            viewport: (0.0, 0.0),
        },
        scale: 1.0,
    };
    mason.with_style_mut(node.id(), |style| {
        apply_block(css, &basis, 0, style.data_mut());
    });
    node
}

/// Lays a scroller with the given style and children out in a 300 by 300 box.
fn scroller(css: &str, children: &[&str]) -> (Mason, NodeRef, Vec<NodeRef>) {
    let mut mason = Mason::new();
    let root = boxed(&mut mason, "width: 300px; height: 300px");
    let scroller = boxed(&mut mason, css);
    let children: Vec<_> = children.iter().map(|css| boxed(&mut mason, css)).collect();
    for child in &children {
        mason.append_node(scroller.id(), &[child.id()]);
    }
    mason.append_node(root.id(), &[scroller.id()]);
    mason.compute_wh(root.id(), 300.0, 300.0);
    (mason, scroller, children)
}

#[test]
fn blocks_fill_a_scroller() {
    for overflow in ["auto", "scroll", "auto hidden", "hidden auto", "hidden"] {
        for display in ["block", "flow-root", "flex; flex-direction: column", "grid"] {
            let css = format!("height: 200px; overflow: {overflow}; display: {display}");
            let (mason, scroller, children) = scroller(
                &css,
                &["height: 40px; flex-shrink: 0", "height: 600px; flex-shrink: 0"],
            );
            let layout = mason.layout_raw(scroller.id());
            assert_eq!(layout.size.width, 300.0, "{css}");
            assert_eq!(layout.size.height, 200.0, "{css}");
            assert_eq!(layout.scrollable_overflow_rect.right(), 300.0, "{css}");
            assert_eq!(layout.scrollable_overflow_rect.bottom(), 640.0, "{css}");
            assert_eq!(mason.layout_raw(children[0].id()).size.width, 300.0, "{css}");
        }
    }
}

#[test]
fn a_wide_block_scrolls_beside_one_that_fills() {
    let (mason, scroller, children) = scroller(
        "overflow: auto",
        &["width: 800px; height: 40px", "height: 40px"],
    );
    let layout = mason.layout_raw(scroller.id());
    assert_eq!(layout.size.width, 300.0);
    assert_eq!(layout.scrollable_overflow_rect.right(), 800.0);
    assert_eq!(mason.layout_raw(children[1].id()).size.width, 300.0);
}
