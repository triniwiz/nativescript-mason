package org.nativescript.mason.masonkit

import android.content.Context
import android.graphics.Canvas
import android.util.AttributeSet
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import org.nativescript.mason.masonkit.View.Companion.mapMeasureSpec
import org.nativescript.mason.masonkit.enums.ListStyleType
import java.lang.ref.WeakReference
import java.nio.ByteBuffer
import java.nio.ByteOrder

class ListView @JvmOverloads constructor(
  context: Context, attrs: AttributeSet? = null, override: Boolean = false
) : FrameLayout(context, attrs), Element, StyleChangeListener {
  override lateinit var node: Node

  override fun getAlpha(): Float = (if (::node.isInitialized) node.fade else null) ?: super.getAlpha()

  override fun setAlpha(alpha: Float) =
    if (::node.isInitialized) Opacity.set(node, this, alpha) { super.setAlpha(it) } else super.setAlpha(alpha)
//
//  override fun generateDefaultLayoutParams(): LayoutParams {
//    return LayoutParams(
//      LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT
//    )
//  }

  object Keys {
    const val COUNT = 0
    const val MULTI_TEMPLATE = 4
  }

  val values: ByteBuffer by lazy {
    ByteBuffer.allocateDirect(32).apply {
      order(ByteOrder.nativeOrder())
    }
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
    // Draw children's outset box shadows at parent level, after this view's own
    // background/border so an opaque parent background can't paint over them.
    ViewUtils.dispatchDraw(this, canvas, style, beforeChildren = { c ->
      ViewUtils.drawChildrenOutsetShadows(this, c)
    }) {
      super.dispatchDraw(it)
      Outline.flush(style, it)
    }
  }


  override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
    style.mBackground?.layers?.forEach {
      it.shader = null
      it.shaderWidth = -1
      it.shaderHeight = -1
    } // force rebuild on next draw
    style.invalidateBorderRendererSize()
    style.onViewSizeChanged(this)
    super.onSizeChanged(w, h, oldw, oldh)
  }

  /// Virtual item count (set by user). Total = staticItems.size + this value.
  var count: Int
    set(value) {
      values.putInt(Keys.COUNT, value)
    }
    get() {
      return staticItems.size + values.getInt(Keys.COUNT)
    }

  var isOrdered: Boolean = false
  private var itemIds = mutableMapOf<Int, Long>()

  /** Static items keyed by position. Positions not here are virtual (recycled). */
  val staticItems = mutableMapOf<Int, View>()

  /** Backward-compat: flat list accessor. Setting clears staticItems and assigns 0..n. */
  var staticViews: MutableList<View>
    get() = staticItems.keys.sorted().mapNotNull { staticItems[it] }.toMutableList()
    set(value) {
      staticItems.clear()
      value.forEachIndexed { i, item -> staticItems[i] = item }
    }

  interface Listener {
    fun onCreate(type: Int): View
    fun onBind(holder: Holder, index: Int)
    fun getItemViewType(position: Int): Int

    /** A full pool dropped [holder]. */
    fun onDiscard(holder: Holder)
  }

  /** A row. Its Mason root fills the row's width and is sized and placed by its margin box. */
  class ItemContainer(context: Context) : ViewGroup(context) {
    var content: View? = null
      set(value) {
        if (field === value) return
        field?.let {
          (it as? Element)?.node?.stretchRoot = false
          removeView(it)
        }
        field = value
        if (value != null) {
          (value.parent as? ViewGroup)?.removeView(value)
          (value as? Element)?.node?.stretchRoot = true
          addView(value)
        }
      }

    private val margins: Node?
      get() = (content as? Element)?.node?.takeIf { it.stretchRoot }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
      val child = content
      if (child == null) {
        setMeasuredDimension(MeasureSpec.getSize(widthMeasureSpec), 0)
        return
      }
      child.measure(widthMeasureSpec, heightMeasureSpec)
      val node = margins
      if (node == null) {
        setMeasuredDimension(child.measuredWidth, child.measuredHeight)
        return
      }
      val width = if (MeasureSpec.getMode(widthMeasureSpec) == MeasureSpec.UNSPECIFIED) {
        (node.computedMarginLeft + child.measuredWidth + node.computedMarginRight).toInt()
      } else {
        MeasureSpec.getSize(widthMeasureSpec)
      }
      setMeasuredDimension(width, (node.computedMarginTop + child.measuredHeight + node.computedMarginBottom).toInt())
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
      val child = content ?: return
      val node = margins
      val x = node?.computedMarginLeft?.toInt() ?: 0
      val y = node?.computedMarginTop?.toInt() ?: 0
      child.layout(x, y, x + child.measuredWidth, y + child.measuredHeight)
    }
  }

  class HolderData(var id: Long = -1, val view: Holder, val viewType: Int)

  internal val staticTemplates by lazy {
    mutableMapOf<Int, HolderData>()
  }

  var listener: Listener? = null

  private var viewType = mutableMapOf<Int, Int>()

  /** Appends a static item at the end (position = current count). */
  fun addStaticView(item: View) {
    val pos = count
    staticItems[pos] = item
  }

  /** Inserts a static item at the given position, shifting existing entries at >= index. */
  fun addStaticView(item: View, index: Int) {
    for (key in staticItems.keys.sortedDescending()) {
      if (key >= index) {
        staticItems[key + 1] = staticItems.remove(key)!!
      }
    }
    staticItems[index] = item
  }


  /** Inserts [view] as the [childIndex]-th static item, or after every item when past the last one. */
  fun insertStaticView(view: View, childIndex: Int) {
    val keys = staticItems.keys.sorted()
    if (childIndex in keys.indices) {
      addStaticView(view, keys[childIndex])
    } else {
      staticItems[count] = view
    }
    reload()
  }

  internal fun isStatic(holder: Holder): Boolean {
    val row = holder.row ?: return false
    return staticItems.containsValue(row)
  }

  /** Removes a static item; the items after it move up one position. */
  fun removeStaticView(view: View) {
    val key = staticItems.entries.firstOrNull { it.value === view }?.key ?: return
    staticItems.remove(key)
    (view.parent as? ItemContainer)?.content = null
    for (k in staticItems.keys.sorted()) {
      if (k > key) staticItems[k - 1] = staticItems.remove(k)!!
    }
    reload()
  }

  fun addStaticView(child: View, width: Int, height: Int) {
    val params = child.layoutParams?.let {
      it.width = width
      it.height = height
      it
    } ?: LayoutParams(width, height)
    child.layoutParams = params
    val pos = count
    staticItems[pos] = child
  }

  override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
    val specWidth = MeasureSpec.getSize(widthMeasureSpec)
    val specHeight = MeasureSpec.getSize(heightMeasureSpec)

    val specWidthMode = MeasureSpec.getMode(widthMeasureSpec)
    val specHeightMode = MeasureSpec.getMode(heightMeasureSpec)

    val availableWidth = mapMeasureSpec(specWidthMode, specWidth).value
    val availableHeight = mapMeasureSpec(specHeightMode, specHeight).value

    // Only compute if we are the layout root — when parent is an Element,
    // Taffy computes top-down and will handle this node in the recursive call.
    if (parent !is Element) {
      if (computeOrDeferNested(availableWidth, availableHeight)) {
        layoutFlat()
      }

      val width = node.computedWidth.toInt()
      val height = node.computedHeight.toInt()

      val pr = node.computedPaddingRight
      val pl = node.computedPaddingLeft
      val pb = node.computedPaddingBottom
      val pt = node.computedPaddingTop
      measureChild(
        list, MeasureSpec.makeMeasureSpec(
          ((width - pr) - pl).toInt(), MeasureSpec.EXACTLY,
        ), MeasureSpec.makeMeasureSpec(
          ((height - pb) - pt).toInt(), MeasureSpec.EXACTLY
        )
      )
      setMeasuredDimension(width, height)
    } else {

      val pr = paddingLeft
      val pl = node.computedPaddingLeft
      val pb = node.computedPaddingBottom
      val pt = node.computedPaddingTop

      measureChild(
        list, MeasureSpec.makeMeasureSpec(
          ((width - pr) - pl).toInt(), MeasureSpec.EXACTLY,
        ), MeasureSpec.makeMeasureSpec(
          ((height - pb) - pt).toInt(), MeasureSpec.EXACTLY
        )
      )

      setMeasuredDimension(specWidth, specHeight)
    }
  }

  internal var virtualItems = mutableListOf<View>()

  class Holder(val view: View) : RecyclerView.ViewHolder(view) {
    /** The row's own view: [view], or what its [ItemContainer] holds. */
    val row: View?
      get() = if (view is ItemContainer) view.content else view

    init {
      (row as? Li)?.holder = this
    }
  }

  class Adapter(list: ListView) : RecyclerView.Adapter<Holder>() {
    private var list: WeakReference<ListView> = WeakReference(list)

    override fun onCreateViewHolder(
      parent: ViewGroup, viewType: Int
    ): Holder {
      val listView = list.get()

      // Static items: each gets a unique viewType = -(position + 1)
      // Recover the position and return the actual pre-built Li
      if (viewType < 0) {
        val position = -(viewType + 1)
        val staticLi = listView?.staticItems?.get(position)
        if (staticLi != null) {
          NodeUtils.detachNow(staticLi)
          val container = ItemContainer(parent.context)
          container.content = staticLi
          val holder = Holder(container)
          holder.setIsRecyclable(false)
          return holder
        }
      }

      val li = listView?.let { lv ->
        lv.listener?.onCreate(viewType)?.let {
          lv.virtualItems.add(it)
          it
        }
      } ?: Mason.shared.createListItem(parent.context)

      return Holder(li)
    }

    override fun onBindViewHolder(
      holder: Holder, position: Int
    ) {
      val list = list.get() ?: return

      // Only call listener for virtual items (positions not in staticItems).
      // It may set the row's view, so the marker is bound after it.
      if (!list.staticItems.containsKey(position)) {
        list.listener?.onBind(holder, position)
      }

      (holder.row as? Li)?.let { li ->
        // Sync ordered mode to the Li item
        li.isOrdered = list.isOrdered
        li.position = position
        li.holder = holder

        if (li.resolveListStyleType() != ListStyleType.None.value) {
          val marker = if (list.isOrdered) {
            "${position + 1}."
          } else {
            "\u2022"
          }
          li.setMarkerValue(marker)
        } else {
          li.setMarkerValue("")
        }

        // Eagerly compute marker dimensions so they are available before
        // the Taffy compute runs.  This mirrors iOS's calculateMarkerMetrics()
        // and ensures markerWidth is set even if Taffy's internal marker-node
        // measure function is not invoked during compute.
        li.calculateMarkerMetrics()

        li.node.dirty()
        li.invalidate()
      }
    }

    override fun getItemViewType(position: Int): Int {
      val listView = list.get() ?: return 0
      // Each static position gets a unique negative viewType: -(position + 1)
      if (listView.staticItems.containsKey(position)) {
        return -(position + 1)
      }
      return listView.listener?.getItemViewType(position) ?: 0
    }

    override fun getItemCount(): Int {
      return list.get()?.count ?: 0
    }

    override fun onViewRecycled(holder: Holder) {
      super.onViewRecycled(holder)
      // Don't reset static items
      val listView = list.get()
      if (listView != null && listView.isStatic(holder)) {
        return
      }
      (holder.row as? Li)?.let {
        it.resetForRecycle()
        it.holder = null
      }
    }
  }

  private val adapter by lazy {
    Adapter(this)
  }

  /** Reports holders a full pool drops. */
  private inner class Pool : RecyclerView.RecycledViewPool() {
    override fun putRecycledView(scrap: RecyclerView.ViewHolder) {
      val type = scrap.itemViewType
      val before = getRecycledViewCount(type)
      super.putRecycledView(scrap)
      if (getRecycledViewCount(type) != before) return
      val holder = scrap as? Holder ?: return
      if (isStatic(holder)) return
      virtualItems.remove(holder.view)
      listener?.onDiscard(holder)
    }
  }

  private val layoutManager by lazy {
    LinearLayoutManager(context).apply {
      orientation = LinearLayoutManager.VERTICAL
    }
  }

  class MasonRecyclerView @JvmOverloads constructor(
    context: Context, attrs: AttributeSet? = null
  ) : RecyclerView(context, attrs)

  internal val list by lazy {
    val recycler = MasonRecyclerView(context)
    recycler.setRecycledViewPool(Pool())
    recycler.adapter = adapter
    recycler.setItemViewCacheSize(10)
    layoutManager.initialPrefetchItemCount = 3
    recycler.layoutManager = layoutManager
    recycler
  }

  /** Lays the recycler out in place: Mason parents don't pass its layout requests on. */
  private fun relayoutList() {
    list.requestLayout()
    if (list.width <= 0 || list.height <= 0) return
    list.measure(
      MeasureSpec.makeMeasureSpec(list.width, MeasureSpec.EXACTLY),
      MeasureSpec.makeMeasureSpec(list.height, MeasureSpec.EXACTLY)
    )
    list.layout(list.left, list.top, list.right, list.bottom)
  }

  fun reload() {
    // Ensure adapter notifications and layout requests run on the UI thread
    list.post {
      itemIds.clear()
      viewType.clear()
      adapter.notifyDataSetChanged()
      relayoutList()
      list.invalidate()
    }
  }

  fun notifyDataSetChanged() {
    reload()
  }

  /** Scrolls the item at [index] to the top. */
  fun scrollToIndex(index: Int, animated: Boolean) {
    list.post {
      if (index < 0 || index >= adapter.itemCount) return@post
      if (animated) {
        val scroller = object : androidx.recyclerview.widget.LinearSmoothScroller(context) {
          override fun getVerticalSnapPreference() = SNAP_TO_START
        }
        scroller.targetPosition = index
        layoutManager.startSmoothScroll(scroller)
      } else {
        layoutManager.scrollToPositionWithOffset(index, 0)
        relayoutList()
      }
    }
  }


  fun notifyItemInserted(index: Int) {
    viewType.remove(index)
    list.post {
      adapter.notifyItemInserted(index)
      relayoutList()
    }
  }

  fun notifyItemChanged(index: Int) {
    viewType.remove(index)
    list.post {
      adapter.notifyItemChanged(index)
      relayoutList()
    }
  }

  fun notifyItemRemoved(index: Int) {
    viewType.remove(index)
    list.post {
      adapter.notifyItemRemoved(index)
      relayoutList()
    }
  }

  fun notifyItemRangeInserted(index: Int, count: Int) {
    if (index < 0 || (count <= 0)) return
    for (i in index until index + count) viewType.remove(i)
    list.post {
      adapter.notifyItemRangeInserted(index, count)
      relayoutList()
    }
  }

  fun notifyItemRangeChanged(index: Int, count: Int) {
    if (index < 0 || (count <= 0)) return
    for (i in index until index + count) viewType.remove(i)
    list.post {
      adapter.notifyItemRangeChanged(index, count)
      relayoutList()
    }
  }

  fun notifyItemRangeRemoved(index: Int, count: Int) {
    if (index < 0 || (count <= 0)) return
    for (i in index until index + count) viewType.remove(i)
    list.post {
      adapter.notifyItemRangeRemoved(index, count)
      relayoutList()
    }
  }

  fun notifyItemMoved(
    fromPosition: Int, toPosition: Int
  ) {
    viewType.remove(fromPosition)
    viewType.remove(toPosition)
    adapter.notifyItemMoved(fromPosition, toPosition)
    list.post { relayoutList() }
  }



  override fun canScrollHorizontally(direction: Int): Boolean {
    return when (node.style.values.getInt(StyleKeys.OVERFLOW_X)) {
      2, 4 -> true
      else -> false
    }
  }

  override fun canScrollVertically(direction: Int): Boolean {
    return when (node.style.values.getInt(StyleKeys.OVERFLOW_Y)) {
      2, 4 -> true
      else -> false
    }
  }

  override val style: Style
    get() = node.style

  override val view: View
    get() = this

  constructor(context: Context, mason: Mason) : this(ThemelessContext.themed(context), null, true) {
    node = mason.createNode().apply {
      view = this@ListView
    }
    setupNode()
  }

  init {
    // css visible default
    clipChildren = false
    clipToPadding = false

    list.layoutParams = RecyclerView.LayoutParams(
      LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT
    )

    if (!override) {
      if (!::node.isInitialized) {
        node = Mason.shared.createNode().apply {
          view = this@ListView
        }
      }
      setupNode()
    }

  }

  private fun setupNode() {
    node.style.setStyleChangeListener(this)

    style.prepareMut()

    style.values.put(StyleKeys.ITEM_IS_LIST, 1.toByte())
    style.values.putInt(StyleKeys.PADDING_LEFT_TYPE, 0)
    style.values.putFloat(StyleKeys.PADDING_LEFT_VALUE, 40f * node.mason.scale)
    node.dirty()

    addView(list)

//    isChildrenDrawingOrderEnabled = true
  }

  override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {

    val pr = node.computedPaddingRight
    val pl = node.computedPaddingLeft
    val pb = node.computedPaddingBottom
    val pt = node.computedPaddingTop
    val width = node.computedWidth.takeIf { it > 0 } ?: (right - left).toFloat()
    val height = node.computedHeight.takeIf { it > 0 } ?: (bottom - top).toFloat()


    list.layout(
      pl.toInt(), pt.toInt(), (width - pr).toInt(), (height - pb).toInt()
    )

  }

  override fun onChange(low: Long, high: Long) {
    Node.invalidateDescendantTextViews(node, low, high)
  }
}
