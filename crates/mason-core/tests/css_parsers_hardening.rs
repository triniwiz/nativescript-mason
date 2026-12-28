use mason_core::css::box_values::BoxBasis;
use mason_core::css::clip::clip_path_buffer;
use mason_core::css::declarations::apply_block;
use mason_core::css::filter::{filter_buffer, LengthBasis};
use mason_core::css::list_marker;
use mason_core::css::mask::{mask_buffer, MaskLonghands};
use mason_core::css::nine_slice::{nine_slice_buffer, NineSliceLonghands};
use mason_core::css::shadow::shadow_buffer;
use mason_core::css::style_write;
use mason_core::css::style_write_keys::property;
use mason_core::css::transform::transform_buffer;
use mason_core::style::arena::STYLE_BUFFER_SIZE;
use mason_core::style::StyleKeys;

fn basis(scale: f32) -> BoxBasis {
    BoxBasis {
        lengths: LengthBasis {
            em: 16.0,
            rem: 16.0,
            viewport: (400.0, 800.0),
        },
        scale,
    }
}

fn f32_at(buf: &[u8], key: StyleKeys) -> f32 {
    let at = key as usize;
    f32::from_le_bytes(buf[at..at + 4].try_into().unwrap())
}

#[test]
fn style_write_rejects_short_buffers_and_unknown_property_codes() {
    let b = basis(2.0);
    let mut short = vec![0xA5u8; STYLE_BUFFER_SIZE - 1];
    assert!(!style_write::apply(
        property::WIDTH,
        "10px",
        &b,
        0,
        &mut short
    ));
    assert!(short.iter().all(|&byte| byte == 0xA5));

    let mut full = vec![0u8; STYLE_BUFFER_SIZE];
    for code in [200u8, 254, 255] {
        assert!(!style_write::apply(code, "10px", &b, 0, &mut full));
    }
    assert!(full.iter().all(|&byte| byte == 0));
}

#[test]
fn style_write_scales_border_spacing_and_resets_scroll_snap_across_densities() {
    for scale in [1.0f32, 2.0, 3.0] {
        let b = basis(scale);
        let mut buf = vec![0u8; STYLE_BUFFER_SIZE];
        assert!(style_write::apply(
            property::BORDER_SPACING,
            "4px 8px",
            &b,
            0,
            &mut buf
        ));
        assert!((f32_at(&buf, StyleKeys::BORDER_SPACING_X) - 4.0 * scale).abs() < 1e-4);
        assert!((f32_at(&buf, StyleKeys::BORDER_SPACING_Y) - 8.0 * scale).abs() < 1e-4);

        assert!(style_write::apply(
            property::SCROLL_SNAP_TYPE,
            "block mandatory",
            &b,
            0,
            &mut buf
        ));
        assert_ne!(buf[StyleKeys::SCROLL_SNAP_TYPE as usize], 0);
        for reset in ["initial", "unset", "revert", "inherit"] {
            assert!(style_write::apply(
                property::SCROLL_SNAP_TYPE,
                "inline proximity",
                &b,
                0,
                &mut buf
            ));
            assert!(style_write::apply(
                property::SCROLL_SNAP_TYPE,
                reset,
                &b,
                0,
                &mut buf
            ));
            assert_eq!(buf[StyleKeys::SCROLL_SNAP_TYPE as usize], 0);
        }

        assert!(style_write::apply(
            property::SCROLL_PADDING_TOP,
            "12px",
            &b,
            0,
            &mut buf
        ));
        assert!((f32_at(&buf, StyleKeys::SCROLL_PADDING_TOP) - 12.0 * scale).abs() < 1e-4);
        assert!(style_write::apply(
            property::SCROLL_PADDING_TOP,
            "unset",
            &b,
            0,
            &mut buf
        ));
        assert_eq!(f32_at(&buf, StyleKeys::SCROLL_PADDING_TOP), 0.0);
    }
}

#[test]
fn list_marker_handles_extreme_indices_and_unknown_kinds() {
    for shape_or_unknown in [0u8, 1, 2, 3, 4, 12, 20, 255] {
        for index in [i32::MIN, 0, 1, i32::MAX] {
            assert_eq!(list_marker::text(shape_or_unknown, index), None);
        }
    }
    assert_eq!(
        list_marker::text(5, i32::MIN).as_deref(),
        Some("-2147483648.")
    );
    assert_eq!(
        list_marker::text(5, i32::MAX).as_deref(),
        Some("2147483647.")
    );
    assert_eq!(
        list_marker::text(6, i32::MIN).as_deref(),
        Some("-2147483648.")
    );
    assert_eq!(list_marker::text(6, 0).as_deref(), Some("00."));
    assert_eq!(list_marker::text(6, -5).as_deref(), Some("-05."));
    assert_eq!(list_marker::text(6, 5).as_deref(), Some("05."));
    assert_eq!(list_marker::text(6, 12).as_deref(), Some("12."));
    assert_eq!(list_marker::text(7, i32::MAX).as_deref(), Some("fxshrxw."));
    assert_eq!(list_marker::text(8, i32::MAX).as_deref(), Some("FXSHRXW."));
    for numbered in 7u8..=11 {
        assert_eq!(
            list_marker::text(numbered, i32::MIN).as_deref(),
            Some("-2147483648.")
        );
    }
    for roman in 9u8..=10 {
        assert_eq!(
            list_marker::text(roman, i32::MAX).as_deref(),
            Some("2147483647.")
        );
    }
    assert_eq!(list_marker::text(11, i32::MAX).as_deref(), Some("λεππξεη."));
}

#[test]
fn clip_path_handles_empty_malformed_and_non_ascii_inputs() {
    for empty in [
        "",
        "none",
        "polygon()",
        "inset()",
        "bogus(10px)",
        "url(\"unclosed",
        "héllo(10px)",
    ] {
        assert!(
            clip_path_buffer(empty).is_empty(),
            "expected empty for {empty:?}"
        );
    }
    for valid in [
        "circle()",
        "circle(50% at 50% 50%)",
        "ellipse(40% 20% at center)",
        "inset(10px 20px round 5px)",
        "polygon(0 0, 100% 0, 50% 100%)",
    ] {
        assert!(
            !clip_path_buffer(valid).is_empty(),
            "expected non-empty for {valid:?}"
        );
    }
}

#[test]
fn css_buffers_accept_empty_resets_and_reject_malformed_values() {
    for reset in ["", "none"] {
        assert!(filter_buffer(reset).is_some(), "filter reset {reset:?}");
        assert!(
            shadow_buffer(reset, false).is_some(),
            "box-shadow reset {reset:?}"
        );
        assert!(
            shadow_buffer(reset, true).is_some(),
            "text-shadow reset {reset:?}"
        );
        assert!(
            transform_buffer(reset).is_some(),
            "transform reset {reset:?}"
        );
    }
    assert!(filter_buffer("blur()").is_some());

    for invalid_filter in ["blur(-5px)", "skew()", "héllo(1px)"] {
        assert!(
            filter_buffer(invalid_filter).is_none(),
            "filter should reject {invalid_filter:?}"
        );
    }
    for invalid_shadow in ["blur(-5px)", "skew()", "héllo(1px)"] {
        assert!(
            shadow_buffer(invalid_shadow, false).is_none(),
            "box-shadow should reject {invalid_shadow:?}"
        );
        assert!(
            shadow_buffer(invalid_shadow, true).is_none(),
            "text-shadow should reject {invalid_shadow:?}"
        );
    }
    for invalid_transform in [
        "blur(-5px)",
        "skew()",
        "matrix3d(1,2,3)",
        "translate3d(1px, 2px, 10%)",
        "rotate3d(1, 0, 0, 10%)",
        "héllo(1px)",
    ] {
        assert!(
            transform_buffer(invalid_transform).is_none(),
            "transform should reject {invalid_transform:?}"
        );
    }

    let empty_mask = mask_buffer(&MaskLonghands {
        image: "none",
        size: "",
        position: "",
        repeat: "",
        origin: "",
        clip: "",
        mode: "",
        composite: "",
    });
    let default_mask = mask_buffer(&MaskLonghands {
        image: "",
        size: "",
        position: "",
        repeat: "",
        origin: "",
        clip: "",
        mode: "",
        composite: "",
    });
    assert_eq!(empty_mask, default_mask);

    let empty_slice = nine_slice_buffer(
        &NineSliceLonghands {
            source: "none",
            slice: "",
            width: "",
            outset: "",
            repeat: "",
            mode: "",
        },
        false,
    );
    assert!(empty_slice.is_empty());
}

#[test]
fn style_write_rejects_negative_padding_and_div_by_zero_without_mutating_buffer() {
    let b = basis(2.0);
    let mut buf = vec![0u8; STYLE_BUFFER_SIZE];

    let applied = apply_block("flex: 2 3 100px", &b, 0, &mut buf);
    assert!(applied.rest.is_empty());
    assert_eq!(f32_at(&buf, StyleKeys::FLEX_GROW), 2.0);
    assert_eq!(f32_at(&buf, StyleKeys::FLEX_SHRINK), 3.0);
    assert_eq!(f32_at(&buf, StyleKeys::FLEX_BASIS_VALUE), 200.0);

    assert!(style_write::apply(
        property::PADDING_TOP,
        "8px",
        &b,
        0,
        &mut buf
    ));
    let snapshot = buf.clone();
    assert!(!style_write::apply(
        property::PADDING_TOP,
        "-4px",
        &b,
        0,
        &mut buf
    ));
    assert_eq!(buf, snapshot);

    assert!(style_write::apply(property::WIDTH, "50px", &b, 0, &mut buf));
    let snapshot = buf.clone();
    assert!(!style_write::apply(
        property::WIDTH,
        "calc(10px / 0)",
        &b,
        0,
        &mut buf
    ));
    assert!(!style_write::apply(
        property::WIDTH,
        "calc(10px / -0.0)",
        &b,
        0,
        &mut buf
    ));
    assert_eq!(buf, snapshot);
}
