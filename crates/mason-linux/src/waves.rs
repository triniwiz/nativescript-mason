//! Wavy underlines: Pango has none, so marked runs get a wave drawn under them.

use gtk::glib::translate::*;
use gtk::prelude::*;
use gtk::{graphene, pango};

/// Draws a layout with its wavy underlines.
pub fn append_layout(s: &gtk::Snapshot, layout: &pango::Layout, color: &gtk::gdk::RGBA) {
    let waves = wavy_runs(layout);
    if waves.is_empty() {
        s.append_layout(layout, color);
        return;
    }
    let plain = layout.copy();
    if let Some(attrs) = plain.attributes().and_then(|a| a.copy()) {
        let _ = attrs.filter(|a| is_wavy(a));
        plain.set_attributes(Some(&attrs));
    }
    s.append_layout(&plain, color);
    for wave in waves {
        let (r, g, b) = wave.color.map_or(
            (
                color.red() as f64,
                color.green() as f64,
                color.blue() as f64,
            ),
            |c| {
                (
                    c.red() as f64 / 65535.0,
                    c.green() as f64 / 65535.0,
                    c.blue() as f64 / 65535.0,
                )
            },
        );
        let (t, amp) = (wave.thickness, wave.thickness * 1.5);
        let cr = s.append_cairo(&graphene::Rect::new(
            wave.x,
            wave.y - amp - t,
            wave.width,
            2.0 * (amp + t),
        ));
        cr.set_source_rgba(r, g, b, color.alpha() as f64);
        cr.set_line_width(t as f64);
        // A sine with a period of 6 thicknesses, at least 4px.
        let k = std::f32::consts::TAU / (6.0 * t).max(4.0);
        cr.move_to(wave.x as f64, wave.y as f64);
        let mut dx = 0.0f32;
        while dx < wave.width {
            dx = (dx + 0.5).min(wave.width);
            cr.line_to((wave.x + dx) as f64, (wave.y - amp * (k * dx).sin()) as f64);
        }
        let _ = cr.stroke();
    }
}

struct Wave {
    x: f32,
    y: f32,
    width: f32,
    thickness: f32,
    color: Option<pango::Color>,
}

fn is_wavy(attr: &pango::Attribute) -> bool {
    attr.type_() == pango::AttrType::Underline
        && attr
            .downcast_ref::<pango::AttrInt>()
            .is_some_and(|a| a.value() == pango::Underline::Error.into_glib())
}

/// Where each run marked wavy draws its underline, in layout pixels.
fn wavy_runs(layout: &pango::Layout) -> Vec<Wave> {
    let unit = pango::SCALE as f32;
    let mut waves = Vec::new();
    let mut iter = layout.iter();
    loop {
        if let Some(run) = iter.run_readonly() {
            let item = run.item();
            let analysis = item.analysis();
            let attrs = analysis.extra_attrs();
            if attrs.iter().any(is_wavy) {
                let color = attrs
                    .iter()
                    .find(|a| a.type_() == pango::AttrType::UnderlineColor)
                    .and_then(|a| a.downcast_ref::<pango::AttrColor>().map(|c| c.color()));
                let metrics = analysis.font().metrics(None);
                let thickness = (metrics.underline_thickness() as f32 / unit).max(1.0);
                let (_, logical) = iter.run_extents();
                // The wave's top on the underline's.
                waves.push(Wave {
                    x: logical.x() as f32 / unit,
                    y: (iter.baseline() - metrics.underline_position()) as f32 / unit
                        + thickness * 1.5,
                    width: logical.width() as f32 / unit,
                    thickness,
                    color,
                });
            }
        }
        if !iter.next_run() {
            break;
        }
    }
    waves
}
