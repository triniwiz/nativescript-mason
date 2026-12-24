package org.nativescript.mason.masonkit

import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.Matrix
import android.graphics.PixelFormat
import android.graphics.RectF
import android.graphics.drawable.Drawable
import android.os.Build
import android.view.ActionMode
import android.view.HapticFeedbackConstants
import android.view.Menu
import android.view.MenuItem
import android.view.MotionEvent
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.ViewTreeObserver
import org.nativescript.mason.masonkit.events.Event
import org.nativescript.mason.masonkit.events.EventOptions
import java.text.BreakIterator
import kotlin.math.abs
import kotlin.math.max
import android.graphics.Rect as PixelRect
import android.view.View as AndroidView

/** CSS `user-select` values for [Node.userSelect]. */
object UserSelect {
  const val AUTO = 0
  const val NONE = 1
  const val TEXT = 2
  const val ALL = 3
}

private const val DEFAULT_HIGHLIGHT = 0x6633B5E5
private const val TOUCH_REACH_DP = 12f
private const val EDGE_DP = 40f
private const val EDGE_SPEED = 0.2f

private val HANDLE_ATTRS = intArrayOf(
  android.R.attr.textSelectHandleLeft, android.R.attr.textSelectHandleRight, android.R.attr.textColorHighlight
)

/** The app's selected text. There is one selection at a time, as in a document. */
@SuppressLint("ResourceType")
object TextSelection {
  internal const val PASS = 0
  internal const val CLAIM = 1
  internal const val TAKE = 2
  internal const val TAKE_OVER = 3

  private enum class Unit { Char, Word, Block }

  private class Mark(val host: TextView, val at: Int)
  private class Span(val start: Mark, val end: Mark)

  internal var used = false
    private set

  private var base: Span? = null
  private var unit = Unit.Char
  private var selected: List<TextView> = emptyList()
  private var reach: List<TextView> = emptyList()

  // The gesture: a held word or mouse button, or a handle being dragged.
  private var holding = false
  private var childrenHaveTouch = false
  private var waiting: Runnable? = null
  private var waitingOn: AndroidView? = null
  private var downX = 0f
  private var downY = 0f
  private var downMoved = false
  private var gripX = 0f
  private var gripY = 0f
  private var pointerX = 0f
  private var pointerY = 0f
  private var scrolling: Runnable? = null
  private var clicks = 0
  private var lastDown = 0L

  private var handles: Handles? = null
  private var menu: ActionMode? = null
  private var notifying: Node? = null

  internal fun userSelectChanged() {
    used = true
    if (selected.any { segments(it).isEmpty() }) clear()
  }

  // auto takes the parent's value; nothing is selectable until an ancestor says so.
  private fun usedValue(node: Node): Int {
    var at: Node? = node
    while (at != null) {
      if (isControl(at.view)) return UserSelect.NONE
      if (at.userSelect != UserSelect.AUTO) return at.userSelect
      at = above(at)
    }
    return UserSelect.NONE
  }

  private fun above(node: Node): Node? {
    (node.parent ?: node.layoutParent)?.let { return it }
    var view = (node.view as? AndroidView)?.parent
    while (view != null && view !is Element) view = view.parent
    return (view as? Element)?.node
  }

  private fun isControl(view: Any?) = view is Button || view is Input || view is TextArea

  internal fun isSelectable(node: Node): Boolean = used && usedValue(node) != UserSelect.NONE

  /** The parts of a paragraph that can be selected; nested elements have a `user-select` of their own. */
  private fun segments(host: TextView): List<IntRange> {
    val length = host.selectableText().length
    val nested = host.inlineRanges().map { Triple(it.first, it.second, isSelectable(it.third)) }
    if (nested.isEmpty()) return if (length > 0 && isSelectable(host.node)) listOf(0 until length) else emptyList()
    val whole = isSelectable(host.node)
    val edges = (nested.flatMap { listOf(it.first, it.second) } + 0 + length).filter { it <= length }.distinct().sorted()
    val out = ArrayList<IntRange>()
    for (i in 0 until edges.size - 1) {
      val a = edges[i]
      val b = edges[i + 1]
      val inner = nested.filter { it.first <= a && b <= it.second }.minByOrNull { it.second - it.first }
      if (inner?.third ?: whole) {
        if (out.isNotEmpty() && out.last().last + 1 == a) out[out.size - 1] = out.last().first until b else out.add(a until b)
      }
    }
    return out
  }

  /** The selectable texts under a view, in document order. */
  private fun collect(view: AndroidView, out: MutableList<TextView>) {
    if (view.visibility != AndroidView.VISIBLE || isControl(view)) return
    if (view is TextView && !view.node.itemizesChildren && segments(view).isNotEmpty()) out.add(view)
    if (view is ViewGroup) for (i in 0 until view.childCount) collect(view.getChildAt(i), out)
  }

  private fun texts(view: AndroidView): List<TextView> = ArrayList<TextView>().also { collect(view, it) }

  /** The caret position nearest a point of the root view, if its text is no further than [within]. */
  private fun locate(x: Float, y: Float, within: Float = Float.MAX_VALUE): Mark? {
    fun away(at: Float, from: Float, to: Float) = max(max(from - at, at - to), 0f)
    val box = RectF()
    var host: TextView? = null
    var dx = Float.MAX_VALUE
    var dy = Float.MAX_VALUE
    for (text in reach) {
      box.set(0f, 0f, text.width.toFloat(), text.height.toFloat())
      Geometry.toRoot(text).mapRect(box)
      val toX = away(x, box.left, box.right)
      val toY = away(y, box.top, box.bottom)
      if (host != null && (toY > dy || toY == dy && toX >= dx)) continue
      host = text
      dx = toX
      dy = toY
    }
    if (host == null || max(dx, dy) > within) return null
    val point = floatArrayOf(x, y)
    val back = Matrix()
    if (!Geometry.toRoot(host).invert(back)) return null
    back.mapPoints(point)
    return Mark(host, host.offsetAt(point[0], point[1]))
  }

  private fun whole(texts: List<TextView>): Span? =
    if (texts.isEmpty()) null else Span(Mark(texts.first(), 0), Mark(texts.last(), texts.last().selectableText().length))

  /** Everything in the outermost `user-select: all` element around a position. */
  private fun allAround(mark: Mark): Span? {
    var at: Node? = mark.host.inlineRanges().filter { mark.at in it.first..it.second }.minByOrNull { it.second - it.first }?.third ?: mark.host.node
    var found: Node? = null
    while (at != null) {
      if (at.userSelect == UserSelect.ALL) found = at else if (at.userSelect != UserSelect.AUTO) break
      at = above(at)
    }
    val node = found ?: return null
    mark.host.inlineRanges().firstOrNull { it.third === node }?.let { return Span(Mark(mark.host, it.first), Mark(mark.host, it.second)) }
    return (node.view as? AndroidView)?.let { whole(texts(it)) }
  }

  private fun around(mark: Mark, unit: Unit): Span {
    allAround(mark)?.let { return it }
    val text = mark.host.selectableText()
    if (unit == Unit.Char || text.isEmpty()) return Span(mark, mark)
    if (unit == Unit.Block) return Span(Mark(mark.host, 0), Mark(mark.host, text.length))
    val word = wordAt(text, mark.at)
    return Span(Mark(mark.host, word.first), Mark(mark.host, word.last + 1))
  }

  /** The word at a caret, or the one that ends there. */
  internal fun wordAt(text: String, at: Int): IntRange {
    val words = BreakIterator.getWordInstance().apply { setText(text) }
    fun around(index: Int): IntRange {
      val end = words.following(index)
      return words.preceding(end) until end
    }
    fun isWord(range: IntRange) = range.any { text[it].isLetterOrDigit() }
    val here = around(minOf(at, text.length - 1))
    if (here.first != at || at == 0 || isWord(here)) return here
    return around(at - 1).takeIf { isWord(it) } ?: here
  }

  private fun order(mark: Mark): Long = reach.indexOf(mark.host).toLong() * Int.MAX_VALUE + mark.at

  private fun select(from: Mark, to: Mark) {
    val first = reach.indexOf(from.host)
    val last = reach.indexOf(to.host)
    if (first < 0 || last < 0) return
    val old = selected
    val now = ArrayList<TextView>()
    var changed = false
    for (i in first..last) {
      val host = reach[i]
      val start = if (i == first) from.at else 0
      val end = if (i == last) to.at else host.selectableText().length
      if (start >= end) continue
      changed = host.setSelected(start, end) || changed
      now.add(host)
    }
    for (host in old) if (host !in now) changed = host.setSelected(0, 0) || changed
    selected = now
    if (changed) notify(from.host.node)
  }

  // One selectionchange for a turn's changes, where the selection starts.
  private fun notify(node: Node) {
    val queued = notifying != null
    notifying = node
    if (queued) return
    (node.view as? AndroidView)?.post {
      val at = notifying ?: return@post
      notifying = null
      raise("selectionchange", at, false)
    } ?: run { notifying = null }
  }

  private fun raise(type: String, node: Node, cancelable: Boolean): Event {
    val event = Event(type, EventOptions().apply { this.type = type; this.cancelable = cancelable })
    event.target = node.view as? EventTarget
    node.mason.dispatch(event)
    return event
  }

  @JvmStatic
  fun clear() {
    val from = base?.start?.host
    val had = selected
    base = null
    selected = emptyList()
    holding = false
    hideHandles()
    for (host in had) host.setSelected(0, 0)
    if (had.isNotEmpty() && from != null) notify(from.node)
  }

  internal fun removed(host: TextView) {
    if (host in selected || base?.start?.host === host || base?.end?.host === host) clear()
  }

  /** Selects everything selectable in an element; null drops the selection. */
  @JvmStatic
  fun select(view: AndroidView?) {
    clear()
    if (view == null) return
    WebScroll.flushPendingLayout(view)
    val host = Geometry.hostOf(view)
    val span = if (host === view) {
      reach = texts(view)
      whole(reach)
    } else {
      val text = host as? TextView ?: return
      reach = listOf(text)
      text.inlineRanges().firstOrNull { it.third === (view as? Element)?.node }?.let { Span(Mark(text, it.first), Mark(text, it.second)) }
    }
    if (span == null || segments(span.start.host).isEmpty()) return
    base = span
    select(span.start, span.end)
  }

  internal fun parts(host: TextView): List<IntRange> = segments(host).mapNotNull {
    val start = max(it.first, host.selectionFrom)
    val end = minOf(it.last + 1, host.selectionTo)
    if (start < end) start until end else null
  }

  @JvmStatic
  fun text(): String = selected.joinToString("\n") { host ->
    val text = host.selectableText()
    parts(host).joinToString("") { text.substring(it.first, it.last + 1) }.replace(Constants.VIEW_PLACEHOLDER, "")
  }

  /** x, y, width and height of each box of the selection in the window, as space separated CSS px. */
  @JvmStatic
  fun rects(): String = selected.joinToString(" ") { host ->
    Geometry.inWindow(host, parts(host).flatMap { host.rangeRects(it.first, it.last + 1) })
  }.trim()

  // Touches. The outermost Mason view of a stream sees each event first.

  private fun isOutermost(view: AndroidView): Boolean {
    var parent = view.parent
    while (parent != null) {
      if (parent is Element) return false
      parent = parent.parent
    }
    return true
  }

  internal fun onTouch(element: Element, ev: MotionEvent): Int {
    val view = element.view
    if (!isOutermost(view)) return PASS
    val point = floatArrayOf(ev.x, ev.y)
    Geometry.toRoot(view).mapPoints(point)
    val (x, y) = point
    when (ev.actionMasked) {
      MotionEvent.ACTION_DOWN -> {
        stopWaiting()
        holding = false
        downX = x
        downY = y
        downMoved = false
        if (grip(view, x, y)) {
          view.parent?.requestDisallowInterceptTouchEvent(true)
          childrenHaveTouch = false
          return TAKE
        }
        childrenHaveTouch = true
        val target = HitTesting.pointerTarget(view, ev.x, ev.y, anonymous = true)
        if (target == null || !isSelectable(target)) return if (base != null) CLAIM else PASS
        if (ev.getToolType(0) == MotionEvent.TOOL_TYPE_MOUSE) {
          clicks = if (ev.eventTime - lastDown < ViewConfiguration.getDoubleTapTimeout() && near(view, x, y)) clicks % 3 + 1 else 1
          lastDown = ev.eventTime
          begin(view, target, x, y, Unit.entries[clicks - 1])
        } else {
          val start = Runnable {
            waiting = null
            if (begin(view, target, x, y, Unit.Word, TOUCH_REACH_DP * view.resources.displayMetrics.density)) {
              view.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
              view.parent?.requestDisallowInterceptTouchEvent(true)
              showHandles(view)
            }
          }
          waiting = start
          waitingOn = view
          view.postDelayed(start, ViewConfiguration.getLongPressTimeout().toLong())
        }
        return CLAIM
      }

      MotionEvent.ACTION_MOVE -> {
        if (!downMoved && !near(view, x, y)) {
          downMoved = true
          stopWaiting()
        }
        if (!holding) return PASS
        // A mouse press selects once it moves, so clicks still reach what's under it.
        if (ev.getToolType(0) == MotionEvent.TOOL_TYPE_MOUSE && !downMoved) return PASS
        extend(x + gripX, y + gripY)
        return take()
      }

      MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
        stopWaiting()
        val held = holding
        holding = false
        if (held && ev.getToolType(0) == MotionEvent.TOOL_TYPE_MOUSE && !downMoved) return PASS
        if (held) {
          if (handles != null && selected.isNotEmpty()) showMenu(view)
          return take()
        }
        if (ev.actionMasked == MotionEvent.ACTION_UP && !downMoved && base != null) clear()
        return PASS
      }
    }
    return if (holding && !childrenHaveTouch) TAKE else PASS
  }

  private fun take(): Int {
    if (!childrenHaveTouch) return TAKE
    childrenHaveTouch = false
    return TAKE_OVER
  }

  private fun near(view: AndroidView, x: Float, y: Float): Boolean {
    val slop = ViewConfiguration.get(view.context).scaledTouchSlop
    return abs(x - downX) <= slop && abs(y - downY) <= slop
  }

  private fun stopWaiting() {
    waiting?.let { waitingOn?.removeCallbacks(it) }
    waiting = null
    waitingOn = null
  }

  private fun begin(view: AndroidView, target: Node, x: Float, y: Float, unit: Unit, within: Float = Float.MAX_VALUE): Boolean {
    clear()
    reach = texts(view)
    val at = locate(x, y, within) ?: return false
    if (raise("selectstart", target, true).defaultPrevented) return false
    val span = around(at, unit)
    this.unit = unit
    base = span
    gripX = 0f
    gripY = 0f
    holding = true
    scrollAtEdge(view)
    select(span.start, span.end)
    return true
  }

  /** Scrolls the text's container while the finger is held at its edge. */
  private fun scrollAtEdge(view: AndroidView) {
    if (scrolling != null) return
    val step = object : Runnable {
      override fun run() {
        val host = base?.start?.host
        if (!holding || host == null) {
          scrolling = null
          return
        }
        if (downMoved && scroll(host)) extend(pointerX, pointerY)
        view.postOnAnimation(this)
      }
    }
    scrolling = step
    view.postOnAnimation(step)
  }

  private fun scroll(host: TextView): Boolean {
    var parent = host.parent
    while (parent != null) {
      if (parent is TwoDScrollView && (scrolls(parent, true) || scrolls(parent, false))) break
      parent = parent.parent
    }
    val scroller = parent as? TwoDScrollView ?: return false
    val box = RectF(0f, 0f, scroller.width.toFloat(), scroller.height.toFloat())
    Geometry.toRoot(scroller).mapRect(box)
    val inset = EDGE_DP * scroller.resources.displayMetrics.density
    fun past(at: Float, from: Float, to: Float): Int {
      val edge = minOf(inset, (to - from) / 4)
      return ((minOf(at - from - edge, 0f) + max(at - to + edge, 0f)) * EDGE_SPEED).toInt()
    }
    val dx = if (scrolls(scroller, false)) past(pointerX, box.left, box.right) else 0
    val dy = if (scrolls(scroller, true)) past(pointerY, box.top, box.bottom) else 0
    val fromX = scroller.scrollX
    val fromY = scroller.scrollY
    if (dx != 0 || dy != 0) scroller.scrollBy(dx, dy)
    return scroller.scrollX != fromX || scroller.scrollY != fromY
  }

  private fun scrolls(view: AndroidView, down: Boolean) =
    if (down) view.canScrollVertically(1) || view.canScrollVertically(-1) else view.canScrollHorizontally(1) || view.canScrollHorizontally(-1)

  private fun extend(x: Float, y: Float) {
    pointerX = x
    pointerY = y
    val from = base ?: return
    val to = around(locate(x, y) ?: return, unit)
    val start = if (order(to.start) < order(from.start)) to.start else from.start
    val end = if (order(to.end) > order(from.end)) to.end else from.end
    if (order(start) < order(end) || handles == null) select(start, end)
  }

  // Handles and the floating menu.

  private fun grip(view: AndroidView, x: Float, y: Float): Boolean {
    val shown = handles ?: return false
    val reachPx = TOUCH_REACH_DP * view.resources.displayMetrics.density
    val end = shown.at(x, y, reachPx) ?: return false
    val first = selected.firstOrNull() ?: return false
    val last = selected.last()
    val start = Mark(first, first.selectionFrom)
    val stop = Mark(last, last.selectionTo)
    base = if (end) Span(start, start) else Span(stop, stop)
    unit = Unit.Char
    // Aim at the middle of the line the handle hangs from.
    gripX = shown.x(end) - x
    gripY = shown.y(end) - shown.lineHeight(end) / 2 - y
    menu?.finish()
    holding = true
    reach = texts(view)
    scrollAtEdge(view)
    return true
  }

  private fun showHandles(view: AndroidView) {
    val root = view.rootView as? ViewGroup ?: return
    hideHandles()
    handles = Handles(root).also {
      root.overlay.add(it)
      root.viewTreeObserver.addOnPreDrawListener(it)
      it.place()
    }
  }

  private fun hideHandles() {
    menu?.finish()
    menu = null
    handles?.let {
      it.root.overlay.remove(it)
      it.root.viewTreeObserver.removeOnPreDrawListener(it)
    }
    handles = null
  }

  private class Handles(val root: ViewGroup) : Drawable(), ViewTreeObserver.OnPreDrawListener {
    private val left: Drawable?
    private val right: Drawable?
    private val tips = FloatArray(6)
    private val shown = BooleanArray(2)
    private val box = RectF()

    init {
      val theme = root.context.obtainStyledAttributes(HANDLE_ATTRS)
      left = theme.getDrawable(0)?.mutate()
      right = theme.getDrawable(1)?.mutate()
      theme.recycle()
    }

    fun x(end: Boolean) = tips[if (end) 3 else 0]
    fun y(end: Boolean) = tips[if (end) 4 else 1]
    fun lineHeight(end: Boolean) = tips[if (end) 5 else 2]

    /** Whether a point grips the end handle, the start one, or neither. */
    fun at(x: Float, y: Float, reach: Float): Boolean? {
      fun away(i: Int, handle: Drawable?): Float {
        val box = handle?.bounds ?: return Float.MAX_VALUE
        // The line above belongs to the text.
        if (!shown[i] || y < box.top) return Float.MAX_VALUE
        val dx = max(max(box.left - x, x - box.right), 0f)
        val dy = max(y - box.bottom, 0f)
        return max(dx, dy)
      }
      val start = away(0, left)
      val end = away(1, right)
      return if (minOf(start, end) > reach) null else end <= start
    }

    /** Hangs each handle from its end of the selection; one scrolled out of sight is hidden. */
    fun place(): Boolean {
      val first = selected.firstOrNull() ?: return false
      val before = tips.copyOf()
      val was = shown.copyOf()
      tip(0, first, first.caretBox(first.selectionFrom, false))
      tip(1, selected.last(), selected.last().let { it.caretBox(it.selectionTo, true) })
      left?.let { hang(it, 0, it.intrinsicWidth * 3 / 4) }
      right?.let { hang(it, 3, it.intrinsicWidth / 4) }
      setBounds(0, 0, root.width, root.height)
      return !before.contentEquals(tips) || !was.contentEquals(shown)
    }

    private fun tip(i: Int, host: TextView, caret: RectF?) {
      shown[i] = caret != null
      if (caret == null) return
      Geometry.toRoot(host).mapRect(caret)
      tips[i * 3] = caret.centerX()
      tips[i * 3 + 1] = caret.bottom
      tips[i * 3 + 2] = caret.height()
      shown[i] = isInSight(host, caret.centerX(), caret.centerY())
    }

    private fun isInSight(host: TextView, x: Float, y: Float): Boolean {
      var parent = host.parent
      while (parent is ViewGroup) {
        if (parent.clipChildren || parent is TwoDScrollView && (scrolls(parent, true) || scrolls(parent, false))) {
          box.set(0f, 0f, parent.width.toFloat(), parent.height.toFloat())
          Geometry.toRoot(parent).mapRect(box)
          if (y < box.top || y > box.bottom || x < box.left - 1 || x > box.right + 1) return false
        }
        parent = parent.parent
      }
      return true
    }

    private fun hang(handle: Drawable, at: Int, spot: Int) {
      val x = tips[at].toInt() - spot
      val y = tips[at + 1].toInt()
      handle.setBounds(x, y, x + handle.intrinsicWidth, y + handle.intrinsicHeight)
    }

    override fun onPreDraw(): Boolean {
      if (place()) {
        invalidateSelf()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) menu?.invalidateContentRect()
      }
      return true
    }

    override fun draw(canvas: Canvas) {
      if (shown[0]) left?.draw(canvas)
      if (shown[1]) right?.draw(canvas)
    }

    override fun setAlpha(alpha: Int) {}
    override fun setColorFilter(filter: ColorFilter?) {}

    @Deprecated("Deprecated in Java")
    override fun getOpacity(): Int = PixelFormat.TRANSLUCENT
  }

  private fun showMenu(view: AndroidView) {
    menu?.finish()
    menu = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
      view.startActionMode(object : ActionMode.Callback2() {
        override fun onCreateActionMode(mode: ActionMode, menu: Menu) = fill(menu)
        override fun onPrepareActionMode(mode: ActionMode, menu: Menu) = false
        override fun onActionItemClicked(mode: ActionMode, item: MenuItem) = run(view, item.itemId)
        override fun onDestroyActionMode(mode: ActionMode) = closed(mode)
        override fun onGetContentRect(mode: ActionMode, on: AndroidView, out: PixelRect) = selectionBounds(view, out)
      }, ActionMode.TYPE_FLOATING)
    } else {
      view.startActionMode(object : ActionMode.Callback {
        override fun onCreateActionMode(mode: ActionMode, menu: Menu) = fill(menu)
        override fun onPrepareActionMode(mode: ActionMode, menu: Menu) = false
        override fun onActionItemClicked(mode: ActionMode, item: MenuItem) = run(view, item.itemId)
        override fun onDestroyActionMode(mode: ActionMode) = closed(mode)
      })
    }
  }

  private fun closed(mode: ActionMode) {
    if (menu === mode) menu = null
  }

  private fun fill(menu: Menu): Boolean {
    menu.add(0, android.R.id.copy, 0, android.R.string.copy).setShowAsAction(MenuItem.SHOW_AS_ACTION_ALWAYS)
    menu.add(0, android.R.id.selectAll, 1, android.R.string.selectAll).setShowAsAction(MenuItem.SHOW_AS_ACTION_IF_ROOM)
    return true
  }

  private fun run(view: AndroidView, item: Int): Boolean {
    if (item == android.R.id.copy) {
      copy(view.context)
      clear()
    } else {
      select(view)
      showHandles(view)
      showMenu(view)
    }
    return true
  }

  internal fun copy(context: Context) {
    val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return
    clipboard.setPrimaryClip(ClipData.newPlainText(null, text()))
  }

  private fun selectionBounds(view: AndroidView, out: PixelRect) {
    val all = RectF()
    for (host in selected) {
      val toRoot = Geometry.toRoot(host)
      for (part in parts(host)) for (box in host.rangeRects(part.first, part.last + 1)) {
        toRoot.mapRect(box)
        if (all.isEmpty) all.set(box) else all.union(box)
      }
    }
    val back = Matrix()
    if (Geometry.toRoot(view).invert(back)) back.mapRect(all)
    all.roundOut(out)
    if (!out.intersect(0, 0, view.width, view.height)) out.set(0, 0, view.width, 0)
  }

  internal fun highlightColor(context: Context): Int {
    val theme = ThemelessContext.themed(context).obtainStyledAttributes(HANDLE_ATTRS)
    return theme.getColor(2, DEFAULT_HIGHLIGHT).also { theme.recycle() }
  }
}
