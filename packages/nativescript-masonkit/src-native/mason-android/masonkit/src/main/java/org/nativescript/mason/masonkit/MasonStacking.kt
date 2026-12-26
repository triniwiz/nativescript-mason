package org.nativescript.mason.masonkit

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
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
  // Whether a plain child added later belongs under another.
  private var hasOrdered = false
  private var isStale = false

  /** The order is worked out again when it is next asked for. */
  fun invalidate() {
    isStale = true
  }

  private fun update() {
    isStale = false
    val count = host.childCount
    var last = Long.MIN_VALUE
    var lastDepth = Int.MIN_VALUE
    var reordered = false
    hasOrdered = false
    for (i in 0 until count) {
      val child = host.getChildAt(i)
      val at = MasonStacking.orderOf(child)
      val depth = MasonSpace.of(child)?.depth ?: 0
      if (at > 0 || depth > 0) hasOrdered = true
      if (depth < lastDepth) reordered = true
      lastDepth = depth
      if (at < last || (child as? Element)?.node?.isLifted == true) reordered = true
      last = at
    }
    order = if (reordered) MasonStacking.sorted(host).toIntArray() else null
  }

  val isActive get() = isStale || order != null

  fun childAt(position: Int): Int {
    if (isStale) update()
    return order?.getOrNull(position) ?: position
  }

  /** Whether adding or removing [child] can change the order. */
  fun affectedBy(child: View): Boolean = isActive || hasOrdered || MasonSpace.of(child) != null || MasonStacking.orderOf(child) != 0L
}

internal interface OrdersChildren {
  fun childOrderChanged()

  /** The index of the child painted at [position]. */
  fun paintedAt(position: Int): Int
}

/** What a weak collection holds now. `toList()` throws when its only item is collected meanwhile. */
internal fun <T> held(weak: Collection<T>): List<T> = ArrayList(weak)

/** Paint order of siblings, and boxes whose z-index reaches past their parent. */
internal object MasonStacking {
  private val candidates: MutableSet<Node> = Collections.newSetFromMap(WeakHashMap())
  // Everything that paints over plain boxes, looked at when one of the candidates is lifted.
  private val ordered: MutableSet<Node> = Collections.newSetFromMap(WeakHashMap())
  private var hasLifted = false
  private val blended: MutableSet<Node> = Collections.newSetFromMap(WeakHashMap())
  private val isolating: MutableSet<Node> = Collections.newSetFromMap(WeakHashMap())
  private val blendPaint = Paint()

  // Without bounds a layer is as large as the parent, and clips what sticks out of it.
  private val everywhere = RectF(-1e5f, -1e5f, 1e5f, 1e5f)

  fun orderOf(view: View): Long = (view as? Element)?.node?.paintOrder ?: 0L

  /** The indices of the children of [host] in the order they paint, those with the same order as in the document. */
  fun sorted(host: ViewGroup): List<Int> {
    val places = (0 until host.childCount).map { i ->
      val child = host.getChildAt(i)
      val node = (child as? Element)?.node?.takeIf { it.isLifted }
      Place(i, orderOf(child), node?.let { branchIndex(host, it) } ?: i, node, MasonSpace.of(child)?.depth ?: 0)
    }
    return places.sortedWith(
      compareBy<Place> { it.depth }.thenBy { it.order }.thenBy { it.branch }.thenBy { it.lifted != null }.thenComparator { a, b ->
        if (a.lifted != null && b.lifted != null) comparePaths(a.lifted, b.lifted) else 0
      }
    ).map { it.index }
  }

  private class Place(val index: Int, val order: Long, val branch: Int, val lifted: Node?, val depth: Int)

  // The child of [host] the lifted box is written in.
  private fun branchIndex(host: ViewGroup, node: Node): Int? {
    var at: View? = node.fixedOriginalParent
    while (at != null && at.parent !== host) at = at.parent as? View
    return at?.let(host::indexOfChild)
  }

  private fun comparePaths(a: Node, b: Node): Int {
    fun path(node: Node) =
      generateSequence(node) { it.layoutParent }.zipWithNext { child, parent -> parent.children.indexOf(child) }.toList().asReversed()
    val (pa, pb) = path(a) to path(b)
    return pa.zip(pb).firstOrNull { it.first != it.second }?.let { it.first - it.second } ?: (pa.size - pb.size)
  }

  private fun bits(style: Style): Int =
    if (style.isValueInitialized) style.values.get(StyleKeys.STACKING).toInt() else 0

  private fun hasZIndex(style: Style) = bits(style) and StyleKeys.STACKING_Z_INDEX.toInt() != 0

  private fun isIsolated(node: Node) =
    node.blendMode != 0 || bits(node.style) and StyleKeys.STACKING_ISOLATE.toInt() != 0 || MasonSpace.isContext(node.style)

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
      style.position != Position.Static || isIsolated(node) || view.alpha < 1f || isTransformed(style, view) -> POSITIONED
      else -> 0L
    }
    if (order == node.paintOrder) return
    node.paintOrder = order
    if (order != 0L) ordered.add(node) else if (!node.isLifted) ordered.remove(node)
    (view.parent as? OrdersChildren)?.childOrderChanged()
  }

  private fun syncBlend(node: Node) {
    val mode = node.style.values.get(StyleKeys.MIX_BLEND_MODE).toInt()
    if (mode == node.blendMode) return
    // Inline text of its own mode isn't merged into its parent's.
    if ((mode == 0) != (node.blendMode == 0)) (node.parent?.view as? TextView)?.engine?.invalidateInlineSegments()
    node.blendMode = mode
    if (mode != 0) blended.add(node) else blended.remove(node)
    syncIsolation()
    ((node.view as? View)?.parent as? View)?.invalidate()
  }

  // A blended box mixes with everything drawn before it, so the context it is in gets a layer of its own.
  private fun syncIsolation() {
    if (blended.isEmpty() && isolating.isEmpty()) return
    val contexts = HashSet<Node>()
    for (node in blended) {
      var at = (node.view as? View)?.parent as? View
      while (at is Element && !isContext(at, at.node)) at = (at as View).parent as? View
      (at as? Element)?.let { contexts.add(it.node) }
    }
    if (contexts == isolating) return
    for (node in contexts union isolating) {
      node.isolatesBlending = node in contexts
      ((node.view as? View)?.parent as? View)?.invalidate()
    }
    isolating.clear()
    isolating.addAll(contexts)
  }

  val usesGroups get() = blended.isNotEmpty() || Opacity.used

  /** The layer [child] is drawn into when it blends, holds what does or fades, or -1. */
  fun beginGroup(canvas: Canvas, child: View): Int {
    val node = (child as? Element)?.node ?: return -1
    if (node.blendMode != 0) {
      BackgroundBlendMode.entries[node.blendMode].apply(blendPaint)
      val group = canvas.saveLayer(everywhere, blendPaint)
      Opacity.beginGroup(canvas, node, child)
      return group
    }
    val fade = Opacity.beginGroup(canvas, node, child)
    return if (fade == -1 && node.isolatesBlending) canvas.saveLayer(everywhere, null) else fade
  }

  fun endGroup(canvas: Canvas, child: View, group: Int) {
    canvas.restoreToCount(group)
    (child as? Element)?.node?.isFading = false
  }

  fun zIndexChanged(node: Node) {
    syncBlend(node)
    if (bits(node.style) != 0) candidates.add(node)
    (node.view as? View)?.let { syncOrder(node, it) }
    if (candidates.isNotEmpty()) settle(rootOf(node))
  }

  private fun rootOf(node: Node): Node = generateSequence(node) { it.parent }.last()

  private fun isContext(view: View, node: Node): Boolean {
    val style = node.style
    if (isIsolated(node) || isNumbered(node)) return true
    val position = style.position
    return position == Position.Fixed || position == Position.Sticky || view.alpha < 1f || isTransformed(style, view) ||
      style.resolvedFilterString.isNotEmpty() || style.mBackdropHelper != null ||
      style.mMask?.isActive() == true || style.mClipPath?.isActive() == true
  }

  // A box can't leave what clips or scrolls it.
  fun confines(view: View, style: Style): Boolean {
    val overflow = style.overflow
    return overflow.x != Overflow.Visible || overflow.y != Overflow.Visible || (view as? Scroll)?.visibleOverflowScrolls == true
  }

  private class Placement(
    val node: Node, val view: View, val home: ViewGroup, val naturalX: Int, val naturalY: Int,
    // The element it stacks in, and where it goes there.
    val host: ViewGroup, val frame: Rect, val leaves: Boolean
  ) {
    /** The box with what overflows it. */
    val reach = Rect(
      frame.left, frame.top,
      maxOf(frame.right, frame.left + node.overflowWidth.toInt()), maxOf(frame.bottom, frame.top + node.overflowHeight.toInt())
    )
  }

  /**
   * Puts boxes with a z-index that reach outside their parent in the element they stack in, and
   * with them the boxes there that they overlap.
   */
  fun settle(root: Node) {
    Opacity.settle()
    syncIsolation()
    if (candidates.isEmpty()) return
    val lifted = ArrayList<Placement>()
    var rest: List<Placement> = ArrayList()
    for (node in held(candidates)) sort(node, root, lifted, rest as ArrayList)
    if (lifted.isNotEmpty() || hasLifted) {
      for (node in held(ordered)) if (node !in candidates) sort(node, root, lifted, rest as ArrayList)
    }
    var next = 0
    while (next < lifted.size && rest.isNotEmpty()) {
      val box = lifted[next++]
      val (over, others) = rest.partition { it.host === box.host && Rect.intersects(it.reach, box.reach) }
      lifted.addAll(over)
      rest = others
    }
    for (box in rest) if (box.node.isLifted) lower(box.node, box.view)
    lifted.forEach(::place)
    hasLifted = lifted.isNotEmpty()
  }

  private fun sort(node: Node, root: Node, lifted: MutableList<Placement>, rest: MutableList<Placement>) {
    val view = node.view as? View ?: return
    if (node.nativePtr == 0L) return
    if (rootOf(node) !== root) {
      // Its parent left the tree.
      if (node.isLifted && ((view.parent as? Element)?.node?.let(::rootOf) === root)) lower(node, view)
      return
    }
    // Its parent may have become a flex or grid container.
    syncOrder(node, view)
    if (node.style.position == Position.Fixed || node.paintOrder == 0L) {
      if (node.isLifted) lower(node, view)
      return
    }
    if (node.style.position == Position.Sticky || view.visibility == View.GONE || node.parent == null) return
    val box = plan(node, view)
    when {
      box == null -> if (node.isLifted) lower(node, view)
      box.leaves -> lifted.add(box)
      else -> rest.add(box)
    }
  }

  private fun plan(node: Node, view: View): Placement? {
    val home = (if (node.isLifted) node.fixedOriginalParent else view.parent) as? ViewGroup ?: return null
    if (home is TextView && !node.isOutOfFlowBox) return null
    val naturalX = if (node.isLifted) node.liftedX else view.left
    val naturalY = if (node.isLifted) node.liftedY else view.top
    var x = naturalX
    var y = naturalY
    // Behind its parent's background, or somewhere its parent isn't.
    var leaves = node.paintOrder < 0
    val isOrdered = node.blendMode != 0 || node.paintOrder != 0L && node.paintOrder != POSITIONED
    var at: ViewGroup = home
    while (at is Element) {
      val element = at as Element
      if (element.node.parent == null || isContext(at, element.node) || confines(at, element.style)) break
      val parent = at.parent as? ViewGroup ?: break
      if (parent !is Element) break
      leaves = leaves || (isOrdered && (x < 0 || y < 0 || x + view.width > at.width || y + view.height > at.height))
      x += at.left
      y += at.top
      at = parent
    }
    if (at === home || at !is Element || at is TextView) return null
    return Placement(node, view, home, naturalX, naturalY, at, Rect(x, y, x + view.width, y + view.height), leaves)
  }

  private fun place(box: Placement) {
    val node = box.node
    val view = box.view
    if (view.parent !== box.host) {
      node.fixedOriginalParent = box.home
      node.liftedX = box.naturalX
      node.liftedY = box.naturalY
      node.isLifted = true
      MasonPositioning.take(view)
      (box.host as Element).node.suppressChildOperations { box.host.addView(view) }
      MasonPositioning.lifted(node, view)
    }
    move(view, box.frame.left, box.frame.top)
  }

  private fun lower(node: Node, view: View) {
    MasonPositioning.clearPositioning(node, view)
    move(view, node.liftedX, node.liftedY)
  }

  private fun move(view: View, x: Int, y: Int) {
    if (view.left != x || view.top != y) view.layout(x, y, x + view.width, y + view.height)
  }
}
