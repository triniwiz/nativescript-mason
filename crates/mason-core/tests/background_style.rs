use mason_core::css::background::BgProperty;
use mason_core::css::buffer_keys::header;
use mason_core::*;

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

#[test]
fn set_get_and_buffer_through_mason() {
    let mut mason = Mason::new();
    let node_ref = mason.create_node();
    let node = node_ref.id();

    let buffer = mason.set_background(node, BgProperty::Shorthand, "url(a.png), linear-gradient(red, blue) #00ff00").unwrap();
    assert_eq!(u32_at(&buffer, header::LAYER_COUNT), 2);
    assert_eq!(u32_at(&buffer, header::COLOR), 0xff00ff00);

    assert!(mason.set_background(node, BgProperty::Size, "bogus").is_none());
    let buffer = mason.set_background(node, BgProperty::Size, "cover").unwrap();
    assert_eq!(u32_at(&buffer, header::COLOR_FLAGS), 0);

    assert_eq!(mason.background_css(node, BgProperty::Size), "cover, cover");
    assert_eq!(mason.background_buffer(node).len(), buffer.len());
    assert_eq!(mason.background_css(node, BgProperty::Image), "url(\"a.png\"), linear-gradient(#ff0000, #0000ff)");
}

#[test]
fn background_change_does_not_dirty_layout() {
    let mut mason = Mason::new();
    let root_ref = mason.create_node();
    let root = root_ref.id();
    mason.compute_wh(root, 100.0, 100.0);
    assert!(!mason.dirty(root));
    mason.set_background(root, BgProperty::Image, "linear-gradient(red, blue)").unwrap();
    assert!(!mason.dirty(root));
}
