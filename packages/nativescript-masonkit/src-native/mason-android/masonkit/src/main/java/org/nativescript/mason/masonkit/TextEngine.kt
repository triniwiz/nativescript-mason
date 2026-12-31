package org.nativescript.mason.masonkit

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.os.Build
import android.text.BoringLayout
import android.text.Layout
import android.text.Spannable
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.StaticLayout
import android.text.TextDirectionHeuristic
import android.text.TextDirectionHeuristics
import android.text.TextPaint
import android.text.TextUtils
import android.text.style.AbsoluteSizeSpan
import android.text.style.AlignmentSpan
import android.text.style.CharacterStyle
import android.text.style.ForegroundColorSpan
import android.text.style.LeadingMarginSpan
import android.text.style.LineBackgroundSpan
import android.text.style.LineHeightSpan
import android.text.style.MetricAffectingSpan
import android.text.style.ParagraphStyle
import android.text.style.ReplacementSpan
import android.text.style.StrikethroughSpan
import android.text.style.UpdateLayout
import android.util.DisplayMetrics
import android.util.TypedValue
import android.view.View
import android.view.View.MeasureSpec
import android.view.ViewGroup
import android.widget.TextView.BufferType
import androidx.core.graphics.createBitmap
import org.nativescript.mason.masonkit.Styles.TextWrap
import org.nativescript.mason.masonkit.TextNode.FixedLineHeightSpan
import org.nativescript.mason.masonkit.TextNode.RelativeLineHeightSpan
import org.nativescript.mason.masonkit.enums.AlignItems
import org.nativescript.mason.masonkit.enums.AlignSelf
import org.nativescript.mason.masonkit.enums.Direction
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.FlexDirection
import org.nativescript.mason.masonkit.enums.FontVariantNumeric
import org.nativescript.mason.masonkit.enums.Overflow
import org.nativescript.mason.masonkit.enums.Position
import org.nativescript.mason.masonkit.enums.TextAlign
import org.nativescript.mason.masonkit.enums.TextType
import org.nativescript.mason.masonkit.enums.VerticalAlign
import java.lang.Float.intBitsToFloat
import java.text.BreakIterator
import java.util.Locale
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.roundToInt

private class LineBreakIterator {
  private var locale: Locale? = null
  private var iterator: BreakIterator? = null

  fun over(text: String, locale: Locale): BreakIterator {
    if (locale != this.locale) {
      iterator = BreakIterator.getLineInstance(locale)
      this.locale = locale
    }
    return iterator!!.apply { setText(text) }
  }

  companion object {
    val current = object : ThreadLocal<LineBreakIterator>() {
      override fun initialValue() = LineBreakIterator()
    }
  }
}

// Minikin breaks after these only when it hyphenates (its Hyphenator::isLineBreakingHyphen, and U+00AD).
private fun Char.breaksOnlyWhenHyphenating(): Boolean = when (this) {
  '-', '\u00AD', '\u058A', '\u05BE', '\u1400', '\u2010', '\u2013', '\u2027', '\u2E17', '\u2E40' -> true
  else -> false
}

// Minikin breaks a URL or an email address by its own rules.
private fun urlOrEmailEnd(text: String, start: Int): Int {
  var end = start
  var found = false
  while (end < text.length && text[end] in '!'..'~') {
    if (text[end] == '@' || text.startsWith("://", end)) found = true
    end++
  }
  return if (found) end else start
}

private fun staticLayoutBreaks(text: String, locale: Locale, hyphenates: Boolean): IntArray {
  val iterator = LineBreakIterator.current.get()!!.over(text, locale)
  val breaks = IntArray(text.length)
  var count = 0
  var wholeUntil = urlOrEmailEnd(text, 0)
  var b = iterator.next()
  while (b != BreakIterator.DONE) {
    if (b == text.length || (b >= wholeUntil && (hyphenates || !text[b - 1].breaksOnlyWhenHyphenating()))) {
      breaks[count++] = b
      wholeUntil = urlOrEmailEnd(text, b)
    }
    b = iterator.next()
  }
  return breaks.copyOf(count)
}

private fun advanceSum(advances: FloatArray, start: Int, end: Int): Float {
  var w = 0f
  for (i in start until end) w += advances[i]
  return w
}

// Every strong right-to-left character and bidi control is at or above U+0590.
private const val FIRST_RTL_CHAR = '\u0590'

/** An inline element's margins in px: along the line, then above and below its box. */
private class InlineMargins(val start: Float, val end: Float, val above: Float, val below: Float)

private val NO_MARGINS = InlineMargins(0f, 0f, 0f, 0f)

// StaticLayout expands tabs, hyphenates at soft hyphens and breaks at ICU's mandatory breaks.
private fun Char.keepsStaticLayout(): Boolean = when (this) {
  '\t', '\u00AD', '\n', '\u000B', '\u000C', '\r', '\u0085', '\u2028', '\u2029' -> true
  else -> false
}

/**
 * False only when this character can't make `TextDirectionHeuristics.ANYRTL_LTR` report RTL: that
 * needs a strong right-to-left character (bidi class R or AL), an unassigned code point (which it
 * treats as RTL inside RTL blocks) or a supplementary character. Checking this per character
 * skips the full-text direction scan for text that is merely non-Latin, such as an em dash or CJK.
 */
internal fun Char.mayBeStrongRtl(): Boolean {
  if (this < FIRST_RTL_CHAR) return false
  if (isSurrogate()) return true
  return when (Character.getDirectionality(this)) {
    Character.DIRECTIONALITY_RIGHT_TO_LEFT,
    Character.DIRECTIONALITY_RIGHT_TO_LEFT_ARABIC,
    Character.DIRECTIONALITY_UNDEFINED -> true
    else -> false
  }
}

/**
 * [text] with each space that follows a space or a newline, or starts the text, dropped (see
 * `TextEngine.collapseFlowSpaces`). Returns [text] itself when nothing is dropped.
 */
internal fun collapseFlowSpaces(text: String): String {
  var i = 0
  while (i < text.length) {
    if (text[i] == ' ' && (i == 0 || text[i - 1] == ' ' || text[i - 1] == '\n')) break
    i++
  }
  if (i == text.length) return text
  val out = StringBuilder(text.length).append(text, 0, i)
  while (i < text.length) {
    val c = text[i]
    if (c != ' ' || (out.isNotEmpty() && out[out.length - 1] != ' ' && out[out.length - 1] != '\n')) out.append(c)
    i++
  }
  return out.toString()
}

private fun uniformAdvances(text: CharSequence, paint: TextPaint, scratch: TextPaint): FloatArray? {
  val len = text.length
  if (len == 0) return null
  // One bulk copy instead of an interface charAt per character.
  val chars = CharArray(len)
  TextUtils.getChars(text, 0, len, chars, 0)
  var maybeRtl = false
  for (c in chars) {
    if (c == '\t' || c == '\n') return null
    if (!maybeRtl && c.mayBeStrongRtl()) maybeRtl = true
  }
  if (maybeRtl && TextDirectionHeuristics.ANYRTL_LTR.isRtl(chars, 0, len)) return null
  scratch.set(paint)
  if (text is Spanned) {
    if (text.nextSpanTransition(0, len, MetricAffectingSpan::class.java) < len ||
      text.getSpans(0, len, ReplacementSpan::class.java).isNotEmpty() ||
      text.getSpans(0, len, LeadingMarginSpan::class.java).isNotEmpty()
    ) return null
    for (span in text.getSpans(0, len, MetricAffectingSpan::class.java)) {
      span.updateMeasureState(scratch)
    }
  }
  val advances = FloatArray(len)
  scratch.getTextWidths(chars, 0, len, advances)
  return advances
}

// Characters a line's visible end skips (TextLine.isLineEndSpace).
private fun isLineEndSpace(ch: Char): Boolean =
  ch == ' ' || ch == '	' || ch == ' ' ||
    (ch in ' '..' ' && ch != ' ') || ch == ' ' || ch == '　'

// Text widths round up to 1/64 px, not a whole pixel, so fractional densities don't drift.
private fun ceilFine(v: Float): Float = ceil(v * 64f - 0.01f) / 64f

// The wrap width for a fractional box width. The tolerance is half of ceilFine's step: a box one
// step over a whole pixel wraps at the next one, where its text was measured.
internal fun ceilConstraint(v: Float): Int = ceil(v - 1f / 128f).toInt()

private fun widestPiece(
  text: CharSequence,
  breaks: IntArray,
  paint: TextPaint,
  inline: Boolean,
  advances: FloatArray?,
  hyphenates: Boolean,
  indent: Int
): Float {
  // A piece ending at a soft hyphen carries the hyphen drawn there.
  val hyphenWidth = if (hyphenates) paint.measureText("\u2010") else 0f
  var widest = 0f
  var first = 0f
  var start = 0
  for (b in breaks) {
    var end = b
    val shy = text[end - 1] == '\u00AD'
    if (shy) end--
    while (end > start && text[end - 1].isWhitespace()) end--
    if (end > start) {
      var w = if (advances != null) advanceSum(advances, start, end)
      else if (inline) Layout.getDesiredWidth(text, start, end, paint)
      else paint.measureText(text, start, end)
      if (shy) w += hyphenWidth
      if (start == 0) first = w
      if (w > widest) widest = w
    }
    start = b
  }
  return maxOf(widest, first + indent)
}

class TextEngine(val container: TextContainer) {

  val node: Node
    get() {
      return container.node
    }

  val style: Style
    get() {
      return container.node.style
    }

  var textContent: String
    get() {
      return buildString { appendText(node) }
    }
    set(value) {
      node.clearItems()
      val only = node.children.singleOrNull() as? TextNode
      if (only != null && only.javaClass == TextNode::class.java && only.container === container) {
        if (only.data == value) invalidateInlineSegments() else only.data = value
        return
      }
      // Remove all existing children
      var hadNativeChildren = false
      for (child in node.children) {
        if (child.nativePtr != 0L) {
          hadNativeChildren = true
          break
        }
      }
      node.children.clear()

      // Create a single text node with the new text
      val textNode = TextNode(node.mason, value)
      textNode.attributes.sync(node.style)
      textNode.container = container

      // Add to children
      node.children.add(textNode)
      textNode.parent = node

      // Clear layout tree (text nodes don't have nativePtr)
      if (hadNativeChildren && node.nativePtr != 0L) {
        NativeHelpers.nativeNodeRemoveChildren(node.mason.nativePtr, node.nativePtr)
      }

      invalidateInlineSegments(allowFixedBoxFastPath = !hadNativeChildren)
    }

  val innerHTML: String
    get() = buildString {
      for (child in node.children) appendHTML(child)
    }

  private fun StringBuilder.appendText(parent: Node) {
    for (child in parent.children) {
      if (child is TextNode) append(child.data) else appendText(child)
    }
  }

  private fun StringBuilder.appendHTML(child: Node) {
    if (child is TextNode) {
      append(android.text.TextUtils.htmlEncode(child.data))
      return
    }

    val textView = child.view as? org.nativescript.mason.masonkit.TextView
    val tag = if (child.isAnonymous) null else
      textView?.type?.takeUnless { it == org.nativescript.mason.masonkit.enums.TextType.None }?.cssValue
    if (tag != null) append('<').append(tag).append('>')
    for (descendant in child.children) appendHTML(descendant)
    if (tag != null) append("</").append(tag).append('>')
  }

  // Web parity: browsers don't add Android's extra "font padding" (top/bottom
  // metrics) to the line box — `line-height: normal` uses the font's recommended
  // ascent/descent (~1.2×). includeFontPadding=true inflated lines to ~1.33×, so
  // default it off to match the web/iOS line box.
  private var mIncludePadding: Boolean = false
  var includePadding: Boolean
    get() {
      return mIncludePadding
    }
    set(value) {
      mIncludePadding = value
      if (PreparedText.enabled) recheckTexts(node, children = false)
      (container.node.view as? Element)?.invalidateLayout()
    }

  // Update attributes on all direct TextNode children when styles change
  internal fun updateStyleOnTextNodes() {
    val defaultAttrs = node.getDefaultAttributes()

    for (child in node.children) {
      if (child is TextNode && child.container === container) {
        // Only update TextNodes that belong to THIS TextView
        // Don't touch TextNodes that belong to child TextViews
        child.attributes.sync(defaultAttrs)
      }
    }
  }


  fun onTextStyleChanged(low: Long, high: Long, paint: Paint, displayMetrics: DisplayMetrics) {
    var dirty = false
    var layout = false

    if (StateKeys.hasFlag(
        low, high, StateKeys.FONT_COLOR
      )
    ) {
      paint.color = style.resolvedColor
      dirty = true
    }

    if (StateKeys.hasFlag(
        low, high, StateKeys.FONT_SIZE
      )
    ) {
      val fontSize = style.resolvedFontSize
      val prevTextSize = paint.textSize
      val newTextSize = if (fontSize == 0f) {
        0f
      } else {
        TypedValue.applyDimension(
          TypedValue.COMPLEX_UNIT_SP,
          fontSize.toFloat(),
          displayMetrics
        )
      }
      if (newTextSize != prevTextSize) {
        paint.textSize = newTextSize
        layout = true
        dirty = true
      }
    }

    if (StateKeys.hasFlag(
        low, high, StateKeys.FONT_WEIGHT
      ) || StateKeys.hasFlag(
        low, high, StateKeys.FONT_STYLE
      ) || StateKeys.hasFlag(
        low, high, StateKeys.FONT_FAMILY
      )
    ) {
      style.resolvedFontFace.resolvedTypeface?.let {
        paint.typeface = it
        dirty = true
      }
    }

    if (StateKeys.hasFlag(low, high, StateKeys.FONT_VARIANT_NUMERIC)) {
      val features = FontVariantNumeric.toFontFeatureSettings(style.resolvedFontVariantNumeric)
      paint.fontFeatureSettings = features.ifEmpty { null }
      dirty = true
    }

    if (StateKeys.hasFlag(low, high, StateKeys.WORD_SPACING)) {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        paint.wordSpacing = style.resolvedWordSpacing
      }
      dirty = true
    }

    if (StateKeys.hasFlag(low, high, StateKeys.FONT_STRETCH)) {
      val stretchPct = style.resolvedFontStretch
      if (stretchPct > 0 && android.os.Build.VERSION.SDK_INT >= 31) {
        paint.fontVariationSettings = "'wdth' $stretchPct"
      }
      dirty = true
    }


    val textLayoutChanged = hasTextLayoutFlags(low, high)
    val textVisualChanged = hasTextVisualFlags(low, high)

    if (textLayoutChanged || textVisualChanged) {
      dirty = true
    }

    if (dirty) {
      if (textLayoutChanged || textVisualChanged) {
        if (textLayoutChanged) textLayoutFlushPending = true
        if (textVisualChanged) {
          textVisualFlushPending = true
          (node.view as? View)?.invalidate()
        }
        if (!textStyleFlushPending) {
          textStyleFlushPending = true
          registerPendingTextStyle(this)
        }
      }
      if (layout) {
        if (node.isAnonymous) {
          node.layoutParent?.dirty()
        }
        (node.view as? Element)?.invalidateLayout()
      }
    }
  }

  private var textStyleFlushPending = false
  private var textLayoutFlushPending = false
  private var textVisualFlushPending = false

  internal fun flushTextStyleIfNeeded(quiet: Boolean = false) {
    if (!textStyleFlushPending) return
    pendingTextStyleFlush.remove(this)
    textStyleFlushPending = false
    val layoutPending = textLayoutFlushPending
    val visualPending = textVisualFlushPending
    textLayoutFlushPending = false
    textVisualFlushPending = false
    // A first flush has nothing to compare against, so skip hashing; the next flush
    // stores the signatures (treating them as changed).
    if (!signaturesKnown) {
      if (!layoutPending && !visualPending) return
      if (flushedOnce) {
        signaturesKnown = true
        lastTextLayoutSignature = textLayoutSignature()
        lastTextVisualSignature = textVisualSignature()
      }
      flushedOnce = true
      updateStyleOnTextNodes()
      if (layoutPending) {
        invalidateInlineSegments(requestLayout = !quiet, redraw = !quiet, allowFixedBoxFastPath = false)
      } else {
        redrawAfterVisualChange(quiet)
      }
      return
    }
    if (layoutPending) {
      val sig = textLayoutSignature()
      if (sig == null || sig != lastTextLayoutSignature) {
        lastTextLayoutSignature = sig
        lastTextVisualSignature = textVisualSignature()
        updateStyleOnTextNodes()
        if (sig != null) {
          invalidateInlineSegments(requestLayout = !quiet, redraw = !quiet, allowFixedBoxFastPath = false)
        }
        return
      }
    }
    if (visualPending) {
      val sig = textVisualSignature()
      if (sig == null || sig != lastTextVisualSignature) {
        lastTextVisualSignature = sig
        updateStyleOnTextNodes()
        redrawAfterVisualChange(quiet)
      }
    }
  }

  private var lastTextLayoutSignature: Long? = null
  private var lastTextVisualSignature: Long? = null
  private var flushedOnce = false
  private var signaturesKnown = false

  private fun textLayoutSignature(): Long? = try {
    textLayoutSignatureUnsafe()
  } catch (t: Throwable) {
    null
  }

  private fun textLayoutSignatureUnsafe(): Long {
    var h = 0x3456789abcdefL
    h = h * 1000003 xor style.resolvedFontSize.toRawBits().toLong()
    h = h * 1000003 xor (style.resolvedFontFace.resolvedTypeface?.let { System.identityHashCode(it) } ?: 0).toLong()
    h = h * 1000003 xor style.resolvedFontWeight.ordinal.toLong()
    h = h * 1000003 xor style.resolvedFontStyle.hashCode().toLong()
    h = h * 1000003 xor style.resolvedFontVariantNumeric.toLong()
    h = h * 1000003 xor style.resolvedTextWrap.ordinal.toLong()
    h = h * 1000003 xor style.resolvedWhiteSpace.ordinal.toLong()
    h = h * 1000003 xor style.resolvedTextTransform.ordinal.toLong()
    h = h * 1000003 xor style.resolvedLetterSpacing.toRawBits().toLong()
    h = h * 1000003 xor style.resolvedTextJustify.ordinal.toLong()
    h = h * 1000003 xor style.resolvedLineHeight.toRawBits().toLong()
    h = h * 1000003 xor style.resolvedLineHeightType.toLong()
    h = h * 1000003 xor style.resolvedTextAlign.ordinal.toLong()
    h = h * 1000003 xor style.resolvedWordSpacing.toRawBits().toLong()
    h = h * 1000003 xor style.resolvedWordSpacingType.toLong()
    h = h * 1000003 xor style.resolvedDirection.ordinal.toLong()
    h = h * 1000003 xor style.resolvedWritingMode.toLong()
    h = h * 1000003 xor style.resolvedTextOrientation.toLong()
    h = h * 1000003 xor style.resolvedTextCombineUpright.toLong()
    h = h * 1000003 xor style.resolvedTextSpacingTrim.toLong()
    h = h * 1000003 xor style.resolvedUnicodeBidi.toLong()
    h = h * 1000003 xor style.resolvedHyphens.toLong()
    h = h * 1000003 xor style.resolvedFontStretch.toLong()
    h = h * 1000003 xor style.resolvedTextIndent.toRawBits().toLong()
    h = h * 1000003 xor (if (style.resolvedTextIndentIsPercent) 1L else 0L)
    h = h * 1000003 xor style.resolvedLineClamp.toLong()
    h = h * 1000003 xor style.textOverflow.ordinal.toLong()
    return h
  }

  private fun textVisualSignature(): Long? = try {
    textVisualSignatureUnsafe()
  } catch (_: Throwable) {
    null
  }

  private fun textVisualSignatureUnsafe(): Long {
    var h = 0x1f123bb5aa77dL
    h = h * 1000003 xor style.resolvedColor.toLong()
    h = h * 1000003 xor style.resolvedDecorationLine.ordinal.toLong()
    h = h * 1000003 xor style.resolvedDecorationColor.toLong()
    h = h * 1000003 xor style.resolvedDecorationStyle.ordinal.toLong()
    h = h * 1000003 xor style.resolvedDecorationThickness.toRawBits().toLong()
    h = h * 1000003 xor style.resolvedTextShadow.hashCode().toLong()
    h = h * 1000003 xor style.resolvedBackgroundColor.toLong()
    return h
  }

  private val DRAW_WIDTH_SLACK = 2

  private fun findCachedStaticLayout(
    length: Int,
    widthConstraint: Int,
    alignment: android.text.Layout.Alignment,
    heuristic: TextDirectionHeuristic,
    justified: Boolean,
    indent: Int,
    maxLines: Int,
    widthSlack: Int = 0
  ): StaticLayoutCacheEntry? {
    val staticLayoutCache = layoutState.staticLayoutCache
    for (entry in staticLayoutCache) {
      if (entry != null &&
        entry.version == segmentsInvalidateVersion &&
        entry.widthConstraint == widthConstraint &&
        entry.spannableLength == length &&
        entry.alignment == alignment &&
        entry.includePadding == includePadding &&
        entry.justified == justified &&
        entry.heuristic == heuristic &&
        entry.indent == indent &&
        entry.maxLines == maxLines
      ) {
        return entry
      }
    }
    if (justified || indent != 0) return null
    val safeWidthConstraint = if (widthConstraint == Int.MAX_VALUE) 1_000_000 else widthConstraint
    for (entry in staticLayoutCache) {
      if (entry != null &&
        entry.widthIndependent &&
        entry.version == segmentsInvalidateVersion &&
        entry.spannableLength == length &&
        entry.alignment == alignment &&
        entry.includePadding == includePadding &&
        !entry.justified &&
        entry.heuristic == heuristic &&
        entry.maxLines == maxLines &&
        entry.maxLineWidth <= safeWidthConstraint &&
        safeWidthConstraint <= entry.layout.width + widthSlack
      ) {
        return entry
      }
    }
    return null
  }

  // Builds (or reuses a cached) StaticLayout for the given shape — the
  // expensive step (text shaping + line breaking) in measureLayout(). Other
  // work in that function (width resolution, segment collection) still runs
  // every call regardless of cache hits.
  // `manual` breaks only at soft hyphens: hyphenation on, under a locale with no patterns.
  private fun softHyphensOnly(text: CharSequence): Boolean =
    style.resolvedHyphens.toInt() == 0 && TextUtils.indexOf(text, '\u00AD') >= 0

  // TextPaint(paint) drops density, so copy with set().
  private fun hyphenationPaint(text: CharSequence, paint: TextPaint): TextPaint =
    if (softHyphensOnly(text)) TextPaint().apply { set(paint); textLocale = java.util.Locale.ROOT } else paint

  // `none` ignores soft hyphens; `auto` also hyphenates by the text's locale.
  private fun hyphenationFrequency(text: CharSequence): Int =
    if (style.resolvedHyphens.toInt() == 2 || softHyphensOnly(text)) Layout.HYPHENATION_FREQUENCY_NORMAL
    else Layout.HYPHENATION_FREQUENCY_NONE

  // text-indent in device px for a line length (a percentage resolves against it, 0 when
  // unconstrained). Inline boxes don't start a block, nor do anonymous runs after the first child.
  internal fun textIndentPx(lineLength: Float): Int {
    val raw = style.resolvedTextIndent
    if (raw == 0f) return 0
    if (style.isValueInitialized && style.display == Display.Inline) return 0
    if (node.isAnonymous) {
      val first = node.parent?.children?.firstOrNull()
      if (first != null && first !== node) return 0
    }
    if (!style.resolvedTextIndentIsPercent) return kotlin.math.round(raw).toInt()
    if (lineLength <= 0f || lineLength >= 1_000_000f) return 0
    return kotlin.math.round(raw / 100f * lineLength).toInt()
  }

  internal val percentTextIndent: Boolean
    get() = style.resolvedTextIndentIsPercent && style.resolvedTextIndent != 0f

  // line-clamp: max visible lines, 0 for none. Inline boxes are not clamped, but a flex or grid
  // item, a float or an absolutely positioned box is blockified and is.
  private val lineClamp: Int
    get() {
      val clamp = style.resolvedLineClamp
      if (clamp <= 0) return 0
      return if (isUnblockifiedInline()) 0 else clamp
    }

  private fun isUnblockifiedInline(): Boolean {
    val s = style
    if (!s.isValueInitialized || s.display != Display.Inline) return false
    if (s.position == Position.Absolute || s.position == Position.Fixed) return false
    if (s.float != org.nativescript.mason.masonkit.enums.Float.None) return false
    val parent = node.boxParent ?: return true
    val ps = parent.style
    if (!ps.isValueInitialized) return true
    return when (ps.display) {
      Display.Flex, Display.InlineFlex, Display.Grid, Display.InlineGrid,
      Display.GridLanes, Display.InlineGridLanes -> false
      else -> true
    }
  }

  // StaticLayout indents the start of a line from the side its paragraph direction starts on.
  private fun startsRtl(text: CharSequence, heuristic: TextDirectionHeuristic): Boolean =
    heuristic.isRtl(text, 0, text.length)

  // Builder's setIndents keeps the array, so each one is immutable and reused per value.
  private var indentArray: IntArray? = null
  private var indentArrayValue = 0

  private fun indentArrayFor(indent: Int): IntArray {
    indentArray?.let { if (indentArrayValue == indent) return it }
    return intArrayOf(indent, 0).also {
      indentArray = it
      indentArrayValue = indent
    }
  }

  // The shared StaticLayout setup. [indent] applies to the first line at the start edge,
  // [maxLines] > 0 clamps with an end ellipsis, [ellipsizedWidth] > 0 ellipsizes long lines.
  @androidx.annotation.RequiresApi(Build.VERSION_CODES.M)
  private fun newStaticLayout(
    text: CharSequence,
    paint: TextPaint,
    width: Int,
    alignment: android.text.Layout.Alignment,
    heuristic: TextDirectionHeuristic,
    justified: Boolean,
    indent: Int,
    maxLines: Int,
    ellipsizedWidth: Int = 0,
    leftIndents: IntArray? = null,
    rightIndents: IntArray? = null
  ): StaticLayout {
    var builder = StaticLayout.Builder.obtain(text, 0, text.length, hyphenationPaint(text, paint), width)
      .setAlignment(alignment)
      .setHyphenationFrequency(hyphenationFrequency(text))
      .setLineSpacing(0f, 1f)
      .setIncludePad(includePadding)
      .setTextDirection(heuristic)

    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
      builder = builder.setUseLineSpacingFromFallbacks(true)
    }

    // The pool hands out builders with a platform TextView's settings still on them.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM) {
      builder = builder.setUseBoundsForWidth(false).setShiftDrawingOffsetForStartOverhang(false)
    }

    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      builder = builder.setJustificationMode(
        if (justified) justificationMode(style.resolvedTextAlign, style.resolvedTextJustify)
        else Layout.JUSTIFICATION_MODE_NONE
      )
    }

    if (leftIndents != null || rightIndents != null) {
      builder = builder.setIndents(leftIndents, rightIndents)
    } else if (indent != 0) {
      val indents = indentArrayFor(indent)
      builder = if (startsRtl(text, heuristic)) builder.setIndents(null, indents)
      else builder.setIndents(indents, null)
    }
    if (maxLines > 0) {
      builder = builder.setMaxLines(maxLines).setEllipsize(TextUtils.TruncateAt.END)
    }
    if (ellipsizedWidth > 0) {
      builder = builder.setEllipsize(TextUtils.TruncateAt.END).setEllipsizedWidth(ellipsizedWidth)
    }
    return builder.build()
  }

  // newStaticLayout, with text-spacing-trim's trims at soft line breaks. Not beside floats,
  // whose lines have lengths of their own.
  @androidx.annotation.RequiresApi(Build.VERSION_CODES.M)
  private fun newTrimmedStaticLayout(
    text: CharSequence,
    paint: TextPaint,
    width: Int,
    alignment: android.text.Layout.Alignment,
    heuristic: TextDirectionHeuristic,
    justified: Boolean,
    indent: Int,
    maxLines: Int
  ): StaticLayout {
    if (!trimsLineEdges || text !== cachedAttributedString || width >= 1_000_000) {
      return newStaticLayout(text, paint, width, alignment, heuristic, justified, indent, maxLines)
    }
    return layoutTrimmingLineEdges(text as Spanned, lineEdgeTrimModes, paint, width, indent) {
      newStaticLayout(it, paint, width, alignment, heuristic, justified, indent, maxLines)
    }
  }

  private fun buildStaticLayoutCached(
    spannable: CharSequence,
    paint: TextPaint,
    widthConstraint: Int,
    alignment: android.text.Layout.Alignment,
    heuristic: TextDirectionHeuristic,
    indent: Int,
    maxLines: Int
  ): StaticLayoutCacheEntry {
    val justified = justificationMode(style.resolvedTextAlign, style.resolvedTextJustify) !=
      Layout.JUSTIFICATION_MODE_NONE

    // StaticLayout's internal Int arithmetic overflows on Int.MAX_VALUE ("unconstrained"),
    // producing garbage line breaks. Match iOS's finite fallback instead.
    val safeWidthConstraint = if (widthConstraint == Int.MAX_VALUE) 1_000_000 else widthConstraint

    findCachedStaticLayout(spannable.length, widthConstraint, alignment, heuristic, justified, indent, maxLines)?.let {
      return it
    }

    // The one-line fast path has no indent; a single line never needs clamping.
    val built = (if (indent == 0) singleLineLayout(spannable, paint, safeWidthConstraint, alignment, justified) else null)
      ?: if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
      newTrimmedStaticLayout(spannable, paint, safeWidthConstraint, alignment, heuristic, justified, indent, maxLines)
    } else {
      StaticLayout(
        spannable, paint, safeWidthConstraint, alignment, 1f, // lineSpacingMultiplier
        0f, // lineSpacingExtra
        includePadding // includePad
      )
    }

    val entry = StaticLayoutCacheEntry(
      version = segmentsInvalidateVersion,
      widthConstraint = widthConstraint,
      spannableLength = spannable.length,
      alignment = alignment,
      includePadding = includePadding,
      justified = justified,
      heuristic = heuristic,
      layout = built,
      keepsTrailingSpaces = keepsTrailingSpaces(),
      // A trimmed layout's text isn't the one advances are for.
      advances = if (justified || built.text !== spannable) null else advancesFor(spannable, paint),
      indent = indent,
      maxLines = maxLines
    )
    val staticLayoutCache = layoutState.staticLayoutCache
    staticLayoutCache[staticLayoutCacheNextIdx] = entry
    staticLayoutCacheNextIdx = (staticLayoutCacheNextIdx + 1) % staticLayoutCache.size

    return entry
  }

  private fun currentText(): SpannableStringBuilder {
    return try {
      buildAttributedString()
    } catch (_: Exception) {
      // If attributed string construction fails (span errors), fall back
      // to a plain-text concatenation of direct TextNode children so
      // the view still renders readable text instead of nothing.
      val fallback = SpannableStringBuilder()
      for (child in node.children) {
        if (child is TextNode) fallback.append(child.data)
      }
      fallback
    }
  }

  internal fun applyTextIfNeeded(): SpannableStringBuilder {
    flushTextStyleIfNeeded()
    val spannable = currentText()
    if (node.children.isNotEmpty() && appliedTextVersion != segmentsInvalidateVersion) {
      try {
        (container as? TextView)?.setTextDeferred(spannable, BufferType.SPANNABLE)
          ?: container.setText(spannable, BufferType.SPANNABLE)
      } catch (_: Exception) {
        container.setText(spannable.toString(), BufferType.NORMAL)
      }
      appliedTextVersion = segmentsInvalidateVersion
    }
    return spannable
  }

  internal class MeasureWidthSpec(
    val constraint: Int,
    val isInline: Boolean,
    // What a percentage text-indent resolves against.
    val indentBasis: Float,
    val wraps: Boolean
  )

  private fun computeWidthConstraint(
    knownWidth: Float,
    knownHeight: Float,
    availableWidth: Float
  ): MeasureWidthSpec {
    // Determine the width constraint for StaticLayout
    // For inline elements, we want to measure to content, not fill available width
    val isInline = NodeUtils.isInlineLike(node)

    var allowWrap = true
    if (node.style.isValueInitialized) {
      val ws = node.style.resolvedWhiteSpace
      // No wrap for pre / nowrap
      if (ws == Styles.WhiteSpace.Pre || ws == Styles.WhiteSpace.NoWrap) {
        allowWrap = false
      }
      // Explicit override
      if (node.style.resolvedTextWrap == TextWrap.NoWrap) {
        allowWrap = false
      }
    }

    var widthConstraint = Int.MAX_VALUE

    // `knownWidth` is Taffy's resolved box width, which may be narrower than nowrap
    // content's intrinsic width (e.g. under overflow:hidden); don't wrap to it in that case.
    if (allowWrap && knownWidth > 0 && knownHeight != Float.MIN_VALUE) {
      widthConstraint = ceilConstraint(knownWidth)
    }

    if (isInline) {
      widthConstraint = Int.MAX_VALUE
    }

    // The available space from the layout engine (Taffy's compute_leaf_layout)
    // is already content-box (padding+border subtracted). Do NOT subtract
    // padding again here — that would double-count it. Skip entirely when
    // wrapping is disabled so nowrap text stays unconstrained.
    if (allowWrap && widthConstraint == Int.MAX_VALUE && availableWidth.isFinite() && availableWidth > 0f) {
      widthConstraint = ceilConstraint(availableWidth)
    }

    // Respect style `max-width` when present (Points only), clamping so
    // StaticLayout won't measure wider than intended. Percent/Auto need
    // context-dependent resolution and aren't handled here.
    //
    // Skipped during the min-content pass (availableWidth == -1): min-content
    // is the widest unbreakable word and isn't reduced by max-width. Clamping
    // there would make a grid item's min-content as large as its max-width,
    // preventing an `auto` track from shrinking to fit its container.
    // The line length runs along the height in vertical writing modes (mason-core hands it
    // over as the width), so max-height limits it there.
    val vertical = isVerticalWritingMode
    if (availableWidth != -1f) when (val msw = if (vertical) style.maxHeight else style.maxWidth) {
      is Dimension.Points -> {
        val resolvedMax = msw.points.toInt()
        if (resolvedMax > 0) {
          widthConstraint = if (widthConstraint == Int.MAX_VALUE) resolvedMax
          else kotlin.math.min(widthConstraint, resolvedMax)
        }
      }

      else -> {}
    }
    // If this node's parent is floated, try to honor the parent's
    // resolved content-box width as an additional constraint during
    // measurement. Floated parents may reduce available inline width and
    // cause wrapping to behave differently; clamp the widthConstraint to
    // the parent's content-box when possible.

    val p = if (vertical) null else node.parent
    if (p != null) {
      val pFloat = try {
        p.style.float
      } catch (_: Throwable) {
        null
      }
      if (pFloat != null && pFloat != org.nativescript.mason.masonkit.enums.Float.None) {
        val pWidth = p.computedWidth
        val pPadL = try {
          p.computedPaddingLeft
        } catch (_: Throwable) {
          0f
        }
        val pPadR = try {
          p.computedPaddingRight
        } catch (_: Throwable) {
          0f
        }
        val pContent = pWidth - pPadL - pPadR
        if (pContent > 0f) {
          val pCW = pContent.toInt()
          val before = widthConstraint
          widthConstraint = if (widthConstraint == Int.MAX_VALUE) pCW
          else kotlin.math.min(widthConstraint, pCW)
        }
      }
    }

    val indentBasis = when {
      widthConstraint != Int.MAX_VALUE -> widthConstraint.toFloat()
      knownWidth > 0f && knownHeight != Float.MIN_VALUE -> knownWidth
      availableWidth.isFinite() && availableWidth > 0f -> availableWidth
      else -> 0f
    }
    return MeasureWidthSpec(widthConstraint, isInline, indentBasis, allowWrap)
  }

  private fun measureLayout(
    paint: TextPaint,
    availableWidth: Float,
    availableHeight: Float,
    spec: MeasureWidthSpec,
    exclusions: FloatArray?
  ): Layout? {
    val spannable = applyTextIfNeeded()
    (container.node.view as? View)?.let {
      if (it.layoutParams == null) {
        it.layoutParams = ViewGroup.LayoutParams(
          ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
        )
      }
    }

    if (spannable.isEmpty() && node.children.isEmpty()) {
      return null
    }

    val alignment = getLayoutAlignment()  // Use the alignment from textAlign property
    val textDirectionHeuristic = getTextDirectionHeuristic()

    val indent = textIndentPx(spec.indentBasis)
    val maxLines = lineClamp
    // Beside a float the lines are laid out around it, filling the line box.
    val entry = if (exclusions == null) buildStaticLayoutCached(
      spannable, paint, spec.constraint, alignment, textDirectionHeuristic, indent, maxLines
    ) else null
    val layout = entry?.layout ?: floatWrappedLayout(spannable, paint, spec.constraint, exclusions!!)
    val lineWidth = entry?.maxLineWidth ?: spec.constraint.toFloat()
    measuredMaxLines = maxLines
    measuredExclusions = exclusions

    val measuredWidth = if (spec.wraps && spec.constraint == Int.MAX_VALUE && availableWidth == -1f) {
      val hyphenates = hyphenationFrequency(spannable) != Layout.HYPHENATION_FREQUENCY_NONE
      val breaks = staticLayoutBreaks(spannable.toString(), paint.textLocale, hyphenates)
      if (spec.isInline && breaks.size <= 1) lineWidth
      else widestPiece(
        spannable, breaks, paint, spec.isInline, advancesFor(spannable, paint), hyphenates, indent
      ).let { if (spec.isInline) ceilFine(it) else ceil(it) }
    } else {
      lineWidth
    }

    // Store the actual measured dimensions (not the constraints)

    when (availableWidth) {
      -1f -> {
        this.minMeasuredTextWidth = measuredWidth
      }

      -2f -> {
        this.maxMeasuredTextWidth = measuredWidth
      }

      else -> {
        this.measuredTextWidth = measuredWidth
      }
    }

    val layoutHeight = visibleHeight(layout, maxLines)
    when (availableHeight) {
      -1f -> {
        this.minMeasuredTextHeight = layoutHeight
      }

      -2f -> {
        this.maxMeasuredTextHeight = layoutHeight
      }

      else -> {
        this.measuredTextHeight = layoutHeight
      }
    }

    if (container is TextView) {
      if (entry == null) {
        container.setCachedStaticLayout(layout, spec.constraint)
        container.floatAwareStaticLayout = layout as StaticLayout
      } else if (entry.widthIndependent) {
        container.setCachedStaticLayout(layout, entry.maxLineWidth.toInt(), layout.width + DRAW_WIDTH_SLACK)
      } else {
        container.setCachedStaticLayout(layout, spec.constraint)
      }
    }

    // CRITICAL: Collect and send segments to Rust
    collectAndCacheSegments(layout, spannable, paint, lineWidth)

    return layout
  }

  internal fun getLayoutAlignment(): android.text.Layout.Alignment = style.layoutAlignment

  /**
   * Resolve CSS `direction` / `unicode-bidi` / `writing-mode` into a
   * [TextDirectionHeuristic] for [StaticLayout.Builder.setTextDirection].
   *
   * Writing-mode values:
   *   0 = horizontal-tb (default)
   *   1 = vertical-rl
   *   2 = vertical-lr
   *   3 = sideways-rl
   *   4 = sideways-lr
   *
   * Unicode-bidi values:
   *   0 = normal         → use first-strong heuristic
   *   1 = embed           → force LTR/RTL based on writing-mode direction
   *   2 = bidi-override   → force LTR/RTL (override character bidi)
   *   3 = isolate          → use first-strong heuristic
   *   4 = isolate-override → force LTR/RTL
   *   5 = plaintext        → use first-strong heuristic
   */

  /** writing-mode: vertical-rl / vertical-lr. Lines run along the height and are drawn rotated. */
  internal val isVerticalWritingMode: Boolean
    get() = style.isValueInitialized && style.resolvedWritingMode.toInt().let { it == 1 || it == 2 }

  internal fun getTextDirectionHeuristic(): TextDirectionHeuristic {
    val writingMode = style.resolvedWritingMode.toInt()
    val bidi = style.resolvedUnicodeBidi.toInt()
    val direction = style.resolvedDirection

    // Determine the base direction from CSS `direction` property.
    // writing-mode vertical-rl / sideways-rl are inherently RTL in the
    // cross axis, but character direction still follows `direction`.
    val isRTL = direction == Direction.RTL

    return when (bidi) {
      // embed, bidi-override, isolate-override → force direction
      1, 2, 4 -> {
        if (isRTL) TextDirectionHeuristics.RTL
        else TextDirectionHeuristics.LTR
      }
      5 -> if (isRTL) TextDirectionHeuristics.FIRSTSTRONG_RTL else TextDirectionHeuristics.FIRSTSTRONG_LTR
      // The paragraph follows `direction`; with none set, its first strong character.
      else -> when (direction) {
        Direction.RTL -> TextDirectionHeuristics.RTL
        Direction.LTR -> TextDirectionHeuristics.LTR
        else -> TextDirectionHeuristics.FIRSTSTRONG_LTR
      }
    }
  }

  fun measure(
    paint: TextPaint,
    knownWidth: Float, knownHeight: Float,
    availableWidth: Float, availableHeight: Float
  ): Long {
    // Guard: Rust holds a read lock during measure — no buffer writes allowed
    style.inMeasure = true
    // Post the flush once per dirty episode, not once per measure call — a node is
    // measured many times per compute and each post was a Handler message.
    val pendingInvalidate = style.fontDirty && !style.pendingMetricsSync
    try {
      if (!warming) deferredSegments?.let {
        deferredSegments = null
        NativeHelpers.nativeNodeSetSegmentsPacked(node.mason.nativePtr, node.nativePtr, it.floats, it.longs, it.kinds)
      }
      flushTextStyleIfNeeded()
      val mcSpec = computeWidthConstraint(knownWidth, knownHeight, availableWidth)
      // Only a definite line length wraps around floats; intrinsic sizes ignore them.
      val exclusions = if (availableWidth != -1f && availableWidth != -2f &&
        mcSpec.constraint != Int.MAX_VALUE && !mcSpec.isInline && Build.VERSION.SDK_INT >= Build.VERSION_CODES.M
      ) floatExclusions() else null
      // An unconstrained line length still resolves a percentage indent, so key on its basis too.
      val percentIndent = percentTextIndent
      val mcWKey = (if (percentIndent && mcSpec.constraint == Int.MAX_VALUE) {
        Int.MAX_VALUE.toLong() + 1L + mcSpec.indentBasis.toLong()
      } else {
        mcSpec.constraint.toLong()
      }) xor (exclusions?.contentHashCode()?.toLong()?.shl(32) ?: 0L)
      val mcWMode = when (availableWidth) {
        -1f -> 0L
        -2f -> 1L
        else -> 2L
      }
      if (mcWMode == 2L && !warming) {
        lastDefiniteKnownWidth = knownWidth
        lastDefiniteKnownHeight = knownHeight
        lastDefiniteAvailableWidth = availableWidth
        lastDefiniteAvailableHeight = availableHeight
      }
      val ver = segmentsInvalidateVersion.toLong()
      val keys = layoutState.measureCacheKeys
      for (probe in 0 until MEASURE_CACHE_SIZE) {
        val i = (measureCacheNext - 1 - probe + MEASURE_CACHE_SIZE) % MEASURE_CACHE_SIZE
        val b = i * 3
        if (keys[b] == ver && keys[b + 1] == mcWKey &&
          keys[b + 2] == mcWMode
        ) {
          style.syncFontMetrics()
          return layoutState.measureCacheVals[i]
        }
      }
      if (mcWMode == 2L && !percentIndent && exclusions == null && maxContentVersion == ver &&
        mcSpec.constraint >= maxContentWidth && mcSpec.constraint <= maxContentConstraint
      ) {
        storeMeasure(ver, mcWKey, mcWMode, maxContentOut)
        style.syncFontMetrics()
        return maxContentOut
      }
      val layout = measureLayout(
        paint,
        availableWidth,
        availableHeight,
        mcSpec,
        exclusions
      )


      // Use the actual measured dimensions from the layout
      val width = if (layout != null) {
        when (availableWidth) {
          -1f -> minMeasuredTextWidth
          -2f -> maxMeasuredTextWidth
          else -> measuredTextWidth
        }
      } else {
        0f
      }

      val height = if (layout != null) {
        when (availableHeight) {
          -1f -> minMeasuredTextHeight
          -2f -> maxMeasuredTextHeight
          else -> measuredTextHeight
        }
      } else {
        0f
      }
      // Deferred: syncFontMetrics will set pendingMetricsSync instead of writing
      style.syncFontMetrics()

      val minLineHeight = minLineHeight(paint)

      val measuredHeight = layout?.let { visibleHeight(it, measuredMaxLines) }

      // A text node holding only collapsible whitespace (e.g. a JSX/HTML
      // newline+indent between sibling elements) must collapse to 0x0 rather
      // than floor to minLineHeight. `white-space: pre*`/`break-spaces` opt out.
      val preservesWhitespace = node.style.isValueInitialized && when (node.style.resolvedWhiteSpace) {
        Styles.WhiteSpace.Pre, Styles.WhiteSpace.PreWrap,
        Styles.WhiteSpace.PreLine, Styles.WhiteSpace.BreakSpaces -> true
        else -> false
      }

      val laidOutContent = layout?.text ?: textContent
      val isCollapsibleWhitespace = !preservesWhitespace && laidOutContent.isBlank()

      val finalHeight = if (isCollapsibleWhitespace) 0f else measuredHeight?.coerceAtLeast(minLineHeight) ?: height
      val finalWidth = if (isCollapsibleWhitespace) 0f else width

      val mcOut = MeasureOutput.make(finalWidth, finalHeight)
      storeMeasure(segmentsInvalidateVersion.toLong(), mcWKey, mcWMode, mcOut)
      if (mcWMode == 1L) {
        maxContentVersion = segmentsInvalidateVersion.toLong()
        maxContentWidth = ceil(finalWidth).toInt()
        maxContentConstraint = mcSpec.constraint
        maxContentOut = mcOut
      }
      return mcOut
    } finally {
      style.inMeasure = false
      if (pendingInvalidate) {
        // Schedule flush for after Rust releases the read lock.
        // View.post runs on the next message-loop iteration when the lock is no longer held.
        (node.view as? View)?.post {
          if (style.flushPendingMetricsSync()) {
            node.dirty()
            (node.view as? View)?.let {
              it.invalidate()
              it.requestLayout()
            }
          }
        }
      }
    }
  }

  // The exclusions the last definite measure laid out around, or null.
  internal var measuredExclusions: FloatArray? = null
    private set

  // A float beside this text or beside a block it is in.
  private fun hasFloatBeside(): Boolean {
    var child = node
    var parent = child.parent
    while (parent != null) {
      if (parent.hasFloatedChildBesides(child)) return true
      if (parent.style.isValueInitialized && parent.style.display != Display.Block) return false
      child = parent
      parent = child.parent
    }
    return false
  }

  /**
   * The margin boxes of floats beside this text, as `[left, top, right, bottom, side]` runs in
   * its content box (side 1 left, 2 right), or null when there are none. Vertical text gets
   * them in its sideways frame.
   */
  internal fun floatExclusions(): FloatArray? {
    if (!hasFloatBeside()) return null
    val out = NativeHelpers.nativeNodeGetFloatExclusions(node.mason.nativePtr, node.nativePtr)
    if (out.isEmpty()) return null
    for (b in out.indices step 5) {
      out[b + 2] += out[b]
      out[b + 3] += out[b + 1]
    }
    return out
  }

  /** The float-wrapped layout to draw at the view's content width, or null with no float beside it. */
  internal fun buildFloatAwareStaticLayout(paint: TextPaint): StaticLayout? {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.M) return null
    if (container !is TextView && container !is android.widget.TextView) return null
    val view = container.node.view as? View ?: return null
    val exclusions = floatExclusions() ?: return null
    val contentWidth = if (isVerticalWritingMode) view.height - view.paddingTop - view.paddingBottom
    else view.width - view.paddingLeft - view.paddingRight
    if (contentWidth <= 0) return null
    val text: Spannable = currentText()
    if (text.isEmpty()) return null
    return floatWrappedLayout(text, paint, contentWidth, exclusions)
  }

  // Per-line start/end indents keeping each line clear of the floats it overlaps. [line] gives a
  // line's top and bottom; the last entry also covers any lines after it.
  private inline fun floatIndents(
    exclusions: FloatArray,
    width: Int,
    textIndent: Int,
    rtl: Boolean,
    count: Int,
    line: (Int) -> Pair<Float, Float>
  ): Pair<IntArray, IntArray> {
    val left = IntArray(count)
    val right = IntArray(count)
    for (i in 0 until count) {
      val (top, bottom) = line(i)
      var l = 0f
      var r = 0f
      for (b in exclusions.indices step 5) {
        if (bottom <= exclusions[b + 1] || top >= exclusions[b + 3]) continue
        when (exclusions[b + 4]) {
          1f -> l = maxOf(l, exclusions[b + 2])
          2f -> r = maxOf(r, width - exclusions[b])
        }
      }
      var li = ceil(l).toInt().coerceIn(0, width)
      var ri = ceil(r).toInt().coerceIn(0, width)
      // Floats covering the whole line still leave StaticLayout a sliver to break into.
      if (li + ri >= width) {
        ri = (width - 1 - li).coerceAtLeast(0)
        li = minOf(li, width - 1)
      }
      left[i] = li
      right[i] = ri
    }
    if (textIndent != 0) {
      if (rtl) right[0] += textIndent else left[0] += textIndent
    }
    return left to right
  }

  /**
   * Lays [text] out at [width] with its lines wrapped around [exclusions] (see
   * [floatExclusions]). Line positions are first estimated from the font's line height, then
   * the indents are redone from the laid-out lines, so line-height and tall runs count.
   */
  @androidx.annotation.RequiresApi(Build.VERSION_CODES.M)
  private fun floatWrappedLayout(text: CharSequence, paint: TextPaint, width: Int, exclusions: FloatArray): StaticLayout {
    val alignment = getLayoutAlignment()
    val heuristic = getTextDirectionHeuristic()
    val justified = justificationMode(style.resolvedTextAlign, style.resolvedTextJustify) !=
      Layout.JUSTIFICATION_MODE_NONE
    val textIndent = textIndentPx(width.toFloat())
    val rtl = startsRtl(text, heuristic)
    val maxLines = lineClamp
    val fm = layoutState.scratchFontMetrics
    paint.getFontMetrics(fm)
    val lineH = (fm.descent - fm.ascent).coerceAtLeast(1f)
    var floatsBottom = 0f
    for (b in exclusions.indices step 5) floatsBottom = maxOf(floatsBottom, exclusions[b + 3])
    val estimated = (ceil(floatsBottom / lineH).toInt() + 1).coerceIn(1, 1000)

    var (left, right) = floatIndents(exclusions, width, textIndent, rtl, estimated) { i ->
      i * lineH to (i + 1) * lineH
    }
    var layout = newStaticLayout(text, paint, width, alignment, heuristic, justified, 0, maxLines,
      leftIndents = left, rightIndents = right)
    repeat(2) {
      val n = layout.lineCount
      if (n == 0) return layout
      val last = layout.getLineBottom(n - 1).toFloat()
      val (l, r) = floatIndents(exclusions, width, textIndent, rtl, n + 1) { i ->
        if (i < n) layout.getLineTop(i).toFloat() to layout.getLineBottom(i).toFloat() else last to last + lineH
      }
      var same = true
      for (i in 0..n) {
        if (left[minOf(i, left.size - 1)] != l[i] || right[minOf(i, right.size - 1)] != r[i]) {
          same = false
          break
        }
      }
      if (same) return layout
      left = l
      right = r
      layout = newStaticLayout(text, paint, width, alignment, heuristic, justified, 0, maxLines,
        leftIndents = left, rightIndents = right)
    }
    return layout
  }

  // The whole pixel the box's text was measured to wrap at.
  private fun measuredWrapWidth(): Int = ceilConstraint(
    node.computedWidth - node.computedPaddingLeft - node.computedPaddingRight -
      node.computedBorderLeft - node.computedBorderRight
  )

  // The last measure can be for a narrower width than the box's, with more lines than it has room for.
  internal fun wrapsNarrowerThanBox(layout: Layout, viewWidth: Int): Boolean =
    layout.lineCount > 1 && layout.width < minOf(measuredWrapWidth(), viewWidth)

  /**
   * Rebuild and cache a plain StaticLayout at the given content width. Used by
   * onDraw after rotation, when Taffy reuses cached measure results so measure()
   * never re-runs — leaving cachedStaticLayout null after onSizeChanged cleared
   * it, which would drop drawing back to the platform's top-aligned TextView.
   */
  internal fun rebuildCachedStaticLayout(paint: TextPaint, contentWidth: Int): android.text.Layout? {
    if (contentWidth <= 0) return null
    if (container !is TextView && container !is android.widget.TextView) return null
    val text: Spannable = currentText()
    if (text.isEmpty()) return null

    var allowWrap = true
    if (node.style.isValueInitialized) {
      val ws = node.style.resolvedWhiteSpace
      if (ws == Styles.WhiteSpace.Pre || ws == Styles.WhiteSpace.NoWrap) {
        allowWrap = false
      }
      if (node.style.resolvedTextWrap == TextWrap.NoWrap) {
        allowWrap = false
      }
    }

    // Clamp like buildStaticLayoutCached's safeWidthConstraint, and stay
    // unconstrained when wrapping is disabled (this path didn't check nowrap before).
    val safeContentWidth = if (!allowWrap) 1_000_000 else contentWidth.coerceAtMost(1_000_000)

    val alignment = getLayoutAlignment()
    val heuristic = getTextDirectionHeuristic()
    val justified = justificationMode(style.resolvedTextAlign, style.resolvedTextJustify) !=
      Layout.JUSTIFICATION_MODE_NONE
    val indent = textIndentPx(contentWidth.toFloat())
    val maxLines = lineClamp
    val cached = findCachedStaticLayout(
      text.length, if (allowWrap) contentWidth else Int.MAX_VALUE, alignment, heuristic, justified,
      indent, maxLines, (contentWidth - measuredWrapWidth()).coerceIn(0, DRAW_WIDTH_SLACK)
    )
    // text-overflow: ellipsis cuts an unwrapped line that overflows the box.
    val ellipsize = !allowWrap && Build.VERSION.SDK_INT >= Build.VERSION_CODES.M &&
      endsInEllipsis && (cached == null || cached.maxLineWidth > contentWidth)
    if (cached != null && !ellipsize) {
      if (container is TextView) {
        container.setCachedStaticLayout(cached.layout, contentWidth)
      }
      return cached.layout
    }
    val layout = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
      if (ellipsize) newStaticLayout(
        text, paint, safeContentWidth, alignment, heuristic, justified, indent, maxLines, contentWidth
      ) else newTrimmedStaticLayout(text, paint, safeContentWidth, alignment, heuristic, justified, indent, maxLines)
    } else {
      StaticLayout(text, paint, safeContentWidth, alignment, 1f, 0f, includePadding)
    }

    if (container is TextView) {
      container.setCachedStaticLayout(layout, contentWidth)
    }
    return layout
  }

  private fun collectAndCacheSegments(
    layout: android.text.Layout,
    attributed: SpannableStringBuilder,
    paint: TextPaint,
    lineWidth: Float
  ) {
    // Nothing relevant changed since the segments already sent for this
    // exact layout — skip the full spannable walk + JNI push.
    val segmentsCacheLayouts = layoutState.segmentsCacheLayouts
    val segmentsCacheVersions = layoutState.segmentsCacheVersions
    for (i in segmentsCacheLayouts.indices) {
      if (segmentsCacheLayouts[i] === layout && segmentsCacheVersions[i] == segmentsInvalidateVersion) {
        return
      }
    }

    val segments = mutableListOf<InlineSegment>()

    // Use a TextPaint matching the current TextView properties for consistent measurement
    val textPaint by lazy(LazyThreadSafetyMode.NONE) { layoutState.scratchSegmentPaint.apply { set(paint) } }

    // Pre-collect all ViewSpan and BrSpan boundaries sorted by start position
    // in a single O(spans) pass; subsequent lookups are O(1) via index cursor.
    data class SpanBoundary(val start: Int, val end: Int, val viewSpan: ViewSpan?, val isBr: Boolean)
    val spBoundaries = ArrayList<SpanBoundary>(8)
    for (sp in attributed.getSpans(0, attributed.length, ViewSpan::class.java)) {
      spBoundaries.add(SpanBoundary(attributed.getSpanStart(sp), attributed.getSpanEnd(sp), sp, false))
    }
    for (sp in attributed.getSpans(0, attributed.length, BrSpan::class.java)) {
      spBoundaries.add(SpanBoundary(attributed.getSpanStart(sp), attributed.getSpanEnd(sp), null, true))
    }
    spBoundaries.sortBy { it.start }

    // Walk through the spannable to find text runs and view placeholders
    var currentPos = 0
    var bIdx = 0  // cursor into spBoundaries

    while (currentPos < attributed.length) {

      // Advance boundary cursor past any spans that end before currentPos
      while (bIdx < spBoundaries.size && spBoundaries[bIdx].start < currentPos) bIdx++

      val boundary = if (bIdx < spBoundaries.size && spBoundaries[bIdx].start == currentPos)
        spBoundaries[bIdx] else null

      if (boundary != null && boundary.isBr) {
        segments.add(InlineSegment.Br())
        currentPos = boundary.end
        bIdx++
        continue
      }

      if (boundary != null && boundary.viewSpan != null) {
        val viewSpan = boundary.viewSpan
        val rawHeight = viewSpan.childNode.cachedHeight.takeIf { it > 0 }
          ?: viewSpan.childNode.computedHeight

        // Keep reported child heights as-is (zero heights are meaningful
        // for writeback detection). This follows browser semantics where the
        // replaced element's intrinsic height is used by the line box.
        val height = rawHeight

        // Compute baseline (distance from bottom to baseline) for the
        // inline-child using the same vertical-align logic as ViewSpan.getSize().
        val verticalAlign = if (viewSpan.childNode.style.isValueInitialized) {
          viewSpan.childNode.style.verticalAlign
        } else {
          VerticalAlign.Baseline
        }

        var baseline = 0f
        try {
          val pFm = paint.fontMetricsInt
          when (verticalAlign) {
            VerticalAlign.Baseline -> {
              baseline = inlineBoxBaseline(viewSpan.childNode, height.toInt()).toFloat()
            }

            VerticalAlign.TextTop -> {
              val fontAscent = -pFm.ascent.toFloat()
              val belowAscent = height + pFm.ascent
              baseline = pFm.descent.coerceAtLeast(belowAscent.toInt()).toFloat()
            }

            VerticalAlign.TextBottom -> {
              baseline = pFm.descent.toFloat()
            }

            VerticalAlign.Middle -> {
              val xHeight = (-pFm.ascent * 0.5f)
              val halfHeight = height / 2f
              baseline = halfHeight - xHeight / 2f
            }

            VerticalAlign.Top -> {
              baseline = 0f
            }

            VerticalAlign.Bottom -> {
              baseline = height
            }

            VerticalAlign.Sub -> {
              baseline = pFm.descent.toFloat()
            }

            VerticalAlign.Super -> {
              val raiseAmount = (-pFm.ascent * 0.5f)
              baseline = -raiseAmount
            }

            VerticalAlign.Length -> {
              val offset = verticalAlign.value.toInt()
              baseline = -offset.toFloat()
            }

            VerticalAlign.Percent -> {
              val offset = ((-pFm.ascent + pFm.descent) * verticalAlign.value / 100f)
              baseline = -offset
            }

            else -> {
              baseline = 0f
            }
          }
        } catch (_: Throwable) {
          baseline = 0f
        }

        segments.add(
          InlineSegment.InlineChild(
            viewSpan.childNode.nativePtr, baseline  // send baseline/descent
          )
        )

        currentPos = boundary.end
        bIdx++
      } else {
        // Text run: extends from currentPos to the next ViewSpan/BrSpan boundary (or end).
        // Use the pre-collected boundary cursor — no per-iteration getSpans() scan needed.
        val end = if (bIdx < spBoundaries.size) spBoundaries[bIdx].start else attributed.length

        if (end > currentPos) {
          // Width via StaticLayout horizontal positions, using the attributed
          // string directly to avoid a subSequence copy.
          //
          // getPrimaryHorizontal() resolves a full bidi-aware position per
          // offset, so calling it twice repeats that work. For a single-line,
          // non-RTL run, glyph advance is the same in logical or visual order,
          // so Layout.getDesiredWidth() gives an equivalent result more
          // cheaply. Multi-line or RTL runs use the exact bidi-safe path.
          val singleLine = layout.getLineForOffset(currentPos) == layout.getLineForOffset(end)
          val wholeLine = currentPos == 0 && end == attributed.length && layout.lineCount == 1 &&
            !attributed[end - 1].isWhitespace()
          val advances = advancesFor(attributed, paint)
          val ltr = advances != null ||
            !TextDirectionHeuristics.ANYRTL_LTR.isRtl(attributed, currentPos, end - currentPos)
          val width = if (wholeLine && ltr) {
            lineWidth
          } else if (singleLine && ltr) {
            advances?.let { advanceSum(it, currentPos, end) }
              ?: Layout.getDesiredWidth(attributed, currentPos, end, textPaint)
          } else {
            try {
              val startX = layout.getPrimaryHorizontal(currentPos)
              val endX = layout.getPrimaryHorizontal(end)
              kotlin.math.abs(endX - startX)
            } catch (_: Throwable) {
              Layout.getDesiredWidth(attributed, currentPos, end, textPaint)
            }
          }

          val fontMetrics = if (advances != null) {
            uniformFontMetrics()
          } else {
            // Apply character style spans to a single reused TextPaint (avoids a
            // TextPaint allocation per run). Paint.set() copies all fields cheaply.
            val runPaint = layoutState.scratchRunPaint
            runPaint.set(textPaint)
            val spans =
              attributed.getSpans(currentPos, end, android.text.style.CharacterStyle::class.java)
            for (span in spans) {
              span.updateDrawState(runPaint)
            }
            val fm = layoutState.scratchFontMetrics
            runPaint.getFontMetrics(fm)
            fm
          }
          segments.add(
            InlineSegment.Text(
              style.resolvedWhiteSpace.value,
              width,
              -fontMetrics.ascent,
              fontMetrics.descent
            )
          )

          currentPos = end
        } else {
          currentPos++
        }
      }
    }

    // Push segments to native: prefer packed primitive arrays (faster JNI path),
    // falling back to the object-array `InlineSegment[]` route if packing or
    // the packed JNI call fails for any reason.
    if (node.nativePtr != 0L) {

      val count = segments.size
      val kinds = IntArray(count)
      val floats = FloatArray(count * 4)
      val longs = LongArray(count)

      for (i in 0 until count) {
        when (val seg = segments[i]) {
          is InlineSegment.Text -> {
            kinds[i] = 0
            floats[i * 4 + 0] = seg.width
            floats[i * 4 + 1] = seg.ascent
            floats[i * 4 + 2] = seg.descent
            floats[i * 4 + 3] = seg.flags.toFloat()
          }

          is InlineSegment.InlineChild -> {
            kinds[i] = 1
            longs[i] = seg.id
            floats[i * 4 + 0] = seg.descent
          }

          is InlineSegment.Br -> {
            kinds[i] = 2
          }

          else -> {
            kinds[i] = -1
          }
        }
      }
      if (warming) {
        deferredSegments = PackedSegments(floats, longs, kinds)
      } else {
        deferredSegments = null
        NativeHelpers.nativeNodeSetSegmentsPacked(
          node.mason.nativePtr,
          node.nativePtr,
          floats,
          longs,
          kinds
        )
      }
    }

    // segments are up-to-date now — align attributedStringVersion so cache checks succeed
    attributedStringVersion = segmentsInvalidateVersion
    segmentsCacheLayouts[segmentsCacheNextIdx] = layout
    segmentsCacheVersions[segmentsCacheNextIdx] = segmentsInvalidateVersion
    segmentsCacheNextIdx = (segmentsCacheNextIdx + 1) % segmentsCacheLayouts.size
  }

  private fun findNextViewSpan(text: SpannableStringBuilder, start: Int): Int {
    val spans = text.getSpans(start, text.length, ViewSpan::class.java)
    return if (spans.isNotEmpty()) {
      text.getSpanStart(spans[0])
    } else {
      -1
    }
  }

  // Resolve an int value taking pseudo-set buffers into account. If a
  // pseudo-style has explicitly set the given key, prefer that value.
  private fun resolvePseudoInt(valueKey: Int, key: StateKeys, base: Int): Int {
    val mask = node.pseudoMask
    if (mask == 0) return base
    var result = base
    for (state in PSEUDO_CSS_ORDER) {
      if (mask and state.mask != 0) {
        val buf = node.getPseudoBuffer(state.mask)
        if (buf.capacity() >= StyleKeys.PSEUDO_SET_MASK_HIGH + 8) {
          val setLow = buf.getLong(StyleKeys.PSEUDO_SET_MASK_LOW)
          val setHigh = buf.getLong(StyleKeys.PSEUDO_SET_MASK_HIGH)
          if ((setLow and key.low) != 0L || (setHigh and key.high) != 0L) {
            try {
              result = buf.getInt(valueKey)
            } catch (_: Throwable) {
            }
          }
        }
      }
    }
    return result
  }

  private fun resolvePseudoFloat(valueKey: Int, key: StateKeys, base: Float): Float {
    val mask = node.pseudoMask
    if (mask == 0) return base
    var result = base
    for (state in PSEUDO_CSS_ORDER) {
      if (mask and state.mask != 0) {
        val buf = node.getPseudoBuffer(state.mask)
        if (buf.capacity() >= StyleKeys.PSEUDO_SET_MASK_HIGH + 8) {
          val setLow = buf.getLong(StyleKeys.PSEUDO_SET_MASK_LOW)
          val setHigh = buf.getLong(StyleKeys.PSEUDO_SET_MASK_HIGH)
          if ((setLow and key.low) != 0L || (setHigh and key.high) != 0L) {
            result = buf.getFloat(valueKey)
          }
        }
      }
    }
    return result
  }


  // Helper to capture view as bitmap for rendering
  private class ViewHelper(val view: View, val node: Node) {
    var bitmap: android.graphics.Bitmap? = null

    fun updateBitmap(afterLayout: Boolean) {
      var width = node.computedWidth.toInt()
      var height = node.computedHeight.toInt()

      // If the computed layout doesn't provide a valid size yet, try an
      // intrinsic measure pass so we can produce a bitmap.
      if (width <= 0 || height <= 0) {
        view.measure(
          MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED),
          MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
        )
        val mw = view.measuredWidth
        val mh = view.measuredHeight
        if (mw > 0 && mh > 0) {
          width = mw
          height = mh
        } else {
          // nothing we can draw right now
          return
        }
      }

      view.layout(0, 0, width, height)

      bitmap = createBitmap(width, height)
      val canvas = Canvas(bitmap!!)
      view.draw(canvas)
    }
  }

  class BrSpan : CharacterStyle(), UpdateLayout {
    override fun updateDrawState(tp: TextPaint?) {}
  }


  // Custom span for inline child views
  private inner class ViewSpan(
    val childNode: Node, private val viewHelper: ViewHelper
  ) : ReplacementSpan(), TextNode.InlineBox {
    // Where the box sits, in layout coordinates, as of the last draw. The text view lays
    // the box's real view out there.
    internal val drawnRect = RectF()
    internal var drawn = false
    override var ascent = 0
    override var descent = 0

    /**
     * The margin box's extent along the line, then across it. Vertical text runs its lines down
     * the page, so the box's height runs along the line.
     */
    private fun lineExtents(margins: InlineMargins): Pair<Int, Int> {
      var width = if (childNode.cachedWidth > 0) childNode.cachedWidth.toInt() else childNode.computedWidth.toInt()
      var height = if (childNode.cachedHeight > 0) childNode.cachedHeight.toInt() else childNode.computedHeight.toInt()
      if ((width <= 0 || height <= 0) && childNode.view is View) {
        val childView = childNode.view as View
        childView.measure(
          MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED),
          MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
        )
        if (childView.measuredWidth > 0) width = childView.measuredWidth
        if (childView.measuredHeight > 0) height = childView.measuredHeight
      }
      val across = (margins.above + margins.below).roundToInt()
      val along = (margins.start + margins.end).roundToInt()
      if (isVerticalWritingMode) return max(0, height + along) to width + across
      // A block-level box spans the line, as the web's block in inline content does.
      if (childNode.style.display == Display.Block) {
        var parentWidth = childNode.parent?.computedWidth?.toInt() ?: 0
        if (parentWidth <= 0) parentWidth = findAncestorElement(childNode)?.node?.computedWidth?.toInt() ?: 0
        if (parentWidth <= 0) parentWidth = container.node.computedWidth.toInt()
        if (parentWidth > 0) return parentWidth to height + across
      }
      return max(0, width + along) to height + across
    }

    // How far the box's baseline is above its margin box's bottom.
    private fun boxBaseline(height: Int, margins: InlineMargins): Int =
      inlineBoxBaseline(childNode, height - (margins.above + margins.below).roundToInt()) + margins.below.roundToInt()

    override fun getSize(
      paint: Paint, text: CharSequence?, start: Int, end: Int, fm: Paint.FontMetricsInt?
    ): Int {
      val margins = inlineMargins(childNode)
      val (width, height) = lineExtents(margins)

      // Get vertical-align from child's style
      val verticalAlign = if (childNode.style.isValueInitialized) {
        childNode.style.verticalAlign
      } else {
        VerticalAlign.Baseline
      }

      val parentFm = paint.fontMetricsInt
      val lineHeight = -parentFm.ascent + parentFm.descent

      fm?.let { metrics ->
        when (verticalAlign) {
          VerticalAlign.Baseline -> {
            val baseline = boxBaseline(height, margins)
            metrics.ascent = -(height - baseline)
            metrics.descent = baseline
          }

          VerticalAlign.TextTop -> {
            metrics.ascent = parentFm.ascent
            val belowAscent = height + parentFm.ascent
            metrics.descent = parentFm.descent.coerceAtLeast(belowAscent)
          }

          VerticalAlign.TextBottom -> {
            metrics.descent = parentFm.descent
            val aboveDescent = height - parentFm.descent
            metrics.ascent = parentFm.ascent.coerceAtMost(-aboveDescent)
          }

          VerticalAlign.Middle -> {
            val xHeight = (-parentFm.ascent * 0.5f).toInt()
            val halfHeight = height / 2
            metrics.ascent = -(halfHeight + xHeight / 2)
            metrics.descent = halfHeight - xHeight / 2
          }

          VerticalAlign.Top -> {
            metrics.ascent = -height
            metrics.descent = 0
          }

          VerticalAlign.Bottom -> {
            metrics.ascent = 0
            metrics.descent = height
          }

          VerticalAlign.Sub -> {
            metrics.ascent = -(height - parentFm.descent)
            metrics.descent = parentFm.descent
          }

          VerticalAlign.Super -> {
            val raiseAmount = (-parentFm.ascent * 0.5f).toInt()
            metrics.ascent = -height - raiseAmount
            metrics.descent = -raiseAmount
          }

          VerticalAlign.Length -> {
            // Raise/lower by absolute length (positive = raise, negative = lower)
            val offset = verticalAlign.value.toInt()
            metrics.ascent = -height - offset
            metrics.descent = -offset
          }

          VerticalAlign.Percent -> {
            // Percentage of line-height (positive = raise, negative = lower)
            val offset = (lineHeight * verticalAlign.value / 100f).toInt()
            metrics.ascent = -height - offset
            metrics.descent = -offset
          }
        }

        metrics.top = metrics.ascent
        metrics.bottom = metrics.descent
        ascent = metrics.ascent
        descent = metrics.descent
        TextNode.LineScan.measuredGeneration++

        // Follow web behavior: do not artificially clamp placeholder font
        // metrics here. Let the native layout compute line-box contributions
        // according to the reported ascent/descent values.
      }
      return width
    }

    override fun draw(
      canvas: Canvas,
      text: CharSequence?,
      start: Int,
      end: Int,
      x: Float,
      top: Int,
      y: Int,
      bottom: Int,
      paint: Paint
    ) {
      // The box is a real child view, drawn by the text view's dispatchDraw; this only
      // records where it goes.
      val margins = inlineMargins(childNode)
      val (cachedWidth, cachedHeight) = lineExtents(margins)

      // Get vertical-align from child's style
      val verticalAlign = if (childNode.style.isValueInitialized) {
        childNode.style.verticalAlign
      } else {
        VerticalAlign.Baseline
      }

      val parentFm = paint.fontMetricsInt
      val lineHeight = -parentFm.ascent + parentFm.descent

      // Calculate Y position based on vertical-align
      // The 'y' parameter is the baseline position
      val drawY = when (verticalAlign) {
        VerticalAlign.Baseline -> {
          (y - cachedHeight + boxBaseline(cachedHeight, margins)).toFloat()
        }

        VerticalAlign.TextTop -> {
          (y + parentFm.ascent).toFloat()
        }

        VerticalAlign.TextBottom -> {
          (y + parentFm.descent - cachedHeight).toFloat()
        }

        VerticalAlign.Middle -> {
          val xHeight = -parentFm.ascent * 0.5f
          val middleY = y - xHeight / 2f
          middleY - cachedHeight / 2f
        }

        VerticalAlign.Top -> {
          top.toFloat()
        }

        VerticalAlign.Bottom -> {
          (bottom - cachedHeight).toFloat()
        }

        VerticalAlign.Sub -> {
          (y - cachedHeight + parentFm.descent).toFloat()
        }

        VerticalAlign.Super -> {
          val raiseAmount = -parentFm.ascent * 0.5f
          (y - cachedHeight - raiseAmount)
        }

        VerticalAlign.Length -> {
          // Raise/lower by absolute length
          // Positive values raise the element (move up), negative lower (move down)
          val offset = verticalAlign.value
          (y - cachedHeight - offset)
        }

        VerticalAlign.Percent -> {
          // Percentage of line-height
          // Positive values raise, negative lower
          val offset = lineHeight * verticalAlign.value / 100f
          (y - cachedHeight - offset)
        }
      }

      drawnRect.set(x + margins.start, drawY + margins.above, x + cachedWidth - margins.end, drawY + cachedHeight - margins.below)
      drawn = true
    }
  }

  // An inline text element's margins above and below don't take part in the line, as on the web.
  private fun inlineMargins(child: Node): InlineMargins {
    if (!child.style.isValueInitialized) return NO_MARGINS
    val basis = child.layoutParent?.computedWidth ?: 0f
    val across = NativeHelpers.nativeNodeInlineMargins(node.mason.nativePtr, child.nativePtr, basis, false)
    val down = NativeHelpers.nativeNodeInlineMargins(node.mason.nativePtr, child.nativePtr, basis, true)
    if (across == 0L && down == 0L) return NO_MARGINS
    val left = intBitsToFloat((across ushr 32).toInt())
    val right = intBitsToFloat(across.toInt())
    val top = intBitsToFloat((down ushr 32).toInt())
    val bottom = intBitsToFloat(down.toInt())
    val isText = child.style.display == Display.Inline && child.view is TextContainer && child.view !is Button
    return if (isVerticalWritingMode) InlineMargins(top, bottom, if (isText) 0f else right, if (isText) 0f else left)
    else InlineMargins(left, right, if (isText) 0f else top, if (isText) 0f else bottom)
  }

  private fun appendMargin(text: SpannableStringBuilder, width: Float) {
    val px = width.roundToInt()
    if (px == 0) return
    val start = text.length
    text.append(Constants.MARGIN_SPACER)
    text.setSpan(Spans.MarginSpan(px), start, text.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
  }

  internal fun inlineBoxBaseline(child: Node, height: Int): Int {
    if (height <= 0 || isVerticalWritingMode) return 0
    return child.inlineBaseline.toInt().coerceIn(0, height)
  }

  private fun createPlaceholder(child: Node): SpannableStringBuilder {
    val childView = child.view as? View ?: return SpannableStringBuilder("")

    val helper = ViewHelper(childView, child)
    val placeholder = SpannableStringBuilder(Constants.VIEW_PLACEHOLDER)

    val viewSpan = ViewSpan(child, helper)
    placeholder.setSpan(viewSpan, 0, placeholder.length, Spannable.SPAN_EXCLUSIVE_EXCLUSIVE)

    return placeholder
  }

  private fun createBRholder(): SpannableStringBuilder {
    val br = SpannableStringBuilder("\n")

    br.setSpan(BrSpan(), 0, br.length, Spannable.SPAN_EXCLUSIVE_EXCLUSIVE)

    return br
  }


  // monotonically increasing version for invalidation; cachedAttributedString is valid when
  // attributedStringVersion == segmentsInvalidateVersion
  private var attributedStringVersion: Int = 0
  private var segmentsInvalidateVersion: Int = 0

  // What only the StaticLayout path needs. A prepared text never creates it.
  private class LayoutState {
    // (version, widthKey, widthMode) per entry.
    val measureCacheKeys = LongArray(MEASURE_CACHE_SIZE * 3)
    val measureCacheVals = LongArray(MEASURE_CACHE_SIZE)
    val segmentsCacheLayouts = arrayOfNulls<android.text.Layout>(4)
    val segmentsCacheVersions = IntArray(4) { -1 }
    val staticLayoutCache = arrayOfNulls<StaticLayoutCacheEntry>(4)
    val singleLineMetrics = BoringLayout.Metrics()
    val singleLineTextMetrics = Paint.FontMetricsInt()
    val uniformMetrics = Paint.FontMetrics()
    val uniformMetricsInt = Paint.FontMetricsInt()

    // Reused across paint.getFontMetrics() call sites instead of the allocating
    // no-arg `paint.fontMetrics` property. Safe to share: every use reads the
    // fields immediately and text measurement/draw all happen on the UI thread.
    val scratchFontMetrics = Paint.FontMetrics()

    val advancesPaint by lazy(LazyThreadSafetyMode.NONE) { TextPaint() }

    // Reused per text-run in collectAndCacheSegments() instead of a fresh
    // `TextPaint(textPaint)` copy — `.set()` overwrites all fields cheaply.
    // Nothing retains this instance across runs.
    val scratchRunPaint by lazy(LazyThreadSafetyMode.NONE) { TextPaint() }

    // same pooling as scratchRunPaint, for collectAndCacheSegments()'s copy
    val scratchSegmentPaint by lazy(LazyThreadSafetyMode.NONE) { TextPaint() }
  }

  private val layoutState by lazy(LazyThreadSafetyMode.NONE) { LayoutState() }

  private var measureCacheNext = 0

  private fun storeMeasure(version: Long, widthKey: Long, widthMode: Long, out: Long) {
    val keys = layoutState.measureCacheKeys
    val b = measureCacheNext * 3
    keys[b] = version
    keys[b + 1] = widthKey
    keys[b + 2] = widthMode
    layoutState.measureCacheVals[measureCacheNext] = out
    measureCacheNext = (measureCacheNext + 1) % MEASURE_CACHE_SIZE
  }

  private var maxContentVersion = -1L
  private var maxContentWidth = 0
  private var maxContentConstraint = 0
  private var maxContentOut = 0L
  private var deferredSegments: PackedSegments? = null

  private var lastDefiniteKnownWidth = 0f
  private var lastDefiniteKnownHeight = 0f
  private var lastDefiniteAvailableWidth = Float.NaN
  private var lastDefiniteAvailableHeight = 0f
  private var appliedTextVersion: Int = -1
  internal var cachedAttributedString: SpannableStringBuilder? = null

  private var prepared: PreparedRun? = null

  /** The text as Rust measures it, or null when a StaticLayout lays it out. */
  internal val preparedRun: PreparedRun?
    get() = prepared?.takeIf { it.version == segmentsInvalidateVersion }

  internal val preparedText: String?
    get() = preparedRun?.text

  /**
   * Prepares the text when it qualifies and drops a preparation it no longer qualifies for.
   * True when Rust measures the text.
   */
  internal fun prepareIfQualified(): Boolean {
    if (PreparedText.enabled) {
      node.layoutParent?.everParentOfCheckedText = true
      node.parent?.everParentOfCheckedText = true
      if (preparedRun != null) return true
      val child = preparableChild()
      val text = child?.let { preparableText(it.node) }
      if (child != null && text != null && prepare(text, child)) return true
    }
    clearPreparedText()
    return false
  }

  private class PreparableChild(val node: TextNode, val paragraph: PreparedParagraph)

  private fun preparableChild(): PreparableChild? {
    val view = container as? TextView ?: return null
    if (view.javaClass != TextView::class.java && view.javaClass != Button::class.java) return null
    when (view.type) {
      TextType.Blockquote, TextType.Pre -> return null
      else -> {}
    }
    if (ListMarkers.insideMarker(view).isNotEmpty()) return null
    val child = node.children.singleOrNull() as? TextNode ?: return null
    if (child.verbatim != null || isVerticalWritingMode) return null
    if (style.resolvedUnicodeBidi.toInt() != 0 || style.isRightToLeft) return null
    val a = child.attributes
    if ((a.letterSpacing ?: 0f) != 0f || style.resolvedWordSpacing != 0f) return null
    if (a.decorationLine.let { it != null && it != Styles.DecorationLine.None } || !a.textShadow.isNullOrEmpty()) {
      return null
    }
    val paragraph = PreparedParagraph.preparableOrNull(this, a) ?: return null
    if (style.resolvedHyphens.toInt() == 2) return null
    if (includePadding || lineClamp > 0 || endsInEllipsis) return null
    // The JVM measure wraps at a max-width in points even for a max-content size.
    if (style.maxWidth.let { it is Dimension.Points && it.points > 0f }) return null
    if (spacingTrimModes(1, style.resolvedTextSpacingTrim.toInt(), emptyList()) != null) return null
    val parentFloats = try {
      node.parent?.style?.float.let { it != null && it != org.nativescript.mason.masonkit.enums.Float.None }
    } catch (_: Throwable) {
      true
    }
    if (parentFloats || hasFloatBeside() || inBlockLineBoxes()) return null
    return PreparableChild(child, paragraph)
  }

  // Its block lays an inline text out from the segments its JVM measure sends.
  private fun inBlockLineBoxes(): Boolean = NodeUtils.isInlineLike(node) && when (node.boxParent?.style?.display) {
    Display.Flex, Display.Grid, Display.InlineFlex, Display.InlineGrid,
    Display.GridLanes, Display.InlineGridLanes -> false
    else -> true
  }

  private fun preparableText(child: TextNode): String? {
    val processed = child.container?.let { TextNode.processText(child.data, it.style) } ?: child.data
    val text = if (collapsesFlowSpaces()) collapseFlowSpaces(processed) else processed
    // The JVM measure sizes blank text from the segments it sends.
    if (text.isBlank()) return null
    // Minikin breaks URLs and email addresses by its own rules.
    if (text.indexOf('@') >= 0 || text.contains("://")) return null
    var complex = false
    var maybeRtl = false
    for (c in text) {
      if (c.keepsStaticLayout()) return null
      if (c >= FIRST_RTL_CHAR) {
        complex = true
        if (!maybeRtl && c.mayBeStrongRtl()) maybeRtl = true
      }
    }
    if (complex) {
      if (hasFullWidthPunctuation(text)) return null
      for (c in text) {
        if (c in '\u200E'..'\u200F' || c in '\u202A'..'\u202E' || c in '\u2066'..'\u2069') return null
      }
      if (maybeRtl && TextDirectionHeuristics.ANYRTL_LTR.isRtl(text, 0, text.length)) return null
    }
    return text
  }

  private fun prepare(text: String, child: PreparableChild): Boolean {
    if (node.mason.inCompute) return false
    val view = container as TextView
    val runStyle = TextNode.runStyleSpan(child.node.attributes)
    val paint = view.preparedPaint(runStyle)
    val n = text.length
    val font = runMetrics(paint, lastRunMetrics)
    var ascent = font.ascent
    var descent = font.descent
    val usesOnlyPrimaryFont = font.asciiInPrimaryFont && text.all { it in ' '..'~' }
    if (!usesOnlyPrimaryFont) {
      val fmi = scratchFontMetricsInt
      paint.getFontMetricsInt(text, 0, n, 0, n, false, fmi)
      if (fmi.ascent < ascent || fmi.descent > descent) {
        if (!oneLineLayoutsGetFallbackExtents) return false
        ascent = minOf(fmi.ascent, ascent)
        descent = maxOf(fmi.descent, descent)
        // StaticLayout gives a line the extent of the fallback fonts it uses and carries it to the
        // lines after it, so every line has the text's extent only when the first character does.
        paint.getFontMetricsInt(text, 0, Character.charCount(text.codePointAt(0)), 0, n, false, fmi)
        if (minOf(fmi.ascent, font.ascent) != ascent || maxOf(fmi.descent, font.descent) != descent) return false
      }
    }
    val fixedLineHeight = TextNode.fixedLineHeightDip(child.node.attributes)?.let { it * paint.density }
    // StaticLayout grows a line's carried metrics to the fonts that line uses, Rust to the whole
    // text's. They differ only when a line height no taller than the text meets a fallback font.
    if (fixedLineHeight != null && Math.round(fixedLineHeight) <= descent - ascent && !usesOnlyPrimaryFont) return false
    // Layout.draw skips a layout with no height.
    if (fixedLineHeight != null && Math.round(fixedLineHeight) == 0) return false
    val advances = FloatArray(n)
    paint.getTextWidths(text, advances)
    val inline = NodeUtils.isInlineLike(node)
    val prepared = PreparedText.prepare(
      node, text, icuLocale(paint.textLocale), advances,
      ascent = ascent,
      descent = descent,
      lineHeight = fixedLineHeight
        ?: TextNode.normalLineHeight(ascent, descent, font.ascent, font.descent, font.floatHeight),
      fixedLineHeight = fixedLineHeight != null,
      minLineHeight = runMetrics(view.paint, lastViewMetrics).minLineHeight,
      inline = inline,
      paragraph = child.paragraph,
    )
    if (!prepared) return false
    this.prepared = PreparedRun(this, text, runStyle, segmentsInvalidateVersion, inline, child.paragraph)
    preparedEngines[this] = true
    if (appliedTextVersion != segmentsInvalidateVersion) {
      view.setTextDeferred(text, BufferType.NORMAL)
      appliedTextVersion = segmentsInvalidateVersion
    }
    return true
  }

  private fun clearPreparedText() {
    if (prepared == null) return
    if (node.mason.inCompute) {
      val clears = deferredClears ?: java.util.WeakHashMap<TextEngine, Boolean>().also { deferredClears = it }
      clears[this] = true
      return
    }
    deferredClears?.remove(this)
    preparedEngines.remove(this)
    prepared = null
    PreparedText.clear(node)
  }

  private val warmMeasuresWillCheck: Boolean
    get() = staleMeasures.containsKey(this)

  private fun recheckPreparedText() {
    val run = prepared
    if (run == null) {
      if (!warmMeasuresWillCheck && preparableChild() != null) staleMeasures[this] = true
    } else if (preparableChild()?.paragraph != run.paragraph || run.inline != NodeUtils.isInlineLike(node)) {
      invalidateInlineSegments(requestLayout = false)
    }
  }

  private fun redrawAfterVisualChange(quiet: Boolean) {
    if (preparedRun != null) {
      if (preparableChild() == null) {
        invalidateInlineSegments(requestLayout = !quiet, redraw = !quiet)
      } else {
        cachedAttributedString = null
        if (!quiet) (node.view as? View)?.invalidate()
      }
      return
    }
    segmentsInvalidateVersion += 1
    cachedAttributedString = null
    (container as? TextView)?.clearCachedStaticLayouts()
    if (PreparedText.enabled && !warmMeasuresWillCheck && preparableChild() != null) {
      staleMeasures[this] = true
    }
    val parent = node.layoutParent
    parent?.textHost?.engine?.redrawAfterVisualChange(quiet)
    if (!quiet) {
      (node.view as? View)?.invalidate()
    }
  }

  // The inside list marker in the last built text.
  internal var insideMarker = ""
  private var cachedAttributedStringNested = false
  private var isBuilding = false

  private var segmentsCacheNextIdx = 0

  private var minMeasuredTextWidth: Float = 0f
  private var minMeasuredTextHeight: Float = 0f

  private var measuredTextWidth: Float = 0f
  private var measuredTextHeight: Float = 0f

  private var maxMeasuredTextWidth: Float = 0f
  private var maxMeasuredTextHeight: Float = 0f

  private class StaticLayoutCacheEntry(
    val version: Int,
    val widthConstraint: Int,
    val spannableLength: Int,
    val alignment: android.text.Layout.Alignment,
    val includePadding: Boolean,
    val justified: Boolean,
    val heuristic: TextDirectionHeuristic,
    val layout: android.text.Layout,
    keepsTrailingSpaces: Boolean,
    advances: FloatArray?,
    val indent: Int,
    val maxLines: Int
  ) {
    val maxLineWidth: Float
    val widthIndependent: Boolean

    init {
      var max = 0f
      var left = true
      for (i in 0 until layout.lineCount) {
        var w = ceilFine(
          when {
            keepsTrailingSpaces -> layout.getLineWidth(i)
            advances != null -> advanceSum(advances, layout.getLineStart(i), layout.getLineVisibleEnd(i))
            else -> layout.getLineMax(i)
          }
        )
        // Line widths leave out setIndents' first-line indent.
        if (i == 0 && indent != 0) w = maxOf(0f, w + indent)
        if (w > max) max = w
        if (layout.getLineLeft(i) != 0f) left = false
      }
      val text = layout.text
      maxLineWidth = max
      // Indented or truncated lines depend on the exact width.
      widthIndependent = left && indent == 0 && (maxLines <= 0 || layout.lineCount < maxLines) &&
        (text !is Spanned || text.nextSpanTransition(0, text.length, LineBackgroundSpan::class.java) >= text.length)
    }
  }

  // Line-clamp truncation caps lineCount, but stay safe if a platform kept the hidden lines.
  private fun visibleHeight(layout: android.text.Layout, maxLines: Int): Float =
    if (maxLines > 0 && layout.lineCount > maxLines) layout.getLineTop(maxLines).toFloat()
    else layout.height.toFloat()

  // Max lines the last measured layout was clamped to.
  private var measuredMaxLines = 0

  private fun keepsTrailingSpaces(): Boolean = node.style.isValueInitialized && when (node.style.resolvedWhiteSpace) {
    Styles.WhiteSpace.Pre, Styles.WhiteSpace.BreakSpaces -> true
    else -> false
  }

  private var advancesVersion = -1
  private var advancesLength = -1
  private var cachedAdvances: FloatArray? = null

  internal var plainTextPaintOrNull: TextPaint? = null
    private set
  internal val plainTextPaint: TextPaint
    get() = plainTextPaintOrNull ?: TextPaint().also { plainTextPaintOrNull = it }
  private var plainTextRunStyle: Spans.RunStyleSpan? = null

  internal fun preparePlainTextPaint(base: TextPaint) {
    plainTextPaint.set(base)
    plainTextRunStyle?.updateDrawState(plainTextPaint)
  }

  private fun plainRunStyle(text: Spanned): Spans.RunStyleSpan? {
    var run: Spans.RunStyleSpan? = null
    for (span in text.getSpans(0, text.length, Any::class.java)) {
      when (span) {
        is AlignmentSpan, is LineHeightSpan -> {}
        is Spans.RunStyleSpan -> {
          if (run != null || text.getSpanStart(span) != 0 || text.getSpanEnd(span) != text.length) return null
          run = span
        }
        else -> return null
      }
    }
    return run
  }

  // text-overflow: ellipsis of the element, or for loose text of its block.
  private val endsInEllipsis: Boolean
    get() {
      if (!node.isAnonymous) return style.textOverflowEllipsis
      val block = node.layoutParent?.style ?: return false
      return block.isValueInitialized && block.textOverflowEllipsis &&
        block.values.get(StyleKeys.OVERFLOW_X) != Overflow.Visible.value && !PreparedParagraph.isFlexOrGridContainer(block)
    }

  private fun singleLineLayout(
    text: CharSequence,
    paint: TextPaint,
    width: Int,
    alignment: android.text.Layout.Alignment,
    justified: Boolean
  ): android.text.Layout? {
    // A BoringLayout always runs left to right.
    if (justified || text !is Spanned || keepsTrailingSpaces() || style.isRightToLeft) return null
    val len = text.length
    val paragraphSpans = text.getSpans(0, len, ParagraphStyle::class.java)
    for (span in paragraphSpans) {
      if (span !is AlignmentSpan && span !is LineHeightSpan) return null
    }
    val advances = advancesFor(text, paint) ?: return null
    var visibleEnd = len
    while (visibleEnd > 0 && isLineEndSpace(text[visibleEnd - 1])) visibleEnd--
    val visibleWidth = advanceSum(advances, 0, visibleEnd)
    if (visibleWidth > width - 0.5f) return null

    val p = layoutState.advancesPaint
    uniformFontMetrics()
    val primary = layoutState.uniformMetricsInt
    var top = primary.top
    var ascent = primary.ascent
    var descent = primary.descent
    var bottom = primary.bottom
    val fm = layoutState.singleLineTextMetrics
    fm.leading = primary.leading
    if (oneLineLayoutsGetFallbackExtents) {
      p.getFontMetricsInt(text, 0, len, 0, len, false, fm)
      top = minOf(top, fm.top)
      ascent = minOf(ascent, fm.ascent)
      descent = maxOf(descent, fm.descent)
      bottom = maxOf(bottom, fm.bottom)
    }
    val m = layoutState.singleLineMetrics
    m.top = top
    m.ascent = ascent
    m.descent = descent
    m.bottom = bottom
    m.leading = fm.leading
    // BoringLayout ignores paragraph spans, so apply line-height to the one line as StaticLayout does.
    for (span in paragraphSpans) {
      when (span) {
        is LineHeightSpan.WithDensity -> span.chooseHeight(text, 0, len, 0, 0, m, paint)
        is LineHeightSpan -> span.chooseHeight(text, 0, len, 0, 0, m)
      }
    }
    m.width = ceil(visibleWidth).toInt()
    val runStyle = plainRunStyle(text)
    if (runStyle != null) {
      plainTextRunStyle = runStyle
      preparePlainTextPaint(paint)
      return BoringLayout.make(text.toString(), plainTextPaint, width, alignment, 1f, 0f, m, includePadding)
    }
    return BoringLayout.make(text, paint, width, alignment, 1f, 0f, m, includePadding)
  }

  private var uniformMetricsTypeface: Typeface? = null
  private var uniformMetricsSize = -1f
  private var uniformMetricsVariation: String? = null

  private fun uniformFontMetrics(): Paint.FontMetrics {
    val p = layoutState.advancesPaint
    val variation = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) p.fontVariationSettings else null
    if (p.typeface !== uniformMetricsTypeface || p.textSize != uniformMetricsSize ||
      variation != uniformMetricsVariation
    ) {
      p.getFontMetrics(layoutState.uniformMetrics)
      p.getFontMetricsInt(layoutState.uniformMetricsInt)
      uniformMetricsTypeface = p.typeface
      uniformMetricsSize = p.textSize
      uniformMetricsVariation = variation
    }
    return layoutState.uniformMetrics
  }

  private fun advancesFor(text: CharSequence, paint: TextPaint): FloatArray? {
    if (advancesVersion != segmentsInvalidateVersion || advancesLength != text.length) {
      cachedAdvances = uniformAdvances(text, paint, layoutState.advancesPaint)
      advancesVersion = segmentsInvalidateVersion
      advancesLength = text.length
    }
    return cachedAdvances
  }

  private var staticLayoutCacheNextIdx = 0

  private var minLineHeightTypeface: Typeface? = null
  private var minLineHeightTextSize = -1f
  private var minLineHeightValue = 0f

  private fun minLineHeight(paint: TextPaint): Float {
    if (paint.typeface !== minLineHeightTypeface || paint.textSize != minLineHeightTextSize) {
      val fm = layoutState.scratchFontMetrics
      paint.getFontMetrics(fm)
      minLineHeightValue = -fm.ascent + fm.descent + fm.leading
      minLineHeightTypeface = paint.typeface
      minLineHeightTextSize = paint.textSize
    }
    return minLineHeightValue
  }

  internal fun shouldFlattenTextContainer(container: TextContainer): Boolean {
    if (node.itemizesChildren || container.node.itemizesChildren) return false
    if (!container.node.style.isValueInitialized) return true
    // A filter or a blend mode needs the element's own painted box to work on.
    if (container.node.style.resolvedFilterString.isNotEmpty() || container.node.blendMode != 0) return false
    if (container.node.isOutOfFlowBox || container.node.holdsOutOfFlow) return false
    // Blockquotes: prefer flattening to render a CSS-like left bar, but only
    // when it's safe to represent as an inline decoration. If the blockquote
    // has other view-level properties (padding, background drawable, radii,
    // or borders on other sides) we should NOT flatten so the element-level
    // border/background/radius can render like the web.
    if (container is TextView && container.type == org.nativescript.mason.masonkit.enums.TextType.Blockquote) {
      val bstyle = container.style
      val hasBackgroundDrawable = (container.node.view as? View)?.background != null
      val padding = bstyle.padding
      val hasPadding =
        padding.top.value > 0f || padding.right.value > 0f || padding.bottom.value > 0f || padding.left.value > 0f
      val size = bstyle.size
      val hasExplicitSize = size.width != Dimension.Auto || size.height != Dimension.Auto
      val borderWidth = bstyle.borderWidth
      // If any border other than the left is set, don't flatten — web would render a full box
      val otherBorders =
        borderWidth.top.value > 0f || borderWidth.right.value > 0f || borderWidth.bottom.value > 0f
      // If radii present, prefer the view-level rendering so corners clip correctly
      val hasRadii = bstyle.mBorderRenderer.hasRadii()

      // If only the LEFT border is present and there is no background/padding/explicit size,
      // it's safe to flatten and draw a left-bar inline (matches web shorthand like "0 0 0 3px").
      val leftOnlyBorder = borderWidth.left.value > 0f && !otherBorders
      if (leftOnlyBorder && !(hasBackgroundDrawable || hasPadding || hasExplicitSize)) {
        return true
      }

      return !(hasBackgroundDrawable || hasPadding || hasExplicitSize || otherBorders || hasRadii)
    }
    val style = container.node.style

    // Inline-block elements should never be flattened
    if (style.display == Display.InlineBlock) {
      return false
    }

    // Treat a raw background Drawable as a true view-level background which
    // prevents flattening. A plain background color (style.backgroundColor)
    // however can be represented as a text background span when there is no
    // padding/border/explicit size — so do not let a simple color alone block
    // flattening.
    val hasBackgroundDrawable = (container.node.view as? View)?.background != null
    val hasBackgroundColor = container.node.style.backgroundColor != 0
    val borderWidth = style.borderWidth
    val hasBorder =
      borderWidth.top.value > 0f || borderWidth.right.value > 0f || borderWidth.bottom.value > 0f || borderWidth.left.value > 0f

    val padding = style.padding
    val hasPadding =
      padding.top.value > 0f || padding.right.value > 0f || padding.bottom.value > 0f || padding.left.value > 0f

    val size = style.size
    val hasExplicitSize = size.width != Dimension.Auto || size.height != Dimension.Auto

    // If it has any view properties (drawable background, border, padding,
    // explicit size), treat as inline-block and do NOT flatten. A plain
    // background color will not prevent flattening — it will be applied as a
    // `BackgroundColorSpan` when flattened.
    return !(hasBackgroundDrawable || hasBorder || hasPadding || hasExplicitSize)
  }

  private fun applyTextViewStylesToSpan(
    spannable: SpannableStringBuilder, start: Int, end: Int, container: TextContainer
  ) {
    if (start >= end) return

    val flags = Spannable.SPAN_EXCLUSIVE_EXCLUSIVE

    val colorBase = container.style.resolvedColor
    // Prefer pseudo-set color values (e.g. :pressed) when present
    val color = resolvePseudoInt(StyleKeys.FONT_COLOR, StateKeys.FONT_COLOR, colorBase)
    if (color != 0) {
      spannable.setSpan(
        ForegroundColorSpan(color), start, end, flags
      )
    }

    // A flattened inline container's view doesn't paint, so its background is a
    // text span. A Button paints its own.
    if (container !is Button) {
      val bgBase = container.style.resolvedBackgroundColor
      val bgColor = resolvePseudoInt(StyleKeys.BACKGROUND_COLOR, StateKeys.BACKGROUND_COLOR, bgBase)
      if (bgColor != 0 && ((bgColor shr 24) and 0xFF) != 0) {
        spannable.setSpan(android.text.style.BackgroundColorSpan(bgColor), start, end, flags)
      }
    }

    val fontSizeBase = container.style.resolvedFontSize
    val fontSize = resolvePseudoFloat(StyleKeys.FONT_SIZE, StateKeys.FONT_SIZE, fontSizeBase)

    // Apply font size (convert SP -> px and apply as absolute px to respect
    // system font scaling). Use dip=false because we're passing px.
    if (fontSize > 0) {
      try {
        val dm = node.mason.displayMetrics(container.node.view as? View)
        val px = android.util.TypedValue.applyDimension(
          android.util.TypedValue.COMPLEX_UNIT_SP,
          fontSize.toFloat(),
          dm
        )
        spannable.setSpan(Spans.PxSizeSpan(px), start, end, flags)
      } catch (_: Throwable) {
        spannable.setSpan(AbsoluteSizeSpan(fontSize.roundToInt(), true), start, end, flags)
      }
    }

    val fontFace = container.style.resolvedFontFace
    // Apply typeface with bold/italic hints so we can synthesize when needed
    fontFace.resolvedTypeface?.let { typeface ->
      val isBold = fontFace.weight.weight >= 600
      val isItalic = fontFace.style != org.nativescript.fontmanager.FontStyle.Normal
      spannable.setSpan(
        Spans.TypefaceSpan(typeface, isBold, isItalic), start, end, flags
      )
    }

    val decorationLine = container.style.resolvedDecorationLine

    // Special handling for blockquotes: draw a left bar and add leading margin
    if (container is TextView && container.type == org.nativescript.mason.masonkit.enums.TextType.Blockquote) {
      val scale = container.node.mason.scale
      // Default visual values
      var barWidth = (6f * scale)
      val gap = (10f * scale)
      var barColor = 0xFF666666.toInt()

      // If the style specifies a left border width, use it (points)
      when (val leftWidth = container.style.borderLeftWidth) {
        is org.nativescript.mason.masonkit.LengthPercentage.Points -> {
          barWidth = leftWidth.points
        }

        is org.nativescript.mason.masonkit.LengthPercentage.Zero -> {
          // leave default
        }

        is org.nativescript.mason.masonkit.LengthPercentage.Percent -> {
          // Percent width isn't meaningful for a hairline; ignore
        }
      }

      val leftColor = container.style.borderColor.left
      if (leftColor != 0) {
        barColor = leftColor
      }

      // Leading margin to offset the bar + gap
      val leading = (barWidth + gap).toInt()
      spannable.setSpan(
        android.text.style.LeadingMarginSpan.Standard(leading),
        start,
        end,
        flags
      )
      // Draw the bar using a LineBackgroundSpan
      spannable.setSpan(Spans.BlockQuoteBackgroundSpan(barColor, barWidth), start, end, flags)
    }

    // Apply text decoration
    if (decorationLine != Styles.DecorationLine.None) {
      spannable.setSpan(
        Spans.DecorationSpan(
          decorationLine,
          container.style.resolvedDecorationColor,
          container.style.resolvedDecorationStyle,
          container.style.resolvedDecorationThickness
        ), start, end, flags
      )
    }

    val letterSpacingValue = container.style.resolvedLetterSpacing
    // Apply letter spacing. Use LetterSpacingSpan (paint.letterSpacing, EM units)
    // which adds tracking between glyphs; ScaleXSpan was wrong — it scales each
    // glyph's width and visibly distorts the text.
    if (letterSpacingValue != 0f) {
      spannable.setSpan(
        Spans.LetterSpacingSpan(letterSpacingValue), start, end, flags
      )
    }

    val lineHeight = container.style.resolvedLineHeight
    val lineType = container.style.resolvedLineHeightType

    // Resolve line-height to an absolute dip value (multiplier * font-size) and use
    // the idempotent FixedLineHeightSpan. RelativeLineHeightSpan multiplies the
    // already-modified metrics on each repeated chooseHeight() call -> exponential blowup.
    if (lineHeight > 0) {
      if (lineType == StyleState.SET) {
        spannable.setSpan(FixedLineHeightSpan(lineHeight), start, end, flags)
      } else {
        val fontSizeDip = container.style.resolvedFontSize.takeIf { fs -> fs > 0 }
          ?: Constants.DEFAULT_FONT_SIZE
        val absolute = lineHeight * fontSizeDip
        if (absolute > 0f) {
          spannable.setSpan(FixedLineHeightSpan(absolute), start, end, flags)
        }
      }
    } else {
      val fontSizeDip = (fontSize.takeIf { it > 0 } ?: Constants.DEFAULT_FONT_SIZE).toFloat()
      spannable.setSpan(TextNode.NormalLineHeightSpan(fontSizeDip, fontFace.resolvedTypeface), start, end, flags)
    }

    spannable.setSpan(AlignmentSpan.Standard(getLayoutAlignment()), start, end, flags)

    val shadows = style.resolvedTextShadow
    if (shadows.isNotEmpty()) {
      for (shadow in shadows) {
        if (shadow.blurRadius > 0) {
          spannable.setSpan(
            Spans.BlurredTextShadowSpan(
              shadow.offsetX,
              shadow.offsetY,
              shadow.blurRadius,
              shadow.color
            ), start, end, flags
          )
        } else {
          spannable.setSpan(
            Spans.TextShadowSpan(
              shadow.offsetX,
              shadow.offsetY,
              shadow.color
            ), start, end, flags
          )
        }
      }
    }
  }

  /** Out-of-flow boxes met in the built text, flattened elements' included: child views over it. */
  internal var outOfFlow: List<Node> = emptyList()
    private set

  /** A container added under a styled ancestor is told of no change: its paint still has the default font. */
  private fun syncInheritedFont() {
    val paint = (container as? TextView)?.paint ?: return
    val size = TypedValue.applyDimension(
      TypedValue.COMPLEX_UNIT_SP, style.resolvedFontSize, node.mason.displayMetrics(container as TextView)
    )
    val face = style.resolvedFontFace.resolvedTypeface ?: paint.typeface
    if (paint.textSize == size && paint.typeface === face) return
    paint.textSize = size
    paint.typeface = face
    style.invalidateInheritedTextCaches()
  }

  // When building attributed string, walk tree and apply current styles
  // [nested] builds a flattened child's piece, which the outer flow collapses as a whole.
  private fun buildAttributedString(nested: Boolean = false): SpannableStringBuilder {
    if (node.itemizesChildren) return SpannableStringBuilder()

    // Return cached version if valid
    if (cachedAttributedString != null && attributedStringVersion == segmentsInvalidateVersion &&
      cachedAttributedStringNested == nested
    ) {
      return cachedAttributedString!!
    }

    if (isBuilding) {
      return SpannableStringBuilder()
    }

    isBuilding = true
    syncInheritedFont()

    val composed = SpannableStringBuilder()
    var lifted: ArrayList<Node>? = null

    // Use try/finally so isBuilding is always cleared even when a child
    // span operation throws (e.g. a bad ViewSpan measurement).  Without
    // this guard the engine permanently returns empty strings after the
    // first exception, breaking all subsequent renders.
    try {
      for (child in node.children) {
        when {
          child.view is Br.FakeView -> {
            composed.append(createBRholder())
          }

          child is TextNode -> {
            child.appendAttributedTo(composed)
          }

          child.style.isValueInitialized && child.style.display == Display.None -> {}

          child.isOutOfFlowBox -> lifted = (lifted ?: ArrayList()).also { it.add(child) }

          child.view is TextContainer -> {
            val childTextContainer = child.view as TextContainer
            if (shouldFlattenTextContainer(childTextContainer)) {
              val nested = childTextContainer.engine.buildAttributedString(nested = true)
              val inner = childTextContainer.engine.outOfFlow
              if (inner.isNotEmpty()) lifted = (lifted ?: ArrayList()).also { it.addAll(inner) }
              val margins = inlineMargins(child)
              if (nested.isNotEmpty()) appendMargin(composed, margins.start)
              val start = composed.length
              composed.append(nested.toString())
              val end = composed.length
              applyTextViewStylesToSpan(composed, start, end, childTextContainer)
              // The child's own pieces go on after its style, so a span inside a span keeps its colour.
              TextUtils.copySpansFrom(nested, 0, nested.length, null, composed, start)
              if (end > start) {
                composed.setSpan(NodeSpan(child), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                appendMargin(composed, margins.end)
              }
            } else {
              val placeholder = createPlaceholder(child)
              // If the child is a block-level element, ensure it sits on its
              // own line by surrounding the placeholder with newlines. This
              // ensures StaticLayout places the block vertically as a separate
              // block instead of inline with surrounding text.
              val isBlock = child.style.display == Display.Block
              if (isBlock) {
                if (composed.isNotEmpty() && composed.last() != '\n') {
                  composed.append('\n')
                }
                composed.append(placeholder)
                if (composed.isEmpty() || composed.last() != '\n') {
                  composed.append('\n')
                }
              } else {
                composed.append(placeholder)
              }
            }
          }

          child.nativePtr != 0L && child.style.display != Display.None -> {
            val placeholder = createPlaceholder(child)
            val isBlock = child.style.display == Display.Block
            if (isBlock) {
              if (composed.isNotEmpty() && composed.last() != '\n') composed.append('\n')
              composed.append(placeholder)
              if (composed.isEmpty() || composed.last() != '\n') composed.append('\n')
            } else {
              composed.append(placeholder)
            }
          }
        }
      }
    } finally {
      isBuilding = false
      outOfFlow = lifted ?: emptyList()
    }

    // Text set as given (TextView.text) keeps its spaces.
    if (!nested && node.children.none { it is TextNode && it.verbatim != null }) collapseFlowSpaces(composed)

    // An inside list marker leads the item's text, so wrapped lines run under it.
    var content = composed
    if (!nested) {
      insideMarker = (container as? TextView)?.let { ListMarkers.insideMarker(it) } ?: ""
      if (insideMarker.isNotEmpty()) content = SpannableStringBuilder(insideMarker).append(composed)
    }

    // Wrap with Unicode bidi control characters when unicode-bidi requires
    // character-level overrides beyond what StaticLayout's text direction
    // heuristic provides.
    val bidi = style.resolvedUnicodeBidi.toInt()
    val isRTL = style.isRightToLeft

    val wrapped = when (bidi) {
      1 -> {
        // embed: LRE (U+202A) or RLE (U+202B) + PDF (U+202C)
        val result = SpannableStringBuilder()
        result.append(if (isRTL) "\u202B" else "\u202A")
        result.append(content)
        result.append("\u202C")
        result
      }

      2 -> {
        // bidi-override: LRO (U+202D) or RLO (U+202E) + PDF (U+202C)
        val result = SpannableStringBuilder()
        result.append(if (isRTL) "\u202E" else "\u202D")
        result.append(content)
        result.append("\u202C")
        result
      }

      3 -> {
        // isolate: LRI (U+2066) or RLI (U+2067) + PDI (U+2069)
        val result = SpannableStringBuilder()
        result.append(if (isRTL) "\u2067" else "\u2066")
        result.append(content)
        result.append("\u2069")
        result
      }

      4 -> {
        // isolate-override: LRI/RLI + LRO/RLO + content + PDF + PDI
        val result = SpannableStringBuilder()
        result.append(if (isRTL) "\u2067" else "\u2066")
        result.append(if (isRTL) "\u202E" else "\u202D")
        result.append(content)
        result.append("\u202C")
        result.append("\u2069")
        result
      }

      5 -> {
        // plaintext: FSI (U+2068) + PDI (U+2069)
        val result = SpannableStringBuilder()
        result.append("\u2068")
        result.append(content)
        result.append("\u2069")
        result
      }

      else -> content // 0 = normal, no wrapping needed
    }
    if (!nested) {
      val modes = spacingTrimModes(wrapped)
      // Text without full-width punctuation has nothing to trim.
      val punctuated = hasFullWidthPunctuation(wrapped)
      if (punctuated || modes != null) applySpacingTrim(wrapped, modes)
      if (isVerticalWritingMode) {
        applyUprightGlyphs(wrapped, style.resolvedTextOrientation.toInt(), style.resolvedTextCombineUpright.toInt())
      }
      lineEdgeTrimModes = modes
      trimsLineEdges = punctuated && trimsAtLineEdges(wrapped, modes)
    }

    // Cache the result
    cachedAttributedString = wrapped
    cachedAttributedStringNested = nested
    // mark cached string as up-to-date with the current invalidate version
    attributedStringVersion = segmentsInvalidateVersion

    return wrapped
  }

  /**
   * Collapses spaces across the pieces of one inline flow, as each text node only collapses its
   * own: a space after another space, or at the start of a line, is dropped.
   */
  private fun collapseFlowSpaces(text: android.text.Editable) {
    if (!collapsesFlowSpaces()) return
    var i = 0
    while (i < text.length) {
      var before = i - 1
      while (before >= 0 && text[before] == Constants.MARGIN_SPACER) before--
      if (text[i] == ' ' && (before < 0 || text[before] == ' ' || text[before] == '\n')) {
        text.delete(i, i + 1)
      } else {
        i++
      }
    }
  }

  // Only white-space modes that collapse spaces collapse them across a flow's text nodes.
  private fun collapsesFlowSpaces(): Boolean = !style.isValueInitialized || when (style.resolvedWhiteSpace) {
    Styles.WhiteSpace.Normal, Styles.WhiteSpace.NoWrap, Styles.WhiteSpace.PreLine -> true
    else -> false
  }

  /** The inline boxes in [text], each with where it was last drawn in layout coordinates. */
  internal fun forEachInlineBox(text: CharSequence, block: (Node, RectF?) -> Unit) {
    val spanned = text as? Spanned ?: return
    for (span in spanned.getSpans(0, spanned.length, ViewSpan::class.java)) {
      block(span.childNode, if (span.drawn) span.drawnRect else null)
    }
  }

  /** Each position's text-spacing-trim (the innermost element's value), or null when all are normal. */
  private fun spacingTrimModes(text: Spanned): ByteArray? {
    val elements = text.getSpans(0, text.length, NodeSpan::class.java)
    elements.sortBy { text.getSpanStart(it) - text.getSpanEnd(it) }
    return spacingTrimModes(
      text.length, style.resolvedTextSpacingTrim.toInt(),
      elements.map { Triple(it.node, text.getSpanStart(it), text.getSpanEnd(it)) }
    )
  }

  // The cached text's text-spacing-trim per position, and whether a soft line break may trim it.
  private var lineEdgeTrimModes: ByteArray? = null
  private var trimsLineEdges = false

  /** Marks the range a flattened element produced, so a tap on it can find it. */
  internal class NodeSpan(val node: Node)

  /**
   * The inline element under a point in [layout]'s coordinates: an inline box, else the innermost
   * flattened element whose text is under the point. Null over plain text or empty space.
   */
  internal fun inlineNodeAt(layout: Layout, x: Float, y: Float): Node? {
    val text = layout.text as? Spanned ?: return null
    for (span in text.getSpans(0, text.length, ViewSpan::class.java)) {
      if (span.drawn && span.drawnRect.contains(x, y)) return span.childNode
    }
    if (y < 0f || y >= layout.height) return null
    val line = layout.getLineForVertical(y.toInt())
    if (x < layout.getLineLeft(line) || x >= layout.getLineRight(line)) return null
    val lineStart = layout.getLineStart(line)
    var offset = layout.getOffsetForHorizontal(line, x)
    // The nearest boundary can sit after the character under the point.
    val h = layout.getPrimaryHorizontal(offset)
    val rtl = layout.getParagraphDirection(line) == Layout.DIR_RIGHT_TO_LEFT
    if (offset > lineStart && (if (rtl) x > h else x < h)) offset--
    if (offset >= layout.getLineEnd(line)) offset = layout.getLineEnd(line) - 1
    if (offset < lineStart) return null
    var best: NodeSpan? = null
    var bestLength = Int.MAX_VALUE
    for (span in text.getSpans(offset, offset + 1, NodeSpan::class.java)) {
      val start = text.getSpanStart(span)
      val end = text.getSpanEnd(span)
      if (offset < start || offset >= end) continue
      if (end - start < bestLength) {
        best = span
        bestLength = end - start
      }
    }
    return best?.node
  }

  /** The boxes of [target]'s part of [layout], with the line each is on. */
  internal fun inlineRects(layout: Layout, target: Node): List<Pair<Int, RectF>> {
    val text = layout.text as? Spanned ?: return emptyList()
    val span = text.getSpans(0, text.length, NodeSpan::class.java).firstOrNull { it.node === target } ?: return emptyList()
    return rangeRects(layout, text.getSpanStart(span), text.getSpanEnd(span))
  }

  internal fun rangeRects(layout: Layout, start: Int, end: Int): List<Pair<Int, RectF>> {
    if (end <= start) return emptyList()
    val path = android.graphics.Path()
    val rects = ArrayList<Pair<Int, RectF>>()
    for (line in layout.getLineForOffset(start)..layout.getLineForOffset(end - 1)) {
      val from = maxOf(start, layout.getLineStart(line))
      val to = minOf(end, layout.getLineVisibleEnd(line))
      if (from >= to) continue
      path.rewind()
      layout.getSelectionPath(from, to, path)
      val box = RectF()
      @Suppress("DEPRECATION")
      path.computeBounds(box, true)
      if (box.width() > 0f) rects.add(line to box)
    }
    return rects
  }

  /** An inline element exposed to accessibility, with its bounds in layout coordinates. */
  internal class InlineItem(val node: Node, val bounds: RectF, val label: CharSequence, val isButton: Boolean, val start: Int)

  internal fun hasInlineItems(layout: Layout): Boolean {
    val text = layout.text as? Spanned ?: return false
    return text.getSpans(0, text.length, NodeSpan::class.java).isNotEmpty()
  }

  /**
   * The clickable flattened elements (links, elements with click listeners) in [layout], in
   * reading order. A piece that wraps reports its first line's bounds. Inline boxes are real
   * child views and reach accessibility on their own.
   */
  internal fun inlineAccessibilityItems(layout: Layout): List<InlineItem> {
    val text = layout.text as? Spanned ?: return emptyList()
    val items = ArrayList<InlineItem>()
    for (span in text.getSpans(0, text.length, NodeSpan::class.java)) {
      val child = span.node
      val isLink = (child.view as? TextView)?.type == org.nativescript.mason.masonkit.enums.TextType.A
      if (!isLink && !child.mason.hasListener(child, "click")) continue
      val start = text.getSpanStart(span)
      val end = text.getSpanEnd(span)
      if (end <= start) continue
      val line = layout.getLineForOffset(start)
      val lineEnd = minOf(end, layout.getLineEnd(line))
      val x0 = layout.getPrimaryHorizontal(start)
      val x1 = if (lineEnd < end || lineEnd == layout.getLineEnd(line)) layout.getLineRight(line) else layout.getPrimaryHorizontal(lineEnd)
      val bounds = RectF(minOf(x0, x1), layout.getLineTop(line).toFloat(), maxOf(x0, x1), layout.getLineBottom(line).toFloat())
      items.add(InlineItem(child, bounds, text.subSequence(start, end).toString(), false, start))
    }
    items.sortBy { it.start }
    return items
  }

  /**
   * True when this text container has explicit fixed `Points` width and height, has no inline-box
   * children, and is not flattened inside a parent `TextContainer`.
   */
  internal fun hasFixedBoxSize(): Boolean {
    if (!style.isValueInitialized) return false
    val values = style.values
    return isFixedSizeTextBox(
      widthType = values.get(StyleKeys.WIDTH_TYPE),
      heightType = values.get(StyleKeys.HEIGHT_TYPE),
      hasParentTextHost = node.layoutParent?.textHost != null,
      hasInlineBoxChildren = hasInlineBoxChildren()
    )
  }

  private fun hasInlineBoxChildren(n: Node = node): Boolean {
    for (child in n.children) {
      if (child is TextNode) continue
      val childText = child.view as? TextContainer
      if (childText == null || !shouldFlattenTextContainer(childText)) return true
      if (hasInlineBoxChildren(child)) return true
    }
    return false
  }

  private fun resetTextCaches() {
    Node.bumpTextInvalidationEpoch()
    segmentsInvalidateVersion += 1
    clearPreparedText()
    cachedAttributedString = null
    (container as? TextView)?.clearCachedStaticLayouts()
    minMeasuredTextWidth = 0f
    minMeasuredTextHeight = 0f
    measuredTextWidth = 0f
    measuredTextHeight = 0f
    maxMeasuredTextWidth = 0f
    maxMeasuredTextHeight = 0f
    node.cachedWidth = 0f
    node.cachedHeight = 0f
  }

  /**
   * Paint-only invalidation for fixed-size text boxes: clears prepared text, spans, and cached
   * StaticLayouts so the next draw renders the updated text cleanly without dirtying ancestors
   * or triggering a full root relayout.
   */
  internal fun invalidateFixedBoxText(redraw: Boolean = true) {
    resetTextCaches()
    if (redraw) {
      (node.view as? View)?.invalidate()
    }
  }

  internal fun invalidateInlineSegments(
    markDirty: Boolean = true,
    requestLayout: Boolean = true,
    redraw: Boolean = true,
    allowFixedBoxFastPath: Boolean = true
  ) {
    if (allowFixedBoxFastPath && hasFixedBoxSize()) {
      invalidateFixedBoxText(redraw = redraw)
      return
    }
    resetTextCaches()

    // A flattened child's changes must rebuild its container. Use the layout
    // parent, since an inline run's anonymous container holds its elements.
    val parent = node.layoutParent
    val parentText = parent?.textHost
    if (allowFixedBoxFastPath && parentText != null &&
      parentText.engine.hasFixedBoxSize() &&
      parentText.engine.shouldFlattenTextContainer(container)
    ) {
      parentText.engine.invalidateFixedBoxText(redraw = redraw)
      return
    }

    staleMeasures[this] = true
    if (markDirty) {
      node.dirty()
    }

    if (parentText != null) {
      parentText.engine.invalidateInlineSegments(requestLayout = requestLayout, redraw = requestLayout)
    } else {
      parent?.dirty()
      parent?.computeCacheDirty = true
      if (requestLayout) {
        (parent?.view as? View)?.invalidate()
      }
    }

    when (node.view) {
      is Element -> {
        (node.view as Element).apply {
          val root = node.getRootNode() ?: this.node
          root.computeCacheDirty = true
          if (redraw) view.invalidate()
          if (requestLayout) invalidateLayout()
        }
      }

      is View -> {
        findAncestorElement(node)?.let { element ->
          val root = element.node.getRootNode() ?: element.node
          root.computeCacheDirty = true
          root.dirty()
        }
        val view = node.view as View
        if (redraw) view.invalidate()
        if (requestLayout) view.requestLayout()
      }

      else -> {}
    }
  }

  /**
   * Find the nearest ancestor Element in the node tree.
   * This is needed to trigger native layout recomputation when text changes
   * in a View that is not itself an Element.
   */
  internal fun findAncestorElement(node: Node): Element? {
    var current = node.parent
    while (current != null) {
      if (current.view is Element) {
        return current.view as Element
      }
      current = current.parent
    }
    return null
  }

  // Block flow and a stretching flex column size a box at its container's width. When that holds
  // from the text up to the root (or a fixed width), taffy never asks the text for min- or
  // max-content, so warming those would be wasted.
  internal fun widthFromParent(): Boolean {
    var child = node
    var isText = true
    for (depth in 0 until 64) {
      val s = child.style
      if (!s.isValueInitialized) return false
      if (s.size.width is Dimension.Points) return true
      if (s.position == Position.Absolute || s.position == Position.Fixed) return false
      if (s.float != org.nativescript.mason.masonkit.enums.Float.None) return false
      val parent = child.layoutParent ?: child.parent ?: return true
      val ps = parent.style
      if (!ps.isValueInitialized) return false
      val stretched = when (ps.display) {
        // In block flow an inline text joins an inline run; a flex item is blockified.
        Display.Block, Display.ListItem -> !(isText && NodeUtils.isInlineLike(child))
        Display.Flex -> (ps.flexDirection == FlexDirection.Column || ps.flexDirection == FlexDirection.ColumnReverse) &&
          when (s.alignSelf) {
            AlignSelf.Stretch -> true
            AlignSelf.Normal -> ps.alignItems == AlignItems.Stretch || ps.alignItems == AlignItems.Normal
            else -> false
          }
        else -> false
      }
      if (!stretched) return false
      child = parent
      isText = false
    }
    return false
  }

  private fun warmable(): Boolean {
    if (textStyleFlushPending || style.fontDirty) return false
    for (child in node.children) if (child !is TextNode) return false
    // Floats are placed when the layout pass starts, after warming.
    if (hasFloatBeside()) return false
    val parentFloat = try {
      node.parent?.style?.float
    } catch (_: Throwable) {
      null
    }
    return parentFloat == null || parentFloat == org.nativescript.mason.masonkit.enums.Float.None
  }

  companion object {
    // text-justify: none keeps justified text ragged; inter-character needs API 35.
    @JvmStatic
    internal fun justificationMode(
      align: TextAlign,
      justify: Styles.TextJustify,
      sdk: Int = Build.VERSION.SDK_INT
    ): Int {
      if (sdk < Build.VERSION_CODES.O || align != TextAlign.Justify) return Layout.JUSTIFICATION_MODE_NONE
      return when (justify) {
        Styles.TextJustify.None -> Layout.JUSTIFICATION_MODE_NONE
        Styles.TextJustify.InterCharacter, Styles.TextJustify.Distribute ->
          if (sdk >= Build.VERSION_CODES.VANILLA_ICE_CREAM) Layout.JUSTIFICATION_MODE_INTER_CHARACTER
          else Layout.JUSTIFICATION_MODE_INTER_WORD
        else -> Layout.JUSTIFICATION_MODE_INTER_WORD
      }
    }

    private val oneLineLayoutsGetFallbackExtents: Boolean
      get() = Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE

    // Every entry is keyed by text version, so a text view only ever needs a few live constraints.
    private const val MEASURE_CACHE_SIZE = 8

    private class RunMetrics(
      val ascent: Int,
      val descent: Int,
      val floatHeight: Float,
      val minLineHeight: Float,
      val asciiInPrimaryFont: Boolean,
    )

    private data class RunMetricsKey(val typeface: Typeface?, val size: Float, val variations: String?)

    private const val RUN_METRICS_CACHE_SIZE = 16

    private val runMetricsCache by lazy(LazyThreadSafetyMode.NONE) {
      object : LinkedHashMap<RunMetricsKey, RunMetrics>(RUN_METRICS_CACHE_SIZE, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<RunMetricsKey, RunMetrics>) =
          size > RUN_METRICS_CACHE_SIZE
      }
    }
    private val scratchFontMetricsInt by lazy(LazyThreadSafetyMode.NONE) { Paint.FontMetricsInt() }
    private val scratchFontMetrics by lazy(LazyThreadSafetyMode.NONE) { Paint.FontMetrics() }
    private val PRINTABLE_ASCII by lazy(LazyThreadSafetyMode.NONE) { String(CharArray(95) { (' '.code + it).toChar() }) }

    private class LastMetrics {
      var key: RunMetricsKey? = null
      lateinit var metrics: RunMetrics
    }

    // Most texts draw with another size than their view's own paint, so each keeps its last metrics.
    private val lastRunMetrics by lazy(LazyThreadSafetyMode.NONE) { LastMetrics() }
    private val lastViewMetrics by lazy(LazyThreadSafetyMode.NONE) { LastMetrics() }

    private fun runMetrics(paint: TextPaint, last: LastMetrics): RunMetrics {
      last.key?.let { key ->
        if (key.typeface === paint.typeface && key.size == paint.textSize && key.variations == paint.fontVariationSettings) {
          return last.metrics
        }
      }
      val key = RunMetricsKey(paint.typeface, paint.textSize, paint.fontVariationSettings)
      return runMetricsCache.getOrPut(key) {
        val fmi = scratchFontMetricsInt
        paint.getFontMetricsInt(fmi)
        val ascent = fmi.ascent
        val descent = fmi.descent
        val fm = scratchFontMetrics
        paint.getFontMetrics(fm)
        paint.getFontMetricsInt(PRINTABLE_ASCII, 0, PRINTABLE_ASCII.length, 0, PRINTABLE_ASCII.length, false, fmi)
        RunMetrics(
          ascent, descent,
          floatHeight = fm.descent - fm.ascent,
          minLineHeight = -fm.ascent + fm.descent + fm.leading,
          asciiInPrimaryFont = fmi.ascent == ascent && fmi.descent == descent,
        )
      }.also {
        last.key = key
        last.metrics = it
      }
    }

    private var lastLocale: java.util.Locale? = null
    private var lastIcuLocale = ""

    private fun icuLocale(locale: java.util.Locale): String {
      if (locale != lastLocale) {
        lastLocale = locale
        lastIcuLocale = android.icu.util.ULocale.forLocale(locale).name
      }
      return lastIcuLocale
    }

    private val staleMeasures = java.util.WeakHashMap<TextEngine, Boolean>()

    private var warming = false

    private const val KNOWN_NONE = -3f

    // Prepared texts invalidated during a compute, which writes no Rust node data.
    private var deferredClears: java.util.WeakHashMap<TextEngine, Boolean>? = null

    internal fun runDeferredClears() {
      val engines = deferredClears ?: return
      deferredClears = null
      for (engine in engines.keys.toMutableList()) engine.clearPreparedText()
    }

    // Texts Rust measures. The rechecks that would drop them do nothing while prepared text is off.
    private val preparedEngines by lazy(LazyThreadSafetyMode.NONE) { java.util.WeakHashMap<TextEngine, Boolean>() }

    internal fun dropPreparedTexts() {
      // toList() calls next() unchecked when size() is 1, and the GC can clear that key first.
      for (engine in preparedEngines.keys.toMutableList()) engine.invalidateInlineSegments()
    }

    // A cleared tree's nodes are gone, and touching one aborts the process.
    internal fun forgetPreparedTexts(mason: Mason) {
      preparedEngines.keys.removeAll { it.node.mason === mason }
    }

    private fun recheckTextOf(node: Node) {
      (node.view as? TextView)?.engine?.recheckPreparedText()
    }

    // Hidden texts read as unqualified; showing the node changes its display, which rechecks them.
    private fun recheckTexts(node: Node, children: Boolean) {
      if ((!children && node.view !is TextView) || node.style.display == Display.None) return
      recheckTextOf(node)
      if (!children) return
      for (child in node.children) {
        recheckTextOf(child)
        if (child.isAnonymous) for (member in child.children) recheckTextOf(member)
      }
    }

    private fun recheckChildTexts(parent: Node) {
      if (parent.everParentOfCheckedText) recheckTexts(parent, children = true)
    }

    internal fun recheckPreparedTextAround(node: Node, floatChanged: Boolean) {
      if (!PreparedText.enabled) return
      recheckTexts(node, children = node.everParentOfCheckedText)
      if (floatChanged) node.parent?.let(::recheckChildTexts)
    }

    internal fun recheckPreparedTextOnAttach(parent: Node, child: Node) {
      if (!PreparedText.enabled) return
      recheckTexts(child, children = false)
      if (child.isFloated) recheckChildTexts(parent)
    }

    internal fun recheckPreparedTextOnDetach(parent: Node, child: Node) {
      if (PreparedText.enabled && child.isFloated) recheckChildTexts(parent)
    }

    private fun drainStaleForRoot(forRoot: Node, out: ArrayList<TextEngine>) {
      val iter = staleMeasures.keys.iterator()
      while (iter.hasNext()) {
        val engine = iter.next()
        if ((engine.node.getRootNode() ?: engine.node) === forRoot) {
          iter.remove()
          out.add(engine)
        }
      }
    }

    @JvmStatic
    internal fun warmMeasures(forRoot: Node) {
      flushPendingTextStyles(forRoot)
      Style.flushPendingMetrics(forRoot)
      if (staleMeasures.isEmpty()) return
      // Single pass over staleMeasures: collect and remove entries belonging to this root.
      val stale = ArrayList<TextEngine>()
      drainStaleForRoot(forRoot, stale)
      if (stale.isEmpty()) return
      // Off-main-thread builds can still carry a pending style flush; only re-drain if one ran.
      var anyFlushed = false
      for (i in 0 until stale.size) {
        val engine = stale[i]
        if (engine.textStyleFlushPending) {
          engine.flushTextStyleIfNeeded(quiet = true)
          anyFlushed = true
        }
      }
      if (anyFlushed && staleMeasures.isNotEmpty()) {
        drainStaleForRoot(forRoot, stale)
      }
      var batch: ArrayList<TextEngine>? = null
      for (i in 0 until stale.size) {
        val engine = stale[i]
        if (engine.container is TextView && !engine.prepareIfQualified() && engine.warmable()) {
          (batch ?: ArrayList<TextEngine>().also { batch = it }).add(engine)
        }
      }
      val toWarm = batch ?: return
      warming = true
      try {
        for (engine in toWarm) {
          val paint = (engine.container as TextView).paint
          if (!engine.widthFromParent()) {
            engine.measure(paint, KNOWN_NONE, KNOWN_NONE, -1f, -2f)
            engine.measure(paint, KNOWN_NONE, KNOWN_NONE, -2f, -2f)
          }
          if (!engine.lastDefiniteAvailableWidth.isNaN()) {
            engine.measure(
              paint, engine.lastDefiniteKnownWidth, engine.lastDefiniteKnownHeight,
              engine.lastDefiniteAvailableWidth, engine.lastDefiniteAvailableHeight
            )
          }
        }
      } finally {
        warming = false
      }
    }

    // Flags that affect text measurement/layout (require full inline-segment recompute).
    @JvmStatic
    internal fun hasTextLayoutFlags(low: Long, high: Long): Boolean {
      return (
        StateKeys.hasFlag(low, high, StateKeys.FONT_SIZE) ||
          StateKeys.hasFlag(low, high, StateKeys.FONT_WEIGHT) ||
          StateKeys.hasFlag(low, high, StateKeys.FONT_STYLE) ||
          StateKeys.hasFlag(low, high, StateKeys.FONT_FAMILY) ||
          StateKeys.hasFlag(low, high, StateKeys.FONT_VARIANT_NUMERIC) ||
          StateKeys.hasFlag(low, high, StateKeys.TEXT_WRAP) ||
          StateKeys.hasFlag(low, high, StateKeys.WHITE_SPACE) ||
          StateKeys.hasFlag(low, high, StateKeys.TEXT_TRANSFORM) ||
          StateKeys.hasFlag(low, high, StateKeys.LETTER_SPACING) ||
          StateKeys.hasFlag(low, high, StateKeys.TEXT_JUSTIFY) ||
          StateKeys.hasFlag(low, high, StateKeys.LINE_HEIGHT) ||
          StateKeys.hasFlag(low, high, StateKeys.TEXT_ALIGN) ||
          StateKeys.hasFlag(low, high, StateKeys.TEXT_OVERFLOW) ||
          StateKeys.hasFlag(low, high, StateKeys.WORD_SPACING) ||
          StateKeys.hasFlag(low, high, StateKeys.DIRECTION) ||
          StateKeys.hasFlag(low, high, StateKeys.WRITING_MODE) ||
          StateKeys.hasFlag(low, high, StateKeys.TEXT_ORIENTATION) ||
          StateKeys.hasFlag(low, high, StateKeys.TEXT_COMBINE_UPRIGHT) ||
          StateKeys.hasFlag(low, high, StateKeys.TEXT_SPACING_TRIM) ||
          StateKeys.hasFlag(low, high, StateKeys.UNICODE_BIDI) ||
          StateKeys.hasFlag(low, high, StateKeys.HYPHENS) ||
          StateKeys.hasFlag(low, high, StateKeys.FONT_STRETCH) ||
          StateKeys.hasFlag(low, high, StateKeys.TEXT_INDENT) ||
          StateKeys.hasFlag(low, high, StateKeys.LINE_CLAMP) ||
          StateKeys.hasFlag(low, high, StateKeys.LIST_STYLE_POSITION) ||
          StateKeys.hasFlag(low, high, StateKeys.LIST_STYLE_TYPE)
        )
    }

    // Flags that only affect visual appearance (color, decoration, shadow).
    // These require span rebuilds but NOT a layout recompute.
    @JvmStatic
    internal fun hasTextVisualFlags(low: Long, high: Long): Boolean {
      return (
        StateKeys.hasFlag(low, high, StateKeys.FONT_COLOR) ||
          StateKeys.hasFlag(low, high, StateKeys.DECORATION_LINE) ||
          StateKeys.hasFlag(low, high, StateKeys.DECORATION_COLOR) ||
          StateKeys.hasFlag(low, high, StateKeys.DECORATION_STYLE) ||
          StateKeys.hasFlag(low, high, StateKeys.DECORATION_THICKNESS) ||
          StateKeys.hasFlag(low, high, StateKeys.BACKGROUND_COLOR) ||
          StateKeys.hasFlag(low, high, StateKeys.TEXT_SHADOWS)
        )
    }

    @JvmStatic
    internal fun hasAnyTextFlags(low: Long, high: Long): Boolean {
      return hasTextLayoutFlags(low, high) || hasTextVisualFlags(low, high)
    }

    private val pendingTextStyleFlush = HashSet<TextEngine>()
    private var textStyleFlushPosted = false

    internal fun registerPendingTextStyle(engine: TextEngine) {
      // The batch is flushed on the main thread. Text built on another thread is flushed
      // when it is measured or drawn instead, so the batch is never shared across threads.
      if (android.os.Looper.myLooper() !== android.os.Looper.getMainLooper()) return
      pendingTextStyleFlush.add(engine)
      if (!textStyleFlushPosted) {
        textStyleFlushPosted = true
        android.os.Handler(android.os.Looper.getMainLooper()).post {
          textStyleFlushPosted = false
          flushPendingTextStyles()
        }
      }
    }

    @JvmStatic
    @JvmOverloads
    internal fun flushPendingTextStyles(forRoot: Node? = null) {
      if (pendingTextStyleFlush.isEmpty()) return
      val pending = pendingTextStyleFlush.toTypedArray()
      pendingTextStyleFlush.clear()
      TextDefaultAttributes.batch {
        for (engine in pending) {
          val quiet = forRoot != null && (engine.node.getRootNode() ?: engine.node) === forRoot
          engine.flushTextStyleIfNeeded(quiet = quiet)
        }
      }
    }
  }
}

private class PackedSegments(val floats: FloatArray, val longs: LongArray, val kinds: IntArray)
