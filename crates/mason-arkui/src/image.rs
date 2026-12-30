//! Decoded images.

use crate::glib::Bytes;
use crate::graphene::Rect;
use crate::ops::{self, Bitmap, Canvas};
use crate::sys::*;
use std::cell::OnceCell;
use std::ptr;
use std::rc::Rc;

struct Pixelmap {
    native: *mut OH_PixelmapNative,
    drawing: *mut OH_Drawing_PixelMap,
}

impl Drop for Pixelmap {
    fn drop(&mut self) {
        unsafe {
            OH_Drawing_PixelMapDissolve(self.drawing);
            OH_PixelmapNative_Release(self.native);
        }
    }
}

impl Pixelmap {
    fn new(native: *mut OH_PixelmapNative) -> Pixelmap {
        Pixelmap {
            native,
            drawing: unsafe { OH_Drawing_PixelMapGetFromOhPixelMapNative(native) },
        }
    }

    fn from_pixels(pixels: &[u8], width: i32, height: i32) -> Option<Pixelmap> {
        unsafe {
            let mut options = ptr::null_mut();
            OH_PixelmapInitializationOptions_Create(&mut options);
            OH_PixelmapInitializationOptions_SetWidth(options, width as u32);
            OH_PixelmapInitializationOptions_SetHeight(options, height as u32);
            OH_PixelmapInitializationOptions_SetSrcPixelFormat(
                options,
                PIXEL_FORMAT_BGRA_8888 as i32,
            );
            OH_PixelmapInitializationOptions_SetPixelFormat(options, PIXEL_FORMAT_BGRA_8888 as i32);
            OH_PixelmapInitializationOptions_SetAlphaType(
                options,
                PIXELMAP_ALPHA_TYPE_PREMULTIPLIED as i32,
            );
            let mut native = ptr::null_mut();
            OH_PixelmapNative_CreatePixelmap(
                pixels.as_ptr() as *mut u8,
                pixels.len(),
                options,
                &mut native,
            );
            OH_PixelmapInitializationOptions_Release(options);
            (!native.is_null()).then(|| Pixelmap::new(native))
        }
    }
}

struct Inner {
    width: i32,
    height: i32,
    /// At least one of the two is set.
    bitmap: Option<Rc<Bitmap>>,
    pixelmap: OnceCell<Option<Pixelmap>>,
}

#[derive(Clone)]
pub struct Texture(Rc<Inner>);

impl PartialEq for Texture {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Texture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Texture({}x{})", self.0.width, self.0.height)
    }
}

struct Source(*mut OH_ImageSourceNative);

impl Drop for Source {
    fn drop(&mut self) {
        unsafe { OH_ImageSourceNative_Release(self.0) };
    }
}

impl Source {
    fn new(bytes: &[u8]) -> Option<Source> {
        let mut source = ptr::null_mut();
        unsafe {
            OH_ImageSourceNative_CreateFromData(bytes.as_ptr() as *mut u8, bytes.len(), &mut source)
        };
        (!source.is_null()).then_some(Source(source))
    }

    fn size(&self) -> Option<(i32, i32)> {
        unsafe {
            let mut info = ptr::null_mut();
            OH_ImageSourceInfo_Create(&mut info);
            let (mut w, mut h) = (0, 0);
            if OH_ImageSourceNative_GetImageInfo(self.0, 0, info) == 0 {
                OH_ImageSourceInfo_GetWidth(info, &mut w);
                OH_ImageSourceInfo_GetHeight(info, &mut h);
            }
            OH_ImageSourceInfo_Release(info);
            (w > 0 && h > 0).then_some((w as i32, h as i32))
        }
    }
}

pub fn declared_size(bytes: &[u8]) -> Option<(i32, i32)> {
    Source::new(bytes)?.size()
}

impl Texture {
    pub(crate) fn from_bitmap(bitmap: Rc<Bitmap>) -> Texture {
        Texture(Rc::new(Inner {
            width: bitmap.width,
            height: bitmap.height,
            bitmap: Some(bitmap),
            pixelmap: OnceCell::new(),
        }))
    }

    pub fn from_bytes(bytes: &Bytes) -> Result<Texture, ()> {
        let source = Source::new(bytes).ok_or(())?;
        let mut native = ptr::null_mut();
        unsafe {
            let mut options = ptr::null_mut();
            OH_DecodingOptions_Create(&mut options);
            OH_DecodingOptions_SetPixelFormat(options, PIXEL_FORMAT_BGRA_8888 as i32);
            OH_ImageSourceNative_CreatePixelmap(source.0, options, &mut native);
            OH_DecodingOptions_Release(options);
            if native.is_null() {
                return Err(());
            }
            let mut info = ptr::null_mut();
            let (mut w, mut h) = (0, 0);
            OH_PixelmapImageInfo_Create(&mut info);
            OH_PixelmapNative_GetImageInfo(native, info);
            OH_PixelmapImageInfo_GetWidth(info, &mut w);
            OH_PixelmapImageInfo_GetHeight(info, &mut h);
            OH_PixelmapImageInfo_Release(info);
            let pixelmap = OnceCell::from(Some(Pixelmap::new(native)));
            Ok(Texture(Rc::new(Inner {
                width: w as i32,
                height: h as i32,
                bitmap: None,
                pixelmap,
            })))
        }
    }

    pub fn width(&self) -> i32 {
        self.0.width
    }

    pub fn height(&self) -> i32 {
        self.0.height
    }

    fn pixelmap(&self) -> Option<&Pixelmap> {
        let Inner {
            width,
            height,
            bitmap,
            pixelmap,
        } = &*self.0;
        pixelmap
            .get_or_init(|| {
                let bitmap = bitmap.as_ref()?;
                Pixelmap::from_pixels(
                    unsafe { std::slice::from_raw_parts(bitmap.pixels(), bitmap.len()) },
                    *width,
                    *height,
                )
            })
            .as_ref()
    }

    pub(crate) fn draw(&self, canvas: &Canvas, to: &Rect) {
        let from = ops::raw_rect(&Rect::new(
            0.0,
            0.0,
            self.0.width as f32,
            self.0.height as f32,
        ));
        if let Some(pixelmap) = self.pixelmap() {
            unsafe {
                OH_Drawing_CanvasDrawPixelMapRect(
                    canvas.raw,
                    pixelmap.drawing,
                    from.0,
                    ops::raw_rect(to).0,
                    ops::sampling().0,
                )
            };
        }
    }

    /// The pixels, drawn first if they are only with the system.
    pub(crate) fn bitmap(&self) -> Rc<Bitmap> {
        if let Some(bitmap) = &self.0.bitmap {
            return bitmap.clone();
        }
        let bitmap = Bitmap::new(self.0.width, self.0.height);
        self.draw(
            &bitmap.canvas(),
            &Rect::new(0.0, 0.0, self.0.width as f32, self.0.height as f32),
        );
        bitmap
    }

    /// Premultiplied BGRA rows of `stride` bytes.
    pub fn download(&self, out: &mut [u8], stride: usize) {
        let bitmap = self.bitmap();
        let pixels = unsafe { std::slice::from_raw_parts(bitmap.pixels(), bitmap.len()) };
        let row = bitmap.stride().min(stride);
        for (from, to) in pixels.chunks(bitmap.stride()).zip(out.chunks_mut(stride)) {
            to[..row].copy_from_slice(&from[..row]);
        }
    }
}
