package org.nativescript.mason.masonkit

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.view.View
import android.view.ViewGroup
import java.util.Collections
import java.util.WeakHashMap

/**
 * CSS `opacity` fades an element with its shadow and all that sticks out of it. The platform clips
 * a translucent view to its bounds, so such an element is opaque to it and its parent fades it.
 */
internal object Opacity {
  private val translucent: MutableSet<Node> = Collections.newSetFromMap(WeakHashMap())
  private val paint = Paint()
  private val bounds = RectF()
  private var reach = RectF()

  /** Gives [view] the opacity [value]; [platform] sets the alpha of the view itself. */
  inline fun set(node: Node, view: View, value: Float, platform: (Float) -> Unit) {
    val crossed = begin(node, view, value)
    platform(if (node.fade == null) value else 1f)
    if (crossed) MasonStacking.syncOrder(node, view)
    if (node.fade != null) (view.parent as? View)?.invalidate()
  }

  fun begin(node: Node, view: View, value: Float): Boolean {
    val was = node.opacity
    node.opacity = value
    if ((value < 1f) == (was < 1f)) return false
    if (value < 1f) {
      translucent.add(node)
      node.fadeBounds = boundsOf(node, view)
    } else {
      translucent.remove(node)
      node.fadeBounds = null
    }
    return true
  }

  /** Looks again at what sticks out of the translucent elements, after a layout. */
  fun settle() {
    if (translucent.isEmpty()) return
    for (node in held(translucent)) {
      val view = node.view as? View ?: continue
      val value = view.alpha
      node.fadeBounds = boundsOf(node, view)
      view.alpha = value
    }
  }

  val used get() = translucent.isNotEmpty()

  /** The layer [child] fades in, or -1 when the platform does it. */
  fun beginGroup(canvas: Canvas, node: Node, child: View): Int {
    val fade = node.fade ?: return -1
    bounds.set(node.fadeBounds!!)
    child.matrix.mapRect(bounds)
    bounds.offset(child.left.toFloat(), child.top.toFloat())
    paint.alpha = Math.round(fade * 255)
    // Software drawing asks the view for its alpha, and would fade it again.
    node.isFading = true
    return canvas.saveLayer(bounds, paint)
  }

  // Null when nothing sticks out, or another view than ours draws it.
  private fun boundsOf(node: Node, view: View): RectF? {
    if (view.parent !is Element) return null
    val own = RectF(0f, 0f, view.width.toFloat(), view.height.toFloat())
    reach = RectF(own)
    addShadows(node, 0f, 0f, view)
    if (view is ViewGroup) addChildren(view, 0f, 0f)
    return reach.takeIf { it != own }
  }

  private fun addChildren(parent: ViewGroup, x: Float, y: Float) {
    (parent as? Element)?.let { if (MasonStacking.confines(parent, it.style)) return }
    for (i in 0 until parent.childCount) {
      val child = parent.getChildAt(i)
      if (child.visibility != View.VISIBLE) continue
      val left = x + child.left
      val top = y + child.top
      if (child.drawnMatrix.isIdentity) {
        reach.union(left, top, left + child.width, top + child.height)
      } else {
        bounds.set(0f, 0f, child.width.toFloat(), child.height.toFloat())
        child.drawnMatrix.mapRect(bounds)
        bounds.offset(left, top)
        reach.union(bounds)
      }
      (child as? Element)?.let { addShadows(it.node, left, top, child) }
      if (child is ViewGroup) addChildren(child, left + child.translationX, top + child.translationY)
    }
  }

  private fun addShadows(node: Node, x: Float, y: Float, view: View) {
    if (!node.style.hasOutsetBoxShadow()) return
    for (shadow in node.style.boxShadows) {
      if (shadow.inset) continue
      val spread = shadow.blurRadius * 1.5f + shadow.spreadRadius
      val left = x + shadow.offsetX - spread
      val top = y + shadow.offsetY - spread
      reach.union(left, top, left + view.width + 2 * spread, top + view.height + 2 * spread)
    }
  }
}
