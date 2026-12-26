//! The results are Chrome's.

use crate::aria_tests::{child, show};
use crate::element::{Element, Kind};
use crate::events;
use crate::ffi::{mason_gtk_css_set_transform, mason_gtk_css_set_transform_origin};
use crate::geometry::client_rects;
use crate::gtk_test::on_gtk;
use crate::positioning_tests::spin;
use gtk::prelude::*;
use mason_core::css::box_values::BoxBasis;
use mason_core::css::declarations::apply_block;
use mason_core::css::filter::LengthBasis;
use mason_core::style::StyleKeys;

const FACE: &str = "position: absolute; left: 0; top: 0; width: 100px; height: 100px";
const FACES: [&str; 6] = [
    "translateZ(50px)",
    "rotateY(90deg) translateZ(50px)",
    "rotateY(180deg) translateZ(50px)",
    "rotateY(-90deg) translateZ(50px)",
    "rotateX(90deg) translateZ(50px)",
    "rotateX(-90deg) translateZ(50px)",
];

fn css(el: &Element, block: &str) {
    let basis = BoxBasis { lengths: LengthBasis { em: 16.0, rem: 16.0, viewport: (0.0, 0.0) }, scale: 1.0 };
    let applied = apply_block(block, &basis, 0xff00_0000, crate::engine::style_mut(&el.node()));
    assert_eq!(applied.rest, [], "{block}");
    el.style_synced(u128::MAX);
}

fn turn(el: &Element, value: &str) {
    let value = std::ffi::CString::new(value).unwrap();
    unsafe {
        mason_gtk_css_set_transform(el.as_ptr().cast(), value.as_ptr(), 100.0, 100.0, 16.0, 16.0);
        mason_gtk_css_set_transform_origin(el.as_ptr().cast(), 0.5, 0.5);
    }
}

fn tile(parent: &Element, block: &str, transform: &str) -> Element {
    let el = child(Kind::View, parent);
    css(&el, block);
    if !transform.is_empty() {
        turn(&el, transform);
    }
    el
}

fn scene(block: &str) -> Element {
    let root = Element::new(Kind::View);
    css(&root, &format!("position: relative; width: 300px; height: 300px; {block}"));
    root
}

fn holder(root: &Element, transform: &str) -> Element {
    tile(root, "position: absolute; left: 100px; top: 100px; width: 100px; height: 100px; transform-style: preserve-3d", transform)
}

#[track_caller]
fn assert_rect(el: &Element, expected: [f32; 4]) {
    let r = client_rects(el.upcast_ref())[0];
    let actual = [r.x(), r.y(), r.width(), r.height()];
    assert!(actual.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.4), "{actual:?} is not {expected:?}");
}

/// What is at each point of a row, `.` for none of `boxes`.
fn row(window: &gtk::Window, y: f64, from: f64, step: f64, count: usize, boxes: &[Element]) -> String {
    (0..count)
        .map(|i| {
            let hit = events::element_at(window.upcast_ref(), from + step * i as f64, y);
            boxes.iter().position(|b| Some(b) == hit.as_ref()).map_or('.', |i| (b'0' + i as u8) as char)
        })
        .collect()
}

#[test]
fn a_cube_shows_its_nearest_faces() {
    on_gtk(|| {
        let root = scene("perspective: 400px");
        let cube = holder(&root, "rotateX(-20deg) rotateY(-30deg)");
        let faces = FACES.map(|t| tile(&cube, FACE, t));
        let window = show(&root);
        assert_rect(&faces[0], [75.29, 105.46, 97.68, 124.27]);
        assert_rect(&faces[1], [170.74, 96.77, 47.54, 132.96]);
        assert_rect(&faces[4], [75.29, 87.06, 142.99, 33.29]);
        assert_eq!(row(&window, 70.0, 70.0, 20.0, 9, &faces), ".........");
        assert_eq!(row(&window, 150.0, 70.0, 20.0, 9, &faces), ".0000011.");
        turn(&cube, "rotateX(30deg) rotateY(150deg)");
        spin();
        assert_rect(&faces[2], [73.93, 65.32, 99.25, 122.72]);
        assert_eq!(row(&window, 130.0, 70.0, 20.0, 9, &faces), ".2222233.");
        assert_eq!(row(&window, 190.0, 70.0, 20.0, 9, &faces), ".5555553.");
        window.destroy();
    });
}

#[test]
fn a_hidden_back_is_not_hit_or_painted() {
    on_gtk(|| {
        let root = scene("perspective: 400px");
        let card = holder(&root, "rotateY(20deg)");
        let hidden = format!("{FACE}; backface-visibility: hidden");
        let sides = [tile(&card, &hidden, ""), tile(&card, &hidden, "rotateY(180deg)")];
        let window = show(&root);
        assert_eq!(row(&window, 150.0, 80.0, 35.0, 5, &sides), ".000.");
        assert!(crate::space::is_hidden(sides[1].upcast_ref()));
        turn(&card, "rotateY(160deg)");
        spin();
        assert_eq!(row(&window, 150.0, 80.0, 35.0, 5, &sides), ".111.");
        assert!(crate::space::is_hidden(sides[0].upcast_ref()));
        window.destroy();
    });
}

#[test]
fn perspective_comes_from_the_parent_or_the_transform() {
    on_gtk(|| {
        let root = scene("perspective: 400px");
        let turned = tile(&root, "position: absolute; left: 100px; top: 100px; width: 100px; height: 100px", "perspective(200px) rotateY(60deg)");
        let window = show(&root);
        assert_rect(&turned, [112.98, 75.95, 55.90, 148.10]);
        assert_eq!(row(&window, 150.0, 90.0, 10.0, 12, &[turned.clone()]), "...00000....");
        turn(&turned, "rotateY(60deg)");
        css(&root, "perspective: none");
        spin();
        assert_rect(&turned, [125.0, 100.0, 50.0, 100.0]);
        turn(&turned, "");
        spin();
        assert_rect(&turned, [100.0, 100.0, 100.0, 100.0]);
        window.destroy();
    });
}

#[test]
fn percentages_are_of_the_box_it_has_later() {
    on_gtk(|| {
        let root = scene("");
        let moved = tile(&root, "width: 100px; height: 50px", "");
        let value = c"translate(10%, 20%)";
        unsafe { mason_gtk_css_set_transform(moved.as_ptr().cast(), value.as_ptr(), 0.0, 0.0, 16.0, 16.0) };
        let window = show(&root);
        assert_rect(&moved, [10.0, 10.0, 100.0, 50.0]);
        window.destroy();
    });
}

#[test]
fn absolute_boxes_are_held_by_a_transformed_one() {
    on_gtk(|| {
        let root = scene("");
        let moved = tile(&root, "width: 100px; height: 100px", "translate(20px, 0)");
        let inner = tile(&moved, "position: absolute; right: 0; bottom: 0; width: 10px; height: 10px", "");
        let window = show(&root);
        assert_rect(&inner, [110.0, 90.0, 10.0, 10.0]);
        window.destroy();
    });
}

/// The page's own renderer and the software one agree on where the faces are.
#[test]
fn every_renderer_paints_the_nearest_faces() {
    use gtk::{gdk, gsk};
    on_gtk(|| {
        let root = scene("perspective: 400px");
        let cube = holder(&root, "rotateX(-20deg) rotateY(-30deg)");
        const COLORS: [u32; 6] = [0xffff_0000, 0xff00_ff00, 0xff00_00ff, 0xffff_ff00, 0xffff_00ff, 0xff00_ffff];
        for (transform, color) in FACES.iter().zip(COLORS) {
            let face = tile(&cube, FACE, transform);
            let at = StyleKeys::BACKGROUND_COLOR as usize;
            crate::engine::style_mut(&face.node())[at..at + 4].copy_from_slice(&color.to_le_bytes());
            face.style_synced(u128::MAX);
        }
        let window = show(&root);
        let s = gtk::Snapshot::new();
        root.parent().expect("a parent").snapshot_child(&root, &s);
        let renderer: gsk::Renderer = window.renderer().expect("a renderer");
        println!("{}", renderer.type_().name());
        let area = gtk::graphene::Rect::new(0.0, 0.0, 300.0, 300.0);
        let texture = renderer.render_texture(s.to_node().expect("a painted page"), Some(&area));
        let mut bytes = vec![0u8; 300 * 300 * 4];
        gdk::prelude::TextureExtManual::download(&texture, &mut bytes, 300 * 4);
        let color = |x: usize, y: usize| u32::from_le_bytes(bytes[(y * 300 + x) * 4..][..4].try_into().unwrap());
        assert_eq!([color(120, 170), color(195, 170), color(150, 100), color(80, 60)], [COLORS[0], COLORS[1], COLORS[4], 0]);
        window.destroy();
    });
}
