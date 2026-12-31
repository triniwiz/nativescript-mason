package org.nativescript.mason.masonkit

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.RectF
import android.os.Build
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import androidx.annotation.ChecksSdkIntAtLeast
import androidx.annotation.RequiresApi
import androidx.core.graphics.withSave
import java.nio.IntBuffer
import java.util.WeakHashMap
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

internal class BackdropHelper(private val target: View) {

  private var blurRadiusPx = 0f
  private var colorFilter: ColorMatrixColorFilter? = null
  private var filterChanged = true

  private var blurredBitmap: Bitmap? = null
  private var captureBitmap: Bitmap? = null
  private var pixels = IntArray(0)
  private var previousPixels = IntArray(0)
  private var contentWidth = 0
  private var contentHeight = 0

  private var reached = false
  private var settled = false
  private var captureCanvas: CaptureCanvas? = null
  private val below = ArrayList<BackdropHelper>()
  private var capturedAt = 0L

  private var group: BackdropGroup? = null
  private var enabled = false

  private var recorder: BackdropRecorder? = null
  private var recorderFailed = false

  @get:ChecksSdkIntAtLeast(api = Build.VERSION_CODES.S)
  private val drawsOnGpu: Boolean
    get() = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && gpuAllowed && !recorderFailed && target.isHardwareAccelerated

  private val targetLocation = IntArray(2)
  private val rootLocation = IntArray(2)
  private val clip = Rect()
  private val srcRect = Rect()
  private val dstRect = RectF()
  private val drawPaint = Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG)

  private val attachListener = object : View.OnAttachStateChangeListener {
    override fun onViewAttachedToWindow(v: View) = join()

    override fun onViewDetachedFromWindow(v: View) = leave()
  }

  /** Update the active filter chain. Pass null/empty to tear the helper down. */
  fun setFilter(filter: CSSFilters.CSSFilter?) {
    blurRadiusPx = filter?.backdropBlurRadiusPx() ?: 0f
    val colorMatrix: ColorMatrix? = filter?.buildBackdropColorMatrix()
    colorFilter = colorMatrix?.let { ColorMatrixColorFilter(it) }
    filterChanged = true
    if (filter != null && filter.filters.isNotEmpty() && (blurRadiusPx > 0f || colorMatrix != null)) {
      enable()
    } else {
      disable()
    }
  }

  private fun enable() {
    if (enabled) return
    enabled = true
    target.addOnAttachStateChangeListener(attachListener)
    if (target.isAttachedToWindow) join()
  }

  fun disable() {
    if (!enabled) return
    enabled = false
    target.removeOnAttachStateChangeListener(attachListener)
    leave()
    releaseBitmaps()
    recorder = null
  }

  private fun releaseBitmaps() {
    blurredBitmap?.recycle()
    blurredBitmap = null
    captureBitmap?.recycle()
    captureBitmap = null
    pixels = IntArray(0)
    previousPixels = IntArray(0)
  }

  private fun join() {
    if (group != null) return
    filterChanged = true
    group = BackdropGroup.of(findCaptureRoot()).also { it.add(this) }
  }

  private fun leave() {
    group?.remove(this)
    group = null
    below.clear()
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) recorder?.discard()
  }

  /**
   * Prefer the Activity content view over the window decor so toolbar/system
   * chrome is not included in the captured backdrop.
   */
  private fun findCaptureRoot(): View {
    var v: View = target
    while (true) {
      if (v.id == android.R.id.content) return v
      val parent = v.parent
      if (parent !is View) return target.rootView
      v = parent
    }
  }

  /**
   * Blur at a reduced resolution; larger radii can downscale further without
   * losing useful detail.
   */
  private fun downscaleFor(radiusPx: Float): Int = when {
    radiusPx <= 4f -> 2
    radiusPx <= 16f -> 4
    else -> 8
  }

  fun needsCapture(): Boolean = filterChanged

  fun isBehind(other: BackdropHelper): Boolean = capturedAt > other.capturedAt && this in other.below

  fun hides(helper: BackdropHelper?): Boolean {
    if (reached) return true
    if (helper === this) {
      reached = true
      val canvas = captureCanvas
      if (canvas != null && !canvas.hasOpenLayer()) {
        readPixels()
        settled = true
      }
      return true
    }
    if (helper != null) below.add(helper)
    return false
  }

  fun misses(canvas: Canvas, child: View): Boolean = !readClip(canvas) || misses(child)

  fun readClip(canvas: Canvas): Boolean = !reached && canvas.getClipBounds(clip)

  fun misses(child: View): Boolean = MasonSpace.of(child) == null && BackdropBounds.isOutside(child, clip)

  private fun readPixels() {
    captureBitmap?.copyPixelsToBuffer(IntBuffer.wrap(pixels))
  }

  fun update(root: View): Boolean {
    val visible = target.width > 0 && target.height > 0 && root.width > 0 && root.height > 0 && target.isShown
    if (visible) {
      target.getLocationInWindow(targetLocation)
      root.getLocationInWindow(rootLocation)
    }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
      if (visible && drawsOnGpu && record(root)) return false
      recorder?.discard()
    }
    return visible && !drawsOnGpu && capture(root)
  }

  @RequiresApi(Build.VERSION_CODES.S)
  private fun record(root: View): Boolean {
    val recorder = recorder ?: BackdropRecorder(target).also {
      recorder = it
      filterChanged = true
    }
    val scale = downscaleFor(blurRadiusPx * 2f)
    if (filterChanged) recorder.setFilter(blurRadiusPx / scale, colorFilter)
    val hadContent = recorder.hasContent
    val recorded = try {
      recorder.record(
        root, targetLocation[0] - rootLocation[0], targetLocation[1] - rootLocation[1],
        max(1, target.width / scale), max(1, target.height / scale)
      )
    } catch (_: Throwable) {
      recorderFailed = true
      false
    }
    if (!recorded) return false
    if (!hadContent || filterChanged) target.invalidate()
    filterChanged = false
    releaseBitmaps()
    return true
  }

  private fun capture(root: View): Boolean {
    val w = target.width
    val h = target.height
    val left = targetLocation[0] - rootLocation[0]
    val top = targetLocation[1] - rootLocation[1]

    // A stack blur's radius spans about two deviations.
    val scale = downscaleFor(blurRadiusPx * 2f)
    val bw = max(1, w / scale)
    val bh = max(1, h / scale)
    val sameSize = captureBitmap?.let { it.width == bw && it.height == bh } == true

    val bmp = if (sameSize) captureBitmap!!.apply { eraseColor(0) } else {
      captureBitmap?.recycle()
      captureBitmap = null
      try {
        Bitmap.createBitmap(bw, bh, Bitmap.Config.ARGB_8888)
      } catch (_: Throwable) {
        return false
      }
    }
    captureBitmap = bmp
    if (pixels.size != bw * bh) pixels = IntArray(bw * bh)

    val canvas = CaptureCanvas(bmp)
    canvas.scale(1f / scale, 1f / scale)
    canvas.translate(-left.toFloat(), -top.toFloat())
    reached = false
    settled = false
    below.clear()
    captureCanvas = canvas
    val outer = active
    active = this
    val recorded = try {
      root.draw(canvas)
      true
    } catch (_: Throwable) {
      false
    } finally {
      active = outer
      captureCanvas = null
    }
    capturedAt = ++captures
    if (!recorded && !settled) return false
    if (!settled) readPixels()

    if (!filterChanged && sameSize && blurredBitmap != null && contentWidth == w && contentHeight == h &&
      pixels.contentEquals(previousPixels)
    ) return false

    val captured = pixels
    pixels = if (previousPixels.size == captured.size) previousPixels else IntArray(captured.size)
    previousPixels = captured

    // A new bitmap each time: the one on screen may still be referenced by a recorded frame.
    val out = try {
      Bitmap.createBitmap(bw, bh, Bitmap.Config.ARGB_8888)
    } catch (_: Throwable) {
      return false
    }
    captured.copyInto(pixels)
    if (blurRadiusPx > 0f) {
      stackBlur.blur(pixels, bw, bh, (blurRadiusPx * 2f / scale).roundToInt().coerceIn(1, 25))
    }
    out.copyPixelsFromBuffer(IntBuffer.wrap(pixels))

    val old = blurredBitmap
    blurredBitmap = out
    contentWidth = w
    contentHeight = h
    old?.recycle()

    if (!drawsOnGpu) {
      filterChanged = false
      target.invalidate()
    }
    return true
  }

  /**
   * Draw the filtered backdrop into [canvas], clipped to [clipPath] (the
   * element's rounded outer shape) when provided. Called from [ViewUtils]
   * before the element's own background/content.
   */
  fun draw(canvas: Canvas, clipPath: Path?) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && drawsOnGpu) {
      if (canvas.isHardwareAccelerated) {
        canvas.withSave {
          if (clipPath != null && !clipPath.isEmpty) clipPath(clipPath)
          recorder?.draw(this, target.width.toFloat(), target.height.toFloat())
        }
        return
      }
      captureForSoftwareDraw()
    }
    val bmp = blurredBitmap ?: return
    if (bmp.isRecycled) return

    drawPaint.colorFilter = colorFilter

    val save = canvas.save()
    if (clipPath != null && !clipPath.isEmpty) {
      canvas.clipPath(clipPath)
    }
    srcRect.set(0, 0, bmp.width, bmp.height)
    dstRect.set(0f, 0f, contentWidth.toFloat(), contentHeight.toFloat())
    canvas.drawBitmap(bmp, srcRect, dstRect, drawPaint)
    canvas.restoreToCount(save)
    if (drawsOnGpu) releaseBitmaps()
  }

  private fun captureForSoftwareDraw() {
    val root = group?.root ?: return
    if (target.width <= 0 || target.height <= 0 || !target.isShown || ordersByElevation(root)) return
    target.getLocationInWindow(targetLocation)
    root.getLocationInWindow(rootLocation)
    capture(root)
  }

  private fun ordersByElevation(root: View): Boolean {
    var view: View = target
    while (view !== root) {
      val parent = view.parent as? ViewGroup ?: return true
      for (i in 0 until parent.childCount) if (parent.getChildAt(i).z != 0f) return true
      view = parent
    }
    return false
  }

  companion object {
    var active: BackdropHelper? = null
      private set

    internal var gpuAllowed = true

    private var captures = 0L
    private val stackBlur = StackBlur()
  }
}

internal class BackdropGroup private constructor(val root: View) : ViewTreeObserver.OnPreDrawListener {
  private val helpers = ArrayList<BackdropHelper>()
  private var observer: ViewTreeObserver? = null
  private var drawnInSoftware = false

  fun add(helper: BackdropHelper) {
    helpers.add(helper)
    if (observer == null) observer = root.viewTreeObserver.also { it.addOnPreDrawListener(this) }
  }

  fun remove(helper: BackdropHelper) {
    helpers.remove(helper)
    if (helpers.isNotEmpty()) return
    (observer?.takeIf { it.isAlive } ?: root.viewTreeObserver).removeOnPreDrawListener(this)
    observer = null
    groups.remove(root)
    if (groups.isEmpty()) CaptureCanvas.releaseCopies()
  }

  override fun onPreDraw(): Boolean {
    val dirty = Build.VERSION.SDK_INT < Build.VERSION_CODES.O || root.isDirty || drawnInSoftware
    drawnInSoftware = false
    var pending = helpers.filter { dirty || it.needsCapture() }
    var passes = 0
    while (pending.isNotEmpty() && passes++ < MAX_PASSES) {
      val changed = pending.filter { it.update(root) }
      pending = helpers.filter { helper -> changed.any { it.isBehind(helper) } }
    }
    return true
  }

  companion object {
    private const val MAX_PASSES = 4
    private val groups = HashMap<View, BackdropGroup>()

    fun of(root: View): BackdropGroup = groups.getOrPut(root) { BackdropGroup(root) }

    fun softwareDraw() {
      if (groups.isEmpty()) return
      for (group in groups.values) group.drawnInSoftware = true
    }
  }
}

private class CaptureCanvas(bitmap: Bitmap) : Canvas(bitmap) {
  private val layers = ArrayList<Int>()
  private val rect = RectF()

  fun hasOpenLayer(): Boolean = layers.isNotEmpty()

  private fun opened(count: Int): Int {
    layers.add(count)
    return count
  }

  private fun closeLayers() {
    val count = saveCount
    while (layers.isNotEmpty() && layers.last() >= count) layers.removeAt(layers.size - 1)
  }

  override fun saveLayer(bounds: RectF?, paint: Paint?): Int = opened(super.saveLayer(bounds, paint))

  override fun saveLayer(left: Float, top: Float, right: Float, bottom: Float, paint: Paint?): Int =
    opened(super.saveLayer(left, top, right, bottom, paint))

  override fun saveLayerAlpha(bounds: RectF?, alpha: Int): Int = opened(super.saveLayerAlpha(bounds, alpha))

  override fun saveLayerAlpha(left: Float, top: Float, right: Float, bottom: Float, alpha: Int): Int =
    opened(super.saveLayerAlpha(left, top, right, bottom, alpha))

  override fun restore() {
    super.restore()
    closeLayers()
  }

  override fun restoreToCount(saveCount: Int) {
    super.restoreToCount(saveCount)
    closeLayers()
  }

  override fun drawBitmap(bitmap: Bitmap, left: Float, top: Float, paint: Paint?) {
    if (!isHardware(bitmap)) return super.drawBitmap(bitmap, left, top, paint)
    rect.set(left, top, left + bitmap.getScaledWidth(density), top + bitmap.getScaledHeight(density))
    super.drawBitmap(copyOf(bitmap) ?: return, null, rect, paint)
  }

  override fun drawBitmap(bitmap: Bitmap, src: Rect?, dst: RectF, paint: Paint?) {
    if (!isHardware(bitmap)) return super.drawBitmap(bitmap, src, dst, paint)
    val copy = copyOf(bitmap) ?: return
    super.drawBitmap(copy, src?.let { scaled(it, bitmap, copy) }, dst, paint)
  }

  override fun drawBitmap(bitmap: Bitmap, src: Rect?, dst: Rect, paint: Paint?) {
    if (!isHardware(bitmap)) return super.drawBitmap(bitmap, src, dst, paint)
    val copy = copyOf(bitmap) ?: return
    super.drawBitmap(copy, src?.let { scaled(it, bitmap, copy) }, dst, paint)
  }

  override fun drawBitmap(bitmap: Bitmap, matrix: Matrix, paint: Paint?) {
    if (!isHardware(bitmap)) return super.drawBitmap(bitmap, matrix, paint)
    val copy = copyOf(bitmap) ?: return
    val fit = Matrix(matrix).apply {
      preScale(bitmap.width / copy.width.toFloat(), bitmap.height / copy.height.toFloat())
    }
    super.drawBitmap(copy, fit, paint)
  }

  override fun drawRect(left: Float, top: Float, right: Float, bottom: Float, paint: Paint) {
    try {
      super.drawRect(left, top, right, bottom, paint)
    } catch (_: IllegalArgumentException) {
    }
  }

  private fun scaled(src: Rect, from: Bitmap, to: Bitmap): Rect {
    val kx = to.width / from.width.toFloat()
    val ky = to.height / from.height.toFloat()
    return Rect(
      (src.left * kx).toInt(), (src.top * ky).toInt(),
      max((src.left * kx).toInt() + 1, (src.right * kx).roundToInt()),
      max((src.top * ky).toInt() + 1, (src.bottom * ky).roundToInt())
    )
  }

  companion object {
    private const val MAX_COPY_EDGE = 256
    private val copies = WeakHashMap<Bitmap, Bitmap>()

    fun releaseCopies() = copies.clear()

    private fun isHardware(bitmap: Bitmap): Boolean =
      Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && bitmap.config == Bitmap.Config.HARDWARE

    private fun copyOf(bitmap: Bitmap): Bitmap? {
      copies[bitmap]?.let { return it }
      val full = bitmap.copy(Bitmap.Config.ARGB_8888, false) ?: return null
      val edge = max(full.width, full.height)
      val copy = if (edge <= MAX_COPY_EDGE) full else Bitmap.createScaledBitmap(
        full,
        max(1, full.width * MAX_COPY_EDGE / edge),
        max(1, full.height * MAX_COPY_EDGE / edge),
        true
      ).also { full.recycle() }
      copies[bitmap] = copy
      return copy
    }
  }
}

/**
 * In-place stack blur over an ARGB buffer. It stays cheap enough for
 * per-frame backdrop updates at the reduced capture sizes above.
 */
private class StackBlur {
  private var r = IntArray(0)
  private var g = IntArray(0)
  private var b = IntArray(0)
  private var a = IntArray(0)
  private var vmin = IntArray(0)
  private var dv = IntArray(0)
  private var stack = emptyArray<IntArray>()
  private var tableRadius = 0

  fun blur(pix: IntArray, w: Int, h: Int, radius: Int) {
    if (radius < 1 || w < 1 || h < 1) return

    val wm = w - 1
    val hm = h - 1
    val wh = w * h
    val div = radius + radius + 1

    if (a.size < wh) {
      r = IntArray(wh)
      g = IntArray(wh)
      b = IntArray(wh)
      a = IntArray(wh)
    }
    var rsum: Int
    var gsum: Int
    var bsum: Int
    var asum: Int
    var x: Int
    var y: Int
    var i: Int
    var p: Int
    var yp: Int
    var yi: Int
    var yw: Int
    if (vmin.size < max(w, h)) vmin = IntArray(max(w, h))

    if (tableRadius != radius) {
      var divsum = (div + 1) shr 1
      divsum *= divsum
      dv = IntArray(256 * divsum) { it / divsum }
      stack = Array(div) { IntArray(4) }
      tableRadius = radius
    }

    yw = 0
    yi = 0

    var stackpointer: Int
    var stackstart: Int
    var sir: IntArray
    var rbs: Int
    val r1 = radius + 1
    var routsum: Int
    var goutsum: Int
    var boutsum: Int
    var aoutsum: Int
    var rinsum: Int
    var ginsum: Int
    var binsum: Int
    var ainsum: Int

    y = 0
    while (y < h) {
      rinsum = 0; ginsum = 0; binsum = 0; ainsum = 0
      routsum = 0; goutsum = 0; boutsum = 0; aoutsum = 0
      rsum = 0; gsum = 0; bsum = 0; asum = 0

      i = -radius
      while (i <= radius) {
        p = pix[yi + min(wm, max(i, 0))]
        sir = stack[i + radius]
        sir[0] = (p and 0xff0000) shr 16
        sir[1] = (p and 0x00ff00) shr 8
        sir[2] = (p and 0x0000ff)
        sir[3] = (p ushr 24)
        rbs = r1 - kotlin.math.abs(i)
        rsum += sir[0] * rbs
        gsum += sir[1] * rbs
        bsum += sir[2] * rbs
        asum += sir[3] * rbs
        if (i > 0) {
          rinsum += sir[0]; ginsum += sir[1]; binsum += sir[2]; ainsum += sir[3]
        } else {
          routsum += sir[0]; goutsum += sir[1]; boutsum += sir[2]; aoutsum += sir[3]
        }
        i++
      }
      stackpointer = radius

      x = 0
      while (x < w) {
        a[yi] = dv[asum]
        r[yi] = dv[rsum]
        g[yi] = dv[gsum]
        b[yi] = dv[bsum]

        asum -= aoutsum; rsum -= routsum; gsum -= goutsum; bsum -= boutsum

        stackstart = stackpointer - radius + div
        sir = stack[stackstart % div]

        aoutsum -= sir[3]; routsum -= sir[0]; goutsum -= sir[1]; boutsum -= sir[2]

        if (y == 0) {
          vmin[x] = min(x + radius + 1, wm)
        }
        p = pix[yw + vmin[x]]

        sir[0] = (p and 0xff0000) shr 16
        sir[1] = (p and 0x00ff00) shr 8
        sir[2] = (p and 0x0000ff)
        sir[3] = (p ushr 24)

        rinsum += sir[0]; ginsum += sir[1]; binsum += sir[2]; ainsum += sir[3]
        rsum += rinsum; gsum += ginsum; bsum += binsum; asum += ainsum

        stackpointer = (stackpointer + 1) % div
        sir = stack[stackpointer % div]

        routsum += sir[0]; goutsum += sir[1]; boutsum += sir[2]; aoutsum += sir[3]
        rinsum -= sir[0]; ginsum -= sir[1]; binsum -= sir[2]; ainsum -= sir[3]

        yi++
        x++
      }
      yw += w
      y++
    }

    x = 0
    while (x < w) {
      rinsum = 0; ginsum = 0; binsum = 0; ainsum = 0
      routsum = 0; goutsum = 0; boutsum = 0; aoutsum = 0
      rsum = 0; gsum = 0; bsum = 0; asum = 0

      yp = -radius * w
      i = -radius
      while (i <= radius) {
        yi = max(0, yp) + x

        sir = stack[i + radius]
        sir[0] = r[yi]; sir[1] = g[yi]; sir[2] = b[yi]; sir[3] = a[yi]

        rbs = r1 - kotlin.math.abs(i)
        rsum += r[yi] * rbs; gsum += g[yi] * rbs; bsum += b[yi] * rbs; asum += a[yi] * rbs

        if (i > 0) {
          rinsum += sir[0]; ginsum += sir[1]; binsum += sir[2]; ainsum += sir[3]
        } else {
          routsum += sir[0]; goutsum += sir[1]; boutsum += sir[2]; aoutsum += sir[3]
        }

        if (i < hm) {
          yp += w
        }
        i++
      }

      yi = x
      stackpointer = radius
      y = 0
      while (y < h) {
        val outPix = (dv[asum] shl 24) or (dv[rsum] shl 16) or (dv[gsum] shl 8) or dv[bsum]
        pix[yi] = outPix

        asum -= aoutsum; rsum -= routsum; gsum -= goutsum; bsum -= boutsum

        stackstart = stackpointer - radius + div
        sir = stack[stackstart % div]

        aoutsum -= sir[3]; routsum -= sir[0]; goutsum -= sir[1]; boutsum -= sir[2]

        if (x == 0) {
          vmin[y] = min(y + r1, hm) * w
        }
        p = x + vmin[y]

        sir[0] = r[p]; sir[1] = g[p]; sir[2] = b[p]; sir[3] = a[p]

        rinsum += sir[0]; ginsum += sir[1]; binsum += sir[2]; ainsum += sir[3]
        rsum += rinsum; gsum += ginsum; bsum += binsum; asum += ainsum

        stackpointer = (stackpointer + 1) % div
        sir = stack[stackpointer]

        routsum += sir[0]; goutsum += sir[1]; boutsum += sir[2]; aoutsum += sir[3]
        rinsum -= sir[0]; ginsum -= sir[1]; binsum -= sir[2]; ainsum -= sir[3]

        yi += w
        y++
      }
      x++
    }
  }
}
