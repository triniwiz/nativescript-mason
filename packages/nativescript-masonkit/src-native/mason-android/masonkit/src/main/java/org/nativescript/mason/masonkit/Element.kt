package org.nativescript.mason.masonkit

import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.SizeF
import android.view.View
import android.view.View.MeasureSpec
import android.view.ViewGroup
import androidx.core.view.isGone
import org.nativescript.mason.masonkit.enums.BoxSizing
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
          target = this@Element
        }
      )
    }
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
    if (!node.computeCacheDirty && node.layoutTree.nodeCount > 0) {
      return node.layoutTree
    }
    val tree = node.layoutTree
    val sinceEpoch =
      if (tree.isDeltaTree && tree.nodeCount > 0 && !tree.pendingFullApply) tree.lastExportedEpoch else 0L
    if (tree.deltaNodeIds.isEmpty()) {
      tree.ensureDeltaCapacity(256)
    }
    var required = NativeHelpers.nativeNodeLayoutDeltaInto(
      node.mason.nativePtr,
      node.nativePtr,
      sinceEpoch,
      tree.deltaNodeIds,
      tree.exportBuffer,
      tree.deltaMeta
    )
    if (required > tree.deltaNodeIds.size || required * 22 > tree.exportBuffer.size) {
      tree.ensureDeltaCapacity(required + required / 4)
      required = NativeHelpers.nativeNodeLayoutDeltaInto(
        node.mason.nativePtr,
        node.nativePtr,
        sinceEpoch,
        tree.deltaNodeIds,
        tree.exportBuffer,
        tree.deltaMeta
      )
    }
    if (required < 0 || required > tree.deltaNodeIds.size) {
      return MasonLayoutTree.empty
    }
    val fullReset = sinceEpoch == 0L || tree.deltaMeta[1] != 0L
    if (!tree.applyDelta(required, fullReset)) {
      // another applyLayoutFlat DFS is mid-walk on this tree; keep it dirty
      // and schedule a follow-up instead of trusting this skipped refill
      node.computeCacheDirty = true
      invalidateLayout()
    } else {
      tree.lastExportedEpoch = tree.deltaMeta[0]
    }
    return tree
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
      val tree = node.layoutTree
      val sinceEpoch =
        if (tree.isDeltaTree && tree.nodeCount > 0 && !tree.pendingFullApply) tree.lastExportedEpoch else 0L
      if (tree.deltaNodeIds.isEmpty()) {
        tree.ensureDeltaCapacity(256)
      }
      var required = NativeHelpers.nativeNodeComputeAndLayoutDeltaInto(
        mason.nativePtr,
        node.nativePtr,
        sinceEpoch,
        tree.deltaNodeIds,
        tree.exportBuffer,
        tree.deltaMeta
      )
      if (required > tree.deltaNodeIds.size || required * 22 > tree.exportBuffer.size) {
        tree.ensureDeltaCapacity(required + required / 4)
        required = NativeHelpers.nativeNodeLayoutDeltaInto(
          mason.nativePtr,
          node.nativePtr,
          sinceEpoch,
          tree.deltaNodeIds,
          tree.exportBuffer,
          tree.deltaMeta
        )
      }
      if (required < 0 || required > tree.deltaNodeIds.size) {
        return MasonLayoutTree.empty
      }
      applied = tree.applyDelta(required, fullReset = sinceEpoch == 0L || tree.deltaMeta[1] != 0L)
      if (applied) {
        tree.lastExportedEpoch = tree.deltaMeta[0]
      }
    } finally {
      mason.endCompute()
      node.computeCache = SizeF(-1f, -1f)
      node.computeCacheDirty = !applied // compute just ran — cache is clean, unless the refill was skipped (see MasonLayoutTree.reading)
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
      val sinceEpoch =
        if (tree.isDeltaTree && tree.nodeCount > 0 && !tree.pendingFullApply) tree.lastExportedEpoch else 0L
      if (tree.deltaNodeIds.isEmpty()) {
        tree.ensureDeltaCapacity(256)
      }
      var required = NativeHelpers.nativeNodeComputeWithSizeAndLayoutDeltaInto(
        mason.nativePtr,
        node.nativePtr,
        width,
        height,
        sinceEpoch,
        tree.deltaNodeIds,
        tree.exportBuffer,
        tree.deltaMeta
      )
      if (required > tree.deltaNodeIds.size || required * 22 > tree.exportBuffer.size) {
        tree.ensureDeltaCapacity(required + required / 4)
        required = NativeHelpers.nativeNodeLayoutDeltaInto(
          mason.nativePtr,
          node.nativePtr,
          sinceEpoch,
          tree.deltaNodeIds,
          tree.exportBuffer,
          tree.deltaMeta
        )
      }
      if (required < 0 || required > tree.deltaNodeIds.size) {
        return MasonLayoutTree.empty
      }
      applied = tree.applyDelta(required, fullReset = sinceEpoch == 0L || tree.deltaMeta[1] != 0L)
      if (applied) {
        tree.lastExportedEpoch = tree.deltaMeta[0]
      }
    } finally {
      mason.endCompute()
      node.computeCache = SizeF(width, height)
      // clean unless the refill was skipped (see MasonLayoutTree.reading)
      node.computeCacheDirty = !applied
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
      var boxing = BoxSizing.BorderBox
      if (node.style.isValueInitialized) {
        boxing = node.style.boxSizing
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
      val contentWidth = if (boxing == BoxSizing.BorderBox) {
        layout.width.toInt()
      } else {
        layout.contentSize.width.toInt()
      }

      val contentHeight = if (boxing == BoxSizing.BorderBox) {
        layout.height.toInt()
      } else {
        layout.contentSize.height.toInt()
      }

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
  var node: Node? = null
  var ancestorMoved = false
  var ancestorRequested = false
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

private fun pushFrame(
  state: LayoutDfsState,
  treeIdx: Int,
  node: Node,
  ancestorMoved: Boolean = false,
  ancestorRequested: Boolean = false
) {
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
  frame.ancestorMoved = ancestorMoved
  frame.ancestorRequested = ancestorRequested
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

  val isDelta = tree.isDeltaTree
  if (isDelta && !tree.pendingFullApply) {
    if (!rootNode.needsLayoutApply && !rootNode.hasPendingLayoutApply &&
      !rootNode.hasLiDescendant && (rootNode.view as? ViewGroup)?.isLayoutRequested != true
    ) {
      return
    }
    applyLayoutDelta(rootNode, tree)
    return
  }

  tree.pendingFullApply = false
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

      if (isDelta) {
        val prevTree = node.layoutTreeRef
        if (prevTree !== tree && prevTree.isDeltaTree && prevTree.lastExportedEpoch != 0L) {
          prevTree.lastExportedEpoch = 0L
        }
        node.needsLayoutApply = false
        node.hasPendingLayoutApply = false
      }

      // Must be set together: Node.computedWidth/Height read them back as a pair.
      node.layoutTreeRef = tree
      node.layoutTreeIndex = treeIdx
      if (node.type != NodeType.Element) continue
      if (node.view is Br.FakeView) continue

      applySingleNodeLayout(node, nv, trackMoved = false)

      // Push children in reverse order for correct left-to-right processing.
      // Use the filtered native children list so indices align with the
      // layout.children provided by Rust (which omits nodes without native views).
      val childCnt = tree.childCount[treeIdx]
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
        val parentText = node.view as? TextContainer
        for (i in childCnt - 1 downTo 0) {
          val child = nativeChildren.getOrNull(i) ?: continue
          val childTreeIdx = tree.childIndices[childStart + i]
          if (child.type == NodeType.Text) {
            child.layoutTreeRef = tree
            child.layoutTreeIndex = childTreeIdx
            if (isDelta) {
              child.needsLayoutApply = false
              child.hasPendingLayoutApply = false
            }
            continue
          }

          if (parentText != null && child.view is TextContainer) {
            if (parentText.engine.shouldFlattenTextContainer(child.view as TextContainer)) {
              child.layoutTreeRef = tree
              child.layoutTreeIndex = childTreeIdx
              if (isDelta) {
                child.needsLayoutApply = false
                child.hasPendingLayoutApply = false
              }
              (child.view as? View)?.measure(
                MeasureSpec.makeMeasureSpec(0, MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(0, MeasureSpec.EXACTLY)
              )
              continue
            }
          }

          pushFrame(dfs, childTreeIdx, child)
        }
      }
    }
  } finally {
    tree.reading = wasReading
    releaseDfsState()
  }
}

private fun Element.applyLayoutDelta(rootNode: Node, tree: MasonLayoutTree) {
  val nv = tree.cursor
  val dfs = acquireDfsState()
  val wasReading = tree.reading
  tree.reading = true
  try {
    pushFrame(dfs, rootNode.layoutTreeIndex, rootNode, false, false)

    while (dfs.top >= 0) {
      val frame = popFrame(dfs)
      val node = frame.node!!
      val ancestorMoved = frame.ancestorMoved
      val ancestorRequested = frame.ancestorRequested
      frame.node = null // release ref

      val selfDirty = node.needsLayoutApply
      val childrenDirty = node.hasPendingLayoutApply
      node.needsLayoutApply = false
      node.hasPendingLayoutApply = false

      if (node.type != NodeType.Element) continue
      if (node.view is Br.FakeView) continue

      val v = node.view as? View
      // Snapshot isLayoutRequested BEFORE applySingleNodeLayout, because
      // view.measure()/view.layout() clears PFLAG_FORCE_LAYOUT on intermediate ViewGroups.
      val wasLayoutRequested = v != null && v.isLayoutRequested
      val shouldApplySelf = selfDirty ||
        (ancestorMoved && node.isFixedOrSticky) ||
        wasLayoutRequested ||
        v is Li

      var moved = false
      if (shouldApplySelf) {
        val nodeTree = node.layoutTreeRef
        val idx = node.layoutTreeIndex
        if (nodeTree === tree && idx in 0 until tree.nodeCount) {
          nv.pointTo(idx)
          moved = applySingleNodeLayout(node, nv, trackMoved = node.hasFixedOrStickyDescendant)
        } else if (idx in 0 until nodeTree.nodeCount) {
          val altNv = nodeTree.cursor
          altNv.pointTo(idx)
          moved = applySingleNodeLayout(node, altNv, trackMoved = node.hasFixedOrStickyDescendant)
        }
      }

      val passMoved = ancestorMoved || moved
      val passRequested = (v is ViewGroup && wasLayoutRequested) || (v == null && ancestorRequested)
      if (!childrenDirty && !(passMoved && node.hasFixedOrStickyDescendant) &&
        !node.hasLiDescendant && !passRequested
      ) {
        continue
      }

      val rawChildren = node.children
      val parentText = (node.view as? TextContainer)
      for (i in rawChildren.size - 1 downTo 0) {
        val child = rawChildren[i]
        if (child.nativePtr == 0L || child.type == NodeType.Text) continue

        if (parentText != null && child.view is TextContainer) {
          if (parentText.engine.shouldFlattenTextContainer(child.view as TextContainer)) {
            if (child.needsLayoutApply || child.hasPendingLayoutApply || (child.view as? View)?.isLayoutRequested == true) {
              child.needsLayoutApply = false
              child.hasPendingLayoutApply = false
              (child.view as? View)?.measure(
                MeasureSpec.makeMeasureSpec(0, MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(0, MeasureSpec.EXACTLY)
              )
            }
            continue
          }
        }

        var visitChild = child.needsLayoutApply || child.hasPendingLayoutApply ||
          (passMoved && (child.hasFixedOrStickyDescendant || child.isFixedOrSticky)) ||
          child.hasLiDescendant
        if (!visitChild) {
          val childView = child.view as? View
          visitChild = if (childView != null) {
            childView.isLayoutRequested || childView is Li
          } else {
            // Anonymous / viewless wrapper node under a layout-requested ViewGroup:
            // descend so foreign leaves underneath it can be visited.
            passRequested
          }
        }
        if (!visitChild) continue

        pushFrame(dfs, child.layoutTreeIndex, child, passMoved, passRequested)
      }
    }
  } finally {
    tree.reading = wasReading
    releaseDfsState()
  }
}

/** Applies [nv]'s geometry to [node]'s view. Returns true if [trackMoved] is true and the view's frame changed. */
private fun Element.applySingleNodeLayout(node: Node, nv: MasonNodeView, trackMoved: Boolean): Boolean {
  val view = node.view as? View ?: return false
  if (view == this) {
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
    }
    // Skip positioning — the root is sized by its parent.
    return false
  }

  if (view.isGone) return false
  if (node.detailsHidden || node.layoutParent?.detailsRole == Details.DETAILS) Details.syncVisibility(node, view)

  val oldLeft = if (trackMoved) view.left else 0
  val oldTop = if (trackMoved) view.top else 0
  val oldRight = if (trackMoved) view.right else 0
  val oldBottom = if (trackMoved) view.bottom else 0

  val nodeStyle = node.style
  val styleReady = nodeStyle.isValueInitialized
  val boxing = if (styleReady) nodeStyle.values.get(StyleKeys.BOX_SIZING) else BoxSizing.BorderBox.value

  // Content-sized text snaps outward so it keeps the width it was measured at; other boxes round both edges.
  val fx = nv.x.orZero()
  val fy = nv.y.orZero()
  val fw = nv.width.orZero()
  val fh = nv.height.orZero()
  val isText = view is TextContainer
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

  val contentWidth = if (boxing == BoxSizing.BorderBox.value) {
    nv.width.toInt()
  } else {
    nv.contentWidth.toInt()
  }

  val contentHeight = if (boxing == BoxSizing.BorderBox.value) {
    nv.height.toInt()
  } else {
    nv.contentHeight.toInt()
  }

  node.overflowWidth = contentWidth
  node.overflowHeight = contentHeight

  val layoutWidth = width
  val layoutHeight = height

  when (node.style.position) {
    Position.Fixed -> {
      val (fx2, fy2) = MasonPositioning.applyFixed(node, view, x, y)
      x = fx2; y = fy2
    }

    Position.Sticky -> {
      val (sx, sy) = MasonPositioning.captureSticky(node, view, x, y, layoutWidth, layoutHeight)
      x = sx; y = sy
    }

    else -> MasonPositioning.clearPositioning(node, view)
  }

  val right = x + layoutWidth
  val bottom = y + layoutHeight

  val padLeft = nv.paddingLeft.toInt()
  val padTop = nv.paddingTop.toInt()
  val padRight = nv.paddingRight.toInt()
  val padBottom = nv.paddingBottom.toInt()
  if (view is TextContainer || view is TextArea) {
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
  }

  val skipMeasureAndLayout = view !is Li && !view.isLayoutRequested &&
    view.measuredWidth == layoutWidth && view.measuredHeight == layoutHeight &&
    view.left == x && view.top == y && view.right == right && view.bottom == bottom

  val textHost = view.parent as? TextView
  if (textHost != null) {
    textHost.layoutInlineBox(node, view, x, y, layoutWidth, layoutHeight)
  } else if (view is Scroll) {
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

    view.enableScrollX = overflowX == Overflow.Scroll.value ||
      (overflowX == Overflow.Auto.value && scrollCW > layoutWidth)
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
      if (view.javaClass === org.nativescript.mason.masonkit.View::class.java &&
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

  return trackMoved && (view.left != oldLeft || view.top != oldTop || view.right != oldRight || view.bottom != oldBottom)
}

// Dimension types 1 (points) and 2 (percent) are definite; 0 is auto, the rest are keywords.
private fun isDefiniteSizeType(type: Byte): Boolean =
  type == 1.toByte() || type == 2.toByte() || type == StyleKeys.CALC_TYPE
