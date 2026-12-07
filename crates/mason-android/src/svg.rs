use std::cell::RefCell;

use jni::objects::{GlobalRef, JByteBuffer, JClass, JFloatArray, JStaticMethodID, JString};
use jni::signature::ReturnType;
use jni::sys::{jint, jvalue};
use jni::JNIEnv;
use once_cell::sync::OnceCell;
use mason_core::svg::{self, SvgFont, SvgTextRun, TextShaper};

use crate::style::get_string_lossy;

const SHAPER_CLASS: &str = "org/nativescript/mason/masonkit/SvgCoreShaper";
const SHAPE_SIGNATURE: &str = "(Ljava/lang/String;Ljava/lang/String;FIZFF)[F";

/// `SvgCoreShaper` and its `shape` method, resolved once.
static SHAPER: OnceCell<(GlobalRef, JStaticMethodID)> = OnceCell::new();

thread_local! {
    /// A result that didn't fit the caller's buffer, kept for `nativeTake` so the SVG isn't parsed twice.
    static PENDING: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

/// Shapes `<text>` through `SvgCoreShaper.shape` on the calling Java thread.
struct JniShaper<'a, 'local> {
    env: &'a mut JNIEnv<'local>,
}

const EMPTY_RUN: SvgTextRun = SvgTextRun { commands: Vec::new(), advance: 0.0, ascent: 0.0, descent: 0.0, x_height: 0.0 };

impl TextShaper for JniShaper<'_, '_> {
    fn shape(&mut self, text: &str, font: &SvgFont<'_>, letter_spacing: f32, word_spacing: f32) -> SvgTextRun {
        let env = &mut *self.env;
        let run = env.with_local_frame(8, |env| -> jni::errors::Result<SvgTextRun> {
            let text = env.new_string(text)?;
            let families = env.new_string(font.families.join("\u{1F}"))?;
            let (class, method) = SHAPER.get_or_try_init(|| -> jni::errors::Result<_> {
                let class = env.find_class(SHAPER_CLASS)?;
                let method = env.get_static_method_id(&class, "shape", SHAPE_SIGNATURE)?;
                Ok((env.new_global_ref(class)?, method))
            })?;
            let args = [
                jvalue { l: text.as_raw() },
                jvalue { l: families.as_raw() },
                jvalue { f: font.size },
                jvalue { i: font.weight },
                jvalue { z: font.italic as u8 },
                jvalue { f: letter_spacing },
                jvalue { f: word_spacing },
            ];
            // SAFETY: the method ID belongs to this class and the arguments match SHAPE_SIGNATURE.
            let result =
                unsafe { env.call_static_method_unchecked(<&JClass>::from(class.as_obj()), *method, ReturnType::Array, &args) }?;
            let array = JFloatArray::from(result.l()?);
            let len = env.get_array_length(&array)? as usize;
            let mut floats = vec![0f32; len];
            env.get_float_array_region(&array, 0, &mut floats)?;
            if len < 4 {
                return Ok(EMPTY_RUN);
            }
            let (advance, ascent, descent, x_height) = (floats[0], floats[1], floats[2], floats[3]);
            floats.drain(..4);
            Ok(SvgTextRun { commands: floats, advance, ascent, descent, x_height })
        });
        run.unwrap_or_else(|_| {
            let _ = env.exception_clear();
            EMPTY_RUN
        })
    }
}

fn copy_to(env: &mut JNIEnv, out: &JByteBuffer, bytes: &[u8]) -> bool {
    let (Ok(ptr), Ok(cap)) = (env.get_direct_buffer_address(out), env.get_direct_buffer_capacity(out)) else { return false };
    if bytes.len() > cap {
        return false;
    }
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len()) };
    true
}

/// Parses an SVG document into `out` (svg-buffer.schema) and returns the length; -1 when it isn't
/// a usable SVG. A length larger than `out` means call `nativeTake` with a buffer that holds it.
#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_SvgCore_nativeParse(
    mut env: JNIEnv,
    _: JClass,
    svg: JString,
    out: JByteBuffer,
) -> jint {
    let Some(source) = get_string_lossy(&env, &svg) else { return -1 };
    let doc = {
        let mut shaper = JniShaper { env: &mut env };
        svg::parse_document(&source, &mut shaper)
    };
    let Some(doc) = doc else { return -1 };
    let bytes = svg::encode_document(&doc);
    let len = bytes.len() as jint;
    if !copy_to(&mut env, &out, &bytes) {
        PENDING.with(|p| *p.borrow_mut() = Some(bytes));
    }
    len
}

/// Copies the result `nativeParse` couldn't fit into `out`; returns its length, or -1.
#[no_mangle]
pub extern "system" fn Java_org_nativescript_mason_masonkit_SvgCore_nativeTake(mut env: JNIEnv, _: JClass, out: JByteBuffer) -> jint {
    let Some(bytes) = PENDING.with(|p| p.borrow_mut().take()) else { return -1 };
    if copy_to(&mut env, &out, &bytes) { bytes.len() as jint } else { -1 }
}
