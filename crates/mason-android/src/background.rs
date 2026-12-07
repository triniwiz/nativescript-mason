use crate::style::get_string_lossy;
use jni::objects::{JByteBuffer, JClass, JString};
use jni::sys::{jint, jlong, jstring};
use jni::JNIEnv;
use mason_core::css::background::{parse_image_list, BgProperty};
use mason_core::css::buffer::encode_images;
use mason_core::css::clip::clip_path_buffer;
use mason_core::css::mask::{mask_buffer, MaskLonghands};
use mason_core::css::nine_slice::{nine_slice_buffer, nine_slice_shorthand_buffer, NineSliceLonghands};
use jni::sys::jboolean;
use mason_core::{Mason, NodeRef};

/// Copies `bytes` into the caller's direct buffer `out` when they fit and returns their length
/// (larger than `out` means call again with a bigger one); -1 when there is no result.
fn write_out(env: &mut JNIEnv, out: &JByteBuffer, bytes: Option<Vec<u8>>) -> jint {
    let Some(bytes) = bytes else { return -1 };
    let (Ok(ptr), Ok(cap)) = (env.get_direct_buffer_address(out), env.get_direct_buffer_capacity(out)) else {
        return -1;
    };
    if bytes.len() <= cap {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len()) };
    }
    bytes.len() as jint
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeSetBackground(
    mut env: JNIEnv,
    _: JClass,
    mason: jlong,
    node: jlong,
    property: jint,
    value: JString,
    out: JByteBuffer,
) -> jint {
    if mason == 0 || node == 0 {
        return -1;
    }
    let Some(prop) = BgProperty::from_u8(property as u8) else { return -1 };
    let bytes = {
        let value = get_string_lossy(&mut env, &value);
        let value = value.as_deref().unwrap_or("");
        unsafe {
            let mason = &mut *(mason as *mut Mason);
            let node = &*(node as *mut NodeRef);
            mason.set_background(node.id(), prop, value)
        }
    };
    write_out(&mut env, &out, bytes)
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeGetBackgroundCss(
    env: JNIEnv,
    _: JClass,
    mason: jlong,
    node: jlong,
    property: jint,
) -> jstring {
    if mason == 0 || node == 0 {
        return std::ptr::null_mut();
    }
    let Some(prop) = BgProperty::from_u8(property as u8) else { return std::ptr::null_mut() };
    let css = unsafe {
        let mason = &*(mason as *mut Mason);
        let node = &*(node as *mut NodeRef);
        mason.background_css(node.id(), prop)
    };
    env.new_string(css).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeParseImages(
    mut env: JNIEnv,
    _: JClass,
    value: JString,
    out: JByteBuffer,
) -> jint {
    let bytes = {
        let value = get_string_lossy(&mut env, &value);
        parse_image_list(value.as_deref().unwrap_or("")).map(|images| encode_images(&images))
    };
    write_out(&mut env, &out, bytes)
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeParseMask(
    mut env: JNIEnv,
    _: JClass,
    image: JString,
    size: JString,
    position: JString,
    repeat: JString,
    origin: JString,
    clip: JString,
    mode: JString,
    composite: JString,
    out: JByteBuffer,
) -> jint {
    let bytes = {
        let image = get_string_lossy(&mut env, &image);
        let size = get_string_lossy(&mut env, &size);
        let position = get_string_lossy(&mut env, &position);
        let repeat = get_string_lossy(&mut env, &repeat);
        let origin = get_string_lossy(&mut env, &origin);
        let clip = get_string_lossy(&mut env, &clip);
        let mode = get_string_lossy(&mut env, &mode);
        let composite = get_string_lossy(&mut env, &composite);
        mask_buffer(&MaskLonghands {
            image: image.as_deref().unwrap_or(""),
            size: size.as_deref().unwrap_or(""),
            position: position.as_deref().unwrap_or(""),
            repeat: repeat.as_deref().unwrap_or(""),
            origin: origin.as_deref().unwrap_or(""),
            clip: clip.as_deref().unwrap_or(""),
            mode: mode.as_deref().unwrap_or(""),
            composite: composite.as_deref().unwrap_or(""),
        })
    };
    write_out(&mut env, &out, Some(bytes))
}

/// -1 when nothing clips.
#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeParseClipPath(
    mut env: JNIEnv,
    _: JClass,
    value: JString,
    out: JByteBuffer,
) -> jint {
    let bytes = {
        let value = get_string_lossy(&mut env, &value);
        clip_path_buffer(value.as_deref().unwrap_or(""))
    };
    write_out(&mut env, &out, Some(bytes).filter(|b| !b.is_empty()))
}

/// -1 when nothing is drawn.
#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeParseNineSlice(
    mut env: JNIEnv,
    _: JClass,
    source: JString,
    slice: JString,
    width: JString,
    outset: JString,
    repeat: JString,
    mode: JString,
    mask: jboolean,
    out: JByteBuffer,
) -> jint {
    let bytes = {
        let source = get_string_lossy(&mut env, &source);
        let slice = get_string_lossy(&mut env, &slice);
        let width = get_string_lossy(&mut env, &width);
        let outset = get_string_lossy(&mut env, &outset);
        let repeat = get_string_lossy(&mut env, &repeat);
        let mode = get_string_lossy(&mut env, &mode);
        nine_slice_buffer(
            &NineSliceLonghands {
                source: source.as_deref().unwrap_or(""),
                slice: slice.as_deref().unwrap_or(""),
                width: width.as_deref().unwrap_or(""),
                outset: outset.as_deref().unwrap_or(""),
                repeat: repeat.as_deref().unwrap_or(""),
                mode: mode.as_deref().unwrap_or(""),
            },
            mask != 0,
        )
    };
    write_out(&mut env, &out, Some(bytes).filter(|b| !b.is_empty()))
}

/// -1 when nothing is drawn.
#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeParseNineSliceShorthand(
    mut env: JNIEnv,
    _: JClass,
    value: JString,
    mask: jboolean,
    out: JByteBuffer,
) -> jint {
    let bytes = {
        let value = get_string_lossy(&mut env, &value);
        nine_slice_shorthand_buffer(value.as_deref().unwrap_or(""), mask != 0)
    };
    write_out(&mut env, &out, Some(bytes).filter(|b| !b.is_empty()))
}

/// The shorthand's longhands joined by NUL, or null when it draws nothing.
#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeSplitNineSlice(
    mut env: JNIEnv,
    _: JClass,
    value: JString,
    mask: jboolean,
) -> jstring {
    let joined = {
        let value = get_string_lossy(&mut env, &value);
        mason_core::css::nine_slice::nine_slice_shorthand_longhands(value.as_deref().unwrap_or(""), mask != 0).map(|l| l.join("\0"))
    };
    match joined.and_then(|s| env.new_string(s).ok()) {
        Some(s) => s.into_raw(),
        None => std::ptr::null_mut(),
    }
}

/// -1 when the value is invalid.
#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeParseFilter(
    mut env: JNIEnv,
    _: JClass,
    value: JString,
    out: JByteBuffer,
) -> jint {
    let bytes = {
        let value = get_string_lossy(&mut env, &value);
        mason_core::css::filter::filter_buffer(value.as_deref().unwrap_or(""))
    };
    write_out(&mut env, &out, bytes)
}

/// -1 when the value is invalid.
#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeParseShadows(
    mut env: JNIEnv,
    _: JClass,
    value: JString,
    text: jboolean,
    out: JByteBuffer,
) -> jint {
    let bytes = {
        let value = get_string_lossy(&mut env, &value);
        mason_core::css::shadow::shadow_buffer(value.as_deref().unwrap_or(""), text != 0)
    };
    write_out(&mut env, &out, bytes)
}

/// -1 when the value is invalid.
#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeParseTransform(
    mut env: JNIEnv,
    _: JClass,
    value: JString,
    out: JByteBuffer,
) -> jint {
    let bytes = {
        let value = get_string_lossy(&mut env, &value);
        mason_core::css::transform::transform_buffer(value.as_deref().unwrap_or(""))
    };
    write_out(&mut env, &out, bytes)
}

/// Parses a box shorthand and writes it into `buffer`, the style's direct buffer; false when invalid.
#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeApplyStyle(
    mut env: JNIEnv,
    _: JClass,
    buffer: jni::objects::JByteBuffer,
    property: jint,
    value: JString,
    em: jni::sys::jfloat,
    rem: jni::sys::jfloat,
    viewport_width: jni::sys::jfloat,
    viewport_height: jni::sys::jfloat,
    scale: jni::sys::jfloat,
    current_argb: jint,
) -> jboolean {
    use mason_core::css::box_values::BoxBasis;
    use mason_core::css::style_write::apply;
    use mason_core::css::filter::LengthBasis;
    let (Ok(ptr), Ok(len)) = (env.get_direct_buffer_address(&buffer), env.get_direct_buffer_capacity(&buffer)) else {
        return 0;
    };
    let value = get_string_lossy(&mut env, &value);
    let buf = unsafe { std::slice::from_raw_parts_mut(ptr, len) };
    let basis = BoxBasis { lengths: LengthBasis { em, rem, viewport: (viewport_width, viewport_height) }, scale };
    apply(property as u8, value.as_deref().unwrap_or(""), &basis, current_argb as u32, buf) as jboolean
}

/// A CSS color: `1 << 32 | argb`, `2 << 32` for `currentColor`, 0 when invalid.
#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeParseColor(
    mut env: JNIEnv,
    _: JClass,
    value: JString,
) -> jlong {
    use mason_core::css::color::{parse_color_str, CssColor};
    let value = get_string_lossy(&mut env, &value);
    match parse_color_str(value.as_deref().unwrap_or("").trim()) {
        Some(CssColor::Argb(argb)) => (1 << 32) | argb as jlong,
        Some(CssColor::CurrentColor) => 2 << 32,
        None => 0,
    }
}

/// A `style` attribute's declarations: buffer properties are written into `buffer` (the style's
/// direct buffer) and their state bits into `state` (low, high); the rest come back as
/// `name 0x1F value 0x1E ...`, or null.
#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeApplyDeclarations(
    mut env: JNIEnv,
    _: JClass,
    buffer: JByteBuffer,
    block: JString,
    em: jni::sys::jfloat,
    rem: jni::sys::jfloat,
    viewport_width: jni::sys::jfloat,
    viewport_height: jni::sys::jfloat,
    scale: jni::sys::jfloat,
    current_argb: jint,
    state: jni::sys::jlongArray,
) -> jstring {
    use mason_core::css::box_values::BoxBasis;
    use mason_core::css::filter::LengthBasis;
    let (Ok(ptr), Ok(len)) = (env.get_direct_buffer_address(&buffer), env.get_direct_buffer_capacity(&buffer)) else {
        return std::ptr::null_mut();
    };
    if len < mason_core::style::arena::STYLE_BUFFER_SIZE {
        return std::ptr::null_mut();
    }
    let block = get_string_lossy(&mut env, &block);
    let buf = unsafe { std::slice::from_raw_parts_mut(ptr, len) };
    let basis = BoxBasis { lengths: LengthBasis { em, rem, viewport: (viewport_width, viewport_height) }, scale };
    let applied = mason_core::css::declarations::apply_block(block.as_deref().unwrap_or(""), &basis, current_argb as u32, buf);
    let halves = [applied.state as i64, (applied.state >> 64) as i64];
    let state = unsafe { jni::objects::JLongArray::from_raw(state) };
    let _ = env.set_long_array_region(&state, 0, &halves);
    if applied.rest.is_empty() {
        return std::ptr::null_mut();
    }
    env.new_string(mason_core::css::declarations::join(&applied.rest)).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}
