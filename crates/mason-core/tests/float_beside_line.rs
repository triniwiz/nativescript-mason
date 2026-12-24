use mason_core::{Id, Mason, NodeRef, Size};
use std::ffi::{c_float, c_longlong, c_void};
use taffy::style::{Dimension, Display, Float};

extern "C" fn measure_100x20(
    _: *const c_void,
    _: c_float,
    _: c_float,
    _: c_float,
    _: c_float,
) -> c_longlong {
    mason_core::MeasureOutput::make(100.0, 20.0)
}

fn boxed(mason: &mut Mason, line: bool, float: Float) -> NodeRef {
    let node = if line {
        mason.create_anonymous_node()
    } else {
        mason.create_node()
    };
    let id = node.id();
    mason.set_measure(id, Some(measure_100x20), std::ptr::null_mut());
    mason.with_style_mut(id, |s| {
        s.set_display(Display::Block);
        s.set_float(float);
        if float != Float::None {
            s.set_size(Size {
                width: Dimension::length(50.0),
                height: Dimension::length(20.0),
            });
        }
    });
    node
}

fn tops(children: &[(bool, Float)]) -> Vec<(f32, f32)> {
    let mut mason = Mason::new();
    let root_node = mason.create_node();
    let root = root_node.id();
    mason.with_style_mut(root, |s| {
        s.set_display(Display::Block);
        s.set_size(Size {
            width: Dimension::length(300.0),
            height: Dimension::auto(),
        });
    });
    let nodes: Vec<NodeRef> = children
        .iter()
        .map(|&(line, float)| boxed(&mut mason, line, float))
        .collect();
    let ids: Vec<Id> = nodes.iter().map(|n| n.id()).collect();
    mason.append_node(root, &ids);
    mason.compute_wh(root, 300.0, f32::NAN);
    ids.iter()
        .map(|&id| {
            let at = mason.layout_raw(id).location;
            (at.x, at.y)
        })
        .collect()
}

#[test]
fn a_float_after_text_sits_beside_its_line() {
    let line = (true, Float::None);
    let block = (false, Float::None);
    let right = (false, Float::Right);
    assert_eq!(tops(&[line, right])[1], (250.0, 0.0));
    assert_eq!(tops(&[block, right])[1], (250.0, 20.0));
    assert_eq!(tops(&[block, line, right])[2], (250.0, 20.0));
}

#[test]
fn floats_keep_their_order_beside_a_line() {
    let line = (true, Float::None);
    let right = (false, Float::Right);
    let at = tops(&[line, right, right]);
    assert_eq!((at[1], at[2]), ((250.0, 0.0), (200.0, 0.0)));
}
