package org.nativescript.mason.masonkit

import android.graphics.Paint
import kotlin.math.abs
import kotlin.math.roundToInt
import android.text.Spannable
import android.text.SpannableStringBuilder
import android.text.TextUtils
import android.text.Spanned
import android.text.TextPaint
import android.text.style.AlignmentSpan
import android.text.style.LineHeightSpan
import android.text.style.MetricAffectingSpan
import android.text.style.StrikethroughSpan
import android.text.style.UnderlineSpan


open class TextNode(mason: Mason) : Node(mason, 0, NodeType.Text), CharacterData {
  init {
    this.isPlaceholder = true
  }

  constructor(mason: Mason, data: String) : this(mason) {
    this.data = data
  }

  internal var container: TextContainer? = null

  /**
   * Text set through [TextView.text], shown as given (no whitespace collapsing) with its own
   * spans drawn over the node's style, as a platform TextView shows it.
   */
  internal var verbatim: CharSequence? = null

  override var data: String = ""
    set(value) {
      if (field == value) return
      field = value
      verbatim = null
      // Invalidate the container when text changes; fixed-size boxes only repaint.
      container?.engine?.invalidateInlineSegments()
    }

  override var layoutParent: Node?
    get() {
      return container?.node
    }
    set(value) {}

  override val length: Int
    get() = data.length

  override fun substringData(offset: Int, count: Int): String {
    if (offset < 0 || offset > data.length || count < 0) {
      throw IndexOutOfBoundsException("offset: $offset, count: $count, length: ${data.length}")
    }
    val end = (offset + count).coerceAtMost(data.length)
    return data.substring(offset, end)
  }

  override fun appendData(data: String): CharacterData {
    this.data += data
    return this
  }

  override fun insertData(offset: Int, data: String): CharacterData {
    if (offset < 0 || offset > this.data.length) {
      throw IndexOutOfBoundsException("offset: $offset, length: ${this.data.length}")
    }
    this.data = this.data.substring(0, offset) + data + this.data.substring(offset)
    return this
  }

  override fun deleteData(offset: Int, count: Int): CharacterData {
    if (offset < 0 || offset > data.length || count < 0) {
      throw IndexOutOfBoundsException("offset: $offset, count: $count, length: ${data.length}")
    }
    val end = (offset + count).coerceAtMost(data.length)
    this.data = data.substring(0, offset) + data.substring(end)
    return this
  }

  override fun replaceData(offset: Int, count: Int, data: String): CharacterData {
    if (offset < 0 || offset > this.data.length || count < 0) {
      throw IndexOutOfBoundsException("offset: $offset, count: $count, length: ${this.data.length}")
    }
    val end = (offset + count).coerceAtMost(this.data.length)
    this.data = this.data.substring(0, offset) + data + this.data.substring(end)
    return this
  }

  /** Rounds each line's bottom rather than its height, so fractions don't add up across lines. */
  internal class LineBoxes {
    private var lastTop = -1
    private var lastBase = 0f
    private var lastBottom = 0f
    private var boxLineTop = NO_LINE
    private var inAscent = 0
    private var inDescent = 0
    private var outAscent = 0
    private var outDescent = 0
    private var insideRun = false
    private var aboveInAscent = 0
    private var aboveInDescent = 0
    private var aboveOutAscent = 0
    private var aboveOutDescent = 0

    var afterBoxLine = false
      private set

    /**
     * Moves to the line [start, end) and returns its scan. StaticLayout starts a line that breaks inside a
     * text run from the metrics the line before it ended with, so when that line was grown for a
     * box, [afterBoxLine] says the incoming metrics are the box's rather than this line's. Every
     * line-height span of a paragraph sees each of its lines, so this span's history is complete.
     */
    fun enterLine(text: CharSequence?, start: Int, end: Int, spanstartv: Int, v: Int): LineScan {
      val top = v - spanstartv
      if (top <= 0) {
        afterBoxLine = false
        insideRun = false
        boxLineTop = NO_LINE
      } else if (top != lastTop) {
        insideRun = startsInsideRun(text, start, end)
        afterBoxLine = lastTop == boxLineTop && insideRun
        aboveInAscent = inAscent
        aboveInDescent = inDescent
        aboveOutAscent = outAscent
        aboveOutDescent = outDescent
      }
      val line = LineScan.of(text, start, end)
      if (line.hasBoxes || line.isMixed) boxLineTop = top
      return line
    }

    // StaticLayout splits a paragraph into runs at MetricAffectingSpan edges; a paragraph starts fresh.
    private fun startsInsideRun(text: CharSequence?, start: Int, end: Int): Boolean {
      val spanned = text as? Spanned ?: return false
      if (start <= 0 || text[start - 1] == '\n') return false
      return spanned.nextSpanTransition(start - 1, end, MetricAffectingSpan::class.java) != start
    }

    fun restoreCarried(fm: Paint.FontMetricsInt) {
      if (!insideRun || fm.ascent != aboveOutAscent || fm.descent != aboveOutDescent) return
      fm.ascent = aboveInAscent
      fm.descent = aboveInDescent
    }

    fun apply(fm: Paint.FontMetricsInt, spanstartv: Int, v: Int, height: Float) {
      val top = v - spanstartv
      val base = when {
        top <= 0 -> 0f
        // chooseHeight can run twice for one line.
        top == lastTop -> lastBase
        abs(lastBottom - top) < 1f -> lastBottom
        else -> top.toFloat()
      }
      val bottom = base + height
      lastTop = top
      lastBase = base
      lastBottom = bottom
      inAscent = fm.ascent
      inDescent = fm.descent
      val diff = (bottom.roundToInt() - top) - (fm.descent - fm.ascent)
      if (diff != 0) {
        val half = diff / 2
        fm.ascent -= half
        fm.descent += (diff - half)
        fm.top = fm.ascent
        fm.bottom = fm.descent
      }
      outAscent = fm.ascent
      outDescent = fm.descent
    }

    private companion object {
      const val NO_LINE = Int.MIN_VALUE
    }
  }

  internal class LineScan {
    private var text: CharSequence? = null
    private var start = -1
    private var end = -1
    private var generation = -1
    private var metricsPaint: TextPaint? = null
    private val metrics = Paint.FontMetricsInt()
    private val runPaint = TextPaint()
    private val runMetrics = Paint.FontMetricsInt()

    var hasBoxes = false
      private set

    /** Text of different line-heights shares the line, which makes room for them all. */
    var isMixed = false
      private set
    /** The line's own line-height when it isn't [isMixed]: spans of the other lines are asked too. */
    var lineHeight: LineHeightBox? = null
      private set
    private var above = 0f
    private var below = 0f

    /** The height of a mixed line, with [out] the metrics that put its baseline in place. */
    fun mixedHeight(paint: TextPaint, out: Paint.FontMetricsInt): Float {
      if (metricsPaint !== paint) {
        metricsPaint = paint
        measureMixed(paint)
      }
      out.ascent = -above.roundToInt()
      out.descent = below.roundToInt()
      out.top = out.ascent
      out.bottom = out.descent
      return above + below
    }

    private fun measureMixed(paint: TextPaint) {
      above = 0f
      below = 0f
      val spanned = text as? Spanned ?: return
      for (box in spanned.getSpans(start, end, LineHeightBox::class.java)) {
        var i = maxOf(start, spanned.getSpanStart(box))
        val last = minOf(end, spanned.getSpanEnd(box))
        while (i < last) {
          val next = spanned.nextSpanTransition(i, last, MetricAffectingSpan::class.java)
          val spans = spanned.getSpans(i, next, MetricAffectingSpan::class.java)
          if (spans.none { it is InlineBox }) {
            runPaint.set(paint)
            spans.forEach { it.updateMeasureState(runPaint) }
            val font = runPaint.fontMetrics
            val half = (box.heightOf(font, paint) - (font.descent - font.ascent)) / 2f
            above = maxOf(above, half - font.ascent)
            below = maxOf(below, half + font.descent)
          }
          i = next
        }
      }
    }

    var boxAscent = 0
      private set
    var boxDescent = 0
      private set

    fun growToFitBoxes(m: Paint.FontMetricsInt) {
      m.ascent = minOf(m.ascent, boxAscent)
      m.descent = maxOf(m.descent, boxDescent)
      m.top = m.ascent
      m.bottom = m.descent
    }

    fun lineMetrics(paint: TextPaint, out: Paint.FontMetricsInt) {
      if (metricsPaint !== paint) {
        metricsPaint = paint
        measure(paint)
      }
      out.ascent = metrics.ascent
      out.descent = metrics.descent
      out.top = metrics.ascent
      out.bottom = metrics.descent
    }

    private fun measure(paint: TextPaint) {
      metrics.ascent = 0
      metrics.descent = 0
      val spanned = text as? Spanned
      var i = start
      while (i < end) {
        val next = spanned?.nextSpanTransition(i, end, MetricAffectingSpan::class.java) ?: end
        val spans = spanned?.getSpans(i, next, MetricAffectingSpan::class.java)
        if (spans == null || spans.none { it is InlineBox }) {
          runPaint.set(paint)
          spans?.forEach { it.updateMeasureState(runPaint) }
          runPaint.getFontMetricsInt(runMetrics)
          metrics.ascent = minOf(metrics.ascent, runMetrics.ascent)
          metrics.descent = maxOf(metrics.descent, runMetrics.descent)
        }
        i = next
      }
      if (metrics.descent - metrics.ascent <= 0) paint.getFontMetricsInt(metrics)
      if (hasBoxes) {
        metrics.ascent = minOf(metrics.ascent, boxAscent)
        metrics.descent = maxOf(metrics.descent, boxDescent)
      }
    }

    private fun scan(text: CharSequence?, start: Int, end: Int) {
      this.text = text
      this.start = start
      this.end = end
      generation = measuredGeneration
      metricsPaint = null
      hasBoxes = false
      boxAscent = 0
      boxDescent = 0
      isMixed = false
      lineHeight = null
      val spanned = text as? Spanned ?: return
      val heights = spanned.getSpans(start, end, LineHeightBox::class.java)
      lineHeight = heights.firstOrNull()
      isMixed = heights.any { !it.isAsTallAs(heights[0]) }
      for (box in spanned.getSpans(start, end, InlineBox::class.java)) {
        hasBoxes = true
        boxAscent = minOf(boxAscent, box.ascent)
        boxDescent = maxOf(boxDescent, box.descent)
      }
    }

    companion object {
      @JvmStatic
      var measuredGeneration = 0

      private val current = object : ThreadLocal<LineScan>() {
        override fun initialValue() = LineScan()
      }

      fun of(text: CharSequence?, start: Int, end: Int): LineScan {
        val line = current.get()!!
        if (line.text !== text || line.start != start || line.end != end || line.generation != measuredGeneration) {
          line.scan(text, start, end)
        }
        return line
      }
    }
  }

  internal interface InlineBox {
    val ascent: Int
    val descent: Int
  }

  interface LineHeightBox {
    fun heightOf(font: Paint.FontMetrics, paint: TextPaint): Float
    fun isAsTallAs(other: LineHeightBox): Boolean
  }

  class FixedLineHeightSpan(private val heightDip: Float) : LineHeightSpan.WithDensity, LineHeightBox {
    override fun heightOf(font: Paint.FontMetrics, paint: TextPaint) = heightDip * paint.density

    override fun isAsTallAs(other: LineHeightBox) = other is FixedLineHeightSpan && other.heightDip == heightDip

    private val boxes = LineBoxes()

    override fun chooseHeight(
      text: CharSequence?,
      start: Int,
      end: Int,
      spanstartv: Int,
      lineHeight: Int,
      fm: Paint.FontMetricsInt?,
      paint: TextPaint?
    ) {
      val m = fm ?: return
      if (m.descent - m.ascent <= 0) return
      val line = boxes.enterLine(text, start, end, spanstartv, lineHeight)
      apply(line, boxes, spanstartv, lineHeight, m, paint)
    }

    internal fun apply(line: LineScan, boxes: LineBoxes, spanstartv: Int, v: Int, m: Paint.FontMetricsInt, paint: TextPaint?) {
      val own = line.lineHeight
      when {
        line.isMixed && paint != null -> boxes.apply(m, spanstartv, v, line.mixedHeight(paint, m))
        own is NormalLineHeightSpan && paint != null -> return own.apply(line, boxes, spanstartv, v, m, paint)
        else -> {
          if (paint != null) resetToTextMetrics(line, boxes, paint, m)
          boxes.apply(m, spanstartv, v, ((own as? FixedLineHeightSpan)?.heightDip ?: heightDip) * (paint?.density ?: 1f))
        }
      }
      if (line.hasBoxes) line.growToFitBoxes(m)
    }

    private fun resetToTextMetrics(line: LineScan, boxes: LineBoxes, paint: TextPaint, m: Paint.FontMetricsInt) {
      if (line.hasBoxes) paint.getFontMetricsInt(m)
      else if (boxes.afterBoxLine) line.lineMetrics(paint, m)
    }

    override fun chooseHeight(
      text: CharSequence?,
      start: Int,
      end: Int,
      spanstartv: Int,
      lineHeight: Int,
      fm: Paint.FontMetricsInt?
    ) {
      fm?.let { if (it.descent - it.ascent > 0) boxes.apply(it, spanstartv, lineHeight, heightDip) }
    }
  }

  /** line-height: normal: a single-font line gets its exact ascent + descent; mixed fonts keep StaticLayout's height. */
  class NormalLineHeightSpan(private val fontSizeDip: Float, private val typeface: android.graphics.Typeface?) :
    LineHeightSpan.WithDensity, LineHeightBox {
    override fun heightOf(font: Paint.FontMetrics, paint: TextPaint) = font.descent - font.ascent

    override fun isAsTallAs(other: LineHeightBox) = other is NormalLineHeightSpan && other.fontSizeDip == fontSizeDip

    private val boxes = LineBoxes()
    private var density = 0f
    private var exact = 0f
    private var intAscent = 0
    private var intDescent = 0

    private fun resolve(paint: TextPaint) {
      if (paint.density == density && exact > 0f) return
      val s = scratch.get()!!
      val p = s.paint.apply {
        set(paint)
        textSize = fontSizeDip * paint.density
        this@NormalLineHeightSpan.typeface?.let { typeface = it }
      }
      val f = s.metrics
      val i = s.metricsInt
      p.getFontMetrics(f)
      p.getFontMetricsInt(i)
      density = paint.density
      exact = f.descent - f.ascent
      intAscent = i.ascent
      intDescent = i.descent
    }

    override fun chooseHeight(
      text: CharSequence?,
      start: Int,
      end: Int,
      spanstartv: Int,
      lineHeight: Int,
      fm: Paint.FontMetricsInt?,
      paint: TextPaint?
    ) {
      val m = fm ?: return
      if (m.descent - m.ascent <= 0 || fontSizeDip <= 0f || paint == null) return
      val line = boxes.enterLine(text, start, end, spanstartv, lineHeight)
      apply(line, boxes, spanstartv, lineHeight, m, paint)
    }

    internal fun apply(line: LineScan, boxes: LineBoxes, spanstartv: Int, v: Int, m: Paint.FontMetricsInt, paint: TextPaint) {
      val own = line.lineHeight
      if (line.isMixed) {
        boxes.apply(m, spanstartv, v, line.mixedHeight(paint, m))
        if (line.hasBoxes) line.growToFitBoxes(m)
        return
      }
      if (own is FixedLineHeightSpan) return own.apply(line, boxes, spanstartv, v, m, paint)
      if (own is NormalLineHeightSpan && own !== this) return own.apply(line, boxes, spanstartv, v, m, paint)
      resolve(paint)
      if (boxes.afterBoxLine) line.lineMetrics(paint, m) else boxes.restoreCarried(m)
      boxes.apply(m, spanstartv, v, normalLineHeight(m.ascent, m.descent, intAscent, intDescent, exact))
    }

    override fun chooseHeight(
      text: CharSequence?,
      start: Int,
      end: Int,
      spanstartv: Int,
      lineHeight: Int,
      fm: Paint.FontMetricsInt?
    ) {}

    private class Scratch {
      val paint = TextPaint()
      val metrics = Paint.FontMetrics()
      val metricsInt = Paint.FontMetricsInt()
    }

    private companion object {
      // Every span reads its metrics once; a TextPaint per span was a native allocation per text build.
      val scratch = object : ThreadLocal<Scratch>() {
        override fun initialValue() = Scratch()
      }
    }
  }

  class RelativeLineHeightSpan(private val multiplier: Float) : LineHeightSpan {

    override fun chooseHeight(
      text: CharSequence?,
      start: Int,
      end: Int,
      spanstartv: Int,
      lineHeight: Int,
      fm: Paint.FontMetricsInt?
    ) {
      fm?.let { fm ->
        val originalHeight = fm.descent - fm.ascent
        if (originalHeight <= 0) return

        val targetHeight = (originalHeight * multiplier).toInt()
        val diff = targetHeight - originalHeight
        if (diff == 0) return

        val half = diff / 2
        fm.ascent -= half
        fm.descent += (diff - half)
        fm.top = fm.ascent
        fm.bottom = fm.descent
      }
    }
  }

  // Build attributed string from this text node's data and attributes
  fun attributed(ignoreBackground: Boolean = false): SpannableStringBuilder {
    val processed = this.container?.let {
      processText(data, it.style)
    } ?: data
    val spannable = SpannableStringBuilder(processed)

    val previousBG = attributes.backgroundColor

    if (attributes.backgroundColor != null) {
      attributes.backgroundColor = null
    }

    // Apply attributes as spans
    applyAttributes(spannable, 0, spannable.length, attributes)

    if (ignoreBackground && previousBG != null) {
      attributes.backgroundColor = previousBG
    }

    return spannable
  }

  internal fun appendAttributedTo(target: SpannableStringBuilder) {
    verbatim?.let { text ->
      val start = target.length
      target.append(text.toString())
      val previousBG = attributes.backgroundColor
      attributes.backgroundColor = null
      applyAttributes(target, start, target.length, attributes)
      attributes.backgroundColor = previousBG
      // Applied after the node's own style, so its spans win, as they would on a TextView.
      if (text is Spanned) TextUtils.copySpansFrom(text, 0, text.length, null, target, start)
      return
    }
    val processed = this.container?.let {
      processText(data, it.style)
    } ?: data
    val start = target.length
    target.append(processed)
    val previousBG = attributes.backgroundColor
    attributes.backgroundColor = null
    applyAttributes(target, start, target.length, attributes)
    attributes.backgroundColor = previousBG
  }

  companion object {
    // Shared by the text spans and the Input placeholder, so their faces cannot drift apart.
    internal fun isBold(face: org.nativescript.fontmanager.FontFace) = face.weight.weight >= 600

    internal fun isItalic(face: org.nativescript.fontmanager.FontFace) =
      face.style != org.nativescript.fontmanager.FontStyle.Normal

    /**
     * `line-height: normal` for a line with [ascent] and [descent]: the font's float height when
     * the line has the font's own integer metrics, else the line's integer height.
     */
    internal fun normalLineHeight(ascent: Int, descent: Int, fontAscent: Int, fontDescent: Int, fontHeight: Float): Float =
      if (ascent == fontAscent && descent == fontDescent) fontHeight else (descent - ascent).toFloat()

    internal fun fixedLineHeightDip(attributes: TextDefaultAttributes): Float? {
      val lineHeight = attributes.lineHeight?.takeIf { it > 0 } ?: return null
      val type = attributes.lineHeightType ?: 0
      if (type == StyleState.SET) return lineHeight
      val fontSizeDip = (attributes.fontSize?.takeIf { it > 0 } ?: Constants.DEFAULT_FONT_SIZE).toFloat()
      return lineHeight * fontSizeDip
    }

    internal fun runStyleSpan(attributes: TextDefaultAttributes): Spans.RunStyleSpan? {
      val setColor = attributes.color.let { it != null && it != 0 }
      val measureSize = attributes.fontSize?.takeIf { it > 0 }
      val letterSpacing = attributes.letterSpacing?.takeIf { it != 0f }
      val fontFace = attributes.font
      val typeface = fontFace?.resolvedTypeface
      if (!setColor && measureSize == null && letterSpacing == null && typeface == null) return null
      return Spans.RunStyleSpan(
        attributes,
        setColor,
        measureSize,
        letterSpacing,
        typeface,
        isBold = typeface != null && isBold(fontFace),
        isItalic = typeface != null && isItalic(fontFace)
      )
    }

    internal fun applyAttributes(
      spannable: SpannableStringBuilder,
      start: Int,
      end: Int,
      attributes: TextDefaultAttributes
    ) {
      if (start >= end) return

      val flags = Spannable.SPAN_EXCLUSIVE_EXCLUSIVE

      runStyleSpan(attributes)?.let { spannable.setSpan(it, start, end, flags) }
      val typeface = attributes.font?.resolvedTypeface

      // Resolve line-height to absolute (multiplier * font-size) + idempotent
      // FixedLineHeightSpan; RelativeLineHeightSpan compounds on repeated
      // chooseHeight() calls into an exponential blowup.
      val fixedLineHeight = fixedLineHeightDip(attributes)
      if (fixedLineHeight != null) {
        spannable.setSpan(FixedLineHeightSpan(fixedLineHeight), start, end, flags)
      } else {
        val fontSizeDip = (attributes.fontSize?.takeIf { it > 0 } ?: Constants.DEFAULT_FONT_SIZE).toFloat()
        spannable.setSpan(NormalLineHeightSpan(fontSizeDip, typeface), start, end, flags)
      }

      // Apply decoration
      attributes.decorationLine?.takeIf { it != Styles.DecorationLine.None }?.let { decoration ->
        spannable.setSpan(
          Spans.DecorationSpan(
            decoration,
            attributes.decorationColor ?: Constants.UNSET_COLOR.toInt(),
            attributes.decorationStyle ?: Styles.DecorationStyle.Solid,
            attributes.decorationThickness ?: 0f
          ), start, end, flags
        )
      }

      // Apply textAlignment
      attributes.textAlign?.let { align ->
        spannable.setSpan(AlignmentSpan.Standard(align), start, end, flags)
      }
      // Apply backgroundColor only when alpha is non-zero (ARGB format: alpha in high 8 bits)
      attributes.backgroundColor?.let { color ->
        if (color != 0 && ((color shr 24) and 0xFF) != 0) {
          spannable.setSpan(Spans.BackgroundColorSpan(attributes), start, end, flags)
        }
      }

      // Apply textShadow
      attributes.textShadow?.let { shadows ->
        if (shadows.isNotEmpty()) {
          for (shadow in shadows) {
            if (shadow.blurRadius > 0) {
              spannable.setSpan(
                Spans.BlurredTextShadowSpan(
                  shadow.offsetX, shadow.offsetY, shadow.blurRadius, shadow.color
                ), start, end, flags
              )
            } else {
              spannable.setSpan(
                Spans.TextShadowSpan(
                  shadow.offsetX, shadow.offsetY, shadow.color
                ), start, end, flags
              )
            }

          }
        }
      }

    }

    internal fun processText(text: String, style: Style): String {
      var processed = text

      // Apply text transform
      processed = when (style.resolvedTextTransform) {
        Styles.TextTransform.None -> processed
        Styles.TextTransform.Capitalize -> processed.split(" ").joinToString(" ") {
          it.replaceFirstChar { c -> if (c.isLowerCase()) c.titlecase() else c.toString() }
        }

        Styles.TextTransform.Uppercase -> processed.uppercase()
        Styles.TextTransform.Lowercase -> processed.lowercase()
        else -> processed
      }

      // Apply whitespace processing
      processed = when (style.resolvedWhiteSpace) {
        Styles.WhiteSpace.Normal, Styles.WhiteSpace.NoWrap -> {
          // Collapse sequences of whitespace
          collapseWhitespace(normalizeNewlines(processed), collapseNewlines = true)
        }

        Styles.WhiteSpace.Pre -> {
          // Preserve all whitespace
          processed
        }

        Styles.WhiteSpace.PreWrap -> {
          // Preserve whitespace sequences and newlines
          normalizeNewlines(processed)
        }

        Styles.WhiteSpace.PreLine -> {
          // Collapse whitespace, preserve newlines
          processPreLine(normalizeNewlines(processed))
        }

        Styles.WhiteSpace.BreakSpaces -> {
          // Like pre-wrap but break at any whitespace
          normalizeNewlines(processed)
        }

      }

      return processed
    }

    private fun normalizeNewlines(s: String): String {
      if (s.indexOf('\r') < 0) return s
      return s.replace("\r\n", "\n").replace("\r", "\n")
    }

    private fun processPreLine(s: String): String {
      return s.split("\n").joinToString("\n") { line ->
        collapseWhitespace(line, collapseNewlines = false)
      }
    }

    private fun isCollapsible(c: Char, collapseNewlines: Boolean): Boolean =
      c == ' ' || c == '\t' || c == '\u000B' || c == '\u000C' || (collapseNewlines && c == '\n')

    private fun collapseWhitespace(s: String, collapseNewlines: Boolean): String {
      var i = 0
      while (i < s.length) {
        val c = s[i]
        if (isCollapsible(c, collapseNewlines) &&
          (c != ' ' || (i + 1 < s.length && isCollapsible(s[i + 1], collapseNewlines)))
        ) break
        i++
      }
      if (i == s.length) return s
      val sb = StringBuilder(s.length).append(s, 0, i)
      var inRun = false
      while (i < s.length) {
        val c = s[i]
        if (isCollapsible(c, collapseNewlines)) {
          if (!inRun) sb.append(' ')
          inRun = true
        } else {
          sb.append(c)
          inRun = false
        }
        i++
      }
      return sb.toString()
    }
  }
}
