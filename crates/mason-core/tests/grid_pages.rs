use mason_core::css::box_values::BoxBasis;
use mason_core::css::declarations::apply_block;
use mason_core::css::filter::LengthBasis;
use mason_core::style::WritingMode;
use mason_core::*;

struct Page {
    name: &'static str,
    /// Each box's depth, style and expected rect.
    boxes: Vec<(usize, &'static str, Vec<f32>)>,
}

fn pages() -> Vec<Page> {
    let mut pages: Vec<Page> = vec![];
    for line in include_str!("data/grid_pages.txt").lines().skip(1) {
        if let Some(name) = line.strip_prefix("# ") {
            pages.push(Page {
                name,
                boxes: vec![],
            });
            continue;
        }
        let (style, rect) = line.split_once(" => ").unwrap();
        let rect = rect.split(' ').map(|v| v.parse().unwrap()).collect();
        let depth = style.len() - style.trim_start().len();
        pages
            .last_mut()
            .unwrap()
            .boxes
            .push((depth, style.trim(), rect));
    }
    pages
}

fn set_style(mason: &mut Mason, id: Id, css: &str) {
    let basis = BoxBasis {
        lengths: LengthBasis {
            em: 16.0,
            rem: 16.0,
            viewport: (0.0, 0.0),
        },
        scale: 1.0,
    };
    mason.with_style_mut(id, |style| {
        apply_block(css, &basis, 0, style.data_mut());
        for (key, value) in css.split(';').filter_map(|d| d.split_once(':')) {
            let value = value.trim();
            match key.trim() {
                "grid-template-columns" => style.set_grid_template_columns_css(value),
                "grid-template-rows" => style.set_grid_template_rows_css(value),
                "grid-template-areas" => style.set_grid_template_areas_css(value),
                "grid-column" => style.set_grid_column_css(value),
                "grid-row" => style.set_grid_row_css(value),
                "writing-mode" if value == "vertical-rl" => {
                    style.set_writing_mode(WritingMode::VerticalRl)
                }
                "writing-mode" => style.set_writing_mode(WritingMode::VerticalLr),
                _ => {}
            }
        }
    });
}

fn build(mason: &mut Mason, page: &Page, changed: Option<(usize, &str)>) -> Vec<NodeRef> {
    let mut nodes: Vec<NodeRef> = vec![];
    let mut path: Vec<Id> = vec![];
    for (index, (depth, css, _)) in page.boxes.iter().enumerate() {
        let node = mason.create_node();
        set_style(mason, node.id(), css);
        if let Some((_, extra)) = changed.filter(|(at, _)| *at == index) {
            set_style(mason, node.id(), extra);
        }
        path.truncate(*depth);
        if let Some(&parent) = path.last() {
            mason.append_node(parent, &[node.id()]);
        }
        path.push(node.id());
        nodes.push(node);
    }
    nodes
}

/// The rect of each box, laid out in as much space as it wants.
fn rects(mason: &mut Mason, nodes: &[NodeRef]) -> Vec<[f32; 4]> {
    mason.compute_wh(nodes[0].id(), -2.0, -2.0);
    nodes
        .iter()
        .map(|node| {
            let l = mason.layout_raw(node.id());
            [l.location.x, l.location.y, l.size.width, l.size.height]
        })
        .collect()
}

fn assert_close(name: &str, css: &str, actual: &[f32], expected: &[f32]) {
    let is_close = actual
        .iter()
        .zip(expected)
        .all(|(a, b)| (a - b).abs() < 0.3);
    assert!(
        is_close,
        "{name}: `{css}` is at {actual:?}, not {expected:?}"
    );
}

#[test]
fn grids_match_browsers() {
    for page in pages() {
        let mut mason = Mason::new();
        let nodes = build(&mut mason, &page, None);
        for (rect, (_, css, expected)) in rects(&mut mason, &nodes).iter().zip(&page.boxes) {
            assert_close(page.name, css, rect, expected);
        }
    }
}

#[test]
fn changing_an_item_lays_out_like_a_new_page() {
    const CHANGES: [&str; 3] = [
        "height:71px; width:33px; padding:2px 3px 4px 5px",
        "display:grid; grid-template-columns:subgrid; grid-template-rows:none; column-gap:3px",
        "display:none",
    ];
    for page in pages() {
        for index in 1..page.boxes.len() {
            let change = CHANGES[index % CHANGES.len()];
            let mut mason = Mason::new();
            let nodes = build(&mut mason, &page, None);
            rects(&mut mason, &nodes);
            set_style(&mut mason, nodes[index].id(), change);
            let actual = rects(&mut mason, &nodes);

            let mut fresh = Mason::new();
            let nodes = build(&mut fresh, &page, Some((index, change)));
            let expected = rects(&mut fresh, &nodes);
            // Boxes in a hidden one keep their old layout.
            let hidden = page.boxes[index + 1..]
                .iter()
                .take_while(|b| b.0 > page.boxes[index].0 && change == "display:none")
                .count();
            let is_shown = |at: &usize| *at <= index || *at > index + hidden;
            for at in (0..actual.len()).filter(is_shown) {
                let (a, b) = (&actual[at], &expected[at]);
                assert_close(page.name, page.boxes[index].1, a, b);
            }
        }
    }
}
