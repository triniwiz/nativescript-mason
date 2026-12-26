use crate::aria_tests::{child, show};
use crate::element::{Element, Kind};
use crate::geometry::client_rects;
use crate::gtk_test::on_gtk;
use crate::input;
use crate::positioning_tests::spin;
use gtk::prelude::*;
use mason_core::css::box_values::BoxBasis;
use mason_core::css::declarations::apply_block;
use mason_core::css::filter::LengthBasis;

fn css(el: &Element, block: &str) {
    let basis = BoxBasis { lengths: LengthBasis { em: 16.0, rem: 16.0, viewport: (0.0, 0.0) }, scale: 1.0 };
    let applied = apply_block(block, &basis, 0xff00_0000, crate::engine::style_mut(&el.node()));
    assert_eq!(applied.rest, [], "{block}");
    el.style_synced(u128::MAX);
}

fn left(el: &Element) -> f32 {
    client_rects(el.upcast_ref())[0].x()
}

#[test]
fn a_scroller_starts_at_its_right() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        css(&root, "direction: rtl; width: 300px");
        let scroller = child(Kind::View, &root);
        css(&scroller, "width: 200px; height: 40px; overflow: auto");
        let content = child(Kind::View, &scroller);
        css(&content, "width: 500px; height: 20px");
        let window = show(&root);
        spin();
        assert_eq!([left(&scroller), left(&content)], [100.0, -200.0]);
        assert_eq!(crate::scroll::web_left(&scroller, 300.0, false), 0.0);
        assert_eq!(crate::scroll::web_left(&scroller, -100.0, true), 200.0);
        css(&content, "width: 600px");
        spin();
        assert_eq!(left(&content), -300.0);
        window.destroy();
    });
}

#[test]
fn fields_follow_their_direction() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let field = child(Kind::Input, &root);
        let area = child(Kind::TextArea, &root);
        let window = show(&root);
        let control = |el: &Element| el.input_state().as_ref().unwrap().control.borrow().clone().unwrap();
        let entry = control(&field).downcast::<gtk::Entry>().unwrap();
        let view = control(&area).downcast::<gtk::ScrolledWindow>().unwrap().child().unwrap();
        let view = view.downcast::<gtk::TextView>().unwrap();
        // GTK counts an entry's alignment from the right once its text runs that way.
        let align = |text: &str| {
            input::set_value(&field, text);
            EditableExt::alignment(&entry)
        };
        assert_eq!([align(""), align("abc"), align("שלום")], [0.0, 0.0, 1.0]);
        assert_eq!(view.justification(), gtk::Justification::Left);
        css(&root, "direction: rtl");
        css(&area, "direction: rtl");
        spin();
        assert_eq!([align(""), align("abc"), align("שלום")], [1.0, 1.0, 0.0]);
        assert_eq!(view.justification(), gtk::Justification::Right);
        window.destroy();
    });
}
