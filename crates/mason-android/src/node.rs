use crate::style::{JAVA_FLOAT_TYPE, JAVA_INT_TYPE, JAVA_LONG_TYPE};
use crate::INLINE_SEGMENT;
use jni::objects::{JString, 
    JClass, JFloatArray, JIntArray, JLongArray, JObject, JObjectArray, JPrimitiveArray, ReleaseMode,
};
use jni::signature::ReturnType;
use jni::sys::{
    jboolean, jfloat, jfloatArray, jint, jintArray, jlong, jlongArray, jobjectArray, JNI_FALSE,
    JNI_TRUE,
};
use jni::JNIEnv;
use mason_core::{AvailableSpace, Id, InlineSegment, Mason, NodeRef, Size, SnapScroll, StickyScroll};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

// Diagnostic instrumentation for the webspec-freeze investigation: every
// compute/mutation entry point below logs a matching enter/exit pair. If a
// call hangs, logcat will show its "enter" line with no corresponding "exit"
// line, which pinpoints exactly which native entry point is stuck.
static CALL_SEQ: AtomicU64 = AtomicU64::new(0);

#[inline]
fn call_enter(name: &str, taffy: jlong, node: jlong) -> Option<(u64, Instant)> {
    // Trace is filtered out in normal builds; skip the clock reads too — they
    // showed up as ~20% of main-thread samples via the per-node markDirty path.
    if !log::log_enabled!(log::Level::Trace) {
        return None;
    }
    let id = CALL_SEQ.fetch_add(1, Ordering::Relaxed);
    log::trace!("[mason-jni] #{id} {name} enter taffy={taffy:#x} node={node:#x}");
    Some((id, Instant::now()))
}

#[inline]
fn call_exit(name: &str, call: Option<(u64, Instant)>) {
    let Some((id, started)) = call else { return };
    log::trace!(
        "[mason-jni] #{id} {name} exit elapsed_ms={:.3}",
        started.elapsed().as_secs_f64() * 1000.0
    );
}

#[no_mangle]
pub extern "system" fn NodeNativeDestroy(node: jlong) {
    if node == 0 {
        return;
    }
    let call = call_enter("NodeNativeDestroy", 0, node);
    unsafe {
        let _ = Box::from_raw(node as *mut NodeRef);
    }
    call_exit("NodeNativeDestroy", call);
}

#[no_mangle]
pub extern "system" fn NodeNativeDestroyNormal(_env: JNIEnv, _: JClass, node: jlong) {
    if node == 0 {
        return;
    }
    let call = call_enter("NodeNativeDestroyNormal", 0, node);
    unsafe {
        let _ = Box::from_raw(node as *mut NodeRef);
    }
    call_exit("NodeNativeDestroyNormal", call);
}

fn native_new_node(taffy: jlong, is_anonymous: jboolean) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        Box::into_raw(Box::new(if is_anonymous == JNI_TRUE {
            mason.create_anonymous_node()
        } else {
            mason.create_node()
        })) as jlong
    }
}

fn native_new_text_node(taffy: jlong, is_anonymous: jboolean) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        Box::into_raw(Box::new(if is_anonymous == JNI_TRUE {
            mason.create_anonymous_text_node()
        } else {
            mason.create_text_node()
        })) as jlong
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeNewNode(taffy: jlong, is_anonymous: jboolean) -> jlong {
    native_new_node(taffy, is_anonymous)
}

#[no_mangle]
pub extern "system" fn NodeNativeNewNodeNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    is_anonymous: jboolean,
) -> jlong {
    native_new_node(taffy, is_anonymous)
}

fn native_new_node_with_context(taffy: jlong, measure: jint, is_anonymous: jboolean) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);

        let node = if is_anonymous == JNI_TRUE {
            mason.create_anonymous_node()
        } else {
            mason.create_node()
        };

        mason.setup(node.id(), measure);

        Box::into_raw(Box::new(node)) as jlong
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeNewNodeWithContextNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    measure: jint,
    is_anonymous: jboolean,
) -> jlong {
    native_new_node_with_context(taffy, measure, is_anonymous)
}

#[no_mangle]
pub extern "system" fn NodeNativeNewNodeWithContext(
    taffy: jlong,
    measure: jint,
    is_anonymous: jboolean,
) -> jlong {
    native_new_node_with_context(taffy, measure, is_anonymous)
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Node_nativeNewNodeWithChildren(
    mut env: JNIEnv,
    _: JClass,
    taffy: jlong,
    children: jlongArray,
) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);

        let node = mason.create_node();

        let children: JPrimitiveArray<jlong> = JPrimitiveArray::from_raw(children);
        match env.get_array_elements_critical(&children, ReleaseMode::NoCopyBack) {
            Ok(array) => {
                let data: Vec<_> =
                    std::slice::from_raw_parts_mut(array.as_ptr() as *mut jlong, array.len())
                        .iter()
                        .map(|v| (*(*v as *mut NodeRef)).id())
                        .collect();

                mason.append_node(node.id(), data.as_slice());
            }
            Err(_) => {}
        };

        Box::into_raw(Box::new(node)) as jlong
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeNewTextNode(taffy: jlong, is_anonymous: jboolean) -> jlong {
    native_new_text_node(taffy, is_anonymous)
}

#[no_mangle]
pub extern "system" fn NodeNativeNewTextNodeNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    is_anonymous: jboolean,
) -> jlong {
    native_new_text_node(taffy, is_anonymous)
}

fn native_new_text_node_with_context(taffy: jlong, measure: jint, is_anonymous: jboolean) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);

        let node = if is_anonymous == JNI_TRUE {
            mason.create_anonymous_text_node()
        } else {
            mason.create_text_node()
        };

        mason.set_text_engine_measure(node.id(), measure);

        Box::into_raw(Box::new(node)) as jlong
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeNewTextNodeWithContext(
    taffy: jlong,
    measure: jint,
    is_anonymous: jboolean,
) -> jlong {
    native_new_text_node_with_context(taffy, measure, is_anonymous)
}

#[no_mangle]
pub extern "system" fn NodeNativeNewTextNodeWithContextNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    measure: jint,
    is_anonymous: jboolean,
) -> jlong {
    native_new_text_node_with_context(taffy, measure, is_anonymous)
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Node_nativeNewTextNodeWithChildren(
    mut env: JNIEnv,
    _: JClass,
    taffy: jlong,
    children: jlongArray,
) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);

        let node = mason.create_text_node();

        let children: JPrimitiveArray<jlong> = JPrimitiveArray::from_raw(children);
        match env.get_array_elements_critical(&children, ReleaseMode::NoCopyBack) {
            Ok(array) => {
                let data: Vec<_> =
                    std::slice::from_raw_parts_mut(array.as_ptr() as *mut jlong, array.len())
                        .iter()
                        .map(|v| (*(*v as *mut NodeRef)).id())
                        .collect();

                mason.append_node(node.id(), data.as_slice());
            }
            Err(_) => {}
        };

        Box::into_raw(Box::new(node)) as jlong
    }
}

fn native_get_child_count(taffy: jlong, node: jlong) -> jint {
    if taffy == 0 || node == 0 {
        return 0;
    }
    unsafe {
        let mason = &*(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        let count = mason.child_count(node.id()) as jint;

        count
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeGetChildCount(taffy: jlong, node: jlong) -> jint {
    native_get_child_count(taffy, node)
}

#[no_mangle]
pub extern "system" fn NodeNativeGetChildCountNormal(
    _env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
) -> jint {
    native_get_child_count(taffy, node)
}

#[no_mangle]
pub extern "system" fn nativeLayout(
    mut env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
) -> jfloatArray {
    if taffy == 0 || node == 0 {
        return env.new_float_array(0_i32).unwrap().into_raw();
    }
    let call = call_enter("nativeLayout", taffy, node);
    let ret = unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        let size = mason.layout_into(node.id(), &mut []);
        match env.new_float_array(size as i32) {
            Ok(array) => {
                if let Ok(mut elements) =
                    env.get_array_elements_critical(&array, ReleaseMode::CopyBack)
                {
                    mason.layout_into(node.id(), &mut elements);
                }
                array.into_raw()
            }
            Err(_) => env.new_float_array(0_i32).unwrap().into_raw(),
        }
    };
    call_exit("nativeLayout", call);
    ret
}

#[no_mangle]
pub extern "system" fn nativeLayoutInto(
    mut env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    output: JFloatArray,
) -> jint {
    if taffy == 0 || node == 0 {
        return 0;
    }
    let call = call_enter("nativeLayoutInto", taffy, node);
    let ret = unsafe {
        let mason = &*(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        if env.get_array_length(&output).unwrap_or(0) == 0 {
            mason.layout_into(node.id(), &mut []) as jint
        } else {
            match env.get_array_elements_critical(&output, ReleaseMode::CopyBack) {
                Ok(mut elements) => mason.layout_into(node.id(), &mut elements) as jint,
                Err(_) => 0,
            }
        }
    };
    call_exit("nativeLayoutInto", call);
    ret
}

#[no_mangle]
pub extern "system" fn nativeGetFloatRects(
    env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
) -> jfloatArray {
    if taffy == 0 || node == 0 {
        return env.new_float_array(0_i32).unwrap().into_raw();
    }
    unsafe {
        let mason = &*(taffy as *mut Mason);
        let node_ref = &*(node as *mut NodeRef);
        let output = mason.get_float_rects(node_ref.id());
        let size = output.len();
        match env.new_float_array(size as i32) {
            Ok(array) => {
                if let Err(_) = env.set_float_array_region(&array, 0, output.as_slice()) {}
                array.into_raw()
            }
            Err(_) => env.new_float_array(0_i32).unwrap().into_raw(),
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_NativeHelpers_nativeNodeGetFloatExclusions(
    env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
) -> jfloatArray {
    if taffy == 0 || node == 0 {
        return env.new_float_array(0_i32).unwrap().into_raw();
    }
    unsafe {
        let mason = &*(taffy as *mut Mason);
        let node_ref = &*(node as *mut NodeRef);
        let output = mason.get_floats_beside(node_ref.id());
        match env.new_float_array(output.len() as i32) {
            Ok(array) => {
                let _ = env.set_float_array_region(&array, 0, output.as_slice());
                array.into_raw()
            }
            Err(_) => env.new_float_array(0_i32).unwrap().into_raw(),
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_NativeHelpers_nativeNodeGetFloatRectAndroidIds(
    env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
) -> jintArray {
    if taffy == 0 || node == 0 {
        return env.new_int_array(0_i32).unwrap().into_raw();
    }

    unsafe {
        let mason = &*(taffy as *mut Mason);
        let node_ref = &*(node as *mut NodeRef);
        // Use the richer API to get node ids along with rects
        let output = mason.get_float_rects_with_nodes(node_ref.id());
        // Build jint array of android node ids (or -1 if none)
        let mut ids: Vec<jint> = Vec::with_capacity(output.len());
        for (id, l, t, r, b) in output.into_iter() {
            match mason.get_android_node(id) {
                Some(v) => ids.push(v),
                None => ids.push(-1),
            }
        }

        let size = ids.len();
        match env.new_int_array(size as i32) {
            Ok(arr) => {
                if let Err(_) = env.set_int_array_region(&arr, 0, ids.as_slice()) {}
                arr.into_raw()
            }
            Err(_) => env.new_int_array(0_i32).unwrap().into_raw(),
        }
    }
}

#[no_mangle]
pub extern "system" fn NativeNodeGetFloatRectWithIds(
    env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
) -> jlongArray {
    if taffy == 0 || node == 0 {
        return env.new_int_array(0_i32).unwrap().into_raw();
    }

    unsafe {
        let mason = &*(taffy as *mut Mason);
        let node_ref = &*(node as *mut NodeRef);
        // Use the richer API to get node ids along with rects
        let output = mason.get_float_rects_with_node_ids(node_ref.id());
        let mut ids: Vec<jlong> = Vec::with_capacity(output.len() * 3);
        for (id, lt, rb) in output.into_iter() {
            ids.push(id);
            ids.push(lt);
            ids.push(rb);
        }

        let size = ids.len();
        match env.new_long_array(size as i32) {
            Ok(arr) => {
                if let Err(_) = env.set_long_array_region(&arr, 0, ids.as_slice()) {}
                arr.into_raw()
            }
            Err(_) => env.new_long_array(0_i32).unwrap().into_raw(),
        }
    }
}

fn native_compute_wh(taffy: jlong, node: jlong, width: jfloat, height: jfloat) {
    if taffy == 0 || node == 0 {
        return;
    }
    let call = call_enter("NodeNativeComputeWH", taffy, node);
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        mason.compute_wh(node.id(), width, height);
    }
    call_exit("NodeNativeComputeWH", call);
}

#[no_mangle]
pub extern "system" fn NodeNativeComputeWH(
    taffy: jlong,
    node: jlong,
    width: jfloat,
    height: jfloat,
) {
    native_compute_wh(taffy, node, width, height)
}

#[no_mangle]
pub extern "system" fn NodeNativeComputeWHNormal(
    _env: JNIEnv,
    _: JObject,
    taffy: jlong,
    node: jlong,
    width: jfloat,
    height: jfloat,
) {
    native_compute_wh(taffy, node, width, height)
}

fn native_compute_size(taffy: jlong, node: jlong, size: jlong) {
    if taffy == 0 || node == 0 || size == 0 {
        return;
    }
    let call = call_enter("NodeNativeComputeSize", taffy, node);
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let size = Box::from_raw(size as *mut Size<AvailableSpace>);
        let node = &*(node as *mut NodeRef);
        mason.compute_size(node.id(), *size);

        Box::leak(size);
    }
    call_exit("NodeNativeComputeSize", call);
}

#[no_mangle]
pub extern "system" fn NodeNativeComputeSize(taffy: jlong, node: jlong, size: jlong) {
    native_compute_size(taffy, node, size)
}

#[no_mangle]
pub extern "system" fn NodeNativeComputeSizeNormal(
    _env: JNIEnv,
    _: JObject,
    taffy: jlong,
    node: jlong,
    size: jlong,
) {
    native_compute_size(taffy, node, size)
}

fn native_compute_max_content(taffy: jlong, node: jlong) {
    if taffy == 0 || node == 0 {
        return;
    }
    let call = call_enter("NodeNativeComputeMaxContent", taffy, node);
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        mason.compute(node.id());
    }
    call_exit("NodeNativeComputeMaxContent", call);
}

#[no_mangle]
pub extern "system" fn NodeNativeComputeMaxContent(taffy: jlong, node: jlong) {
    native_compute_max_content(taffy, node)
}

#[no_mangle]
pub extern "system" fn NodeNativeComputeMaxContentNormal(
    _env: JNIEnv,
    _: JObject,
    taffy: jlong,
    node: jlong,
) {
    native_compute_max_content(taffy, node)
}

fn native_compute_min_content(taffy: jlong, node: jlong) {
    if taffy == 0 || node == 0 {
        return;
    }
    let call = call_enter("NodeNativeComputeMinContent", taffy, node);
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        mason.compute_min(node.id());
    }
    call_exit("NodeNativeComputeMinContent", call);
}

#[no_mangle]
pub extern "system" fn NodeNativeComputeMinContent(taffy: jlong, node: jlong) {
    native_compute_min_content(taffy, node)
}

#[no_mangle]
pub extern "system" fn NodeNativeComputeMinContentNormal(
    _env: JNIEnv,
    _: JObject,
    taffy: jlong,
    node: jlong,
) {
    native_compute_min_content(taffy, node)
}

fn native_compute(taffy: jlong, node: jlong) {
    if taffy == 0 || node == 0 {
        return;
    }
    let call = call_enter("NodeNativeCompute", taffy, node);
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        mason.compute(node.id());
    }
    call_exit("NodeNativeCompute", call);
}

#[no_mangle]
pub extern "system" fn NodeNativeCompute(taffy: jlong, node: jlong) {
    native_compute(taffy, node)
}

#[no_mangle]
pub extern "system" fn NodeNativeComputeNormal(
    _env: JNIEnv,
    _: JObject,
    taffy: jlong,
    node: jlong,
) {
    native_compute(taffy, node)
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_NativeHelpers_nativeNodeComputeAndLayout(
    env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
) -> jfloatArray {
    if taffy == 0 || node == 0 {
        return env.new_float_array(0_i32).unwrap().into_raw();
    }

    let call = call_enter("nativeComputeAndLayout", taffy, node);
    let ret = unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        mason.compute(node.id());

        let output = mason.layout(node.id());

        match env.new_float_array(output.len() as i32) {
            Ok(array) => {
                if let Err(_) = env.set_float_array_region(&array, 0, output.as_slice()) {}
                array.into_raw()
            }
            Err(_) => env.new_float_array(0_i32).unwrap().into_raw(),
        }
    };
    call_exit("nativeComputeAndLayout", call);
    ret
}

#[no_mangle]
pub extern "system" fn nativeComputeWithSizeAndLayout(
    env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    width: jfloat,
    height: jfloat,
) -> jfloatArray {
    if taffy == 0 || node == 0 {
        return env.new_float_array(0_i32).unwrap().into_raw();
    }

    let call = call_enter("nativeComputeWithSizeAndLayout", taffy, node);
    let ret = unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);

        mason.compute_wh(node.id(), width, height);

        let output = mason.layout(node.id());

        match env.new_float_array(output.len() as i32) {
            Ok(array) => {
                if let Err(_) = env.set_float_array_region(&array, 0, output.as_slice()) {}
                array.into_raw()
            }
            Err(_) => env.new_float_array(0_i32).unwrap().into_raw(),
        }
    };
    call_exit("nativeComputeWithSizeAndLayout", call);
    ret
}

// Computes, writes the layout into `output` and returns the length it needs. When that
// is longer than `output`, the caller retries with nativeLayoutInto on a bigger buffer.
#[no_mangle]
pub extern "system" fn nativeComputeWithSizeAndLayoutInto(
    mut env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    width: jfloat,
    height: jfloat,
    output: JFloatArray,
) -> jint {
    if taffy == 0 || node == 0 {
        return 0;
    }

    let call = call_enter("nativeComputeWithSizeAndLayoutInto", taffy, node);
    let ret = unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);

        mason.compute_wh(node.id(), width, height);

        if env.get_array_length(&output).unwrap_or(0) == 0 {
            mason.layout_into(node.id(), &mut []) as jint
        } else {
            match env.get_array_elements_critical(&output, ReleaseMode::CopyBack) {
                Ok(mut elements) => mason.layout_into(node.id(), &mut elements) as jint,
                Err(_) => 0,
            }
        }
    };
    call_exit("nativeComputeWithSizeAndLayoutInto", call);
    ret
}

fn native_get_child_at(taffy: jlong, node: jlong, index: jint) -> jlong {
    if taffy == 0 || node == 0 {
        return 0;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        match mason.child_at_index(node.id(), index as usize) {
            None => 0,
            Some(node) => Box::into_raw(Box::new(node)) as jlong,
        }
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeGetChildAt(taffy: jlong, node: jlong, index: jint) -> jlong {
    native_get_child_at(taffy, node, index)
}

#[no_mangle]
pub extern "system" fn NodeNativeGetChildAtNormal(
    _env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    index: jint,
) -> jlong {
    native_get_child_at(taffy, node, index)
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Node_nativeSetChildren(
    mut env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    children: jlongArray,
) {
    if taffy == 0 || node == 0 {
        return;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);

        let children: JPrimitiveArray<jlong> = JPrimitiveArray::from_raw(children);
        if let Ok(array) = env.get_array_elements_critical(&children, ReleaseMode::NoCopyBack) {
            let data = std::slice::from_raw_parts_mut(array.as_ptr() as *mut jlong, array.len());
            let data: Vec<_> = data.iter().map(|v| (*(*v as *mut NodeRef)).id()).collect();
            drop(array);
            mason.set_children(node.id(), data.as_slice());
        }
        drop(children);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Node_nativeAddChildren(
    mut env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    children: jlongArray,
) {
    if taffy == 0 || node == 0 {
        return;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        let children: JPrimitiveArray<jlong> = JPrimitiveArray::from_raw(children);

        if let Ok(array) = env.get_array_elements_critical(&children, ReleaseMode::NoCopyBack) {
            let data = std::slice::from_raw_parts_mut(array.as_ptr() as *mut jlong, array.len());
            let data: Vec<_> = data.iter().map(|v| (*(*v as *mut NodeRef)).id()).collect();
            mason.add_children(node.id(), data.as_slice());
        };
    }
}

fn native_add_child(taffy: jlong, node: jlong, child: jlong) {
    if taffy == 0 || node == 0 || child == 0 {
        return;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        let child = &*(child as *mut NodeRef);
        mason.add_child(node.id(), child.id());
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeAddChild(taffy: jlong, node: jlong, child: jlong) {
    native_add_child(taffy, node, child)
}

#[no_mangle]
pub extern "system" fn NodeNativeAddChildNormal(
    _env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    child: jlong,
) {
    native_add_child(taffy, node, child)
}

fn native_replace_child_at(taffy: jlong, node: jlong, child: jlong, index: jint) -> jlong {
    if taffy == 0 || node == 0 || child == 0 {
        return 0;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        let child = &*(child as *mut NodeRef);
        let ret = mason
            .replace_child_at_index(node.id(), child.id(), index as usize)
            .map(|v| Box::into_raw(Box::new(v)) as jlong)
            .unwrap_or_default();

        ret
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeReplaceChildAt(
    taffy: jlong,
    node: jlong,
    child: jlong,
    index: jint,
) -> jlong {
    native_replace_child_at(taffy, node, child, index)
}

#[no_mangle]
pub extern "system" fn NodeNativeReplaceChildAtNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    child: jlong,
    index: jint,
) -> jlong {
    native_replace_child_at(taffy, node, child, index)
}

fn native_add_child_at(taffy: jlong, node: jlong, child: jlong, index: jint) {
    if taffy == 0 || node == 0 || child == 0 {
        return;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        let child = &*(child as *mut NodeRef);
        mason.add_child_at_index(node.id(), child.id(), index as usize);
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeAddChildAt(taffy: jlong, node: jlong, child: jlong, index: jint) {
    native_add_child_at(taffy, node, child, index)
}

#[no_mangle]
pub extern "system" fn NodeNativeAddChildAtNormal(
    _env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    child: jlong,
    index: jint,
) {
    native_add_child_at(taffy, node, child, index)
}

fn native_insert_child_before(taffy: jlong, node: jlong, child: jlong, reference: jlong) {
    if taffy == 0 || node == 0 || child == 0 || reference == 0 {
        return;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        let child = &*(child as *mut NodeRef);
        let reference = &*(reference as *mut NodeRef);
        mason.insert_child_before(node.id(), child.id(), reference.id());
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeInsertChildBefore(
    taffy: jlong,
    node: jlong,
    child: jlong,
    reference: jlong,
) {
    native_insert_child_before(taffy, node, child, reference)
}

#[no_mangle]
pub extern "system" fn NodeNativeInsertChildBeforeNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    child: jlong,
    reference: jlong,
) {
    native_insert_child_before(taffy, node, child, reference)
}

fn native_insert_child_after(taffy: jlong, node: jlong, child: jlong, reference: jlong) {
    if taffy == 0 || node == 0 || child == 0 || reference == 0 {
        return;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        let child = &*(child as *mut NodeRef);
        let reference = &*(reference as *mut NodeRef);
        mason.insert_child_after(node.id(), child.id(), reference.id());
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeInsertChildAfter(
    taffy: jlong,
    node: jlong,
    child: jlong,
    reference: jlong,
) {
    native_insert_child_after(taffy, node, child, reference)
}

#[no_mangle]
pub extern "system" fn NodeNativeInsertChildAfterNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    child: jlong,
    reference: jlong,
) {
    native_insert_child_after(taffy, node, child, reference)
}

fn native_dirty(taffy: jlong, node: jlong) -> jboolean {
    if taffy == 0 || node == 0 {
        return JNI_FALSE;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);

        if mason.dirty(node.id()) {
            return JNI_TRUE;
        }
    }

    JNI_FALSE
}

#[no_mangle]
pub extern "system" fn NodeNativeDirty(taffy: jlong, node: jlong) -> jboolean {
    native_dirty(taffy, node)
}

#[no_mangle]
pub extern "system" fn NodeNativeDirtyNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
) -> jboolean {
    native_dirty(taffy, node)
}

fn native_mark_dirty(taffy: jlong, node: jlong) {
    if taffy == 0 || node == 0 {
        return;
    }
    let call = call_enter("NodeNativeMarkDirty", taffy, node);
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        mason.mark_dirty(node.id());
    }
    call_exit("NodeNativeMarkDirty", call);
}

#[no_mangle]
pub extern "system" fn NodeNativeMarkDirty(taffy: jlong, node: jlong) {
    native_mark_dirty(taffy, node)
}

#[no_mangle]
pub extern "system" fn NodeNativeMarkDirtyNormal(_: JNIEnv, _: JClass, taffy: jlong, node: jlong) {
    native_mark_dirty(taffy, node)
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_Node_nativeIsChildrenSame(
    mut env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    children: jlongArray,
) -> jboolean {
    if taffy == 0 || node == 0 {
        return JNI_FALSE;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);

        let children: JPrimitiveArray<jlong> = JPrimitiveArray::from_raw(children);
        let ret = match env.get_array_elements_critical(&children, ReleaseMode::NoCopyBack) {
            Ok(array) => {
                let size = array.len();
                if mason.child_count(node.id()) != size {
                    return JNI_TRUE;
                }
                let data = std::slice::from_raw_parts_mut(array.as_ptr() as *mut jlong, size);
                let data: Vec<_> = data.iter().map(|v| (*(*v as *mut NodeRef)).id()).collect();

                if mason.is_children_same(node.id(), data.as_slice()) {
                    return JNI_TRUE;
                }
                JNI_FALSE
            }
            Err(_) => JNI_FALSE,
        };

        ret
    }
}

fn native_remove_children(taffy: jlong, node: jlong) {
    if taffy == 0 || node == 0 {
        return;
    }
    let call = call_enter("NodeNativeRemoveChildren", taffy, node);
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        mason.remove_children(node.id());
    }
    call_exit("NodeNativeRemoveChildren", call);
}

#[no_mangle]
pub extern "system" fn NodeNativeRemoveChildren(taffy: jlong, node: jlong) {
    native_remove_children(taffy, node)
}

#[no_mangle]
pub extern "system" fn NodeNativeRemoveChildrenNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
) {
    native_remove_children(taffy, node)
}

fn native_remove_child_at(taffy: jlong, node: jlong, index: jint) -> jlong {
    if taffy == 0 || node == 0 {
        return 0;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);

        let ret = mason
            .remove_child_at_index(node.id(), index as usize)
            .map(|v| Box::into_raw(Box::new(v)) as jlong)
            .unwrap_or_default();

        ret
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeRemoveChildAt(taffy: jlong, node: jlong, index: jint) -> jlong {
    native_remove_child_at(taffy, node, index)
}

#[no_mangle]
pub extern "system" fn NodeNativeRemoveChildAtNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    index: jint,
) -> jlong {
    native_remove_child_at(taffy, node, index)
}

fn native_remove_child(taffy: jlong, node: jlong, child: jlong) -> jlong {
    if taffy == 0 || node == 0 || child == 0 {
        return 0;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        let child = &*(child as *mut NodeRef);
        match mason.remove_child(node.id(), child.id()) {
            None => 0,
            Some(value) => Box::into_raw(Box::new(value)) as jlong,
        }
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeRemoveChild(taffy: jlong, node: jlong, child: jlong) -> jlong {
    native_remove_child(taffy, node, child)
}

#[no_mangle]
pub extern "system" fn NodeNativeRemoveChildNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    child: jlong,
) -> jlong {
    native_remove_child(taffy, node, child)
}

#[no_mangle]
pub extern "system" fn nativeGetChildren(
    env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
) -> jlongArray {
    if taffy == 0 || node == 0 {
        return env.new_long_array(0_i32).unwrap().into_raw();
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        let children = mason.children(node.id());

        let array = env.new_long_array(children.len() as i32).unwrap();
        let buf: Vec<jlong> = children
            .into_iter()
            .map(|v| Box::into_raw(Box::new(v)) as jlong)
            .collect();
        env.set_long_array_region(&array, 0, buf.as_slice())
            .unwrap();

        array.into_raw()
    }
}

fn native_set_context(taffy: jlong, node: jlong, measure: jint) {
    if taffy == 0 || node == 0 {
        return;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        mason.set_measure(node.id(), measure);
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeSetContext(taffy: jlong, node: jlong, measure: jint) {
    native_set_context(taffy, node, measure)
}

#[no_mangle]
pub extern "system" fn NodeNativeSetContextNormal(
    _: JNIEnv,
    _: JObject,
    taffy: jlong,
    node: jlong,
    measure: jint,
) {
    native_set_context(taffy, node, measure)
}

fn native_remove_context(taffy: jlong, node: jlong) {
    if taffy == 0 || node == 0 {
        return;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node = &*(node as *mut NodeRef);
        mason.set_measure(node.id(), -1);
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeRemoveContext(taffy: jlong, node: jlong) {
    native_remove_context(taffy, node)
}

#[no_mangle]
pub extern "system" fn NodeNativeRemoveContextNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
) {
    native_remove_context(taffy, node)
}

#[no_mangle]
pub extern "system" fn NodeNativeSetChildren(
    mut env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    children: jlongArray,
) {
    if taffy == 0 || node == 0 {
        return;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);

        let node = &*(node as *mut NodeRef);

        let children: JPrimitiveArray<jlong> = JPrimitiveArray::from_raw(children);
        match env.get_array_elements_critical(&children, ReleaseMode::NoCopyBack) {
            Ok(array) => {
                let data: Vec<_> =
                    std::slice::from_raw_parts_mut(array.as_ptr() as *mut jlong, array.len())
                        .iter()
                        .map(|v| (*(*v as *mut NodeRef)).id())
                        .collect();

                mason.set_children(node.id(), data.as_slice());
            }
            Err(_) => {}
        };
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeSetSegments(
    mut env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    children: jobjectArray,
) {
    if taffy == 0 || node == 0 {
        return;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);

        let node = &*(node as *mut NodeRef);

        let inline_segment = INLINE_SEGMENT.get().unwrap();

        let children = JObjectArray::from_raw(children);
        let count = env.get_array_length(&children).unwrap_or_default();
        let mut child: Vec<InlineSegment> = vec![];
        for i in 0..count {
            if let Ok(segment) = env.get_object_array_element(&children, i) {
                let kind = env
                    .get_field_unchecked(&segment, inline_segment.kind, JAVA_INT_TYPE)
                    .and_then(|v| v.i())
                    .unwrap_or(-1);
                match kind {
                    0 => {
                        let width = env
                            .get_field_unchecked(
                                &segment,
                                inline_segment.text_width,
                                JAVA_FLOAT_TYPE,
                            )
                            .and_then(|v| v.f())
                            .unwrap_or(0f32);

                        let ascent = env
                            .get_field_unchecked(
                                &segment,
                                inline_segment.text_ascent,
                                JAVA_FLOAT_TYPE,
                            )
                            .and_then(|v| v.f())
                            .unwrap_or(0f32);

                        let descent = env
                            .get_field_unchecked(
                                &segment,
                                inline_segment.text_descent,
                                JAVA_FLOAT_TYPE,
                            )
                            .and_then(|v| v.f())
                            .unwrap_or(0f32);

                        let flags = env
                            .get_field_unchecked(
                                &segment,
                                inline_segment.text_flags,
                                ReturnType::Primitive(jni::signature::Primitive::Byte),
                            )
                            .and_then(|v| v.b())
                            .unwrap_or(0i8) as u8;

                        child.push(InlineSegment::Text {
                            flags,
                            width,
                            ascent,
                            descent,
                        });
                    }
                    1 => {
                        let id = env
                            .get_field_unchecked(
                                &segment,
                                inline_segment.inline_node_ptr,
                                JAVA_LONG_TYPE,
                            )
                            .and_then(|v| v.j())
                            .unwrap_or(0i64);

                        let descent = env
                            .get_field_unchecked(
                                &segment,
                                inline_segment.inline_child_descent,
                                JAVA_FLOAT_TYPE,
                            )
                            .and_then(|v| v.f())
                            .unwrap_or(0f32);

                        let mut child_id: Option<Id> = None;
                        if id != 0 {
                            let node = &*(id as *mut NodeRef);
                            child_id = Some(node.id());
                        }

                        child.push(InlineSegment::InlineChild {
                            id: child_id,
                            baseline: descent,
                        });
                    }
                    2 => child.push(InlineSegment::LineBreak),
                    _ => {}
                }
            }
        }

        mason.set_segments(node.id(), child);
    }
}

fn native_set_android_node(taffy: jlong, node: jlong, android_node: jint) {
    if taffy == 0 || node == 0 {
        return;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);

        let node = &*(node as *mut NodeRef);

        if android_node == -1 {
            mason.clear_android_node(node.id());
        } else {
            mason.set_android_node(node.id(), Some(android_node));
        }
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeSetAndroidNode(taffy: jlong, node: jlong, android_node: jint) {
    native_set_android_node(taffy, node, android_node);
}

#[no_mangle]
pub extern "system" fn NodeNativeSetSegmentsPacked(
    mut env: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    floats: JFloatArray,
    longs: JLongArray,
    kinds: JIntArray,
) {
    if taffy == 0 || node == 0 {
        return;
    }
    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        let node_ref = &*(node as *mut NodeRef);

        // Copy primitive arrays into Rust-owned buffers to avoid nested mutable borrows
        let klen = env.get_array_length(&kinds).unwrap_or(0) as usize;
        let flen = env.get_array_length(&floats).unwrap_or(0) as usize;
        let llen = env.get_array_length(&longs).unwrap_or(0) as usize;

        if klen == 0 {
            mason.set_segments(node_ref.id(), Vec::new());
            return;
        }

        let mut kvec: Vec<jint> = vec![0; klen];
        let mut fvec: Vec<jfloat> = vec![0.0; flen];
        let mut lvec: Vec<jlong> = vec![0; llen];

        // Read array regions into our buffers (no long-lived borrows on `env`)
        let _ = env.get_int_array_region(kinds, 0, &mut kvec);
        let _ = env.get_float_array_region(floats, 0, &mut fvec);
        let _ = env.get_long_array_region(longs, 0, &mut lvec);

        let mut child: Vec<InlineSegment> = Vec::with_capacity(klen);
        for i in 0..klen {
            let kind = kvec[i] as i32;
            match kind {
                0 => {
                    let base = i.checked_mul(4).unwrap_or(0);
                    let width = *fvec.get(base).unwrap_or(&0.0);
                    let ascent = *fvec.get(base + 1).unwrap_or(&0.0);
                    let descent = *fvec.get(base + 2).unwrap_or(&0.0);
                    let flags = *fvec.get(base + 3).unwrap_or(&0.0);
                    child.push(InlineSegment::Text {
                        flags: flags.clamp(0f32, 255f32) as u8,
                        width,
                        ascent,
                        descent,
                    });
                }

                1 => {
                    let idraw = *lvec.get(i).unwrap_or(&0);
                    let baseline = *fvec.get(i.checked_mul(4).unwrap_or(0)).unwrap_or(&0.0);
                    let mut child_id: Option<Id> = None;
                    if idraw != 0 {
                        let node_ptr = &*(idraw as *mut NodeRef);
                        child_id = Some(node_ptr.id());
                    }
                    child.push(InlineSegment::InlineChild {
                        id: child_id,
                        baseline,
                    });
                }

                2 => child.push(InlineSegment::LineBreak),
                _ => {}
            }
        }

        mason.set_segments(node_ref.id(), child);
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeSetAndroidNodeNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    node: jlong,
    android_node: jint,
) {
    native_set_android_node(taffy, node, android_node);
}

#[no_mangle]
pub extern "system" fn NodeNativeNewImageNode(taffy: jlong) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        Box::into_raw(Box::new(mason.create_image_node())) as jlong
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeNewButtonNode(taffy: jlong) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        Box::into_raw(Box::new(mason.create_button_node())) as jlong
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeNewButtonNodeNormal(_: JNIEnv, _: JClass, taffy: jlong) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        Box::into_raw(Box::new(mason.create_button_node())) as jlong
    }
}

fn native_new_button_node_with_context(taffy: jlong, measure: jint) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);

        let node = mason.create_button_node();

        mason.set_text_engine_measure(node.id(), measure);

        Box::into_raw(Box::new(node)) as jlong
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeNewButtonNodeWithContext(taffy: jlong, measure: jint) -> jlong {
    native_new_button_node_with_context(taffy, measure)
}

#[no_mangle]
pub extern "system" fn NodeNativeNewButtonNodeWithContextNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    measure: jint,
) -> jlong {
    native_new_button_node_with_context(taffy, measure)
}

#[no_mangle]
pub extern "system" fn NodeNativeNewImageNodeNormal(_: JNIEnv, _: JClass, taffy: jlong) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        Box::into_raw(Box::new(mason.create_image_node())) as jlong
    }
}

fn native_new_image_node_with_context(taffy: jlong, measure: jint) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);

        let node = mason.create_image_node();

        mason.setup(node.id(), measure);

        Box::into_raw(Box::new(node)) as jlong
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeNewImageNodeWithContext(taffy: jlong, measure: jint) -> jlong {
    native_new_image_node_with_context(taffy, measure)
}

#[no_mangle]
pub extern "system" fn NodeNativeNewImageNodeWithContextNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    measure: jint,
) -> jlong {
    native_new_image_node_with_context(taffy, measure)
}

#[no_mangle]
pub extern "system" fn NodeNativeNewLineBreakNodeNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        Box::into_raw(Box::new(mason.create_line_break_node())) as jlong
    }
}

fn native_new_line_break_node_with_context(taffy: jlong, measure: jint) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);

        let node = mason.create_line_break_node();

        mason.setup(node.id(), measure);

        Box::into_raw(Box::new(node)) as jlong
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeNewLineBreakNodeWithContext(taffy: jlong, measure: jint) -> jlong {
    native_new_line_break_node_with_context(taffy, measure)
}

#[no_mangle]
pub extern "system" fn NodeNativeNewLineBreakNodeWithContextNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    measure: jint,
) -> jlong {
    native_new_line_break_node_with_context(taffy, measure)
}

#[no_mangle]
pub extern "system" fn NodeNativeNewListItemNodeNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);
        Box::into_raw(Box::new(mason.create_list_item_node())) as jlong
    }
}

fn native_new_list_item_node_with_context(taffy: jlong, measure: jint) -> jlong {
    if taffy == 0 {
        return 0;
    }

    unsafe {
        let mason = &mut *(taffy as *mut Mason);

        let node = mason.create_list_item_node();

        mason.setup(node.id(), measure);

        Box::into_raw(Box::new(node)) as jlong
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeNewListItemNodeWithContext(taffy: jlong, measure: jint) -> jlong {
    native_new_list_item_node_with_context(taffy, measure)
}

#[no_mangle]
pub extern "system" fn NodeNativeNewListItemNodeWithContextNormal(
    _: JNIEnv,
    _: JClass,
    taffy: jlong,
    measure: jint,
) -> jlong {
    native_new_list_item_node_with_context(taffy, measure)
}

#[no_mangle]
pub extern "system" fn NodeNativeGetStateBuffer(
    mut env: JNIEnv,
    _: JClass,
    mason: jlong,
    node: jlong,
) -> jint {
    if mason == 0 || node == 0 {
        return -1;
    }
    unsafe {
        let mason = &mut *(mason as *mut Mason);
        let node = &mut *(node as *mut NodeRef);

        let data = mason.node_state_data(node.id());
        if data >= 0 {
            return data;
        }

        let (ptr, len) = mason.node_state_data_raw_mut(node.id());

        if ptr.is_null() || len == 0 {
            return -1;
        }

        unsafe {
            match env.new_direct_byte_buffer(ptr as _, len) {
                Ok(buffer) => match mason_core::JVM_CACHE.get() {
                    Some(cache) => {
                        let manager =
                            unsafe { JClass::from_raw(cache.object_manager_clazz.as_raw()) };
                        let result = unsafe {
                            env.call_static_method_unchecked(
                                manager,
                                cache.object_manager_add_id,
                                ReturnType::Primitive(jni::signature::Primitive::Int),
                                &[jni::sys::jvalue {
                                    l: buffer.into_raw(),
                                }],
                            )
                        };

                        match result {
                            Ok(result) => result.i().unwrap_or(-1),
                            Err(_) => -1,
                        }
                    }
                    None => -1,
                },
                Err(_) => -1,
            }
        }
    }
}

fn native_set_stretch_root(mason: jlong, node: jlong, value: jboolean) {
    if mason == 0 || node == 0 {
        return;
    }
    unsafe {
        let mason = &mut *(mason as *mut Mason);
        let node = &*(node as *mut NodeRef);
        mason.set_stretch_root(node.id(), value != 0);
    }
}

/// A layout root laid out as a block-level box filling the offered width (a list row).
#[no_mangle]
pub extern "system" fn NodeNativeSetStretchRoot(mason: jlong, node: jlong, value: jboolean) {
    native_set_stretch_root(mason, node, value)
}

#[no_mangle]
pub extern "system" fn NodeNativeSetStretchRootNormal(
    _: JNIEnv,
    _: JClass,
    mason: jlong,
    node: jlong,
    value: jboolean,
) {
    native_set_stretch_root(mason, node, value)
}

fn native_set_details(mason: jlong, node: jlong, role: jint, open: jboolean) {
    if mason == 0 || node == 0 {
        return;
    }
    unsafe {
        let mason = &mut *(mason as *mut Mason);
        let node = &*(node as *mut NodeRef);
        mason.set_details(node.id(), role as u8, open != 0);
    }
}

/// `<details>`/`<summary>` role (0 none, 1 details, 2 summary) and whether a details is open.
#[no_mangle]
pub extern "system" fn NodeNativeSetDetails(mason: jlong, node: jlong, role: jint, open: jboolean) {
    native_set_details(mason, node, role, open)
}

#[no_mangle]
pub extern "system" fn NodeNativeSetDetailsNormal(
    _: JNIEnv,
    _: JClass,
    mason: jlong,
    node: jlong,
    role: jint,
    open: jboolean,
) {
    native_set_details(mason, node, role, open)
}

/// An offset packed as its x and y float bits; NaN when the container doesn't snap.
fn packed_offset(at: Option<(f32, f32)>) -> jlong {
    let (x, y) = at.unwrap_or((f32::NAN, f32::NAN));
    ((x.to_bits() as u64) << 32 | y.to_bits() as u64) as jlong
}

#[allow(clippy::too_many_arguments)]
fn native_snap_scroll(
    mason: jlong,
    node: jlong,
    from_x: jfloat,
    from_y: jfloat,
    to_x: jfloat,
    to_y: jfloat,
    max_x: jfloat,
    max_y: jfloat,
    directional: jboolean,
) -> jlong {
    if mason == 0 || node == 0 {
        return packed_offset(None);
    }
    unsafe {
        let mason = &mut *(mason as *mut Mason);
        let node = &*(node as *mut NodeRef);
        packed_offset(mason.snap_scroll(
            node.id(),
            SnapScroll {
                from: (from_x, from_y),
                to: (to_x, to_y),
                max: (max_x, max_y),
                directional: directional != 0,
                port: None,
            },
        ))
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeSnapScroll(
    mason: jlong,
    node: jlong,
    from_x: jfloat,
    from_y: jfloat,
    to_x: jfloat,
    to_y: jfloat,
    max_x: jfloat,
    max_y: jfloat,
    directional: jboolean,
) -> jlong {
    native_snap_scroll(
        mason, node, from_x, from_y, to_x, to_y, max_x, max_y, directional,
    )
}

#[no_mangle]
pub extern "system" fn NodeNativeSnapScrollNormal(
    _: JNIEnv,
    _: JClass,
    mason: jlong,
    node: jlong,
    from_x: jfloat,
    from_y: jfloat,
    to_x: jfloat,
    to_y: jfloat,
    max_x: jfloat,
    max_y: jfloat,
    directional: jboolean,
) -> jlong {
    native_snap_scroll(
        mason, node, from_x, from_y, to_x, to_y, max_x, max_y, directional,
    )
}

fn native_resnap_scroll(
    mason: jlong,
    node: jlong,
    x: jfloat,
    y: jfloat,
    max_x: jfloat,
    max_y: jfloat,
) -> jlong {
    if mason == 0 || node == 0 {
        return packed_offset(None);
    }
    unsafe {
        let mason = &mut *(mason as *mut Mason);
        let node = &*(node as *mut NodeRef);
        packed_offset(mason.resnap_scroll(node.id(), (x, y), (max_x, max_y), None))
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeResnapScroll(
    mason: jlong,
    node: jlong,
    x: jfloat,
    y: jfloat,
    max_x: jfloat,
    max_y: jfloat,
) -> jlong {
    native_resnap_scroll(mason, node, x, y, max_x, max_y)
}

#[no_mangle]
pub extern "system" fn NodeNativeResnapScrollNormal(
    _: JNIEnv,
    _: JClass,
    mason: jlong,
    node: jlong,
    x: jfloat,
    y: jfloat,
    max_x: jfloat,
    max_y: jfloat,
) -> jlong {
    native_resnap_scroll(mason, node, x, y, max_x, max_y)
}

#[no_mangle]
pub extern "system" fn nativeTableBackdrop(
    env: JNIEnv,
    _: JClass,
    mason: jlong,
    node: jlong,
) -> jfloatArray {
    if mason == 0 || node == 0 {
        return std::ptr::null_mut();
    }
    let cells = unsafe {
        let mason = &*(mason as *mut Mason);
        mason.table_backdrop((*(node as *mut NodeRef)).id())
    };
    let Some(values) = cells.map(|c| c.concat()) else {
        return std::ptr::null_mut();
    };
    let Ok(array) = env.new_float_array(values.len() as i32) else {
        return std::ptr::null_mut();
    };
    let _ = env.set_float_array_region(&array, 0, &values);
    array.into_raw()
}

pub extern "system" fn nativeSetTransform(
    env: JNIEnv,
    _: JClass,
    mason: jlong,
    node: jlong,
    value: JString,
    em: jfloat,
    rem: jfloat,
    viewport_width: jfloat,
    viewport_height: jfloat,
    scale: jfloat,
) -> jboolean {
    if mason == 0 || node == 0 {
        return JNI_FALSE;
    }
    let basis = mason_core::css::filter::LengthBasis {
        em,
        rem,
        viewport: (viewport_width, viewport_height),
    };
    let value = crate::style::get_string_lossy(&env, &value);
    unsafe {
        let mason = &mut *(mason as *mut Mason);
        let id = (*(node as *mut NodeRef)).id();
        mason.set_transform(id, value.as_deref().unwrap_or(""), basis, scale) as jboolean
    }
}

pub extern "system" fn nativePlacedIn3d(
    env: JNIEnv,
    _: JClass,
    mason: jlong,
    node: jlong,
    out: jni::objects::JFloatArray,
) -> jboolean {
    if mason == 0 || node == 0 {
        return JNI_FALSE;
    }
    let placed = unsafe {
        let mason = &*(mason as *mut Mason);
        mason.placed_in_3d((*(node as *mut NodeRef)).id())
    };
    let Some(placed) = placed else {
        return JNI_FALSE;
    };
    env.set_float_array_region(&out, 0, &placed.to_array()).is_ok() as jboolean
}

fn native_inline_margins(mason: jlong, node: jlong, basis: jfloat, vertical: jboolean) -> jlong {
    if mason == 0 || node == 0 {
        return 0;
    }
    unsafe {
        let mason = &*(mason as *mut Mason);
        let node = &*(node as *mut NodeRef);
        let [top, right, bottom, left] = mason.inline_margins(node.id(), basis);
        packed_offset(Some(if vertical == JNI_TRUE {
            (top, bottom)
        } else {
            (left, right)
        }))
    }
}

/// An inline element's left and right margins, or its top and bottom ones.
#[no_mangle]
pub extern "system" fn NodeNativeInlineMargins(
    mason: jlong,
    node: jlong,
    basis: jfloat,
    vertical: jboolean,
) -> jlong {
    native_inline_margins(mason, node, basis, vertical)
}

#[no_mangle]
pub extern "system" fn NodeNativeInlineMarginsNormal(
    _: JNIEnv,
    _: JClass,
    mason: jlong,
    node: jlong,
    basis: jfloat,
    vertical: jboolean,
) -> jlong {
    native_inline_margins(mason, node, basis, vertical)
}

fn native_sticky_shift(
    mason: jlong,
    node: jlong,
    scroller: jlong,
    x: jfloat,
    y: jfloat,
    offset_x: jfloat,
    offset_y: jfloat,
) -> jlong {
    if mason == 0 || node == 0 || scroller == 0 {
        return packed_offset(Some((0.0, 0.0)));
    }
    unsafe {
        let mason = &*(mason as *mut Mason);
        let node = &*(node as *mut NodeRef);
        let scroller = &*(scroller as *mut NodeRef);
        let scroll = StickyScroll {
            origin: (x, y),
            offset: (offset_x, offset_y),
            port: None,
        };
        packed_offset(Some(mason.sticky_shift(node.id(), scroller.id(), scroll)))
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeStickyShift(
    mason: jlong,
    node: jlong,
    scroller: jlong,
    x: jfloat,
    y: jfloat,
    offset_x: jfloat,
    offset_y: jfloat,
) -> jlong {
    native_sticky_shift(mason, node, scroller, x, y, offset_x, offset_y)
}

#[no_mangle]
pub extern "system" fn NodeNativeStickyShiftNormal(
    _: JNIEnv,
    _: JClass,
    mason: jlong,
    node: jlong,
    scroller: jlong,
    x: jfloat,
    y: jfloat,
    offset_x: jfloat,
    offset_y: jfloat,
) -> jlong {
    native_sticky_shift(mason, node, scroller, x, y, offset_x, offset_y)
}

/// `scroll-padding` for edges 0 to 3 (top, right, bottom, left), `scroll-margin` for 4 to 7.
fn native_scroll_edge(mason: jlong, node: jlong, edge: jint) -> jfloat {
    if mason == 0 || node == 0 {
        return 0.0;
    }
    unsafe {
        let mason = &*(mason as *mut Mason);
        let node = &*(node as *mut NodeRef);
        let edges = if edge < 4 {
            mason.scroll_padding(node.id(), None)
        } else {
            mason.scroll_margin(node.id())
        };
        edges[(edge & 3) as usize]
    }
}

#[no_mangle]
pub extern "system" fn NodeNativeScrollEdge(mason: jlong, node: jlong, edge: jint) -> jfloat {
    native_scroll_edge(mason, node, edge)
}

#[no_mangle]
pub extern "system" fn NodeNativeScrollEdgeNormal(
    _: JNIEnv,
    _: JClass,
    mason: jlong,
    node: jlong,
    edge: jint,
) -> jfloat {
    native_scroll_edge(mason, node, edge)
}
