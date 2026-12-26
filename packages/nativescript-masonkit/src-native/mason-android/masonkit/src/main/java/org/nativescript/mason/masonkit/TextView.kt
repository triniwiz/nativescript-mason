package org.nativescript.mason.masonkit

import android.annotation.SuppressLint
import android.app.assist.AssistStructure
import android.content.Context
import android.content.res.Resources
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffColorFilter
import android.graphics.PointF
import android.graphics.Rect
import android.graphics.RectF
import android.os.Bundle
import android.graphics.Typeface
import android.os.Build
import android.text.StaticLayout
import android.text.TextPaint
import android.widget.TextView.BufferType
import android.util.AttributeSet
import android.util.TypedValue
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.ViewConfiguration
import android.view.ContextThemeWrapper
import android.view.View
import android.view.ViewGroup
import android.view.ViewStructure
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeProvider
import androidx.core.graphics.withSave
import androidx.core.graphics.withTranslation
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.core.view.accessibility.AccessibilityNodeProviderCompat
import androidx.customview.widget.ExploreByTouchHelper
import org.nativescript.fontmanager.FontStyle
import org.nativescript.fontmanager.FontWeight
import org.nativescript.mason.masonkit.Styles.TextJustify
import org.nativescript.mason.masonkit.Styles.TextWrap
import org.nativescript.mason.masonkit.enums.AlignItems
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.FlexDirection
import org.nativescript.mason.masonkit.enums.JustifyContent
import org.nativescript.mason.masonkit.enums.JustifyItems
import org.nativescript.mason.masonkit.enums.TextAlign
import org.nativescript.mason.masonkit.enums.TextType
import org.nativescript.mason.masonkit.events.Event
import java.lang.ref.WeakReference
import java.nio.ByteBuffer
import java.util.WeakHashMap
import kotlin.math.abs

val white_space = "\\s+".toRegex()

// How wide text that doesn't wrap is laid out (TextEngine.buildStaticLayoutCached).
private const val UNWRAPPED_WIDTH = 1_000_000

// Paint and metrics for drawing upright glyphs in vertical text; draws run on the UI thread.
private val uprightPaint = TextPaint(Paint.ANTI_ALIAS_FLAG)
private val uprightGlyphMetrics = Paint.FontMetrics()

internal class ThemelessContext private constructor(base: Context, template: android.widget.TextView) :
  ContextThemeWrapper(base, base.resources.newTheme()) {
  // The paint a themed platform TextView starts with (flags, typeface, density, locale).
  // TextPaint.set, unlike the copy constructor, also copies density, which dip sizes use.
  // Unhinted advances: whole-pixel glyphs drift at fractional densities (2.625, 2.75).
  private val templatePaint = TextPaint().apply { set(template.paint); isSubpixelText = true; isLinearText = true }

  fun newTextPaint(): TextPaint = TextPaint().apply { set(templatePaint) }

  companion object {
    private val wrappers = WeakHashMap<Context, WeakReference<ThemelessContext>>()

    @Synchronized
    /** A text paint with the platform TextView's defaults, for views built on [context]. */
    fun textPaint(context: Context): TextPaint {
      val wrapped = wrap(context)
      return (wrapped as? ThemelessContext)?.newTextPaint()
        ?: TextPaint().apply { set(android.widget.TextView(context).paint); isSubpixelText = true; isLinearText = true }
    }

    fun wrap(context: Context): Context {
      if (Build.VERSION.SDK_INT < Build.VERSION_CODES.M || context is ThemelessContext) return context
      wrappers[context]?.get()?.let { return it }
      val wrapper = ThemelessContext(context, android.widget.TextView(context))
      wrappers[context] = WeakReference(wrapper)
      return wrapper
    }

    // Widgets that draw from the theme (scrollbars, text selection, pickers) may be handed a Mason view's context.
    fun themed(context: Context): Context = if (context is ThemelessContext) context.baseContext else context
  }
}

/**
 * A Mason text element. It lays out and draws its text itself, and is a ViewGroup so the
 * inline boxes in its text can be real child views.
 */
// background-clip: text masks are the glyphs drawn opaque black.
private val GLYPH_MASK_FILTER = PorterDuffColorFilter(Color.BLACK, PorterDuff.Mode.SRC)

open class TextView @JvmOverloads constructor(
  context: Context, attrs: AttributeSet? = null, override: Boolean = false
) : ViewGroup(if (attrs == null) ThemelessContext.wrap(context) else context, attrs), Element, MeasureFunc,
  TextContainer, OrdersChildren {

  private val textPaint: TextPaint = ThemelessContext.textPaint(context)

  private var preparedRunPaint: TextPaint? = null

  internal fun preparedPaint(run: Spans.RunStyleSpan?): TextPaint {
    if (run == null) return textPaint
    val paint = preparedRunPaint ?: TextPaint().also { preparedRunPaint = it }
    paint.set(textPaint)
    run.updateDrawState(paint)
    return paint
  }

  // The float content width layout measured the text at; the view's width is whole pixels.
  private val layoutContentWidth: Float
    get() = node.run { computedWidth - computedPaddingLeft - computedPaddingRight - computedBorderLeft - computedBorderRight }

  internal fun drawnLines(prepared: PreparedRun, paint: TextPaint = preparedPaint(prepared.runStyle)): DrawnLines? =
    prepared.drawnLines(layoutContentWidth, width - paddingLeft - paddingRight, paint)

  private fun drawPreparedLines(c: Canvas, prepared: PreparedRun): Boolean {
    val paint = preparedPaint(prepared.runStyle)
    val drawn = drawnLines(prepared, paint) ?: return false
    val lines = drawn.lines
    val contentWidth = width - paddingLeft - paddingRight
    val dx = paddingLeft + (containerAlignmentShift(lines, contentWidth)
      ?: prepared.paragraph.unconstrainedAlignmentShift(lines, drawn.lefts, contentWidth))
    val dy = paddingTop + verticalOffset(lines, height - paddingTop - paddingBottom)
    val text = prepared.text
    // Translate rather than add dx to lefts: an aligned nowrap line sits up to a million px right,
    // where floats are coarse, and StaticLayout's glyphs round there.
    c.withTranslation(dx, dy) {
      for (i in 0 until lines.lineCount) {
        val start = lines.lineStart(i)
        val end = lines.lineVisibleEnd(i)
        drawTextRun(text, start, end, start, end, drawn.lefts[i], lines.lineBaseline(i).toFloat(), false, paint)
      }
    }
    return true
  }

  override fun getPaint(): TextPaint = textPaint

  val paint: TextPaint
    @JvmName("masonPaint") get() = textPaint

  override val view: View
    get() = this

  override val style: Style
    get() = node.style

  override val engine: TextEngine by lazy {
    TextEngine(this)
  }

  var type: TextType = TextType.None
    private set

  override lateinit var node: Node
    internal set

  override fun getAlpha(): Float = (if (::node.isInitialized) node.fade else null) ?: super.getAlpha()

  override fun setAlpha(alpha: Float) =
    if (::node.isInitialized) Opacity.set(node, this, alpha) { super.setAlpha(it) } else super.setAlpha(alpha)


  constructor(context: Context, mason: Mason) : this(context, null, true) {
    setup(mason)
  }

  constructor(context: Context, mason: Mason, type: TextType, isAnonymous: Boolean = false) : this(
    context, null, true
  ) {
    this.type = type
    setup(mason, isAnonymous)
  }

  init {
    setWillNotDraw(false)
    if (!::node.isInitialized && !override) {
      setup(Mason.shared)
    }
  }

  override fun setTextSize(size: Float) {
    node.style.fontSize = size
  }


  override fun setTextSize(unit: Int, size: Float) {
    if (unit == TypedValue.COMPLEX_UNIT_SP) {
      node.style.fontSize = size
      return
    }

    val metrics = node.mason.displayMetrics(this)
    val px = TypedValue.applyDimension(
      unit, size, metrics
    )
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
      node.style.fontSize = TypedValue.deriveDimension(
        TypedValue.COMPLEX_UNIT_SP, px, metrics
      )
    } else {
      node.style.fontSize = px / metrics.density
    }
  }


  internal var cachedStaticLayout: android.text.Layout? = null
    private set
  private var cachedStaticLayoutMinWidth = -1
  private var cachedStaticLayoutMaxWidth = -1

  internal fun setCachedStaticLayout(layout: android.text.Layout, minWidth: Int, maxWidth: Int = minWidth) {
    cachedStaticLayout = layout
    cachedStaticLayoutMinWidth = minWidth
    cachedStaticLayoutMaxWidth = maxWidth
  }

  private fun clearCachedStaticLayout() {
    cachedStaticLayout = null
    cachedStaticLayoutMinWidth = -1
    cachedStaticLayoutMaxWidth = -1
  }

  internal fun clearCachedStaticLayouts() {
    clearCachedStaticLayout()
    floatAwareStaticLayout = null
  }

  private fun cachedStaticLayoutFits(contentWidth: Int): Boolean =
    contentWidth in cachedStaticLayoutMinWidth..cachedStaticLayoutMaxWidth

  // Float-aware StaticLayout: wraps text around floated sibling elements
  internal var floatAwareStaticLayout: StaticLayout? = null
  override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
    style.mBackground?.layers?.forEach {
      it.shader = null
      it.shaderWidth = -1
      it.shaderHeight = -1
    } // force rebuild on next draw
    style.invalidateBorderRendererSize()
    // Invalidate cached StaticLayouts when the line length changes.
    val lineLength = if (engine.isVerticalWritingMode) h - paddingTop - paddingBottom
    else w - paddingLeft - paddingRight
    if (!cachedStaticLayoutFits(lineLength)) clearCachedStaticLayout()
    if (floatAwareStaticLayout?.width != lineLength) floatAwareStaticLayout = null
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

  override fun onDraw(canvas: Canvas) {
    engine.flushTextStyleIfNeeded()
    val prepared = engine.preparedRun
    if (prepared == null) engine.applyTextIfNeeded()
    // Suppress view-level border only when this TextView will be flattened
    // and the blockquote bar is drawn as an inline span.
    val ignoreBorder =
      (this.type == TextType.Blockquote && this.engine.shouldFlattenTextContainer(this))
    ViewUtils.onDraw(this, canvas, style, ignoreBorder) { c ->
      if (selectionTo > selectionFrom) drawSelection(c)
      if (prepared != null) {
        if (drawPreparedLines(c, prepared)) {
          forgetDrawnLayout()
          return@onDraw
        }
        engine.applyTextIfNeeded()
      }
      if (node.itemizesChildren) {
        forgetDrawnLayout()
        return@onDraw
      }
      val layout = resolveDrawnLayout() ?: return@onDraw
      drawResolvedLayout(c, layout, true)
      layoutInlineBoxes(layout)
      updateInlineAccessibility()
    }
  }

  /** The glyphs opaque black where onDraw draws them: a `background-clip: text` mask. */
  internal fun drawGlyphMask(c: Canvas) {
    if (node.itemizesChildren) return
    engine.applyTextIfNeeded()
    val layout = resolveDrawnLayout() ?: return
    val paint = layout.paint
    val filter = paint.colorFilter
    setPaintColorFilter(c, paint, GLYPH_MASK_FILTER)
    drawResolvedLayout(c, layout, false)
    setPaintColorFilter(c, paint, filter)
  }

  // Paint applies a color filter natively on its next draw, but Paint.set copies the native
  // paint, so the layout's span paints missed (or kept) it. An empty draw applies it now.
  private fun setPaintColorFilter(c: Canvas, paint: Paint, filter: android.graphics.ColorFilter?) {
    paint.colorFilter = filter
    c.drawText("", 0f, 0f, paint)
  }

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

  override fun drawChild(canvas: Canvas, child: android.view.View, drawingTime: Long): Boolean =
    drawChildAndOutline(style, canvas, child) { super.drawChild(canvas, child, drawingTime) }

  override fun dispatchDraw(canvas: Canvas) {
    if (!node.itemizesChildren) {
      super.dispatchDraw(canvas)
      Outline.flush(style, canvas)
      return
    }
    ViewUtils.drawChildrenOutsetShadows(this, canvas)
    canvas.withSave {
      Style.applyOverflowClip(style, this, node, width.toFloat(), height.toFloat(), includeBorderRadius = true)
      super.dispatchDraw(this)
      Outline.flush(style, this)
    }
  }

  // A descendant's text moved or changed: a text-clipped background paints through it.
  override fun onDescendantInvalidated(child: View, target: View) {
    super.onDescendantInvalidated(child, target)
    ViewUtils.repaintIfTextClipped(this, style)
  }

  // The layout to draw this frame, built if needed, with drawnDx/drawnDy set to its offset.
  private fun resolveDrawnLayout(): android.text.Layout? {
    if (engine.isVerticalWritingMode) {
      val lineLength = height - paddingTop - paddingBottom
      if (floatAwareStaticLayout == null) floatAwareStaticLayout = engine.buildFloatAwareStaticLayout(textPaint)
      if (floatAwareStaticLayout == null &&
        (cachedStaticLayout == null || (lineLength > 0 && !cachedStaticLayoutFits(lineLength)))
      ) {
        engine.rebuildCachedStaticLayout(textPaint, lineLength)
      }
      val layout = floatAwareStaticLayout ?: cachedStaticLayout ?: return null
      drawnLayout = layout
      if (layout.paint === engine.plainTextPaintOrNull) engine.preparePlainTextPaint(textPaint)
      return layout
    }
    // Build float-aware layout lazily if we have floated siblings.
    // Note: cachedStaticLayout may be null here (cleared by onSizeChanged
    // when applyLayoutFlat positions the view), so try building float-aware
    // layout unconditionally.
    if (floatAwareStaticLayout == null) {
      floatAwareStaticLayout = engine.buildFloatAwareStaticLayout(textPaint)
      // Measured before the floats settled: lay out again so the box fits the wrapped lines.
      if (floatAwareStaticLayout != null && !engine.floatExclusions().contentEquals(engine.measuredExclusions)) {
        post { invalidateLayout() }
      }
    }

    // After rotation Taffy reuses cached measure results, so measure() never
    // re-runs to rebuild cachedStaticLayout (cleared by onSizeChanged). Rebuild
    // it here at the current content width so our custom centered draw still
    // runs instead of falling back to the platform's top-aligned TextView.
    val contentWidth = width - paddingLeft - paddingRight
    if (floatAwareStaticLayout == null &&
      (cachedStaticLayout == null || (contentWidth > 0 &&
        (!cachedStaticLayoutFits(contentWidth) || engine.wrapsNarrowerThanBox(cachedStaticLayout!!, contentWidth))))
    ) {
      engine.rebuildCachedStaticLayout(textPaint, contentWidth)
    }

    val layout = floatAwareStaticLayout ?: cachedStaticLayout ?: return null
    val dy = verticalOffset(layout, height - paddingTop - paddingBottom)
    if (layout.paint === engine.plainTextPaintOrNull) engine.preparePlainTextPaint(textPaint)
    // We bypass super.onDraw, which normally insets the layout by the view's
    // padding — so apply paddingLeft/paddingTop here.
    drawnLayout = layout
    drawnDx = paddingLeft.toFloat() + (containerAlignmentShift(layout, contentWidth) ?: unconstrainedAlignmentShift(layout, contentWidth))
    drawnDy = paddingTop.toFloat() + dy
    return layout
  }

  private fun verticalOffset(layout: android.text.Layout, contentH: Int): Float = verticalOffset(
    layout.lineCount, layout.height, contentH
  ) { layout.getLineBaseline(0) + (layout.getLineAscent(0) + layout.getLineDescent(0)) / 2f }

  private fun verticalOffset(lines: PreparedLines, contentH: Int): Float = verticalOffset(
    lines.lineCount, lines.height, contentH
  ) { lines.lineBaseline(0) + (lines.lineAscent(0) + lines.lineDescent(0)) / 2f }

  // Text starts at the top of its box, as on the web, unless its own flex or grid alignment
  // moves it. A button centres its label. One line's glyphs are centred in its line box.
  private inline fun verticalOffset(lineCount: Int, textHeight: Int, contentH: Int, glyphCenter: () -> Float): Float {
    val free = (contentH - textHeight).coerceAtLeast(0)
    val shift = if (free == 0) 0f else free * (if (centersVertically) 0.5f else verticalAlignmentFactor())
    return if (lineCount == 1 && contentH > 0) minOf(contentH, textHeight) / 2f - glyphCenter() + shift else shift
  }

  /** The first or last line's baseline from the top of a [width] by [height] content box, where it is drawn. */
  private fun baselineFromTop(width: Float, height: Float, first: Boolean): Float {
    if (engine.isVerticalWritingMode) return Float.NaN
    // Same rounding as the measure, so a width a float error under it reuses that layout.
    val contentWidth = ceilConstraint(width)
    if (floatAwareStaticLayout == null &&
      (cachedStaticLayout == null || (contentWidth > 0 && !cachedStaticLayoutFits(contentWidth)))
    ) {
      engine.rebuildCachedStaticLayout(textPaint, contentWidth)
    }
    val layout = floatAwareStaticLayout ?: cachedStaticLayout
    if (layout == null || layout.lineCount == 0) return height - style.paint.fontMetricsInt.descent
    return verticalOffset(layout, height.toInt()) + layout.getLineBaseline(if (first) 0 else layout.lineCount - 1)
  }

  private fun drawResolvedLayout(c: Canvas, layout: android.text.Layout, decorations: Boolean) {
    if (engine.isVerticalWritingMode) {
      drawVertical(c, layout, decorations)
      return
    }
    c.withTranslation(drawnDx, drawnDy) {
      layout.draw(this)
      if (decorations) TextDecorations.draw(this, layout)
    }
  }

  /**
   * `white-space: nowrap`/`pre` text is laid out a million pixels wide (see
   * TextEngine.buildStaticLayoutCached), so centred or end-aligned lines land far outside the
   * view. Shifts them to where they'd sit in a [contentWidth]-wide layout; the alignment is
   * read off the layout, so right-to-left text works too.
   */
  private fun unconstrainedAlignmentShift(layout: android.text.Layout, contentWidth: Int): Float {
    if (contentWidth <= 0 || layout.width <= contentWidth || layout.lineCount == 0) return 0f
    val slack = (layout.width - contentWidth).toFloat()
    val indent = engine.textIndentPx(contentWidth.toFloat())
    if (layout.width >= UNWRAPPED_WIDTH && layout.getLineMax(0) + indent > contentWidth) {
      // A line that doesn't fit sticks out at its end side. Layout.drawText's line start, at whole pixels:
      val rtl = layout.getParagraphDirection(0) < 0
      val left = layout.getParagraphLeft(0)
      val right = layout.getParagraphRight(0)
      val margin = left + layout.width - right
      val direction = if (rtl) -1 else 1
      // A BoringLayout rounds its line's width up, but draws from the exact one.
      val widest = if (layout !is android.text.BoringLayout) layout.getLineMax(0)
      else android.text.Layout.getDesiredWidth(layout.text, 0, layout.getLineVisibleEnd(0), layout.paint)
      val extent = (widest - margin).toInt() * direction
      val start = when (layout.getParagraphAlignment(0)) {
        android.text.Layout.Alignment.ALIGN_CENTER ->
          ((right + left - (extent and 1.inv())) shr 1) + ((indent * direction) shr 1)
        android.text.Layout.Alignment.ALIGN_OPPOSITE -> (if (rtl) left else right) - extent
        else -> if (rtl) right - indent else left + indent
      }
      return ((if (rtl) contentWidth - margin - indent else margin + indent) - start).toFloat()
    }
    return when {
      layout.getLineLeft(0) <= 0.5f -> 0f
      layout.getLineRight(0) >= layout.width - 0.5f -> -slack
      else -> -slack / 2f
    }
  }

  private fun containerAlignmentShift(layout: android.text.Layout, contentWidth: Int): Float? {
    val factor = containerAlignmentFactor()
    if (factor == 0f || contentWidth <= 0 || layout.lineCount == 0) return null
    var left = Float.MAX_VALUE
    var right = -Float.MAX_VALUE
    for (i in 0 until layout.lineCount) {
      left = minOf(left, layout.getLineLeft(i))
      right = maxOf(right, layout.getLineRight(i))
    }
    return alignmentShift(factor, left, right, contentWidth)
  }

  // PreparedParagraph.preparableOrNull rejects aligned and indented text in a flex or grid container, so
  // these lines start at 0.
  private fun containerAlignmentShift(lines: PreparedLines, contentWidth: Int): Float? {
    val factor = containerAlignmentFactor()
    if (factor == 0f || contentWidth <= 0) return null
    return alignmentShift(factor, 0f, lines.widest, contentWidth)
  }

  private fun alignmentShift(factor: Float, left: Float, right: Float, contentWidth: Int): Float? {
    val free = contentWidth - (right - left)
    if (free <= 0f) return null
    return factor * free - left
  }

  // How far across the free space the view's own flex or grid alignment puts its text.
  private fun containerAlignmentFactor(): Float {
    if (!style.isValueInitialized) return 0f
    return when (style.display) {
      Display.Flex, Display.InlineFlex -> when (style.flexDirection) {
        FlexDirection.Row -> justifyFactor(style.justifyContent, reversed = false)
        FlexDirection.RowReverse -> justifyFactor(style.justifyContent, reversed = true)
        else -> alignFactor(style.alignItems)
      }
      Display.Grid, Display.InlineGrid, Display.GridLanes, Display.InlineGridLanes -> when (style.justifyItems) {
        JustifyItems.Center -> 0.5f
        JustifyItems.End, JustifyItems.FlexEnd -> 1f
        else -> justifyFactor(style.justifyContent, reversed = false)
      }
      else -> 0f
    }
  }

  // The same, down the free height.
  private fun verticalAlignmentFactor(): Float {
    if (!style.isValueInitialized) return 0f
    return when (style.display) {
      Display.Flex, Display.InlineFlex -> when (style.flexDirection) {
        FlexDirection.Column -> justifyFactor(style.justifyContent, reversed = false)
        FlexDirection.ColumnReverse -> justifyFactor(style.justifyContent, reversed = true)
        else -> alignFactor(style.alignItems)
      }
      Display.Grid, Display.InlineGrid, Display.GridLanes, Display.InlineGridLanes -> alignFactor(style.alignItems)
      else -> 0f
    }
  }

  private fun alignFactor(value: AlignItems): Float = when (value) {
    AlignItems.Center -> 0.5f
    AlignItems.End, AlignItems.FlexEnd -> 1f
    else -> 0f
  }

  private fun justifyFactor(value: JustifyContent, reversed: Boolean): Float = when (value) {
    JustifyContent.Center, JustifyContent.SpaceAround, JustifyContent.SpaceEvenly -> 0.5f
    JustifyContent.End -> 1f
    JustifyContent.FlexEnd -> if (reversed) 0f else 1f
    JustifyContent.Normal, JustifyContent.FlexStart, JustifyContent.SpaceBetween, JustifyContent.Stretch -> if (reversed) 1f else 0f
    JustifyContent.Start -> 0f
  }

  /**
   * writing-mode: vertical-rl / vertical-lr with sideways glyphs. The layout is built with the
   * content height as its line length, then each line is turned 90° clockwise. vertical-rl stacks
   * lines from the right, which is one rotation; vertical-lr stacks them from the left with the
   * glyphs still turned clockwise, so each line is placed on its own.
   */
  private fun drawVertical(c: Canvas, layout: android.text.Layout, decorations: Boolean) {
    val top = paddingTop.toFloat()
    if (style.resolvedWritingMode.toInt() == 1) {
      val save = c.save()
      c.translate((width - paddingRight).toFloat(), top)
      c.rotate(90f)
      layout.draw(c)
      drawUprightGlyphs(c, layout)
      if (decorations) TextDecorations.draw(c, layout)
      c.restoreToCount(save)
      return
    }
    for (i in 0 until layout.lineCount) {
      val lineTop = layout.getLineTop(i)
      val lineBottom = layout.getLineBottom(i)
      val save = c.save()
      c.translate((paddingLeft + lineTop + lineBottom).toFloat(), top)
      c.rotate(90f)
      c.clipRect(0, lineTop, layout.width, lineBottom)
      layout.draw(c)
      drawUprightGlyphs(c, layout, i)
      if (decorations) TextDecorations.draw(c, layout)
      c.restoreToCount(save)
    }
  }

  /**
   * text-orientation: glyphs kept upright are painted clear in the sideways [layout] (see
   * [Spans.UprightGlyphSpan]); draw each turned back, centred in its cell on the line's central
   * baseline. [onlyLine] limits it to one line, for vertical-lr's per-line draw.
   */
  private fun drawUprightGlyphs(c: Canvas, layout: android.text.Layout, onlyLine: Int = -1) {
    val text = layout.text as? android.text.Spanned ?: return
    val spans = text.getSpans(0, text.length, Spans.UprightGlyphSpan::class.java)
    if (spans.isEmpty()) return
    val paint = uprightPaint
    for (span in spans) {
      val start = text.getSpanStart(span)
      val end = text.getSpanEnd(span)
      val line = layout.getLineForOffset(start)
      if (onlyLine >= 0 && line != onlyLine) continue
      val ellipsis = layout.getEllipsisCount(line)
      if (ellipsis > 0 && start >= layout.getLineStart(line) + layout.getEllipsisStart(line)) continue
      paint.set(layout.paint)
      for (style in text.getSpans(start, end, android.text.style.CharacterStyle::class.java)) {
        if (style !is Spans.UprightGlyphSpan) style.updateDrawState(paint)
      }
      paint.letterSpacing = 0f
      paint.textScaleX = 1f
      paint.textAlign = Paint.Align.LEFT
      val cell = span.cell(paint) ?: continue
      // A combined run is set horizontally, squeezed into its cell.
      if (span.combined) paint.textScaleX = minOf(1f, cell.advance / paint.measureText(span.glyph))
      else if (span.wide) paint.fontFeatureSettings = withVerticalForms(paint.fontFeatureSettings)
      paint.getFontMetrics(uprightGlyphMetrics)
      // A half-width mark's glyph is centred on its full cell, of which it keeps one half.
      val cx = layout.getPrimaryHorizontal(start) + when (span.half) {
        PUNCTUATION_OPENING -> 0f
        PUNCTUATION_CLOSING -> cell.advance
        else -> cell.advance / 2f
      }
      val cy = layout.getLineBaseline(line) + (uprightGlyphMetrics.ascent + uprightGlyphMetrics.descent) / 2f
      val glyphWidth = paint.measureText(span.glyph)
      // Full-width glyphs centre their em box (0.12em below the baseline to 0.88em above it),
      // as CSS's central baseline does; others their ascent and descent.
      val baseline = if (span.wide) cy + 0.38f * paint.textSize
      else cy - (uprightGlyphMetrics.ascent + uprightGlyphMetrics.descent) / 2f
      val save = c.save()
      c.rotate(-90f, cx, cy)
      c.drawText(span.glyph, cx - glyphWidth / 2f, baseline, paint)
      c.restoreToCount(save)
    }
  }

  // The layout last drawn and its offset, for mapping touches into it.
  private var drawnLayout: android.text.Layout? = null
  private var drawnDx = 0f
  private var drawnDy = 0f

  /** Maps a point in this view into the drawn layout's coordinates, undoing [drawVertical]. */
  private fun toLayoutPoint(x: Float, y: Float): PointF? {
    val layout = drawnLayout ?: return null
    if (!engine.isVerticalWritingMode) return PointF(x - drawnDx, y - drawnDy)
    val lx = y - paddingTop
    if (style.resolvedWritingMode.toInt() == 1) return PointF(lx, width - paddingRight - x)
    for (i in 0 until layout.lineCount) {
      val lineTop = layout.getLineTop(i)
      val lineBottom = layout.getLineBottom(i)
      val ly = paddingLeft + lineTop + lineBottom - x
      if (ly >= lineTop && ly < lineBottom) return PointF(lx, ly)
    }
    return null
  }

  /** Undoes [toLayoutPoint] for a box on one line of [layout]. */
  private fun fromLayoutRect(layout: android.text.Layout, line: Int, box: RectF): RectF {
    if (!engine.isVerticalWritingMode) return box.apply { offset(drawnDx, drawnDy) }
    val top = box.left + paddingTop
    val bottom = box.right + paddingTop
    if (style.resolvedWritingMode.toInt() == 1) {
      val right = width - paddingRight
      return RectF(right - box.bottom, top, right - box.top, bottom)
    }
    val across = paddingLeft + layout.getLineTop(line) + layout.getLineBottom(line)
    return RectF(across - box.bottom, top, across - box.top, bottom)
  }

  /** Where this view draws the text and boxes of [target], one box a line, in view coordinates. */
  internal fun inlineRects(target: Node): List<RectF> {
    val layout = resolveDrawnLayout() ?: return emptyList()
    return engine.inlineRects(layout, target).map { (line, box) -> fromLayoutRect(layout, line, box) }
  }

  internal var selectionFrom = 0
    private set
  internal var selectionTo = 0
    private set

  internal fun setSelected(from: Int, to: Int): Boolean {
    if (from == selectionFrom && to == selectionTo) return false
    selectionFrom = from
    selectionTo = to
    invalidate()
    return true
  }

  private fun selectionLayout(): android.text.Layout? {
    if (node.itemizesChildren) return null
    engine.applyTextIfNeeded()
    return resolveDrawnLayout()
  }

  internal fun selectableText(): String = selectionLayout()?.text?.toString() ?: ""

  /** Start, end and node of each element flattened into this text, outermost first. */
  internal fun inlineRanges(): List<Triple<Int, Int, Node>> {
    val text = selectionLayout()?.text as? android.text.Spanned ?: return emptyList()
    return text.getSpans(0, text.length, TextEngine.NodeSpan::class.java)
      .map { Triple(text.getSpanStart(it), text.getSpanEnd(it), it.node) }.sortedByDescending { it.second - it.first }
  }

  internal fun rangeRects(start: Int, end: Int): List<RectF> {
    val layout = selectionLayout() ?: return emptyList()
    return engine.rangeRects(layout, start, minOf(end, layout.text.length)).map { (line, box) -> fromLayoutRect(layout, line, box) }
  }

  /** The caret position nearest (x, y). */
  internal fun offsetAt(x: Float, y: Float): Int {
    val layout = selectionLayout() ?: return 0
    val point = toLayoutPoint(x, y) ?: return 0
    if (point.y < 0) return 0
    if (point.y >= layout.height) return layout.text.length
    return layout.getOffsetForHorizontal(layout.getLineForVertical(point.y.toInt()), point.x)
  }

  /** The caret at [offset]; a selection's [end] stays on the line it ends. */
  internal fun caretBox(offset: Int, end: Boolean): RectF? {
    val layout = selectionLayout() ?: return null
    val at = offset.coerceIn(0, layout.text.length)
    val line = layout.getLineForOffset(if (end && at > 0) at - 1 else at)
    val x = if (end && at >= layout.getLineEnd(line)) {
      if (layout.getParagraphDirection(line) == android.text.Layout.DIR_RIGHT_TO_LEFT) layout.getLineLeft(line) else layout.getLineRight(line)
    } else layout.getPrimaryHorizontal(at)
    return fromLayoutRect(layout, line, RectF(x, layout.getLineTop(line).toFloat(), x, layout.getLineBottom(line).toFloat()))
  }

  private fun drawSelection(c: Canvas) {
    val paint = Paint().apply { color = TextSelection.highlightColor(context) }
    for (part in TextSelection.parts(this)) for (box in rangeRects(part.first, part.last + 1)) c.drawRect(box, paint)
  }

  override fun onDetachedFromWindow() {
    super.onDetachedFromWindow()
    if (TextSelection.used) TextSelection.removed(this)
  }

  /** The inline element this view draws at (x, y), in view coordinates. */
  internal fun inlineNodeAt(x: Float, y: Float): Node? {
    val layout = drawnLayout ?: return null
    val point = toLayoutPoint(x, y) ?: return null
    return engine.inlineNodeAt(layout, point.x, point.y)
  }

  // An inline element being pressed: an inline box or a flattened element such as <a>.
  private var inlineTarget: Node? = null
  private var inlineTracking = false
  private var inlineDownX = 0f
  private var inlineDownY = 0f

  /** The pressed inline element and its ancestors inside this container. */
  private fun setInlinePressed(target: Node, pressed: Boolean) {
    var current: Node? = target
    while (current != null && current !== node) {
      current.setPseudo(PseudoState.ACTIVE, pressed)
      current = current.parent
    }
    (target.view as? View)?.isPressed = pressed
    invalidate()
  }

  private fun endInlineTap() {
    inlineTarget?.let { setInlinePressed(it, false) }
    inlineTarget = null
  }

  // Inline boxes and flattened elements are drawn by this view, so it routes their taps: the
  // click goes to the element under the finger and bubbles from there, as on the web.
  @SuppressLint("ClickableViewAccessibility")
  override fun onTouchEvent(event: MotionEvent): Boolean {
    when (event.actionMasked) {
      MotionEvent.ACTION_DOWN -> {
        endInlineTap()
        inlineTracking = false
        val layout = drawnLayout
        val point = if (layout != null && isEnabled) toLayoutPoint(event.x, event.y) else null
        val target = point?.let { engine.inlineNodeAt(layout!!, it.x, it.y) }
        if (target != null && node.mason.hasListenerOnPath(target, "click")) {
          inlineTarget = target
          inlineTracking = true
          inlineDownX = event.x
          inlineDownY = event.y
          setInlinePressed(target, true)
          return true
        }
      }

      MotionEvent.ACTION_MOVE -> {
        if (inlineTracking) {
          val slop = ViewConfiguration.get(context).scaledTouchSlop
          if (abs(event.x - inlineDownX) > slop || abs(event.y - inlineDownY) > slop) endInlineTap()
          return true
        }
      }

      MotionEvent.ACTION_UP -> {
        if (inlineTracking) {
          val target = inlineTarget
          endInlineTap()
          inlineTracking = false
          target?.let { dispatchInlineClick(it) }
          return true
        }
      }

      MotionEvent.ACTION_CANCEL -> {
        if (inlineTracking) {
          endInlineTap()
          inlineTracking = false
          return true
        }
      }
    }
    return super.onTouchEvent(event)
  }

  private fun dispatchInlineClick(target: Node) {
    (target.view as? EventTarget)?.let {
      node.mason.dispatch(Event(type = "click").apply { this.target = it })
    }
  }

  /** Maps a rect in the drawn layout's coordinates back into this view, the inverse of [toLayoutPoint]. */
  private fun toViewRect(r: RectF): Rect {
    val layout = drawnLayout
    if (layout == null || !engine.isVerticalWritingMode) {
      return Rect((r.left + drawnDx).toInt(), (r.top + drawnDy).toInt(), (r.right + drawnDx).toInt(), (r.bottom + drawnDy).toInt())
    }
    val top = paddingTop + r.left
    val bottom = paddingTop + r.right
    if (style.resolvedWritingMode.toInt() == 1) {
      val right = width - paddingRight
      return Rect((right - r.bottom).toInt(), top.toInt(), (right - r.top).toInt(), bottom.toInt())
    }
    val line = layout.getLineForVertical(r.centerY().toInt())
    val sum = paddingLeft + layout.getLineTop(line) + layout.getLineBottom(line)
    return Rect((sum - r.bottom).toInt(), top.toInt(), (sum - r.top).toInt(), bottom.toInt())
  }

  /** Exposes inline boxes and links drawn by this view as virtual accessibility nodes. */
  private inner class InlineAccessibility : ExploreByTouchHelper(this) {
    var items: List<TextEngine.InlineItem> = emptyList()

    fun refresh() {
      items = drawnLayout?.let { engine.inlineAccessibilityItems(it) } ?: emptyList()
    }

    override fun getVirtualViewAt(x: Float, y: Float): Int {
      val p = toLayoutPoint(x, y) ?: return INVALID_ID
      val index = items.indexOfFirst { it.bounds.contains(p.x, p.y) }
      return if (index >= 0) index else INVALID_ID
    }

    override fun getVisibleVirtualViews(virtualViewIds: MutableList<Int>) {
      refresh()
      for (i in items.indices) virtualViewIds.add(i)
    }

    override fun onPopulateNodeForVirtualView(virtualViewId: Int, node: AccessibilityNodeInfoCompat) {
      val item = items.getOrNull(virtualViewId)
      if (item == null) {
        node.contentDescription = ""
        node.setBoundsInParent(Rect(0, 0, 1, 1))
        return
      }
      node.contentDescription = item.label
      node.className = if (item.isButton) "android.widget.Button" else "android.widget.TextView"
      node.setBoundsInParent(toViewRect(item.bounds).takeUnless { it.isEmpty } ?: Rect(0, 0, 1, 1))
      node.isClickable = true
      node.addAction(AccessibilityNodeInfoCompat.ACTION_CLICK)
    }

    override fun onPerformActionForVirtualView(virtualViewId: Int, action: Int, arguments: Bundle?): Boolean {
      if (action != AccessibilityNodeInfoCompat.ACTION_CLICK) return false
      val item = items.getOrNull(virtualViewId) ?: return false
      dispatchInlineClick(item.node)
      return true
    }
  }

  private var inlineAccessibility: InlineAccessibility? = null
  private var inlineAccessibilityLayout: android.text.Layout? = null

  private fun forgetDrawnLayout() {
    if (drawnLayout == null) return
    drawnLayout = null
    inlineAccessibilityLayout = null
    inlineAccessibility?.invalidateRoot()
  }

  // Installed only while accessibility is on and the text holds inline elements.
  private fun updateInlineAccessibility() {
    val layout = drawnLayout ?: return
    if (layout === inlineAccessibilityLayout || accessibilityManager?.isEnabled != true) return
    inlineAccessibilityLayout = layout
    val helper = inlineAccessibility
    if (helper == null) {
      if (!engine.hasInlineItems(layout)) return
      inlineAccessibility = InlineAccessibility()
    } else {
      helper.invalidateRoot()
    }
  }

  private var inlineProvider: AccessibilityNodeProvider? = null

  // A provider rather than a delegate: NativeScript core replaces every view's delegate.
  override fun getAccessibilityNodeProvider(): AccessibilityNodeProvider? {
    val helper = inlineAccessibility ?: return super.getAccessibilityNodeProvider()
    inlineProvider?.let { return it }
    val compat = helper.getAccessibilityNodeProvider(this) ?: return super.getAccessibilityNodeProvider()
    return InlineProvider(compat).also { inlineProvider = it }
  }

  /**
   * The link helper's provider, plus this view's real children (inline boxes). The helper only
   * knows virtual children, so they are added to its host node afterwards.
   */
  private inner class InlineProvider(private val compat: AccessibilityNodeProviderCompat) : AccessibilityNodeProvider() {
    override fun createAccessibilityNodeInfo(virtualViewId: Int): AccessibilityNodeInfo? {
      val info = compat.createAccessibilityNodeInfo(virtualViewId)?.unwrap() ?: return null
      if (virtualViewId == HOST_VIEW_ID) {
        for (i in 0 until childCount) info.addChild(getChildAt(i))
      }
      return info
    }

    override fun performAction(virtualViewId: Int, action: Int, arguments: Bundle?): Boolean =
      compat.performAction(virtualViewId, action, arguments)

    override fun findAccessibilityNodeInfosByText(text: String, virtualViewId: Int): MutableList<AccessibilityNodeInfo>? =
      compat.findAccessibilityNodeInfosByText(text, virtualViewId)?.map { it.unwrap() }?.toMutableList()

    override fun findFocus(focus: Int): AccessibilityNodeInfo? = compat.findFocus(focus)?.unwrap()
  }

  override fun dispatchHoverEvent(event: MotionEvent): Boolean = dispatchMasonHover(event) {
    inlineAccessibility?.dispatchHoverEvent(it) == true || super.dispatchHoverEvent(it)
  }

  var textContent: String
    get() {
      return engine.textContent
    }
    set(value) {
      // Invalidate our cached layout when text changes
      clearCachedStaticLayout()
      floatAwareStaticLayout = null
      engine.textContent = value
    }

  // The built text, as last applied by the engine.
  private var currentText: CharSequence = ""

  override fun setText(text: CharSequence, type: BufferType) {
    clearCachedStaticLayout()
    floatAwareStaticLayout = null
    currentText = text
    syncInlineBoxViews()
  }

  // The inline boxes in this text are its child views; the text only leaves room for them.
  private fun syncInlineBoxViews() {
    if (node.itemizesChildren) return
    // The text that draws this one holds its boxes.
    if (node.layoutParent?.textHost?.engine?.shouldFlattenTextContainer(this) == true) return
    val wanted = ArrayList<View>()
    engine.forEachInlineBox(currentText) { box, _ -> (box.view as? View)?.let { wanted.add(it) } }
    // A fixed box already in its host stays there.
    for (box in engine.outOfFlow) if (box.fixedOriginalParent == null) (box.view as? View)?.let { wanted.add(it) }
    if (wanted.isEmpty() && childCount == 0) return
    var changed = false
    for (i in childCount - 1 downTo 0) {
      val child = getChildAt(i)
      if (child !in wanted) {
        removeViewInLayout(child)
        (child as? Element)?.node?.let {
          if (it.inlineTurn != 0f) {
            it.inlineTurn = 0f
            it.style.applyTransformToView()
          }
        }
        changed = true
      }
    }
    for (view in wanted) {
      if (view.parent === this) continue
      node.detachViewQuietly(view)
      addViewInLayout(view, -1, view.layoutParams ?: generateDefaultLayoutParams(), true)
      changed = true
    }
    if (changed) invalidate()
  }

  internal fun releaseInlineBoxes() {
    for (i in 0 until childCount) {
      val box = (getChildAt(i) as? Element)?.node ?: continue
      if (box.inlineTurn == 0f) continue
      box.inlineTurn = 0f
      box.style.applyTransformToView()
    }
  }

  // Lays each inline box out where the drawn text left room for it.
  private fun layoutInlineBoxes(layout: android.text.Layout) {
    if (childCount == 0) return
    engine.forEachInlineBox(layout.text) { box, rect ->
      val view = box.view as? View ?: return@forEachInlineBox
      if (rect == null || view.parent !== this) return@forEachInlineBox
      placeInlineBox(box, view, toViewRect(rect))
    }
  }

  /**
   * Lays out an inline box during Mason's layout pass: where the drawn text left room for it,
   * or, before the text has been drawn, where Mason placed it.
   */
  internal fun layoutInlineBox(box: Node, view: View, x: Int, y: Int, width: Int, height: Int) {
    var drawn: RectF? = null
    drawnLayout?.let { layout ->
      engine.forEachInlineBox(layout.text) { n, rect -> if (n === box && rect != null) drawn = rect }
    }
    placeInlineBox(box, view, drawn?.let { toViewRect(it) } ?: Rect(x, y, x + width, y + height))
  }

  private fun placeInlineBox(box: Node, view: View, rect: Rect) {
    var r = rect
    // A form control in vertical text runs down the page like the text: the platform control
    // is horizontal, so it is laid out unturned around the same centre and turned clockwise.
    val turn = if (view is Input && engine.isVerticalWritingMode) 90f else 0f
    if (turn != 0f) {
      val left = r.centerX() - r.height() / 2
      val top = r.centerY() - r.width() / 2
      r = Rect(left, top, left + r.height(), top + r.width())
    }
    if (box.inlineTurn != turn) {
      box.inlineTurn = turn
      box.style.applyTransformToView()
    }
    if (view.left != r.left || view.top != r.top || view.right != r.right || view.bottom != r.bottom ||
      view.isLayoutRequested
    ) {
      view.measure(
        MeasureSpec.makeMeasureSpec(r.width().coerceAtLeast(0), MeasureSpec.EXACTLY),
        MeasureSpec.makeMeasureSpec(r.height().coerceAtLeast(0), MeasureSpec.EXACTLY)
      )
      view.layout(r.left, r.top, r.right, r.bottom)
    }
    if (view is Input) {
      view.layoutChildInside(
        r.width(),
        r.height(),
        box.computedPaddingLeft.toInt() + box.computedBorderLeft.toInt(),
        box.computedPaddingTop.toInt() + box.computedBorderTop.toInt(),
        box.computedPaddingRight.toInt() + box.computedBorderRight.toInt(),
        box.computedPaddingBottom.toInt() + box.computedBorderBottom.toInt()
      )
    }
  }


  internal fun setTextDeferred(text: CharSequence, type: BufferType) = setText(text, type)

  /**
   * The text as laid out. Setting it replaces the content with a single text node shown as
   * given, spans included, as on a platform TextView.
   */
  var text: CharSequence
    get() = currentText
    set(value) {
      textContent = value.toString()
      (node.children.singleOrNull() as? TextNode)?.verbatim = value
      engine.invalidateInlineSegments()
    }

  private val accessibilityManager by lazy {
    context.getSystemService(Context.ACCESSIBILITY_SERVICE) as? android.view.accessibility.AccessibilityManager
  }

  // Plain text alone composites without a layer, as the platform TextView does.
  override fun hasOverlappingRendering(): Boolean {
    return background?.current != null || childCount > 0 || isHorizontalFadingEdgeEnabled
  }

  /** The text for accessibility and autofill, without inline-box placeholders. */
  private fun readableText(): CharSequence {
    if (node.itemizesChildren) return if (this is Button || type == TextType.A) node.descendantText else ""
    var text = currentText
    // A marker (list bullet, summary triangle) isn't part of the accessible name.
    val marker = engine.insideMarker
    if (marker.isNotEmpty() && text.startsWith(marker)) text = text.subSequence(marker.length, text.length)
    return if (text.indexOf('\uFFFC') >= 0 || text.indexOf(Constants.MARGIN_SPACER) >= 0) Constants.plainText(text.toString()) else text
  }

  override fun getAccessibilityClassName(): CharSequence = "android.widget.TextView"

  override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
    withoutDelegateWhileNoService { super.onInitializeAccessibilityNodeInfo(info) }
    info.text = readableText().let { if (A11y.serviceOn(context)) it else it.toString() }
    if (type.isHeading) AccessibilityNodeInfoCompat.wrap(info).isHeading = true
  }

  override fun onPopulateAccessibilityEvent(event: AccessibilityEvent) {
    super.onPopulateAccessibilityEvent(event)
    val text = readableText()
    if (text.isNotEmpty()) event.text.add(text)
  }

  override fun findViewsWithText(outViews: ArrayList<View>, searched: CharSequence?, flags: Int) {
    super.findViewsWithText(outViews, searched, flags)
    if (searched.isNullOrEmpty() || flags and FIND_VIEWS_WITH_TEXT == 0 || outViews.contains(this)) return
    if (readableText().toString().contains(searched.toString(), ignoreCase = true)) outViews.add(this)
  }

  // ViewStructure.setText copies a Spanned (TextUtils.trimNoCopySpans) for every appeared text.
  override fun onProvideContentCaptureStructure(structure: ViewStructure, flags: Int) {
    provideTextStructure(structure, readableText().toString())
  }

  override fun onProvideStructure(structure: ViewStructure) {
    provideTextStructure(structure, readableText())
  }

  private fun provideTextStructure(structure: ViewStructure, text: CharSequence) {
    provideViewStructure(structure)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) structure.setReceiveContentMimeTypes(receiveContentMimeTypes)
    val lines = engine.preparedRun?.let { drawnLines(it)?.lines }
      ?: (floatAwareStaticLayout ?: cachedStaticLayout)?.takeIf { it.text.length == text.length }?.let(::LayoutLines)
    if (lines == null || lines.lineCount <= 1 || engine.isVerticalWritingMode) {
      structure.setText(text, -1, -1)
    } else {
      provideVisibleLines(structure, text, lines)
    }
    var style = 0
    val typefaceStyle = textPaint.typeface?.style ?: Typeface.NORMAL
    if (typefaceStyle and Typeface.BOLD != 0 || textPaint.flags and Paint.FAKE_BOLD_TEXT_FLAG != 0) style = style or AssistStructure.ViewNode.TEXT_STYLE_BOLD
    if (typefaceStyle and Typeface.ITALIC != 0) style = style or AssistStructure.ViewNode.TEXT_STYLE_ITALIC
    if (textPaint.flags and Paint.UNDERLINE_TEXT_FLAG != 0) style = style or AssistStructure.ViewNode.TEXT_STYLE_UNDERLINE
    if (textPaint.flags and Paint.STRIKE_THRU_TEXT_FLAG != 0) style = style or AssistStructure.ViewNode.TEXT_STYLE_STRIKE_THRU
    structure.setTextStyle(textPaint.textSize, textPaint.color, AssistStructure.ViewNode.TEXT_COLOR_UNDEFINED, style)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
      structure.setMinTextEms(-1)
      structure.setMaxTextEms(-1)
      structure.setMaxTextLength(-1)
    }
  }

  private fun provideVisibleLines(structure: ViewStructure, text: CharSequence, lines: TextLines) {
    val location = IntArray(2)
    getLocationInWindow(location)
    var root: android.view.View = this
    while (true) root = root.parent as? android.view.View ?: break
    val top = if (location[1] >= 0) 0 else -location[1]
    fun lineAt(y: Int) = lines.lineForVertical(y - paddingTop + scrollY)
    val topLine = lineAt(top)
    val bottomLine = lineAt(top + root.height - 1)
    val contextLines = (bottomLine - topLine) / 2
    val topChar = lines.lineStart((topLine - contextLines).coerceAtLeast(0))
    val bottomChar = lines.lineEnd((bottomLine + contextLines).coerceAtMost(lines.lineCount - 1))
    val visible = if (topChar > 0 || bottomChar < text.length) text.subSequence(topChar, bottomChar) else text
    structure.setText(visible, -1 - topChar, -1 - topChar)
    val count = bottomLine - topLine + 1
    structure.setTextLines(
      IntArray(count) { lines.lineStart(topLine + it) },
      IntArray(count) { lines.lineBaseline(topLine + it) + paddingTop }
    )
  }

  private class LayoutLines(private val layout: android.text.Layout) : TextLines {
    override val lineCount: Int
      get() = layout.lineCount

    override fun lineStart(line: Int) = layout.getLineStart(line)
    override fun lineEnd(line: Int) = layout.getLineEnd(line)
    override fun lineTop(line: Int) = layout.getLineTop(line)
    override fun lineBaseline(line: Int) = layout.getLineBaseline(line)
    override fun lineForVertical(y: Int) = layout.getLineForVertical(y)
  }

  private fun provideViewStructure(structure: ViewStructure) {
    val id = id
    var pkg: String? = null
    var type: String? = null
    var entry: String? = null
    if (id != NO_ID && !(id and 0xFF000000.toInt() == 0 && id and 0x00FFFFFF != 0)) {
      try {
        pkg = resources.getResourcePackageName(id)
        type = resources.getResourceTypeName(id)
        entry = resources.getResourceEntryName(id)
      } catch (_: Resources.NotFoundException) {
      }
    }
    structure.setId(id, pkg, type, entry)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) structure.setImportantForAutofill(importantForAutofill)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) structure.setReceiveContentMimeTypes(receiveContentMimeTypes)
    structure.setDimens(left, top, scrollX, scrollY, width, height)
    structure.setVisibility(visibility)
    structure.setEnabled(isEnabled)
    if (isClickable) structure.setClickable(true)
    if (isFocusable) structure.setFocusable(true)
    if (isFocused) structure.setFocused(true)
    if (isSelected) structure.setSelected(true)
    if (isActivated) structure.setActivated(true)
    if (isLongClickable) structure.setLongClickable(true)
    if (isOpaque && Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) structure.setOpaque(true)
    if (isContextClickable) structure.setContextClickable(true)
    structure.setClassName(accessibilityClassName.toString())
    structure.setContentDescription(contentDescription)
  }

  internal open fun createOwnNode(mason: Mason, isAnonymous: Boolean): Node =
    mason.createTextEngineNode(this, isAnonymous)

  // A button centres its label, several lines included.
  internal open val centersVertically: Boolean
    get() = false

  internal fun setup(mason: Mason, isAnonymous: Boolean = false) {
    node = createOwnNode(mason, isAnonymous).apply {
      view = this@TextView
      this.isAnonymous = isAnonymous
    }
    // Web user-agent default font-size/margin numbers live in mason-core
    // (single source of truth, see ua_default_for_tag); this scales them from
    // CSS px to device pixels by display density. Must stay in sync with iOS
    // MasonText.swift's equivalent call.
    val density = node.mason.displayMetrics(this).density
    // ua = [fontSize, marginTop, marginBottom, marginLeft, marginRight], set as `margin-block` and
    // `margin-inline` so vertical text gets them on its left and right. The block ones are em of
    // the element's own font size.
    val uaMargin = { ua: FloatArray ->
      val em = if (ua[0] > 0f) ua[0] else 16f
      node.style.setLogicalMargin(ua[1] / em * density, ua[4] * density, ua[2] / em * density, ua[3] * density, blockEm = true)
    }

    setPadding(0, 0, 0, 0)
    background = null

    if (type != TextType.None) {
      node.style.inBatch = true

      when (type) {
        TextType.Span -> {
          style.display = Display.Inline
        }

        TextType.Code -> {
          style.fontFamily = "monospace"
          style.display = Display.Inline
        }

        TextType.H1 -> {
          node.style.display = Display.Block
          style.fontWeight = FontWeight.Bold
          val ua = Mason.nativeUaDefaultForTag("h1") // fontSize 2em, margin 0.67em
          style.setFontSizePercent(ua[0] / 16f * 100f) // em: follows the parent
          uaMargin(ua)
        }

        TextType.H2 -> {
          node.style.display = Display.Block
          style.fontWeight = FontWeight.Bold
          val ua = Mason.nativeUaDefaultForTag("h2") // fontSize 1.5em, margin 0.83em
          style.setFontSizePercent(ua[0] / 16f * 100f) // em: follows the parent
          uaMargin(ua)
        }

        TextType.H3 -> {
          node.style.display = Display.Block
          style.fontWeight = FontWeight.Bold
          val ua = Mason.nativeUaDefaultForTag("h3") // fontSize 1.17em ≈ 18.72, margin 1em
          style.setFontSizePercent(ua[0] / 16f * 100f) // em: follows the parent
          uaMargin(ua)
        }

        TextType.H4 -> {
          node.style.display = Display.Block
          style.fontWeight = FontWeight.Bold
          val ua = Mason.nativeUaDefaultForTag("h4") // fontSize 1em (16), margin 1.33em
          style.setFontSizePercent(ua[0] / 16f * 100f) // em: follows the parent
          uaMargin(ua)
        }

        TextType.H5 -> {
          node.style.display = Display.Block
          style.fontWeight = FontWeight.Bold
          val ua = Mason.nativeUaDefaultForTag("h5") // fontSize 0.83em ≈ 13.28, margin 1.67em
          style.setFontSizePercent(ua[0] / 16f * 100f) // em: follows the parent
          uaMargin(ua)
        }

        TextType.H6 -> {
          node.style.display = Display.Block
          style.fontWeight = FontWeight.Bold
          val ua = Mason.nativeUaDefaultForTag("h6") // fontSize 0.67em ≈ 10.72, margin 2.33em
          style.setFontSizePercent(ua[0] / 16f * 100f) // em: follows the parent
          uaMargin(ua)
        }

        TextType.Li -> {
          // Browsers give <li> `display:list-item`; marker rendering here is
          // handled separately by View.kt's drawListItemMarkers, so plain
          // Block is enough to keep siblings from running together inline.
          node.style.display = Display.Block
        }

        TextType.Blockquote -> {
          node.style.display = Display.Block
          uaMargin(Mason.nativeUaDefaultForTag("blockquote")) // 1em 40px
        }

        TextType.B, TextType.Strong -> {
          style.fontWeight = FontWeight.Bold
          style.display = Display.Inline
        }

        TextType.Pre -> {
          node.style.display = Display.Block
          style.fontFamily = "monospace"
          whiteSpace = Styles.WhiteSpace.Pre
          uaMargin(Mason.nativeUaDefaultForTag("pre")) // 1em
        }

        TextType.I, TextType.Em -> {
          style.fontStyle = FontStyle.Italic
          style.display = Display.Inline
        }

        TextType.P -> {
          node.style.display = Display.Block
          uaMargin(Mason.nativeUaDefaultForTag("p")) // 1em
        }

        TextType.A -> {
          node.style.display = Display.Inline
          // No forced underline — match web (CSS resets links); honor text-decoration.

          // Focusable for keyboard navigation only, so a tap clicks at once.
          isClickable = true
          isFocusable = true

          node.hasNativeClickDispatch = true
          setOnClickListener {
            node.mason.dispatch(
              Event(
                type = "click",
              ).apply {
                target = HitTesting.clickTarget(this@TextView)
              }
            )
          }

          setOnKeyListener { _, keyCode, event ->
            if (keyCode == KeyEvent.KEYCODE_ENTER && event.action == KeyEvent.ACTION_UP) {
              performClick()
              true
            } else {
              false
            }
          }
        }

        else -> {}
      }

      node.style.inBatch = false
    }

    textPaint.textSize = TypedValue.applyDimension(
      TypedValue.COMPLEX_UNIT_SP,
      style.resolvedFontSize,
      node.mason.displayMetrics(this)
    )

    node.style.setStyleChangeListener(this)
  }

  override fun getBaseline(): Int {
    // Vertical text has no horizontal baseline to align with.
    if (engine.isVerticalWritingMode) return -1
    // Return baseline calculated from our font metrics
    if (style.isValueInitialized) {
      val metrics = style.getFontMetrics()
      // Baseline is ascent distance from top of content box
      // `metrics.ascent` is negative (distance above baseline). Use its
      // negated value to get the positive distance from the top to baseline.
      val baselineY = node.computedPaddingTop + node.computedBorderTop + -metrics.ascent
      return baselineY.toInt()
    }

    val layout = cachedStaticLayout ?: return -1
    return paddingTop + layout.getLineBaseline(0)
  }

  override fun onChange(low: Long, high: Long) {
    // Style change affects layout; invalidate cached StaticLayout
    clearCachedStaticLayout()
    floatAwareStaticLayout = null
    val metrics = node.mason.displayMetrics(this)
    // Spans scale by the paint's density, which a relaunch with a new density leaves behind.
    if (textPaint.density != metrics.density) textPaint.density = metrics.density
    engine.onTextStyleChanged(low, high, textPaint, metrics)
    if (node.itemizesChildren) {
      for (i in node.children.indices) Node.invalidateDescendantTextViews(node.children[i], low, high)
    }
  }

  val values: ByteBuffer
    get() {
      return style.values
    }

  var includePadding: Boolean
    get() {
      return engine.includePadding
    }
    set(value) {
      engine.includePadding = value
    }

  var textAlign: TextAlign
    get() {
      return style.textAlign
    }
    set(value) {
      style.textAlign = value
    }

  var textJustify: TextJustify
    get() {
      return style.textJustify
    }
    set(value) {
      style.textJustify = value
    }

  var color: Int
    get() = style.color
    set(value) {
      style.color = value
    }

  var font: String
    get() {
      return ""
    }
    set(value) {

    }

  var fontFamily: String
    get() {
      return style.fontFamily
    }
    set(value) {
      style.fontFamily = value
    }

  var fontVariant: String
    get() {
      return style.fontVariant
    }
    set(value) {
      style.fontVariant = value
    }

  var fontStretch: String
    get() {
      return style.fontStretch
    }
    set(value) {
      style.fontStretch = value
    }


  var fontSize: Float
    get() {
      return style.fontSize
    }
    set(value) {
      style.fontSize = value
    }

  var fontWeight: FontWeight
    get() {
      return style.fontWeight
    }
    set(value) {
      style.fontWeight = value
    }

  var fontStyle: FontStyle
    set(value) {
      style.fontStyle = value
    }
    get() {
      return style.fontStyle
    }

  var textWrap: TextWrap
    get() {
      return style.textWrap
    }
    set(value) {
      style.textWrap = value
    }

  var letterSpacingValue: Float
    get() {
      return style.letterSpacing
    }
    set(value) {
      style.letterSpacing = value
    }

  var whiteSpace: Styles.WhiteSpace
    get() {
      return style.whiteSpace
    }
    set(value) {
      style.whiteSpace = value
    }

  var textTransform: Styles.TextTransform
    get() {
      return style.textTransform
    }
    set(value) {
      style.textTransform = value
    }

  var backgroundColorValue: Int
    get() {
      return style.backgroundColor
    }
    set(value) {
      style.backgroundColor = value
    }

  var decorationLine: Styles.DecorationLine
    get() {
      return style.decorationLine
    }
    set(value) {
      style.decorationLine = value
    }

  var decorationColor: Int
    get() {
      return style.decorationColor
    }
    set(value) {
      style.decorationColor = value
    }

  var decorationStyle: Styles.DecorationStyle
    get() {
      return style.decorationStyle
    }
    set(value) {
      style.decorationStyle = value
    }

  private fun mapMeasureSpec(mode: Int, value: Int): AvailableSpace {
    return when (mode) {
      MeasureSpec.EXACTLY -> AvailableSpace.Definite(value.toFloat())
      MeasureSpec.UNSPECIFIED -> {
        if (value != 0) {
          AvailableSpace.MaxContent
        } else {
          AvailableSpace.MinContent
        }
      }

      MeasureSpec.AT_MOST -> {
        if (value != 0) {
          AvailableSpace.Definite(value.toFloat())
        } else {
          AvailableSpace.MaxContent
        }
      }

      else -> AvailableSpace.MinContent
    }
  }

  override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
    val specWidth = MeasureSpec.getSize(widthMeasureSpec)
    val specHeight = MeasureSpec.getSize(heightMeasureSpec)

    val specWidthMode = MeasureSpec.getMode(widthMeasureSpec)
    val specHeightMode = MeasureSpec.getMode(heightMeasureSpec)

    if (parent !is Element || node.parent == null) {
      computeOrDeferNested(
        mapMeasureSpec(specWidthMode, specWidth).value,
        mapMeasureSpec(specHeightMode, specHeight).value
      )

      layoutFlat()
      setMeasuredDimension(node.computedWidth.toInt(), node.computedHeight.toInt())
    } else {
      if (specWidthMode == MeasureSpec.EXACTLY && specHeightMode == MeasureSpec.EXACTLY) {
        setMeasuredDimension(specWidth, specHeight)
      } else {
        setMeasuredDimension(node.computedWidth.toInt(), node.computedHeight.toInt())
      }
    }
  }

  override fun measure(
    knownWidth: Float, knownHeight: Float,
    availableWidth: Float, availableHeight: Float
  ): Long {
    if (availableWidth == MeasureOutput.BASELINE_QUERY) {
      return MeasureOutput.make(baselineFromTop(knownWidth, knownHeight, availableHeight == MeasureOutput.FIRST_BASELINE), MeasureOutput.BASELINE_QUERY)
    }
    return engine.measure(textPaint, knownWidth, knownHeight, availableWidth, availableHeight)
  }

  internal fun attachTextNode(node: TextNode, index: Int = -1) {
    node.container = this
    engine.invalidateInlineSegments()
  }

  internal fun detachTextNode(node: TextNode) {
    if (node.container === this) {
      node.container = null
      engine.invalidateInlineSegments()
    }
  }

  internal fun onCharacterDataChanged(node: TextNode) {
    if (node.container === this) {
      engine.invalidateInlineSegments()
    }
  }

  private fun processTextNode(node: TextNode): CharSequence {
    return node.data
  }


  // Append multiple items (strings or nodes)
  fun append(vararg items: Any) {
    for (item in items) {
      when (item) {
        is String -> {
          val textNode = TextNode(node.mason).apply {
            data = item
            container = this@TextView
          }
          node.appendChild(textNode)
        }

        is TextContainer -> {
          node.appendChild(item.node)
        }

        is Element -> {
          node.appendChild(item.node)
        }

        is Node -> {
          node.appendChild(item)
        }

        else -> {
          // Convert to string and append as text
          val textNode = TextNode(node.mason).apply {
            data = item.toString()
            container = this@TextView
          }
          node.appendChild(textNode)
        }
      }
    }
  }

  override fun addChildAt(text: String, index: Int) {
    val child = TextNode(node.mason, text).apply {
      container = this@TextView
    }
    node.addChildAt(child, index)
    child.apply {
      attributes.sync(style)
    }
  }

  // A plain View (an SVG, a canvas, a native control) in text is an atomic inline box, as a
  // replaced element is in HTML; its node would otherwise be a block and break the line.
  private fun nodeFor(child: View): Node =
    if (child is Element) child.node else node.mason.nodeForView(child).also {
      if (it.style.display == Display.Block) it.style.display = Display.InlineBlock
    }

  // Adding a view adds its element to this text. Mason's own attach (under suppression) only
  // attaches the views this text doesn't draw itself.
  override fun addView(child: View?) = addView(child, -1)

  override fun addView(child: View?, index: Int) {
    child ?: return
    if (node.suppressChildOps > 0) {
      if (node.itemizesChildren) super.addView(child, index, child.layoutParams ?: generateDefaultLayoutParams())
      return
    }
    val childNode = nodeFor(child)
    if (childNode.parent === node) return
    if (index < 0) node.appendChild(childNode) else node.addChildAt(childNode, index)
    engine.invalidateInlineSegments()
  }

  override fun addView(child: View?, params: LayoutParams?) = addView(child, -1)

  override fun addView(child: View?, index: Int, params: LayoutParams?) = addView(child, index)

  override fun removeView(view: View?) {
    view ?: return
    if (node.suppressChildOps > 0) {
      super.removeView(view)
      return
    }
    val childNode = nodeFor(view)
    if (childNode.parent === node) {
      node.removeChild(childNode)
      engine.invalidateInlineSegments()
      return
    }
    super.removeView(view)
  }

  fun removeView(index: Int) = removeViewAt(index)

  override fun removeViewAt(index: Int) {
    if (node.suppressChildOps > 0) {
      super.removeViewAt(index)
      return
    }
    node.removeChildAt(index)
    engine.invalidateInlineSegments()
  }

  override fun removeAllViews() {
    if (node.suppressChildOps > 0) {
      super.removeAllViews()
      return
    }
    node.removeChildren()
    super.removeAllViews()
    engine.invalidateInlineSegments()
  }

  override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
    if (node.itemizesChildren && parent !is Element) applyLayoutFlat(node, layoutFlat())
  }
}
