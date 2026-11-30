use mason_core::*;
use std::ffi::{c_float, c_longlong, c_void};

extern "C" fn marker_20x10(
    _data: *const c_void,
    _known_w: c_float,
    _known_h: c_float,
    _avail_w: c_float,
    _avail_h: c_float,
) -> c_longlong {
    MeasureOutput::make(20.0, 10.0)
}

/// A list item with a 20px marker (30px reserved with the gap) holding one 10px-tall block.
fn list_item(mason: &mut Mason) -> (Id, Id) {
    let li = mason.create_list_item_node();
    let lid = li.id();
    mason.set_measure(lid, Some(marker_20x10), std::ptr::null_mut());
    let child = mason.create_node();
    let cid = child.id();
    mason.with_style_mut(cid, |s| {
        s.set_display(taffy::style::Display::Block);
        s.set_size(taffy::geometry::Size {
            width: taffy::style::Dimension::auto(),
            height: taffy::style::Dimension::length(10.0),
        });
    });
    mason.append_node(lid, &[cid]);
    std::mem::forget((li, child));
    (lid, cid)
}

#[test]
fn list_item_root_fills_the_width_it_is_given() {
    let mut mason = Mason::new();
    let (lid, cid) = list_item(&mut mason);

    mason.compute_wh(lid, 300.0, f32::NAN);

    assert_eq!(mason.layout_raw(lid).size.width, 300.0);
    assert_eq!(mason.layout_raw(cid).size.width, 270.0);
}

#[test]
fn list_item_in_a_block_fills_its_parent() {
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
    let (lid, cid) = list_item(&mut mason);
    mason.append_node(rid, &[lid]);

    mason.compute_wh(rid, 300.0, f32::NAN);

    assert_eq!(mason.layout_raw(lid).size.width, 300.0);
    assert_eq!(mason.layout_raw(cid).size.width, 270.0);
}
