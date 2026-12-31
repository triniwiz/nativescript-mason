package org.nativescript.mason.masonkit


import android.util.SizeF
import android.view.View
import android.view.View.MeasureSpec
import android.view.ViewGroup
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.Position
import org.nativescript.mason.masonkit.enums.TextType
import java.lang.ref.WeakReference
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Collections
import java.util.WeakHashMap
import org.nativescript.mason.masonkit.input.TextInputOwner

object NodeStateKeys {
  const val IS_NODE_DIRTY = 0
  const val IS_VIRTUAL = 1
  const val IS_MUTABLE = 2

  // two bytes reserved for pseudo state bitmask (u16)
  const val PSEUDO_FLAGS_INDEX = 3
  // 1 while a closed <details> hides the node.
  const val IS_HIDDEN = 5
  // f32: an inline-level box's baseline from its bottom edge, set by mason-core with its line.
  const val BASELINE = 8
  const val NODE_STATE_BUFFER_SIZE = 12
}

enum class PseudoState(val mask: Int) {
  DEFAULT(0),
  HOVER(1),         // 1 << 0
  ACTIVE(2),        // 1 << 1
  FOCUS(4),         // 1 << 2
  FOCUS_WITHIN(8),  // 1 << 3
  FOCUS_VISIBLE(16),// 1 << 4
  DISABLED(64),     // 1 << 6
  CHECKED(128);     // 1 << 7
}


private val WHITESPACE_RUN = Regex("\\s+")
private val UNSET_COMPUTE_CACHE = SizeF(Float.MIN_VALUE, Float.MIN_VALUE)

internal const val DISABLED_ALPHA = 0.4f

open class Node internal constructor(
  internal val mason: Mason, internal var nativePtr: Long, nodeType: NodeType = NodeType.Element
) : NativeObject {
  /**
   * The markup last assigned through [Element.innerHTML], so the getter can
   * return it. Serialising the live tree back to HTML is a separate concern.
   */
  internal var assignedInnerHTML: String = ""

  /**
   * Attributes carried over from parsed HTML (`class`, `id`, `href`, `alt`,
   * `title`). These are recorded, not acted on by the cascade: a node built by
   * the HTML parser is a native view with a mason node, not a NativeScript
   * ViewBase, so NativeScript's selector engine never sees it. Keeping them lets
   * an app find and style a parsed subtree itself.
   */
  private var mHtmlAttributes: MutableMap<String, String>? = null
  val htmlAttributes: MutableMap<String, String>
    get() = mHtmlAttributes ?: mutableMapOf<String, String>().also { mHtmlAttributes = it }


  internal var computeCacheDirty = false

  /** A compute ran since [layoutTree] was last read. */
  internal var layoutStale = false
  // A foreign leaf's pending requestLayout was handed to Taffy before the compute.
  internal var leafRequestDirtied = false
  internal var nestedComputePending = false
  internal var nestedComputeWidth = 0f
  internal var nestedComputeHeight = 0f
  internal var computeScheduled = false
  internal var lastRootWidthArg = Float.MIN_VALUE
  internal var lastRootHeightArg = Float.MIN_VALUE
  internal var hasNativeClickDispatch = false
  // Where the finger lifted, until the click it makes has been sent.
  internal var tapX = Float.NaN
  internal var tapY = Float.NaN
  // Set when a "scroll"/"scrollend" listener is added; until then scrolling queues no events.
  internal var listensForScroll = false
  // <details>/<summary> (see Details): 0 none, 1 details, 2 summary.
  internal var detailsRole = 0
  internal var detailsOpen = false
  // Whether Details last hid this node's view, and the visibility it had before.
  internal var detailsHidden = false
  internal var visibilityBeforeDetails = android.view.View.VISIBLE
  internal var isPlaceholder = false
  internal var isImage = false

  /**
   * CSS `touch-action` as TouchAction flags. Scroll views only start a drag
   * along an axis every element from the touched one up to them allows.
   */
  @JvmField
  var touchAction: Int = TouchAction.AUTO

  /** CSS `pointer-events` as a [PointerEvents] value; `none` makes the element itself untappable. */
  @JvmField
  var pointerEvents: Int = PointerEvents.AUTO

  /** CSS `user-select` as a [UserSelect] value. */
  var userSelect: Int = UserSelect.AUTO
    set(value) {
      field = value
      TextSelection.userSelectChanged()
    }

  /** A click on a table row or column is the cell's, or the table's between the cells. */
  internal val takesPointer: Boolean
    get() = pointerEvents != PointerEvents.NONE && !style.isContents && !style.isTableTrack

  /** The nearest ancestor with a box: `display: contents` elements have none. */
  internal val boxParent: Node?
    get() {
      var node = layoutParent ?: parent
      while (node != null && node.style.isContents) node = node.layoutParent ?: node.parent
      return node
    }


  // Sticky (only ever set true, never cleared) hint that this node's own
  // view is a TextContainer or some descendant's is, maintained by
  // appendChild. Lets invalidateDescendantTextViews skip walking subtrees
  // that contain no text at all, instead of unconditionally recursing into
  // every child on every text-style write.
  internal var hasTextDescendant = false

  // True when this node or any descendant needs applyLayoutFlat traversal.
  // Propagated upward on dirty/attach/detach and cleared as applyLayoutFlat visits nodes.
  internal var subtreeLayoutDirty = true

  // Sticky hint that a descendant uses special layout hooks (Li, Fixed, Sticky) and must not be pruned.
  internal var hasSpecialLayoutDescendant = false

  // Native child count observed on the last applyLayoutFlat visit.
  internal var lastAppliedChildCount = -1

  internal fun markSubtreeDirty() {
    var cur: Node? = this
    while (cur != null && !cur.subtreeLayoutDirty) {
      cur.subtreeLayoutDirty = true
      cur = cur.layoutParent ?: cur.parent
    }
  }

  internal val isSpecialLayoutNode: Boolean
    get() = view is Li || (this !is TextNode && view !is Br.FakeView &&
      style.isValueInitialized && isSpecialLayoutPosition(style.position))

  internal fun markSpecialLayoutAncestors() {
    var cur: Node? = layoutParent ?: parent
    while (cur != null && !cur.hasSpecialLayoutDescendant) {
      cur.hasSpecialLayoutDescendant = true
      cur = cur.layoutParent ?: cur.parent
    }
  }

  internal var everParentOfCheckedText = false

  internal var lastTextAttachParent: Node? = null
  internal var detachTextEpoch = -1
  var computeCache: SizeF = UNSET_COMPUTE_CACHE
    set(value) {
      computeCacheDirty = true
      field = if (isImage && value.width == -1f && value.height == -1f) {
        UNSET_COMPUTE_CACHE
      } else {
        value
      }
    }

  internal fun computeStale(width: Float, height: Float): Boolean {
    return computeCacheDirty || layoutTree.nodeCount == 0 ||
      computeCache.width != width || computeCache.height != height
  }

  // Flat layout tree this node owns — only ever filled with real data when
  // THIS node drives its own layout pass (a root Element, or a self-computing
  // View/Scroll/Li applying its own subtree). Most nodes never do that.
  internal val layoutTree = MasonLayoutTree()

  // Where this node's geometry actually landed; `nv()` reads through this
  // pair rather than `layoutTree` directly, since a descendant's own
  // `layoutTree` may stay unset. Set together by applyLayoutFlat's DFS.
  internal var layoutTreeRef: MasonLayoutTree = layoutTree
  internal var layoutTreeIndex: Int = 0

  // Helper to ensure the shared cursor points at this node's index before reads.
  private fun nv() = layoutTreeRef.cursor.apply { pointTo(layoutTreeIndex) }

  val computedX get() = nv().x
  val computedY get() = nv().y
  val computedWidth get() = nv().width
  val computedHeight get() = nv().height

  val computedBorderTop get() = nv().borderTop
  val computedBorderRight get() = nv().borderRight
  val computedBorderBottom get() = nv().borderBottom
  val computedBorderLeft get() = nv().borderLeft

  val computedMarginTop get() = nv().marginTop
  val computedMarginRight get() = nv().marginRight
  val computedMarginBottom get() = nv().marginBottom
  val computedMarginLeft get() = nv().marginLeft

  val computedPaddingTop get() = nv().paddingTop
  val computedPaddingRight get() = nv().paddingRight
  val computedPaddingBottom get() = nv().paddingBottom
  val computedPaddingLeft get() = nv().paddingLeft

  val computedContentWidth get() = nv().contentWidth
  val computedContentHeight get() = nv().contentHeight

  val computedScrollbarWidth get() = nv().scrollbarWidth
  val computedScrollbarHeight get() = nv().scrollbarHeight

  val computedOrder get() = nv().order

  val computedHasChildren get() = nv().hasChildren

  val computedChildNodeCount get() = nv().childNodeCount

  val computedSizeIsEmpty get() = nv().sizeIsEmpty

  /**
   * Safe accessor for a node's computed content width. Prefer the layout
   * reported content width, fall back to cached/writeback values and
   * finally the computeCache. Designed to avoid throwing in test helpers.
   */
  fun computedWidthSafe(): Float {
    val w = computedContentWidth
    if (w > 0f && w.isFinite()) return w
    if (cachedWidth > 0f && cachedWidth.isFinite()) return cachedWidth
    if (
      !computeCache.width.isNaN()
      && computeCache.width != Float.MIN_VALUE
      && computeCache.width > 0f
      && computeCache.width.isFinite()
    ) {
      return computeCache.width
    }
    return computedWidth
  }

  // Compatibility accessor: derive a recursive `Layout` representation
  // from the current `layoutTreeRef` at `layoutTreeIndex`. This avoids
  // storing a separate `computedLayout` snapshot while preserving the
  // legacy read API used by tests and callers.
  val computedLayout: Layout
    get() {
      if (layoutTreeRef.nodeCount == 0) return Layout.empty
      return Layout.fromMasonTree(layoutTreeRef, layoutTreeIndex)
    }

  val computedPaddingIsEmpty get() = nv().paddingIsEmpty

  val computedMarginIsEmpty get() = nv().marginIsEmpty

  val computedBorderIsEmpty get() = nv().borderIsEmpty


  // cache overflow size
  internal var overflowWidth = 0
  internal var overflowHeight = 0
  internal var knownWidth: Float? = null
  internal var knownHeight: Float? = null
  internal var availableWidth: Float? = null
  internal var availableHeight: Float? = null
  internal var document: Document? = null
  internal var cachedWidth: Float = 0f
  internal var cachedHeight: Float = 0f

  // position: fixed / sticky state — see MasonPositioning.kt.
  internal var fixedOriginalParent: ViewGroup? = null
  internal var fixedFollowsParent: android.view.View.OnAttachStateChangeListener? = null
  // Drawn in the element it stacks in, see MasonStacking.kt; its parent put it at liftedX, liftedY.
  internal var isLifted = false
  internal var liftedX = 0
  internal var liftedY = 0
  internal var paintOrder = 0L

  internal var blendMode = 0

  // See MasonSpace.kt.
  internal var space: Space? = null
  internal var touchedInSpace: android.view.View? = null

  // CSS opacity, and what the parent fades the element in when the platform would clip it.
  internal var opacity = 1f
  internal var fadeBounds: android.graphics.RectF? = null
  internal var isFading = false
  internal val fade: Float? get() = if (fadeBounds != null && opacity > 0f && !isFading) opacity else null

  // A stacking context with a blended box somewhere inside.
  internal var isolatesBlending = false
  internal var stickyLocalX: Int = 0
  internal var stickyLocalY: Int = 0
  internal var stickyNaturalX: Int = 0
  internal var stickyNaturalY: Int = 0
  internal var stickyScrollHost: Scroll? = null
  internal var isStickyEngaged: Boolean = false
  internal open var layoutParent: Node? = null
  private var dirtyMarkedEpoch = mason.computeEpoch

  open var parent: Node?
    internal set(value) {
      dirtyMarkedEpoch = -1
      val oldParent = layoutParent
      layoutParent = value
      oldParent?.markSubtreeDirty()
      markSubtreeDirty()
      if (value == null) {
        detachTextEpoch = textInvalidationEpoch
      }
      // Every insertion path (appendChild, replaceChildAt, insertChildBefore/
      // After, addChildAt, ...) assigns `parent` to attach a node somewhere in
      // the tree, so hooking it here — rather than each call site — is the one
      // place that reliably keeps `hasTextDescendant` in sync no matter how a
      // text-bearing node got attached.
      if (value != null) {
        value.markSubtreeDirty()
        if (view is TextContainer || view is TextInputOwner || hasTextDescendant) {
          markHasTextDescendant(value)
        }
        if (hasSpecialLayoutDescendant || isSpecialLayoutNode) {
          markSpecialLayoutAncestors()
        }
      }
    }
    get() {
      var p = layoutParent
      while (p?.isAnonymous == true) {
        p = p.parent
      }
      return p
    }

  override fun nativePtr(): Long {
    return nativePtr
  }

  private var hasObjectId = false

  override fun hasObjectId(): Boolean {
    return hasObjectId
  }

  private var objectIdValue = 0
  internal val objectId: Int
    get() {
      if (!hasObjectId) {
        hasObjectId = true
        objectIdValue = ObjectManager.shared.add(WeakReference(this))
      }
      return objectIdValue
    }

  override fun objectId(): Int {
    return objectId
  }

  override val objectType: NativeObjectType
    get() = NativeObjectType.Node

  internal var mIsTracked: Boolean = false
  override val isTracked: Boolean
    get() {
      return mIsTracked
    }

  override fun setTracked(value: Boolean) {
    mIsTracked = value
  }

  internal var isAnonymous = false

  // Degrees an inline box is turned to follow vertical text, on top of its own transform.
  internal var inlineTurn = 0f

  var onNodeAttached: (() -> Unit)? = null
  var onNodeDetached: (() -> Unit)? = null

  val parentNode: Node?
    get() {
      return parent
    }

  val parentElement: Element?
    get() {
      return parent?.let {
        if (it.type == NodeType.Element) {
          return it.view as Element?
        }
        null
      }
    }

  fun setComputedSize(width: Float, height: Float) {
    cachedWidth = width
    cachedHeight = height

    // Update compute cache so `invalidateLayout()` can observe the new size
    // immediately and avoid scheduling further native computes for max-content.
    computeCache = SizeF(width, height)
    computeCacheDirty = false
  }

  internal fun setDefaultMeasureFunction() {
    setMeasureFunction(measureFunc)
  }

  internal val isDirty: Boolean
    get() {
      if (!style.isValueInitialized) {
        return true
      }
      return stateValue.get(NodeStateKeys.IS_NODE_DIRTY) > 0
    }

  internal class MeasureSlot {
    @Volatile
    var id = -1
  }

  internal val measureSlot = MeasureSlot()

  internal var measureFuncImpl: MeasureFuncImpl? = null
    set(value) {
      val old = field
      field = value
      measureSlot.id = value?.objectId ?: -1
      if (old != null && old !== value) {
        old.release()
      }
    }

  internal var measureFunc: MeasureFunc = object : MeasureFunc {
    override fun measure(
      knownWidth: Float, knownHeight: Float,
      availableWidth: Float, availableHeight: Float
    ): Long {
      val view = this@Node.view as? View
      if (knownWidth > -1f && knownHeight > -1f) {
        return MeasureOutput.make(knownWidth, knownHeight)
      }
      if (view !is Element) {
        var width = 0
        var height = 0
        val layoutParams = view?.layoutParams
        val widthSpec = if (knownWidth > -1f) {
          width = knownWidth.toInt()
          MeasureSpec.EXACTLY
        } else {
          if (layoutParams != null) {
            val paramsWidth = layoutParams.width
            when (paramsWidth) {
              ViewGroup.LayoutParams.MATCH_PARENT -> {
                if (availableWidth <= 0) {
                  width = Int.MAX_VALUE
                  MeasureSpec.UNSPECIFIED
                } else {
                  width = availableWidth.toInt()
                  MeasureSpec.AT_MOST
                }
              }

              ViewGroup.LayoutParams.WRAP_CONTENT -> {
                MeasureSpec.UNSPECIFIED
              }

              else -> {
                if (paramsWidth >= 0) {
                  width = paramsWidth
                }
                MeasureSpec.EXACTLY
              }
            }
          } else {
            width = Int.MAX_VALUE
            MeasureSpec.UNSPECIFIED
          }
        }


        val heightSpec = if (knownHeight > -1f) {
          height = knownHeight.toInt()
          MeasureSpec.EXACTLY
        } else {
          if (layoutParams != null) {
            val paramsheight = layoutParams.height
            when (paramsheight) {
              ViewGroup.LayoutParams.MATCH_PARENT -> {
                if (availableHeight <= 0) {
                  height = Int.MAX_VALUE
                  MeasureSpec.UNSPECIFIED
                } else {
                  height = availableHeight.toInt()
                  MeasureSpec.AT_MOST
                }
              }

              ViewGroup.LayoutParams.WRAP_CONTENT -> {
                MeasureSpec.UNSPECIFIED
              }

              else -> {
                if (paramsheight >= 0) {
                  height = paramsheight
                }
                MeasureSpec.EXACTLY
              }
            }
          } else {
            height = Int.MAX_VALUE
            MeasureSpec.UNSPECIFIED
          }
        }


        view?.measure(
          MeasureSpec.makeMeasureSpec(
            width, widthSpec
          ), MeasureSpec.makeMeasureSpec(
            height, heightSpec
          )
        )
      }

      val width = knownWidth.takeIf { it > 0 } ?: view?.measuredWidth?.toFloat() ?: 0f

      val height = knownHeight.takeIf { it > 0 } ?: view?.measuredHeight?.toFloat() ?: 0f

      return MeasureOutput.make(width, height)
    }
  }

  var type: NodeType = nodeType
    internal set(value) {
      field = value
      Style.writeEpoch++
    }

  var view: Any? = null

  internal val children = ChildList(4)
  internal val style = Style(this)

  internal val isFloated: Boolean
    get() = type == NodeType.Element && style.isValueInitialized &&
      style.float != org.nativescript.mason.masonkit.enums.Float.None

  // Floated children as of the last scan; rescanned when the list or any style changes.
  private var floatScanChildren = -1
  private var floatScanStyles = -1L
  private var floatedChildren = 0
  private var firstFloatedChild: Node? = null

  /** Whether a child other than [except] is floated. */
  internal fun hasFloatedChildBesides(except: Node): Boolean {
    val styles = Style.writeEpoch
    if (floatScanChildren != children.version || floatScanStyles != styles) {
      var count = 0
      var first: Node? = null
      for (child in children) {
        if (child.isFloated) {
          if (count == 0) first = child
          count++
        }
      }
      floatedChildren = count
      firstFloatedChild = first
      floatScanChildren = children.version
      floatScanStyles = styles
    }
    return floatedChildren > 1 || (floatedChildren == 1 && firstFloatedChild !== except)
  }

  internal var suppressChildOps = 0
  internal inline fun <T> suppressChildOperations(block: () -> T): T {
    suppressChildOps++
    try {
      return block()
    } finally {
      suppressChildOps--
    }
  }

  internal fun getOrCreateAnonymousTextContainer(
    append: Boolean = true, checkLast: Boolean = true
  ): Node {
    // Check if last child is an anonymous text container
    val lastChild = children.lastOrNull()
    if (checkLast && lastChild?.isAnonymous == true && lastChild.view is TextContainer) {
      return lastChild
    }

    // Create new anonymous container
    val textView = mason.createTextView(
      (view as? View)?.context ?: throw IllegalStateException("View context required"),
      TextType.Span,
      true
    )

    if (append) {
      // Add container to this node
      children.add(textView.node)

      textView.node.parent = this

      suppressChildOperations {
        (view as? ViewGroup)?.addView(textView)
      }

      // Add to native layout tree
      if (textView.node.nativePtr != 0L) {
        NativeHelpers.nativeNodeAddChild(mason.nativePtr, nativePtr, textView.node.nativePtr)
      }

    }

    return textView.node
  }

  internal fun getOrCreateAnonymousInlineContainer(
    append: Boolean = true, checkLast: Boolean = true
  ): Node {
    // Check if last child is an anonymous inline container
    val lastChild = children.lastOrNull()
    if (checkLast && lastChild?.isAnonymous == true && lastChild.view == null) {
      return lastChild
    }

    // Create new anonymous container
    val container = mason.createNode(
      null, true
    )

    if (append) {
      // Add container to this node
      children.add(container)

      container.parent = this

      // Add to native layout tree
      NativeHelpers.nativeNodeAddChild(mason.nativePtr, nativePtr, container.nativePtr)
    }

    return container
  }


  // CSS inline formatting. In a block container, consecutive inline-level children (text,
  // inline elements, inline-blocks, buttons, images) share one anonymous text container, an
  // anonymous block box, so text wraps across them and the whitespace between them is kept.
  // Other containers (flex, grid) keep one anonymous box per text run: each is an item there.

  // Out-of-flow boxes don't break a line. The ones met inside a run are laid out right after it:
  // on the run container, where each sat among the run's children.
  internal var runGaps: IntArray? = null
  private var plannedBesideLine = false

  private class Run {
    val members = ArrayList<Node>()
    var gaps: IntArray? = null
    var pending = 0
  }

  private fun isOutOfFlow(child: Node): Boolean {
    if (child is TextNode || child.view is Br.FakeView) return false
    val position = child.style.position
    return position == Position.Absolute || position == Position.Fixed
  }

  /** Out-of-flow boxes and floats sit in no line, and the text around them stays one text. */
  private fun leavesLine(child: Node): Boolean {
    if (isOutOfFlow(child)) return true
    return child !is TextNode && child.view !is Br.FakeView && child.style.float != org.nativescript.mason.masonkit.enums.Float.None
  }

  internal val isOutOfFlowBox: Boolean
    get() = style.isValueInitialized && isOutOfFlow(this)

  /** Whether out-of-flow children are placed in this box. */
  internal val holdsOutOfFlow: Boolean
    get() = style.position != Position.Static && children.any { it.isOutOfFlowBox }

  private var normalizingRuns = false
  private var runsEstablished = false

  internal var itemizesChildren = false
    private set

  internal val textHost: TextContainer?
    get() = if (itemizesChildren) null else view as? TextContainer

  internal val isTextHost: Boolean
    get() = !itemizesChildren && view is TextContainer

  /** Flex and grid text elements itemize their children; text alone stays the element's own text. */
  private fun shouldItemize(author: List<Node>): Boolean {
    if (isAnonymous || view !is TextContainer) return false
    when (style.display) {
      Display.Flex, Display.InlineFlex, Display.Grid, Display.InlineGrid,
      Display.GridLanes, Display.InlineGridLanes -> {}
      else -> if (style.values.get(StyleKeys.TABLE_PART) !in StyleKeys.TABLE_PART_TABLE..StyleKeys.TABLE_PART_ROW) return false
    }
    return author.any { it !is TextNode && it.view !is Br.FakeView }
  }

  private fun updateItemization(incoming: Node? = null) {
    if (isAnonymous || normalizingRuns || view !is TextContainer) return
    // Adding text never changes the mode.
    if (incoming != null && (itemizesChildren || incoming is TextNode)) return
    val author = getChildren()
    val itemize = shouldItemize(if (incoming == null) author else author + incoming)
    if (itemize == itemizesChildren) return
    (view as? TextView)?.releaseInlineBoxes()
    if (itemize) {
      itemizesChildren = true
      normalizeInlineRuns(author, force = true)
    } else {
      joinItems(author)
    }
    (view as TextContainer).engine.invalidateInlineSegments()
    for (child in author) {
      invalidateDescendantTextViews(child, StateKeys.INVALIDATE_TEXT)
      invalidateDescendantInlineSegments(child)
    }
    computeCacheDirty = true
    getRootNode()?.computeCacheDirty = true
    NodeUtils.invalidateLayout(this)
  }

  private fun joinItems(author: List<Node>) {
    for (child in children) {
      (child.view as? View)?.let { detachViewQuietly(it) }
      if (isRunContainer(child)) dropRunContainer(child)
    }
    itemizesChildren = false
    children.clear()
    children.addAll(author)
    val container = view as TextContainer
    for (child in author) {
      if (child is TextNode) {
        child.container = container
        child.attributes.sync(style)
      } else {
        child.parent = this
      }
    }
    NodeUtils.syncNode(this, author)
  }

  internal fun clearItems() {
    if (!itemizesChildren) return
    for (child in getChildren()) removeChild(child)
    updateItemization()
  }

  internal val descendantText: String
    get() {
      val out = StringBuilder()
      collectText(out)
      return out.trim().replace(WHITESPACE_RUN, " ")
    }

  private fun collectText(out: StringBuilder) {
    if (style.isValueInitialized && style.display == Display.None) return
    for (child in getChildren()) {
      when {
        child is TextNode -> out.append(child.data).append(' ')
        child.view is Element -> child.collectText(out)
        else -> (child.view as? View)?.contentDescription?.let { out.append(it).append(' ') }
      }
    }
  }

  /** Whether this node groups its inline-level children into shared runs. */
  internal fun establishesInlineRuns(): Boolean {
    // Reads the buffer even before the first style sync: display is already right there.
    if (view is TextContainer || view !is ViewGroup) return false
    return when (style.display) {
      Display.Block, Display.InlineBlock -> true
      else -> false
    }
  }

  /** Whether [child] takes part in an inline run here. `display: none` children stay where
   *  they are (they don't split a run, and don't start one). */
  private fun joinsInlineRun(child: Node, runOpen: Boolean): Boolean {
    if (child is TextNode || child.view is Br.FakeView) return true
    val s = child.style
    if (leavesLine(child)) return false
    return when (s.display) {
      Display.Inline, Display.InlineBlock, Display.InlineFlex, Display.InlineGrid, Display.InlineGridLanes -> true
      Display.None -> runOpen
      else -> false
    }
  }

  private fun isRunContainer(node: Node) = node.isAnonymous && node.view is TextContainer

  /** Detach [view] from whatever group holds it without touching the Mason tree. */
  internal fun detachViewQuietly(view: View) {
    NodeUtils.cancelRemoval(view)
    val group = view.parent as? ViewGroup ?: return
    val owner = (group as? Element)?.node
    if (owner != null) owner.suppressChildOperations { group.removeView(view) } else group.removeView(view)
  }

  /** Re-groups this node's children, in [author] order, into runs and direct children. */
  internal fun normalizeInlineRuns(author: List<Node> = getChildren(), force: Boolean = false) {
    if (normalizingRuns || isTextHost) return
    val inlineRuns = establishesInlineRuns()
    val plan = ArrayList<Any>(author.size)
    var run: Run? = null
    for (child in author) {
      val joins = if (inlineRuns) joinsInlineRun(child, run != null) else child is TextNode
      if (joins) {
        val open = run ?: Run().also {
          run = it
          plan.add(it)
        }
        if (open.pending > 0) {
          open.gaps = withGaps(open.gaps, open.pending, open.members.size)
          open.pending = 0
        }
        open.members.add(child)
      } else {
        val besideLine = inlineRuns && leavesLine(child)
        child.plannedBesideLine = besideLine
        if (besideLine) run?.let { it.pending++ } else run = null
        plan.add(child)
      }
    }
    runsEstablished = inlineRuns
    if (!force && layoutMatches(plan, inlineRuns)) return
    normalizingRuns = true
    try {
      applyRunPlan(plan, inlineRuns)
    } finally {
      normalizingRuns = false
    }
  }

  private fun withGaps(gaps: IntArray?, count: Int, at: Int): IntArray {
    val old = gaps?.size ?: 0
    val out = gaps?.copyOf(old + count) ?: IntArray(count)
    out.fill(at, old)
    return out
  }

  private fun runDisplay(inlineRuns: Boolean) = if (inlineRuns) Display.Block else Display.Inline

  private fun layoutMatches(plan: List<Any>, inlineRuns: Boolean): Boolean {
    if (plan.size != children.size) return false
    for (i in plan.indices) {
      val item = plan[i]
      val current = children[i]
      if (item is Node) {
        if (item !== current) return false
      } else {
        if (!isRunContainer(current) || current.style.display != runDisplay(inlineRuns)) return false
        val run = item as Run
        if (!run.gaps.contentEquals(current.runGaps)) return false
        val members = run.members
        if (members.size != current.children.size) return false
        for (j in members.indices) if (members[j] !== current.children[j]) return false
      }
    }
    return true
  }

  private fun applyRunPlan(plan: List<Any>, inlineRuns: Boolean) {
    val spare = ArrayDeque<Node>()
    for (child in children) if (isRunContainer(child)) spare.add(child)
    val next = ArrayList<Node>(plan.size)
    for (item in plan) {
      if (item is Node) {
        next.add(item)
        continue
      }
      val run = item as Run
      val anon = spare.removeFirstOrNull()
        ?: getOrCreateAnonymousTextContainer(append = false, checkLast = false)
      fillRun(anon, run.members, inlineRuns)
      anon.runGaps = run.gaps
      next.add(anon)
    }
    for (anon in spare) {
      (anon.view as? View)?.let { detachViewQuietly(it) }
      dropRunContainer(anon)
    }
    children.clear()
    children.addAll(next)
    // Direct children, run containers included, belong to this node and are attached here.
    val group = view as? ViewGroup
    var viewIndex = 0
    for (child in next) {
      child.parent = this
      val childView = child.view as? View ?: continue
      if (group != null) {
        // A detach still queued from an earlier removal (an Activity relaunch re-attaches
        // the same views) would otherwise take the view out again after this.
        NodeUtils.cancelRemoval(childView)
        if (childView.parent !== group) {
          detachViewQuietly(childView)
          suppressChildOperations { group.addView(childView, viewIndex.coerceAtMost(group.childCount)) }
        }
        viewIndex = group.indexOfChild(childView) + 1
      }
    }
    NodeUtils.syncNode(this, next)
    computeCacheDirty = true
    getRootNode()?.computeCacheDirty = true
    NodeUtils.invalidateLayout(this)
  }

  private fun dropRunContainer(anon: Node) {
    anon.children.clear()
    anon.runGaps = null
    if (anon.nativePtr != 0L) {
      val ref = NativeHelpers.nativeNodeRemoveChild(mason.nativePtr, nativePtr, anon.nativePtr)
      if (ref != 0L) NativeHelpers.nativeNodeDestroy(ref)
    }
    anon.parent = null
  }

  private fun fillRun(anon: Node, members: List<Node>, inlineRuns: Boolean) {
    anon.parent = this
    val container = anon.view as TextContainer
    val display = runDisplay(inlineRuns)
    if (anon.style.display != display) anon.style.display = display
    anon.children.clear()
    for (member in members) {
      anon.children.add(member)
      if (member is TextNode) {
        member.container = container
        member.attributes.sync(container.style)
      } else {
        member.parent = anon
        // The run draws it inline; it isn't a view of this group.
        (member.view as? View)?.let { detachViewQuietly(it) }
      }
    }
    NodeUtils.syncNode(anon, members)
    container.engine.invalidateInlineSegments()
  }

  /** The index of the run at the end of the children, looking past boxes beside it; -1 for none. */
  private fun openRunIndex(): Int {
    var index = children.size - 1
    while (index >= 0 && !children[index].isAnonymous && leavesLine(children[index])) index--
    return if (index >= 0 && isRunContainer(children[index])) index else -1
  }

  /** Run container to append an inline-level child to. */
  private fun runForAppend(): Node {
    val index = openRunIndex()
    val anon = if (index >= 0) children[index]
    else getOrCreateAnonymousTextContainer(append = true, checkLast = false)
    val passed = if (index >= 0) children.size - 1 - index - (anon.runGaps?.size ?: 0) else 0
    if (passed > 0) anon.runGaps = withGaps(anon.runGaps, passed, anon.children.size)
    if (anon.style.display != Display.Block) anon.style.display = Display.Block
    return anon
  }

  private fun appendToRun(child: Node) {
    val anon = runForAppend()
    val container = anon.view as TextContainer
    anon.children.add(child)
    if (child is TextNode) {
      child.attributes.sync(container.style)
      child.container = container
      markHasTextDescendant(anon)
    } else {
      child.parent = anon
      if (child.nativePtr != 0L) {
        NativeHelpers.nativeNodeAddChild(mason.nativePtr, anon.nativePtr, child.nativePtr)
      }
      (child.view as? View)?.let { detachViewQuietly(it) }
      computeCacheDirty = true
      getRootNode()?.computeCacheDirty = true
      invalidateOnAttach(child)
      onNodeAttached?.let { it() }
    }
    container.engine.invalidateInlineSegments()
    NodeUtils.invalidateLayout(this)
  }

  /** Links a child that [normalizeInlineRuns] is about to place. */
  private fun attachForRebuild(child: Node) {
    if (child is TextNode) return
    child.parent = this
    computeCacheDirty = true
    getRootNode()?.computeCacheDirty = true
    invalidateOnAttach(child)
    onNodeAttached?.let { it() }
  }

  /** Unlinks a child that [normalizeInlineRuns] will leave out. */
  private fun detachForRebuild(removed: Node) {
    val layoutParent = removed.layoutParent
    layoutParent?.children?.remove(removed)
    if (removed is TextNode) {
      removed.container?.engine?.invalidateInlineSegments()
      removed.container = null
      return
    }
    (removed.view as? View)?.let { childView ->
      if (childView.parent === view) NodeUtils.removeView(this, childView) else detachViewQuietly(childView)
    }
    if (removed.nativePtr != 0L && layoutParent != null) {
      val ref = NativeHelpers.nativeNodeRemoveChild(mason.nativePtr, layoutParent.nativePtr, removed.nativePtr)
      if (ref != 0L) NativeHelpers.nativeNodeDestroy(ref)
    }
    removed.parent = null
    (removed.view as? Element)?.onNodeDetached()
  }

  /** Called when this node's display, position or float changes. */
  internal fun onFlowTypeChanged(firstSync: Boolean = false) {
    if (isAnonymous || normalizingRuns) return
    // Text holding this element as an inline piece or box must rebuild around the change.
    if (!firstSync) layoutParent?.textHost?.engine?.invalidateInlineSegments()
    updateItemization()
    if (runsEstablished != establishesInlineRuns()) normalizeInlineRuns()
    val owner = parent ?: return
    if (owner.isTextHost || owner.normalizingRuns) return
    val inRun = layoutParent?.isAnonymous == true
    val shouldJoin = if (owner.establishesInlineRuns()) owner.joinsInlineRun(this, inRun) else false
    val moved = !shouldJoin && owner.children.mayHaveAnonymous && owner.runsEstablished && plannedBesideLine != owner.leavesLine(this)
    if (inRun != shouldJoin || moved) owner.normalizeInlineRuns()
  }

  fun getNativePtr(): Long {
    return nativePtr
  }

  fun getRootNode(): Node? {
    return parent?.let {
      var current: Node? = it
      while (current?.parent != null) {
        current = current.parent
      }
      return current
    }
  }

  fun getChildAt(index: Int): Node? {
    return getChildren().getOrNull(index)
  }

  fun getChildren(): List<Node> {
    val out = mutableListOf<Node>()
    NodeUtils.collectAuthorChildren(out, children)
    return out
  }

  fun getLayoutChildren(): List<Node> {
    return children
  }

  internal val inlineBaseline: Float
    get() = stateValue.let { if (it.capacity() >= NodeStateKeys.NODE_STATE_BUFFER_SIZE) it.getFloat(NodeStateKeys.BASELINE) else 0f }

  private var stateValueOrNull: ByteBuffer? = null
  internal val stateValue: ByteBuffer
    get() = stateValueOrNull ?: createStateValue().also { stateValueOrNull = it }

  private fun createStateValue(): ByteBuffer = run {
    val id = NativeHelpers.nativeGetStateBuffer(
      mason.nativePtr,
      nativePtr
    )

    if (id < 0) {
      val empty = ByteBuffer.allocateDirect(0)
      empty.order(ByteOrder.nativeOrder())
      empty
    } else {
      val buffer = ObjectManager.shared[id] as ByteBuffer
      buffer.apply {
        order(ByteOrder.nativeOrder())
      }
      buffer
    }
  }

  // Cached pseudo mask to avoid unsafe direct-buffer reads on hot paths
  @Volatile
  internal var pseudoMaskCache: Int = 0

  /** A disabled control: its text fades unless CSS gives the control a color. */
  internal var isDisabledControl = false

  /** A button keeps its own text color over an inherited one. */
  internal var isButton = false

  internal fun dimmed(color: Int): Int =
    if (isDisabledControl) (((color ushr 24) * DISABLED_ALPHA).toInt() shl 24) or (color and 0xFFFFFF) else color

  /**
   * Pseudo-state mask read from the native state buffer (u16).
   */
  val pseudoMask: Int
    get() {
      // Prefer the cached mask to avoid reading from a possibly-invalid
      // native DirectByteBuffer during tight UI paths (sorting, layout).
      // The cache is updated whenever `setPseudo` mutates the buffer.
      return pseudoMaskCache
    }

  val pseudoStates: Set<PseudoState>
    get() {
      val mask = pseudoMask
      return PseudoState.entries.filter { it.mask != 0 && (mask and it.mask) != 0 }.toSet()
    }


  fun hasPseudo(state: PseudoState): Boolean {
    return if (state.mask == 0) pseudoMask == 0 else (pseudoMask and state.mask) != 0
  }

  /**
   * Returns true when any active pseudo buffer explicitly set the given StateKeys.
   * This checks the PSEUDO_SET_MASK bits stored inside each pseudo style buffer.
   */
  fun hasPseudoSetFor(key: StateKeys): Boolean {
    val mask = pseudoMask
    if (mask == 0) return false
    for (state in PseudoState.entries) {
      if (state.mask == 0) continue
      if (mask and state.mask != 0) {
        if (hasPseudoSetInBuffer(state.mask, key)) {
          return true
        }
      }
    }
    return false
  }

  /**
   * Returns true when the specified pseudo buffer explicitly set the given StateKeys,
   * regardless of whether that pseudo-state is currently active.
   */
  fun hasPseudoSetInBuffer(flags: Int, key: StateKeys): Boolean {
    val buf = getPseudoBuffer(flags)
    if (buf.capacity() < StyleKeys.PSEUDO_SET_MASK_HIGH + 8) {
      return false
    }
    val setLow = buf.getLong(StyleKeys.PSEUDO_SET_MASK_LOW)
    val setHigh = buf.getLong(StyleKeys.PSEUDO_SET_MASK_HIGH)
    return (setLow and key.low) != 0L || (setHigh and key.high) != 0L
  }

  fun getPseudoSetFlags(flags: Int): StateKeys {
    val buf = getPseudoBuffer(flags)
    if (buf.capacity() < StyleKeys.PSEUDO_SET_MASK_HIGH + 8) {
      return StateKeys.NONE
    }
    return StateKeys(
      buf.getLong(StyleKeys.PSEUDO_SET_MASK_LOW),
      buf.getLong(StyleKeys.PSEUDO_SET_MASK_HIGH)
    )
  }

  fun setPseudo(state: PseudoState, enabled: Boolean) {
    setPseudo(state, enabled, true)
  }

  internal fun setPseudo(state: PseudoState, enabled: Boolean, autoDirty: Boolean) {
    if (nativePtr == 0L) return
    val buf = stateValue
    if (buf.capacity() < NodeStateKeys.NODE_STATE_BUFFER_SIZE) return
    val orig = buf.getShort(NodeStateKeys.PSEUDO_FLAGS_INDEX).toInt() and 0xFFFF
    val updated = if (enabled) orig or state.mask else orig and state.mask.inv()
    setPseudoMask(updated, autoDirty)
  }

  internal fun setPseudoMask(mask: Int, autoDirty: Boolean = true) {
    if (nativePtr == 0L) return
    val buf = stateValue
    if (buf.capacity() >= NodeStateKeys.NODE_STATE_BUFFER_SIZE) {
      val orig = buf.getShort(NodeStateKeys.PSEUDO_FLAGS_INDEX).toInt() and 0xFFFF
      val updated = mask and 0xFFFF
      buf.putShort(NodeStateKeys.PSEUDO_FLAGS_INDEX, updated.toShort())
      // Keep a JVM-side cached copy of the pseudo-mask to avoid unsafe
      // direct-buffer reads on hot paths (see pseudoMask getter).
      pseudoMaskCache = updated
      if (orig != updated) {
        style.styleVersion++
        if (style.usesOutline) style.outlineChanged()
        if (style.hasPseudoBackdrop) style.pseudoBackdropChanged()
        markSubtreeDirty()
      }
      if (autoDirty) {
        dirty()
      }
    }
  }

  // Pseudo-state storage, created on first write: most nodes never use it.
  private var cache: MutableMap<Int, ByteBuffer>? = null

  // Storage for pseudo string properties (keyed by pseudo mask)
  // Example: pseudoStrings[state.mask] = mapOf("filter" to "brightness(0.5)")
  private var pseudoStrings: MutableMap<Int, MutableMap<String, String>>? = null

  fun setPseudoString(flags: Int, key: String, value: String) {
    val strings = pseudoStrings ?: mutableMapOf<Int, MutableMap<String, String>>().also { pseudoStrings = it }
    val dict = strings.getOrPut(flags) { mutableMapOf() }
    dict[key] = value
    // Masks resolve their pseudo longhands at draw time; the element needs a mask holder
    // (and a draw() pass) even when it has no mask outside that state.
    if (key.startsWith("mask-")) {
      style.ensureMask().apply {
        hasPseudo = true
        changed()
      }
    } else if (key == ClipPath.CSS_NAME) {
      style.ensureClipPath().apply {
        hasPseudo = true
        changed()
      }
    } else if (key == "backdrop-filter") {
      style.hasPseudoBackdrop = true
      style.pseudoBackdropChanged()
    }
  }

  fun getPseudoString(flags: Int, key: String): String? {
    return pseudoStrings?.get(flags)?.get(key)
  }

  fun clearPseudoString(flags: Int, key: String) {
    pseudoStrings?.get(flags)?.let { dict ->
      dict.remove(key)
      if (dict.isEmpty()) pseudoStrings?.remove(flags)
    }
    if (key == "backdrop-filter") style.pseudoBackdropChanged()
  }

  fun getPseudoBuffer(flags: Int): ByteBuffer {
    try {
      cache?.get(flags)?.let {
        return it
      }

      val slot = Style.nativePseudoStyleSlot(mason.nativePtr, nativePtr, flags)
      val buffer = if (slot >= 0) mason.styleSlot(slot) else null
      if (buffer == null) {
        val empty = ByteBuffer.allocateDirect(0)
        empty.order(ByteOrder.nativeOrder())
        return empty
      }

      (cache ?: mutableMapOf<Int, ByteBuffer>().also { cache = it })[flags] = buffer

      registerPseudoBufferOwner(buffer, this@Node, flags)
      return buffer
    } catch (_: Throwable) {
      val empty = ByteBuffer.allocateDirect(0)
      empty.order(ByteOrder.nativeOrder())
      return empty
    }
  }

  /** Parses a [StyleWrite.Property] value into a pseudo-class buffer; the caller marks it set. */
  fun applyPseudoStyle(flags: Int, property: Int, value: String): Boolean =
    style.writeStyle(preparePseudoBuffer(flags), property, value).also {
      if (property in StyleWrite.Property.OUTLINE..StyleWrite.Property.OUTLINE_OFFSET) style.usesOutline = true
    }

  fun preparePseudoBuffer(flags: Int): ByteBuffer {
    try {
      cache?.get(flags)?.let {
        return it
      }

      val slot = Style.nativePreparePseudoSlot(mason.nativePtr, nativePtr, flags)
      val buffer = if (slot >= 0) mason.styleSlot(slot) else null
      if (buffer == null) {
        val empty = ByteBuffer.allocateDirect(0)
        empty.order(ByteOrder.nativeOrder())
        return empty
      }
      (cache ?: mutableMapOf<Int, ByteBuffer>().also { cache = it })[flags] = buffer
      registerPseudoBufferOwner(buffer, this@Node, flags)
      return buffer
    } catch (_: Throwable) {
      val empty = ByteBuffer.allocateDirect(0)
      empty.order(ByteOrder.nativeOrder())
      return empty
    }
  }


  val isActive: Boolean
    get() = hasPseudo(PseudoState.ACTIVE)

  val isHover: Boolean
    get() = hasPseudo(PseudoState.HOVER)

  val isFocused: Boolean
    get() = hasPseudo(PseudoState.FOCUS)

  val isDisabled: Boolean
    get() = hasPseudo(PseudoState.DISABLED)

  companion object {

    internal var textInvalidationEpoch: Int = 0
      private set

    private var inAttachWalk = false

    internal fun bumpTextInvalidationEpoch() {
      if (!inAttachWalk) {
        textInvalidationEpoch++
      }
    }

    @JvmStatic
    private fun getObject(id: Int): Any? {
      val ref = ObjectManager.shared[id] as? WeakReference<*> ?: return null
      return ref.get()
    }

    @JvmStatic
    fun measure(id: Int, knownDimensionsSpec: Long, availableSpaceSpec: Long): Long {
      return (ObjectManager.shared[id] as? MeasureFuncImpl)?.measure(
        knownDimensionsSpec, availableSpaceSpec
      ) ?: MeasureOutput.ZERO
    }

    // Lightweight registry mapping pseudo-style ByteBuffers to their owning nodes
    // We store weak references to nodes so this map doesn't prevent GC.
    private val pseudoBufferOwners: MutableMap<ByteBuffer, MutableList<Pair<WeakReference<Node>, Int>>> =
      Collections.synchronizedMap(WeakHashMap())

    internal fun registerPseudoBufferOwner(buf: ByteBuffer, node: Node, flags: Int) {
      val list = pseudoBufferOwners.getOrPut(buf) { ArrayList() }
      synchronized(list) {
        if (list.none { it.first.get() === node && it.second == flags }) {
          list.add(Pair(WeakReference(node), flags))
        }
      }
    }

    internal fun lookupOwnersForBuffer(buf: ByteBuffer): List<Pair<Node, Int>>? {
      val list = pseudoBufferOwners[buf] ?: return null
      val out = ArrayList<Pair<Node, Int>>()
      synchronized(list) {
        val itr = list.iterator()
        while (itr.hasNext()) {
          val (ref, flags) = itr.next()
          val n = ref.get()
          if (n == null) {
            itr.remove()
          } else {
            out.add(Pair(n, flags))
          }
        }
      }
      return out
    }

    // Test hook: optional callback to observe engine write-backs during testing.
    private var testComputedSizeCallback: ((Int, Float, Float) -> Unit)? = null

    @JvmStatic
    fun setComputedSizeTestCallback(cb: ((Int, Float, Float) -> Unit)?) {
      testComputedSizeCallback = cb
    }

    @JvmStatic
    fun setComputedSize(node: Int, width: Float, height: Float) {
      // Invoke optional test callback for instrumentation hooks
      testComputedSizeCallback?.invoke(node, width, height)

      val n = (getObject(node) as? Node)

      n?.setComputedSize(width, height)

    }

    @JvmStatic
    fun getComputedSize(node: Int): Long {
      return (ObjectManager.shared[node] as? Node)?.let {
        MeasureOutput.make(
          it.cachedWidth,
          it.cachedHeight
        )
      } ?: MeasureOutput.ZERO
    }

    // Efficient single-pass invalidation that only walks each TextView once
    internal fun invalidateDescendantTextViews(node: Node, state: StateKeys) {
      invalidateDescendantTextViews(node, state.low, state.high)
    }

    // A text descendant may have already built (and cached) its attributed
    // string -- font-size, line-height, color, ... -- while this subtree
    // wasn't yet reachable from its real ancestor, so CSS inheritance
    // resolved to nothing. cachedAttributedString has no way to notice an
    // ancestor changing on its own, so force a rebuild explicitly on attach.
    internal fun invalidateDescendantInlineSegments(node: Node) {
      if (node.view is TextContainer) {
        (node.view as TextContainer).engine.invalidateInlineSegments()
      }
      val size = node.children.size
      for (i in 0 until size) {
        invalidateDescendantInlineSegments(node.children[i])
      }
    }

    internal fun invalidateDescendantTextViews(node: Node, low: Long, high: Long) {
      // background-color does not inherit, so descendants never need it.
      val childLow = low and StateKeys.BACKGROUND_COLOR.low.inv()
      val childHigh = high and StateKeys.BACKGROUND_COLOR.high.inv()
      val reachesText = TextEngine.hasAnyTextFlags(childLow, childHigh) ||
        (node.view is TextContainer && TextEngine.hasAnyTextFlags(low, high))
      if (!reachesText) {
        return
      }
      bumpTextInvalidationEpoch()
      invalidateDescendantTextViewsInner(node, low, high, childLow, childHigh)
    }

    private fun invalidateDescendantTextViewsInner(
      node: Node,
      low: Long,
      high: Long,
      childLow: Long,
      childHigh: Long
    ) {
      // Early exit for subtrees that contain no text at all (see
      // Node.hasTextDescendant / markHasTextDescendant, maintained by
      // appendChild) — avoids an unconditional O(subtree) walk on every
      // text-style write when most of the subtree isn't text.
      if (!node.hasTextDescendant && node.view !is TextContainer && node.view !is TextInputOwner) {
        return
      }

      // The resolved FontFace is cached per Style and inherits through
      // node.parent, so a face resolved before this subtree was reachable
      // from its real ancestor is stale -- drop it before re-notifying.
      node.style.invalidateInheritedTextCaches()

      // Direct invalidation if this is a TextView
      if (node.view is TextContainer) {
        // Notify all text style changes to ensure paint is fully updated
        (node.view as StyleChangeListener).onChange(low, high)
      }
      (node.view as? TextInputOwner)?.syncDirection()

      if (!TextEngine.hasAnyTextFlags(childLow, childHigh)) {
        return
      }
      // Iterate children (only layout children, not author children)
      val size = node.children.size
      for (i in 0 until size) {
        invalidateDescendantTextViewsInner(node.children[i], childLow, childHigh, childLow, childHigh)
      }
    }

    /**
     * Mark a property as explicitly set in a pseudo style buffer's bitmask.
     * This enables the merge logic to detect which properties were intentionally
     * overridden on the pseudo style (vs just cloned from base).
     */


    @JvmStatic
    fun markPseudoSet(buf: ByteBuffer, key: StateKeys) {
      if (buf.capacity() < StyleKeys.PSEUDO_SET_MASK_HIGH + 8) return
      buf.putLong(
        StyleKeys.PSEUDO_SET_MASK_LOW,
        buf.getLong(StyleKeys.PSEUDO_SET_MASK_LOW) or key.low
      )
      buf.putLong(
        StyleKeys.PSEUDO_SET_MASK_HIGH,
        buf.getLong(StyleKeys.PSEUDO_SET_MASK_HIGH) or key.high
      )
    }
  }

  // Marks `start` and its ancestors as having a text descendant, stopping at
  // the first ancestor that's already marked (either it was marked earlier,
  // or one of its own ancestors was, which already covers `start`).
  private fun markHasTextDescendant(start: Node) {
    var anc: Node? = start
    while (anc != null && !anc.hasTextDescendant) {
      anc.hasTextDescendant = true
      anc = anc.parent
    }
  }

  private fun invalidateOnAttach(child: Node) {
    val stale = when {
      child.lastTextAttachParent == null -> false
      child.lastTextAttachParent !== this -> true
      child.detachTextEpoch != textInvalidationEpoch -> true
      else -> false
    }
    if (stale) {
      inAttachWalk = true
      try {
        invalidateDescendantTextViews(child, StateKeys.INVALIDATE_TEXT)
        invalidateDescendantInlineSegments(child)
      } finally {
        inAttachWalk = false
      }
    }
    child.lastTextAttachParent = this
    child.detachTextEpoch = textInvalidationEpoch
  }

  @JvmOverloads
  open fun appendChild(child: Node, attach: Boolean = true) {
    updateItemization(child)
    if (establishesInlineRuns()) {
      runsEstablished = true
      if (joinsInlineRun(child, openRunIndex() >= 0)) {
        appendToRun(child)
        TextEngine.recheckPreparedTextOnAttach(this, child)
        return
      }
      child.plannedBesideLine = leavesLine(child)
    }
    if (child is TextNode) {
      var pending = false
      val container = if (isTextHost) {
        this
      } else {
        pending = true
        getOrCreateAnonymousTextContainer()
      }

      if (pending) {
        if (child.nativePtr != 0L) {
          NativeHelpers.nativeNodeAddChild(mason.nativePtr, nativePtr, child.nativePtr)
        }
        if (attach) {
          NodeUtils.addView(this, child.view as? View)
        }
      }

      container.children.add(child)
      (container.view as? TextContainer)?.let {
        child.attributes.sync(it.style)
        child.container = it
        it.engine.invalidateInlineSegments()
      }
      markHasTextDescendant(container)
      NodeUtils.invalidateLayout(this)
    } else {
      children.add(child)
      val childMarked = child.dirtyMarkedEpoch == mason.computeEpoch
      child.parent = this
      if (child.nativePtr != 0L) {
        NativeHelpers.nativeNodeAddChild(mason.nativePtr, nativePtr, child.nativePtr)
        dirtyMarkedEpoch = mason.computeEpoch
        if (childMarked) child.dirtyMarkedEpoch = mason.computeEpoch
      }

      if (attach) {
        NodeUtils.addView(this, child.view as? View)
      }
      computeCacheDirty = true
      // The root's compute fast path only checks its own flag; without this it
      // reuses the old layout tree and the new subtree is never laid out.
      getRootNode()?.computeCacheDirty = true
      if (isTextHost) {
        invalidateDescendantTextViews(this, StateKeys.INVALIDATE_TEXT)
        invalidateDescendantInlineSegments(this)
      }
      invalidateOnAttach(child)

      onNodeAttached?.let { it() }
    }
    TextEngine.recheckPreparedTextOnAttach(this, child)
  }

  fun appendChild(view: View) {
    val child = mason.nodeForView(view)
    appendChild(child)
  }

  fun replaceChildAt(child: Node, index: Int) {
    if (index <= -1) {
      appendChild(child)
      return
    }
    val nodes = getChildren()
    if (index >= nodes.size) {
      appendChild(child)
      return
    }
    val reference = nodes[index]
    if (reference == child) {
      return
    }
    updateItemization(child)
    replaceAuthorChild(nodes, index, reference, child)
    TextEngine.recheckPreparedTextOnDetach(this, reference)
    TextEngine.recheckPreparedTextOnAttach(this, child)
  }

  private fun replaceAuthorChild(nodes: List<Node>, index: Int, reference: Node, child: Node) {
    if (establishesInlineRuns()) {
      val author = nodes.toMutableList()
      detachForRebuild(reference)
      author[index] = child
      attachForRebuild(child)
      normalizeInlineRuns(author)
      return
    }

    if (child is TextNode) {
      if (reference is TextNode) {
        reference.container?.let { container ->
          val idx = container.node.children.indexOf(reference).takeIf { it > -1 } ?: return
          container.node.children[idx] = child
          child.attributes.sync(container.node.style)
          child.container = container
          reference.container = null
          container.engine.invalidateInlineSegments()
          if (!style.inBatch) {
            (container.node.view as? Element)?.invalidateLayout()
          }
        }
      } else {
        val container = getOrCreateAnonymousTextContainer(append = false, checkLast = false)
        // must be linked before attributes.sync() below (inherits via node.parent)
        container.parent = this
        container.children.add(child)
        (container.view as? TextView)?.let {
          child.attributes.sync(it.node.style)
          child.container = it
          it.engine.invalidateInlineSegments()
        }
        val idx = children.indexOf(reference).takeIf { it > -1 } ?: return
        children[idx] = container
        reference.parent = null
        NodeUtils.syncNode(this, children)
      }
    } else {

      val idx = children.indexOf(reference).takeIf { it > -1 }
        ?: if (reference is TextNode && reference.container?.node?.isAnonymous == true) {
          reference.container?.node?.children?.indexOf(reference)?.takeIf { it > -1 }
        } else {
          null
        } ?: return

      // If we're replacing a TextNode that's inside an anonymous text container,
      // we need to split that container: keep left text nodes (if any) in original container,
      // move right text nodes (if any) into a new anonymous text container, then
      // insert the element node between them (or replace the container if there are no siblings).
      if (reference is TextNode) {
        val containerNode = reference.layoutParent ?: reference.container?.node
        if (containerNode != null && containerNode.parent == this) {
          val idxInContainer = containerNode.children.indexOf(reference).takeIf { it > -1 } ?: -1
          if (idxInContainer >= 0) {
            val hasLeft = idxInContainer > 0
            val hasRight = idxInContainer < containerNode.children.size - 1
            val containerIndexInParent = children.indexOf(containerNode).takeIf { it > -1 } ?: -1
            // prepare a new after-container if needed
            var afterContainer: Node? = null
            if (hasRight) {
              afterContainer =
                getOrCreateAnonymousTextContainer(append = false, checkLast = false)
              // must be linked before attributes.sync() below (inherits via node.parent)
              afterContainer.parent = this
              // move right-side text nodes into afterContainer
              val moved =
                containerNode.children.subList(idxInContainer + 1, containerNode.children.size)
                  .toList()
              for (m in moved) {
                containerNode.children.remove(m)
                m.parent = afterContainer
                afterContainer.children.add(m)
                (afterContainer.view as? TextView)?.let { tv ->
                  (m as? TextNode)?.let {
                    m.attributes.sync(tv.style)
                    m.container = tv
                  }
                }
              }
              // insert afterContainer into parent's layout children immediately after original container
              if (containerIndexInParent >= 0) {
                children.add(containerIndexInParent + 1, afterContainer)
                (view as? ViewGroup)?.let { view ->
                  view.indexOfChild(reference.container as? View).takeIf { it > -1 }?.let {
                    view.addView(afterContainer.view as? View, it + 1)
                  }
                }
                if (afterContainer.nativePtr != 0L) {
                  NativeHelpers.nativeNodeAddChild(
                    mason.nativePtr,
                    nativePtr,
                    afterContainer.nativePtr
                  )
                }
              } else {
                // fallback: append
                children.add(afterContainer)

                (view as? ViewGroup)?.let { view ->
                  view.indexOfChild(reference.container as? View).takeIf { it > -1 }?.let {
                    view.addView(afterContainer.view as? View, it + 1)
                  }
                }

                if (afterContainer.nativePtr != 0L) {
                  NativeHelpers.nativeNodeAddChild(
                    mason.nativePtr,
                    nativePtr,
                    afterContainer.nativePtr
                  )
                }
              }
            }

            // remove the reference text node from the original container
            containerNode.children.removeAt(idxInContainer)
            reference.container?.engine?.invalidateInlineSegments()
            reference.parent = null
            reference.container = null

            // if original container is now empty, remove it from this node
            if (containerNode.children.isEmpty()) {
              val pIdx = children.indexOf(containerNode)
              if (pIdx >= 0) {
                children.removeAt(pIdx)
                NodeUtils.removeView(this, containerNode.view as? View)
              }
            }

            // Determine insertion index in this.children for the element `child`.
            // Cases:
            // - left & right: replace original container position with [leftContainer (already there), child, afterContainer]
            // - left only: insert child after containerNode
            // - right only: replace containerNode with [child, afterContainer]
            // - neither: replace containerNode with child
            when {
              hasLeft && hasRight -> {
                // original container remains (left). Insert child after it.
                val pos = children.indexOf(containerNode)
                val insertPos = if (pos >= 0) pos + 1 else children.size
                children.add(insertPos, child)
                child.parent = this
                NodeUtils.addView(this, child.view as? View)
              }

              hasLeft && !hasRight -> {
                // original container remains as left, insert child after it
                val pos = children.indexOf(containerNode)
                val insertPos = if (pos >= 0) pos + 1 else children.size
                children.add(insertPos, child)
                child.parent = this
                NodeUtils.addView(this, child.view as? View)
              }

              !hasLeft && hasRight -> {
                // replace original container with child, afterContainer is already inserted after
                val pos =
                  containerIndexInParent.takeIf { it >= 0 } ?: children.indexOf(containerNode)
                if (pos >= 0) {
                  children[pos] = child
                } else {
                  children.add(child)
                }
                child.parent = this
                NodeUtils.addView(this, child.view as? View)
              }

              else -> {
                // neither left nor right -> containerNode was sole child, replace it with child
                val pos =
                  containerIndexInParent.takeIf { it >= 0 } ?: children.indexOf(containerNode)
                if (pos >= 0) {
                  children[pos] = child
                } else {
                  children.add(child)
                }
                child.parent = this
                NodeUtils.addView(this, child.view as? View)
              }
            }

            // Single invalidation pass for the newly inserted child
            invalidateOnAttach(child)

            // sync native/layout trees
            NodeUtils.syncNode(this, children)
            if (!style.inBatch) {
              (view as? Element)?.invalidateLayout()
            }
            return
          }
        }
      }

      // default non-text replacement (when reference is not a text node in an anonymous container)
      children[idx] = child
      child.parent = this
      reference.parent = null
      NodeUtils.removeView(this, reference.view as? View)
      NodeUtils.addView(this, child.view as? View)

      // Swapping a non-text child changes the parent's composed text —
      // rebuild the inline segment cache when the parent renders text.
      textHost?.engine?.invalidateInlineSegments()

      // Single invalidation pass for the newly inserted child
      invalidateOnAttach(child)

      NodeUtils.syncNode(this, children)
      if (!style.inBatch) {
        if (child.view is TextContainer) {
          (child.view as? View)?.invalidate()
        }
        (view as? Element)?.invalidateLayout()
      }
    }
  }

  fun addChildAt(child: Node, index: Int) {
    if (index <= -1) {
      appendChild(child)
      return
    }
    // if index is past end, fall back to append behavior
    if (index >= NodeUtils.countAuthorChildren(children)) {
      appendChild(child)
      return
    }
    updateItemization(child)
    insertAuthorChild(child, index)
    TextEngine.recheckPreparedTextOnAttach(this, child)
  }

  private fun insertAuthorChild(child: Node, index: Int) {
    val authorChildren = getChildren()

    if (establishesInlineRuns()) {
      val author = authorChildren.toMutableList()
      author.add(index, child)
      attachForRebuild(child)
      normalizeInlineRuns(author)
      return
    }

    val reference = authorChildren[index]

    // Inserting a TextNode
    if (child is TextNode) {
      // A text container hosts its runs directly, as appendChild does. An
      // anonymous wrapper here would be a separate inline box, and its
      // trailing space would collapse as block-end whitespace ("a <b>" lost it).
      val selfContainer = textHost
      if (selfContainer != null) {
        val pos = children.indexOf(reference).takeIf { it > -1 } ?: index.coerceIn(0, children.size)
        children.add(pos, child)
        child.attributes.sync(selfContainer.style)
        child.container = selfContainer
        selfContainer.engine.invalidateInlineSegments()
        markHasTextDescendant(this)
        NodeUtils.invalidateLayout(this)
        return
      }
      // If we're inserting next to/in a text container, try to insert into that container
      if (reference is TextNode) {
        val containerNode = reference.layoutParent ?: reference.container?.node
        if (containerNode != null && containerNode.parent == this) {
          val idxInContainer =
            containerNode.children.indexOf(reference).takeIf { it > -1 } ?: return
          // Insert the new text node before 'reference' inside the same anonymous container
          containerNode.children.add(idxInContainer, child)
          child.parent = containerNode
          (containerNode.view as? TextView)?.let { tv ->
            child.attributes.sync(tv.style)
            child.container = tv
            tv.engine.invalidateInlineSegments()
          }
          if (!style.inBatch) {
            (containerNode as? Element)?.invalidateLayout()
          }
          NodeUtils.invalidateLayout(this)
          return
        }
      }

      // Reference is not a text node (or not in an anonymous text container).
      // Create an anonymous text container and insert it at the index.
      val container = getOrCreateAnonymousTextContainer(append = false, checkLast = false)
      // must be linked before attributes.sync() below (inherits via node.parent)
      container.parent = this
      container.children.clear()
      container.children.add(child)
      child.parent = container
      (container.view as? TextView)?.let {
        child.attributes.sync(it.node.style)
        child.container = it
        it.engine.invalidateInlineSegments()
      }

      val refPos = children.indexOf(reference).takeIf { it >= 0 } ?: 0
      children.add(refPos, container)
      // ensure the view/native tree gets updated via NodeUtils
      NodeUtils.addView(this, container.view as? View)

      NodeUtils.syncNode(this, children)
      if (!style.inBatch) {
        (view as? Element)?.invalidateLayout()
      }
      NodeUtils.invalidateLayout(this)
      return
    }

    // Inserting a non-TextNode (element). If the reference is a TextNode inside an anonymous
    // text container we must split that container so the element can be inserted between text runs.
    if (reference is TextNode) {
      val containerNode = reference.layoutParent ?: reference.container?.node
      if (containerNode != null && containerNode.parent == this) {
        val idxInContainer = containerNode.children.indexOf(reference).takeIf { it > -1 } ?: -1
        if (idxInContainer >= 0) {
          val containerIndexInParent = children.indexOf(containerNode).takeIf { it > -1 } ?: -1
          if (containerIndexInParent < 0) {
            // fallback to naive insert (shouldn't happen for anonymous text containers)
            val insertIndex = children.indexOf(reference).takeIf { it >= 0 } ?: index
            val pos = insertIndex.coerceAtLeast(0).coerceAtMost(children.size)
            children.add(pos, child)
            child.parent = this
            NodeUtils.addView(this, child.view as? View)
            NodeUtils.syncNode(this, children)
            if (!style.inBatch) {
              (view as? Element)?.invalidateLayout()
            }
            NodeUtils.invalidateLayout(this)
            return
          }

          if (idxInContainer == 0) {
            children.add(containerIndexInParent, child)
            child.parent = this
            (child.view as? View)?.let { childView ->
              detachViewQuietly(childView)
              val group = view as? ViewGroup
              val at = group?.indexOfChild(containerNode.view as? View) ?: -1
              if (at >= 0) NodeUtils.addView(this, childView, at) else NodeUtils.addView(this, childView)
            }
            invalidateOnAttach(child)
            NodeUtils.syncNode(this, children)
            computeCacheDirty = true
            getRootNode()?.computeCacheDirty = true
            NodeUtils.invalidateLayout(this)
            return
          }

          // left = nodes before idxInContainer
          val leftSlice = containerNode.children.subList(0, idxInContainer).toList()
          // right = nodes starting at idxInContainer (the reference and any after) -> these become afterContainer
          val rightSlice =
            containerNode.children.subList(idxInContainer, containerNode.children.size).toList()

          // rebuild original container as the left part (or it will be removed if leftSlice empty)
          containerNode.children.clear()
          if (leftSlice.isNotEmpty()) {
            for (n in leftSlice) {
              containerNode.children.add(n)
              n.parent = containerNode
            }
            (containerNode.view as? TextView)?.let { tv ->
              containerNode.children.forEach { tn ->
                (tn as? TextNode)?.let {
                  tn.attributes.sync(tv.style)
                  tn.container = tv
                }
              }
              tv.engine.invalidateInlineSegments()
            }
            (containerNode.view as? Element)?.invalidateLayout()
          }

          // create afterContainer for the right slice (reference + following text nodes)
          var afterContainer: Node? = null
          if (rightSlice.isNotEmpty()) {
            afterContainer = getOrCreateAnonymousTextContainer(append = false, checkLast = false)
            // must be linked before attributes.sync() below (inherits via node.parent)
            afterContainer.parent = this
            afterContainer.children.clear()
            for (n in rightSlice) {
              afterContainer.children.add(n)
              n.parent = afterContainer
              (afterContainer.view as? TextView)?.let { tv ->
                (n as? TextNode)?.let {
                  n.attributes.sync(tv.style)
                  n.container = tv
                }
              }
            }
            (afterContainer.view as? TextView)?.engine?.invalidateInlineSegments()
            (afterContainer.view as? TextView)?.invalidateLayout()
          }

          // Replace in this.children so that final order = [ ... leftContainer? , child, afterContainer? ]
          if (leftSlice.isNotEmpty()) {
            // containerNode already at containerIndexInParent represents left
            val insertPos = containerIndexInParent + 1
            children.add(insertPos, child)
            child.parent = this
            if (afterContainer != null) {
              children.add(insertPos + 1, afterContainer)
              // add view for after-container
              NodeUtils.addView(this, afterContainer.view as? View)
            }
          } else {
            // no left — replace original containerNode with child (and maybe afterContainer)
            val replacePos = containerIndexInParent
            children.removeAt(replacePos)
            children.add(replacePos, child)
            child.parent = this
            if (afterContainer != null) {
              children.add(replacePos + 1, afterContainer)
              if (afterContainer.nativePtr != 0L) {
                NativeHelpers.nativeNodeAddChild(
                  mason.nativePtr,
                  nativePtr,
                  afterContainer.nativePtr
                )
              }
              NodeUtils.addView(this, afterContainer.view as? View)
            } else {
              // nothing left and nothing right -> container removed
              NodeUtils.removeView(this, containerNode.view as? View)
            }
          }

          // ensure all affected nodes are invalidated so layout recomputes correctly
          (containerNode.view as? Element)?.invalidateLayout()
          (afterContainer?.view as? Element)?.invalidateLayout()
          (child.view as? Element)?.invalidateLayout()

          // Single invalidation pass
          invalidateOnAttach(child)

          // sync views/native tree once using the updated children vector
          NodeUtils.syncNode(this, children)
          // ensure child view is added, then sync
          NodeUtils.addView(this, child.view as? View)
          NodeUtils.syncNode(this, children)
          if (!style.inBatch) {
            (view as? Element)?.invalidateLayout()
          }
          NodeUtils.invalidateLayout(this)
          return
        }
      }
    }

    // Default: simple insert at index among author children (non-text splitting cases)
    val insertIndex = children.indexOf(reference).takeIf { it >= 0 } ?: index
    val pos = insertIndex.coerceAtLeast(0).coerceAtMost(children.size)
    children.add(pos, child)
    child.parent = this
    if (child.view is View) {
      NodeUtils.addView(this, child.view as? View)
    }
    if (child.nativePtr != 0L) {
      var nativePos = 0
      for (i in 0 until pos) {
        if (children[i].nativePtr != 0L) nativePos++
      }
      NativeHelpers.nativeNodeAddChildAt(mason.nativePtr, nativePtr, child.nativePtr, nativePos)
    }

    // A non-text child (e.g. a Br) changes the parent's composed text —
    // rebuild the inline segment cache when the parent renders text.
    textHost?.engine?.invalidateInlineSegments()

    invalidateOnAttach(child)

    NodeUtils.invalidateLayout(this)
  }

  fun removeChildAt(index: Int): Node? {
    if (index < 0) {
      return null
    }
    val children = getChildren()
    if (index >= children.size) {
      return null
    }
    if (establishesInlineRuns()) {
      val author = children.toMutableList()
      val removed = author.removeAt(index)
      detachForRebuild(removed)
      normalizeInlineRuns(author)
      NodeUtils.invalidateLayout(this)
      TextEngine.recheckPreparedTextOnDetach(this, removed)
      return removed
    }
    return removeAuthorChild(children[index])
  }

  private fun removeAuthorChild(reference: Node): Node? {
    val idx =
      reference.layoutParent?.children?.indexOf(reference)?.takeIf { it > -1 } ?: return null
    val layoutParent = reference.layoutParent
    val removed = layoutParent?.children?.removeAt(idx) ?: return null
    if (removed is TextNode) {
      removed.container?.engine?.invalidateInlineSegments()
      removed.container = null
      // Drop an anonymous container left empty, so it doesn't stay behind as a 0x0 box.
      if (layoutParent !== this && layoutParent.isAnonymous && layoutParent.children.isEmpty()) {
        children.remove(layoutParent)
        NodeUtils.removeView(this, layoutParent.view as? View)
        layoutParent.parent = null
        NodeUtils.syncNode(this, children)
        computeCacheDirty = true
        NodeUtils.invalidateLayout(this)
      }
    } else {
      // Use `this` (the node whose children vector was updated) as the
      // parent when removing the platform View. Passing `reference.parent`
      // could be ambiguous in anonymous/container scenarios and may leave
      // views attached to the wrong ViewGroup.
      NodeUtils.removeView(this, removed.view as? View)
      if (removed.nativePtr != 0L) {
        val ref = NativeHelpers.nativeNodeRemoveChild(mason.nativePtr, layoutParent.nativePtr, removed.nativePtr)
        if (ref != 0L) {
          NativeHelpers.nativeNodeDestroy(ref)
        }
      }
      removed.parent = null
      (removed.view as? Element)?.onNodeDetached()
      // Removing a non-text child (e.g. a Br) changes the parent's composed
      // text — rebuild the inline segment cache when the parent renders text.
      textHost?.engine?.invalidateInlineSegments()
      NodeUtils.invalidateLayout(this)
    }
    TextEngine.recheckPreparedTextOnDetach(this, removed)
    return removed
  }

  /** As a layout root, fill the offered width like a block-level box (a list row). */
  var stretchRoot = false
    set(value) {
      // Rust holds the lock during compute; a later call sets it.
      if (field == value || mason.inCompute) return
      field = value
      NativeHelpers.nativeNodeSetStretchRoot(mason.nativePtr, nativePtr, value)
      computeCacheDirty = true
    }

  private var stretchedByHost = false

  /** A root whose host settles its width fills it, whatever its display is. A list row always does. */
  internal fun stretchToHost(widthMode: Int, width: Int) {
    val fills = widthMode == MeasureSpec.EXACTLY && width > 0
    if (fills == stretchedByHost || fills && stretchRoot) return
    stretchRoot = fills
    stretchedByHost = stretchRoot
  }

  @JvmOverloads
  fun dirty(force: Boolean = false) {
    markSubtreeDirty()
    // During compute Rust holds the lock — skip JNI to avoid deadlock
    if (mason.inCompute) {
      computeCacheDirty = true
      return
    }
    if (!force && dirtyMarkedEpoch == mason.computeEpoch) {
      computeCacheDirty = true
      return
    }
    dirtyMarkedEpoch = mason.computeEpoch
    NativeHelpers.nativeNodeMarkDirty(mason.nativePtr, nativePtr)
    computeCacheDirty = true
  }

  fun isDirty(): Boolean {
    if (mason.inCompute) {
      return true
    }
    return NativeHelpers.nativeNodeDirty(mason.nativePtr, nativePtr)
  }

  fun getChildCount(): Int {
    return children.size
  }

  fun setMeasureFunction(measure: MeasureFunc) {
    val func = MeasureFuncImpl(WeakReference(measure))
    measureFunc = measure
    NativeHelpers.nativeNodeSetContext(
      mason.nativePtr, nativePtr, func.objectId
    )
    measureFuncImpl = func
  }

  fun removeMeasureFunction() {
    NativeHelpers.nativeNodeRemoveContext(mason.nativePtr, nativePtr)
    measureFunc = object : MeasureFunc {
      override fun measure(
        knownWidth: Float, knownHeight: Float,
        availableWidth: Float, availableHeight: Float
      ): Long {
        val view = this@Node.view as? View
        val width = knownWidth.takeIf { it > 0 } ?: view?.measuredWidth?.toFloat() ?: 0f
        val height = knownHeight.takeIf { it > 0 } ?: view?.measuredHeight?.toFloat() ?: 0f
        return MeasureOutput.make(width, height)
      }
    }

    val func = MeasureFuncImpl(WeakReference(measureFunc))

    NativeHelpers.nativeNodeSetContext(mason.nativePtr, nativePtr, func.objectId)
    measureFuncImpl = func

  }

  fun removeChild(child: Node): Node? {
    if (children.isEmpty()) {
      return null
    }
    if (establishesInlineRuns()) {
      val idx = getChildren().indexOf(child).takeIf { it > -1 } ?: return null
      return removeChildAt(idx)
    }
    if (!child.isAnonymous && child.layoutParent === this) {
      return removeAuthorChild(child)
    }
    val nodes = getChildren()
    val idx = nodes.indexOf(child).takeIf { it > -1 } ?: return null
    return removeChildAt(idx)
  }

  fun removeChildren() {
    children.forEach {
      // Recursively clean up the entire subtree first so Rust-side
      // grandchild nodes are properly detached and eligible for cleanup.
      it.removeChildren()

      it.parent = null
      (it.view as? Element)?.onNodeDetached()
      (it.view as? View)?.let { view ->
        when (this.view) {
          is org.nativescript.mason.masonkit.View -> {
            (this.view as org.nativescript.mason.masonkit.View).removeView(view)
          }

          is Scroll -> {
            (this.view as Scroll).removeView(view)
          }

          is ViewGroup -> {
            (this.view as ViewGroup).removeView(view)
          }
        }
      }
    }

    // Detach children on the Rust side BEFORE clearing the list,
    // so that node cleanup sees has_parent=false and can release styles.
    if (nativePtr != 0L) {
      NativeHelpers.nativeNodeRemoveChildren(mason.nativePtr, nativePtr)
    }

    children.clear()
    updateItemization()
    dirty()
  }

  private var mAttributes: TextDefaultAttributes? = null

  internal val attributes: TextDefaultAttributes
    get() {
      if (mAttributes == null) {
        mAttributes = TextDefaultAttributes.empty()
      }
      return mAttributes!!
    }
}


internal fun Node.getDefaultAttributes(): TextDefaultAttributes {
  attributes.sync(style)
  return attributes
}

/** Flags for [Node.touchAction], as CSS `touch-action` names them. */
object TouchAction {
  const val PAN_X = 1
  const val PAN_Y = 2
  const val PINCH_ZOOM = 4
  const val AUTO = PAN_X or PAN_Y or PINCH_ZOOM
}
