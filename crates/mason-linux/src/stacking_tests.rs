use crate::aria_tests::{child, show};
use crate::content::{insert, remove};
use crate::element::{Element, Kind};
use crate::geometry::{client_rects, offset_box};
use crate::gtk_test::on_gtk;
use crate::positioning_tests::spin;
use crate::{events, order};
use gtk::prelude::*;
use mason_core::css::box_values::BoxBasis;
use mason_core::css::declarations::apply_block;
use mason_core::css::filter::LengthBasis;
use mason_core::style::StyleKeys;

fn css(el: &Element, block: &str) {
    let basis = BoxBasis { lengths: LengthBasis { em: 16.0, rem: 16.0, viewport: (0.0, 0.0) }, scale: 1.0 };
    let applied = apply_block(block, &basis, 0xff00_0000, crate::engine::style_mut(&el.node()));
    assert_eq!(applied.rest, [], "{block}");
    el.style_synced(u128::MAX);
}

fn tile(parent: &Element, block: &str) -> Element {
    let el = child(Kind::View, parent);
    css(&el, block);
    el
}

fn page() -> Element {
    let root = Element::new(Kind::View);
    css(&root, "position: relative; width: 300px; height: 300px");
    root
}

fn rect(el: &Element) -> [f32; 4] {
    let r = client_rects(el.upcast_ref())[0];
    [r.x(), r.y(), r.width(), r.height()]
}

fn top(window: &gtk::Window, x: f64, y: f64) -> Element {
    events::element_at(window.upcast_ref(), x, y).expect("an element")
}

#[test]
fn positioned_boxes_are_over_later_plain_ones() {
    on_gtk(|| {
        let root = page();
        let over = tile(&root, "position: relative; height: 40px");
        tile(&root, "height: 40px; margin-top: -40px");
        let window = show(&root);
        assert_eq!(top(&window, 10.0, 10.0), over);
        let later = tile(&root, "position: relative; height: 40px; margin-top: -40px");
        spin();
        assert_eq!(top(&window, 10.0, 10.0), later);
        window.destroy();
    });
}

#[test]
fn z_index_needs_a_position_or_a_flex_parent() {
    on_gtk(|| {
        let root = page();
        let first = tile(&root, "z-index: 5; height: 40px");
        let second = tile(&root, "height: 40px; margin-top: -40px");
        let window = show(&root);
        assert_eq!(top(&window, 10.0, 10.0), second);
        css(&root, "display: flex; flex-direction: column");
        spin();
        assert_eq!(top(&window, 10.0, 10.0), first);
        window.destroy();
    });
}

#[test]
fn a_menu_is_over_what_follows_its_parent() {
    on_gtk(|| {
        let root = page();
        tile(&root, "height: 10px");
        let bar = tile(&root, "position: relative; height: 40px");
        let menu = tile(&bar, "position: absolute; top: 30px; left: 5px; width: 100px; height: 60px; z-index: 10");
        let content = tile(&root, "position: relative; height: 100px");
        let window = show(&root);
        assert_eq!(top(&window, 20.0, 70.0), menu);
        assert_eq!(rect(&menu), [5.0, 40.0, 100.0, 60.0]);
        assert_eq!(offset_box(menu.upcast_ref(), Some(bar.upcast_ref()))[..2], [5.0, 30.0]);
        assert_eq!(order::children(bar.upcast_ref()), [menu.clone().upcast::<gtk::Widget>()]);

        css(&bar, "margin-top: 20px");
        spin();
        assert_eq!(rect(&menu), [5.0, 60.0, 100.0, 60.0]);

        css(&menu, "display: none");
        spin();
        assert_eq!(top(&window, 20.0, 90.0), content);
        css(&menu, "display: block");
        spin();
        assert_eq!(top(&window, 20.0, 90.0), menu);

        css(&menu, "z-index: auto");
        spin();
        assert_eq!(menu.parent().as_ref(), Some(bar.upcast_ref()));
        assert_eq!(rect(&menu), [5.0, 60.0, 100.0, 60.0]);
        assert_eq!(top(&window, 20.0, 90.0), content);
        window.destroy();
    });
}

#[test]
fn a_context_keeps_its_boxes() {
    on_gtk(|| {
        for block in ["z-index: 0", "isolation: isolate", "opacity"] {
            let root = page();
            let bar = tile(&root, "position: relative; height: 40px");
            let menu = tile(&bar, "position: absolute; top: 30px; width: 100px; height: 60px; z-index: 10");
            let content = tile(&root, "position: relative; height: 100px");
            let window = show(&root);
            assert_eq!(top(&window, 20.0, 60.0), menu);
            if block == "opacity" {
                bar.set_opacity(0.9);
                root.queue_allocate();
            } else {
                css(&bar, block);
            }
            spin();
            spin();
            assert_eq!(menu.parent().as_ref(), Some(bar.upcast_ref()), "{block}");
            assert_eq!(top(&window, 20.0, 60.0), content, "{block}");
            window.destroy();
        }
    });
}

#[test]
fn a_negative_z_index_is_behind_its_parent() {
    on_gtk(|| {
        let root = page();
        let card = tile(&root, "position: relative; height: 40px; margin: 10px");
        let glow = tile(&card, "position: absolute; inset: -4px; z-index: -1");
        let window = show(&root);
        assert_eq!(top(&window, 20.0, 20.0), card);
        assert_eq!(top(&window, 8.0, 20.0), glow);
        assert_eq!(rect(&glow), [6.0, 6.0, 288.0, 48.0]);
        css(&card, "isolation: isolate");
        spin();
        assert_eq!(glow.parent().as_ref(), Some(card.upcast_ref()));
        assert_eq!(rect(&glow), [6.0, 6.0, 288.0, 48.0]);
        window.destroy();
    });
}

#[test]
fn removing_the_parent_takes_the_menu_along() {
    on_gtk(|| {
        let root = page();
        let bar = tile(&root, "position: relative; height: 40px");
        let menu = tile(&bar, "position: absolute; top: 30px; width: 100px; height: 60px; z-index: 10");
        let content = tile(&root, "position: relative; height: 100px");
        let window = show(&root);
        remove(&root, bar.upcast_ref());
        spin();
        assert_eq!(top(&window, 20.0, 50.0), content);
        assert!(menu.root().is_none());
        insert(&root, bar.upcast_ref(), -1);
        spin();
        assert_eq!(top(&window, 20.0, 135.0), menu);
        window.destroy();
    });
}

#[test]
fn boxes_scroll_with_the_element_they_are_painted_in() {
    on_gtk(|| {
        let root = page();
        let list = tile(&root, "height: 200px; overflow: auto");
        let bar = tile(&list, "position: relative; height: 40px");
        let menu = tile(&bar, "position: absolute; top: 30px; width: 100px; height: 60px; z-index: 10");
        tile(&list, "position: relative; height: 600px");
        let window = show(&root);
        assert_eq!(menu.parent().as_ref(), Some(list.upcast_ref()));
        crate::scroll::scroll_to(&list, f64::NAN, 20.0);
        spin();
        assert_eq!(rect(&menu)[1], 10.0);
        assert_eq!(top(&window, 20.0, 50.0), menu);
        assert_eq!(list.style().u8(StyleKeys::OVERFLOW_Y), 4);
        window.destroy();
    });
}

#[test]
fn a_lifted_box_leaves_the_page_laid_out_at_its_width() {
    on_gtk(|| {
        let root = Element::new(Kind::View);
        tile(&root, "position: relative; height: 30px");
        let card = tile(&root, "position: relative; height: 40px");
        let glow = tile(&card, "position: absolute; inset: -6px; z-index: 1");
        let scroller = gtk::ScrolledWindow::builder().child(&root).build();
        let window = gtk::Window::builder().default_width(300).default_height(200).child(&scroller).build();
        window.present();
        spin();
        css(&glow, "z-index: -1");
        spin();
        assert_eq!(crate::engine::layout(card.node().id()).size.width, root.width() as f32);
        assert!(root.width() >= 300);
        window.destroy();
    });
}
