use crate::style::get_string_lossy;
use jni::objects::{JClass, JString};
use jni::sys::{jbyteArray, jint, jlong, jstring};
use jni::JNIEnv;
use mason_core::css::background::{parse_image_list, BgProperty};
use mason_core::css::buffer::encode_images;
use mason_core::{Mason, NodeRef};

fn to_array(env: &mut JNIEnv, bytes: Option<Vec<u8>>) -> jbyteArray {
    match bytes.and_then(|b| env.byte_array_from_slice(&b).ok()) {
        Some(array) => array.into_raw(),
        None => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Style_nativeSetBackground(
    mut env: JNIEnv,
    _: JClass,
    mason: jlong,
    node: jlong,
    property: jint,
    value: JString,
) -> jbyteArray {
    if mason == 0 || node == 0 {
        return std::ptr::null_mut();
    }
    let Some(prop) = BgProperty::from_u8(property as u8) else { return std::ptr::null_mut() };
    let bytes = {
        let value = get_string_lossy(&mut env, &value);
        let value = value.as_deref().unwrap_or("");
        unsafe {
            let mason = &mut *(mason as *mut Mason);
            let node = &*(node as *mut NodeRef);
            mason.set_background(node.id(), prop, value)
        }
    };
    to_array(&mut env, bytes)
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
) -> jbyteArray {
    let bytes = {
        let value = get_string_lossy(&mut env, &value);
        parse_image_list(value.as_deref().unwrap_or("")).map(|images| encode_images(&images))
    };
    to_array(&mut env, bytes)
}
