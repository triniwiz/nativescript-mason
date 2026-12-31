package org.nativescript.mason.masonkit

import android.content.Context
import android.view.View
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class MasonImageLoaderTest {

  @After
  fun restoreDefaultLoader() {
    MasonImageLoader.current = GlideMasonImageLoader
  }

  @Test
  fun defaultLoaderIsGlideMasonImageLoader() {
    assertSame(GlideMasonImageLoader, MasonImageLoader.current)
  }

  @Test
  fun customLoaderRegistrationAndCancellation() {
    var lastSource: String? = null
    var lastWidth = 0
    var lastHeight = 0
    var cancelled = false
    var failedCalled = false

    val custom = object : MasonImageLoader {
      override fun loadBitmap(
        context: Context,
        view: View?,
        source: String,
        width: Int,
        height: Int,
        callback: MasonImageLoader.Callback
      ): MasonImageLoader.RequestHandle {
        lastSource = source
        lastWidth = width
        lastHeight = height
        callback.onLoadFailed(null)
        return MasonImageLoader.RequestHandle { cancelled = true }
      }
    }

    MasonImageLoader.current = custom
    assertSame(custom, MasonImageLoader.current)

    val handle = MasonImageLoader.current.loadBitmap(
      context = android.app.Application(),
      view = null,
      source = "https://example.com/photo.png",
      width = 128,
      height = 64,
      callback = object : MasonImageLoader.Callback {
        override fun onResourceReady(bitmap: android.graphics.Bitmap) {}
        override fun onLoadFailed(errorDrawable: android.graphics.drawable.Drawable?) {
          failedCalled = true
        }
      }
    )

    assertEquals("https://example.com/photo.png", lastSource)
    assertEquals(128, lastWidth)
    assertEquals(64, lastHeight)
    assertTrue(failedCalled)

    handle?.cancel()
    assertTrue(cancelled)
  }

  @Test
  fun resolveSourceHandlesRemoteAbsoluteAndAppRelativeUrls() {
    val ctx = android.app.Application()

    assertEquals(
      "https://cdn.example.org/img.webp",
      MasonImageLoader.resolveSource(ctx, "https://cdn.example.org/img.webp")
    )

    val abs = MasonImageLoader.resolveSource(ctx, "/data/local/tmp/sample.png")
    assertTrue(abs is File)
    assertEquals(File("/data/local/tmp/sample.png"), abs)

    val rel = MasonImageLoader.resolveSource(ctx, "~/images/hero.png", appFolder = "/app/root")
    assertTrue(rel is File)
    assertEquals(File("/app/root", "images/hero.png"), rel)
  }

  @Test
  fun masonExposesJvmStaticImageLoaderAccessors() {
    // Load class metadata without running <clinit> (native library is absent on host JVM).
    val masonClass = Class.forName(
      "org.nativescript.mason.masonkit.Mason",
      false,
      MasonImageLoader::class.java.classLoader
    )
    val getter = masonClass.getMethod("getImageLoader")
    val setter = masonClass.getMethod("setImageLoader", MasonImageLoader::class.java)
    assertEquals(MasonImageLoader::class.java, getter.returnType)
    assertEquals(Void.TYPE, setter.returnType)
  }
}
