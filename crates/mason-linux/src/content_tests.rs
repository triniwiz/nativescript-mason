use crate::content::{clear, flush, insert, remove};
use crate::element::{Element, Kind};
use crate::engine;
use crate::events;
use crate::gtk_test::on_gtk;
use crate::textnode::TextNode;
use gtk::glib;
use gtk::prelude::*;
use mason_core::style::StyleKeys;
use mason_core::AvailableSpace;

const INLINE: (u8, u8) = (1, 1);
const INLINE_BLOCK: (u8, u8) = (3, 2);
const BLOCK: (u8, u8) = (3, 0);
const FLEX: (u8, u8) = (1, 0);
const NONE: (u8, u8) = (0, 0);
const FLOW_KEYS: u128 = 1 | (1 << 34);

fn element(kind: Kind, display: (u8, u8)) -> Element {
    let el = Element::new(kind);
    set_bytes(&el, display);
    el
}

fn set_bytes(el: &Element, display: (u8, u8)) {
    let style = engine::style_mut(&el.node());
    style[StyleKeys::DISPLAY as usize] = display.0;
    style[StyleKeys::DISPLAY_MODE as usize] = display.1;
}

fn set_display(el: &Element, display: (u8, u8)) {
    set_bytes(el, display);
    el.style_synced(FLOW_KEYS);
    flush();
}

fn run(text: &str) -> TextNode {
    let run = TextNode::new();
    run.set_data(text);
    run
}

fn span(text: &str) -> Element {
    let el = element(Kind::Text, INLINE);
    append(&el, &run(text));
    el
}

fn append(parent: &Element, child: &impl IsA<glib::Object>) {
    insert(parent, child.upcast_ref(), -1);
}

fn take(parent: &Element, child: &impl IsA<glib::Object>) {
    remove(parent, child.upcast_ref());
}

/// GTK children, an anonymous text as `"its text"` and anything else as its kind.
fn shape(el: &Element) -> Vec<String> {
    flush();
    let mut out = Vec::new();
    let mut child = el.first_child();
    while let Some(c) = child {
        out.push(match Element::from_widget(&c) {
            Some(text) if text.is_anonymous() => format!("\"{}\"", crate::text::content(&text)),
            Some(other) => format!("{:?}", other.kind()),
            None => "foreign".to_string(),
        });
        child = c.next_sibling();
    }
    out
}

fn child(el: &Element, index: usize) -> Element {
    let mut child = el.first_child().unwrap();
    for _ in 0..index {
        child = child.next_sibling().unwrap();
    }
    Element::from_widget(&child).unwrap()
}

#[test]
fn a_block_puts_consecutive_inline_children_in_one_text() {
    on_gtk(|| {
        let host = element(Kind::View, BLOCK);
        append(&host, &run("a "));
        append(&host, &span("b"));
        append(&host, &element(Kind::View, BLOCK));
        append(&host, &run("c"));
        append(&host, &Element::new(Kind::Br));
        append(&host, &run("d"));
        assert_eq!(shape(&host), ["\"a b\"", "View", "\"c\nd\""]);
    });
}

#[test]
fn inline_boxes_live_in_the_text() {
    on_gtk(|| {
        let host = element(Kind::View, BLOCK);
        let icon = element(Kind::View, INLINE_BLOCK);
        append(&host, &run("a "));
        append(&host, &icon);
        assert_eq!(shape(&host), ["\"a \""]);
        assert_eq!(icon.parent(), host.first_child());
        take(&host, &icon);
        assert!(icon.parent().is_none());
        assert_eq!(shape(&host), ["\"a \""]);
    });
}

#[test]
fn a_text_that_leaves_the_line_takes_its_boxes_along() {
    on_gtk(|| {
        let div = element(Kind::View, BLOCK);
        let word = span("word");
        let image = element(Kind::Image, INLINE_BLOCK);
        append(&word, &image);
        append(&div, &run("one"));
        append(&div, &word);
        flush();
        assert_eq!(image.parent().as_ref(), Some(child(&div, 0).upcast_ref()));
        set_display(&word, BLOCK);
        assert_eq!(image.parent().as_ref(), Some(word.upcast_ref()));
        set_display(&word, INLINE);
        assert_eq!(image.parent().as_ref(), Some(child(&div, 0).upcast_ref()));
    });
}

#[test]
fn a_lone_element_stays_a_direct_child() {
    on_gtk(|| {
        let host = element(Kind::View, BLOCK);
        let (a, b) = (span("a"), span("b"));
        append(&host, &a);
        assert_eq!(shape(&host), ["Text"]);
        append(&host, &b);
        assert_eq!(shape(&host), ["\"ab\""]);
        take(&host, &b);
        assert_eq!(shape(&host), ["Text"]);
        assert_eq!(child(&host, 0), a);
    });
}

#[test]
fn inserting_and_removing_a_block_splits_and_joins_the_text() {
    on_gtk(|| {
        let host = element(Kind::View, BLOCK);
        append(&host, &run("a"));
        append(&host, &run("b"));
        assert_eq!(shape(&host), ["\"ab\""]);
        let first = child(&host, 0);
        let block = element(Kind::View, BLOCK);
        insert(&host, block.upcast_ref(), 1);
        assert_eq!(shape(&host), ["\"a\"", "View", "\"b\""]);
        assert_eq!(child(&host, 0), first);
        take(&host, &block);
        assert_eq!(shape(&host), ["\"ab\""]);
        assert_eq!(child(&host, 0), first);
    });
}

#[test]
fn a_child_changing_display_moves_in_and_out_of_the_text() {
    on_gtk(|| {
        let host = element(Kind::View, BLOCK);
        let middle = span("b");
        append(&host, &run("a"));
        append(&host, &middle);
        append(&host, &run("c"));
        assert_eq!(shape(&host), ["\"abc\""]);
        set_display(&middle, BLOCK);
        assert_eq!(shape(&host), ["\"a\"", "Text", "\"c\""]);
        set_display(&middle, INLINE);
        assert_eq!(shape(&host), ["\"abc\""]);
        set_display(&middle, NONE);
        assert_eq!(shape(&host).len(), 1);
    });
}

#[test]
fn a_flex_container_groups_only_text_and_blockifies_inline_items() {
    on_gtk(|| {
        let host = element(Kind::View, FLEX);
        let (a, b) = (span("a"), span("b"));
        append(&host, &run("x"));
        append(&host, &run("y"));
        append(&host, &a);
        append(&host, &b);
        assert_eq!(shape(&host), ["\"xy\"", "Text", "Text"]);
        assert_eq!(a.style().u8(StyleKeys::DISPLAY), BLOCK.0);
        set_display(&host, BLOCK);
        assert_eq!(shape(&host), ["\"xyab\""]);
        assert_eq!(a.style().u8(StyleKeys::DISPLAY_MODE), INLINE.1);
        set_display(&host, FLEX);
        assert_eq!(shape(&host), ["\"xy\"", "Text", "Text"]);
    });
}

#[test]
fn a_flex_text_element_itemizes_only_with_an_element_inside() {
    on_gtk(|| {
        for kind in [Kind::Text, Kind::Button] {
            let host = element(kind, FLEX);
            append(&host, &run("Save"));
            assert!(shape(&host).is_empty());
            assert_eq!(crate::text::content(&host), "Save");
            let icon = element(Kind::View, BLOCK);
            insert(&host, icon.upcast_ref(), 0);
            assert_eq!(shape(&host), ["View", "\"Save\""]);
            assert_eq!(crate::text::content(&host), "");
            set_display(&host, INLINE_BLOCK);
            assert_eq!(shape(&host), ["View"]);
            assert_eq!(crate::text::content(&host), "Save");
            set_display(&host, FLEX);
            assert_eq!(shape(&host), ["View", "\"Save\""]);
            take(&host, &icon);
            assert!(shape(&host).is_empty());
            assert_eq!(crate::text::content(&host), "Save");
        }
    });
}

#[test]
fn children_keep_author_order() {
    on_gtk(|| {
        let host = element(Kind::View, FLEX);
        let kinds = [Kind::View, Kind::Image, Kind::Li];
        let els: Vec<Element> = kinds.iter().map(|&k| element(k, BLOCK)).collect();
        els.iter().for_each(|el| append(&host, el));
        assert_eq!(shape(&host), ["View", "Image", "Li"]);
        insert(&host, els[2].upcast_ref(), 0);
        assert_eq!(shape(&host), ["Li", "View", "Image"]);
        take(&host, &els[2]);
        append(&host, &els[2]);
        assert_eq!(shape(&host), ["View", "Image", "Li"]);
        insert(&host, run("x").upcast_ref(), 1);
        assert_eq!(shape(&host), ["View", "\"x\"", "Image", "Li"]);
    });
}

#[test]
fn moving_a_child_takes_it_from_its_old_container() {
    on_gtk(|| {
        let (from, to) = (element(Kind::View, BLOCK), element(Kind::Text, INLINE));
        let (text, icon, label) = (run("a"), element(Kind::View, INLINE_BLOCK), span("b"));
        append(&from, &text);
        append(&from, &icon);
        append(&from, &label);
        assert_eq!(shape(&from), ["\"ab\""]);
        append(&to, &text);
        append(&to, &icon);
        append(&to, &label);
        assert!(shape(&from).is_empty());
        assert_eq!(shape(&to), ["View"]);
        assert_eq!(crate::text::content(&to), "ab");
    });
}

#[test]
fn foreign_widgets_are_blocks_and_boxes_in_text() {
    on_gtk(|| {
        let host = element(Kind::View, BLOCK);
        let foreign = gtk::Label::new(Some("x"));
        append(&host, &run("a"));
        append(&host, &foreign);
        append(&host, &run("b"));
        assert_eq!(shape(&host), ["\"a\"", "foreign", "\"b\""]);
        let text = element(Kind::Text, INLINE);
        append(&text, &foreign);
        assert_eq!(shape(&host), ["\"ab\""]);
        assert_eq!(shape(&text), ["foreign"]);
    });
}

#[test]
fn clearing_leaves_nothing_behind() {
    on_gtk(|| {
        for kind in [Kind::View, Kind::Text] {
            let host = element(kind, FLEX);
            let (text, icon) = (run("a"), element(Kind::View, BLOCK));
            append(&host, &text);
            append(&host, &icon);
            assert_eq!(shape(&host), ["\"a\"", "View"]);
            clear(&host);
            assert!(shape(&host).is_empty());
            append(&host, &text);
            shape(&host);
            assert!(text.owner().is_some());
        }
    });
}

#[test]
fn anonymous_text_follows_its_containers_text_style() {
    on_gtk(|| {
        let host = element(Kind::View, BLOCK);
        append(&host, &run("a"));
        shape(&host);
        engine::style_mut(&host.node())[StyleKeys::FONT_COLOR as usize] = 9;
        host.style_synced(1 << 50);
        assert_eq!(child(&host, 0).style().u8(StyleKeys::FONT_COLOR), 9);
        crate::content::set_font_family(&host, "monospace");
        assert_eq!(child(&host, 0).text_state().as_ref().unwrap().font_family, "monospace");
    });
}

#[test]
fn a_compute_applies_pending_children() {
    on_gtk(|| {
        let host = element(Kind::View, BLOCK);
        append(&host, &run("hello"));
        host.compute(AvailableSpace::Definite(300.0), AvailableSpace::MaxContent);
        assert!(host.layout_size().1 > 0.0);
        assert_eq!(shape(&host), ["\"hello\""]);
    });
}

#[test]
fn blocks_beside_a_button_keep_their_border() {
    on_gtk(|| {
        let style = |el: &Element, block: &std::ffi::CStr| {
            let widget = gtk::glib::translate::ToGlibPtr::to_glib_none(el.upcast_ref::<gtk::Widget>()).0;
            unsafe { crate::ffi::mason_gtk_css_apply_declarations(widget, block.as_ptr(), 10.0, 20.0) };
        };
        let root = element(Kind::View, BLOCK);
        let first = element(Kind::View, BLOCK);
        append(&first, &run("first"));
        append(&root, &first);
        let button = element(Kind::Button, INLINE_BLOCK);
        append(&button, &run("go"));
        append(&root, &button);
        let last = element(Kind::View, BLOCK);
        append(&last, &run("last"));
        append(&root, &last);
        for el in [&first, &last] {
            style(el, c"margin:6px;padding:8px;border:1px solid red");
        }
        for _ in 0..2 {
            root.compute(AvailableSpace::Definite(300.0), AvailableSpace::MaxContent);
            for el in [&first, &last] {
                assert_eq!(engine::layout(el.node().id()).border.top, 1.0);
            }
            button.invalidate_layout();
        }
    });
}

#[test]
fn a_box_in_a_text_is_as_wide_as_its_content() {
    on_gtk(|| {
        let host = element(Kind::View, BLOCK);
        let icon = element(Kind::View, INLINE_BLOCK);
        append(&icon, &run("box"));
        append(&host, &run("a "));
        append(&host, &icon);
        append(&host, &run(" end"));
        flush();
        let space = |v| AvailableSpace::Definite(v);
        host.compute(space(600.0), space(300.0));
        let (width, height) = icon.layout_size();
        assert!(width > 0.0 && width < 100.0, "{width}");
        assert_eq!(host.layout_size().1, height);
    });
}

#[test]
fn margins_of_inline_text_make_room_in_the_line() {
    on_gtk(|| {
        let size = |css: &std::ffi::CStr| {
            let host = element(Kind::View, INLINE_BLOCK);
            let widget = gtk::glib::translate::ToGlibPtr::to_glib_none(host.upcast_ref::<gtk::Widget>()).0;
            unsafe { crate::ffi::mason_gtk_css_apply_declarations(widget, c"line-height:20px".as_ptr(), 10.0, 20.0) };
            let word = span("two");
            append(&host, &run("one "));
            append(&host, &word);
            append(&host, &run(" three"));
            let widget = gtk::glib::translate::ToGlibPtr::to_glib_none(word.upcast_ref::<gtk::Widget>()).0;
            unsafe { crate::ffi::mason_gtk_css_apply_declarations(widget, css.as_ptr(), 10.0, 20.0) };
            host.compute(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
            assert_eq!(shape(&host).len(), 1);
            host.layout_size()
        };
        let plain = size(c"");
        for (css, room) in [
            (c"margin-left:10px", 10.0),
            (c"margin-right:calc(5% + 10px)", 10.0),
            (c"margin:5px 20px 5px 10px", 30.0),
            (c"margin-left:-4px", -4.0),
        ] {
            let (width, height) = size(css);
            let grown = width - plain.0;
            assert_eq!(height, plain.1);
            assert!((grown - room).abs() <= 1.0, "{css:?} adds {grown}");
        }
    });
}

#[test]
fn listeners_follow_an_element_into_the_text_that_draws_it() {
    let count = |el: &Element| el.observe_controllers().n_items();
    on_gtk(move || {
        let link = span("link");
        events::add_listener(&link, "click");
        let own = count(&link);
        let host = element(Kind::Text, BLOCK);
        let bare = count(&host);
        let bold = element(Kind::Text, INLINE);
        append(&bold, &link);
        append(&host, &bold);
        flush();
        assert_eq!([count(&host), count(&bold)], [bare + 1, count(&span("other"))]);
        assert_eq!(count(&link), own - 1);
        take(&bold, &link);
        flush();
        assert_eq!([count(&host), count(&link)], [bare, own]);
    });
}
