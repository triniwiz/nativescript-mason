package org.nativescript.mason.masonkit

import android.graphics.Matrix
import android.graphics.RectF
import android.view.ViewGroup
import android.view.View as AndroidView

/** Element geometry for `getBoundingClientRect` and `offset*`, as space separated CSS px. */
object Geometry {
  /** x, y, width and height in the window with transforms applied: one box, or one for each line of an inline element. */
  @JvmStatic
  fun clientRects(view: AndroidView): String {
    WebScroll.flushPendingLayout(view)
    val host = hostOf(view)
    if (!host.isShown || (view as? Element)?.node?.style?.isContents == true) return ""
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
  internal fun toRoot(view: AndroidView): Matrix {
    val matrix = Matrix()
    var at = view
    while (true) {
      matrix.postConcat(at.drawnMatrix)
      matrix.postTranslate(at.left.toFloat(), at.top.toFloat())
      val parent = at.parent as? AndroidView ?: break
      matrix.postTranslate(-parent.scrollX.toFloat(), -parent.scrollY.toFloat())
      at = parent
    }
    return matrix
  }

  /**
   * left and top from the padding edge of [ancestor] (or the outermost Mason element), width and
   * height, then the borders and the paddings (top, right, bottom, left), before transforms and scrolling.
   */
  @JvmStatic
  fun offsetBox(view: AndroidView, ancestor: AndroidView?): String {
    WebScroll.flushPendingLayout(view)
    val host = hostOf(view)
    val box = if (host === view) RectF(0f, 0f, view.width.toFloat(), view.height.toFloat()) else RectF().apply {
      localRects(view, host).forEach { if (isEmpty) set(it) else union(it) }
    }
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
    val node = (view as? Element)?.node
    return join(scale, box.left, box.top, box.width(), box.height()) + " " + if (node == null) {
      join(scale, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f)
    } else {
      join(
        scale,
        node.computedBorderTop, node.computedBorderRight, node.computedBorderBottom, node.computedBorderLeft,
        node.computedPaddingTop, node.computedPaddingRight, node.computedPaddingBottom, node.computedPaddingLeft
      )
    }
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
