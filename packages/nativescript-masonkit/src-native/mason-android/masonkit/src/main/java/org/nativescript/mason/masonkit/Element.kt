package org.nativescript.mason.masonkit

import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.SizeF
import android.view.View
import android.view.View.MeasureSpec
import android.view.ViewGroup
import androidx.core.view.isGone
import org.nativescript.mason.masonkit.enums.Overflow
import org.nativescript.mason.masonkit.enums.Position
import org.nativescript.mason.masonkit.events.Event
import java.nio.ByteBuffer
import java.util.UUID
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.round

interface Element : EventTarget {
  val style: Style

  val writableStyleBuffer: ByteBuffer
    get() = style.writableValue

  override val node: Node

  /**
   * Text containers serialise their live inline runs; other elements return
   * the markup last assigned, which is what a round-trip through `innerHTML`
   * needs and is honest about the rest.
   */
  var innerHTML: String
    get() {
      return (this as? TextContainer)?.engine?.innerHTML ?: node.assignedInnerHTML
    }
    set(value) {
      node.assignedInnerHTML = value
      node.mason.getHtmlParser(view.context)?.parseInto(value, this)
    }

  override fun addEventListener(type: String, listener: (Event) -> Unit): UUID {
    val id = node.mason.addEventListener(node, type, listener)
    if (type == "click") ensureNativeClickDispatch()
    else if (type == "scroll" || type == "scrollend") node.listensForScroll = true
    return id
  }

  /** Dispatches "click" on a tap from now on. */
  fun ensureNativeClickDispatch() {
    if (node.hasNativeClickDispatch) return
    node.hasNativeClickDispatch = true
    view.isClickable = true
    view.setOnClickListener {
      dispatch(
        Event(type = "click").apply {
          target = HitTesting.clickTarget(this@Element)
        }
      )
    }
    MasonPositioning.clickListenerAdded(node)
  }

  /** <details>/<summary>: 0 none, 1 details, 2 summary. */
  var detailsRole: Int
    get() = node.detailsRole
    set(value) = Details.setRole(this, value)

  /** Whether a <details> is open. Set from code, it doesn't dispatch "toggle". */
  var detailsOpen: Boolean
    get() = node.detailsOpen
    set(value) = Details.setOpen(this, value)

  // Reconstructs the two 64-bit dirty-mask halves from four signed 32-bit
  // words (see style.ts's splitBigIntToInt32Parts), avoiding a decimal-string
  // encode/parse round trip on every style write.
  fun syncStyleParts(lowLow: Int, lowHigh: Int, highLow: Int, highHigh: Int) {
    val low = (lowHigh.toLong() shl 32) or (lowLow.toLong() and 0xFFFFFFFFL)
    val high = (highHigh.toLong() shl 32) or (highLow.toLong() and 0xFFFFFFFFL)
    syncStyle(low, high)
  }

  fun syncStyle(low: Long, high: Long) {
    style.setStateFromHalves(low, high)
  }

  fun onNodeAttached() {}

  fun onNodeDetached() {
    if (style.boxShadows.isNotEmpty()) style.mBoxShadowRenderer.release()
  }

  fun markNodeDirty() {
    node.dirty()
  }

  fun isNodeDirty(): Boolean {
    return node.isDirty()
  }

  fun configure(block: (Style) -> Unit): Element {
    style.inBatch = true
    block(style)
    style.inBatch = false
    return this
  }

  val view: View

  fun elementFromPoint(x: Float, y: Float): View? {
    return HitTesting.elementFromPoint(view, x, y)
  }

  /** Pointer events for [pointerId] target this element until it's released or the pointer goes up. */
  fun setPointerCapture(pointerId: Int): Boolean = PointerDispatch.setCapture(node, pointerId)

  fun releasePointerCapture(pointerId: Int) = PointerDispatch.releaseCapture(node, pointerId)

  fun hasPointerCapture(pointerId: Int): Boolean = PointerDispatch.hasCapture(node, pointerId)

  fun layoutFlat(): MasonLayoutTree {
    if (node.nativePtr == 0L) {
      return MasonLayoutTree.empty
    }
    if (node.mason.inCompute) {
      return node.layoutTree
    }
    // fast-path: skip the JNI round-trip + DFS reparse if a prior compute()
    // already left a clean, non-empty tree (same as computeAndLayout(w, h))
    if (!node.computeCacheDirty && !node.layoutStale && node.layoutTree.nodeCount > 0) {
      return node.layoutTree
    }
    var layoutSize: Int
    if (node.layoutTree.exportBuffer.isEmpty()) {
      val initialLayout = NativeHelpers.nativeNodeLayout(node.mason.nativePtr, node.nativePtr)
      if (initialLayout.isEmpty()) {
        return MasonLayoutTree.empty
      }
      node.layoutTree.setExportBuffer(initialLayout)
      layoutSize = initialLayout.size
    } else {
      layoutSize = NativeHelpers.nativeNodeLayoutInto(
        node.mason.nativePtr,
        node.nativePtr,
        node.layoutTree.exportBuffer
      )
    }
    if (layoutSize > node.layoutTree.exportBuffer.size) {
      node.layoutTree.ensureExportCapacity(layoutSize)
      layoutSize = NativeHelpers.nativeNodeLayoutInto(
        node.mason.nativePtr,
        node.nativePtr,
        node.layoutTree.exportBuffer
      )
    }
    if (layoutSize <= 0 || layoutSize > node.layoutTree.exportBuffer.size) {
      return MasonLayoutTree.empty
    }
    if (!node.layoutTree.fromFloatArray(node.layoutTree.exportBuffer, layoutSize)) {
      // another applyLayoutFlat DFS is mid-walk on this tree; keep it dirty
      // and schedule a follow-up instead of trusting this skipped refill
      node.computeCacheDirty = true
      invalidateLayout()
    } else {
      node.layoutStale = false
    }
    return node.layoutTree
  }

  fun compute() {
    val mason = node.mason
    if (mason.inCompute) return // re-entrant compute → skip to avoid Rust RWLock deadlock
    dirtyRequestedForeignLeaves()
    mason.beginCompute()
    try {
      NativeHelpers.nativeNodeCompute(mason.nativePtr, node.nativePtr)
    } finally {
      mason.endCompute()
    }
    node.computeCache = SizeF(-2f, -2f)
    node.computeCacheDirty = false // compute just ran — cache is clean
    node.layoutStale = true
  }

  fun compute(widthArg: Float, heightArg: Float) {
    // NaN (no constraint) is computed as max-content, which the cache can hold.
    val width = if (widthArg.isNaN()) -2f else widthArg
    val height = if (heightArg.isNaN()) -2f else heightArg
    if (!node.mason.inCompute && dirtyRequestedForeignLeaves()) node.computeCacheDirty = true
    // Fast-path: if compute cache already contains the requested size and
    // cache is clean, skip the native compute to avoid redundant work and
    // repeated max-content (-2 x -2) cycles caused by races.
    if (!node.computeCacheDirty && node.computeCache.width == width && node.computeCache.height == height) {
      // cache hit — skip native compute
      return
    }

    val mason = node.mason
    if (mason.inCompute) return // re-entrant compute → skip to avoid Rust RWLock deadlock
    mason.beginCompute()
    try {
      NativeHelpers.nativeNodeComputeWH(mason.nativePtr, node.nativePtr, width, height)
    } finally {
      mason.endCompute()
    }
    node.computeCache = SizeF(width, height)
    node.computeCacheDirty = false // compute just ran — cache is clean
    node.layoutStale = true
  }

  fun computeMaxContent() {
    val mason = node.mason
    if (mason.inCompute) return // re-entrant compute → skip to avoid Rust RWLock deadlock
    dirtyRequestedForeignLeaves()
    mason.beginCompute()
    try {
      NativeHelpers.nativeNodeComputeMaxContent(mason.nativePtr, node.nativePtr)
    } finally {
      mason.endCompute()
    }
    node.computeCache = SizeF(-2f, -2f)
    node.computeCacheDirty = false // compute just ran — cache is clean
    node.layoutStale = true
  }

  fun computeMinContent() {
    val mason = node.mason
    if (mason.inCompute) return // re-entrant compute → skip to avoid Rust RWLock deadlock
    dirtyRequestedForeignLeaves()
    mason.beginCompute()
    try {
      NativeHelpers.nativeNodeComputeMinContent(mason.nativePtr, node.nativePtr)
    } finally {
      mason.endCompute()
    }
    node.computeCache = SizeF(-2f, -2f)
    node.computeCacheDirty = false // compute just ran — cache is clean
    node.layoutStale = true
  }

  fun computeWithViewSize() {
    val width = view.width.toFloat()
    val height = view.height.toFloat()
    compute(width, height)
    node.computeCache = SizeF(width, height)
    node.computeCacheDirty = false // compute just ran — cache is clean
  }

  /**
   * Root measured from inside another tree's compute: a core ViewGroup that is
   * a leaf of an outer Mason tree is measuring its Mason children while Rust
   * holds the tree lock. Callers report the last computed size; if that is
   * stale for these constraints, compute once the outer pass ends and dirty the
   * foreign leaf so the outer tree re-measures it with the real size.
   */
  fun computeNestedRootLater(widthArg: Float, heightArg: Float) {
    if (!node.computeStale(widthArg, heightArg)) return
    // remember the latest constraints: a re-measure with different specs before
    // the posted pass runs must win over the values that scheduled it
    node.nestedComputeWidth = widthArg
    node.nestedComputeHeight = heightArg
    if (node.nestedComputePending) return
    node.nestedComputePending = true
    val compute = Runnable {
      if (!node.nestedComputePending) return@Runnable
      node.nestedComputePending = false
      computeAndLayout(node.nestedComputeWidth, node.nestedComputeHeight)
      // the outer pass skips re-laying-out a leaf whose size is unchanged, so
      // a content-only change would never reach onLayout: apply it here
      if (node.layoutTree.nodeCount > 0) applyLayoutFlat(node, node.layoutTree)
      foreignHostLeaf()?.let { (leaf, host) ->
        // The foreign ViewGroup cached the first pass, when its Mason children
        // had no computed size. Remeasure it now that the nested roots are
        // available; this runs outside Rust's tree lock and also measures any
        // sibling Mason roots whose deferred callbacks have not run yet.
        view.forceLayout()
        leaf.forceLayout()
        val leafWidth = leaf.measuredWidth
        leaf.measure(
          MeasureSpec.makeMeasureSpec(
            leafWidth.coerceAtLeast(0),
            if (leafWidth > 0) MeasureSpec.EXACTLY else MeasureSpec.UNSPECIFIED
          ),
          MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
        )
        // the leaf node lives in the outer tree's registry, not ours
        host.node.mason.nodeForView(leaf).dirty()
        host.invalidateLayout()
      }
    }
    (view.handler ?: android.os.Handler(android.os.Looper.getMainLooper())).post(compute)
  }

  /**
   * Dispatch for a Mason root measured by a non-Element parent: compute now,
   * or defer via [computeNestedRootLater] when an outer tree's compute holds
   * the Rust lock. Returns true when a synchronous compute ran — callers that
   * only re-apply layout on fresh results should gate on it.
   */
  fun computeOrDeferNested(widthArg: Float, heightArg: Float): Boolean {
    if (node.mason.inCompute) {
      computeNestedRootLater(widthArg, heightArg)
      return false
    }
    node.nestedComputePending = false
    // what the host last took from us; a spec change alone (StackLayout
    // measures UNSPECIFIED then EXACTLY every pass) must not bounce the host
    val seenWidth = view.measuredWidth
    val seenHeight = view.measuredHeight
    compute(widthArg, heightArg)
    if (node.computedWidth.toInt() != seenWidth || node.computedHeight.toInt() != seenHeight) {
      invalidateForeignHost()
    }
    return true
  }

  private fun foreignHostLeaf(): Pair<View, Element>? {
    var leaf: View = view
    var host: android.view.ViewParent? = view.getParent()
    while (host is View && host !is Element) {
      leaf = host
      host = host.getParent()
    }
    return (host as? Element)?.let { leaf to it }
  }

  fun invalidateForeignHost() {
    foreignHostLeaf()?.let { (leaf, host) ->
      view.forceLayout()
      leaf.forceLayout()
      host.node.mason.nodeForView(leaf).dirty()
      host.invalidateLayout()
    }
  }

  // Text attributes resolved during a compute are cached per style for the whole pass.
  fun computeAndLayout(): MasonLayoutTree = TextDefaultAttributes.batch { computeAndLayoutUnbatched() }

  private fun computeAndLayoutUnbatched(): MasonLayoutTree {
    val mason = node.mason
    if (mason.inCompute) return node.layoutTree // re-entrant compute → skip to avoid Rust RWLock deadlock
    dirtyRequestedForeignLeaves()
    TextEngine.warmMeasures(node)
    var applied = true
    mason.beginCompute()
    try {
      val layout = NativeHelpers.nativeNodeComputeAndLayout(mason.nativePtr, node.nativePtr)
      if (layout.isEmpty()) {
        return MasonLayoutTree.empty
      }
      applied = node.layoutTree.fromFloatArray(layout)
    } finally {
      mason.endCompute()
      node.computeCache = SizeF(-1f, -1f)
      node.computeCacheDirty = !applied // compute just ran — cache is clean, unless the refill was skipped (see MasonLayoutTree.reading)
      node.layoutStale = !applied
      if (!applied) {
        invalidateLayout()
      }
    }
    return node.layoutTree
  }

  /**
   * Compatibility helper used by tests: perform a compute+layout and
   * return a `Layout` (recursive) representation of the root.
   */
  fun layout(): Layout {
    val mason = node.mason
    val nested = mason.inCompute
    if (!nested) mason.beginCompute()
    val floats = try {
      NativeHelpers.nativeNodeComputeAndLayout(mason.nativePtr, node.nativePtr)
    } finally {
      if (nested) mason.computeFinished() else mason.endCompute()
    }
    if (floats.isEmpty()) return Layout.empty
    return Layout.fromFloatArray(floats, 0).second
  }

  fun computeAndLayout(width: Float, height: Float): MasonLayoutTree =
    TextDefaultAttributes.batch { computeAndLayoutUnbatched(width, height) }

  private fun computeAndLayoutUnbatched(width: Float, height: Float): MasonLayoutTree {
    val mason = node.mason
    if (mason.inCompute) {
      return node.layoutTree // nested compute → skip to avoid Rust RWLock deadlock
    }
    node.nestedComputePending = false
    TextEngine.flushPendingTextStyles(node)
    Style.flushPendingMetrics(node)
    if (dirtyRequestedForeignLeaves()) node.computeCacheDirty = true

    // Fast-path: if compute cache already contains the requested size,
    // cache is clean, and we have a valid layout tree, skip the native
    // compute to avoid redundant recomputation on spurious layout passes
    // (e.g. triggered by setPadding → requestLayout in applyLayoutFlat).
    if (!node.computeCacheDirty
      && node.computeCache.width == width
      && node.computeCache.height == height
      && node.layoutTree.nodeCount > 0
    ) {
      return node.layoutTree
    }

    TextEngine.warmMeasures(node)
    var applied = true
    mason.beginCompute()
    try {
      val tree = node.layoutTree
      var size = NativeHelpers.nativeNodeComputeWithSizeAndLayoutInto(
        mason.nativePtr,
        node.nativePtr,
        width,
        height,
        tree.exportBuffer
      )
      if (size > tree.exportBuffer.size) {
        tree.ensureExportCapacity(size + size / 4)
        size = NativeHelpers.nativeNodeLayoutInto(mason.nativePtr, node.nativePtr, tree.exportBuffer)
      }
      if (size <= 0 || size > tree.exportBuffer.size) {
        return MasonLayoutTree.empty
      }
      applied = tree.fromFloatArray(tree.exportBuffer, size)
    } finally {
      mason.endCompute()
      node.computeCache = SizeF(width, height)
      // clean unless the refill was skipped (see MasonLayoutTree.reading)
      node.computeCacheDirty = !applied
      node.layoutStale = !applied
      if (!applied) {
        invalidateLayout()
      }
    }
    return node.layoutTree
  }

  fun computeWithSize(width: Float, height: Float) {
    compute(width, height)
    attachAndApply()
  }

  fun computeWithViewSize(layout: Boolean) {
    computeWithViewSize()
    if (layout) {
      attachAndApply()
    }
  }

  fun computeWithMaxContent() {
    computeMaxContent()
    attachAndApply()
  }

  fun computeWithMinContent() {
    computeMinContent()
    attachAndApply()
  }

  fun attachAndApply() {
    applyLayoutFlat(node, layoutFlat())
  }

  fun append(element: Element) {
    node.appendChild(element.node)
  }

  fun append(text: String) {
    val textNode = TextNode(node.mason).apply {
      data = text
      if (this@Element is TextContainer) {
        container = this@Element
      }
    }
    node.appendChild(textNode)

    textNode.apply {
      attributes.sync(this@Element.style)
    }
  }

  fun append(node: Node) {
    this.node.appendChild(node)
  }


  fun append(elements: List<*>) {
    val vg = (view as? ViewGroup)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(true)
    }
    elements.forEach {
      when (it) {
        is Element -> {
          append(it)
        }

        is String -> {
          append(it)
        }

        is Node -> {
          append(it)
        }

      }
    }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(false)
    }
  }

  fun append(texts: Array<String>) {
    val vg = (view as? ViewGroup)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(true)
    }
    texts.forEach { append(it) }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(false)
    }
  }

  fun append(elements: Array<Element>) {
    val vg = (view as? ViewGroup)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(true)
    }
    elements.forEach { append(it) }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(false)
    }
  }

  fun append(nodes: Array<Node>) {
    val vg = (view as? ViewGroup)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(true)
    }
    nodes.forEach { append(it) }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(false)
    }
  }

  fun prepend(element: Element) {
    node.addChildAt(element.node, 0)
  }

  fun prepend(string: String) {
    val textNode = TextNode(node.mason).apply {
      data = string
      if (this@Element is TextContainer) {
        container = this@Element
      }
    }
    node.addChildAt(textNode, 0)

    textNode.apply {
      if (this@Element is TextContainer) {
        // Copy current TextView attributes to the new text node
        attributes.sync(style)
      }
    }
  }

  fun prepend(node: Node) {
    this.node.addChildAt(node, 0)
  }

  fun prepend(strings: Array<String>) {
    val vg = (view as? ViewGroup)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(true)
    }
    strings.reversed().forEach { prepend(it) }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(false)
    }
  }

  fun prepend(elements: Array<Element>) {
    val vg = (view as? ViewGroup)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(true)
    }
    elements.reversed().forEach { prepend(it) }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(false)
    }
  }

  fun prepend(nodes: Array<Node>) {
    val vg = (view as? ViewGroup)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(true)
    }
    nodes.reversed().forEach { prepend(it) }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(false)
    }
  }

  fun invalidateLayout() {
    invalidateLayout(false)
  }

  fun invalidateLayout(invalidateRoot: Boolean) {
    node.dirty()
    val root = node.getRootNode() ?: node

    // node.dirty() only flags the child that changed; the root's
    // computeCacheDirty must be set explicitly so the fast-path cache check
    // in computeAndLayout() (which only inspects the root's flag) doesn't
    // return a stale layout tree.
    if (root !== node) {
      root.computeCacheDirty = true
    }

    // Debounce/schedule expensive compute work to the next UI loop/frame
    val targetView = when {
      root.type == NodeType.Document -> root.document?.documentElement?.view
      else -> root.view as? View
    }

    // If no view is available, fallback to immediately compute
    if (targetView == null) {
      if (root.type == NodeType.Document) {
        root.document?.documentElement?.compute(root.computeCache.width, root.computeCache.height)
      } else if (root.view is Element && root.computeCacheDirty) {
        // MIN_VALUE sentinel means we’ve never computed before; treat as
        // unconstrained (max-content) rather than min-content so the initial
        // async compute doesn’t collapse the layout to zero.
        val width = if (root.computeCache.width == Float.MIN_VALUE) -2f else root.computeCache.width
        val height =
          if (root.computeCache.height == Float.MIN_VALUE) -2f else root.computeCache.height
        (root.view as Element).compute(width, height)
      }
      return
    }

    if (invalidateRoot) {
      root.dirty()
    }

    if (!targetView.isAttachedToWindow && root.lastRootWidthArg == Float.MIN_VALUE) {
      return
    }

    // A direct request lets this frame's traversal run the compute (onMeasure ->
    // computeAndLayout, the root cache is dirty); posting it first cost a frame.
    // Requests made mid-compute or mid-layout still go through the post below.
    if (root.type != NodeType.Document && targetView.isAttachedToWindow &&
      !node.mason.inCompute && !targetView.isInLayout
    ) {
      targetView.requestLayout()
      return
    }

    // Schedule a one-shot compute on the view's message queue to coalesce
    // rapid invalidations and keep layout work off the caller thread. Falls
    // back to a synchronous compute only when no view is available.

    if (!root.computeScheduled) {
      root.computeScheduled = true
      // Only request a layout pass here; computeAndLayout() (called from
      // onMeasure) performs the compute and serializes the layout in one
      // shot, so applyLayoutFlat gets correct data.
      var finished = false
      lateinit var runCompute: Runnable
      val handler = targetView.handler ?: Handler(Looper.getMainLooper())
      runCompute = Runnable {
        if (!finished) {
          finished = true
          handler.removeCallbacks(runCompute)
          root.computeScheduled = false
          if (root.type == NodeType.Document) {
            root.document?.documentElement?.let { docEl ->
              docEl.compute(
                if (root.computeCache.width == Float.MIN_VALUE) -2f else root.computeCache.width,
                if (root.computeCache.height == Float.MIN_VALUE) -2f else root.computeCache.height
              )
              docEl.view?.invalidate()
              docEl.view?.requestLayout()
            }
          } else {
            val rv = root.view as? android.view.View
            if (rv != null && rv.isAttachedToWindow && root.lastRootWidthArg != Float.MIN_VALUE) {
              (root.view as? Element)?.computeAndLayout(root.lastRootWidthArg, root.lastRootHeightArg)
            }
            rv?.requestLayout()
          }
        }
      }
      targetView.postOnAnimation(runCompute)
      // Fallback: postOnAnimation is dropped if the view detaches before the
      // next vsync, which would leave computeScheduled latched true forever.
      handler.postDelayed(runCompute, 32)
    }
  }

  fun recomputeRoot() {
    val root = node.getRootNode() ?: node

    if (root.type == NodeType.Document) {
      // If root is document, use documentElement to compute

      root.document?.documentElement?.compute(
        root.computeCache.width,
        root.computeCache.height
      )
      return
    }

    // Otherwise use the topmost element (root)
    if (root.view is Element && root.computeCacheDirty) {
      val width = if (root.computeCache.width == Float.MIN_VALUE) {
        -1f
      } else {
        root.computeCache.width
      }

      val height = if (root.computeCache.height == Float.MIN_VALUE) {
        -1f
      } else {
        root.computeCache.height
      }
      (root.view as Element).compute(width, height)
    }
  }


  fun appendView(view: View) {
    val child = node.mason.nodeForView(view)
    append(child)
  }

  fun appendView(views: Array<View>) {
    // todo use a single jni call
    val vg = (view as? ViewGroup)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(true)
    }
    try {
      views.forEach {
        appendView(it)
      }
    } finally {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        vg?.suppressLayout(false)
      }
    }
  }

  fun prependView(view: View) {
    val child = node.mason.nodeForView(view)
    prepend(child)
  }

  fun prependView(views: Array<View>) {
    // todo use a single jni call
    val vg = (view as? ViewGroup)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      vg?.suppressLayout(true)
    }
    try {
      views.reversed().forEach { prependView(it) }
    } finally {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        vg?.suppressLayout(false)
      }
    }
  }

  fun addChildAt(text: String, index: Int) {
    val child = TextNode(node.mason).apply {
      data = text
      if (this@Element is TextContainer) {
        container = this@Element
      }
    }
    node.addChildAt(child, index)
    child.apply {
      if (this@Element is TextContainer) {
        // Copy current TextView attributes to the new text node
        attributes.sync(this@Element.node.style)
      }
    }
  }

  fun addChildAt(element: Element, index: Int) {
    node.addChildAt(element.node, index)
  }

  fun addChildAt(node: Node, index: Int) {
    this.node.addChildAt(node, index)
  }

  fun replaceChildAt(text: String, index: Int) {
    val child = TextNode(node.mason).apply {
      data = text
      if (this@Element is TextContainer) {
        container = this@Element
      }
    }
    node.replaceChildAt(child, index)

    child.apply {
      data = text
      if (this@Element is TextContainer) {
        // Copy current TextView attributes to the new text node
        attributes.sync(this@Element.node.style)
      }
    }
  }

  fun replaceChildAt(element: Element, index: Int) {
    node.replaceChildAt(element.node, index)
  }

  fun replaceChildAt(node: Node, index: Int) {
    this.node.replaceChildAt(node, index)
  }

  fun removeChildAt(index: Int) {
    node.removeChildAt(index)
  }

  // Remove a specific child node (e.g. the TextNode a framework stamped onto its
  // JS text node) without needing its index. Node.removeChild handles both
  // TextNode and element children.
  fun removeChild(node: Node) {
    this.node.removeChild(node)
  }

}
/*
internal fun Element.applyLayoutRecursive(node: Node, layout: Layout) {
  node.computedLayout = layout

  if (node.type != NodeType.Element) {
    return
  }

  if (node.view is Br.FakeView) {
    return
  }

  (node.view as? View)?.let { view ->
    if (view != this) {
      if (view.isGone) {
        return
      }
      var overflow: Point<Overflow> = Point(Overflow.Visible, Overflow.Visible)
      if (node.style.isValueInitialized) {
        overflow = node.style.overflow
      }

      val x = layout.x.orZero().toInt()
      val y = layout.y.orZero().toInt()

      var width = layout.width.orZero().toInt()
      var height = layout.height.orZero().toInt()

      if (view !is Element) {
        // measured already grab dim
        width = view.measuredWidth
        height = view.measuredHeight
      }

      // Calculate content size (what's inside the box)
      val contentWidth = layout.contentSize.width.toInt()
      val contentHeight = layout.contentSize.height.toInt()

      // Store overflow dimensions for scrolling
      node.overflowWidth = contentWidth
      node.overflowHeight = contentHeight

      // Determine final layout dimensions based on overflow.  per the CSS
      // spec, overflow (including `visible`) never changes the size of the
      // element's box – it only affects how the contents are clipped or
      // scrolled.  siblings should not be affected by over‑spilling children.
      val layoutWidth = width
      val layoutHeight = height

      val right = x + layoutWidth
      val bottom = y + layoutHeight

      // apply padding on the native view so that scroll roots and other
      // containers honor CSS padding when laying out their children.  we used
      // to do this only for text/list views because they also needed an
      // explicit measure pass, but the padding is generally harmless and
      // important for scrollable elements.
      view.setPadding(
        layout.padding.left.toInt(),
        layout.padding.top.toInt(),
        layout.padding.right.toInt(),
        layout.padding.bottom.toInt()
      )

      // For TextContainer and ListView views, explicitly measure with EXACTLY specs.
      // The MasonView parent never calls child.measure() — it applies layout
      // directly via applyLayoutRecursive.  Without this, measuredWidth/Height
      // stay 0 and Android may skip drawing the view.
      if (view is TextContainer || view is ListView) {
        view.measure(
          MeasureSpec.makeMeasureSpec(layoutWidth, MeasureSpec.EXACTLY),
          MeasureSpec.makeMeasureSpec(layoutHeight, MeasureSpec.EXACTLY)
        )
      }

      if (view is Scroll) {
        // Scroll is a single-view container — position at its box dimensions
        // and update content dimensions for scroll-range calculations.
        val scrollCW = if (overflow.x == Overflow.Scroll || overflow.x == Overflow.Auto) {
          maxOf(layout.contentSize.width.toInt(), layoutWidth)
        } else {
          layoutWidth
        }
        val scrollCH = if (overflow.y == Overflow.Scroll || overflow.y == Overflow.Auto) {
          maxOf(layout.contentSize.height.toInt(), layoutHeight)
        } else {
          layoutHeight
        }
        view.setScrollContent(scrollCW, scrollCH)
        view.layout(x, y, right, bottom)
      } else {
        val lx = x.coerceIn(Int.MIN_VALUE, Int.MAX_VALUE)
        val ty = y.coerceIn(Int.MIN_VALUE, Int.MAX_VALUE)
        val rx = right.coerceIn(Int.MIN_VALUE, Int.MAX_VALUE)
        val by = bottom.coerceIn(Int.MIN_VALUE, Int.MAX_VALUE)
        view.layout(lx, ty, rx, by)
      }
    }
  }

  if (layout.children.isNotEmpty()) {
    // Only filter out nodes that don't exist in the native layout (nativePtr == 0).
    // Do NOT remove flattened text containers here — indices must stay aligned
    // with layout.children from Rust.
    val children = node.children.filter { it.nativePtr != 0L }

    for (i in 0 until children.count()) {
      val child = children.getOrNull(i) ?: continue
      if (child.type == NodeType.Text) {
        continue
      }

      // Skip flattened text containers — parent draws their text
      if (child.layoutParent?.view is TextContainer && child.view is TextContainer) {
        val flatten =
          (child.layoutParent?.view as TextContainer).engine.shouldFlattenTextContainer(child.view as TextContainer)
        if (flatten) {
          // Ensure the flattened view occupies no space
          (child.view as? View)?.layout(0, 0, 0, 0)
          continue
        }
      }

      val layoutChild = layout.children.getOrNull(i) ?: continue
      applyLayoutRecursive(child, layoutChild)
    }
  }
}

*/

// Flat layout tree application (iterative DFS, zero-allocation per pass)

// Preallocated stack frame to avoid Pair allocations in DFS
private class LayoutStackFrame {
  var treeIdx = 0
  // Where the flattened elements around this box put it in the text that draws them.
  var offsetX = 0f
  var offsetY = 0f
  var node: Node? = null
}

// One DFS traversal's stack + position. Pooled per re-entrancy depth (see
// below) rather than per-call, so normal (non-reentrant) passes still pay
// zero allocation cost after warmup.
private class LayoutDfsState {
  val stack = ArrayList<LayoutStackFrame>(32)
  var top = -1
}

private inline fun Float.orZero(): Float = if (isNaN()) 0f else this

// applyLayoutFlat can re-enter itself: a child's view.measure()/view.layout()
// call below can synchronously trigger another top-level layout pass
// elsewhere in the tree (e.g. a nested Scroll/Input, or Android deciding a
// sibling also needs a fresh traversal) before this DFS finishes. Each
// re-entrancy depth gets its own pooled DFS state so an inner call can't
// corrupt an outer call's in-flight traversal.
private val dfsStatePool = ArrayList<LayoutDfsState>()
private var dfsDepth = 0

private fun acquireDfsState(): LayoutDfsState {
  val state = if (dfsDepth < dfsStatePool.size) {
    dfsStatePool[dfsDepth]
  } else {
    val s = LayoutDfsState()
    dfsStatePool.add(s)
    s
  }
  state.top = -1
  dfsDepth++
  return state
}

private fun releaseDfsState() {
  dfsDepth--
}

// A flattened element has no view: its out-of-flow boxes are children of the text that draws it.
private fun pushOutOfFlow(state: LayoutDfsState, tree: MasonLayoutTree, treeIdx: Int, node: Node, offsetX: Float, offsetY: Float) {
  val children = node.children.filter { it.nativePtr != 0L }
  if (children.isEmpty()) return
  val x = offsetX + tree.frames.atOrZero(treeIdx * 4).orZero()
  val y = offsetY + tree.frames.atOrZero(treeIdx * 4 + 1).orZero()
  val start = tree.childStart[treeIdx]
  for (i in minOf(children.size, tree.childCount[treeIdx]) - 1 downTo 0) {
    val child = children[i]
    if (child.type == NodeType.Text) continue
    val childIdx = tree.childIndices[start + i]
    if (child.isOutOfFlowBox) {
      // Fixed boxes are laid out in the root's frame.
      if (child.style.position == Position.Fixed) pushFrame(state, childIdx, child) else pushFrame(state, childIdx, child, x, y)
    } else if (child.view is TextContainer && node.textHost?.engine?.shouldFlattenTextContainer(child.view as TextContainer) == true) {
      pushOutOfFlow(state, tree, childIdx, child, x, y)
    }
  }
}

private fun pushFrame(state: LayoutDfsState, treeIdx: Int, node: Node, offsetX: Float = 0f, offsetY: Float = 0f) {
  state.top++
  val frame: LayoutStackFrame
  if (state.top < state.stack.size) {
    frame = state.stack[state.top]
  } else {
    frame = LayoutStackFrame()
    state.stack.add(frame)
  }
  frame.treeIdx = treeIdx
  frame.node = node
  frame.offsetX = offsetX
  frame.offsetY = offsetY
}

private fun popFrame(state: LayoutDfsState): LayoutStackFrame {
  val frame = state.stack[state.top]
  state.top--
  return frame
}

/**
 * A foreign leaf's requestLayout (text changed, children added) never reaches Taffy, which keeps
 * reusing the leaf's cached size. Dirty such leaves before computing so Taffy re-measures them in
 * this pass. A request flags every ancestor, so only flagged branches are walked.
 */
private fun Element.dirtyRequestedForeignLeaves(): Boolean {
  val group = view as? ViewGroup ?: return false
  if (!group.isLayoutRequested) return false
  return dirtyRequestedForeignLeaves(group, node.mason)
}

private fun dirtyRequestedForeignLeaves(group: ViewGroup, mason: Mason): Boolean {
  var found = false
  for (i in 0 until group.childCount) {
    val child = group.getChildAt(i)
    if (!child.isLayoutRequested || child.isGone) continue
    if (child is Element) {
      // A detached node here is a separate root (a list item); it dirties its own leaves.
      if (child.node.parent != null && child is ViewGroup) {
        found = dirtyRequestedForeignLeaves(child, mason) || found
      }
      continue
    }
    val leaf = mason.foreignNode(child)
    if (leaf != null) {
      leaf.dirty()
      leaf.leafRequestDirtied = true
      found = true
    } else if (child is ViewGroup) {
      // Mason's own wrappers (a list's RecyclerView) sit between Elements.
      found = dirtyRequestedForeignLeaves(child, mason) || found
    }
  }
  return found
}

internal fun Element.applyLayoutFlat(rootNode: Node, tree: MasonLayoutTree) {
  if (tree.nodeCount == 0) return

  val nv = tree.cursor
  val dfs = acquireDfsState()
  // marks this tree as being walked, so a reentrant fromFloatArray() skips
  // its refill (see MasonLayoutTree.reading); save/restore to nest safely
  val wasReading = tree.reading
  tree.reading = true
  try {
    pushFrame(dfs, 0, rootNode)

    while (dfs.top >= 0) {
      val frame = popFrame(dfs)
      val treeIdx = frame.treeIdx
      val node = frame.node!!
      frame.node = null // release ref

      nv.pointTo(treeIdx)

      // Must be set together: Node.computedWidth/Height read them back as a pair.
      val sameTreeSlot = node.layoutTreeRef === tree && node.layoutTreeIndex == treeIdx
      node.layoutTreeRef = tree
      node.layoutTreeIndex = treeIdx
      if (node.type != NodeType.Element) continue
      if (node.view is Br.FakeView) continue

      val childCnt = tree.childCount[treeIdx]
      val prevChildCount = node.lastAppliedChildCount
      var pruneChildren = false
      var skippedGone = false

      (node.view as? View)?.let { view ->
        if (view == this) {
          node.overflowWidth = nv.contentWidth.toInt()
          node.overflowHeight = nv.contentHeight.toInt()
          // Root node: set padding so scroll-range clamping in
          // TwoDScrollView.scrollTo uses the correct content-box size.
          val rootPadLeft = nv.paddingLeft.toInt()
          val rootPadTop = nv.paddingTop.toInt()
          val rootPadRight = nv.paddingRight.toInt()
          val rootPadBottom = nv.paddingBottom.toInt()
          if (view is TextContainer) {
            val rootBL = nv.borderLeft.toInt()
            val rootBT = nv.borderTop.toInt()
            val rootBR = nv.borderRight.toInt()
            val rootBB = nv.borderBottom.toInt()
            val tL = rootPadLeft + rootBL
            val tT = rootPadTop + rootBT
            val tR = rootPadRight + rootBR
            val tB = rootPadBottom + rootBB
            if (view.paddingLeft != tL || view.paddingTop != tT || view.paddingRight != tR || view.paddingBottom != tB) {
              view.setPadding(tL, tT, tR, tB)
            }
          } else if (view is Scroll || view is ListView) {
            // Ensure scroll roots receive padding for correct scroll/clamp behaviour
          //  view.setPadding(rootPadLeft, rootPadTop, rootPadRight, rootPadBottom)
          }
          // Skip positioning — the root is sized by its parent.
        } else {
          if (view.isGone) {
            skippedGone = true
            return@let
          }
          if (node.detailsHidden || node.layoutParent?.detailsRole == Details.DETAILS) Details.syncVisibility(node, view)

          val nodeStyle = node.style
          val styleReady = nodeStyle.isValueInitialized

          // Content-sized text snaps outward so it keeps the width it was measured at; other boxes round both edges.
          val fx = nv.x.orZero() + frame.offsetX
          val fy = nv.y.orZero() + frame.offsetY
          val fw = nv.width.orZero()
          val fh = nv.height.orZero()
          val isText = node.isTextHost
          val outX = isText && !(styleReady && isDefiniteSizeType(nodeStyle.values.get(StyleKeys.WIDTH_TYPE)))
          val outY = isText && !(styleReady && isDefiniteSizeType(nodeStyle.values.get(StyleKeys.HEIGHT_TYPE)))
          var x = if (outX) floor(fx).toInt() else round(fx).toInt()
          var y = if (outY) floor(fy).toInt() else round(fy).toInt()

          var width = (if (outX) ceil(fx + fw) else round(fx + fw)).toInt() - x
          var height = (if (outY) ceil(fy + fh) else round(fy + fh)).toInt() - y

          // Foreign views are leaf nodes. If the first pass produced an empty
          // axis, remeasure outside Rust's lock so nested Mason children can
          // compute their intrinsic size, then invalidate Taffy's stale leaf.
          // A pending requestLayout is normally re-measured before the compute
          // (dirtyRequestedForeignLeaves); one the compute missed is caught here.
          val foreignSize = if (view !is Element) node.style.size else null
          val autoWidth = foreignSize?.width is Dimension.Auto
          val autoHeight = foreignSize?.height is Dimension.Auto
          val fallbackWidth = width <= 0 && autoWidth
          val fallbackHeight = height <= 0 && autoHeight
          // Only a request the compute did not already re-measure needs the guess below.
          val leafChanged = view !is Element && view.isLayoutRequested && !node.leafRequestDirtied
          node.leafRequestDirtied = false
          if (view !is Element && (fallbackWidth || fallbackHeight || leafChanged)) {
            val assignedWidth = width
            val assignedHeight = height
            val freeHeight = fallbackHeight || (leafChanged && autoHeight)
            view.forceLayout()
            view.measure(
              MeasureSpec.makeMeasureSpec(
                assignedWidth.coerceAtLeast(0),
                if (assignedWidth > 0) MeasureSpec.EXACTLY else MeasureSpec.UNSPECIFIED
              ),
              MeasureSpec.makeMeasureSpec(
                if (freeHeight) 0 else assignedHeight.coerceAtLeast(0),
                if (freeHeight || assignedHeight <= 0) MeasureSpec.UNSPECIFIED else MeasureSpec.EXACTLY
              )
            )
            if (fallbackWidth) width = view.measuredWidth
            // A positive Taffy height can come from flex grow or stretch.
            // Keep that frame; the intrinsic measurement still invalidates
            // cached content sizes so auto-sized parents and siblings reflow.
            if (fallbackHeight) height = view.measuredHeight
            if (width != assignedWidth || (freeHeight && view.measuredHeight != assignedHeight)) {
              node.dirty()
              this.node.computeCacheDirty = true
              this.view.requestLayout()
            }
          }

          val contentWidth = nv.contentWidth.toInt()
          val contentHeight = nv.contentHeight.toInt()
          val sameContentSize = node.overflowWidth == contentWidth && node.overflowHeight == contentHeight

          node.overflowWidth = contentWidth
          node.overflowHeight = contentHeight

          // CSS spec: overflow does **not** change the size of the element’s box.
          // visible/auto/scroll/hidden/clip all use the width/height computed by the
          // layout algorithm; only the drawing (clipping/scrolling) differs.
          // `overflowWidth`/`overflowHeight` are stored separately and used during
          // painting or when behaving as a scroll root.
          val layoutWidth = width
          val layoutHeight = height

          val position = node.style.position
          if (node.isSpecialLayoutNode) {
            node.markSpecialLayoutAncestors()
          }

          when (position) {
            Position.Fixed -> {
              val (fx2, fy2) = MasonPositioning.applyFixed(node, view, x, y)
              x = fx2; y = fy2
            }

            Position.Sticky -> {
              val (sx, sy) = MasonPositioning.captureSticky(node, view, x, y)
              x = sx; y = sy
            }

            else -> if (node.isLifted) {
              node.liftedX = x
              node.liftedY = y
              x = view.left
              y = view.top
            } else {
              MasonPositioning.clearPositioning(node, view)
            }
          }
          MasonStacking.syncOrder(node, view)

          val right = x + layoutWidth
          val bottom = y + layoutHeight

          // set padding on every view; scroll roots and other containers rely
          // on Android's padding values when performing scroll/clamp logic.
          val padLeft = nv.paddingLeft.toInt()
          val padTop = nv.paddingTop.toInt()
          val padRight = nv.paddingRight.toInt()
          val padBottom = nv.paddingBottom.toInt()
          if (view is TextContainer || view is TextArea) {
            // CSS positions content at border + padding from the view edge.
            // Android's setPadding controls where text draws, so include
            // the border width so text renders inside the border boundary.
            val bL = nv.borderLeft.toInt()
            val bT = nv.borderTop.toInt()
            val bR = nv.borderRight.toInt()
            val bB = nv.borderBottom.toInt()
            val totalLeft = padLeft + bL
            val totalTop = padTop + bT
            val totalRight = padRight + bR
            val totalBottom = padBottom + bB
            if (view.paddingLeft != totalLeft || view.paddingTop != totalTop || view.paddingRight != totalRight || view.paddingBottom != totalBottom) {
              view.setPadding(totalLeft, totalTop, totalRight, totalBottom)
            }
          } else if (view is Scroll || view is ListView) {
            // Scroll and list containers rely on Android padding for content sizing/clamping
           // view.setPadding(padLeft, padTop, padRight, padBottom)
          }

          // Skip the measure()/layout() pair when the view's frame already
          // matches the target (mirrors the setPadding() guard above); safe
          // since this function's own DFS drives child layout directly. Li
          // is excluded: its onLayout re-triggers applyLayoutFlat against
          // its own RecyclerView-backed layout tree and must always run. A
          // pending request (e.g. a Scroll that gained content) must run too, or
          // its children are never laid out and the request never clears.
          val skipMeasureAndLayout = view !is Li && !view.isLayoutRequested &&
            view.measuredWidth == layoutWidth && view.measuredHeight == layoutHeight &&
            view.left == x && view.top == y && view.right == right && view.bottom == bottom

          val isPlainContainer = view.javaClass === org.nativescript.mason.masonkit.View::class.java
          if (childCnt > 0 && canPruneCleanSubtree(
              SubtreePruneContext(
                isRoot = false,
                isPlainContainer = isPlainContainer,
                subtreeDirty = node.subtreeLayoutDirty,
                sameTreeSlot = sameTreeSlot,
                skipMeasureAndLayout = skipMeasureAndLayout,
                sameContentSize = sameContentSize,
                sameChildCount = prevChildCount == childCnt,
                hasOffset = frame.offsetX != 0f || frame.offsetY != 0f,
                hasSpecialDescendant = node.hasSpecialLayoutDescendant,
                isSpecialNode = node.isLifted || node.holdsOutOfFlow || node.detailsRole != 0 ||
                  node.detailsHidden || node.isSpecialLayoutNode,
                hasAdjacentFloat = node.layoutParent?.hasFloatedChildBesides(node) == true
              )
            )
          ) {
            pruneChildren = true
          }

          val textHost = (view.parent as? TextView)?.takeIf { it.node.isTextHost }
          if (textHost != null) {
            // An inline box inside text: its text view knows where the text left room.
            textHost.layoutInlineBox(node, view, x, y, layoutWidth, layoutHeight)
          } else if (view is Scroll) {
            // Scroll is a single-view container: position it at the box
            // dimensions (viewport) and update its content dimensions for
            // scroll-range calculations.
            val overflowX = if (styleReady) nodeStyle.values.get(StyleKeys.OVERFLOW_X) else Overflow.Visible.value
            val overflowY = if (styleReady) nodeStyle.values.get(StyleKeys.OVERFLOW_Y) else Overflow.Visible.value
            val scrollCW = when (overflowX) {
              Overflow.Clip.value, Overflow.Hidden.value -> nv.width.toInt()
              Overflow.Auto.value -> if (nv.contentWidth > nv.width) nv.contentWidth.toInt() else nv.width.toInt()
              else -> maxOf(nv.contentWidth.toInt(), nv.width.toInt())
            }
            val scrollCH = when (overflowY) {
              Overflow.Clip.value, Overflow.Hidden.value -> nv.height.toInt()
              Overflow.Auto.value -> if (nv.contentHeight > nv.height) nv.contentHeight.toInt() else nv.height.toInt()
              else -> maxOf(nv.contentHeight.toInt(), nv.height.toInt())
            }
            view.setScrollContent(scrollCW, scrollCH)

            // Enable scroll axes based on overflow style + content exceeding viewport.
            // updateScrollState() in Scroll.onLayout won't run when the Scroll's own
            // layoutTree is empty (parent owns the layout tree), so set these here.
            view.enableScrollX = overflowX == Overflow.Scroll.value ||
              (overflowX == Overflow.Auto.value && scrollCW > layoutWidth)
            // A `<scroll>` treats default `visible` overflow as `auto`, as Scroll.isAutoY does
            // for a root; HTML block elements (visibleOverflowScrolls = false) don't.
            val autoY = overflowY == Overflow.Auto.value ||
              (view.visibleOverflowScrolls && overflowY == Overflow.Visible.value)
            view.enableScrollY = overflowY == Overflow.Scroll.value ||
              (autoY && scrollCH > layoutHeight)

            if (!skipMeasureAndLayout) {
              view.measure(
                MeasureSpec.makeMeasureSpec(layoutWidth, MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(layoutHeight, MeasureSpec.EXACTLY)
              )
              view.layout(x, y, right, bottom)
            }
            view.snapAfterLayout()

          } else if (view is Input) {
            if (!skipMeasureAndLayout) {
              view.measure(
                MeasureSpec.makeMeasureSpec(
                  layoutWidth, MeasureSpec.EXACTLY
                ),
                MeasureSpec.makeMeasureSpec(
                  layoutHeight, MeasureSpec.EXACTLY
                )
              )
              view.layout(x, y, right, bottom)
            }
            // Outside the skip: padding or border can change while the frame stays the same.
            view.layoutChildInside(
              width,
              height,
              padLeft + nv.borderLeft.toInt(),
              padTop + nv.borderTop.toInt(),
              padRight + nv.borderRight.toInt(),
              padBottom + nv.borderBottom.toInt()
            )
          } else {
            if (!skipMeasureAndLayout) {
              // A plain box's onMeasure only echoes the exact spec back.
              if (isPlainContainer &&
                view.isLaidOut && !view.isLayoutRequested && view.parent is Element
              ) {
                (view as org.nativescript.mason.masonkit.View).setMeasuredSize(layoutWidth, layoutHeight)
              } else {
                view.measure(
                  MeasureSpec.makeMeasureSpec(
                    layoutWidth, MeasureSpec.EXACTLY
                  ),
                  MeasureSpec.makeMeasureSpec(
                    layoutHeight, MeasureSpec.EXACTLY
                  )
                )
              }
              view.layout(x, y, right, bottom)
            }
          }

        }
      }

      if (!skippedGone) {
        node.lastAppliedChildCount = childCnt
        node.subtreeLayoutDirty = false
      }

      if (pruneChildren) continue

      // Push children in reverse order for correct left-to-right processing.
      // Use the filtered native children list so indices align with the
      // layout.children provided by Rust (which omits nodes without native views).
      if (childCnt > 0) {
        val rawChildren = node.children
        var needsFilter = false
        for (i in rawChildren.indices) {
          if (rawChildren[i].nativePtr == 0L) {
            needsFilter = true
            break
          }
        }
        val nativeChildren =
          if (needsFilter) rawChildren.filter { it.nativePtr != 0L } else rawChildren
        val childStart = tree.childStart[treeIdx]
        for (i in (0 until childCnt).reversed()) {
          val child = nativeChildren.getOrNull(i) ?: continue
          if (child.type == NodeType.Text) continue

          if (child.layoutParent?.view is TextContainer && child.view is TextContainer) {
            val flatten =
              (child.layoutParent?.view as TextContainer).engine.shouldFlattenTextContainer(child.view as TextContainer)
            if (flatten) {
              (child.view as? View)?.measure(
                MeasureSpec.makeMeasureSpec(0, MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(0, MeasureSpec.EXACTLY)
              )
              pushOutOfFlow(dfs, tree, tree.childIndices[childStart + i], child, 0f, 0f)
              continue
            }
          }

          val childTreeIdx = tree.childIndices[childStart + i]
          pushFrame(dfs, childTreeIdx, child)
        }
      }
    }
  } finally {
    tree.reading = wasReading
    releaseDfsState()
  }
  MasonStacking.settle(rootNode)
  MasonSpace.settle()
}

// Dimension types 1 (points), 2 (percent), and 10 (calc) are definite; 0 is auto, the rest are keywords.
internal fun isDefiniteSizeType(type: Byte): Boolean =
  type == Dimension.Kind.Points.value || type == Dimension.Kind.Percent.value || type == StyleKeys.CALC_TYPE

// Only fixed Points dimensions guarantee text edits cannot depend on or alter ancestor sizing.
@JvmOverloads
internal fun isFixedSizeTextBox(
  widthType: Byte,
  heightType: Byte,
  hasParentTextHost: Boolean,
  hasInlineBoxChildren: Boolean = false
): Boolean =
  !hasParentTextHost &&
    !hasInlineBoxChildren &&
    widthType == Dimension.Kind.Points.value &&
    heightType == Dimension.Kind.Points.value

internal data class SubtreePruneContext(
  val isRoot: Boolean = false,
  val isPlainContainer: Boolean = true,
  val subtreeDirty: Boolean = false,
  val sameTreeSlot: Boolean = true,
  val skipMeasureAndLayout: Boolean = true,
  val sameContentSize: Boolean = true,
  val sameChildCount: Boolean = true,
  val hasOffset: Boolean = false,
  val hasSpecialDescendant: Boolean = false,
  val isSpecialNode: Boolean = false,
  val hasAdjacentFloat: Boolean = false
) {
  fun canPrune(): Boolean =
    !isRoot && isPlainContainer && !subtreeDirty && sameTreeSlot &&
      skipMeasureAndLayout && sameContentSize && sameChildCount &&
      !hasOffset && !hasSpecialDescendant && !isSpecialNode && !hasAdjacentFloat
}

internal fun isSpecialLayoutPosition(position: Position): Boolean =
  position == Position.Absolute || position == Position.Fixed || position == Position.Sticky

internal fun canPruneCleanSubtree(ctx: SubtreePruneContext): Boolean = ctx.canPrune()
