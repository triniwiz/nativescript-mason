use mason_core::css::box_values::BoxBasis;
use mason_core::css::declarations::apply_block;
use mason_core::css::filter::LengthBasis;
use mason_core::style::utils::{CONTAIN_BLOCK_SIZE, CONTAIN_INLINE_SIZE};
use mason_core::style::StyleKeys;
use mason_core::*;

fn boxed(mason: &mut Mason, css: &str, contain: i8) -> NodeRef {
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
        style.data_mut()[StyleKeys::CONTAIN as usize] = contain as u8;
    });
    node
}

/// The size of a box holding a 120 by 50 one, in a 300 wide parent.
fn size(parent: &str, css: &str, contain: i8) -> (f32, f32) {
    let mut mason = Mason::new();
    let root = boxed(&mut mason, &format!("width: 300px; height: 200px; {parent}"), 0);
    let container = boxed(&mut mason, css, contain);
    let content = boxed(&mut mason, "width: 120px; height: 50px", 0);
    mason.append_node(container.id(), &[content.id()]);
    mason.append_node(root.id(), &[container.id()]);
    mason.compute_wh(root.id(), 300.0, 200.0);
    let size = mason.layout_raw(container.id()).size;
    (size.width, size.height)
}

const ROW: &str = "display: flex; align-items: flex-start";
const BOTH: i8 = CONTAIN_INLINE_SIZE | CONTAIN_BLOCK_SIZE;

#[test]
fn a_block_keeps_the_width_it_fills() {
    assert_eq!(size("", "", 0), (300.0, 50.0));
    assert_eq!(size("", "", CONTAIN_INLINE_SIZE), (300.0, 50.0));
    assert_eq!(size("", "padding: 5px", BOTH), (300.0, 10.0));
}

#[test]
fn a_flex_item_is_not_as_wide_as_its_content() {
    assert_eq!(size(ROW, "", 0), (120.0, 50.0));
    assert_eq!(size(ROW, "padding: 5px", CONTAIN_INLINE_SIZE).0, 10.0);
    assert_eq!(size(ROW, "flex: 1", CONTAIN_INLINE_SIZE), (300.0, 50.0));
    assert_eq!(size(ROW, "min-width: 80px", CONTAIN_INLINE_SIZE), (80.0, 50.0));
    assert_eq!(size(ROW, "width: 90px; height: 30px", BOTH), (90.0, 30.0));
    assert_eq!(size("display: flex", "flex: 1", BOTH), (300.0, 200.0));
}

#[test]
fn a_box_out_of_flow_or_in_a_grid() {
    let at = "position: absolute";
    assert_eq!(size("position: relative", at, 0).0, 120.0);
    assert_eq!(size("position: relative", at, CONTAIN_INLINE_SIZE).0, 0.0);
    let stretched = "position: absolute; left: 10px; right: 10px";
    assert_eq!(size("position: relative", stretched, CONTAIN_INLINE_SIZE).0, 280.0);
    assert_eq!(size("display: grid", "", CONTAIN_INLINE_SIZE), (300.0, 200.0));
}
