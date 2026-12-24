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

#[test]
fn a_block_in_a_text_grows_the_text_when_its_own_text_changes() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let item = crate::aria_tests::child(Kind::Text, &root);
        let block = crate::aria_tests::child(Kind::View, &item);
        let label = crate::aria_tests::run(&block, "short");
        let layout = || {
            root.compute(AvailableSpace::Definite(100.0), AvailableSpace::MaxContent);
            engine::layout(item.node().id()).size.height
        };
        let before = layout();
        label.set_data("long enough to need several lines of its own");
        assert!(layout() >= before * 3.0, "{} from {before}", layout());
    });
}

#[test]
fn a_block_in_a_text_wraps_at_the_width_a_flex_container_leaves() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let data = engine::style_mut(&root.node());
        data[StyleKeys::DISPLAY as usize] = 1;
        data[StyleKeys::DISPLAY_MODE as usize] = 0;
        let item = crate::aria_tests::child(Kind::Text, &root);
        let block = crate::aria_tests::child(Kind::View, &item);
        crate::aria_tests::run(&block, "long enough to need several lines of its own");
        root.compute(AvailableSpace::Definite(120.0), AvailableSpace::MaxContent);
        let item = engine::layout(item.node().id()).size;
        assert_eq!(item.width, 120.0);
        assert!(item.height > 40.0, "{}", item.height);
    });
}

#[test]
fn a_flex_root_fills_the_width_it_is_given() {
    on_gtk(|| {
        let width = |mode: u8, spec: i32| {
            let root = Element::new(Kind::View);
            let data = engine::style_mut(&root.node());
            data[StyleKeys::DISPLAY as usize] = 1;
            data[StyleKeys::DISPLAY_MODE as usize] = mode;
            sized(&crate::aria_tests::child(Kind::View, &root), 40.0, 20.0);
            root.measure_specs(spec << 30 | 250, 0);
            root.layout_size().0
        };
        assert_eq!(width(0, 1), 250.0);
        assert_eq!(width(2, 1), 40.0, "inline-flex");
        assert_eq!(width(0, 2), 40.0, "at most");
    });
}

#[test]
fn a_gtk_child_is_measured_again_when_it_asks() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let label = gtk::Label::new(Some("one"));
        crate::content::insert(&root, label.upcast_ref(), 0);
        let height = || {
            root.compute(AvailableSpace::Definite(200.0), AvailableSpace::MaxContent);
            root.layout_size().1
        };
        let before = height();
        label.set_text("one\ntwo");
        unsafe { crate::ffi::mason_gtk_invalidate_foreign(label.as_ptr() as *mut _) };
        assert!(height() > before * 1.5);
    });
}
