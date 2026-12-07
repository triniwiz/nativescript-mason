use super::background::{
    parse_image_or_none, parse_position, parse_repeat, parse_size, parse_with, BgBox, BgSize, Image, PosAxis,
    Position, Repeat,
};
use super::buffer::{encode_layers, LayerSource};
use super::buffer_keys::{composite, mask_mode};
use cssparser::{ParseError, Parser};

type PResult<'i, T> = Result<T, ParseError<'i, ()>>;

/// The `mask-*` layer longhands as set; empty strings are initial values.
#[derive(Clone, Copy, Debug, Default)]
pub struct MaskLonghands<'a> {
    pub image: &'a str,
    pub size: &'a str,
    pub position: &'a str,
    pub repeat: &'a str,
    pub origin: &'a str,
    pub clip: &'a str,
    pub mode: &'a str,
    pub composite: &'a str,
}

fn is_initial(css: &str) -> bool {
    let t = css.trim();
    t.is_empty() || t.eq_ignore_ascii_case("initial") || t.eq_ignore_ascii_case("unset") || t.eq_ignore_ascii_case("revert")
}

/// A comma-separated list; empty (the initial value) when unset or invalid.
fn list<T>(css: &str, item: impl for<'i, 't> Fn(&mut Parser<'i, 't>) -> PResult<'i, T>) -> Vec<T> {
    if is_initial(css) {
        return Vec::new();
    }
    parse_with(css, |i| i.parse_comma_separated(|i| item(i))).unwrap_or_default()
}

fn keyword<'i, T>(input: &mut Parser<'i, '_>, f: impl Fn(&str) -> Option<T>) -> PResult<'i, T> {
    let location = input.current_source_location();
    let ident = input.expect_ident()?;
    f(&ident.to_ascii_lowercase()).ok_or_else(|| location.new_custom_error(()))
}

fn cycle<T: Copy>(list: &[T], i: usize, initial: T) -> T {
    if list.is_empty() {
        initial
    } else {
        list[i % list.len()]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MaskLayer {
    pub image: Image,
    pub position: Position,
    pub size: BgSize,
    pub repeat: Repeat,
    pub origin: BgBox,
    pub clip: BgBox,
    /// `mask_mode` code.
    pub mode: u8,
    /// `composite` code.
    pub composite: u8,
}

fn mask_box(ident: &str, allow_no_clip: bool) -> Option<BgBox> {
    Some(match ident {
        "border-box" | "fill-box" | "stroke-box" | "view-box" | "margin-box" => BgBox::BorderBox,
        "padding-box" => BgBox::PaddingBox,
        "content-box" => BgBox::ContentBox,
        "no-clip" if allow_no_clip => BgBox::NoClip,
        _ => return None,
    })
}

/// No layers means no mask: `none` everywhere, or an image list that doesn't parse.
pub fn mask_layers(l: &MaskLonghands) -> Vec<MaskLayer> {
    let images = if is_initial(l.image) {
        Vec::new()
    } else {
        parse_with(l.image, |i| i.parse_comma_separated(parse_image_or_none)).unwrap_or_default()
    };
    // A `none` layer is transparent black, but only matters next to a real image.
    if images.iter().all(|i| matches!(i, Image::None)) {
        return Vec::new();
    }
    let sizes = list(l.size, parse_size);
    let positions = list(l.position, parse_position);
    let repeats = list(l.repeat, parse_repeat);
    let origins = list(l.origin, |i| keyword(i, |k| mask_box(k, false)));
    let clips = list(l.clip, |i| keyword(i, |k| mask_box(k, true)));
    let modes = list(l.mode, |i| {
        keyword(i, |k| match k {
            "match-source" => Some(mask_mode::MATCH_SOURCE),
            "alpha" => Some(mask_mode::ALPHA),
            "luminance" => Some(mask_mode::LUMINANCE),
            _ => None,
        })
    });
    let composites = list(l.composite, |i| {
        keyword(i, |k| match k {
            "add" => Some(composite::ADD),
            "subtract" => Some(composite::SUBTRACT),
            "intersect" => Some(composite::INTERSECT),
            "exclude" => Some(composite::EXCLUDE),
            _ => None,
        })
    });
    let start = Position { x: PosAxis::START, y: PosAxis::START };
    images
        .into_iter()
        .enumerate()
        .map(|(i, image)| MaskLayer {
            image,
            position: cycle(&positions, i, start),
            size: cycle(&sizes, i, BgSize::Auto),
            repeat: cycle(&repeats, i, Repeat::default()),
            origin: cycle(&origins, i, BgBox::BorderBox),
            clip: cycle(&clips, i, BgBox::BorderBox),
            mode: cycle(&modes, i, mask_mode::MATCH_SOURCE),
            composite: cycle(&composites, i, composite::ADD),
        })
        .collect()
}

/// The mask layers in the background buffer layout.
pub fn mask_buffer(l: &MaskLonghands) -> Vec<u8> {
    let layers = mask_layers(l);
    let sources: Vec<LayerSource<'_>> = layers
        .iter()
        .map(|m| LayerSource {
            image: &m.image,
            position: (m.position.x, m.position.y),
            size: m.size,
            repeat: (m.repeat.x as u8, m.repeat.y as u8),
            attachment: 0,
            origin: m.origin as u8,
            clip: m.clip as u8,
            blend: 0,
            mode: m.mode,
            composite: m.composite,
        })
        .collect();
    encode_layers(0, None, &sources)
}

#[cfg(test)]
mod tests {
    use super::super::buffer_keys::{bg_box, header, image_kind, layer, repeat, size};
    use super::*;

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    fn f32_at(b: &[u8], at: usize) -> f32 {
        f32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    fn layer_at(b: &[u8], i: usize) -> &[u8] {
        &b[header::STRIDE + i * layer::STRIDE..]
    }

    #[test]
    fn no_mask() {
        for image in ["", "none", "none, none", "initial", "bogus(1)", "url(a.png) 12"] {
            let b = mask_buffer(&MaskLonghands { image, ..Default::default() });
            assert_eq!(u32_at(&b, header::LAYER_COUNT), 0, "{image}");
        }
    }

    #[test]
    fn defaults() {
        let b = mask_buffer(&MaskLonghands { image: "linear-gradient(black, transparent)", ..Default::default() });
        assert_eq!(u32_at(&b, header::LAYER_COUNT), 1);
        let l = layer_at(&b, 0);
        assert_eq!(l[layer::IMAGE_KIND], image_kind::LINEAR);
        assert_eq!(l[layer::ORIGIN], bg_box::BORDER_BOX);
        assert_eq!(l[layer::CLIP], bg_box::BORDER_BOX);
        assert_eq!(l[layer::REPEAT_X], repeat::REPEAT);
        assert_eq!(l[layer::SIZE_KIND], size::AUTO);
        assert_eq!(l[layer::MASK_MODE], mask_mode::MATCH_SOURCE);
        assert_eq!(l[layer::COMPOSITE], composite::ADD);
    }

    #[test]
    fn longhands_cycle() {
        let b = mask_buffer(&MaskLonghands {
            image: "url(a.svg), none, radial-gradient(red, blue)",
            size: "contain, 10px 20%",
            position: "center",
            repeat: "no-repeat, repeat-x",
            origin: "content-box, view-box",
            clip: "no-clip",
            mode: "luminance, alpha",
            composite: "subtract, intersect, exclude",
        });
        assert_eq!(u32_at(&b, header::LAYER_COUNT), 3);
        let (a, n, g) = (layer_at(&b, 0), layer_at(&b, 1), layer_at(&b, 2));
        assert_eq!(a[layer::IMAGE_KIND], image_kind::URL);
        assert_eq!(n[layer::IMAGE_KIND], image_kind::NONE);
        assert_eq!(a[layer::SIZE_KIND], size::CONTAIN);
        assert_eq!(n[layer::SIZE_KIND], size::EXPLICIT);
        assert_eq!(f32_at(n, layer::SIZE_H), 0.2);
        assert_eq!(g[layer::SIZE_KIND], size::CONTAIN);
        assert_eq!(f32_at(g, layer::POS_X_FRACTION), 0.5);
        assert_eq!(n[layer::REPEAT_Y], repeat::NO_REPEAT);
        assert_eq!(n[layer::REPEAT_X], repeat::REPEAT);
        assert_eq!(a[layer::ORIGIN], bg_box::CONTENT_BOX);
        assert_eq!(n[layer::ORIGIN], bg_box::BORDER_BOX);
        assert_eq!(g[layer::CLIP], bg_box::NO_CLIP);
        assert_eq!(a[layer::MASK_MODE], mask_mode::LUMINANCE);
        assert_eq!(g[layer::MASK_MODE], mask_mode::LUMINANCE);
        assert_eq!(n[layer::MASK_MODE], mask_mode::ALPHA);
        assert_eq!(g[layer::COMPOSITE], composite::EXCLUDE);
    }

    #[test]
    fn invalid_longhand_is_initial() {
        let b = mask_buffer(&MaskLonghands { image: "url(a.svg)", origin: "text", clip: "no-clip, bogus", ..Default::default() });
        let l = layer_at(&b, 0);
        assert_eq!(l[layer::ORIGIN], bg_box::BORDER_BOX);
        assert_eq!(l[layer::CLIP], bg_box::BORDER_BOX);
        let b = mask_buffer(&MaskLonghands { image: "url(a.svg)", origin: "no-clip", ..Default::default() });
        assert_eq!(layer_at(&b, 0)[layer::ORIGIN], bg_box::BORDER_BOX);
    }
}
