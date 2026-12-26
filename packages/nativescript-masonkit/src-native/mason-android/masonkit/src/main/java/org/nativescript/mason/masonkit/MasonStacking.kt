package org.nativescript.mason.masonkit

import android.view.View
import android.view.ViewGroup
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.Overflow
import org.nativescript.mason.masonkit.enums.Position
import java.util.Collections
import java.util.WeakHashMap

// Positioned boxes without a z-index: over plain ones, under any z-index above 0.
private const val POSITIONED = 1L

/** The order a parent draws its children in, when it isn't the one it holds them in. */
internal class PaintOrder(private val host: ViewGroup) {
  private var order: IntArray? = null

  /** Works the order out again; whether it differs from the children's own. */
  fun update(): Boolean {
    val count = host.childCount
    var last = Long.MIN_VALUE
    var reordered = false
    for (i in 0 until count) {
      val at = MasonStacking.orderOf(host.getChildAt(i))
      if (at < last) reordered = true
      last = at
    }
    order = if (reordered) (0 until count).sortedBy { MasonStacking.orderOf(host.getChildAt(it)) }.toIntArray() else null
    return reordered
  }

  val isActive get() = order != null

  fun childAt(position: Int): Int = order?.getOrNull(position) ?: position

  /** Whether adding or removing [child] can change the order. */
  fun affectedBy(child: View): Boolean = isActive || MasonStacking.orderOf(child) != 0L
}

internal interface OrdersChildren {
  fun childOrderChanged()
}

/** Paint order of siblings, and boxes whose z-index reaches past their parent. */
internal object MasonStacking {
  private val candidates: MutableSet<Node> = Collections.newSetFromMap(WeakHashMap())

  fun orderOf(view: View): Long = (view as? Element)?.node?.paintOrder ?: 0L

  private fun bits(style: Style): Int =
    if (style.isValueInitialized) style.values.get(StyleKeys.STACKING).toInt() else 0

  private fun hasZIndex(style: Style) = bits(style) and StyleKeys.STACKING_Z_INDEX.toInt() != 0

  private fun isNumbered(node: Node): Boolean {
    if (!hasZIndex(node.style)) return false
    if (node.style.position != Position.Static) return true
    var parent = node.layoutParent
    while (parent != null && parent.style.isContents) parent = parent.layoutParent
    return when (parent?.style?.display) {
      Display.Flex, Display.Grid, Display.GridLanes, Display.InlineFlex, Display.InlineGrid, Display.InlineGridLanes -> true
      else -> false
    }
  }

  private fun isTransformed(style: Style, view: View): Boolean =
    style.mTransformFns.isNotEmpty() || !view.matrix.isIdentity

  fun syncOrder(node: Node, view: View) {
    val style = node.style
    if (!style.isValueInitialized) return
    val z = if (isNumbered(node)) style.zIndex else 0
    val order = when {
      z != 0 -> z * 2L
      style.position != Position.Static || view.alpha < 1f || isTransformed(style, view) -> POSITIONED
      else -> 0L
    }
    if (order == node.paintOrder) return
    node.paintOrder = order
    (view.parent as? OrdersChildren)?.childOrderChanged()
  }

  fun zIndexChanged(node: Node) {
    if (hasZIndex(node.style)) candidates.add(node)
    (node.view as? View)?.let { syncOrder(node, it) }
    if (candidates.isNotEmpty()) settle(rootOf(node))
  }

  private fun rootOf(node: Node): Node = generateSequence(node) { it.parent }.last()

  private fun isContext(view: View, node: Node): Boolean {
    val style = node.style
    if (bits(style) and StyleKeys.STACKING_ISOLATE.toInt() != 0 || isNumbered(node)) return true
    val position = style.position
    return position == Position.Fixed || position == Position.Sticky || view.alpha < 1f || isTransformed(style, view) ||
      style.resolvedFilterString.isNotEmpty() || style.mBackdropHelper != null ||
      style.mMask?.isActive() == true || style.mClipPath?.isActive() == true
  }

  // A box can't leave what clips or scrolls it.
  private fun confines(view: View, style: Style): Boolean {
    val overflow = style.overflow
    return overflow.x != Overflow.Visible || overflow.y != Overflow.Visible || (view as? Scroll)?.visibleOverflowScrolls == true
  }

  /** Puts boxes with a z-index that reach outside their parent in the element they stack in. */
  fun settle(root: Node) {
    if (candidates.isEmpty()) return
    for (node in candidates.toList()) {
      val view = node.view as? View ?: continue
      if (node.nativePtr == 0L) continue
      if (rootOf(node) !== root) {
        // Its parent left the tree.
        if (node.isLifted && ((view.parent as? Element)?.node?.let(::rootOf) === root)) lower(node, view)
        continue
      }
      // Its parent may have become a flex or grid container.
      syncOrder(node, view)
      if (node.style.position == Position.Fixed || node.paintOrder.let { it == 0L || it == POSITIONED }) {
        if (node.isLifted) lower(node, view)
        continue
      }
      if (node.style.position == Position.Sticky || view.visibility == View.GONE || node.parent == null) continue
      place(node, view)
    }
  }

  private fun place(node: Node, view: View) {
    val home = (if (node.isLifted) node.fixedOriginalParent else view.parent) as? ViewGroup ?: return
    if (home is TextView && !node.isOutOfFlowBox) return
    val naturalX = if (node.isLifted) node.liftedX else view.left
    val naturalY = if (node.isLifted) node.liftedY else view.top
    var x = naturalX
    var y = naturalY
    // Behind its parent's background, or somewhere its parent isn't.
    var leaves = node.paintOrder < 0
    var at: ViewGroup = home
    while (at is Element) {
      val element = at as Element
      if (element.node.parent == null || isContext(at, element.node) || confines(at, element.style)) break
      val parent = at.parent as? ViewGroup ?: break
      if (parent !is Element) break
      leaves = leaves || x < 0 || y < 0 || x + view.width > at.width || y + view.height > at.height
      x += at.left
      y += at.top
      at = parent
    }
    if (!leaves || at === home || at !is Element || at is TextView) {
      if (node.isLifted) lower(node, view)
      return
    }
    if (view.parent !== at) {
      node.fixedOriginalParent = home
      node.liftedX = naturalX
      node.liftedY = naturalY
      node.isLifted = true
      MasonPositioning.take(view)
      (at as Element).node.suppressChildOperations { at.addView(view) }
      MasonPositioning.lifted(node, view)
    }
    move(view, x, y)
  }

  private fun lower(node: Node, view: View) {
    MasonPositioning.clearPositioning(node, view)
    move(view, node.liftedX, node.liftedY)
  }

  private fun move(view: View, x: Int, y: Int) {
    if (view.left != x || view.top != y) view.layout(x, y, x + view.width, y + view.height)
  }
}
