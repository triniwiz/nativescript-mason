//! JNI bindings for `mason-css` (`CssEngine`) — consumed by Android/Kotlin
//! (`org.nativescript.mason.masonkit.CssEngine`) with direct writes into `Mason`'s
//! 744-byte `StyleArena` buffers.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jfloat, jint, jlong, jlongArray, jstring, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use mason_core::{Mason, NodeRef};
use mason_css::{CssEngine, PseudoElement, PseudoState};

#[inline]
fn read_jstring(env: &mut JNIEnv, s: JString) -> Option<String> {
    if s.is_null() {
        return None;
    }
    env.get_string(&s).ok().map(|js| js.into())
}

#[inline]
fn to_jstring(env: &JNIEnv, s: &str) -> jstring {
    env.new_string(s)
        .map(|js| js.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

// ---------------------------------------------------------------------------
// Lifecycle & environment
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeInit(
    _env: JNIEnv,
    _class: JClass,
) -> jlong {
    Box::into_raw(Box::new(CssEngine::new())) as jlong
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeRelease(
    _env: JNIEnv,
    _class: JClass,
    engine: jlong,
) {
    if engine == 0 {
        return;
    }
    unsafe {
        let _ = Box::from_raw(engine as *mut CssEngine);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeSetColorScheme(
    _env: JNIEnv,
    _class: JClass,
    engine: jlong,
    is_dark: jboolean,
) {
    if engine == 0 {
        return;
    }
    unsafe {
        (*(engine as *mut CssEngine)).set_color_scheme(is_dark != JNI_FALSE);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeSetViewport(
    _env: JNIEnv,
    _class: JClass,
    engine: jlong,
    width: jfloat,
    device_scale: jfloat,
) {
    if engine == 0 {
        return;
    }
    unsafe {
        (*(engine as *mut CssEngine)).set_viewport(width, device_scale);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeSetRootFontSize(
    _env: JNIEnv,
    _class: JClass,
    engine: jlong,
    size_px: jfloat,
) {
    if engine == 0 || size_px <= 0.0 {
        return;
    }
    unsafe {
        (*(engine as *mut CssEngine)).root_font_size = size_px;
    }
}

// ---------------------------------------------------------------------------
// Stylesheet registry (W3C CSSStyleSheet API)
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeSetStylesheet(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    sheet_id: JString,
    css: JString,
) -> jint {
    if engine == 0 {
        return 0;
    }
    let Some(id) = read_jstring(&mut env, sheet_id) else {
        return 0;
    };
    let Some(text) = read_jstring(&mut env, css) else {
        return 0;
    };
    unsafe { (*(engine as *mut CssEngine)).set_stylesheet(&id, &text) as jint }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeRemoveStylesheet(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    sheet_id: JString,
) -> jboolean {
    if engine == 0 {
        return JNI_FALSE;
    }
    let Some(id) = read_jstring(&mut env, sheet_id) else {
        return JNI_FALSE;
    };
    let removed = unsafe { (*(engine as *mut CssEngine)).remove_stylesheet(&id) };
    if removed { JNI_TRUE } else { JNI_FALSE }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeInsertRule(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    sheet_id: JString,
    rule_css: JString,
    index: jint,
) -> jint {
    if engine == 0 || index < 0 {
        return -1;
    }
    let Some(id) = read_jstring(&mut env, sheet_id) else {
        return -1;
    };
    let Some(rule) = read_jstring(&mut env, rule_css) else {
        return -1;
    };
    unsafe {
        match (*(engine as *mut CssEngine)).insert_rule(&id, &rule, index as usize) {
            Ok(idx) => idx as jint,
            Err(_) => -1,
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeDeleteRule(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    sheet_id: JString,
    index: jint,
) -> jboolean {
    if engine == 0 || index < 0 {
        return JNI_FALSE;
    }
    let Some(id) = read_jstring(&mut env, sheet_id) else {
        return JNI_FALSE;
    };
    let ok = unsafe { (*(engine as *mut CssEngine)).delete_rule(&id, index as usize) };
    if ok { JNI_TRUE } else { JNI_FALSE }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeTotalRuleCount(
    _env: JNIEnv,
    _class: JClass,
    engine: jlong,
) -> jint {
    if engine == 0 {
        return 0;
    }
    unsafe { (*(engine as *const CssEngine)).total_rule_count() as jint }
}

// ---------------------------------------------------------------------------
// DOM tree & element metadata
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeRegisterNode(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
    tag: JString,
    mason_node_ptr: jlong,
) {
    if engine == 0 {
        return;
    }
    let tag_str = read_jstring(&mut env, tag).unwrap_or_else(|| "div".to_string());
    let mason_id = if mason_node_ptr == 0 {
        None
    } else {
        unsafe { Some((*(mason_node_ptr as *const NodeRef)).id()) }
    };
    unsafe {
        (*(engine as *mut CssEngine)).register_node(node_id as u64, &tag_str, mason_id);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeUnregisterNode(
    _env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
) {
    if engine == 0 {
        return;
    }
    unsafe {
        (*(engine as *mut CssEngine)).unregister_node(node_id as u64);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeAppendChild(
    _env: JNIEnv,
    _class: JClass,
    engine: jlong,
    parent_id: jlong,
    child_id: jlong,
) {
    if engine == 0 {
        return;
    }
    unsafe {
        (*(engine as *mut CssEngine)).append_child(parent_id as u64, child_id as u64);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeInsertBefore(
    _env: JNIEnv,
    _class: JClass,
    engine: jlong,
    parent_id: jlong,
    child_id: jlong,
    ref_child_id: jlong,
) {
    if engine == 0 {
        return;
    }
    let reference = if ref_child_id == 0 {
        None
    } else {
        Some(ref_child_id as u64)
    };
    unsafe {
        (*(engine as *mut CssEngine)).insert_before(parent_id as u64, child_id as u64, reference);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeRemoveChild(
    _env: JNIEnv,
    _class: JClass,
    engine: jlong,
    parent_id: jlong,
    child_id: jlong,
) {
    if engine == 0 {
        return;
    }
    unsafe {
        (*(engine as *mut CssEngine)).remove_child(parent_id as u64, child_id as u64);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeSetId(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
    element_id: JString,
) {
    if engine == 0 {
        return;
    }
    let id = read_jstring(&mut env, element_id).filter(|s| !s.is_empty());
    unsafe {
        (*(engine as *mut CssEngine)).set_id(node_id as u64, id.as_deref());
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeSetClasses(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
    class_list: JString,
) {
    if engine == 0 {
        return;
    }
    let cls = read_jstring(&mut env, class_list).unwrap_or_default();
    unsafe {
        (*(engine as *mut CssEngine)).set_classes(node_id as u64, &cls);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeAddClass(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
    class_name: JString,
) {
    if engine == 0 {
        return;
    }
    if let Some(cls) = read_jstring(&mut env, class_name) {
        unsafe {
            (*(engine as *mut CssEngine)).add_class(node_id as u64, &cls);
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeRemoveClass(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
    class_name: JString,
) {
    if engine == 0 {
        return;
    }
    if let Some(cls) = read_jstring(&mut env, class_name) {
        unsafe {
            (*(engine as *mut CssEngine)).remove_class(node_id as u64, &cls);
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeSetAttribute(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
    name: JString,
    value: JString,
) {
    if engine == 0 {
        return;
    }
    if let Some(k) = read_jstring(&mut env, name) {
        let v = read_jstring(&mut env, value).unwrap_or_default();
        unsafe {
            (*(engine as *mut CssEngine)).set_attribute(node_id as u64, &k, &v);
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeRemoveAttribute(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
    name: JString,
) {
    if engine == 0 {
        return;
    }
    if let Some(k) = read_jstring(&mut env, name) {
        unsafe {
            (*(engine as *mut CssEngine)).remove_attribute(node_id as u64, &k);
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeSetPseudoState(
    _env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
    pseudo_bits: jint,
) {
    if engine == 0 {
        return;
    }
    let state = PseudoState::from_bits_truncate(pseudo_bits as u32);
    unsafe {
        (*(engine as *mut CssEngine)).set_pseudo_state(node_id as u64, state);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeSetInlineStyle(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
    css_text: JString,
) {
    if engine == 0 {
        return;
    }
    let text = read_jstring(&mut env, css_text).unwrap_or_default();
    unsafe {
        (*(engine as *mut CssEngine)).set_inline_style(node_id as u64, &text);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeSetInlineProperty(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
    property: JString,
    value: JString,
) {
    if engine == 0 {
        return;
    }
    if let Some(prop) = read_jstring(&mut env, property) {
        let val = read_jstring(&mut env, value).unwrap_or_default();
        unsafe {
            (*(engine as *mut CssEngine)).set_inline_property(node_id as u64, &prop, &val);
        }
    }
}

// ---------------------------------------------------------------------------
// Cascade + direct StyleArena sync
// ---------------------------------------------------------------------------

/// Restyle all dirty nodes in the subtree rooted at `root_id`, syncing resolved
/// styles directly into `mason_ptr`'s 744-byte `StyleArena` buffers (if non-zero).
///
/// Returns a flat `long[]` of triples `[nodeId, dirtyStateLow, dirtyStateHigh, ...]`.
#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeRestyleSubtree(
    env: JNIEnv,
    _class: JClass,
    engine: jlong,
    mason_ptr: jlong,
    root_id: jlong,
) -> jlongArray {
    if engine == 0 {
        return std::ptr::null_mut();
    }
    let restyled = unsafe {
        let mason_opt = if mason_ptr == 0 {
            None
        } else {
            Some(&mut *(mason_ptr as *mut Mason))
        };
        (*(engine as *mut CssEngine)).restyle_subtree(root_id as u64, mason_opt)
    };
    let mut flat = Vec::with_capacity(restyled.len() * 3);
    for item in &restyled {
        let bits = item.dirty_state.bits();
        flat.push(item.node_id as jlong);
        flat.push(bits as u64 as jlong);
        flat.push((bits >> 64) as u64 as jlong);
    }
    let Ok(arr) = env.new_long_array(flat.len() as i32) else {
        return std::ptr::null_mut();
    };
    if !flat.is_empty() {
        let _ = env.set_long_array_region(&arr, 0, &flat);
    }
    arr.into_raw()
}

// ---------------------------------------------------------------------------
// Computed queries, keyframes & selectors
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeGetComputedProperty(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
    property: JString,
) -> jstring {
    if engine == 0 {
        return std::ptr::null_mut();
    }
    let Some(prop) = read_jstring(&mut env, property) else {
        return std::ptr::null_mut();
    };
    let val = unsafe {
        (*(engine as *const CssEngine))
            .computed_property(node_id as u64, &prop)
            .map(str::to_string)
    };
    match val {
        Some(s) => to_jstring(&env, &s),
        None => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeGetExtraStyleJson(
    env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
) -> jstring {
    if engine == 0 {
        return std::ptr::null_mut();
    }
    let json = unsafe {
        (*(engine as *const CssEngine))
            .node(node_id as u64)
            .and_then(|n| serde_json::to_string(&n.computed.extra).ok())
    };
    match json {
        Some(s) => to_jstring(&env, &s),
        None => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeGetKeyframesJson(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    name: JString,
) -> jstring {
    if engine == 0 {
        return std::ptr::null_mut();
    }
    let Some(kf_name) = read_jstring(&mut env, name) else {
        return std::ptr::null_mut();
    };
    let json = unsafe {
        (*(engine as *mut CssEngine))
            .keyframes(&kf_name)
            .and_then(|kf| serde_json::to_string(kf).ok())
    };
    match json {
        Some(s) => to_jstring(&env, &s),
        None => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeGetPseudoElementJson(
    env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
    pseudo_kind: jint,
) -> jstring {
    if engine == 0 {
        return std::ptr::null_mut();
    }
    let pseudo = match pseudo_kind {
        0 => PseudoElement::Before,
        1 => PseudoElement::After,
        2 => PseudoElement::Placeholder,
        3 => PseudoElement::Selection,
        _ => return std::ptr::null_mut(),
    };
    let json = unsafe {
        (*(engine as *mut CssEngine))
            .compute_pseudo_element_style(node_id as u64, &pseudo)
            .and_then(|c| serde_json::to_string(&c.properties).ok())
    };
    match json {
        Some(s) => to_jstring(&env, &s),
        None => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeQuerySelector(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    root_id: jlong,
    selector: JString,
) -> jlong {
    if engine == 0 {
        return 0;
    }
    let Some(sel) = read_jstring(&mut env, selector) else {
        return 0;
    };
    unsafe {
        (*(engine as *const CssEngine))
            .query_selector(root_id as u64, &sel)
            .ok()
            .flatten()
            .unwrap_or(0) as jlong
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeQuerySelectorAll(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    root_id: jlong,
    selector: JString,
) -> jlongArray {
    if engine == 0 {
        return std::ptr::null_mut();
    }
    let Some(sel) = read_jstring(&mut env, selector) else {
        return std::ptr::null_mut();
    };
    let matches = unsafe {
        (*(engine as *const CssEngine))
            .query_selector_all(root_id as u64, &sel)
            .unwrap_or_default()
    };
    let flat: Vec<jlong> = matches.into_iter().map(|id| id as jlong).collect();
    let Ok(arr) = env.new_long_array(flat.len() as i32) else {
        return std::ptr::null_mut();
    };
    if !flat.is_empty() {
        let _ = env.set_long_array_region(&arr, 0, &flat);
    }
    arr.into_raw()
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_CssEngine_nativeMatchesSelector(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    node_id: jlong,
    selector: JString,
) -> jboolean {
    if engine == 0 {
        return JNI_FALSE;
    }
    let Some(sel) = read_jstring(&mut env, selector) else {
        return JNI_FALSE;
    };
    let matched = unsafe {
        (*(engine as *const CssEngine))
            .matches_selector(node_id as u64, &sel)
            .unwrap_or(false)
    };
    if matched { JNI_TRUE } else { JNI_FALSE }
}
