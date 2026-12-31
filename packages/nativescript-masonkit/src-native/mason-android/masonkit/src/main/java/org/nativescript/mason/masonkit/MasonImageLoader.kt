package org.nativescript.mason.masonkit

import android.content.Context
import android.graphics.Bitmap
import android.graphics.drawable.Drawable
import android.view.View
import com.bumptech.glide.Glide
import com.bumptech.glide.request.target.CustomTarget
import com.bumptech.glide.request.target.Target
import com.bumptech.glide.request.transition.Transition
import java.io.File

/**
 * Pluggable image loading backend for Mason (`<img>`, CSS `background-image`, and
 * `border-image` / `mask-border` raster sources).
 *
 * Replace [Mason.imageLoader] (or [MasonImageLoader.current]) to use Coil, Fresco,
 * Picasso, or a custom image pipeline while keeping Glide as the default.
 */
interface MasonImageLoader {
  /** Handle returned by [loadBitmap] to cancel an in-flight request. */
  fun interface RequestHandle {
    fun cancel()
  }

  /** Delivery callbacks for an asynchronous bitmap load. */
  interface Callback {
    fun onResourceReady(bitmap: Bitmap)
    fun onLoadFailed(errorDrawable: Drawable? = null) {}
    fun onLoadCleared(placeholder: Drawable? = null) {}
  }

  /**
   * Loads [source] (URL, `~/` app-relative path, or absolute file path) as a [Bitmap].
   * [width] and [height] are pixel size hints or [SIZE_ORIGINAL] when unconstrained.
   */
  fun loadBitmap(
    context: Context,
    view: View?,
    source: String,
    width: Int = SIZE_ORIGINAL,
    height: Int = SIZE_ORIGINAL,
    callback: Callback
  ): RequestHandle?

  companion object {
    const val SIZE_ORIGINAL: Int = Int.MIN_VALUE

    /** Active global image loader backing [Mason.imageLoader]. */
    @JvmStatic
    @Volatile
    var current: MasonImageLoader = GlideMasonImageLoader

    /**
     * Resolves a CSS/HTML image source string:
     * - `~/` resolves under [appFolder] (defaulting to [Mason.appFolder] or `context.filesDir/app`)
     * - `/` resolves as an absolute [File]
     * - anything else is returned unchanged as a URL string
     */
    @JvmStatic
    @JvmOverloads
    fun resolveSource(
      context: Context,
      url: String,
      appFolder: String? = null
    ): Any = when {
      url.startsWith("~/") -> {
        val base = appFolder?.let { File(it) }
          ?: (if (NativeHelpers.didInit) Mason.shared.appFolder?.let { File(it) } else null)
          ?: File(context.filesDir, "app")
        File(base, url.substring(2))
      }

      url.startsWith("/") -> File(url)
      else -> url
    }
  }
}

/** Default [MasonImageLoader] backed by Glide. */
object GlideMasonImageLoader : MasonImageLoader {
  override fun loadBitmap(
    context: Context,
    view: View?,
    source: String,
    width: Int,
    height: Int,
    callback: MasonImageLoader.Callback
  ): MasonImageLoader.RequestHandle {
    val targetWidth = if (width == MasonImageLoader.SIZE_ORIGINAL || width <= 0) {
      Target.SIZE_ORIGINAL
    } else {
      width
    }
    val targetHeight = if (height == MasonImageLoader.SIZE_ORIGINAL || height <= 0) {
      Target.SIZE_ORIGINAL
    } else {
      height
    }
    val target = object : CustomTarget<Bitmap>(targetWidth, targetHeight) {
      override fun onResourceReady(resource: Bitmap, transition: Transition<in Bitmap>?) {
        callback.onResourceReady(resource)
      }

      override fun onLoadFailed(errorDrawable: Drawable?) {
        super.onLoadFailed(errorDrawable)
        callback.onLoadFailed(errorDrawable)
      }

      override fun onLoadCleared(placeholder: Drawable?) {
        callback.onLoadCleared(placeholder)
      }
    }
    val requestManager = if (view != null) Glide.with(view) else Glide.with(context)
    requestManager
      .asBitmap()
      .load(MasonImageLoader.resolveSource(context, source))
      .into(target)
    return MasonImageLoader.RequestHandle {
      requestManager.clear(target)
    }
  }
}
