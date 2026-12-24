package org.nativescript.mason.masonkit

import android.content.Context
import android.graphics.Canvas
import android.util.AttributeSet
import android.util.SparseArray
import android.util.TypedValue
import android.view.MotionEvent
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams
import androidx.core.content.withStyledAttributes
import androidx.core.util.size
import com.google.gson.ExclusionStrategy
import com.google.gson.FieldAttributes
import com.google.gson.GsonBuilder
import org.nativescript.fontmanager.FontFace
import org.nativescript.mason.masonkit.enums.AlignContent
import org.nativescript.mason.masonkit.enums.AlignItems
import org.nativescript.mason.masonkit.enums.AlignSelf
import org.nativescript.mason.masonkit.enums.Direction
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.FlexDirection
import org.nativescript.mason.masonkit.enums.FlexWrap
import org.nativescript.mason.masonkit.enums.GridAutoFlow
import org.nativescript.mason.masonkit.enums.JustifyContent
import org.nativescript.mason.masonkit.enums.JustifyItems
import org.nativescript.mason.masonkit.enums.JustifySelf
import org.nativescript.mason.masonkit.enums.ListStyleType
import org.nativescript.mason.masonkit.enums.Overflow
import org.nativescript.mason.masonkit.enums.Position
import org.nativescript.mason.masonkit.enums.TextType
import kotlin.math.max
import kotlin.math.roundToInt

open class View @JvmOverloads constructor(
  context: Context, attrs: AttributeSet? = null, defStyleAttr: Int = 0, override: Boolean = false
) : ViewGroup(context, attrs, defStyleAttr), Element, StyleChangeListener {

  override lateinit var node: Node

  // private set
  override val style: Style
    get() = node.style

  override val view: android.view.View
    get() = this

  private var nodes: MutableMap<android.view.View, Node>? = null


  constructor(context: Context, mason: Mason) : this(ThemelessContext.wrap(context), null, 0, true) {
    node = mason.createNode().apply {
      view = this@View
    }
    node.style.setStyleChangeListener(this)
  }

  private val zSortedChildren = mutableListOf<android.view.View>()

  init {
    if (!override) {
      if (!::node.isInitialized) {
        node = Mason.shared.createNode().apply {
          view = this@View
        }
        node.style.setStyleChangeListener(this)
      }
    }
    // css visible default
    clipChildren = false
    clipToPadding = false

    isChildrenDrawingOrderEnabled = false
    if (android.os.Build.VERSION.SDK_INT >= 30) importantForContentCapture = android.view.View.IMPORTANT_FOR_CONTENT_CAPTURE_NO
  }


  override fun onViewAdded(child: android.view.View) {
    super.onViewAdded(child)
    if (hasZIndexedChildren || zIndexOf(child) != 0) {
      rebuildZOrderSafe()
    }
  }

  override fun onViewRemoved(child: android.view.View) {
    super.onViewRemoved(child)
    if (hasZIndexedChildren) {
      rebuildZOrderSafe()
    }
  }

  private var inMutation = false
  private var hasZIndexedChildren = false

  private fun rebuildZOrderSafe() {
    if (inMutation) return
    inMutation = true
    rebuildZOrder()
    inMutation = false
  }

  private fun onChildStructureChangedSafe() {
    if (!hasZIndexedChildren) return
    rebuildZOrderSafe()
  }

  internal fun onChildZIndexChanged() {
    hasZIndexedChildren = true
    rebuildZOrder()
    invalidate()
  }

  private fun rebuildZOrder() {
    zSortedChildren.clear()
    var hasZ = false
    for (i in 0 until childCount) {
      val child = getChildAt(i)
      zSortedChildren.add(child)
      if (zIndexOf(child) != 0) hasZ = true
    }
    // Nearly every container has no z-index at all: keep tree order and let
    // ViewGroup draw natively instead of asking getChildDrawingOrder per child.
    isChildrenDrawingOrderEnabled = hasZ
    hasZIndexedChildren = hasZ
    if (hasZ) {
      // sortBy is stable, so equal z-indices keep tree order without an
      // indexOfChild() scan per comparison.
      zSortedChildren.sortBy { zIndexOf(it) }
    } else {
      zSortedChildren.clear()
    }
  }

  private fun zIndexOf(view: android.view.View): Int {
    val el = view as? Element ?: return 0
    return if (el.node.nativePtr == 0L || !el.style.isValueInitialized) 0 else el.style.zIndex
  }


  override fun getChildDrawingOrder(childCount: Int, drawingPosition: Int): Int {
    val view = zSortedChildren.getOrNull(drawingPosition) ?: return drawingPosition
    return indexOfChild(view)
  }


  override fun dispatchTouchEvent(ev: MotionEvent): Boolean = dispatchMasonTouch(ev) { event ->
    // higher zIndex should receive touch first
    if (hasZIndexedChildren) {
      for (i in zSortedChildren.size - 1 downTo 0) {
        val child = zSortedChildren[i]
        if (child.visibility != VISIBLE) continue
        if (dispatchToChild(child, event)) return@dispatchMasonTouch true
      }
    }
    super.dispatchTouchEvent(event)
  }

  override fun onTouchEvent(event: MotionEvent): Boolean {
    ViewUtils.focusBeforeClick(this, event)
    return super.onTouchEvent(event)
  }

  override fun dispatchHoverEvent(event: MotionEvent): Boolean =
    dispatchMasonHover(event) { super.dispatchHoverEvent(it) }

  private fun dispatchToChild(child: android.view.View, ev: MotionEvent): Boolean {
    // Check if the touch point is within the child's bounds (standard Android behavior)
    val x = ev.x + scrollX
    val y = ev.y + scrollY
    if (x < child.left || x >= child.right || y < child.top || y >= child.bottom) {
      return false
    }

    val offsetX = scrollX - child.left
    val offsetY = scrollY - child.top

    ev.offsetLocation(offsetX.toFloat(), offsetY.toFloat())
    val handled = child.dispatchTouchEvent(ev)
    ev.offsetLocation(-offsetX.toFloat(), -offsetY.toFloat())

    return handled
  }


  // A <summary> reads as a button that expands or collapses its details (see Details).
  override fun onInitializeAccessibilityNodeInfo(info: android.view.accessibility.AccessibilityNodeInfo) {
    withoutDelegateWhileNoService { super.onInitializeAccessibilityNodeInfo(info) }
    Details.onInitializeAccessibilityNodeInfo(this, info)
  }

  override fun performAccessibilityAction(action: Int, arguments: android.os.Bundle?): Boolean =
    Details.performAccessibilityAction(this, action, arguments) || super.performAccessibilityAction(action, arguments)

  override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
    // Skip expensive work when size hasn't actually changed
    if (w != oldw || h != oldh) {
      style.mBackground?.layers?.let { layers ->
        for (i in layers.indices) {
          val layer = layers[i]
          layer.shader = null
          layer.shaderWidth = -1
          layer.shaderHeight = -1
        }
      } // force rebuild on next draw
      style.invalidateBorderRendererSize()
      try {
        style.onElementSizeChanged(this)
      } catch (_: Exception) {
      }
    }
    super.onSizeChanged(w, h, oldw, oldh)
  }


  private val drawOutsetShadows: (Canvas) -> Unit = { c ->
    // Draw children's outset box shadows at parent level so they can extend
    // beyond child bounds — after this view's own background/border (see
    // ViewUtils.render) so an opaque parent background can't paint over them.
    ViewUtils.drawChildrenOutsetShadows(this, c)
  }

  private val drawMarkersAndChildren: (Canvas) -> Unit = { c ->
    // Draw list markers for HTML <li> children before drawing children,
    // so markers appear in the parent's padding zone (left of the content area).
    ListMarkers.draw(this, style, c)
    super.dispatchDraw(c)
    Outline.flush(style, c)
  }

  // The mask and clip-path cover the whole draw: own box, content and children (see Mask.kt).
  override fun draw(canvas: Canvas) {
    val save = beginMask(this, style, canvas)
    super.draw(canvas)
    endMask(style, canvas, save)
  }

  // A descendant's text moved or changed: a text-clipped background paints through it.
  override fun onDescendantInvalidated(child: android.view.View, target: android.view.View) {
    super.onDescendantInvalidated(child, target)
    ViewUtils.repaintIfTextClipped(this, style)
  }

  override fun drawChild(canvas: Canvas, child: android.view.View, drawingTime: Long): Boolean =
    drawChildAndOutline(style, canvas, child) { super.drawChild(canvas, child, drawingTime) }

  override fun dispatchDraw(canvas: Canvas) {
    ViewUtils.dispatchDraw(
      this,
      canvas,
      style,
      beforeChildren = drawOutsetShadows,
      superDraw = drawMarkersAndChildren,
    )
  }

  /**
   * Calls ViewGroup.dispatchDraw directly, bypassing View's override.
   * Subclasses that override dispatchDraw with their own ViewUtils wrapping
   * can use this to draw children without double-wrapping.
   */
  protected fun dispatchDrawChildren(canvas: Canvas) {
    super.dispatchDraw(canvas)
    Outline.flush(style, canvas)
  }


  fun updateNodeAndStyle() {
    node.style.updateNativeStyle()
  }

  override fun onChange(low: Long, high: Long) {
    if (TextEngine.hasAnyTextFlags(low, high)) {
      Node.invalidateDescendantTextViews(node, low, high)
    }
    // Redraw self so parent-drawn markers (list items in padding zone) are updated.
    invalidate()
  }

//  fun setStyleFromString(style: String) {
//    try {
//      val parsedStyle = gson.fromJson(style, Style::class.java)
//      this.style = parsedStyle
//    } catch (_: Exception) {
//    }
//  }

  fun getStyleAsString(): String? {
    try {
      return gson.toJson(style)
    } catch (e: Exception) {
      e.printStackTrace()
    }
    return null
  }


  override fun onAttachedToWindow() {
    super.onAttachedToWindow()
    if (parent !is Element) {
      ViewUtils.holdInitialFocus(this)
    }
  }

  override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
    if (parent !is Element) {
      // Only re-read the layout from Rust if we don't already have a
      // valid cached layout tree (computeAndLayout populates it during
      // onMeasure). Re-reading via layoutFlat() can pick up stale Rust
      // state when spurious layout passes occur.
      if (node.layoutTree.nodeCount == 0) {
        layoutFlat()
      }
      if (node.layoutTree.nodeCount != 0) {
        applyLayoutFlat(node, node.layoutTree)
      }
    }
  }

  internal fun setMeasuredSize(width: Int, height: Int) = setMeasuredDimension(width, height)

  override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
    val specWidth = MeasureSpec.getSize(widthMeasureSpec)
    val specHeight = MeasureSpec.getSize(heightMeasureSpec)

    val specWidthMode = MeasureSpec.getMode(widthMeasureSpec)
    val specHeightMode = MeasureSpec.getMode(heightMeasureSpec)

    if (parent !is Element) {
      if (!node.mason.inCompute) {
        // normal root measurement

        // Android's initial measure pass for an unsized root view sometimes
        // comes through as EXACTLY 0, which would force a zero-height layout
        // despite children having intrinsic size. Treat EXACTLY/0 as MaxContent
        // when acting as the root.
        node.stretchToHost(specWidthMode, specWidth)
        val widthArg = mapMeasureSpec(specWidthMode, specWidth).value
        val heightArg = mapHeightSpecArg(specHeightMode, specHeight)
        node.lastRootWidthArg = widthArg
        node.lastRootHeightArg = heightArg
        val stale = node.computeStale(widthArg, heightArg)

        computeAndLayout(
          widthArg,
          heightArg
        )
        if (stale) invalidateForeignHost()
        if (node.layoutTree.nodeCount == 0) {
          setMeasuredDimension(0, 0)
          return
        }
        setMeasuredDimension(node.computedWidth.toInt(), node.computedHeight.toInt())
      } else {
        val heightArg = mapHeightSpecArg(specHeightMode, specHeight)
        computeNestedRootLater(
          mapMeasureSpec(specWidthMode, specWidth).value,
          heightArg
        )
        // never computed (nodeCount == 0): no valid size to report yet — fall
        // back to the spec sizes; the deferred pass corrects them once it runs
        val empty = node.layoutTree.nodeCount == 0
        setMeasuredDimension(
          if (empty) specWidth else node.computedWidth.toInt(),
          if (empty) specHeight else node.computedHeight.toInt()
        )
      }
    } else {
      setMeasuredDimension(
        specWidth,
        specHeight,
      )
    }
  }

  // Public addView methods delegate to Node
  override fun addView(child: android.view.View?) {
    child ?: return

    // Get or create a node for any view
    val childNode = if (child is Element) {
      (child as Element).node
    } else {
      node.mason.nodeForView(child)
    }


    // If suppression is active we are in a platform-driven addView (from Node) — avoid mutating nodes.
    if (node.suppressChildOps > 0) {
      super.addView(child)
      return
    }


    if (childNode.parent == node) {
      // Only a direct layout child is attached here; an inline run draws its members.
      if (childNode.layoutParent === node) super.addView(child)
      return
    }

    node.appendChild(childNode)

    onChildStructureChangedSafe()
  }

  override fun addView(child: android.view.View?, index: Int) {
    child ?: return

    val childNode = if (child is Element) {
      (child as Element).node
    } else {
      node.mason.nodeForView(child)
    }


    // If suppression is active we are in a platform-driven addView (from Node) — avoid mutating nodes.
    if (node.suppressChildOps > 0) {
      super<ViewGroup>.addView(child, index)
      return
    }


    if (childNode.parent == node) {
      // Only a direct layout child is attached here; an inline run draws its members.
      if (childNode.layoutParent === node) super<ViewGroup>.addView(child, index)
      return
    }

    node.addChildAt(childNode, index)

    onChildStructureChangedSafe()
  }

  override fun addView(child: android.view.View?, params: ViewGroup.LayoutParams?) {
    child ?: return

    val childNode = if (child is Element) {
      (child as Element).node
    } else {
      node.mason.nodeForView(child)
    }

    // If suppression is active we are in a platform-driven addView (from Node) — avoid mutating nodes.
    if (node.suppressChildOps > 0) {
      super<ViewGroup>.addView(child, params)
      return
    }

    if (childNode.parent == node) {
      // Only a direct layout child is attached here; an inline run draws its members.
      if (childNode.layoutParent === node) super<ViewGroup>.addView(child, params)
      return
    }

    node.appendChild(childNode)

    onChildStructureChangedSafe()
  }

  override fun addView(child: android.view.View?, index: Int, params: ViewGroup.LayoutParams?) {
    child ?: return

    val childNode = if (child is Element) {
      (child as Element).node
    } else {
      node.mason.nodeForView(child)
    }

    // If suppression is active we are in a platform-driven addView (from Node) — avoid mutating nodes.
    if (node.suppressChildOps > 0) {
      super<ViewGroup>.addView(child, index, params)
      return
    }


    if (childNode.parent == node) {
      // Only a direct layout child is attached here; an inline run draws its members.
      if (childNode.layoutParent === node) super<ViewGroup>.addView(child, index, params)
      return
    }

    node.addChildAt(childNode, index)

    onChildStructureChangedSafe()
  }

  override fun removeView(view: android.view.View?) {
    view ?: return

    val childNode = if (view is Element) {
      (view as Element).node
    } else {
      node.mason.nodeForView(view)
    }

    // If suppression is active we are in a platform-driven removeView (from Node) — avoid mutating nodes.
    if (node.suppressChildOps > 0) {
      super.removeView(view)
      return
    }

    // Our mason child: removeChild detaches the Rust node and invalidates layout.
    // A raw super.removeView would orphan it, leaving stale slots / ghost backgrounds.
    if (childNode.parent == node) {
      node.removeChild(childNode)
      onChildStructureChangedSafe()
      return
    }

    // Not part of our mason subtree — plain android removal.
    super.removeView(view)

    onChildStructureChangedSafe()
  }

  override fun removeViewAt(index: Int) {
    // If suppression is active we are in a platform-driven addView (from Node) — avoid mutating nodes.
    if (node.suppressChildOps > 0) {
      super.removeViewAt(index)
      return
    }
    node.removeChildAt(index)

    onChildStructureChangedSafe()
  }

  fun removeChildren(){
    removeAllViews()
  }

  override fun removeAllViews() {
    // If suppression is active we are in a platform-driven addView (from Node) — avoid mutating nodes.
    if (node.suppressChildOps > 0) {
      super.removeAllViews()
      return
    }

    node.removeChildren()

    super.removeAllViews()

    invalidateLayout(false)

    onChildStructureChangedSafe()
  }

  override fun removeViewInLayout(view: android.view.View) {
    if (node.suppressChildOps > 0) {
      removeViewFromMasonTree(view, true)
    }
    super.removeViewInLayout(view)
  }

  override fun removeViews(start: Int, count: Int) {
    if (node.suppressChildOps > 0) {
      for (i in start until start + count) {
        removeViewFromMasonTree(getChildAt(i), false)
      }
    }
    super.removeViews(start, count)
  }

  override fun removeViewsInLayout(start: Int, count: Int) {
    if (node.suppressChildOps > 0) {
      for (i in start until start + count) {
        removeViewFromMasonTree(getChildAt(i), true)
      }
    }
    super.removeViewsInLayout(start, count)
  }

  override fun removeAllViewsInLayout() {
    if (node.suppressChildOps > 0) {
      val childCount = nodes?.size ?: 0
      for (i in 0 until childCount) {
        removeViewFromMasonTree(getChildAt(i), true)
      }
    }
    super.removeAllViewsInLayout()
  }

  private fun removeViewFromMasonTree(view: android.view.View, inLayout: Boolean) {
    nodes?.get(view)?.let { node ->
      val owner = node.parent as Node
      val count = owner.getChildCount()
      for (i in 0 until count) {
        owner.getChildAt(i)?.let {
          if (it == node) {
            owner.removeChildAt(i)
            return
          }
        }
      }
      node.view = null
      nodes?.remove(view)
      if (inLayout) {
        computeMaxContent()
      }
    }
  }

  protected fun applyLayoutParams(
    layoutParameters: LayoutParams, node: Node, view: android.view.View
  ) {
    val configuration = view.resources.configuration
    val background = view.background
    if (background != null) {
      val backgroundPadding = android.graphics.Rect()
      if (background.getPadding(backgroundPadding)) {
        node.style.padding = Rect(
          top = LengthPercentage.Points(backgroundPadding.top.toFloat()),
          right = LengthPercentage.Points(backgroundPadding.right.toFloat()),
          bottom = LengthPercentage.Points(backgroundPadding.bottom.toFloat()),
          left = LengthPercentage.Points(backgroundPadding.left.toFloat())
        )
      }
    }

    var borderLeft: LengthPercentage = LengthPercentage.Zero
    var borderRight: LengthPercentage = LengthPercentage.Zero
    var borderTop: LengthPercentage = LengthPercentage.Zero
    var borderBottom: LengthPercentage = LengthPercentage.Zero

    var width: Dimension = Dimension.Auto
    var height: Dimension = Dimension.Auto

    var paddingLeft: LengthPercentage = LengthPercentage.Zero
    var paddingRight: LengthPercentage = LengthPercentage.Zero
    var paddingTop: LengthPercentage = LengthPercentage.Zero
    var paddingBottom: LengthPercentage = LengthPercentage.Zero

    var marginLeft: LengthPercentageAuto = LengthPercentageAuto.Zero
    var marginRight: LengthPercentageAuto = LengthPercentageAuto.Zero
    var marginTop: LengthPercentageAuto = LengthPercentageAuto.Zero
    var marginBottom: LengthPercentageAuto = LengthPercentageAuto.Zero

    var minWidth: Dimension = Dimension.Auto
    var minHeight: Dimension = Dimension.Auto

    var maxWidth: Dimension = Dimension.Auto
    var maxHeight: Dimension = Dimension.Auto

    var insetLeft: LengthPercentageAuto = LengthPercentageAuto.Auto
    var insetRight: LengthPercentageAuto = LengthPercentageAuto.Auto
    var insetTop: LengthPercentageAuto = LengthPercentageAuto.Auto
    var insetBottom: LengthPercentageAuto = LengthPercentageAuto.Auto

    for (i in 0 until layoutParameters.numericAttributes.size) {
      val attribute: Int = layoutParameters.numericAttributes.keyAt(i)
      val value: Float = layoutParameters.numericAttributes.valueAt(i)

      when (attribute) {
        R.styleable.mason_mason_alignContent -> {
          node.style.alignContent = AlignContent.from(value.roundToInt().toByte())
        }

        R.styleable.mason_mason_alignItems -> {
          node.style.alignItems = AlignItems.from(value.roundToInt().toByte())
        }

        R.styleable.mason_mason_alignSelf -> {
          node.style.alignSelf = AlignSelf.from(value.roundToInt().toByte())
        }

        R.styleable.mason_mason_aspectRatio -> {
          node.style.aspectRatio = value
        }

        R.styleable.mason_mason_borderLeft -> {
          borderLeft = LengthPercentage.Points(value)
        }

        R.styleable.mason_mason_borderTop -> {
          borderTop = LengthPercentage.Points(value)
        }

        R.styleable.mason_mason_borderRight -> {
          borderRight = LengthPercentage.Points(value)
        }

        R.styleable.mason_mason_borderBottom -> {
          borderBottom = LengthPercentage.Points(value)
        }

        R.styleable.mason_mason_borderStart -> {
          borderLeft = LengthPercentage.Points(value)
        }

        R.styleable.mason_mason_borderEnd -> {
          borderRight = LengthPercentage.Points(value)
        }

        R.styleable.mason_mason_borderAll -> {
          val points = LengthPercentage.Points(value)
          borderLeft = points
          borderRight = points
          borderTop = points
          borderBottom = points
        }

        R.styleable.mason_mason_direction -> {
          node.style.direction = Direction.from(value.roundToInt().toByte())
        }

        R.styleable.mason_mason_display -> {
          node.style.display = Display.from(value.roundToInt().toByte())
        }

        R.styleable.mason_mason_flexBasis -> {
          node.style.flexBasis = Dimension.Points(value)
        }

        R.styleable.mason_mason_flexDirection -> {
          node.style.flexDirection = FlexDirection.from(value.roundToInt().toByte())
        }

        R.styleable.mason_mason_flexGrow -> {
          node.style.flexGrow = value
        }

        R.styleable.mason_mason_flexShrink -> {
          node.style.flexShrink = value
        }

        R.styleable.mason_mason_justifyContent -> {
          node.style.justifyContent = JustifyContent.from(value.roundToInt().toByte())
        }

        R.styleable.mason_mason_justifyItems -> {
          node.style.justifyItems = JustifyItems.from(value.roundToInt().toByte())
        }

        R.styleable.mason_mason_justifySelf -> {
          node.style.justifySelf = JustifySelf.from(value.roundToInt().toByte())
        }

        R.styleable.mason_mason_marginLeft -> {
          marginLeft = LengthPercentageAuto.Points(value)
        }

        R.styleable.mason_mason_marginTop -> {
          marginTop = LengthPercentageAuto.Points(value)
        }

        R.styleable.mason_mason_marginRight -> {
          marginRight = LengthPercentageAuto.Points(value)
        }

        R.styleable.mason_mason_marginBottom -> {
          marginBottom = LengthPercentageAuto.Points(value)
        }

        R.styleable.mason_mason_marginStart -> {
          marginLeft = LengthPercentageAuto.Points(value)
        }

        R.styleable.mason_mason_marginEnd -> {
          marginRight = LengthPercentageAuto.Points(value)
        }

        R.styleable.mason_mason_marginAll -> {
          val points = LengthPercentageAuto.Points(value)
          marginLeft = points
          marginRight = points
          marginTop = points
          marginBottom = points
        }

        R.styleable.mason_mason_maxHeight -> {
          maxHeight = Dimension.Points(value)
        }

        R.styleable.mason_mason_maxWidth -> {
          maxWidth = Dimension.Points(value)
        }

        R.styleable.mason_mason_minHeight -> {
          minHeight = Dimension.Points(value)
        }

        R.styleable.mason_mason_minWidth -> {
          minWidth = Dimension.Points(value)
        }

        R.styleable.mason_mason_overflow -> {
          val overflow = Overflow.from(value.roundToInt().toByte())
          node.style.overflow = Point(overflow, overflow)
        }

        R.styleable.mason_mason_paddingLeft -> {
          paddingLeft = LengthPercentage.Points(value)
        }

        R.styleable.mason_mason_paddingTop -> {
          paddingTop = LengthPercentage.Points(value)
        }

        R.styleable.mason_mason_paddingRight -> {
          paddingRight = LengthPercentage.Points(value)
        }

        R.styleable.mason_mason_paddingBottom -> {
          paddingBottom = LengthPercentage.Points(value)
        }

        R.styleable.mason_mason_paddingStart -> {
          paddingLeft = LengthPercentage.Points(value)
        }

        R.styleable.mason_mason_paddingEnd -> {
          paddingRight = LengthPercentage.Points(value)
        }

        R.styleable.mason_mason_paddingAll -> {
          val points = LengthPercentage.Points(value)
          paddingLeft = points
          paddingRight = points
          paddingTop = points
          paddingBottom = points
        }

        R.styleable.mason_mason_insetLeft -> {
          insetLeft = LengthPercentageAuto.Points(value)
        }

        R.styleable.mason_mason_insetTop -> {
          insetTop = LengthPercentageAuto.Points(value)
        }

        R.styleable.mason_mason_insetRight -> {
          insetRight = LengthPercentageAuto.Points(value)
        }

        R.styleable.mason_mason_insetBottom -> {
          insetBottom = LengthPercentageAuto.Points(value)
        }

        R.styleable.mason_mason_insetStart -> {
          insetLeft = LengthPercentageAuto.Points(value)
        }

        R.styleable.mason_mason_insetEnd -> {
          insetRight = LengthPercentageAuto.Points(value)
        }

        R.styleable.mason_mason_insetAll -> {
          val points = LengthPercentageAuto.Points(value)
          insetLeft = points
          insetRight = points
          insetBottom = points
          insetTop = points
        }

        R.styleable.mason_mason_position -> {
          node.style.position = Position.from(value.roundToInt().toByte())
        }

        R.styleable.mason_mason_height -> {
          height = Dimension.Points(value)
        }

        R.styleable.mason_mason_width -> {
          width = Dimension.Points(value)
        }

        R.styleable.mason_mason_flexWrap -> {
          node.style.flexWrap = FlexWrap.from(value.roundToInt().toByte())
        }
      }
    }

    for (i in 0 until layoutParameters.stringAttributes.size) {
      val attribute: Int = layoutParameters.stringAttributes.keyAt(i)
      val value: String = layoutParameters.stringAttributes.valueAt(i)

      if (value == "auto") {
        when (attribute) {
          R.styleable.mason_mason_marginLeft -> {
            marginLeft = LengthPercentageAuto.Auto
          }

          R.styleable.mason_mason_marginTop -> {
            marginTop = LengthPercentageAuto.Auto
          }

          R.styleable.mason_mason_marginRight -> {
            marginRight = LengthPercentageAuto.Auto
          }

          R.styleable.mason_mason_marginBottom -> {
            marginBottom = LengthPercentageAuto.Auto
          }

          R.styleable.mason_mason_marginStart -> {
            marginLeft = LengthPercentageAuto.Auto
          }

          R.styleable.mason_mason_marginEnd -> {
            marginRight = LengthPercentageAuto.Auto
          }

          R.styleable.mason_mason_marginAll -> {
            marginLeft = LengthPercentageAuto.Auto
            marginRight = LengthPercentageAuto.Auto
            marginTop = LengthPercentageAuto.Auto
            marginBottom = LengthPercentageAuto.Auto
          }

          R.styleable.mason_mason_insetLeft -> {
            insetLeft = LengthPercentageAuto.Auto
          }

          R.styleable.mason_mason_insetTop -> {
            insetTop = LengthPercentageAuto.Auto
          }

          R.styleable.mason_mason_insetRight -> {
            insetRight = LengthPercentageAuto.Auto
          }

          R.styleable.mason_mason_insetBottom -> {
            insetBottom = LengthPercentageAuto.Auto
          }

          R.styleable.mason_mason_insetStart -> {
            insetLeft = LengthPercentageAuto.Auto
          }

          R.styleable.mason_mason_insetEnd -> {
            insetRight = LengthPercentageAuto.Auto
          }

          R.styleable.mason_mason_insetAll -> {
            val points = LengthPercentageAuto.Auto
            insetLeft = points
            insetRight = points
            insetBottom = points
            insetTop = points
          }

          R.styleable.mason_mason_height -> {
            height = Dimension.Auto
          }

          R.styleable.mason_mason_width -> {
            width = Dimension.Auto
          }

          R.styleable.mason_mason_maxHeight -> {
            maxHeight = Dimension.Auto
          }

          R.styleable.mason_mason_maxWidth -> {
            maxWidth = Dimension.Auto
          }

          R.styleable.mason_mason_minHeight -> {
            minHeight = Dimension.Auto
          }

          R.styleable.mason_mason_minWidth -> {
            minWidth = Dimension.Auto
          }
        }
      }
      if (value.endsWith("%")) {
        val numericValue = value.replace("%", "").toFloat() / 100
        when (attribute) {
          R.styleable.mason_mason_flexBasis -> {
            node.style.flexBasis = Dimension.Percent(numericValue)
          }

          R.styleable.mason_mason_width -> {
            width = Dimension.Percent(numericValue)
          }

          R.styleable.mason_mason_height -> {
            height = Dimension.Percent(numericValue)
          }

          R.styleable.mason_mason_marginLeft -> {
            marginLeft = LengthPercentageAuto.Percent(numericValue)
          }

          R.styleable.mason_mason_marginTop -> {
            marginTop = LengthPercentageAuto.Percent(numericValue)
          }

          R.styleable.mason_mason_marginRight -> {
            marginRight = LengthPercentageAuto.Percent(numericValue)
          }

          R.styleable.mason_mason_marginBottom -> {
            marginBottom = LengthPercentageAuto.Percent(numericValue)
          }

          R.styleable.mason_mason_marginStart -> {
            marginLeft = LengthPercentageAuto.Percent(numericValue)
          }

          R.styleable.mason_mason_marginEnd -> {
            marginRight = LengthPercentageAuto.Percent(numericValue)
          }

          R.styleable.mason_mason_marginAll -> {
            val percent = LengthPercentageAuto.Percent(numericValue)
            marginLeft = percent
            marginRight = percent
            marginTop = percent
            marginBottom = percent
          }

          R.styleable.mason_mason_maxHeight -> {
            maxHeight = Dimension.Percent(numericValue)
          }

          R.styleable.mason_mason_maxWidth -> {
            maxWidth = Dimension.Percent(numericValue)
          }

          R.styleable.mason_mason_minHeight -> {
            minHeight = Dimension.Percent(numericValue)
          }

          R.styleable.mason_mason_minWidth -> {
            minWidth = Dimension.Percent(numericValue)
          }

          R.styleable.mason_mason_paddingLeft -> {
            paddingLeft = LengthPercentage.Percent(numericValue)
          }

          R.styleable.mason_mason_paddingTop -> {
            paddingTop = LengthPercentage.Percent(numericValue)
          }

          R.styleable.mason_mason_paddingRight -> {
            paddingRight = LengthPercentage.Percent(numericValue)
          }

          R.styleable.mason_mason_paddingBottom -> {
            paddingBottom = LengthPercentage.Percent(numericValue)
          }

          R.styleable.mason_mason_paddingStart -> {
            paddingLeft = LengthPercentage.Percent(numericValue)
          }

          R.styleable.mason_mason_paddingEnd -> {
            paddingRight = LengthPercentage.Percent(numericValue)
          }

          R.styleable.mason_mason_paddingAll -> {
            val percent = LengthPercentage.Percent(numericValue)
            paddingLeft = percent
            paddingRight = percent
            paddingTop = percent
            paddingBottom = percent
          }

          R.styleable.mason_mason_insetLeft -> {
            insetLeft = LengthPercentageAuto.Percent(numericValue)
          }

          R.styleable.mason_mason_insetTop -> {
            insetTop = LengthPercentageAuto.Percent(numericValue)
          }

          R.styleable.mason_mason_insetRight -> {
            insetRight = LengthPercentageAuto.Percent(numericValue)
          }

          R.styleable.mason_mason_insetBottom -> {
            insetBottom = LengthPercentageAuto.Percent(numericValue)
          }

          R.styleable.mason_mason_insetStart -> {
            insetLeft = LengthPercentageAuto.Percent(numericValue)
          }

          R.styleable.mason_mason_insetEnd -> {
            insetRight = LengthPercentageAuto.Percent(numericValue)
          }

          R.styleable.mason_mason_insetAll -> {
            val percent = LengthPercentageAuto.Percent(numericValue)
            insetLeft = percent
            insetRight = percent
            insetTop = percent
            insetBottom = percent
          }
        }
      }

      if (value == "0") {
        when (attribute) {
          R.styleable.mason_mason_marginLeft -> {
            marginLeft = LengthPercentageAuto.Points(0F)
          }

          R.styleable.mason_mason_marginTop -> {
            marginTop = LengthPercentageAuto.Points(0F)
          }

          R.styleable.mason_mason_marginRight -> {
            marginRight = LengthPercentageAuto.Points(0F)
          }

          R.styleable.mason_mason_marginBottom -> {
            marginBottom = LengthPercentageAuto.Points(0F)
          }

          R.styleable.mason_mason_marginStart -> {
            marginLeft = LengthPercentageAuto.Points(0F)
          }

          R.styleable.mason_mason_marginEnd -> {
            marginRight = LengthPercentageAuto.Points(0F)
          }

          R.styleable.mason_mason_marginAll -> {
            marginLeft = LengthPercentageAuto.Points(0F)
            marginRight = LengthPercentageAuto.Points(0F)
            marginTop = LengthPercentageAuto.Points(0F)
            marginBottom = LengthPercentageAuto.Points(0F)
          }

          R.styleable.mason_mason_insetLeft -> {
            insetLeft = LengthPercentageAuto.Points(0F)
          }

          R.styleable.mason_mason_insetTop -> {
            insetTop = LengthPercentageAuto.Points(0F)
          }

          R.styleable.mason_mason_insetRight -> {
            insetRight = LengthPercentageAuto.Points(0F)
          }

          R.styleable.mason_mason_insetBottom -> {
            insetBottom = LengthPercentageAuto.Points(0F)
          }

          R.styleable.mason_mason_insetStart -> {
            insetLeft = LengthPercentageAuto.Points(0F)
          }

          R.styleable.mason_mason_insetEnd -> {
            insetRight = LengthPercentageAuto.Points(0F)
          }

          R.styleable.mason_mason_insetAll -> {
            val points = LengthPercentageAuto.Points(0F)
            insetLeft = points
            insetRight = points
            insetBottom = points
            insetTop = points
          }

          R.styleable.mason_mason_height -> {
            height = Dimension.Points(0F)
          }

          R.styleable.mason_mason_width -> {
            width = Dimension.Points(0F)
          }

          R.styleable.mason_mason_maxHeight -> {
            maxHeight = Dimension.Points(0F)
          }

          R.styleable.mason_mason_maxWidth -> {
            maxWidth = Dimension.Points(0F)
          }

          R.styleable.mason_mason_minHeight -> {
            minHeight = Dimension.Points(0F)
          }

          R.styleable.mason_mason_minWidth -> {
            minWidth = Dimension.Points(0F)
          }
        }
      }
    }

    node.style.borderWidth =
      Rect(top = borderTop, right = borderRight, bottom = borderBottom, left = borderLeft)

    node.style.margin =
      Rect(top = marginTop, right = marginRight, bottom = marginBottom, left = marginLeft)

    node.style.padding =
      Rect(top = paddingTop, right = paddingRight, bottom = paddingBottom, left = paddingLeft)

    node.style.inset =
      Rect(top = insetTop, right = insetRight, bottom = insetBottom, left = insetLeft)

    node.style.size = Size(width, height)

    node.style.minSize = Size(minWidth, minHeight)

    node.style.maxSize = Size(maxWidth, maxHeight)

    if (configuration.layoutDirection == LAYOUT_DIRECTION_RTL) {
      borderLeft = borderRight.also { borderRight = borderLeft }
      marginLeft = marginRight.also { marginRight = marginLeft }
      paddingLeft = paddingRight.also { paddingRight = paddingLeft }
      insetLeft = insetRight.also { insetRight = insetLeft }
    }

    checkAndUpdateStyle()
  }

  private fun checkAndUpdateStyle() {
    if (!node.style.inBatch) {
      node.style.updateNativeStyle()
    }
  }

  var display: Display
    get() {
      return style.display
    }
    set(value) {
      style.display = value
      checkAndUpdateStyle()
    }

  var direction: Direction
    get() {
      return style.direction
    }
    set(value) {
      style.direction = value
      checkAndUpdateStyle()
    }

  var flexDirection: FlexDirection
    get() {
      return style.flexDirection
    }
    set(value) {
      style.flexDirection = value
      checkAndUpdateStyle()
    }

  var flexWrap: FlexWrap
    get() {
      return style.flexWrap
    }
    set(value) {
      style.flexWrap = value
      checkAndUpdateStyle()
    }

  var overflow: Point<Overflow>
    get() {
      return style.overflow
    }
    set(value) {
      style.overflow = value
      checkAndUpdateStyle()
    }

  var overflowX: Overflow
    get() {
      return style.overflowX
    }
    set(value) {
      style.overflowX = value
      checkAndUpdateStyle()
    }

  var overflowY: Overflow
    get() {
      return style.overflowY
    }
    set(value) {
      style.overflowY = value
      checkAndUpdateStyle()
    }


  var alignItems: AlignItems
    get() {
      return style.alignItems
    }
    set(value) {
      style.alignItems = value
      checkAndUpdateStyle()
    }

  var alignSelf: AlignSelf
    get() {
      return style.alignSelf
    }
    set(value) {
      style.alignSelf = value
      checkAndUpdateStyle()
    }

  var alignContent: AlignContent
    get() {
      return style.alignContent
    }
    set(value) {
      style.alignContent = value
      checkAndUpdateStyle()
    }


  var justifyItems: JustifyItems
    get() {
      return style.justifyItems
    }
    set(value) {
      style.justifyItems = value
      checkAndUpdateStyle()
    }

  var justifySelf: JustifySelf
    get() {
      return style.justifySelf
    }
    set(value) {
      style.justifySelf = value
      checkAndUpdateStyle()
    }

  var justifyContent: JustifyContent
    get() {
      return style.justifyContent
    }
    set(value) {
      style.justifyContent = value
      checkAndUpdateStyle()
    }

  var flexGrow: Float
    get() {
      return style.flexGrow
    }
    set(value) {
      style.flexGrow = value
      checkAndUpdateStyle()
    }

  var flexShrink: Float
    get() {
      return style.flexShrink
    }
    set(value) {
      style.flexShrink = value
      checkAndUpdateStyle()
    }


  var scrollBarWidth: Float
    get() {
      return style.scrollBarWidth
    }
    set(value) {
      style.scrollBarWidth = value
      checkAndUpdateStyle()
    }

  fun setFlexBasis(value: Float, type: Byte) {
    style.setFlexBasis(value, type)
    checkAndUpdateStyle()
  }

  var flexBasis: Dimension
    get() {
      return style.flexBasis
    }
    set(value) {
      style.flexBasis = value
      checkAndUpdateStyle()
    }

  fun getPadding(): Rect<LengthPercentage> {
    return style.padding
  }

  fun getStylePaddingLeft(): LengthPercentage {
    return style.padding.left
  }

  fun getStylePaddingRight(): LengthPercentage {
    return style.padding.right
  }

  fun getStylePaddingTop(): LengthPercentage {
    return style.padding.top
  }

  fun getStylePaddingBottom(): LengthPercentage {
    return style.padding.bottom
  }

  fun getPaddingCssValue(): String {
    return style.padding.cssValue
  }

  fun getPaddingJsonValue(): String {
    return style.padding.jsonValue
  }

  fun setPadding(left: Float, top: Float, right: Float, bottom: Float) {
    style.padding = Rect(
      top = LengthPercentage.Points(top),
      right = LengthPercentage.Points(right),
      bottom = LengthPercentage.Points(bottom),
      left = LengthPercentage.Points(left)
    )
    checkAndUpdateStyle()
  }

  fun setPadding(
    left: LengthPercentage, top: LengthPercentage, right: LengthPercentage, bottom: LengthPercentage
  ) {
    style.padding = Rect(top = top, right = right, bottom = bottom, left = left)
    checkAndUpdateStyle()
  }

  fun setPadding(
    left: Float,
    leftType: Byte,
    top: Float,
    topType: Byte,
    right: Float,
    rightType: Byte,
    bottom: Float,
    bottomType: Byte
  ) {
    if (LengthPercentage.isValid(leftType, left)) style.setPaddingLeft(left, leftType)
    if (LengthPercentage.isValid(rightType, right)) style.setPaddingRight(right, rightType)
    if (LengthPercentage.isValid(topType, top)) style.setPaddingTop(top, topType)
    if (LengthPercentage.isValid(bottomType, bottom)) style.setPaddingBottom(bottom, bottomType)
    checkAndUpdateStyle()
  }


  fun setPaddingLeft(value: Float, type: Byte) {
    style.setPaddingLeft(value, type)
    checkAndUpdateStyle()
  }

  fun setPaddingRight(value: Float, type: Byte) {
    style.setPaddingRight(value, type)
    checkAndUpdateStyle()
  }

  fun setPaddingTop(value: Float, type: Byte) {
    style.setPaddingTop(value, type)
    checkAndUpdateStyle()
  }

  fun setPaddingBottom(value: Float, type: Byte) {
    style.setPaddingBottom(value, type)
    checkAndUpdateStyle()
  }

  fun setPaddingWithValueType(value: Float, type: Byte) {
    style.setPaddingWithValueType(value, type)
    checkAndUpdateStyle()
  }

  fun getBorderWidth(): Rect<LengthPercentage> {
    return style.borderWidth
  }

  fun getBorderLeftWidth(): LengthPercentage {
    return style.borderLeftWidth
  }

  fun getBorderRightWidth(): LengthPercentage {
    return style.borderRightWidth
  }

  fun getBorderTopWidth(): LengthPercentage {
    return style.borderTopWidth
  }

  fun getBorderBottomWidth(): LengthPercentage {
    return style.borderBottomWidth
  }

  fun getBorderCssValue(): String {
    return style.borderWidth.cssValue
  }

  fun getBorderJsonValue(): String {
    return style.borderWidth.jsonValue
  }

  fun setBorderWidth(left: Float, top: Float, right: Float, bottom: Float) {
    style.borderWidth = Rect(
      top = LengthPercentage.Points(top),
      right = LengthPercentage.Points(right),
      bottom = LengthPercentage.Points(bottom),
      left = LengthPercentage.Points(left)
    )
    checkAndUpdateStyle()
  }

  fun setBorder(
    left: LengthPercentage, top: LengthPercentage, right: LengthPercentage, bottom: LengthPercentage
  ) {
    style.borderWidth = Rect(top = top, right = right, bottom = bottom, left = left)
    checkAndUpdateStyle()
  }

  fun setBorder(
    left: Float,
    leftType: Byte,
    top: Float,
    topType: Byte,
    right: Float,
    rightType: Byte,
    bottom: Float,
    bottomType: Byte
  ) {
    if (LengthPercentage.isValid(leftType, left)) style.setBorderLeftWidth(left, leftType)
    if (LengthPercentage.isValid(rightType, right)) style.setBorderRightWidth(right, rightType)
    if (LengthPercentage.isValid(topType, top)) style.setBorderTopWidth(top, topType)
    if (LengthPercentage.isValid(bottomType, bottom)) style.setBorderBottomWidth(bottom, bottomType)
    checkAndUpdateStyle()
  }

  fun setBorderLeft(value: Float, type: Byte) {
    style.setBorderLeftWidth(value, type)
    checkAndUpdateStyle()
  }

  fun setBorderRight(value: Float, type: Byte) {
    style.setBorderRightWidth(value, type)
    checkAndUpdateStyle()
  }

  fun setBorderTop(value: Float, type: Byte) {
    style.setBorderTopWidth(value, type)
    checkAndUpdateStyle()
  }

  fun setBorderBottom(value: Float, type: Byte) {
    style.setBorderBottomWidth(value, type)
    checkAndUpdateStyle()
  }

  fun setBorderWithValueType(value: Float, type: Byte) {
    style.setBorderWidth(value, type)
    checkAndUpdateStyle()
  }

  fun getMargin(): Rect<LengthPercentageAuto> {
    return style.margin
  }

  fun getMarginLeft(): LengthPercentageAuto {
    return style.margin.left
  }

  fun getMarginRight(): LengthPercentageAuto {
    return style.margin.right
  }

  fun getMarginTop(): LengthPercentageAuto {
    return style.margin.top
  }

  fun getMarginBottom(): LengthPercentageAuto {
    return style.margin.bottom
  }

  fun getMarginCssValue(): String {
    return style.margin.cssValue
  }

  fun getMarginJsonValue(): String {
    return style.margin.jsonValue
  }

  fun setMargin(left: Float, top: Float, right: Float, bottom: Float) {
    style.margin = Rect(
      top = LengthPercentageAuto.Points(top),
      right = LengthPercentageAuto.Points(right),
      bottom = LengthPercentageAuto.Points(bottom),
      left = LengthPercentageAuto.Points(left)
    )
    checkAndUpdateStyle()
  }

  fun setMargin(
    left: LengthPercentageAuto,
    top: LengthPercentageAuto,
    right: LengthPercentageAuto,
    bottom: LengthPercentageAuto
  ) {
    style.margin = Rect(top = top, right = right, bottom = bottom, left = left)
    checkAndUpdateStyle()
  }

  fun setMargin(
    left: Float,
    leftType: Byte,
    top: Float,
    topType: Byte,
    right: Float,
    rightType: Byte,
    bottom: Float,
    bottomType: Byte
  ) {
    if (LengthPercentageAuto.isValid(leftType, left)) style.setMarginLeft(left, leftType)
    if (LengthPercentageAuto.isValid(rightType, right)) style.setMarginRight(right, rightType)
    if (LengthPercentageAuto.isValid(topType, top)) style.setMarginTop(top, topType)
    if (LengthPercentageAuto.isValid(bottomType, bottom)) style.setMarginBottom(bottom, bottomType)
    checkAndUpdateStyle()
  }

  fun setMarginLeft(value: Float, type: Byte) {
    style.setMarginLeft(value, type)
    checkAndUpdateStyle()
  }

  fun setMarginRight(value: Float, type: Byte) {
    style.setMarginRight(value, type)
    checkAndUpdateStyle()
  }

  fun setMarginTop(value: Float, type: Byte) {
    style.setMarginTop(value, type)
    checkAndUpdateStyle()
  }

  fun setMarginBottom(value: Float, type: Byte) {
    style.setMarginBottom(value, type)
    checkAndUpdateStyle()
  }

  fun setMarginWithValueType(value: Float, type: Byte) {
    style.setMarginWithValueType(value, type)
    checkAndUpdateStyle()
  }

  fun getInset(): Rect<LengthPercentageAuto> {
    return style.inset
  }

  fun getInsetLeft(): LengthPercentageAuto {
    return style.inset.left
  }

  fun getInsetRight(): LengthPercentageAuto {
    return style.inset.right
  }

  fun getInsetTop(): LengthPercentageAuto {
    return style.inset.top
  }

  fun getInsetBottom(): LengthPercentageAuto {
    return style.inset.bottom
  }


  fun getInsetCssValue(): String {
    return style.inset.cssValue
  }

  fun getInsetJsonValue(): String {
    return style.inset.jsonValue
  }

  fun setPosition(left: Float, top: Float, right: Float, bottom: Float) {
    style.inset = Rect(
      top = LengthPercentageAuto.Points(top),
      right = LengthPercentageAuto.Points(right),
      bottom = LengthPercentageAuto.Points(bottom),
      left = LengthPercentageAuto.Points(left)
    )
    checkAndUpdateStyle()
  }

  fun setPosition(
    left: LengthPercentageAuto,
    top: LengthPercentageAuto,
    right: LengthPercentageAuto,
    bottom: LengthPercentageAuto
  ) {
    style.inset = Rect(top = top, right = right, bottom = bottom, left = left)
    checkAndUpdateStyle()
  }

  fun setInset(
    left: Float,
    leftType: Byte,
    top: Float,
    topType: Byte,
    right: Float,
    rightType: Byte,
    bottom: Float,
    bottomType: Byte
  ) {
    if (LengthPercentageAuto.isValid(leftType, left)) style.setInsetLeft(left, leftType)
    if (LengthPercentageAuto.isValid(rightType, right)) style.setInsetRight(right, rightType)
    if (LengthPercentageAuto.isValid(topType, top)) style.setInsetTop(top, topType)
    if (LengthPercentageAuto.isValid(bottomType, bottom)) style.setInsetBottom(bottom, bottomType)
    checkAndUpdateStyle()
  }

  fun setInsetLeft(value: Float, type: Byte) {
    style.setInsetLeft(value, type)
    checkAndUpdateStyle()
  }

  fun setInsetRight(value: Float, type: Byte) {
    style.setInsetRight(value, type)
    checkAndUpdateStyle()
  }

  fun setInsetTop(value: Float, type: Byte) {
    style.setInsetTop(value, type)
    checkAndUpdateStyle()
  }

  fun setInsetBottom(value: Float, type: Byte) {
    style.setInsetBottom(value, type)
    checkAndUpdateStyle()
  }

  fun setInsetWithValueType(value: Float, type: Byte) {
    style.setInsetWithValueType(value, type)
    checkAndUpdateStyle()
  }

  fun setMinSize(width: Float, height: Float) {
    style.minSize = Size(
      Dimension.Points(width),
      Dimension.Points(height),
    )
    checkAndUpdateStyle()
  }

  fun getMinSize(): Size<Dimension> {
    return style.minSize
  }

  fun getMinSizeWidth(): Dimension {
    return style.minSize.width
  }

  fun getMinSizeHeight(): Dimension {
    return style.minSize.height
  }

  fun getMinSizeCssValue(): String {
    return style.minSize.cssValue
  }

  fun getMinSizeJsonValue(): String {
    return style.minSize.jsonValue
  }

  fun setMinSize(width: Dimension, height: Dimension) {
    style.minSize = Size(
      width,
      height,
    )
    checkAndUpdateStyle()
  }

  fun setMinSize(
    width: Float,
    widthType: Byte,
    height: Float,
    heightType: Byte,
  ) {
    if (Dimension.isValid(widthType, width)) style.setMinSizeWidth(width, widthType)
    if (Dimension.isValid(heightType, height)) style.setMinSizeHeight(height, heightType)
    checkAndUpdateStyle()
  }

  fun setMinSizeWidth(value: Float, type: Byte) {
    style.setMinSizeWidth(value, type)
    checkAndUpdateStyle()
  }

  fun setMinSizeHeight(value: Float, type: Byte) {
    style.setMinSizeHeight(value, type)
    checkAndUpdateStyle()
  }

  fun setSize(width: Float, height: Float) {
    style.size = Size(
      Dimension.Points(width),
      Dimension.Points(height),
    )
    checkAndUpdateStyle()
  }

  fun getSize(): Size<Dimension> {
    return style.size
  }

  fun getSizeCssValue(): String {
    return style.size.cssValue
  }

  fun getSizeJsonValue(): String {
    return style.size.jsonValue
  }

  fun getSizeWidth(): Dimension {
    return style.size.width
  }

  fun getSizeHeight(): Dimension {
    return style.size.height
  }

  fun setSize(width: Dimension, height: Dimension) {
    style.size = Size(
      width,
      height,
    )
    checkAndUpdateStyle()
  }

  fun setSize(
    width: Float,
    widthType: Byte,
    height: Float,
    heightType: Byte,
  ) {
    if (Dimension.isValid(widthType, width)) style.setSizeWidth(width, widthType)
    if (Dimension.isValid(heightType, height)) style.setSizeHeight(height, heightType)
    checkAndUpdateStyle()
  }

  fun setSizeWidth(value: Float, type: Byte) {
    style.setSizeWidth(value, type)
    checkAndUpdateStyle()
  }

  fun setSizeHeight(value: Float, type: Byte) {
    style.setSizeHeight(value, type)
    checkAndUpdateStyle()
  }

  fun setMaxSize(width: Float, height: Float) {
    style.maxSize = Size(
      Dimension.Points(width),
      Dimension.Points(height),
    )
    checkAndUpdateStyle()
  }

  fun getMaxSize(): Size<Dimension> {
    return style.maxSize
  }

  fun getMaxSizeWidth(): Dimension {
    return style.maxSize.width
  }

  fun getMaxSizeHeight(): Dimension {
    return style.maxSize.height
  }

  fun getMaxSizeCssValue(): String {
    return style.maxSize.cssValue
  }

  fun getMaxSizeJsonValue(): String {
    return style.maxSize.jsonValue
  }

  fun setMaxSize(width: Dimension, height: Dimension) {
    style.maxSize = Size(
      width,
      height,
    )
    checkAndUpdateStyle()
  }

  fun setMaxSize(
    width: Float,
    widthType: Byte,
    height: Float,
    heightType: Byte,
  ) {
    if (Dimension.isValid(widthType, width)) style.setMaxSizeWidth(width, widthType)
    if (Dimension.isValid(heightType, height)) style.setMaxSizeHeight(height, heightType)
    checkAndUpdateStyle()
  }

  fun setMaxSizeWidth(value: Float, type: Byte) {
    style.setMaxSizeWidth(value, type)
    checkAndUpdateStyle()
  }

  fun setMaxSizeHeight(value: Float, type: Byte) {
    style.setMaxSizeHeight(value, type)
    checkAndUpdateStyle()
  }

  fun setGap(width: Float, height: Float) {
    style.gap = Size(
      LengthPercentage.Points(width),
      LengthPercentage.Points(height),
    )
    checkAndUpdateStyle()
  }

  fun getGap(): Size<LengthPercentage> {
    return style.gap
  }

  fun getGapRow(): LengthPercentage {
    return style.gap.width
  }

  fun getGapColumn(): LengthPercentage {
    return style.gap.height
  }

  fun setGap(row: LengthPercentage, column: LengthPercentage) {
    style.gap = Size(
      row,
      column,
    )
    checkAndUpdateStyle()
  }

  fun setGap(
    width: Float,
    widthType: Byte,
    height: Float,
    heightType: Byte,
  ) {
    if (LengthPercentage.isValid(widthType, width)) style.setGapRow(width, widthType)
    if (LengthPercentage.isValid(heightType, height)) style.setGapColumn(height, heightType)
    checkAndUpdateStyle()
  }

  fun setGapRow(value: Float, type: Byte) {
    setRowGap(value, type)
  }

  fun setRowGap(value: Float, type: Byte) {
    style.setGapRow(value, type)
    checkAndUpdateStyle()
  }

  fun setGapColumn(value: Float, type: Byte) {
    setColumnGap(value, type)
  }

  fun setColumnGap(value: Float, type: Byte) {
    style.setGapColumn(value, type)
    checkAndUpdateStyle()
  }

  var aspectRatio: Float?
    get() {
      return style.aspectRatio
    }
    set(value) {
      style.aspectRatio = value
      checkAndUpdateStyle()
    }


  var gridAutoRows: String
    get() {
      return style.gridAutoRows
    }
    set(value) {
      style.gridAutoRows = value
      checkAndUpdateStyle()
    }

  var gridAutoColumns: String
    get() {
      return style.gridAutoColumns
    }
    set(value) {
      style.gridAutoColumns = value
      checkAndUpdateStyle()
    }

  var gridAutoFlow: GridAutoFlow
    get() {
      return style.gridAutoFlow
    }
    set(value) {
      style.gridAutoFlow = value
      checkAndUpdateStyle()
    }

  var gridColumn: String
    get() {
      return style.gridColumn
    }
    set(value) {
      style.gridColumn = value
      checkAndUpdateStyle()
    }

  var gridColumnStart: String
    get() {
      return style.gridColumnStart
    }
    set(value) {
      style.gridColumnStart = value
      checkAndUpdateStyle()
    }

  var gridColumnEnd: String
    get() {
      return style.gridColumnEnd
    }
    set(value) {
      style.gridColumnEnd = value
      checkAndUpdateStyle()
    }

  var gridRow: String
    get() {
      return style.gridRow
    }
    set(value) {
      style.gridRow = value
      checkAndUpdateStyle()
    }

  var gridRowStart: String
    get() {
      return style.gridRowStart
    }
    set(value) {
      style.gridRowStart = value
      checkAndUpdateStyle()
    }

  var gridRowEnd: String
    get() {
      return style.gridRowEnd
    }
    set(value) {
      style.gridRowEnd = value
      checkAndUpdateStyle()
    }

  var gridTemplateRows: String
    get() {
      return style.gridTemplateRows
    }
    set(value) {
      style.gridTemplateRows = value
      checkAndUpdateStyle()
    }

  var gridTemplateColumns: String
    get() {
      return style.gridTemplateColumns
    }
    set(value) {
      style.gridTemplateColumns = value
      checkAndUpdateStyle()
    }


  override fun generateLayoutParams(attrs: AttributeSet): ViewGroup.LayoutParams {
    return LayoutParams(context, attrs)
  }

  override fun generateDefaultLayoutParams(): ViewGroup.LayoutParams {
    return LayoutParams(
      ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
    )
  }

  override fun generateLayoutParams(p: ViewGroup.LayoutParams?): ViewGroup.LayoutParams {
    return LayoutParams(p)
  }

  override fun checkLayoutParams(p: ViewGroup.LayoutParams?): Boolean {
    return p is LayoutParams
  }

  class LayoutParams : ViewGroup.LayoutParams {
    internal var numericAttributes = SparseArray<Float>()
    internal var stringAttributes = SparseArray<String>()

    constructor(width: Int, height: Int) : super(width, height) {
      if (width >= 0) {
        numericAttributes.append(R.styleable.mason_mason_width, width.toFloat())
      }

      if (height >= 0) {
        numericAttributes.append(R.styleable.mason_mason_height, height.toFloat())
      }
    }

    constructor(source: ViewGroup.LayoutParams) : super(source) {
      if (source is LayoutParams) {
        numericAttributes = source.numericAttributes.clone()
        stringAttributes = source.stringAttributes.clone()
      } else {
        if (source.width >= 0) {
          numericAttributes.append(R.styleable.mason_mason_width, source.width.toFloat())
        }
        if (source.height >= 0) {
          numericAttributes.append(
            R.styleable.mason_mason_height, source.height.toFloat()
          )
        }
      }
    }

    constructor(context: Context, attrs: AttributeSet) : super(context, attrs) {
      context.withStyledAttributes(attrs, R.styleable.mason) {

        if (width >= 0) {
          numericAttributes.append(R.styleable.mason_mason_width, width.toFloat())
        }

        if (height >= 0) {
          numericAttributes.append(
            R.styleable.mason_mason_height, height.toFloat()
          )
        }

        val attributeCount = indexCount
        for (i in 0 until attributeCount) {
          val attribute = getIndex(i)
          val typedValue = TypedValue()
          getValue(attribute, typedValue)
          when (typedValue.type) {
            TypedValue.TYPE_DIMENSION -> {
              numericAttributes.put(
                attribute, getDimensionPixelSize(attribute, 0).toFloat()
              )
            }

            TypedValue.TYPE_STRING -> {
              stringAttributes.put(attribute, getString(attribute))
            }

            else -> {
              numericAttributes.put(attribute, getFloat(attribute, 0f))
            }
          }
        }

      }
    }

  }

  companion object {
    internal fun mapMeasureSpec(mode: Int, value: Int): AvailableSpace {
      return when (mode) {
        MeasureSpec.EXACTLY -> AvailableSpace.Definite(value.toFloat())
        MeasureSpec.UNSPECIFIED -> {
          // UNSPECIFIED/0 means "grow to content" -> MaxContent. A nonzero
          // value with UNSPECIFIED mode is still treated as definite.
          if (value != 0) {
            AvailableSpace.Definite(value.toFloat())
          } else {
            AvailableSpace.MaxContent
          }
        }

        MeasureSpec.AT_MOST -> {
          // AT_MOST/0 maps to MaxContent, not definite-0: Android can report a
          // max size of 0 for an unconstrained root, which would otherwise
          // collapse height even with children present. An explicit "height:0"
          // still works via the style system, which bypasses this branch.
          if (value != 0) {
            AvailableSpace.Definite(value.toFloat())
          } else {
            AvailableSpace.MaxContent
          }
        }

        else -> AvailableSpace.MinContent
      }
    }

    // Core auto rows probe children at zero before accepting intrinsic height:
    // an EXACTLY/0 height spec means MaxContent, not definite-0.
    internal fun mapHeightSpecArg(mode: Int, size: Int): Float {
      return if (mode == MeasureSpec.EXACTLY && size == 0) -2f else mapMeasureSpec(mode, size).value
    }

    internal val gson = GsonBuilder().addSerializationExclusionStrategy(object : ExclusionStrategy {
      override fun shouldSkipField(f: FieldAttributes): Boolean {
        // Skip Kotlin lazy delegate backing fields (their lambdas capture 'this')
        if (f.name.endsWith("\$delegate")) return true
        // Skip known circular reference fields
        if (f.declaringClass == Style::class.java && f.name == "node") return true
        if (f.declaringClass == FontFace::class.java && f.name == "owner") return true
        if (f.declaringClass == Border::class.java && f.name == "owner") return true
        if (f.declaringClass == BorderRenderer::class.java && f.name == "style") return true
        return false
      }

      override fun shouldSkipClass(clazz: Class<*>): Boolean {
        // Skip Android platform types that don't serialize meaningfully
        if (clazz.name.startsWith("android.")) return true
        // Skip types that create circular references
        return clazz == Node::class.java || clazz == Mason::class.java
      }
    }).create()

    @JvmStatic
    fun createGridView(mason: Mason, context: Context): View {
      return View(context, mason).apply {
        style.display = Display.Grid
      }
    }

    @JvmStatic
    fun createFlexView(mason: Mason, context: Context): View {
      return View(context, mason).apply {
        style.display = Display.Flex
      }
    }

    @JvmStatic
    fun createBlockView(mason: Mason, context: Context): View {
      return View(context, mason).apply {
        style.display = Display.Block
      }
    }
  }
}
