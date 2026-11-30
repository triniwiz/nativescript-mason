use mason_core::*;

// A block text element's UA margins are em of its own font size, so they follow
// the font size it inherits or sets, at layout time.

const BLOCK_START: usize = 0;
const BLOCK_END: usize = 2;

fn node(mason: &mut Mason, apply: impl FnOnce(&mut mason_core::style::Style)) -> Id {
    let node = mason.create_node();
    let id = node.id();
    std::mem::forget(node);
    mason.with_style_mut(id, |s| {
        s.set_display(Display::Block);
        apply(s);
    });
    id
}

/// A root > parent > heading chain; the heading has 0.83em block margins and a
/// 20px-tall box, `scale` device px per CSS px.
fn heading(
    scale: f32,
    parent_font: Option<(f32, bool)>,
    heading_font: Option<(f32, bool)>,
) -> (Mason, Id) {
    let mut mason = Mason::new();
    let root = node(&mut mason, |s| {
        s.set_size(Size {
            width: Dimension::length(400.0),
            height: Dimension::auto(),
        })
    });
    let parent = node(&mut mason, |s| {
        if let Some((v, percent)) = parent_font {
            s.set_font_size(v, percent);
        }
    });
    let h = node(&mut mason, |s| {
        if let Some((v, percent)) = heading_font {
            s.set_font_size(v, percent);
        }
        s.set_size(Size {
            width: Dimension::auto(),
            height: Dimension::length(20.0),
        });
        s.set_logical_margin_em(BLOCK_START, 0.83, scale);
        s.set_logical_margin_em(BLOCK_END, 0.83, scale);
    });
    mason.append_node(root, &[parent]);
    mason.append_node(parent, &[h]);
    mason.compute_wh(root, 400.0, f32::NAN);
    (mason, h)
}

fn block_margins(mason: &Mason, id: Id) -> (f32, f32) {
    let l = mason.layout_raw(id);
    (l.margin.top, l.margin.bottom)
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn em_margin_defaults_to_the_16px_font_size() {
    let (mason, h) = heading(1.0, None, None);
    let (top, bottom) = block_margins(&mason, h);
    assert!(close(top, 13.28) && close(bottom, 13.28), "{top} {bottom}");
}

#[test]
fn em_margin_follows_the_nodes_own_percentage_of_an_inherited_size() {
    // An h2: 150% of a 20px parent is 30px, so 0.83em is 24.9px.
    let (mason, h) = heading(1.0, Some((20.0, false)), Some((150.0, true)));
    let (top, _) = block_margins(&mason, h);
    assert!(close(top, 24.9), "{top}");
}

#[test]
fn em_margin_compounds_percentages_up_the_tree() {
    // 150% of 200% of the 16px default is 48px.
    let (mason, h) = heading(1.0, Some((200.0, true)), Some((150.0, true)));
    let (top, _) = block_margins(&mason, h);
    assert!(close(top, 0.83 * 48.0), "{top}");
}

#[test]
fn em_margin_uses_an_absolute_size_on_the_node() {
    let (mason, h) = heading(1.0, Some((20.0, false)), Some((12.0, false)));
    let (top, _) = block_margins(&mason, h);
    assert!(close(top, 0.83 * 12.0), "{top}");
}

#[test]
fn em_margin_is_in_device_px() {
    let (mason, h) = heading(3.0, Some((20.0, false)), None);
    let (top, _) = block_margins(&mason, h);
    assert!(close(top, 0.83 * 20.0 * 3.0), "{top}");
}

#[test]
fn a_later_margin_replaces_the_em_margin() {
    let mut mason = Mason::new();
    let root = node(&mut mason, |s| {
        s.set_size(Size {
            width: Dimension::length(400.0),
            height: Dimension::auto(),
        });
        s.set_font_size(20.0, false);
    });
    let h = node(&mut mason, |s| {
        s.set_size(Size {
            width: Dimension::auto(),
            height: Dimension::length(20.0),
        });
        s.set_logical_margin_em(BLOCK_START, 0.83, 1.0);
        s.set_logical_margin(BLOCK_START, LengthPercentageAuto::length(0.0));
    });
    mason.append_node(root, &[h]);
    mason.compute_wh(root, 400.0, f32::NAN);
    let (top, _) = block_margins(&mason, h);
    assert_eq!(top, 0.0);
}
