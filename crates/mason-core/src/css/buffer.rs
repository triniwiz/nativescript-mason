use super::background::{
    BackgroundStyle, BgSize, GradientKind, Image, LinearDirection, PosAxis, RadialSize,
};
use super::color::CssColor;
use super::length::Len;
use super::buffer_keys::{color_flag, header, image_kind, layer, radial_size, size, stop, stop_flag, unit};

fn put_u8(buf: &mut [u8], at: usize, v: u8) {
    buf[at] = v;
}

fn put_u32(buf: &mut [u8], at: usize, v: u32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_f32(buf: &mut [u8], at: usize, v: f32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_len(buf: &mut [u8], unit_at: usize, value_at: usize, len: Option<Len>) {
    match len {
        Some(l) => {
            put_u8(buf, unit_at, l.unit as u8);
            put_f32(buf, value_at, l.value);
        }
        None => put_u8(buf, unit_at, unit::ABSENT),
    }
}

fn put_axis(buf: &mut [u8], fraction_at: usize, offset_at: usize, unit_at: usize, axis: &PosAxis) {
    put_f32(buf, fraction_at, axis.fraction);
    put_len(buf, unit_at, offset_at, Some(axis.offset));
}

pub(super) struct LayerSource<'a> {
    pub(super) image: &'a Image,
    pub(super) position: (PosAxis, PosAxis),
    pub(super) size: BgSize,
    pub(super) repeat: (u8, u8),
    pub(super) attachment: u8,
    pub(super) origin: u8,
    pub(super) clip: u8,
    pub(super) blend: u8,
    pub(super) mode: u8,
    pub(super) composite: u8,
}

pub(super) fn encode_layers(version: u32, color: Option<CssColor>, layers: &[LayerSource<'_>]) -> Vec<u8> {
    let stop_count: usize = layers
        .iter()
        .map(|l| match l.image {
            Image::Gradient(g) => g.stops.len(),
            _ => 0,
        })
        .sum();
    let url_bytes: usize = layers
        .iter()
        .map(|l| match l.image {
            Image::Url(u) => u.len(),
            _ => 0,
        })
        .sum();
    let layers_at = header::STRIDE;
    let stops_at = layers_at + layers.len() * layer::STRIDE;
    let urls_at = stops_at + stop_count * stop::STRIDE;
    let mut buf = vec![0u8; urls_at + url_bytes];

    put_u32(&mut buf, header::VERSION, version);
    put_u32(&mut buf, header::LAYER_COUNT, layers.len() as u32);
    put_u32(&mut buf, header::STOP_COUNT, stop_count as u32);
    put_u32(&mut buf, header::URL_BYTES, url_bytes as u32);
    if let Some(c) = color {
        let flags = color_flag::SET | if c == CssColor::CurrentColor { color_flag::CURRENT_COLOR } else { 0 };
        put_u32(&mut buf, header::COLOR, c.argb());
        put_u32(&mut buf, header::COLOR_FLAGS, flags as u32);
    }

    let mut next_stop = 0usize;
    let mut next_url = 0usize;
    for (i, l) in layers.iter().enumerate() {
        let b = &mut buf[layers_at + i * layer::STRIDE..layers_at + (i + 1) * layer::STRIDE];
        put_u8(b, layer::REPEAT_X, l.repeat.0);
        put_u8(b, layer::REPEAT_Y, l.repeat.1);
        put_u8(b, layer::ATTACHMENT, l.attachment);
        put_u8(b, layer::ORIGIN, l.origin);
        put_u8(b, layer::CLIP, l.clip);
        put_u8(b, layer::BLEND, l.blend);
        put_u8(b, layer::MASK_MODE, l.mode);
        put_u8(b, layer::COMPOSITE, l.composite);

        let (kind, w, h) = match l.size {
            BgSize::Auto => (size::AUTO, None, None),
            BgSize::Cover => (size::COVER, None, None),
            BgSize::Contain => (size::CONTAIN, None, None),
            BgSize::Explicit(w, h) => (size::EXPLICIT, w, h),
        };
        put_u8(b, layer::SIZE_KIND, kind);
        put_len(b, layer::SIZE_W_UNIT, layer::SIZE_W, w);
        put_len(b, layer::SIZE_H_UNIT, layer::SIZE_H, h);
        put_axis(b, layer::POS_X_FRACTION, layer::POS_X_OFFSET, layer::POS_X_UNIT, &l.position.0);
        put_axis(b, layer::POS_Y_FRACTION, layer::POS_Y_OFFSET, layer::POS_Y_UNIT, &l.position.1);

        match l.image {
            Image::None => put_u8(b, layer::IMAGE_KIND, image_kind::NONE),
            Image::Url(u) => {
                put_u8(b, layer::IMAGE_KIND, image_kind::URL);
                put_u32(b, layer::URL_OFFSET, next_url as u32);
                put_u32(b, layer::URL_LENGTH, u.len() as u32);
                next_url += u.len();
            }
            Image::Gradient(g) => {
                let kind = match g.kind {
                    GradientKind::Linear => image_kind::LINEAR,
                    GradientKind::Radial => image_kind::RADIAL,
                    GradientKind::Conic => image_kind::CONIC,
                };
                put_u8(b, layer::IMAGE_KIND, kind);
                put_u8(b, layer::REPEATING, g.repeating as u8);
                put_u8(b, layer::INTERPOLATION, g.interpolation.space as u8);
                put_u8(b, layer::HUE, g.interpolation.hue as u8);
                match g.direction {
                    LinearDirection::Angle(a) => {
                        put_u8(b, layer::DIRECTION, 0);
                        put_f32(b, layer::ANGLE, a);
                    }
                    LinearDirection::Corner { x, y } => {
                        put_u8(b, layer::DIRECTION, 1);
                        put_u8(b, layer::CORNER_X, x as u8);
                        put_u8(b, layer::CORNER_Y, y as u8);
                    }
                }
                if g.kind == GradientKind::Conic {
                    put_f32(b, layer::ANGLE, g.from_deg);
                }
                put_u8(b, layer::SHAPE, g.shape as u8);
                match g.size {
                    RadialSize::Extent(e) => {
                        put_u8(b, layer::RADIAL_SIZE, e as u8);
                        put_u8(b, layer::RADIUS_X_UNIT, unit::ABSENT);
                        put_u8(b, layer::RADIUS_Y_UNIT, unit::ABSENT);
                    }
                    RadialSize::Lengths(rx, ry) => {
                        put_u8(b, layer::RADIAL_SIZE, radial_size::LENGTHS);
                        put_len(b, layer::RADIUS_X_UNIT, layer::RADIUS_X, Some(rx));
                        put_len(b, layer::RADIUS_Y_UNIT, layer::RADIUS_Y, Some(ry));
                    }
                }
                put_axis(b, layer::CENTER_X_FRACTION, layer::CENTER_X_OFFSET, layer::CENTER_X_UNIT, &g.position.x);
                put_axis(b, layer::CENTER_Y_FRACTION, layer::CENTER_Y_OFFSET, layer::CENTER_Y_UNIT, &g.position.y);
                put_u32(b, layer::STOP_START, next_stop as u32);
                put_u32(b, layer::STOP_COUNT, g.stops.len() as u32);
                next_stop += g.stops.len();
            }
        }
    }

    let mut s_at = stops_at;
    let mut u_at = urls_at;
    for l in layers {
        match l.image {
            Image::Gradient(g) => {
                for s in &g.stops {
                    let b = &mut buf[s_at..s_at + stop::STRIDE];
                    put_u32(b, stop::ARGB, s.color.argb());
                    put_len(b, stop::POSITION_UNIT, stop::POSITION, s.pos);
                    let mut flags = 0u8;
                    if s.hint {
                        flags |= stop_flag::HINT;
                    }
                    if s.color == CssColor::CurrentColor {
                        flags |= stop_flag::CURRENT_COLOR;
                    }
                    put_u8(b, stop::FLAGS, flags);
                    s_at += stop::STRIDE;
                }
            }
            Image::Url(u) => {
                buf[u_at..u_at + u.len()].copy_from_slice(u.as_bytes());
                u_at += u.len();
            }
            Image::None => {}
        }
    }
    buf
}

pub fn encode_background(bg: &BackgroundStyle, version: u32, color: Option<CssColor>) -> Vec<u8> {
    if bg.is_initial() {
        return encode_layers(version, color, &[]);
    }
    let layers: Vec<_> = (0..bg.layer_count()).map(|i| bg.layer(i)).collect();
    let sources: Vec<LayerSource<'_>> = layers
        .iter()
        .map(|l| LayerSource {
            image: l.image,
            position: (l.position.x, l.position.y),
            size: l.size,
            repeat: (l.repeat.x as u8, l.repeat.y as u8),
            attachment: l.attachment as u8,
            origin: l.origin as u8,
            clip: l.clip as u8,
            blend: l.blend,
            mode: 0,
            composite: 0,
        })
        .collect();
    encode_layers(version, color, &sources)
}

pub fn encode_images(images: &[Image]) -> Vec<u8> {
    let sources: Vec<LayerSource<'_>> = images
        .iter()
        .map(|image| LayerSource {
            image,
            position: (PosAxis::START, PosAxis::START),
            size: BgSize::Auto,
            repeat: (0, 0),
            attachment: 0,
            origin: 1,
            clip: 0,
            blend: 0,
            mode: 0,
            composite: 0,
        })
        .collect();
    encode_layers(0, None, &sources)
}

#[cfg(test)]
mod tests {
    use super::super::background::*;
    use super::super::length::LenUnit;
    use super::super::buffer_keys as k;
    use super::*;

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }
    fn f32_at(b: &[u8], at: usize) -> f32 {
        f32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn enum_codes_match_schema() {
        assert_eq!(GradientKind::Linear as u8 + 2, k::image_kind::LINEAR);
        assert_eq!(GradientKind::Conic as u8 + 2, k::image_kind::CONIC);
        assert_eq!(InterpolationSpace::DisplayP3 as u8, k::interpolation::DISPLAY_P3);
        assert_eq!(InterpolationSpace::XyzD50 as u8, k::interpolation::XYZ_D50);
        assert_eq!(HueMethod::Decreasing as u8, k::hue::DECREASING);
        assert_eq!(RepeatStyle::Round as u8, k::repeat::ROUND);
        assert_eq!(Attachment::Local as u8, k::attachment::LOCAL);
        assert_eq!(BgBox::Text as u8, k::bg_box::TEXT);
        assert_eq!(LenUnit::Dppx as u8, k::unit::DPPX);
        assert_eq!(LenUnit::Vmax as u8, k::unit::VMAX);
        assert_eq!(RadialShape::Circle as u8, k::shape::CIRCLE);
        assert_eq!(RadialExtent::FarthestCorner as u8, k::radial_size::FARTHEST_CORNER);
        assert_eq!(BgProperty::BlendMode as u8, k::property::BLEND_MODE);
        assert_eq!(BgProperty::PositionY as u8, k::property::POSITION_Y);
    }

    #[test]
    fn layers_stops_and_urls() {
        let mut bg = BackgroundStyle::default();
        bg.set(
            BgProperty::Shorthand,
            "url(a.png) no-repeat 10px 25%, radial-gradient(circle 20px at right 5px top, red, 30%, blue 40px), url(bc.png)",
        )
        .unwrap();
        let b = encode_background(&bg, 7, Some(CssColor::Argb(0xff00ff00)));
        assert_eq!(u32_at(&b, header::COLOR), 0xff00ff00);
        assert_eq!(u32_at(&b, header::COLOR_FLAGS), color_flag::SET as u32);
        assert_eq!(u32_at(&b, header::VERSION), 7);
        assert_eq!(u32_at(&b, header::LAYER_COUNT), 3);
        assert_eq!(u32_at(&b, header::STOP_COUNT), 3);
        assert_eq!(u32_at(&b, header::URL_BYTES), 11);

        let l = |i: usize| &b[header::STRIDE + i * layer::STRIDE..];
        assert_eq!(l(0)[layer::IMAGE_KIND], image_kind::URL);
        assert_eq!(l(0)[layer::REPEAT_X], k::repeat::NO_REPEAT);
        assert_eq!(f32_at(l(0), layer::POS_X_OFFSET), 10.0);
        assert_eq!(f32_at(l(0), layer::POS_Y_FRACTION), 0.25);
        assert_eq!(l(0)[layer::SIZE_W_UNIT], unit::ABSENT);

        let g = l(1);
        assert_eq!(g[layer::IMAGE_KIND], image_kind::RADIAL);
        assert_eq!(g[layer::SHAPE], k::shape::CIRCLE);
        assert_eq!(g[layer::RADIAL_SIZE], radial_size::LENGTHS);
        assert_eq!(f32_at(g, layer::RADIUS_X), 20.0);
        assert_eq!(f32_at(g, layer::CENTER_X_FRACTION), 1.0);
        assert_eq!(f32_at(g, layer::CENTER_X_OFFSET), -5.0);
        assert_eq!(u32_at(g, layer::STOP_START), 0);
        assert_eq!(u32_at(g, layer::STOP_COUNT), 3);

        let stops_at = header::STRIDE + 3 * layer::STRIDE;
        let s = |i: usize| &b[stops_at + i * stop::STRIDE..];
        assert_eq!(u32_at(s(0), stop::ARGB), 0xffff0000);
        assert_eq!(s(0)[stop::POSITION_UNIT], unit::ABSENT);
        assert_eq!(s(1)[stop::FLAGS], stop_flag::HINT);
        assert_eq!(f32_at(s(1), stop::POSITION), 0.3);
        assert_eq!(s(1)[stop::POSITION_UNIT], unit::PERCENT);
        assert_eq!(f32_at(s(2), stop::POSITION), 40.0);

        let urls_at = stops_at + 3 * stop::STRIDE;
        let url = |i: usize| {
            let off = u32_at(l(i), layer::URL_OFFSET) as usize;
            let len = u32_at(l(i), layer::URL_LENGTH) as usize;
            std::str::from_utf8(&b[urls_at + off..urls_at + off + len]).unwrap().to_string()
        };
        assert_eq!(url(0), "a.png");
        assert_eq!(url(2), "bc.png");
    }

    #[test]
    fn initial_is_empty() {
        let b = encode_background(&BackgroundStyle::default(), 1, None);
        assert_eq!(b.len(), header::STRIDE);
        assert_eq!(u32_at(&b, header::LAYER_COUNT), 0);
    }

    #[test]
    fn current_color_flag_and_corner() {
        let images = parse_image_list("linear-gradient(to top right, currentColor, blue)").unwrap();
        let b = encode_images(&images);
        let l = &b[header::STRIDE..];
        assert_eq!(l[layer::DIRECTION], 1);
        assert_eq!(l[layer::CORNER_X] as i8, 1);
        assert_eq!(l[layer::CORNER_Y] as i8, -1);
        let s = &b[header::STRIDE + layer::STRIDE..];
        assert_eq!(s[stop::FLAGS], stop_flag::CURRENT_COLOR);
    }
}
