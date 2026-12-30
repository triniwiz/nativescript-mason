use crate::aria_tests::{child, run, show};
use crate::details::marker;
use crate::element::{Element, Kind, ROLE_DETAILS, ROLE_SUMMARY};
use crate::geometry::client_rects;
use crate::gtk_test::on_gtk;
use crate::positioning_tests::spin;
use gtk::prelude::*;
use mason_core::style::StyleKeys;

fn set(el: &Element, state: StyleKeys, at: StyleKeys, value: u8) {
    let style = crate::engine::style_mut(&el.node());
    style[state as usize] = 1;
    style[at as usize] = value;
    el.style_synced(u128::MAX);
}

fn left(el: &Element) -> f32 {
    client_rects(el.upcast_ref())[0].x()
}

#[test]
fn a_summary_has_a_triangle_before_its_first_text() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        let details = child(Kind::View, &root);
        details.set_role(ROLE_DETAILS);
        let summary = child(Kind::View, &details);
        summary.set_role(ROLE_SUMMARY);
        let title = child(Kind::Text, &summary);
        let word = child(Kind::Text, &title);
        run(&word, "Title");
        let window = show(&root);
        assert_eq!(marker(&title), Some("▸"));
        assert!(left(&word) > 0.0);
        details.set_open(true);
        assert_eq!(marker(&title), Some("▾"));
        set(
            &summary,
            StyleKeys::LIST_STYLE_TYPE_STATE,
            StyleKeys::LIST_STYLE_TYPE,
            0,
        );
        spin();
        assert_eq!(marker(&title), None);
        assert_eq!(left(&word), 0.0);
        window.destroy();
    });
}

#[test]
fn a_marker_inside_makes_room_in_the_first_line() {
    on_gtk(|| {
        let list = Element::new(Kind::View);
        let item = child(Kind::Li, &list);
        let text = child(Kind::Text, &item);
        let word = child(Kind::Text, &text);
        run(&word, "Item");
        let window = show(&list);
        let mut placed = |position: u8| {
            set(
                &item,
                StyleKeys::LIST_STYLE_POSITION_STATE,
                StyleKeys::LIST_STYLE_POSITION,
                position,
            );
            spin();
            left(&word)
        };
        let [outside, inside] = [0, 1].map(&mut placed);
        assert!(inside > outside, "{outside} {inside}");
        assert_eq!(placed(0), outside);
        window.destroy();
    });
}
