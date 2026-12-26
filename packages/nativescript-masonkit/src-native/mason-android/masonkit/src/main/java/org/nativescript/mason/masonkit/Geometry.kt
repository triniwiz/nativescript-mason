package org.nativescript.mason.masonkit

import android.graphics.Matrix
import android.graphics.RectF
import android.view.ViewGroup
import java.nio.ByteBuffer
import java.nio.ByteOrder
import android.view.View as AndroidView

/** Element geometry for `getBoundingClientRect` and `offset*`, as space separated CSS px. */
object Geometry {
  private const val MAX_RECTS = 64

  private val shared = ByteBuffer.allocateDirect(MAX_RECTS * 4 * 8).order(ByteOrder.nativeOrder())
  private val values = shared.asDoubleBuffer()
  private val matrix = Matrix()
  private val box = RectF()

  /** Where the `read` functions leave their results, as doubles. */
  @JvmStatic
  fun sharedBuffer(): ByteBuffer = shared

  /** [clientRects] into [sharedBuffer]: how many boxes there are, or -1 when they don't fit. */
  @JvmStatic
  fun readClientRects(view: AndroidView): Int {
    val host = shownHostOf(view) ?: return 0
    values.clear()
    if (host === view) {
      box.set(0f, 0f, view.width.toFloat(), view.height.toFloat())
      toRoot(host, matrix).mapRect(box)
      put(host.resources.displayMetrics.density, box)
      return 1
    }
    val rects = localRects(view, host)
    if (rects.size > MAX_RECTS) return -1
    if (rects.isEmpty()) return 0
    toRoot(host, matrix)
    for (rect in rects) {
      matrix.mapRect(rect)
      put(host.resources.displayMetrics.density, rect)
    }
    return rects.size
  }

  private fun put(scale: Float, rect: RectF) {
    val to = scale.toDouble()
    values.put(rect.left / to).put(rect.top / to).put(rect.width() / to).put(rect.height() / to)
  }

  private fun shownHostOf(view: AndroidView): AndroidView? {
    WebScroll.flushPendingLayout(view)
    val host = hostOf(view)
    return if (!host.isShown || (view as? Element)?.node?.style?.isContents == true) null else host
  }

  /** x, y, width and height in the window with transforms applied: one box, or one for each line of an inline element. */
  @JvmStatic
  fun clientRects(view: AndroidView): String {
    val host = shownHostOf(view) ?: return ""
    val rects = localRects(view, host)
    if (rects.isEmpty()) return ""
    return inWindow(host, rects)
  }

  /** Rectangles of [host] in the window, as space separated CSS px. */
  internal fun inWindow(host: AndroidView, rects: List<RectF>): String {
    val toRoot = toRoot(host)
    val scale = host.resources.displayMetrics.density
    return rects.joinToString(" ") { rect ->
      toRoot.mapRect(rect)
      join(scale, rect.left, rect.top, rect.width(), rect.height())
    }
  }

  /** From a view's own coordinates to its root view's. */
  internal fun toRoot(view: AndroidView, matrix: Matrix = Matrix()): Matrix {
    matrix.reset()
    var x = 0f
    var y = 0f
    var at = view
    while (true) {
      if (!at.isDrawnInPlace) {
        matrix.postTranslate(x, y)
        x = 0f
        y = 0f
        at.postDrawnMatrix(matrix)
      }
      x += at.left
      y += at.top
      val parent = at.parent as? AndroidView ?: break
      x -= parent.scrollX
      y -= parent.scrollY
      at = parent
    }
    matrix.postTranslate(x, y)
    return matrix
  }

  /**
   * left and top from the padding edge of [ancestor] (or the outermost Mason element), width and
   * height, then the borders and the paddings (top, right, bottom, left), before transforms and scrolling.
   */
  @JvmStatic
  fun offsetBox(view: AndroidView, ancestor: AndroidView?): String {
    readOffsetBox(view, ancestor)
    return (0 until 12).joinToString(" ") { values.get(it).toString() }
  }

  /** [offsetBox] into [sharedBuffer]. */
  @JvmStatic
  fun readOffsetBox(view: AndroidView, ancestor: AndroidView?) {
    WebScroll.flushPendingLayout(view)
    val host = hostOf(view)
    box.set(0f, 0f, 0f, 0f)
    if (host === view) box.set(0f, 0f, view.width.toFloat(), view.height.toFloat())
    else localRects(view, host).forEach { if (box.isEmpty) box.set(it) else box.union(it) }
    var at = host
    while (at !== ancestor) {
      val parent = at.parent as? ViewGroup ?: break
      val lifted = (at as? Element)?.node?.let { MasonPositioning.placeInRoot(it, at) }
      if (lifted != null) {
        box.offset(lifted.first.toFloat(), lifted.second.toFloat())
        break
      }
      val node = (at as? Element)?.node?.takeIf { it.isLifted }
      if (node != null) {
        box.offset(node.liftedX.toFloat(), node.liftedY.toFloat())
        at = node.fixedOriginalParent ?: break
        continue
      }
      if (ancestor == null && parent !is Element) break
      box.offset(at.left.toFloat(), at.top.toFloat())
      at = parent
    }
    if (at !== host) (at as? Element)?.node?.let { box.offset(-it.computedBorderLeft.known(), -it.computedBorderTop.known()) }
    val scale = view.resources.displayMetrics.density
    values.clear()
    put(scale, box)
    val node = (view as? Element)?.node
    fun side(value: Float?) = values.put((value?.known() ?: 0f) / scale.toDouble())
    side(node?.computedBorderTop)
    side(node?.computedBorderRight)
    side(node?.computedBorderBottom)
    side(node?.computedBorderLeft)
    side(node?.computedPaddingTop)
    side(node?.computedPaddingRight)
    side(node?.computedPaddingBottom)
    side(node?.computedPaddingLeft)
  }

  private fun Float.known(): Float = if (isNaN()) 0f else this

  private fun join(scale: Float, vararg values: Float): String = values.joinToString(" ") { (it.known() / scale).toString() }

  /** The view that draws [view]: itself, or the text it is a part of. */
  internal fun hostOf(view: AndroidView): AndroidView {
    if (view.parent != null) return view
    var node = (view as? Element)?.node?.layoutParent
    while (node != null) {
      (node.view as? TextView)?.let { if (it.parent != null) return it }
      node = node.layoutParent
    }
    return view
  }

  private fun localRects(view: AndroidView, host: AndroidView): List<RectF> {
    if (host === view) return listOf(RectF(0f, 0f, view.width.toFloat(), view.height.toFloat()))
    val node = (view as? Element)?.node ?: return emptyList()
    return (host as? TextView)?.inlineRects(node) ?: emptyList()
  }
}
