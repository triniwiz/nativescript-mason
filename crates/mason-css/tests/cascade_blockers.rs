//! Comprehensive verification tests for all 4 blockers from `mason-css-eval-report.md`,
//! 920-byte `apply_block()` parity, and malformed-input resilience.

use mason_core::style::utils::{CALC_TYPE, SCROLL_SNAP_MANDATORY, SCROLL_SNAP_X, SPACE_HIDDEN_BACK, SPACE_PRESERVE};
use mason_core::style::{StateKeys, StyleKeys};
use mason_core::Mason;
use mason_css::{
    parse_color, parse_media_query_list, parse_stylesheet, CssEngine, MediaEnv, MediaType,
    PseudoState,
};
use std::time::Instant;

fn style_bytes(mason: &Mason, id: mason_core::Id) -> Vec<u8> {
    let mut out = Vec::new();
    mason.with_style(id, |s| out = s.data().to_vec());
    out
}

fn read_u32_le(buf: &[u8], key: StyleKeys) -> u32 {
    let off = key as usize;
    u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn read_i32_le(buf: &[u8], key: StyleKeys) -> i32 {
    let off = key as usize;
    i32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn read_f32_le(buf: &[u8], key: StyleKeys) -> f32 {
    let off = key as usize;
    f32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

// ===========================================================================
// BLOCKER 1: Stale Style Reset Bug (hover leave / class remove / inline keep)
// ===========================================================================

#[test]
fn blocker1_leaving_hover_and_removing_class_resets_920b_buffer_and_preserves_inline() {
    let mut mason = Mason::new();
    let root_m = mason.create_node();
    let btn_m = mason.create_node();
    mason.append_node(root_m.id(), &[btn_m.id()]);

    let baseline_btn = style_bytes(&mason, btn_m.id());

    let mut engine = CssEngine::new();
    engine.set_stylesheet(
        "ui",
        r#"
        .btn {
            padding: 8px;
        }
        .btn.elevated {
            border: 2px solid #0000ff;
            outline: 3px solid #00ff00;
            order: 7;
        }
        .btn:hover {
            background-color: #ff0000;
            color: #ffffff;
            opacity: 0.5;
            transform: scale(1.1);
        }
        "#,
    );

    engine.register_node(1, "div", Some(root_m.id()));
    engine.register_node(2, "button", Some(btn_m.id()));
    engine.set_classes(2, "btn elevated");
    // Inline style must survive every reset + re-apply cycle!
    engine.set_inline_style(2, "width: 120px; z-index: 42;");
    engine.append_child(1, 2);

    // Initial restyle (not hovered, has `.elevated`)
    engine.restyle_subtree(1, Some(&mut mason));
    let buf0 = style_bytes(&mason, btn_m.id());
    assert_eq!(read_f32_le(&buf0, StyleKeys::WIDTH_VALUE), 120.0);
    assert_eq!(read_i32_le(&buf0, StyleKeys::Z_INDEX), 42);
    assert_eq!(read_f32_le(&buf0, StyleKeys::BORDER_TOP_VALUE), 2.0);
    assert_eq!(read_u32_le(&buf0, StyleKeys::BORDER_TOP_COLOR), 0xFF00_00FF);
    assert_eq!(read_i32_le(&buf0, StyleKeys::ORDER), 7);
    assert_eq!(read_u32_le(&buf0, StyleKeys::BACKGROUND_COLOR), 0);

    // Enter `:hover`
    engine.set_pseudo_state(2, PseudoState::HOVER);
    let hover_res = engine.restyle_subtree(1, Some(&mut mason));
    assert_eq!(hover_res.len(), 1);
    let buf_hover = style_bytes(&mason, btn_m.id());
    assert_eq!(read_u32_le(&buf_hover, StyleKeys::BACKGROUND_COLOR), 0xFFFF_0000);
    assert_eq!(buf_hover[StyleKeys::BACKGROUND_COLOR_STATE as usize], 1);
    assert_eq!(read_u32_le(&buf_hover, StyleKeys::FONT_COLOR), 0xFFFF_FFFF);
    assert_eq!(engine.node(2).unwrap().computed.extra.opacity, Some(0.5));
    assert_eq!(
        engine.node(2).unwrap().computed.extra.transform_raw.as_deref(),
        Some("scale(1.1)")
    );

    // Leave `:hover` -> background-color, color, opacity, transform MUST reset cleanly!
    engine.set_pseudo_state(2, PseudoState::empty());
    let leave_res = engine.restyle_subtree(1, Some(&mut mason));
    assert_eq!(leave_res.len(), 1);
    assert!(
        leave_res[0].dirty_state.contains(StateKeys::BACKGROUND_COLOR),
        "leaving :hover must report cleared BACKGROUND_COLOR in dirty_state"
    );
    assert!(
        leave_res[0].dirty_state.contains(StateKeys::FONT_COLOR),
        "leaving :hover must report cleared FONT_COLOR in dirty_state"
    );

    let buf_after_hover = style_bytes(&mason, btn_m.id());
    assert_eq!(
        read_u32_le(&buf_after_hover, StyleKeys::BACKGROUND_COLOR),
        read_u32_le(&baseline_btn, StyleKeys::BACKGROUND_COLOR),
        "BACKGROUND_COLOR must reset to baseline after leaving :hover"
    );
    assert_eq!(
        buf_after_hover[StyleKeys::BACKGROUND_COLOR_STATE as usize],
        baseline_btn[StyleKeys::BACKGROUND_COLOR_STATE as usize]
    );
    assert_eq!(
        read_u32_le(&buf_after_hover, StyleKeys::FONT_COLOR),
        read_u32_le(&baseline_btn, StyleKeys::FONT_COLOR),
        "FONT_COLOR must reset to baseline after leaving :hover"
    );
    assert_eq!(engine.node(2).unwrap().computed.background_color, None);
    assert_eq!(engine.node(2).unwrap().computed.extra.opacity, None);
    assert_eq!(engine.node(2).unwrap().computed.extra.transform_raw, None);

    // Inline style + `.btn` + `.elevated` MUST still be intact!
    assert_eq!(read_f32_le(&buf_after_hover, StyleKeys::WIDTH_VALUE), 120.0);
    assert_eq!(read_i32_le(&buf_after_hover, StyleKeys::Z_INDEX), 42);
    assert_eq!(read_f32_le(&buf_after_hover, StyleKeys::PADDING_TOP_VALUE), 8.0);
    assert_eq!(read_f32_le(&buf_after_hover, StyleKeys::BORDER_TOP_VALUE), 2.0);

    // Remove `.elevated` class -> border, outline, order MUST reset, while inline + `.btn` stay!
    engine.remove_class(2, "elevated");
    let class_res = engine.restyle_subtree(1, Some(&mut mason));
    assert_eq!(class_res.len(), 1);
    assert!(class_res[0].dirty_state.contains(StateKeys::BORDER));
    assert!(class_res[0].dirty_state.contains(StateKeys::OUTLINE));
    assert!(class_res[0].dirty_state.contains(StateKeys::ORDER));

    let buf_after_class = style_bytes(&mason, btn_m.id());
    assert_eq!(read_f32_le(&buf_after_class, StyleKeys::BORDER_TOP_VALUE), 0.0);
    assert_eq!(read_u32_le(&buf_after_class, StyleKeys::BORDER_TOP_COLOR), 0);
    assert_eq!(read_i32_le(&buf_after_class, StyleKeys::ORDER), 0);
    assert_eq!(read_f32_le(&buf_after_class, StyleKeys::WIDTH_VALUE), 120.0);
    assert_eq!(read_i32_le(&buf_after_class, StyleKeys::Z_INDEX), 42);
    assert_eq!(read_f32_le(&buf_after_class, StyleKeys::PADDING_TOP_VALUE), 8.0);
}

// ===========================================================================
// BLOCKER 2: Real Cascade Level 5 `@layer` (normal + reversed `!important`)
// ===========================================================================

#[test]
fn blocker2_cascade_level5_layers_normal_important_nested_and_anonymous() {
    let mut engine = CssEngine::new();
    engine.set_stylesheet(
        "layers",
        r#"
        @layer base, theme, components, utilities;

        /* Even with #hero ID specificity, `base` loses to `utilities` in normal cascade,
           and `base !important` beats `utilities !important` and `unlayered !important`! */
        @layer utilities {
            .card { color: #00aa00; background-color: #111111 !important; }
        }
        @layer base {
            #hero.card { color: #aa0000; background-color: #222222 !important; }
        }

        /* Unlayered normal beats all layered normal; unlayered !important loses to all layered !important! */
        .card {
            border-color: #333333;
            font-weight: 400 !important;
        }
        @layer theme {
            #hero.card {
                border-color: #444444;
                font-weight: 700 !important;
            }
        }

        /* Dot-nested and block-nested sub-layers:
           Post-order ranks: framework.reset < framework.tokens < framework (direct). */
        @layer framework {
            @layer reset {
                #hero.card { padding-top: 1px; margin-top: 1px !important; }
            }
            @layer tokens {
                .card { padding-top: 2px; margin-top: 2px !important; }
            }
            .card { padding-top: 3px; margin-top: 3px !important; }
        }
        @layer framework.reset {
            /* Re-opening earlier sublayer does NOT elevate its rank. */
            #hero.card { padding-top: 99px; }
        }

        /* Anonymous layer declared after framework beats framework in normal cascade. */
        @layer {
            .card { letter-spacing: 2px; }
        }
        @layer framework {
            #hero.card { letter-spacing: 9px; }
        }
        "#,
    );

    engine.register_node(1, "div", None);
    engine.set_id(1, Some("hero"));
    engine.set_classes(1, "card");
    engine.restyle_subtree(1, None);

    // Normal: `utilities` beats `base` even though `base` has `#hero.card`!
    assert_eq!(engine.computed_property(1, "color"), Some("#00aa00"));
    // !important reversed: `base !important` beats `utilities !important`!
    assert_eq!(engine.computed_property(1, "background-color"), Some("#222222"));
    // Normal: unlayered `.card` beats layered `#hero.card` in `theme`!
    assert_eq!(engine.computed_property(1, "border-color"), Some("#333333"));
    // !important reversed: `theme !important` beats unlayered `!important`!
    assert_eq!(engine.computed_property(1, "font-weight"), Some("700"));
    // Nested post-order normal: `framework` direct (3px) > `framework.tokens` (2px) > `framework.reset` (99px)!
    assert_eq!(engine.computed_property(1, "padding-top"), Some("3px"));
    // Nested post-order !important: `framework.reset !important` (1px) > `tokens` (2px) > `framework` (3px)!
    assert_eq!(engine.computed_property(1, "margin-top"), Some("1px"));
    // Anonymous layer declared after `framework` beats `framework` in normal cascade!
    assert_eq!(engine.computed_property(1, "letter-spacing"), Some("2px"));

    // Inline normal beats unlayered normal, and inline !important beats earliest-layer !important!
    engine.set_inline_style(1, "border-color: #fafafa; background-color: #090909 !important;");
    engine.restyle_subtree(1, None);
    assert_eq!(engine.computed_property(1, "border-color"), Some("#fafafa"));
    assert_eq!(engine.computed_property(1, "background-color"), Some("#090909"));
}

#[test]
fn blocker2_cross_stylesheet_layer_ordering() {
    let mut engine = CssEngine::new();
    // Sheet 1 establishes layer order `reset, app`.
    engine.set_stylesheet("order", "@layer reset, app;");
    // Sheet 2 defines `app` first, then `reset` with higher specificity.
    engine.set_stylesheet(
        "rules",
        r#"
        @layer app { .item { color: #00ff00; } }
        @layer reset { div.item#only { color: #ff0000; } }
        "#,
    );

    engine.register_node(1, "div", None);
    engine.set_id(1, Some("only"));
    engine.set_classes(1, "item");
    engine.restyle_subtree(1, None);

    // `app` was declared after `reset` in Sheet 1, so `app` wins across stylesheets!
    assert_eq!(engine.computed_property(1, "color"), Some("#00ff00"));
}

// ===========================================================================
// BLOCKER 3: Ancestor-Combinator Dirty Pruning (O(1) 1-node container :hover)
// ===========================================================================

#[test]
fn blocker3_container_hover_is_o1_single_node_restyle_unless_ancestor_combinator_exists() {
    let mut mason = Mason::with_capacity(1200);
    let mut keep_alive = Vec::with_capacity(1200);
    let mut engine = CssEngine::new();

    // Stylesheet has `.row:hover` (NO descendant combinator on `:hover`!)
    // plus `.app.dark .cell` (class ancestor combinator, NOT `:hover`!).
    engine.set_stylesheet(
        "list",
        r#"
        .app.dark .cell { color: #cccccc; }
        .row { background-color: #111111; }
        .row:hover { background-color: #2a2a2a; }
        .row.selected { border-color: #00aaff; }
        .cell { padding: 4px; }
        "#,
    );

    let mut add = |eng: &mut CssEngine,
                   m: &mut Mason,
                   id: u64,
                   tag: &str,
                   classes: &str,
                   parent: Option<(u64, mason_core::Id)>|
     -> mason_core::Id {
        let mn = m.create_node();
        let mid = mn.id();
        keep_alive.push(mn);
        if let Some((pid, pmid)) = parent {
            m.append_node(pmid, &[mid]);
            eng.register_node(id, tag, Some(mid));
            eng.set_classes(id, classes);
            eng.append_child(pid, id);
        } else {
            eng.register_node(id, tag, Some(mid));
            eng.set_classes(id, classes);
        }
        mid
    };

    // Build 1,102-node tree: 1 .app.dark -> 1 .list -> 100 .row -> 10 .cell
    let m_app = add(&mut engine, &mut mason, 1, "div", "app dark", None);
    let m_list = add(&mut engine, &mut mason, 2, "div", "list", Some((1, m_app)));
    let mut next_id = 3u64;
    let mut target_row_id = 0u64;
    let mut target_cell_id = 0u64;
    for r in 0..100 {
        let rid = next_id;
        next_id += 1;
        let mr = add(&mut engine, &mut mason, rid, "div", "row", Some((2, m_list)));
        if r == 50 {
            target_row_id = rid;
        }
        for c in 0..10 {
            let cid = next_id;
            next_id += 1;
            let _ = add(&mut engine, &mut mason, cid, "div", "cell", Some((rid, mr)));
            if r == 50 && c == 0 {
                target_cell_id = cid;
            }
        }
    }

    // Initial full restyle (1,102 nodes)
    let init = engine.restyle_subtree(1, Some(&mut mason));
    assert_eq!(init.len(), 1102);

    // Toggle `:hover` on `.row` #50 (which has 10 `.cell` children!)
    let t0 = Instant::now();
    engine.set_pseudo_state(target_row_id, PseudoState::HOVER);
    let hovered = engine.restyle_subtree(1, Some(&mut mason));
    let hover_us = t0.elapsed().as_secs_f64() * 1_000_000.0;

    // MUST restyle ONLY 1 node (`.row` #50) — O(1), NOT 11 nodes!
    assert_eq!(
        hovered.len(),
        1,
        "Container :hover without ancestor combinator must restyle exactly 1 node, got {}",
        hovered.len()
    );
    assert_eq!(hovered[0].node_id, target_row_id);
    assert_eq!(
        engine.computed_property(target_row_id, "background-color"),
        Some("#2a2a2a")
    );
    println!("O(1) container :hover on 1,102-node tree (10 children): 1 node restyled in {:.1}us", hover_us);

    // Toggling `.selected` (not an ancestor combinator class) ALSO restyles ONLY 1 node!
    engine.add_class(target_row_id, "selected");
    let sel_res = engine.restyle_subtree(1, Some(&mut mason));
    assert_eq!(sel_res.len(), 1);
    assert_eq!(sel_res[0].node_id, target_row_id);

    // Now add a rule with `:hover` on the LEFT side of a descendant combinator: `.row:hover .cell`!
    engine
        .insert_rule("list", ".row:hover .cell { opacity: 0.75; }", 99)
        .unwrap();
    let _ = engine.restyle_subtree(1, Some(&mut mason));
    assert_eq!(engine.node(target_cell_id).unwrap().computed.extra.opacity, Some(0.75));

    // Leaving `:hover` on `.row` #50 MUST now dirty `.row` + all 10 `.cell` children (11 nodes)!
    engine.set_pseudo_state(target_row_id, PseudoState::empty());
    let unhovered = engine.restyle_subtree(1, Some(&mut mason));
    assert_eq!(
        unhovered.len(),
        11,
        "With `.row:hover .cell`, toggling :hover must restyle row + 10 children = 11 nodes, got {}",
        unhovered.len()
    );
    assert_eq!(engine.node(target_cell_id).unwrap().computed.extra.opacity, None);
}

#[test]
fn blocker3_sibling_combinator_and_inherited_var_propagation() {
    let mut engine = CssEngine::new();
    engine.set_stylesheet(
        "sib",
        r#"
        .tab:hover + .tab { margin-left: 8px; }
        .parent:hover { --accent: #ff9900; }
        .child { color: var(--accent, #000000); }
        "#,
    );

    engine.register_node(1, "div", None);
    engine.set_classes(1, "parent");
    engine.register_node(2, "div", None);
    engine.set_classes(2, "tab child");
    engine.register_node(3, "div", None);
    engine.set_classes(3, "tab child");
    engine.append_child(1, 2);
    engine.append_child(1, 3);
    engine.restyle_subtree(1, None);

    // Hovering tab 2 triggers `+ .tab`, so tab 2 AND sibling tab 3 restyle (NOT parent 1).
    engine.set_pseudo_state(2, PseudoState::HOVER);
    let r1 = engine.restyle_subtree(1, None);
    assert_eq!(r1.len(), 2);
    assert_eq!(engine.computed_property(3, "margin-left"), Some("8px"));

    // Hovering `.parent` changes `--accent` (inherited custom property), so children propagate automatically!
    engine.set_pseudo_state(1, PseudoState::HOVER);
    let r2 = engine.restyle_subtree(1, None);
    assert_eq!(r2.len(), 3);
    assert_eq!(engine.computed_property(2, "color"), Some("#ff9900"));
    assert_eq!(engine.computed_property(3, "color"), Some("#ff9900"));
}

// ===========================================================================
// BLOCKER 4: Real `@media` L4 Evaluator + NativeScript Tag Normalization
// ===========================================================================

#[test]
fn blocker4_media_queries_level4_ranges_orientation_aspect_motion_and_units() {
    let phone_portrait = MediaEnv {
        viewport_width: 390.0,
        viewport_height: 844.0,
        root_font_size: 16.0,
        device_scale: 3.0,
        is_dark: false,
        reduced_motion: true,
        media_type: MediaType::Screen,
    };
    let tablet_landscape = MediaEnv {
        viewport_width: 1024.0,
        viewport_height: 768.0,
        root_font_size: 16.0,
        device_scale: 2.0,
        is_dark: true,
        reduced_motion: false,
        media_type: MediaType::Screen,
    };
    let desktop_wide = MediaEnv {
        viewport_width: 1920.0,
        viewport_height: 1080.0,
        root_font_size: 16.0,
        device_scale: 1.0,
        is_dark: true,
        reduced_motion: false,
        media_type: MediaType::Screen,
    };

    // Level 4 range syntax (single and between)
    let r_ge = parse_media_query_list("(width >= 600px)");
    assert!(!r_ge.matches(&phone_portrait));
    assert!(r_ge.matches(&tablet_landscape));

    let r_between = parse_media_query_list("(400px <= width <= 1100px)");
    assert!(!r_between.matches(&phone_portrait));
    assert!(r_between.matches(&tablet_landscape));
    assert!(!r_between.matches(&desktop_wide));

    let r_desc = parse_media_query_list("(1100px >= width >= 400px)");
    assert!(r_desc.matches(&tablet_landscape));
    assert!(!r_desc.matches(&desktop_wide));

    // Height + em/rem units (40em * 16px = 640px, 50rem * 16px = 800px)
    let h_em = parse_media_query_list("(min-height: 50rem)");
    assert!(h_em.matches(&phone_portrait)); // 844 >= 800
    assert!(!h_em.matches(&tablet_landscape)); // 768 < 800

    let w_em = parse_media_query_list("(width >= 40em)");
    assert!(!w_em.matches(&phone_portrait)); // 390 < 640
    assert!(w_em.matches(&tablet_landscape)); // 1024 >= 640

    // Orientation
    let portrait = parse_media_query_list("(orientation: portrait)");
    let landscape = parse_media_query_list("(orientation: landscape)");
    assert!(portrait.matches(&phone_portrait));
    assert!(!landscape.matches(&phone_portrait));
    assert!(landscape.matches(&tablet_landscape));

    // Aspect ratio (4/3 = 1.333, 16/9 = 1.777)
    let wide_ar = parse_media_query_list("(aspect-ratio >= 16/9)");
    assert!(!wide_ar.matches(&tablet_landscape));
    assert!(wide_ar.matches(&desktop_wide));

    let ar_between = parse_media_query_list("(1/1 <= aspect-ratio <= 3/2)");
    assert!(!ar_between.matches(&phone_portrait));
    assert!(ar_between.matches(&tablet_landscape)); // 1024/768 = 1.333
    assert!(!ar_between.matches(&desktop_wide)); // 1.777

    // prefers-color-scheme & prefers-reduced-motion
    let dark_and_no_motion = parse_media_query_list(
        "screen and (prefers-color-scheme: dark) and (prefers-reduced-motion: no-preference)",
    );
    assert!(!dark_and_no_motion.matches(&phone_portrait));
    assert!(dark_and_no_motion.matches(&tablet_landscape));

    let reduced = parse_media_query_list("(prefers-reduced-motion: reduce)");
    assert!(reduced.matches(&phone_portrait));
    assert!(!reduced.matches(&tablet_landscape));

    // `not` negation, `or` inside parens, comma-separated OR lists, `not print`
    let not_print = parse_media_query_list("not print");
    assert!(not_print.matches(&phone_portrait));
    let print_only = parse_media_query_list("print");
    assert!(!print_only.matches(&phone_portrait));

    let comma_or = parse_media_query_list("(max-width: 400px), (width >= 1600px)");
    assert!(comma_or.matches(&phone_portrait));
    assert!(!comma_or.matches(&tablet_landscape));
    assert!(comma_or.matches(&desktop_wide));

    let not_cond = parse_media_query_list("screen and (not (prefers-color-scheme: dark))");
    assert!(not_cond.matches(&phone_portrait));
    assert!(!not_cond.matches(&tablet_landscape));

    // End-to-end inside CssEngine with reactive viewport/motion/scheme updates
    let mut engine = CssEngine::new();
    engine.set_stylesheet(
        "resp",
        r#"
        .box { width: 100px; }
        @media (400px <= width <= 900px) and (orientation: landscape) {
            .box { width: 500px; }
        }
        @media (prefers-reduced-motion: reduce) {
            .box { transition: none; }
        }
        "#,
    );
    engine.register_node(1, "div", None);
    engine.set_classes(1, "box");

    engine.set_viewport_size(800.0, 600.0, 1.0);
    engine.set_reduced_motion(true);
    engine.restyle_subtree(1, None);
    assert_eq!(engine.computed_property(1, "width"), Some("500px"));
    assert_eq!(engine.computed_property(1, "transition"), Some("none"));

    // Flip to portrait (width 600, height 800) and disable reduced motion
    engine.set_viewport_size(600.0, 800.0, 1.0);
    engine.set_reduced_motion(false);
    engine.restyle_subtree(1, None);
    assert_eq!(engine.computed_property(1, "width"), Some("100px"));
    assert_eq!(engine.computed_property(1, "transition"), None);
}

#[test]
fn blocker4_nativescript_hyphen_stripped_tag_matching() {
    let mut engine = CssEngine::new();
    engine.set_stylesheet(
        "ns",
        r#"
        stack-layout { display: flex; flex-direction: column; }
        StackLayout > Label { color: #112233; }
        grid-layout > label:first-of-type { font-weight: 700; }
        "#,
    );

    engine.register_node(1, "StackLayout", None);
    engine.register_node(2, "label", None);
    engine.register_node(3, "GridLayout", None);
    engine.register_node(4, "Label", None);
    engine.append_child(1, 2);
    engine.append_child(1, 3);
    engine.append_child(3, 4);

    engine.restyle_subtree(1, None);

    // `StackLayout` node matches `stack-layout` selector!
    assert_eq!(engine.computed_property(1, "display"), Some("flex"));
    assert_eq!(engine.computed_property(1, "flex-direction"), Some("column"));
    // `label` child of `StackLayout` matches `StackLayout > Label`!
    assert_eq!(engine.computed_property(2, "color"), Some("#112233"));
    // `Label` child of `GridLayout` matches `grid-layout > label:first-of-type`!
    assert_eq!(engine.computed_property(4, "font-weight"), Some("700"));

    // querySelector also matches hyphen-stripped NativeScript tags!
    assert_eq!(engine.query_selector(1, "grid-layout").unwrap(), Some(3));
    assert_eq!(engine.query_selector(1, "GridLayout > Label").unwrap(), Some(4));

    // Targeted insertRule invalidation hits `StackLayout` when inserting `stack-layout`!
    engine
        .insert_rule("ns", "stack-layout { padding: 12px; }", 99)
        .unwrap();
    let upd = engine.restyle_subtree(1, None);
    assert!(upd.iter().any(|r| r.node_id == 1));
    assert_eq!(engine.computed_property(1, "padding"), Some("12px"));
}

// ===========================================================================
// STEP 3: 920-byte `apply_block()` Adapter Parity (color-mix, calc, outline,
// scroll-snap, 3D perspective, grid, rest)
// ===========================================================================

#[test]
fn step3_apply_block_920b_color_mix_mixed_calc_outline_scroll_snap_3d_and_grid() {
    let mut mason = Mason::new();
    let node_m = mason.create_node();

    let mut engine = CssEngine::new();
    engine.set_stylesheet(
        "modern",
        r#"
        .modern {
            --brand: #ff0000;
            --accent: #0000ff;
            display: grid;
            grid-template-columns: 1fr 2fr;
            grid-column: 1 / 3;
            background-color: color-mix(in srgb, var(--brand) 50%, var(--accent));
            width: calc(100% - 20px);
            height: clamp(100px, 50%, 400px);
            order: 5;
            outline: 2px solid #00ff00;
            outline-offset: 4px;
            scroll-snap-type: x mandatory;
            perspective: 800px;
            transform-style: preserve-3d;
            backface-visibility: hidden;
            filter: blur(4px);
            box-shadow: 0 4px 12px rgba(0, 0, 0, 0.25);
            font-family: "Inter", sans-serif;
            transition: opacity 200ms ease;
        }
        "#,
    );

    engine.register_node(1, "div", Some(node_m.id()));
    engine.set_classes(1, "modern");
    let res = engine.restyle_subtree(1, Some(&mut mason));
    assert_eq!(res.len(), 1);

    let buf = style_bytes(&mason, node_m.id());
    // color-mix(in srgb, #ff0000 50%, #0000ff) -> #800080 (0xFF800080)
    let expected_mix = parse_color("color-mix(in srgb, #ff0000 50%, #0000ff)", None).unwrap();
    assert_eq!(read_u32_le(&buf, StyleKeys::BACKGROUND_COLOR), expected_mix);

    // Mixed `% + px` calc(100% - 20px) in 920B `WIDTH_CALC_LENGTH` slot!
    assert_eq!(buf[StyleKeys::WIDTH_TYPE as usize] as i8, CALC_TYPE);
    assert_eq!(read_f32_le(&buf, StyleKeys::WIDTH_VALUE), 1.0);
    assert_eq!(read_f32_le(&buf, StyleKeys::WIDTH_CALC_LENGTH), -20.0);

    // 920B `order`, `outline`, `scroll-snap`, `3D perspective` slots!
    assert_eq!(read_i32_le(&buf, StyleKeys::ORDER), 5);
    assert_eq!(read_f32_le(&buf, StyleKeys::OUTLINE_WIDTH), 2.0);
    assert_eq!(read_u32_le(&buf, StyleKeys::OUTLINE_COLOR), 0xFF00_FF00);
    assert_eq!(read_f32_le(&buf, StyleKeys::OUTLINE_OFFSET), 4.0);
    assert_eq!(
        buf[StyleKeys::SCROLL_SNAP_TYPE as usize] as i8,
        SCROLL_SNAP_X | SCROLL_SNAP_MANDATORY
    );
    assert_eq!(read_f32_le(&buf, StyleKeys::PERSPECTIVE), 800.0);
    assert_eq!(
        (buf[StyleKeys::SPACE_3D as usize] as i8) & (SPACE_PRESERVE | SPACE_HIDDEN_BACK),
        SPACE_PRESERVE | SPACE_HIDDEN_BACK
    );

    // CSS Grid applied directly on `mason_core::Style`!
    mason.with_style(node_m.id(), |s| {
        assert_eq!(s.get_grid_template_columns_css(), Some("1fr 2fr"));
    });

    // Non-buffer properties cleanly exposed via `ExtraComputedStyle` & `rest`!
    let extra = &engine.node(1).unwrap().computed.extra;
    assert_eq!(extra.font_family.as_deref(), Some("\"Inter\", sans-serif"));
    assert_eq!(extra.filter.as_deref(), Some("blur(4px)"));
    assert_eq!(
        extra.box_shadow.as_deref(),
        Some("0 4px 12px rgba(0, 0, 0, 0.25)")
    );
    assert_eq!(extra.transition.as_deref(), Some("opacity 200ms ease"));
    assert!(extra.rest.iter().any(|(k, _)| k == "font-family"));
    assert!(extra.rest.iter().any(|(k, _)| k == "filter"));
}

// ===========================================================================
// STEP 5: Malformed CSS Zero-Panic Fuzzing
// ===========================================================================

#[test]
fn step5_malformed_css_never_panics() {
    let nasty_inputs = [
        "",
        "{{{}}}",
        "@layer ; @layer a, b { .x { color: red; } } @layer 123 { .y {} } @layer initial { .z {} }",
        "@media (width >= ???) and (400px <= width >= 900px), not { .a { width: calc(10px / 0); } }",
        ".a { color: var(--x, \"unterminated\\é); background: var(--y, var(--z",
        ".a:nth-child(bogus) { color: rgb(999, -1, ???); }",
        ":not() :is() :where() :has(>>>) { display: ; }",
        "@keyframes { 0% { opacity: ; } }",
        "@font-face { font-family: '' ; src: ; }",
        "div[data-x^=\"ééé\"] { --a: var(--a); color: var(--a); }",
        "a > > + ~ .b..c##d { width: min(max(clamp(1px))); }",
    ];

    let mut engine = CssEngine::new();
    engine.register_node(1, "div", None);
    engine.set_classes(1, "a b c x y z");
    engine.set_attribute(1, "data-x", "é");

    for (i, css) in nasty_inputs.iter().enumerate() {
        let _ = parse_stylesheet(css);
        let _ = parse_media_query_list(css);
        engine.set_stylesheet(&format!("fuzz-{i}"), css);
        engine.set_inline_style(1, css);
        let _ = engine.restyle_subtree(1, None);
    }
}

// ===========================================================================
// REGRESSIONS: Security DoS, Nesting, :has(), Invalidation, Layers, Media, Values
// ===========================================================================

#[test]
fn regression_nesting_universal_and_non_head_ampersand() {
    let mut e = CssEngine::new();
    e.set_stylesheet(
        "s",
        ".parent { * { color: #ff0000; } } \
         .box { *.child { color: #00ff00; } } \
         .card { .sub & { color: #0000ff; } } \
         .x { color: #ff0000 !important /* comment */; @media (min-width: 100px) { background-color: #00ff00; } } \
         .x { color: #0000ff; }",
    );
    e.register_node(1, "div", None);
    e.set_classes(1, "parent");
    e.register_node(2, "span", None);
    e.append_child(1, 2);

    e.register_node(3, "div", None);
    e.set_classes(3, "box child");
    e.register_node(4, "div", None);
    e.set_classes(4, "box");
    e.register_node(5, "span", None);
    e.set_classes(5, "child");
    e.append_child(4, 5);

    e.register_node(6, "div", None);
    e.set_classes(6, "sub");
    e.register_node(7, "div", None);
    e.set_classes(7, "card");
    e.append_child(6, 7);

    e.register_node(8, "div", None);
    e.set_classes(8, "card");
    e.register_node(9, "div", None);
    e.set_classes(9, "sub");
    e.register_node(10, "span", None);
    e.append_child(8, 9);
    e.append_child(9, 10);

    e.register_node(11, "div", None);
    e.set_classes(11, "x");

    for root in [1, 3, 4, 6, 8, 11] {
        e.restyle_subtree(root, None);
    }
    assert_eq!(e.computed_property(1, "color"), None);
    assert_eq!(e.computed_property(2, "color"), Some("#ff0000"));
    assert_eq!(e.computed_property(3, "color"), None);
    assert_eq!(e.computed_property(5, "color"), Some("#00ff00"));
    assert_eq!(e.computed_property(7, "color"), Some("#0000ff"));
    assert_eq!(e.computed_property(10, "color"), None);
    assert_eq!(e.computed_property(11, "color"), Some("#ff0000"));
    assert_eq!(e.computed_property(11, "background-color"), Some("#00ff00"));
}

#[test]
fn regression_has_child_chains_scope_bound_and_siblings() {
    let mut e = CssEngine::new();
    e.set_stylesheet(
        "s",
        r#"
        .card:has(> .header > .title) { color: #ff0000; }
        .outer .scope-card:has(.outer .inner) { background-color: #00ff00; }
        .a:has(+ .b) { border-color: #0000ff; }
        .a:has(~ .c) { outline-color: #ffff00; }
        "#,
    );
    // card(1) > .header(2) > .title(3)
    e.register_node(1, "div", None);
    e.set_classes(1, "card");
    e.register_node(2, "div", None);
    e.set_classes(2, "header");
    e.register_node(3, "div", None);
    e.set_classes(3, "title");
    e.append_child(1, 2);
    e.append_child(2, 3);
    // .header.card(4) > .title(5) MUST NOT match
    e.register_node(4, "div", None);
    e.set_classes(4, "header card");
    e.register_node(5, "div", None);
    e.set_classes(5, "title");
    e.append_child(4, 5);
    // .outer(6) > .scope-card(7) > .inner(8) MUST NOT match
    e.register_node(6, "div", None);
    e.set_classes(6, "outer");
    e.register_node(7, "div", None);
    e.set_classes(7, "scope-card");
    e.register_node(8, "div", None);
    e.set_classes(8, "inner");
    e.append_child(6, 7);
    e.append_child(7, 8);
    // parent(9) > [.a(10), .b(11), .c(12)]
    e.register_node(9, "div", None);
    e.register_node(10, "div", None);
    e.set_classes(10, "a");
    e.register_node(11, "div", None);
    e.set_classes(11, "b");
    e.register_node(12, "div", None);
    e.set_classes(12, "c");
    e.append_child(9, 10);
    e.append_child(9, 11);
    e.append_child(9, 12);

    for root in [1, 4, 6, 9] {
        e.restyle_subtree(root, None);
    }
    assert_eq!(e.computed_property(1, "color"), Some("#ff0000"));
    assert_eq!(e.computed_property(4, "color"), None);
    assert_eq!(e.computed_property(7, "background-color"), None);
    assert_eq!(e.computed_property(10, "border-color"), Some("#0000ff"));
    assert_eq!(e.computed_property(10, "outline-color"), Some("#ffff00"));
}

#[test]
fn regression_incremental_invalidation_has_structural_sibling_and_reparent() {
    // 1. :has() append / remove / reparent
    let mut e = CssEngine::new();
    e.set_stylesheet("s", ".card:has(.badge) { border-color: #ff0000; }");
    e.register_node(1, "div", None);
    e.set_classes(1, "card");
    e.register_node(2, "span", None);
    e.set_classes(2, "badge");
    e.register_node(3, "div", None);
    e.set_classes(3, "card");
    e.restyle_subtree(1, None);
    e.restyle_subtree(3, None);
    assert_eq!(e.computed_property(1, "border-color"), None);
    e.append_child(1, 2);
    e.restyle_subtree(1, None);
    assert_eq!(e.computed_property(1, "border-color"), Some("#ff0000"));
    // Reparent badge from card 1 to card 3
    e.append_child(3, 2);
    e.restyle_subtree(1, None);
    e.restyle_subtree(3, None);
    assert_eq!(e.computed_property(1, "border-color"), None);
    assert_eq!(e.computed_property(3, "border-color"), Some("#ff0000"));

    // 2. .a:has(.b) .d and .a:has(.b) + .c
    let mut e = CssEngine::new();
    e.set_stylesheet(
        "s",
        ".a:has(.b) .d { color: #00ff00; } .a:has(.b) + .c { color: #0000ff; }",
    );
    for (id, cls) in [(1, ""), (2, "a"), (3, ""), (4, "d"), (5, "c")] {
        e.register_node(id, "div", None);
        if !cls.is_empty() {
            e.set_classes(id, cls);
        }
    }
    e.append_child(1, 2);
    e.append_child(2, 3);
    e.append_child(2, 4);
    e.append_child(1, 5);
    e.restyle_subtree(1, None);
    e.add_class(3, "b");
    e.restyle_subtree(1, None);
    assert_eq!(e.computed_property(4, "color"), Some("#00ff00"));
    assert_eq!(e.computed_property(5, "color"), Some("#0000ff"));

    // 3. li:first-child .label and .row:last-child .label
    let mut e = CssEngine::new();
    e.set_stylesheet(
        "s",
        "li:first-child .label { color: #ff0000; } li:last-child .label { background-color: #00ff00; }",
    );
    e.register_node(1, "ul", None);
    e.register_node(2, "li", None);
    e.register_node(3, "li", None);
    e.register_node(4, "span", None);
    e.set_classes(4, "label");
    e.register_node(5, "span", None);
    e.set_classes(5, "label");
    e.append_child(1, 2);
    e.append_child(2, 5);
    e.append_child(1, 3);
    e.append_child(3, 4);
    e.restyle_subtree(1, None);
    assert_eq!(e.computed_property(4, "color"), None);
    assert_eq!(e.computed_property(4, "background-color"), Some("#00ff00"));
    e.remove_child(1, 2);
    e.restyle_subtree(1, None);
    assert_eq!(e.computed_property(4, "color"), Some("#ff0000"));

    // 4. .a + .b after insert_before / remove_child
    let mut e = CssEngine::new();
    e.set_stylesheet("s", ".a + .b { color: #ff0000; }");
    e.register_node(1, "div", None);
    e.register_node(2, "div", None);
    e.set_classes(2, "a");
    e.register_node(3, "div", None);
    e.set_classes(3, "b");
    e.append_child(1, 3);
    e.restyle_subtree(1, None);
    assert_eq!(e.computed_property(3, "color"), None);
    e.insert_before(1, 2, Some(3));
    e.restyle_subtree(1, None);
    assert_eq!(e.computed_property(3, "color"), Some("#ff0000"));
    e.remove_child(1, 2);
    e.restyle_subtree(1, None);
    assert_eq!(e.computed_property(3, "color"), None);
}

#[test]
fn regression_layer_insert_rule_order_and_media_gating() {
    let mut e = CssEngine::new();
    e.set_stylesheet(
        "s",
        "@layer theme { .x { color: #0000ff; } } @layer base { .x { color: #ff0000; } }",
    );
    e.register_node(1, "div", None);
    e.set_classes(1, "x");
    e.restyle_subtree(1, None);
    assert_eq!(e.computed_property(1, "color"), Some("#ff0000"));
    e.insert_rule("s", "@layer base, theme;", 0).unwrap();
    e.restyle_subtree(1, None);
    assert_eq!(e.computed_property(1, "color"), Some("#0000ff"));

    // Non-matching @media must NOT declare global layer order, until viewport matches.
    let mut e2 = CssEngine::new();
    e2.set_stylesheet(
        "s",
        r#"
        @media (min-width: 99999px) { @layer second, first; }
        @layer first { .x { color: #ff0000; } }
        @layer second { .x { color: #00ff00; } }
        "#,
    );
    e2.register_node(1, "div", None);
    e2.set_classes(1, "x");
    e2.restyle_subtree(1, None);
    assert_eq!(e2.computed_property(1, "color"), Some("#00ff00"));
    e2.set_viewport(100_000.0, 1.0);
    e2.restyle_subtree(1, None);
    assert_eq!(e2.computed_property(1, "color"), Some("#ff0000"));
}

#[test]
fn regression_dom_class_style_attrs_and_media_syntax() {
    let mut e = CssEngine::new();
    e.register_node(1, "div", None);
    e.set_attribute(1, "class", "btn primary");
    e.set_attribute(1, "style", "color: red");
    e.set_attribute(1, "id", "hero");
    assert_eq!(e.matches_selector(1, r#"[id="hero"]"#), Ok(true));
    assert_eq!(e.matches_selector(1, r#"[class~="btn"]"#), Ok(true));
    assert_eq!(e.matches_selector(1, "[class]"), Ok(true));
    assert_eq!(e.matches_selector(1, r#"[style*="color"]"#), Ok(true));

    let env = MediaEnv {
        viewport_width: 320.0,
        ..MediaEnv::default()
    };
    assert!(!parse_media_query_list("(min-width: 99999px),").matches(&env));
    assert!(!parse_media_query_list(", (min-width: 99999px)").matches(&env));
    assert!(!parse_media_query_list(",").matches(&env));
    assert!(!parse_media_query_list("screen and (min-width: 99999px) or (min-width: 1px)").matches(&env));
    assert!(parse_media_query_list("screen and ((min-width: 99999px) or (min-width: 1px))").matches(&env));
}

#[test]
fn regression_var_injection_background_current_color_font_keywords_and_border_none() {
    let mut mason = Mason::new();
    let n1 = mason.create_node();
    let n2 = mason.create_node();
    let n3 = mason.create_node();
    let n4 = mason.create_node();
    let mut e = CssEngine::new();
    e.set_stylesheet(
        "s",
        r#"
        .inj { background-color: #ff0000; a-prop: var(--bad); padding-top: 20px; }
        .cur { color: #ff0000; background: currentColor; }
        .big { font-size: xx-large; padding-top: 1em; }
        .noborder { width: 100px; height: 100px; box-sizing: content-box; border-top-width: 10px; border-top-style: none; border-bottom: none; }
        "#,
    );
    e.register_node(1, "div", Some(n1.id()));
    e.set_classes(1, "inj");
    e.set_inline_property(1, "--bad", "x; background-color: #00ff00");
    e.register_node(2, "div", Some(n2.id()));
    e.set_classes(2, "cur");
    e.register_node(3, "div", Some(n3.id()));
    e.set_classes(3, "big");
    e.register_node(4, "div", Some(n4.id()));
    e.set_classes(4, "noborder");

    for id in [1, 2, 3, 4] {
        e.restyle_subtree(id, Some(&mut mason));
    }

    // 1. No declaration injection or swallowing via var()
    let b1 = style_bytes(&mason, n1.id());
    assert_eq!(read_u32_le(&b1, StyleKeys::BACKGROUND_COLOR), 0xFFFF_0000);
    assert_eq!(read_f32_le(&b1, StyleKeys::PADDING_TOP_VALUE), 20.0);

    // 2. background: currentColor resolves from element's own color even without parent color
    let b2 = style_bytes(&mason, n2.id());
    assert_eq!(b2[StyleKeys::BACKGROUND_COLOR_STATE as usize], 1);
    assert_eq!(read_u32_le(&b2, StyleKeys::BACKGROUND_COLOR), 0xFFFF_0000);
    assert_eq!(e.node(2).unwrap().computed.background_color, Some(0xFFFF_0000));

    // 3. font-size: xx-large writes 32px to buffer
    let b3 = style_bytes(&mason, n3.id());
    assert_eq!(read_f32_le(&b3, StyleKeys::FONT_SIZE), 32.0);
    assert_eq!(b3[StyleKeys::FONT_SIZE_STATE as usize], 1);
    assert_eq!(read_f32_le(&b3, StyleKeys::PADDING_TOP_VALUE), 32.0);

    // 4. border-top-style: none and border-bottom: none compute 0 layout border
    mason.compute_wh(n4.id(), 400.0, 400.0);
    let l4 = mason.layout_raw(n4.id());
    assert_eq!(l4.border.top, 0.0);
    assert_eq!(l4.border.bottom, 0.0);
    assert_eq!(l4.size.height, 100.0);
}

#[test]
fn regression_dos_guards_billion_laughs_selector_explosion_nesting_and_cycles() {
    // 1. Billion-laughs var() DoS is bounded by MAX_VAR_EXPANSIONS / MAX_VAR_OUTPUT_BYTES
    let mut vars = mason_css::CustomProps::new();
    vars.insert("--v0".into(), "aaaaaaaaaa".into());
    for i in 1..=20 {
        vars.insert(format!("--v{i}"), format!("var(--v{p}) var(--v{p})", p = i - 1));
    }
    let res = mason_css::resolve_vars("var(--v20)", &vars);
    assert!(res.is_empty(), "billion laughs var() should abort cleanly");

    // 2. Combinatorial nested selector explosion is capped at 256
    let list = (0..20).map(|i| format!(".c{i}")).collect::<Vec<_>>().join(", ");
    let sheet = parse_stylesheet(&format!("{list} {{ {list} {{ {list} {{ color: red; }} }} }}"));
    for rule in &sheet.rules {
        assert!(rule.selectors.len() <= 256);
    }

    // 3. Deep nesting in rules, @media, :is(), and media parens never overflows stack
    let deep_rules = format!("{}color: red;{}", ".a { ".repeat(150), " }".repeat(150));
    let _ = parse_stylesheet(&deep_rules);
    let deep_media = format!("{}.a {{ color: red; }}{}", "@media (min-width: 1px) { ".repeat(150), " }".repeat(150));
    let _ = parse_stylesheet(&deep_media);
    let deep_is = format!("{}.a{}", ":is(".repeat(150), ")".repeat(150));
    assert!(mason_css::parse_selector_list(&deep_is).is_err());
    let deep_mp = format!("{}(min-width: 1px){}", "(".repeat(150), ")".repeat(150));
    assert!(!parse_media_query_list(&deep_mp).matches(&MediaEnv::default()));

    // 4. DOM self/ancestor cycles in append_child and insert_before are rejected
    let mut e = CssEngine::new();
    e.register_node(1, "div", None);
    e.register_node(2, "div", None);
    e.append_child(1, 2);
    e.append_child(2, 1); // cycle! must be ignored
    e.append_child(1, 1); // self-cycle! must be ignored
    e.insert_before(2, 1, None); // cycle! must be ignored
    assert_eq!(e.node(1).unwrap().parent, None);
    assert_eq!(e.node(2).unwrap().parent, Some(1));
    assert_eq!(e.node(1).unwrap().children, vec![2]);
    assert!(e.node(2).unwrap().children.is_empty());
    e.restyle_subtree(1, None);
}
