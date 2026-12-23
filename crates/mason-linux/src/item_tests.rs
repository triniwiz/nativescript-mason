//! Text elements laid out as flex containers.

use crate::element::{Element, Kind};
use crate::engine;
use crate::gtk_test::on_gtk;
use crate::textnode::TextNode;
use gtk::prelude::*;
use mason_core::style::StyleKeys;
use mason_core::AvailableSpace;

fn put_f32(data: &mut [u8], key: StyleKeys, value: f32) {
    data[key as usize..key as usize + 4].copy_from_slice(&value.to_ne_bytes());
}

fn sized(el: &Element, width: f32, height: f32) {
    let data = engine::style_mut(&el.node());
    data[StyleKeys::WIDTH_TYPE as usize] = 1;
    put_f32(data, StyleKeys::WIDTH_VALUE, width);
    data[StyleKeys::HEIGHT_TYPE as usize] = 1;
    put_f32(data, StyleKeys::HEIGHT_VALUE, height);
}

#[test]
fn flex_text_elements_place_loose_text_beside_elements() {
    on_gtk(|| {
        for kind in [Kind::Button, Kind::Text, Kind::View] {
            let host = Element::new(kind);
            sized(&host, 300.0, 100.0);
            let data = engine::style_mut(&host.node());
            data[StyleKeys::DISPLAY as usize] = 1;
            data[StyleKeys::DISPLAY_MODE as usize] = 0;
            data[StyleKeys::GAP_COLUMN_TYPE as usize] = 0;
            put_f32(data, StyleKeys::GAP_COLUMN_VALUE, 10.0);

            let icon = Element::new(Kind::View);
            sized(&icon, 20.0, 20.0);
            let label = Element::new(Kind::Text);
            let run = TextNode::new();
            run.set_data("Save");
            crate::text::set_run(&label, &run, 0);
            crate::content::insert(&host, icon.upcast_ref(), 0);
            crate::content::insert(&host, label.upcast_ref(), 1);
            host.compute(AvailableSpace::Definite(300.0), AvailableSpace::Definite(100.0));

            let icon = engine::layout(icon.node().id());
            let label = engine::layout(label.node().id());
            let name = kind as i32;
            assert_eq!(icon.size.width, 20.0, "kind {name}");
            assert!(label.size.width > 0.0, "kind {name}");
            assert_eq!(label.location.x - icon.location.x, 30.0, "kind {name}");
        }
    });
}
