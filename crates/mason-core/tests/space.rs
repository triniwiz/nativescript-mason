use mason_core::css::box_values::BoxBasis;
use mason_core::css::declarations::apply_block;
use mason_core::css::filter::LengthBasis;
use mason_core::css::transform::{affine, parse_transform};
use mason_core::style::StyleKeys;
use mason_core::*;

const LENGTHS: LengthBasis = LengthBasis {
    em: 16.0,
    rem: 16.0,
    viewport: (0.0, 0.0),
};
/// Layout pixels in a CSS px.
const SCALE: f32 = 2.0;

type Matrix = [f32; 9];

struct Page {
    mason: Mason,
    root: NodeRef,
    nodes: Vec<(NodeRef, String, usize)>,
}

impl Page {
    fn new(boxes: &[(usize, &str)]) -> Self {
        let mut mason = Mason::new();
        let root = mason.create_node();
        let mut page = Page {
            mason,
            root,
            nodes: vec![],
        };
        let id = page.root.id();
        page.style(id, "width:300px");
        for (depth, css) in boxes {
            let node = page.mason.create_node();
            page.style(node.id(), css);
            let parent = match depth {
                0 => id,
                _ => {
                    let at = page.nodes.iter().rposition(|n| n.2 == depth - 1);
                    page.nodes[at.unwrap()].0.id()
                }
            };
            page.mason.append_node(parent, &[node.id()]);
            page.nodes.push((node, css.to_string(), *depth));
        }
        page.mason.compute_wh(id, -2.0, -2.0);
        page
    }

    fn style(&mut self, id: Id, css: &str) {
        let basis = BoxBasis {
            lengths: LENGTHS,
            scale: SCALE,
        };
        self.mason.with_style_mut(id, |style| {
            apply_block(css, &basis, 0, style.data_mut());
        });
        if let Some(value) = transform_of(css) {
            self.mason.set_transform(id, value, LENGTHS, SCALE);
        }
    }

    fn placed(&self, index: usize) -> Option<Placed> {
        self.mason.placed_in_3d(self.nodes[index].0.id())
    }

    fn is_hidden(&self, index: usize) -> bool {
        let mut depth = self.nodes[index].2 + 1;
        (0..=index).rev().any(|at| {
            let is_outer = self.nodes[at].2 < depth;
            depth = depth.min(self.nodes[at].2);
            is_outer && self.placed(at).is_some_and(|p| p.hidden)
        })
    }

    /// How the platform draws the box within its parent.
    fn matrix(&mut self, index: usize) -> Matrix {
        let id = self.nodes[index].0.id();
        let l = self.mason.layout_raw(id);
        let placed = self.placed(index).filter(|p| p.is_3d).map(|p| p.matrix);
        let own = placed.unwrap_or_else(|| {
            let css = &self.nodes[index].1;
            let fns = transform_of(css).and_then(parse_transform).unwrap_or_default();
            let size = (l.size.width / SCALE, l.size.height / SCALE);
            let [a, b, c, d, e, f] = affine(&fns, &LENGTHS, size);
            let (x, y) = self.origin(id, l.size.width, l.size.height);
            let (e, f) = (e * SCALE, f * SCALE);
            [
                a, c, e + x - a * x - c * y, b, d, f + y - b * x - d * y, 0.0, 0.0, 1.0,
            ]
        });
        multiply(
            &[1.0, 0.0, l.location.x, 0.0, 1.0, l.location.y, 0.0, 0.0, 1.0],
            &own,
        )
    }

    fn origin(&mut self, id: Id, w: f32, h: f32) -> (f32, f32) {
        let mut origin = (0.0, 0.0);
        self.mason.with_style_mut(id, |style| {
            let data = style.data();
            let side = |kind: StyleKeys, value: StyleKeys, size: f32| {
                let at = value as usize;
                let value = f32::from_le_bytes(data[at..at + 4].try_into().unwrap());
                match data[kind as usize] {
                    _ if data[StyleKeys::TRANSFORM_ORIGIN_STATE as usize] == 0 => size / 2.0,
                    1 => size * value / 100.0,
                    _ => value,
                }
            };
            origin = (
                side(StyleKeys::TRANSFORM_ORIGIN_X_TYPE, StyleKeys::TRANSFORM_ORIGIN_X_VALUE, w),
                side(StyleKeys::TRANSFORM_ORIGIN_Y_TYPE, StyleKeys::TRANSFORM_ORIGIN_Y_VALUE, h),
            );
        });
        origin
    }

    fn rects(&mut self) -> Vec<[f32; 4]> {
        let mut path: Vec<Matrix> = vec![];
        (0..self.nodes.len())
            .map(|index| {
                path.truncate(self.nodes[index].2);
                let mut m = self.matrix(index);
                if let Some(outer) = path.last() {
                    m = multiply(outer, &m);
                }
                path.push(m);
                let size = self.mason.layout_raw(self.nodes[index].0.id()).size;
                let points = [(0., 0.), (size.width, 0.), (0., size.height), (size.width, size.height)]
                    .map(|(x, y)| {
                        let w = m[6] * x + m[7] * y + m[8];
                        let point = |i: usize| (m[i] * x + m[i + 1] * y + m[i + 2]) / w / SCALE;
                        (point(0), point(3))
                    });
                let low = points.iter().fold((f32::MAX, f32::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
                let high = points.iter().fold((f32::MIN, f32::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
                [low.0, low.1, high.0 - low.0, high.1 - low.1]
            })
            .collect()
    }
}

fn transform_of(css: &str) -> Option<&str> {
    css.split(';').find_map(|d| d.strip_prefix("transform:"))
}

fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|i| (0..3).map(|k| a[i / 3 * 3 + k] * b[k * 3 + i % 3]).sum())
}

#[test]
fn boxes_in_3d_match_browsers() {
    let mut pages: Vec<(&str, Vec<(usize, &str, &str)>)> = vec![];
    for line in include_str!("data/space_pages.txt").lines().skip(2) {
        if let Some(name) = line.strip_prefix("# ") {
            pages.push((name, vec![]));
            continue;
        }
        if line.is_empty() {
            continue;
        }
        let (css, rect) = line.split_once(" => ").unwrap();
        pages
            .last_mut()
            .unwrap()
            .1
            .push((css.len() - css.trim_start().len(), css.trim(), rect));
    }
    assert!(!pages.is_empty());
    let mut failures = vec![];
    for (name, boxes) in pages {
        let styles: Vec<_> = boxes.iter().map(|b| (b.0, b.1)).collect();
        let mut page = Page::new(&styles);
        for (index, (rect, (_, css, expected))) in page.rects().iter().zip(&boxes).enumerate() {
            let mut parts = expected.split(' ');
            let numbers: Vec<f32> = parts.by_ref().take(4).map(|v| v.parse().unwrap()).collect();
            if rect.iter().zip(&numbers).any(|(a, b)| (a - b).abs() > 0.1) {
                failures.push(format!("{name}: {css} at {rect:?} not {numbers:?}"));
            }
            let hidden = page.is_hidden(index);
            match expected.rsplit(' ').next() {
                Some("seen") if hidden => failures.push(format!("{name}: {css} is hidden")),
                Some("hidden") if !hidden => failures.push(format!("{name}: {css} shows")),
                _ => {}
            }
        }
    }
    assert!(failures.is_empty(), "{}\n{}", failures.len(), failures.join("\n"));
}

const FACE: &str = "position:absolute;left:0;top:0;width:100px;height:100px;transform:";

fn cube(turn: &str, extra: &str) -> Page {
    let cube = format!("width:100px;height:100px;transform-style:preserve-3d;transform:{turn};{extra}");
    let faces = [
        "translateZ(50px)",
        "rotateY(90deg) translateZ(50px)",
        "rotateY(180deg) translateZ(50px)",
        "rotateY(-90deg) translateZ(50px)",
        "rotateX(90deg) translateZ(50px)",
        "rotateX(-90deg) translateZ(50px)",
    ]
    .map(|t| format!("{FACE}{t};backface-visibility:hidden"));
    let mut boxes = vec![(0, "width:100px;perspective:400px"), (1, cube.as_str())];
    boxes.extend(faces.iter().map(|f| (2, f.as_str())));
    Page::new(&boxes)
}

fn shown_faces(page: &Page) -> Vec<usize> {
    let mut faces: Vec<(usize, Placed)> = (2..8)
        .map(|i| (i - 2, page.placed(i).unwrap()))
        .filter(|(_, p)| !p.hidden)
        .collect();
    faces.sort_by(|a, b| b.1.depth.unwrap().total_cmp(&a.1.depth.unwrap()));
    faces.iter().map(|f| f.0).collect()
}

#[test]
fn a_cube_shows_its_front_nearest_first() {
    assert_eq!(shown_faces(&cube("rotateX(0deg)", "")), [0]);
    assert_eq!(shown_faces(&cube("rotateX(-20deg) rotateY(-30deg)", "")), [0, 1, 4]);
    assert_eq!(shown_faces(&cube("rotateX(-20deg) rotateY(150deg)", "")), [2, 3, 4]);
}

#[test]
fn a_space_seen_edge_on_keeps_its_children() {
    for turn in ["rotateY(90deg)", "rotateX(90deg)", "rotateX(90deg) rotateY(90deg)"] {
        let mut page = cube(turn, "");
        let front = shown_faces(&page)[0];
        let rect = page.rects()[front + 2];
        // Fifty nearer to an eye at 400.
        let size = 100.0 * 400.0 / 350.0;
        for (actual, expected) in rect.iter().zip([50.0 - size / 2.0, 50.0 - size / 2.0, size, size]) {
            assert!((actual - expected).abs() < 0.5, "{turn}: {rect:?}");
        }
    }
}

#[test]
fn what_clips_flattens_its_children() {
    let page = cube("rotateY(30deg)", "overflow:hidden");
    assert!(page.placed(2).unwrap().depth.is_none());
    // The side faces are lines within the flat box.
    assert!(page.placed(3).unwrap().hidden);
}

#[test]
fn boxes_with_a_transform_or_a_3d_space_hold_absolute_ones() {
    for style in ["perspective:400px", "transform-style:preserve-3d", "position:relative"] {
        let outer = format!("width:100px;height:100px;{style}");
        let page = Page::new(&[
            (0, "width:200px;height:50px"),
            (0, &outer),
            (1, "position:absolute;right:0;bottom:0;width:10px;height:10px"),
        ]);
        let l = page.mason.layout_raw(page.nodes[2].0.id()).location;
        assert_eq!((l.x, l.y), (90.0 * SCALE, 90.0 * SCALE), "{style}");
    }
}

#[test]
fn a_page_without_3d_has_nothing_to_place() {
    let page = Page::new(&[
        (0, "width:10px;height:10px;perspective:400px"),
        (1, "width:10px;height:10px;transform:rotate(20deg)"),
    ]);
    assert_eq!(page.placed(0), None);
    assert_eq!(page.placed(1), None);
}
