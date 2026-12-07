use mason_core::css::background::{BackgroundStyle, BgProperty};
use mason_core::css::buffer::encode_background;
use mason_core::css::color::parse_color_str;
use std::time::Instant;

const CORPUS: [&str; 5] = [
    "#336699",
    "linear-gradient(to right, red, blue)",
    "url(a.png) no-repeat right 10px top / 50% auto, url(b.png) repeat-x center, #fff",
    "repeating-radial-gradient(circle 20px at 25% 75%, red 0 10px, 30%, blue 40px)",
    "conic-gradient(from 45deg at 30% 40% in oklch longer hue, red, yellow 90deg, blue 0.5turn, red)",
];

fn time(n: u32, mut f: impl FnMut(u32)) -> f64 {
    let start = Instant::now();
    for i in 0..n {
        f(i);
    }
    start.elapsed().as_nanos() as f64 / n as f64
}

#[test]
#[ignore]
fn bench_background_parse() {
    let n = 200_000;
    println!("{:>8.0} ns  bare parse_color_str", time(n, |_| {
        std::hint::black_box(parse_color_str(std::hint::black_box("#336699")));
    }));
    for css in CORPUS {
        let mut bg = BackgroundStyle::default();
        let parse = time(n, |_| {
            std::hint::black_box(bg.set(BgProperty::Shorthand, std::hint::black_box(css)).unwrap());
        });
        let color = bg.set(BgProperty::Shorthand, css).unwrap();
        let encode = time(n, |i| {
            std::hint::black_box(encode_background(&bg, i, color));
        });
        println!("{parse:>8.0} ns parse  {encode:>6.0} ns encode  {css}");
    }
}
