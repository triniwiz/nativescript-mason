package org.nativescript.mason.masonkit

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.view.View
import android.view.ViewGroup
import java.lang.Float.intBitsToFloat
import java.util.Collections
import java.util.WeakHashMap
import kotlin.math.roundToInt

import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.Overflow
import org.nativescript.mason.masonkit.enums.Position

internal object MasonPositioning {
  private val fixedNodes: MutableSet<Node> = Collections.newSetFromMap(WeakHashMap())

  // Never repositions children itself, unlike NativeScript's page GridLayout.
  private class FixedOverlay(context: Context) : ViewGroup(context) {
    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {}
    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
      setMeasuredDimension(MeasureSpec.getSize(widthMeasureSpec), MeasureSpec.getSize(heightMeasureSpec))
    }
  }

  private fun Context.findActivity(): Activity? {
    var ctx = this
    while (ctx is ContextWrapper) {
      if (ctx is Activity) return ctx
      ctx = ctx.baseContext
    }
    return null
  }

  private fun rootOf(node: Node): Node {
    var current = node
    while (current.parent != null) {
      current = current.parent!!
    }
    return current
  }

  // `view is Scroll` is true for plain divs too (Scroll doubles as a generic container); check overflow instead.
  private fun isScrollContainer(view: View): Boolean {
    val element = view as? Element ?: return false
    val overflow = element.style.overflow
    return overflow.x == Overflow.Scroll || overflow.x == Overflow.Auto || overflow.y == Overflow.Scroll || overflow.y == Overflow.Auto
  }

  private fun hidesOverflow(view: View): Boolean {
    val overflow = (view as? Element)?.style?.overflow ?: return false
    return overflow.x == Overflow.Hidden || overflow.y == Overflow.Hidden
  }

  // fixed's containing block: a full-screen overlay at the Activity's content root.
  private fun fixedHost(node: Node): ViewGroup? {
    val rootView = rootOf(node).view as? View ?: return null
    val activity = rootView.context.findActivity() ?: return null
    val decorContent = activity.findViewById<ViewGroup>(android.R.id.content) ?: return null
    (decorContent.getTag() as? FixedOverlay)?.let { return it }
    val overlay = FixedOverlay(decorContent.context)
    decorContent.addView(overlay, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
    decorContent.tag = overlay
    return overlay
  }

  // Sum of left/top offsets from `view` up to `host`; scrollX/Y doesn't affect left/top, so this ignores scrolling.
  private fun accumulateOrigin(baseX: Int, baseY: Int, view: View, host: View): Pair<Int, Int> {
    var x = baseX
    var y = baseY
    var current = view.parent as? View
    while (current != null && current !== host) {
      x += current.left
      y += current.top
      current = current.parent as? View
    }
    return x to y
  }

  // Reparents to the fixed host once, then rewrites (x,y) from root-relative to the host's space.
  fun applyFixed(node: Node, view: View, x: Int, y: Int): Pair<Int, Int> {
    val host = fixedHost(node) ?: return x to y
    val rootView = rootOf(node).view as? View ?: return x to y
    if (view.parent !== host) {
      if (node.fixedOriginalParent == null) {
        val original = view.parent as? ViewGroup
        node.fixedOriginalParent = original
        if (original != null) followParent(node, view, original, host)
      }
      take(view)
      host.addView(view)
      node.isLifted = false
      lifted(node, view)
    } else {
      host.bringChildToFront(view)
    }
    syncShown(node, view)
    val (originX, originY) = accumulateOrigin(rootView.left, rootView.top, rootView, host)
    return (originX + x) to (originY + y)
  }

  /** [view] now lives outside its tree parent. */
  fun lifted(node: Node, view: View) {
    fixedNodes.add(node)
    if (generateSequence(node.parent) { it.parent }.any { it.hasNativeClickDispatch }) (view as? Element)?.ensureNativeClickDispatch()
  }

  /** Where a fixed box drawn in the overlay sits in the root element, or null for any other box. */
  fun placeInRoot(node: Node, view: View): Pair<Int, Int>? {
    if (node.fixedOriginalParent == null) return null
    val host = view.parent as? FixedOverlay ?: return null
    val rootView = rootOf(node).view as? View ?: return null
    val (x, y) = accumulateOrigin(rootView.left, rootView.top, rootView, host)
    return (view.left - x) to (view.top - y)
  }

  // Takes the view alone: its node stays where it is in the layout tree.
  fun take(view: View) {
    val parent = (view.parent as? Element)?.node
    if (parent == null) NodeUtils.detachNow(view) else parent.suppressChildOperations { NodeUtils.detachNow(view) }
  }

  // Where the node's view goes among the views its siblings have in `parent`.
  private fun indexIn(parent: ViewGroup, node: Node): Int {
    val siblings = node.layoutParent?.children ?: return -1
    return siblings.takeWhile { it !== node }.count { (it.view as? View)?.parent === parent }
  }

  /** Hides the fixed boxes in a `display: none` subtree, which are drawn outside it, or shows them. */
  fun displayChanged(changed: Node) {
    if (fixedNodes.isEmpty()) return
    for (node in fixedNodes.toList()) {
      val view = node.view as? View ?: continue
      if (generateSequence(node.parent) { it.parent }.any { it === changed }) syncShown(node, view)
    }
  }

  /** A tap on a fixed box doesn't reach the views around its place in the tree, so the box sends the click. */
  fun clickListenerAdded(added: Node) {
    if (fixedNodes.isEmpty()) return
    for (node in fixedNodes.toList()) {
      if (generateSequence(node.parent) { it.parent }.any { it === added }) (node.view as? Element)?.ensureNativeClickDispatch()
    }
  }

  private fun syncShown(node: Node, view: View) {
    if (view.visibility == View.GONE) return
    val hidden = node.style.hidesView ||
      generateSequence(node) { it.parent }.any { it.detailsHidden || it.style.isValueInitialized && it.style.display == Display.None }
    val visibility = if (hidden) View.INVISIBLE else View.VISIBLE
    if (view.visibility != visibility) view.visibility = visibility
  }

  private fun followParent(node: Node, view: View, original: ViewGroup, host: ViewGroup) {
    val listener = object : View.OnAttachStateChangeListener {
      override fun onViewDetachedFromWindow(v: View) {
        if (view.parent === host) host.removeView(view)
      }

      override fun onViewAttachedToWindow(v: View) {
        if (view.parent == null) host.addView(view)
      }
    }
    original.addOnAttachStateChangeListener(listener)
    node.fixedFollowsParent = listener
  }

  // Puts a box that is no longer fixed or lifted back in its parent.
  fun clearPositioning(node: Node, view: View) {
    node.stickyScrollHost = null
    node.isLifted = false
    val original = node.fixedOriginalParent
    if (original != null) {
      fixedNodes.remove(node)
      node.fixedFollowsParent?.let { original.removeOnAttachStateChangeListener(it) }
      node.fixedFollowsParent = null
      node.fixedOriginalParent = null
      if (view.parent !== original) {
        take(view)
        val index = indexIn(original, node)
        val parent = (original as? Element)?.node
        if (parent == null) original.addView(view, index) else parent.suppressChildOperations { original.addView(view, index) }
      }
    }
  }

  // Walks the native parent chain, not Mason's node-parent chain, which other mounted screens can corrupt.
  private fun nearestScrollAncestor(view: View): Scroll? {
    var current = view.parent as? View
    while (current != null) {
      if (current is Scroll && isScrollContainer(current)) return current
      if (hidesOverflow(current)) return current as? Scroll
      current = current.parent as? View
    }
    return null
  }

  // Captures a sticky node's natural position, registers it, and returns its current offset.
  fun captureSticky(node: Node, view: View, x: Int, y: Int): Pair<Int, Int> {
    val host = nearestScrollAncestor(view)
    val parentView = view.parent as? View
    if (host == null || parentView == null) {
      node.stickyScrollHost = null
      node.isStickyEngaged = false
      return x to y
    }

    node.stickyLocalX = x
    node.stickyLocalY = y
    val (naturalX, naturalY) = accumulateOrigin(x, y, view, host)
    node.stickyNaturalX = naturalX
    node.stickyNaturalY = naturalY
    node.stickyScrollHost = host

    host.registerSticky(view)

    val (dx, dy) = stickyDelta(node, host)
    node.isStickyEngaged = dx != 0 || dy != 0
    return (x + dx) to (y + dy)
  }

  // Called on scroll: recomputes every registered sticky descendant's offset.
  fun recomputeSticky(scrollHost: Scroll, descendants: Collection<View>) {
    for (view in descendants.toList()) {
      val element = view as? Element ?: continue
      val node = element.node
      if (node.style.position != Position.Sticky || node.stickyScrollHost !== scrollHost) continue
      val (dx, dy) = stickyDelta(node, scrollHost)
      val newX = node.stickyLocalX + dx
      val newY = node.stickyLocalY + dy
      if (view.left != newX || view.top != newY) {
        view.layout(newX, newY, newX + view.width, newY + view.height)
      }
      node.isStickyEngaged = dx != 0 || dy != 0
    }
  }

  // Shift off its natural position that holds the box in the host's sight and in its own parent.
  private fun stickyDelta(node: Node, host: Scroll): Pair<Int, Int> {
    val bits = NativeHelpers.nativeNodeStickyShift(
      node.mason.nativePtr, node.nativePtr, host.node.nativePtr,
      node.stickyNaturalX.toFloat(), node.stickyNaturalY.toFloat(), host.scrollX.toFloat(), host.scrollY.toFloat()
    )
    return intBitsToFloat((bits ushr 32).toInt()).roundToInt() to intBitsToFloat(bits.toInt()).roundToInt()
  }
}
