use crate::aria_tests::{child, run, show};
use crate::css_ffi_tests::apply_style;
use crate::element::{Element, Kind};
use crate::geometry::{client_rects, offset_box};
use crate::gtk_test::on_gtk;
use crate::positioning_tests::spin;
use crate::scroll;
use gtk::glib::translate::*;
use gtk::prelude::*;
use mason_core::css::style_write_keys::property;
use mason_core::style::StyleKeys;

fn css(el: &Element, property: u8, value: &str) {
    assert!(apply_style(el.upcast_ref::<gtk::Widget>().to_glib_none().0, false, property, value));
    el.invalidate_layout();
}

fn rect(el: &Element) -> [f32; 4] {
    let r = client_rects(el.upcast_ref())[0];
    [r.x(), r.y(), r.width(), r.height()]
}

#[test]
fn geometry_reads_run_pending_layout_and_scrolling() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let scroller = child(Kind::View, &root);
        css(&scroller, property::HEIGHT, "100px");
        css(&scroller, property::BORDER_WIDTH, "2px");
        crate::engine::style_mut(&scroller.node())[StyleKeys::OVERFLOW_Y as usize] = 2;
        let before = child(Kind::View, &scroller);
        css(&before, property::HEIGHT, "150px");
        let item = child(Kind::View, &scroller);
        css(&item, property::HEIGHT, "400px");
        let window = show(&root);
        assert_eq!(rect(&item), [2.0, 152.0, root.width() as f32 - 4.0, 400.0]);
        scroll::scroll_to(&scroller, f64::NAN, 60.0);
        assert_eq!(rect(&item)[1], 92.0);
        css(&before, property::HEIGHT, "170px");
        assert_eq!(rect(&item)[1], 112.0);
        let from = |ancestor: &Element| offset_box(item.upcast_ref(), Some(ancestor.upcast_ref()))[..2].to_vec();
        assert_eq!([from(&scroller), from(&root)], [vec![0.0, 170.0], vec![2.0, 172.0]]);
        assert_eq!(offset_box(scroller.upcast_ref(), None)[4..8], [2.0; 4]);
        crate::engine::style_mut(&item.node())[StyleKeys::DISPLAY as usize] = 0;
        assert!(client_rects(item.upcast_ref()).is_empty());
        window.destroy();
    });
}

#[test]
fn an_inline_element_has_a_box_for_each_line() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let text = child(Kind::Text, &root);
        css(&text, property::WIDTH, "150px");
        run(&text, "Some words ");
        let inside = child(Kind::Text, &text);
        run(&inside, "a part that is long enough to wrap onto more lines");
        let window = show(&root);
        let rects = client_rects(inside.upcast_ref());
        assert!(rects.len() > 1 && rects[0].x() > 20.0 && rects[1].x() == 0.0, "{rects:?}");
        let last = rects.last().unwrap();
        let all = offset_box(inside.upcast_ref(), Some(root.upcast_ref()));
        assert_eq!((all[0], all[1] + all[3]), (0.0, last.y() + last.height()));
        window.destroy();
    });
}

#[test]
fn a_span_in_a_span_keeps_its_own_size() {
    fn span(parent: &Element, size: f32) -> Element {
        let el = child(Kind::Text, parent);
        let style = crate::engine::style_mut(&el.node());
        style[StyleKeys::FONT_SIZE_STATE as usize] = 1;
        let at = StyleKeys::FONT_SIZE as usize;
        style[at..at + 4].copy_from_slice(&size.to_le_bytes());
        el.style_synced(u128::MAX);
        el
    }
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let text = child(Kind::Text, &root);
        let alone = span(&text, 10.0);
        let around = span(&text, 40.0);
        let within = span(&around, 10.0);
        run(&alone, "word");
        run(&around, "large");
        run(&within, "word");
        let window = show(&root);
        assert_eq!(rect(&within)[2], rect(&alone)[2]);
        window.destroy();
    });
}

#[test]
fn items_of_a_subgrid_move_with_the_tracks_of_its_parent() {
    on_gtk(|| {
        let columns = |el: &Element, tracks: &str, span: &str| {
            crate::engine::style_mut(&el.node())[StyleKeys::DISPLAY as usize] = 2;
            crate::engine::mason().with_style_mut(el.node().id(), |s| {
                s.set_grid_template_columns_css(tracks);
                s.set_grid_column_css(span);
            });
            el.invalidate_layout();
        };
        let root = Element::new(Kind::View);
        columns(&root, "auto 1fr", "auto");
        let row = || {
            let row = child(Kind::View, &root);
            columns(&row, "subgrid", "1 / -1");
            [0, 1].map(|_| {
                let item = child(Kind::View, &row);
                css(&item, property::HEIGHT, "20px");
                item
            })
        };
        let ([label, _], [_, field]) = (row(), row());
        css(&label, property::WIDTH, "50px");
        let window = show(&root);
        assert_eq!(field.compute_bounds(&root).unwrap().x(), 50.0);
        css(&label, property::WIDTH, "90px");
        spin();
        assert_eq!(field.compute_bounds(&root).unwrap().x(), 90.0);
        window.destroy();
    });
}
