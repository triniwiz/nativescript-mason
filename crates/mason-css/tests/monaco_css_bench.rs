use mason_core::style::StyleKeys;
use mason_core::Mason;
use mason_css::{
    eval_calc, parse_color, parse_stylesheet, resolve_vars, CssEngine, CustomProps, PseudoElement,
    PseudoState,
};
use std::path::{Path, PathBuf};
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

fn collect_css_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_css_files(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("css") {
            out.push(p);
        }
    }
}

#[test]
fn selector_specificity_combinators_and_pseudos() {
    let mut engine = CssEngine::new();
    engine.set_stylesheet(
        "base",
        r#"
        :where(.monaco-editor .view-line) { color: #111111; }
        .view-line { color: #222222; position: absolute; width: 100%; }
        .monaco-editor > .lines > .view-line:not(.disabled) { color: #333333; }
        .view-line:hover { background-color: rgba(255, 255, 255, 0.1); }
        .view-line + .view-line { margin-top: 2px; }
        .view-line[data-lang^="type" i] { font-weight: 700; }
        .view-line:nth-child(2n+1) { z-index: 5; }
        .view-line::before { content: "→"; color: #ff0000; }
        #active-line { color: #abcdef; }
        "#,
    );

    // Tree: 1(div.monaco-editor) -> 2(div.lines) -> [3(div.view-line), 4(div.view-line#active-line)]
    engine.register_node(1, "div", None);
    engine.set_classes(1, "monaco-editor");

    engine.register_node(2, "div", None);
    engine.set_classes(2, "lines");
    engine.append_child(1, 2);

    engine.register_node(3, "div", None);
    engine.set_classes(3, "view-line");
    engine.set_attribute(3, "data-lang", "TypeScript");
    engine.set_pseudo_state(3, PseudoState::HOVER);
    engine.append_child(2, 3);

    engine.register_node(4, "div", None);
    engine.set_classes(4, "view-line");
    engine.set_id(4, Some("active-line"));
    engine.append_child(2, 4);

    engine.restyle_subtree(1, None);

    // Node 3: `.monaco-editor > .lines > .view-line:not(.disabled)` (0,4,0) beats `.view-line` (0,1,0) & `:where(...)` (0,0,0)
    assert_eq!(engine.computed_property(3, "color"), Some("#333333"));
    assert_eq!(engine.computed_property(3, "font-weight"), Some("700"));
    assert_eq!(engine.computed_property(3, "z-index"), Some("5"));
    assert_eq!(engine.computed_property(3, "margin-top"), None);
    assert_eq!(
        engine.node(3).unwrap().computed.background_color,
        Some(0x1AFF_FFFF)
    );

    // Node 4: `#active-line` (1,0,0) beats class selectors; `+` matches sibling 3
    assert_eq!(engine.computed_property(4, "color"), Some("#abcdef"));
    assert_eq!(engine.computed_property(4, "margin-top"), Some("2px"));
    assert_eq!(engine.computed_property(4, "z-index"), None);

    // Pseudo-element ::before
    let before = engine
        .compute_pseudo_element_style(3, &PseudoElement::Before)
        .expect("::before should match");
    assert_eq!(before.extra.content.as_deref(), Some("\"→\""));
    assert_eq!(before.color, Some(0xFFFF_0000));

    // DOM querySelector / querySelectorAll
    assert_eq!(
        engine.query_selector(1, ".view-line[data-lang^='type' i]").unwrap(),
        Some(3)
    );
    assert_eq!(
        engine.query_selector_all(1, ".monaco-editor .view-line").unwrap(),
        vec![3, 4]
    );
}

#[test]
fn custom_property_inheritance_var_fallbacks_and_calc() {
    let mut vars = CustomProps::new();
    vars.insert("--vscode-editor-foreground".into(), "#d4d4d4".into());
    vars.insert("--alias".into(), "var(--vscode-editor-foreground)".into());
    vars.insert("--cycle-a".into(), "var(--cycle-b)".into());
    vars.insert("--cycle-b".into(), "var(--cycle-a)".into());

    assert_eq!(resolve_vars("var(--alias)", &vars), "#d4d4d4");
    assert_eq!(
        resolve_vars("var(--missing, var(--alias, #000))", &vars),
        "#d4d4d4"
    );
    assert_eq!(resolve_vars("var(--cycle-a, #ff00ff)", &vars), "#ff00ff");
    assert_eq!(eval_calc("calc(10px + 2em)", 14.0, 16.0), Some((38.0, false)));
    assert_eq!(eval_calc("calc(50% - 10%)", 14.0, 16.0), Some((0.4, true)));
    assert_eq!(parse_color("#569cd6", None), Some(0xFF56_9CD6));
    assert_eq!(parse_color("#1e1e1ecc", None), Some(0xCC1E_1E1E));
    assert_eq!(parse_color("hsl(120, 100%, 50%)", None), Some(0xFF00_FF00));
}

#[test]
fn writes_resolved_styles_directly_into_mason_style_arena() {
    let mut mason = Mason::new();
    let root_m = mason.create_node();
    let child_m = mason.create_node();
    mason.append_node(root_m.id(), &[child_m.id()]);

    let mut engine = CssEngine::new();
    engine.set_stylesheet(
        "theme",
        r#"
        .monaco-editor.vs-dark {
            --vscode-editor-background: #1e1e1e;
            --vscode-editor-foreground: #d4d4d4;
            --vscode-keyword: #569cd6;
            display: flex;
            flex-direction: column;
            background-color: var(--vscode-editor-background);
            color: var(--vscode-editor-foreground);
            font-size: 14px;
        }
        .mtk6 {
            color: var(--vscode-keyword);
            font-weight: bold;
            font-style: italic;
            white-space: pre;
            z-index: 12;
            visibility: visible;
            border-radius: 4px;
            opacity: 0.9;
        }
        "#,
    );

    engine.register_node(1, "div", Some(root_m.id()));
    engine.set_classes(1, "monaco-editor vs-dark");
    engine.register_node(2, "span", Some(child_m.id()));
    engine.set_classes(2, "mtk6");
    engine.append_child(1, 2);

    let restyled = engine.restyle_subtree(1, Some(&mut mason));
    assert_eq!(restyled.len(), 2);

    // Verify Mason 744-byte StyleArena directly!
    let root_buf = style_bytes(&mason, root_m.id());
    assert_eq!(read_u32_le(&root_buf, StyleKeys::BACKGROUND_COLOR), 0xFF1E_1E1E);
    assert_eq!(read_u32_le(&root_buf, StyleKeys::FONT_COLOR), 0xFFD4_D4D4);

    let child_buf = style_bytes(&mason, child_m.id());
    assert_eq!(read_u32_le(&child_buf, StyleKeys::FONT_COLOR), 0xFF56_9CD6);
    assert_eq!(read_i32_le(&child_buf, StyleKeys::FONT_WEIGHT), 700);
    assert_eq!(child_buf[StyleKeys::FONT_STYLE_TYPE as usize], 1); // Italic
    assert_eq!(child_buf[StyleKeys::WHITE_SPACE as usize], 1); // Pre
    assert_eq!(read_i32_le(&child_buf, StyleKeys::Z_INDEX), 12);
    assert_eq!(engine.node(2).unwrap().computed.extra.opacity, Some(0.9));

    // Verify dynamic CSSStyleSheet.insertRule targeted invalidation:
    // Updating `.mtk6` should dirty ONLY node 2 (not node 1).
    engine
        .insert_rule("theme", ".mtk6 { color: #c586c0; }", 99)
        .unwrap();
    let updated = engine.restyle_subtree(1, Some(&mut mason));
    assert_eq!(updated.len(), 1);
    assert_eq!(updated[0].node_id, 2);
    let child_buf2 = style_bytes(&mason, child_m.id());
    assert_eq!(read_u32_le(&child_buf2, StyleKeys::FONT_COLOR), 0xFFC5_86C0);
}

#[test]
fn parses_all_67_monaco_css_files_zero_errors() {
    let vscode_editor = PathBuf::from(
        "/Users/nstudio/Documents/github/nstudio/ns-vs-code/vendor/vscode/src/vs/editor",
    );
    if !vscode_editor.exists() {
        eprintln!("Skipping Monaco CSS audit: vendor/vscode not found at {:?}", vscode_editor);
        return;
    }

    let mut files = Vec::new();
    collect_css_files(&vscode_editor, &mut files);
    files.sort();
    assert!(
        files.len() >= 65,
        "Expected >= 65 Monaco CSS files, found {}",
        files.len()
    );

    let t0 = Instant::now();
    let mut total_rules = 0usize;
    let mut total_keyframes = 0usize;
    let mut total_errors = 0usize;

    for f in &files {
        let css = std::fs::read_to_string(f).expect("read css");
        let sheet = parse_stylesheet(&css);
        if sheet.parse_errors > 0 {
            eprintln!("Parse errors ({}) in {:?}", sheet.parse_errors, f);
        }
        total_errors += sheet.parse_errors;
        total_rules += sheet.rules.len();
        total_keyframes += sheet.keyframes.len();
    }
    let elapsed = t0.elapsed();

    println!(
        "Parsed {} real Monaco CSS files: {} rules, {} @keyframes, {} errors in {:.2}ms",
        files.len(),
        total_rules,
        total_keyframes,
        total_errors,
        elapsed.as_secs_f64() * 1000.0
    );

    assert_eq!(total_errors, 0, "All real Monaco CSS files must parse with 0 errors");
    assert!(total_rules > 700, "Expected >700 parsed rules, got {}", total_rules);
    assert_eq!(
        total_keyframes, 6,
        "Expected all 6 active @keyframes rules in vs/editor (fadeIn, fadeOut, fadein, monaco-cursor-smooth/phase/expand), got {}",
        total_keyframes
    );
}

#[test]
fn restyles_1000_monaco_spans_under_2ms() {
    let vscode_editor = PathBuf::from(
        "/Users/nstudio/Documents/github/nstudio/ns-vs-code/vendor/vscode/src/vs/editor",
    );

    let mut engine = CssEngine::new();
    let mut loaded_files = 0usize;
    if vscode_editor.exists() {
        let mut files = Vec::new();
        collect_css_files(&vscode_editor, &mut files);
        files.sort();
        for (i, f) in files.iter().enumerate() {
            let css = std::fs::read_to_string(f).unwrap();
            let errs = engine.set_stylesheet(&format!("monaco-{i}"), &css);
            assert_eq!(errs, 0);
            loaded_files += 1;
        }
    }

    // Load Monaco `vs-dark` theme variables + `.mtk1`..`.mtk30` token palette.
    let mut vs_dark = String::from(
        r#"
        .monaco-editor.vs-dark {
            --vscode-editor-background: #1e1e1e;
            --vscode-editor-foreground: #d4d4d4;
            --vscode-editorLineNumber-foreground: #858585;
            --vscode-editorCursor-foreground: #aeafad;
            --vscode-editor-selectionBackground: #264f78;
            --vscode-editor-lineHighlightBackground: #282828;
            background-color: var(--vscode-editor-background);
            color: var(--vscode-editor-foreground);
            font-family: "Menlo", "Monaco", monospace;
            font-size: 13px;
            line-height: 19px;
        }
        "#,
    );
    let palette = [
        "#d4d4d4", "#808080", "#6a9955", "#569cd6", "#9cdcfe", "#ce9178", "#b5cea8", "#dcdcaa",
        "#4ec9b0", "#c586c0", "#d7ba7d", "#f44747", "#4fc1ff", "#d16969", "#c8c8c8",
    ];
    for i in 1..=30 {
        let col = palette[(i - 1) % palette.len()];
        vs_dark.push_str(&format!(".mtk{i} {{ color: {col}; }}\n"));
    }
    assert_eq!(engine.set_stylesheet("vs-dark-tokens", &vs_dark), 0);

    // Build realistic Monaco editor DOM backed by live `mason_core::Mason` nodes:
    // .monaco-editor.vs-dark > .overflow-guard > .monaco-scrollable-element > .lines-content > .view-lines
    //   > 100 x .view-line > 10 x span.mtk*  (= 1,105 nodes, 1,000 token spans!)
    let mut mason = Mason::with_capacity(1200);
    let mut keep_alive: Vec<mason_core::NodeRef> = Vec::with_capacity(1200);
    let mut make_el = |eng: &mut CssEngine,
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

    let n_editor = make_el(&mut engine, &mut mason, 1, "div", "monaco-editor vs-dark", None);
    let n_guard = make_el(&mut engine, &mut mason, 2, "div", "overflow-guard", Some((1, n_editor)));
    let n_scroll = make_el(&mut engine, &mut mason, 3, "div", "monaco-scrollable-element", Some((2, n_guard)));
    let n_content = make_el(&mut engine, &mut mason, 4, "div", "lines-content", Some((3, n_scroll)));
    let n_lines = make_el(&mut engine, &mut mason, 5, "div", "view-lines", Some((4, n_content)));

    let mut next_id = 6u64;
    let mut sample_span_mid = None;
    let mut sample_span_id = 0u64;
    for line in 0..100 {
        let line_id = next_id;
        next_id += 1;
        let line_m = make_el(&mut engine, &mut mason, line_id, "div", "view-line", Some((5, n_lines)));
        engine.set_inline_style(line_id, &format!("top: {}px; height: 19px;", line * 19));
        for tok in 0..10 {
            let sid = next_id;
            next_id += 1;
            let cls = format!("mtk{}", (line + tok) % 15 + 1);
            let sm = make_el(&mut engine, &mut mason, sid, "span", &cls, Some((line_id, line_m)));
            if line == 42 && tok == 3 {
                sample_span_mid = Some(sm);
                sample_span_id = sid;
            }
        }
    }

    // Warm index build (happens once on stylesheet load), then benchmark full 1,105-node restyle!
    let _ = engine.all_keyframes();
    let t_full = Instant::now();
    let restyled = engine.restyle_subtree(1, Some(&mut mason));
    let full_ms = t_full.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(restyled.len(), 1105);

    // Spot-check sample span (line=42, tok=3 -> mtk1 -> #d4d4d4, or mtk((42+3)%15+1) = mtk1)
    let expected_idx = (42 + 3) % 15;
    let expected_col = parse_color(palette[expected_idx], None).unwrap();
    let span_buf = style_bytes(&mason, sample_span_mid.unwrap());
    assert_eq!(read_u32_le(&span_buf, StyleKeys::FONT_COLOR), expected_col);
    assert_eq!(
        engine.computed_property(sample_span_id, "--vscode-editor-background"),
        Some("#1e1e1e")
    );

    // Incremental single-class rule update (theme token edit on `.mtk4`)
    let t_inc = Instant::now();
    engine
        .insert_rule("vs-dark-tokens", ".mtk4 { color: #ff5500; }", 1000)
        .unwrap();
    let inc_restyled = engine.restyle_subtree(1, Some(&mut mason));
    let inc_ms = t_inc.elapsed().as_secs_f64() * 1000.0;

    println!(
        "Monaco benchmark ({} CSS files, {} rules, 1,105 nodes / 1,000 spans): full restyle = {:.3}ms, incremental .mtk4 restyle ({} nodes) = {:.3}ms",
        loaded_files,
        engine.total_rule_count(),
        full_ms,
        inc_restyled.len(),
        inc_ms
    );

    // Incremental update should touch ONLY the ~67 spans matching `.mtk4` (not all 1,105 nodes!)
    assert!(
        inc_restyled.len() < 100,
        "Expected targeted restyle of only .mtk4 spans, got {}",
        inc_restyled.len()
    );

    // In release builds, assert the Sprint 2 exit gate: < 2.0ms for 1,000-span full restyle!
    #[cfg(not(debug_assertions))]
    assert!(
        full_ms < 2.0,
        "Sprint 2 exit gate failed: 1,000-span Monaco restyle took {:.3}ms (budget: <2.0ms)",
        full_ms
    );
}
