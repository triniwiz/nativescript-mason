package org.nativescript.mason.masonkit

import android.content.Context
import android.graphics.Canvas
import android.util.AttributeSet
import android.view.ViewGroup
import androidx.core.graphics.withSave
import org.nativescript.mason.masonkit.enums.Overflow
import java.util.Collections
import java.util.WeakHashMap
import kotlin.math.min

/**
 * A single-view scrolling container backed by the Mason layout engine.
 *
 * Children are added directly to this view; there is no inner scroll-root.
 * Layout computation is driven by the Rust engine via [computeAndLayout],
 * and the resulting content dimensions are forwarded to [TwoDScrollView]'s
 * [scrollContentWidth] / [scrollContentHeight] for scroll-range calculations.
 */
class Scroll @JvmOverloads constructor(
  context: Context, attrs: AttributeSet? = null, defStyleAttr: Int = 0, override: Boolean = false
) : TwoDScrollView(context, attrs), Element, StyleChangeListener, OrdersChildren {

  override lateinit var node: Node

  override fun getAlpha(): Float = (if (::node.isInitialized) node.fade else null) ?: super.getAlpha()

  override fun setAlpha(alpha: Float) =
    if (::node.isInitialized) Opacity.set(node, this, alpha) { super.setAlpha(it) } else super.setAlpha(alpha)

  override val view: android.view.View
    get() = this

  override val style: Style
    get() = node.style

  // Effective scroll enable — updated after measurement for `auto` mode.
  private var _enableScrollX: Boolean = false
  private var _enableScrollY: Boolean = false

  override var enableScrollX: Boolean
    get() = _enableScrollX
    set(value) { _enableScrollX = value }

  override var enableScrollY: Boolean
    get() = _enableScrollY
    set(value) { _enableScrollY = value }

  // Mason's applyLayoutFlat positions every child; FrameLayout.onLayout would reset them to (0, 0).
  override val layoutChildrenInSuper: Boolean
    get() = false

  private fun isScrollableX(): Boolean {
    return node.style.values.get(StyleKeys.OVERFLOW_X) == Overflow.Scroll.value
  }

  private fun isScrollableY(): Boolean {
    return node.style.values.get(StyleKeys.OVERFLOW_Y) == Overflow.Scroll.value
  }

  private fun isAutoX(): Boolean {
    return node.style.values.get(StyleKeys.OVERFLOW_X) == Overflow.Auto.value
  }

  // False for HTML block elements, which reuse this class but keep web `visible`.
  var visibleOverflowScrolls = true

  // With visibleOverflowScrolls, default `visible` on Y acts as `auto`. Horizontal
  // stays non-scrolling. Explicit `hidden`/`clip`/`scroll` override.
  private fun isAutoY(): Boolean {
    val v = node.style.values.get(StyleKeys.OVERFLOW_Y)
    return v == Overflow.Auto.value || (visibleOverflowScrolls && v == Overflow.Visible.value)
  }

  constructor(context: Context, mason: Mason) : this(ThemelessContext.themed(context), null, 0, true) {
    node = mason.createNode().apply {
      view = this@Scroll
    }
    node.style.setStyleChangeListener(this)
  }

  // position: sticky descendants of this scroll container — see MasonPositioning.kt.
  private val stickyDescendants: MutableSet<android.view.View> = Collections.newSetFromMap(WeakHashMap())

  fun registerSticky(view: android.view.View) {
    stickyDescendants.add(view)
  }

  init {
    if (!override) {
      if (!::node.isInitialized) {
        node = Mason.shared.createNode().apply {
          view = this@Scroll
        }
        node.style.setStyleChangeListener(this)
      }
    }
    clipChildren = false
    clipToPadding = false
    if (android.os.Build.VERSION.SDK_INT >= 30) importantForContentCapture = android.view.View.IMPORTANT_FOR_CONTENT_CAPTURE_NO
    setScrollChangeListner(object : TwoDScrollView.ScrollChangeListener {
      override fun onScrollChanged(view: android.view.View?, x: Int, y: Int, oldx: Int, oldy: Int) {
        MasonPositioning.recomputeSticky(this@Scroll, stickyDescendants)
        Background.invalidateFixedDescendants(this@Scroll)
        if (node.listensForScroll) {
          scrolledSinceEvent = true
          scrolledSinceEnd = true
          queueScrollEvents()
        }
      }
    })
  }

  // Scroll event state, used once the node has a scroll listener.
  private var scrollEventQueued = false
  private var scrolledSinceEvent = false
  private var scrolledSinceEnd = false

  private val fireScrollEvents = Runnable {
    scrollEventQueued = false
    val mason = node.mason
    if (!mason.hasListener(node, "scroll") && !mason.hasListener(node, "scrollend")) {
      // All listeners were removed.
      node.listensForScroll = false
      scrolledSinceEvent = false
      scrolledSinceEnd = false
      return@Runnable
    }
    if (scrolledSinceEvent) {
      scrolledSinceEvent = false
      mason.dispatchAtTarget(org.nativescript.mason.masonkit.events.Event("scroll").apply { target = this@Scroll })
    }
    if (scrolledSinceEnd && !isScrollInMotion) {
      scrolledSinceEnd = false
      mason.dispatchAtTarget(org.nativescript.mason.masonkit.events.Event("scrollend").apply { target = this@Scroll })
    }
  }

  // Coalesces this message loop turn's offset changes into one "scroll".
  private fun queueScrollEvents() {
    if (scrollEventQueued) return
    scrollEventQueued = true
    post(fireScrollEvents)
  }

  // Scrolling took the touch over, as a browser does: pointers inside are cancelled.
  override fun onDragStarted() {
    PointerDispatch.cancelInside(this)
  }

  override fun onScrollMotionEnded() {
    if (node.listensForScroll && scrolledSinceEnd) queueScrollEvents()
  }

  override fun onChange(low: Long, high: Long) {
    Node.invalidateDescendantTextViews(node, low, high)
  }

  // A <summary> reads as a button that expands or collapses its details (see Details).
  override fun onInitializeAccessibilityNodeInfo(info: android.view.accessibility.AccessibilityNodeInfo) {
    withoutDelegateWhileNoService { super.onInitializeAccessibilityNodeInfo(info) }
    Details.onInitializeAccessibilityNodeInfo(this, info)
  }

  override fun performAccessibilityAction(action: Int, arguments: android.os.Bundle?): Boolean =
    Details.performAccessibilityAction(this, action, arguments) || super.performAccessibilityAction(action, arguments)

  override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
    style.mBackground?.layers?.forEach {
      it.shader = null
      it.shaderWidth = -1
      it.shaderHeight = -1
    }
    style.invalidateBorderRendererSize()
    style.onViewSizeChanged(this)
    super.onSizeChanged(w, h, oldw, oldh)
  }

  // The mask and clip-path cover the whole draw: own box, content and children (see Mask.kt).
  override fun draw(canvas: Canvas) {
    val save = beginMask(this, style, canvas)
    super.draw(canvas)
    endMask(style, canvas, save)
  }

  // A touch outside the clip-path passes through to what's beneath (see ClipPath.kt).
  override fun dispatchTouchEvent(ev: android.view.MotionEvent): Boolean =
    dispatchMasonTouch(ev) { super.dispatchTouchEvent(it) }

  override fun dispatchHoverEvent(event: android.view.MotionEvent): Boolean =
    dispatchMasonHover(event) { super.dispatchHoverEvent(it) }

  // A descendant's text moved or changed: a text-clipped background paints through it.
  override fun onDescendantInvalidated(child: android.view.View, target: android.view.View) {
    super.onDescendantInvalidated(child, target)
    ViewUtils.repaintIfTextClipped(this, style)
  }

  override fun drawChild(canvas: Canvas, child: android.view.View, drawingTime: Long): Boolean =
    drawChildAndOutline(style, canvas, child) { super.drawChild(canvas, child, drawingTime) }

  override fun dispatchDraw(canvas: Canvas) {
    ViewUtils.dispatchDraw(this, canvas, style, beforeChildren = { c ->
      c.withSave {
        clipScrollViewport(this)
        ViewUtils.drawChildrenOutsetShadows(this@Scroll, this)
      }
    }) {
      it.withSave {
        clipScrollViewport(this)
        // `<ul>`/`<ol>` are ordinary block containers, so with Div extending
        // Scroll a list is a Scroll too — markers have to be drawn here as well
        // as in View, or every bullet silently disappears.
        ListMarkers.draw(this@Scroll, style, this)
        super.dispatchDraw(this)
        Outline.flush(style, this)
      }
    }
  }

  private fun clipScrollViewport(canvas: Canvas) {
    if (!enableScrollX && !enableScrollY) return

    val left = scrollX + paddingLeft
    val top = scrollY + paddingTop
    val right = scrollX + width - paddingRight
    val bottom = scrollY + height - paddingBottom

    if (right > left && bottom > top) {
      canvas.clipRect(left, top, right, bottom)
    }
  }

  // addView: manage Mason node tree, then delegate to FrameLayout

  private val paintOrder = PaintOrder(this)

  override fun childOrderChanged() {
    paintOrder.invalidate()
    isChildrenDrawingOrderEnabled = true
    invalidate()
  }

  override fun onViewAdded(child: android.view.View) {
    super.onViewAdded(child)
    if (paintOrder.affectedBy(child)) childOrderChanged()
  }

  override fun onViewRemoved(child: android.view.View) {
    super.onViewRemoved(child)
    if (paintOrder.isActive) childOrderChanged()
  }

  override fun paintedAt(position: Int): Int = paintOrder.childAt(position)

  override fun getChildDrawingOrder(childCount: Int, drawingPosition: Int): Int = paintOrder.childAt(drawingPosition)

  override fun addView(child: android.view.View) {
    child ?: return
    if (child == this) return
    val childNode = if (child is Element) child.node else node.mason.nodeForView(child)
    if (node.suppressChildOps > 0) { super.addView(child); return }
    if (childNode.parent == node) { if (childNode.layoutParent === node) super.addView(child); return }
    node.appendChild(childNode)
  }

  override fun addView(child: android.view.View, index: Int) {
    child ?: return
    val childNode = if (child is Element) child.node else node.mason.nodeForView(child)
    if (node.suppressChildOps > 0) { super.addView(child, index); return }
    if (childNode.parent == node) { if (childNode.layoutParent === node) super.addView(child, index); return }
    node.addChildAt(childNode, index)
  }

  override fun addView(child: android.view.View, params: ViewGroup.LayoutParams) {
    child ?: return
    val childNode = if (child is Element) child.node else node.mason.nodeForView(child)
    if (node.suppressChildOps > 0) { super.addView(child, params); return }
    if (childNode.parent == node) { if (childNode.layoutParent === node) super.addView(child, params); return }
    node.appendChild(childNode)
  }

  override fun addView(child: android.view.View, index: Int, params: ViewGroup.LayoutParams) {
    child ?: return
    val childNode = if (child is Element) child.node else node.mason.nodeForView(child)
    if (node.suppressChildOps > 0) { super.addView(child, index, params); return }
    if (childNode.parent == node) { if (childNode.layoutParent === node) super.addView(child, index, params); return }
    node.addChildAt(childNode, index)
  }

  // removeView is the inverse of addView — drop the mason node (which detaches
  // the android view under suppression via NodeUtils.removeView) so removals
  // don't orphan the node and leave stale layout slots.

  override fun removeView(view: android.view.View?) {
    view ?: return
    val childNode = if (view is Element) view.node else node.mason.nodeForView(view)
    if (node.suppressChildOps > 0) { super.removeView(view); return }
    if (childNode.parent == node) {
      node.removeChild(childNode)
      return
    }
    super.removeView(view)
  }

  override fun removeViewAt(index: Int) {
    if (node.suppressChildOps > 0) { super.removeViewAt(index); return }
    node.removeChildAt(index)
  }

  // Measurement

  override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
    val specWidth = MeasureSpec.getSize(widthMeasureSpec)
    val specHeight = MeasureSpec.getSize(heightMeasureSpec)
    val specWidthMode = MeasureSpec.getMode(widthMeasureSpec)
    val specHeightMode = MeasureSpec.getMode(heightMeasureSpec)

    if (parent !is Element) {
      if (!node.mason.inCompute) {
        node.stretchToHost(specWidthMode, specWidth)
        val widthArg = View.mapMeasureSpec(specWidthMode, specWidth).value
        // Only a vertical scroll container measures its content at an unbounded height; a
        // non-scrolling block root lays out in the height it's given, as View does.
        val heightArg = if (isScrollableY() || isAutoY()) -2f else View.mapHeightSpecArg(specHeightMode, specHeight)
        node.lastRootWidthArg = widthArg
        node.lastRootHeightArg = heightArg
        val stale = node.computeStale(widthArg, heightArg)

        computeAndLayout(widthArg, heightArg)
        if (stale) invalidateForeignHost()

        if (node.layoutTree.nodeCount == 0) {
          setMeasuredDimension(0, 0)
          return
        }

        applyComputedMeasure(specWidthMode, specWidth, specHeightMode, specHeight)
      } else {
        val heightArg = View.mapHeightSpecArg(specHeightMode, specHeight)
        computeNestedRootLater(
          View.mapMeasureSpec(specWidthMode, specWidth).value,
          heightArg
        )
        if (node.layoutTree.nodeCount == 0) {
          // never computed: no valid size to report yet — fall back to the
          // spec sizes; the deferred pass corrects them once it runs
          setMeasuredDimension(specWidth, specHeight)
        } else {
          applyComputedMeasure(specWidthMode, specWidth, specHeightMode, specHeight)
        }
      }
    } else {
      setMeasuredDimension(specWidth, specHeight)
    }
  }

  /**
   * Clamp the last computed size to the measure specs and report it, refreshing
   * scroll state to match. Shared by the post-compute path and the
   * deferred-compute path (a stale computed size must not exceed an AT_MOST
   * spec while the deferred pass is pending).
   */
  private fun applyComputedMeasure(specWidthMode: Int, specWidth: Int, specHeightMode: Int, specHeight: Int) {
    val computedW = node.computedWidth.toInt()
    val computedH = node.computedHeight.toInt()

    val measuredW = if (specWidthMode == MeasureSpec.EXACTLY) specWidth else computedW
    val measuredH = when (specHeightMode) {
      MeasureSpec.EXACTLY -> specHeight
      MeasureSpec.AT_MOST -> if (specHeight == 0) computedH else min(specHeight, computedH)
      else -> computedH
    }

    updateScrollState(measuredW, measuredH)

    setMeasuredDimension(measuredW, measuredH)
  }

  /**
   * Update [_enableScrollX], [_enableScrollY], [scrollContentWidth], and
   * [scrollContentHeight] from the current layout-tree data.  Called after
   * the layout engine has computed this node.
   */
  internal fun updateScrollState(viewportW: Int = -1, viewportH: Int = -1) {
    val computedW = node.computedWidth.toInt()
    val computedH = node.computedHeight.toInt()

    // Read through layoutTreeRef, not the node's own (often-empty) layoutTree
    // — when this Scroll is nested under an Element parent, its geometry
    // lives in the ancestor's flat tree, not its own.
    val nv = node.layoutTreeRef.cursor
    nv.pointTo(node.layoutTreeIndex)
    val cw = nv.contentWidth.toInt()
    val ch = nv.contentHeight.toInt()

    // For a height:auto container computedH == contentH, so comparing them would
    // never report overflow. Use the actual laid-out viewport size instead.
    val vpW = when { viewportW >= 0 -> viewportW; width > 0 -> width; else -> computedW }
    val vpH = when { viewportH >= 0 -> viewportH; height > 0 -> height; else -> computedH }

    // Taffy content size (cw/ch) excludes the container's own padding; the
    // scrollable region must include it (the computed box), else the bottom
    // padding is unreachable. Use the larger of content size and computed box.
    val fullW = maxOf(cw, computedW)
    val fullH = maxOf(ch, computedH)

    val enableX = isScrollableX() || (isAutoX() && fullW > vpW)
    val enableY = isScrollableY() || (isAutoY() && fullH > vpH)
    setScrollContent(if (enableX) maxOf(fullW, vpW) else vpW, if (enableY) maxOf(fullH, vpH) else vpH)
    _enableScrollX = enableX
    _enableScrollY = enableY
  }

  /**
   * Sets the scrolled content's size. vertical-rl content starts at the right (mason-core moves
   * its left overflow into the content box): the horizontal offset keeps its distance from the
   * end, starting there, applied on the next layout.
   */
  internal fun setScrollContent(width: Int, height: Int) {
    if (scrollFromEnd < 0 && width != scrollContentWidth && scrollsFromRight) {
      scrollFromEnd = maxScrollX - scrollX
    }
    scrollContentWidth = width
    scrollContentHeight = height
  }

  override val scrollsFromRight: Boolean
    get() = style.scrollsFromRight

  // Content that starts at the right: the scroll offset's distance from the right end, kept until the next layout
  // places it; -1 when none is pending.
  private var scrollFromEnd = -1

  // Layout

  override fun onAttachedToWindow() {
    super.onAttachedToWindow()
    if (parent !is Element) {
      ViewUtils.holdInitialFocus(this)
    }
  }

  override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
    // Run base TwoDScrollView logic (focus, scroll-position clamping).
    super.onLayout(changed, l, t, r, b)

    if (parent !is Element) {
      // Only re-read the layout from Rust if we don't already have a
      // valid cached layout tree (computeAndLayout populates it during
      // onMeasure).  Re-reading via layoutFlat() can pick up stale Rust
      // state when spurious layout passes occur.
      if (node.layoutTree.nodeCount == 0) {
        layoutFlat()
      }
      if (node.layoutTree.nodeCount != 0) {
        applyLayoutFlat(node, node.layoutTree)
      }
    } else {
      // When laid out by a parent Element, the parent computed our layout.
      if (node.layoutTree.nodeCount > 0) {
        updateScrollState(r - l, b - t)
      }
    }

    val fromEnd = scrollFromEnd
    scrollFromEnd = -1
    when {
      hasPendingScroll -> applyPendingScroll()
      fromEnd >= 0 -> scrollTo(maxScrollX - fromEnd, scrollY)
      else -> scrollTo(scrollX, scrollY)
    }
    snapAfterLayout()
  }

  override fun generateDefaultLayoutParams(): LayoutParams {
    return LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
  }
}
