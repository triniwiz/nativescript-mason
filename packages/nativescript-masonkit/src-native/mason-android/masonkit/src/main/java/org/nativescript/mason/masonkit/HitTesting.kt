package org.nativescript.mason.masonkit

import android.view.View
import android.view.ViewGroup
import org.nativescript.mason.masonkit.enums.Overflow

internal object HitTesting {
  private val childPoint = FloatArray(2)

  private fun contains(view: View, x: Float, y: Float): Boolean {
    return x >= 0f && x < view.width && y >= 0f && y < view.height
  }

  private fun clipsAxis(value: Overflow, contentExtent: Float, viewExtent: Int): Boolean {
    return when (value) {
      Overflow.Hidden, Overflow.Scroll, Overflow.Clip -> true
      Overflow.Auto -> contentExtent > viewExtent
      else -> false
    }
  }

  // For a point outside the box.
  private fun clipsOverflow(view: View, x: Float, y: Float): Boolean {
    val element = view as? Element ?: return true
    val style = element.style
    if (!style.isValueInitialized) return false
    return (x < 0f || x >= view.width) && clipsAxis(style.overflowX, element.node.overflowWidth.toFloat(), view.width) ||
      (y < 0f || y >= view.height) && clipsAxis(style.overflowY, element.node.overflowHeight.toFloat(), view.height)
  }

  /** Whether (x, y) is outside the box of [view] and a child may be there. */
  fun overflowMayHit(view: View, x: Float, y: Float): Boolean {
    if (view !is ViewGroup || view !is Element || view.childCount == 0 || contains(view, x, y)) return false
    val node = view.node
    // A row's own content doesn't count the cells that span the rows after it.
    if (node.overflowWidth <= view.width && node.overflowHeight <= view.height && !node.style.isTableTrack) return false
    return !clipsOverflow(view, x, y)
  }

  /** The child of [parent] painted at [position]. */
  fun painted(parent: ViewGroup, position: Int): View? =
    parent.getChildAt((parent as? OrdersChildren)?.paintedAt(position) ?: position)

  fun hits(view: View, x: Float, y: Float): Boolean = hitTest(view, x, y, null) != null

  fun elementFromPoint(root: View, x: Float, y: Float): View? {
    var hit = hitTest(root, x, y, null)
    // The box around loose text is no element.
    while (hit !== root && (hit as? Element)?.node?.isAnonymous == true) hit = hit.parent as? View
    return hit
  }

  /** Whether a descendant of [view] takes a touch at (x, y): a pointer-events: none element passes the rest through. */
  fun childTakesPoint(view: View, x: Float, y: Float): Boolean {
    if (view !is ViewGroup) return false
    for (i in view.childCount - 1 downTo 0) {
      val child = painted(view, i) ?: continue
      val point = MasonSpace.toChild(view, child, x, y)
      if (hitTest(child, point[0], point[1], null) != null) return true
    }
    return false
  }

  /**
   * The node a pointer at (x, y) in [root] targets: the element under it, or the inline element a text
   * view draws there. The boxes made for loose text count as their parent unless [anonymous] is set.
   */
  fun pointerTarget(root: View, x: Float, y: Float, anonymous: Boolean = false): Node? {
    val point = FloatArray(2)
    val hit = hitTest(root, x, y, point) ?: return null
    var view: View? = hit
    while (view != null && view !is Element) {
      if (view === root) return null
      view = view.parent as? View
    }
    val element = view as? Element ?: return null
    var node: Node? = (if (view === hit && view is TextView) view.inlineNodeAt(point[0], point[1]) else null) ?: element.node
    while (node != null && (!node.takesPointer || node.isAnonymous && !anonymous)) node = node.parent
    return node
  }

  /** The element a click on [element] starts at: the innermost one under the finger, or itself without a touch. */
  fun clickTarget(element: Element): EventTarget {
    val node = element.node
    if (node.tapX.isNaN()) return element
    val target = pointerTarget(element.view, node.tapX, node.tapY)
    return if (generateSequence(target) { it.parent }.any { it === node }) target?.view as? EventTarget ?: element else element
  }

  private fun takesPointer(view: View): Boolean =
    (view as? Element)?.node?.takesPointer != false

  private fun hitTest(view: View, x: Float, y: Float, point: FloatArray?): View? {
    if (view.visibility != View.VISIBLE) return null
    val isInside = contains(view, x, y)
    val children = (view as? ViewGroup)?.childCount ?: 0
    if (!isInside && (children == 0 || clipsOverflow(view, x, y))) return null
    if (MasonSpace.of(view)?.hidden == true) return null
    // clip-path clips the element and its subtree, hit testing included.
    if ((view as? Element)?.style?.mClipPath?.contains(view, x, y) == false) return null

    for (i in children - 1 downTo 0) {
      val child = painted(view as ViewGroup, i) ?: continue
      MasonSpace.toChild(view, child, x, y, childPoint)
      val hit = hitTest(child, childPoint[0], childPoint[1], point)
      if (hit != null) return hit
    }

    if (!isInside || !takesPointer(view)) return null
    point?.let {
      it[0] = x
      it[1] = y
    }
    return view
  }
}
