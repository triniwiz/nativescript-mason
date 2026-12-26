use jni::objects::JClass;
use jni::sys::{jint, jstring};
use jni::JNIEnv;

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_ListMarkers_nativeText(
    env: JNIEnv,
    _: JClass,
    kind: jint,
    index: jint,
) -> jstring {
    mason_core::css::list_marker::text(kind as u8, index)
        .and_then(|text| env.new_string(text).ok())
        .map_or(std::ptr::null_mut(), |text| text.into_raw())
}
