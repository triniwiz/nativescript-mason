use mason_core::css::box_values::BoxBasis;
use mason_core::css::declarations::apply_block;
use mason_core::css::filter::LengthBasis;
use mason_core::style::{StyleKeys, VerticalAlign, VerticalAlignValue};
use mason_core::*;

struct Page {
    name: &'static str,
    /// Each box's depth, style and expected rect.
    boxes: Vec<(usize, &'static str, Vec<f32>)>,
}

fn pages() -> Vec<Page> {
    let mut pages: Vec<Page> = vec![];
    for line in include_str!("data/table_pages.txt").lines().skip(2) {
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
                "vertical-align" => style.set_vertical_align(VerticalAlignValue {
                    align: match value {
                        "top" => VerticalAlign::Top,
                        "middle" => VerticalAlign::Middle,
                        "bottom" => VerticalAlign::Bottom,
                        _ => VerticalAlign::Baseline,
                    },
                    offset: 0.0,
                    is_percent: false,
                }),
                "-colspan" => {
                    style.data_mut()[StyleKeys::COL_SPAN as usize] = value.parse().unwrap()
                }
                "-rowspan" => {
                    style.data_mut()[StyleKeys::ROW_SPAN as usize] = value.parse().unwrap()
                }
                _ => {}
            }
        }
    });
}

/// The boxes of a page, then the block 400px wide around them.
fn build(mason: &mut Mason, page: &Page, changed: Option<(usize, &str)>) -> Vec<NodeRef> {
    let mut nodes: Vec<NodeRef> = vec![];
    let mut path: Vec<Id> = vec![];
    let is_rtl = page.boxes[0].1.contains("rtl");
    for (index, (depth, css, _)) in page.boxes.iter().enumerate() {
        let node = mason.create_node();
        set_style(mason, node.id(), css);
        if is_rtl {
            set_style(mason, node.id(), "direction:rtl");
        }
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
    let outer = mason.create_node();
    set_style(mason, outer.id(), "width:400px");
    mason.append_node(outer.id(), &[nodes[0].id()]);
    nodes.push(outer);
    nodes
}

fn rects(mason: &mut Mason, nodes: &[NodeRef]) -> Vec<[f32; 4]> {
    let (outer, boxes) = nodes.split_last().unwrap();
    mason.compute_wh(outer.id(), -2.0, -2.0);
    boxes
        .iter()
        .map(|node| {
            let l = mason.layout_raw(node.id());
            [l.location.x, l.location.y, l.size.width, l.size.height]
        })
        .collect()
}

/// Browsers draw shared borders themselves, so their cells have another size. What is in the
/// cells is in the same place in the row.
fn leave_cells_out(page: &Page, rects: &mut [[f32; 4]]) {
    if !page.boxes[0].1.contains("collapse") {
        return;
    }
    let mut cell: Option<(usize, [f32; 4])> = None;
    for (rect, (depth, css, _)) in rects.iter_mut().zip(&page.boxes) {
        if css.contains("table-cell") {
            cell = Some((*depth, *rect));
            *rect = [0.0; 4];
        } else if let Some((at, inner)) = cell.filter(|(at, _)| depth > at) {
            if *depth == at + 1 {
                rect[0] += inner[0];
                rect[1] += inner[1];
            }
        }
    }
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
fn tables_match_browsers() {
    for page in pages() {
        let mut mason = Mason::new();
        let nodes = build(&mut mason, &page, None);
        let mut actual = rects(&mut mason, &nodes);
        leave_cells_out(&page, &mut actual);
        for (rect, (_, css, expected)) in actual.iter().zip(&page.boxes) {
            assert_close(page.name, css, rect, expected);
        }
    }
}

#[test]
fn changing_a_part_lays_out_like_a_new_page() {
    const CHANGES: [&str; 4] = [
        "height:71px; width:33px; padding:2px 3px 4px 5px",
        "vertical-align:bottom",
        "display:none",
        "display:block",
    ];
    for page in pages() {
        for index in 0..page.boxes.len() {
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
            for (i, (a, e)) in actual.iter().zip(&expected).enumerate() {
                if i <= index || i > index + hidden {
                    let name = format!("{}, box {index} with {change}", page.name);
                    assert_close(&name, page.boxes[i].1, a, e);
                }
            }
        }
    }
}

#[test]
fn head_cells_stick_within_the_table() {
    let mut mason = Mason::new();
    let m = &mut mason;
    let mut add = |parent: Option<&NodeRef>, css: &str| {
        let node = m.create_node();
        set_style(m, node.id(), css);
        if let Some(parent) = parent {
            m.append(parent.id(), node.id());
        }
        node
    };
    let scroller = add(None, "width:200px; height:100px; overflow:auto");
    let table = add(Some(&scroller), "display:table; width:100%");
    let head = add(Some(&table), "display:table-header-group");
    let head_row = add(Some(&head), "display:table-row");
    let cell = "display:table-cell; height:20px";
    let sticky = add(
        Some(&head_row),
        "display:table-cell; height:20px; position:sticky; top:0px",
    );
    let body = add(Some(&table), "display:table-row-group");
    let mut kept = vec![];
    for _ in 0..10 {
        let row = add(Some(&body), "display:table-row");
        kept.push(add(Some(&row), cell));
        kept.push(row);
    }
    let after = add(Some(&scroller), "height:300px");
    m.compute_wh(scroller.id(), 200.0, 100.0);
    let seen = |offset: f32| {
        let scroll = StickyScroll {
            origin: (0.0, 0.0),
            offset: (0.0, offset),
            port: None,
        };
        m.sticky_shift(sticky.id(), scroller.id(), scroll).1 - offset
    };
    assert_eq!([0.0, 50.0, 150.0, 210.0].map(seen), [0.0, 0.0, 0.0, -10.0]);
    drop((kept, after));
}

#[test]
fn backgrounds_go_behind_the_cells() {
    let mut mason = Mason::new();
    let m = &mut mason;
    let mut add = |parent: Option<&NodeRef>, css: &str| {
        let node = m.create_node();
        set_style(m, node.id(), css);
        if let Some(parent) = parent {
            m.append(parent.id(), node.id());
        }
        node
    };
    let table = add(None, "display:table; border-spacing:10px");
    let column = add(Some(&table), "display:table-column");
    let group = add(Some(&table), "display:table-row-group");
    let first = add(Some(&group), "display:table-row");
    let cell = "display:table-cell; width:20px; height:20px";
    add(Some(&first), &format!("{cell}; -rowspan:2"));
    add(Some(&first), cell);
    let second = add(Some(&group), "display:table-row");
    add(Some(&second), cell);
    m.compute_wh(table.id(), -2.0, -2.0);

    assert_eq!(m.table_backdrop(table.id()), None);
    let tall = [0.0, 0.0, 20.0, 50.0];
    let corner = [30.0, 0.0, 20.0, 20.0];
    assert_eq!(m.table_backdrop(first.id()), Some(vec![tall, corner]));
    assert_eq!(m.table_backdrop(second.id()), Some(vec![corner]));
    let mut all = m.table_backdrop(group.id()).unwrap();
    all.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(all, vec![tall, corner, [30.0, 30.0, 20.0, 20.0]]);
    assert_eq!(m.table_backdrop(column.id()), Some(vec![tall]));
    set_style(m, table.id(), "border-collapse:collapse");
    assert_eq!(m.table_backdrop(first.id()), None);
}
