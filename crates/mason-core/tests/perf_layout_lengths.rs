// A/B bench: layout of px/% lengths, node creation and declaration parsing.
//   cargo test --release --test perf_layout_lengths -- --ignored --nocapture --test-threads=1
use mason_core::css::box_values::BoxBasis;
use mason_core::css::declarations::apply_block;
use mason_core::css::filter::LengthBasis;
use mason_core::*;
use std::time::Instant;
use taffy::geometry::{Rect, Size};
use taffy::style::{Dimension, Display, FlexDirection, FlexWrap, LengthPercentage, LengthPercentageAuto, Position};

const BASIS: BoxBasis = BoxBasis {
    lengths: LengthBasis { em: 16.0, rem: 16.0, viewport: (400.0, 800.0) },
    scale: 1.0,
};
const ROUNDS: usize = 9;

fn best(label: &str, mut f: impl FnMut() -> u128) {
    let mut times: Vec<u128> = (0..ROUNDS).map(|_| f()).collect();
    times.sort();
    println!("BENCH {label}: best {} us, median {} us", times[0], times[ROUNDS / 2]);
}

fn rect_lpa(v: f32, pct: bool) -> Rect<LengthPercentageAuto> {
    let x = if pct { LengthPercentageAuto::percent(v) } else { LengthPercentageAuto::length(v) };
    Rect { left: x, right: x, top: x, bottom: x }
}

fn rect_lp(v: f32) -> Rect<LengthPercentage> {
    let x = LengthPercentage::length(v);
    Rect { left: x, right: x, top: x, bottom: x }
}

/// Rows of cards: flex wrap, % widths, px paddings and margins, and an absolute badge per card.
fn build(mason: &mut Mason, cards: usize) -> (Id, Vec<NodeRef>) {
    let mut keep = Vec::new();
    let root = mason.create_node();
    let root_id = root.id();
    mason.with_style_mut(root_id, |s| {
        s.set_display(Display::Flex);
        s.set_flex_direction(FlexDirection::Row);
        s.set_flex_wrap(FlexWrap::Wrap);
        s.set_padding(rect_lp(8.0));
    });
    keep.push(root);
    for i in 0..cards {
        let card = mason.create_node();
        let card_id = card.id();
        mason.with_style_mut(card_id, |s| {
            s.set_display(Display::Flex);
            s.set_flex_direction(FlexDirection::Column);
            s.set_position(Position::Relative);
            s.set_size(Size { width: Dimension::percent(0.25), height: Dimension::auto() });
            s.set_min_size(Size { width: Dimension::length(40.0), height: Dimension::length(20.0) });
            s.set_max_size(Size { width: Dimension::percent(0.5), height: Dimension::auto() });
            s.set_margin(rect_lpa(4.0, false));
            s.set_padding(rect_lp(6.0));
        });
        mason.add_child(root_id, card_id);
        for j in 0..3 {
            let line = mason.create_node();
            let line_id = line.id();
            mason.with_style_mut(line_id, |s| {
                s.set_display(Display::Block);
                s.set_size(Size { width: Dimension::percent(1.0 - j as f32 * 0.2), height: Dimension::length(12.0 + (i % 5) as f32) });
                s.set_margin(rect_lpa(0.02, true));
            });
            mason.add_child(card_id, line_id);
            keep.push(line);
        }
        let badge = mason.create_node();
        let badge_id = badge.id();
        mason.with_style_mut(badge_id, |s| {
            s.set_position(Position::Absolute);
            s.set_size(Size { width: Dimension::length(10.0), height: Dimension::length(10.0) });
            s.set_inset(Rect {
                left: LengthPercentageAuto::percent(0.9),
                right: LengthPercentageAuto::auto(),
                top: LengthPercentageAuto::length(2.0),
                bottom: LengthPercentageAuto::auto(),
            });
        });
        mason.add_child(card_id, badge_id);
        keep.push(card);
        keep.push(badge);
    }
    (root_id, keep)
}

#[test]
#[ignore]
fn layout_relayout_px_and_percent() {
    let mut mason = Mason::new();
    let (root, _keep) = build(&mut mason, 2000);
    mason.compute_wh(root, 1000.0, 10000.0);
    let mut width = 1000.0;
    best("relayout 2000 cards x20", || {
        let t = Instant::now();
        for _ in 0..20 {
            width = if width == 1000.0 { 1001.0 } else { 1000.0 };
            mason.compute_wh(root, width, 10000.0);
        }
        t.elapsed().as_micros()
    });
}

#[test]
#[ignore]
fn create_and_style_nodes() {
    best("build 2000 cards", || {
        let mut mason = Mason::new();
        let t = Instant::now();
        let (_root, keep) = build(&mut mason, 2000);
        let elapsed = t.elapsed().as_micros();
        drop(keep);
        elapsed
    });
}

#[test]
#[ignore]
fn first_layout() {
    best("build + first layout 2000 cards", || {
        let mut mason = Mason::new();
        let t = Instant::now();
        let (root, keep) = build(&mut mason, 2000);
        mason.compute_wh(root, 1000.0, 10000.0);
        let elapsed = t.elapsed().as_micros();
        drop(keep);
        elapsed
    });
}

#[test]
#[ignore]
fn parse_declarations() {
    let block = "display: flex; width: 50%; height: 20px; margin: 4px 8px; padding: 2px 1rem; left: 10px; top: 5%; \
                 gap: 4px 2%; flex: 1 1 30%; min-width: 0; max-width: 100%; padding-left: 3px; margin-top: auto";
    let mut buf = vec![0u8; mason_core::style::arena::STYLE_BUFFER_SIZE];
    best("apply_block x20000", || {
        let t = Instant::now();
        for _ in 0..20000 {
            std::hint::black_box(apply_block(std::hint::black_box(block), &BASIS, 0, &mut buf));
        }
        t.elapsed().as_micros()
    });
}
