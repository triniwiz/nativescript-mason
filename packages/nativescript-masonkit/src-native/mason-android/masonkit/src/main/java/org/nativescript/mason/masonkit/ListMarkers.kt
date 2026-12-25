package org.nativescript.mason.masonkit

import android.graphics.Canvas
import android.graphics.Paint
import android.view.ViewGroup
import org.nativescript.mason.masonkit.enums.ListStylePosition
import org.nativescript.mason.masonkit.enums.ListStyleType
import org.nativescript.mason.masonkit.enums.TextType
import kotlin.math.max

/**
 * Draws `<li>` markers for a plain container.
 *
 * This is a purely draw-time mechanism with no Taffy-side bookkeeping: it scans
 * the container's own children for ones flavoured `TextType.Li` and paints a
 * bullet/circle/square/number relative to each child's resolved position, inside
 * whatever space the container's `padding-inline-start` already reserved.
 *
 * Shared by [View] and [Scroll] because `<ul>`/`<ol>` are ordinary block
 * containers — with `Div extends Scroll`, a list is a Scroll too, and a marker
 * mechanism living only in View would silently drop every bullet.
 */
internal object ListMarkers {
  @JvmStatic
  private external fun nativeText(type: Int, index: Int): String?

  /** The text of item [index]'s numbered marker, or "" for a type drawn as a shape. */
  fun text(type: Byte, index: Int): String = when {
    type == ListStyleType.Decimal.value -> "$index."
    type > ListStyleType.Decimal.value -> nativeText(type.toInt(), index) ?: ""
    else -> ""
  }

  fun draw(container: ViewGroup, containerStyle: Style, canvas: Canvas) {
    var liIndex = 0
    for (i in 0 until container.childCount) {
      val child = container.getChildAt(i) as? TextView ?: continue
      if (child.type != TextType.Li) continue
      val position = liIndex++
      // An inside marker is text in the item; rebuild it when the list, type or index changed.
      val marker = insideMarker(child)
      if (marker != child.engine.insideMarker) {
        child.engine.insideMarker = marker
        child.post { child.engine.invalidateInlineSegments() }
      }
      if (isInside(containerStyle, child)) continue
      drawMarker(canvas, containerStyle, child, position)
    }
  }

  // The item's own list-style-position wins over the list's.
  private fun isInside(containerStyle: Style, child: TextView): Boolean {
    for (style in arrayOf(child.style, containerStyle)) {
      if (style.isValueInitialized && style.values.get(StyleKeys.LIST_STYLE_POSITION_STATE) != StyleState.INHERIT) {
        return style.values.get(StyleKeys.LIST_STYLE_POSITION) == ListStylePosition.Inside.value
      }
    }
    return false
  }

  /** Leading text for [item]'s `inside` marker, drawn in its own font, or "" when it has none. */
  fun insideMarker(item: TextView): String {
    if (item.type != TextType.Li) return Details.marker(item)
    val list = item.node.parent ?: return ""
    if (!isInside(list.style, item)) return ""
    var index = 1
    for (child in list.children) {
      val view = child.view as? TextView ?: continue
      if (view === item) break
      if (view.type == TextType.Li) index++
    }
    return when (val type = resolveListStyleType(list.style, item)) {
      ListStyleType.Disc.value, ListStyleType.Custom.value -> "\u2022 "
      ListStyleType.Circle.value -> "\u25E6 "
      ListStyleType.Square.value -> "\u25AA "
      ListStyleType.None.value -> ""
      else -> "${text(type, index)} "
    }
  }

  // The item's own list-style-type wins over the list's.
  private fun resolveListStyleType(containerStyle: Style, child: TextView): Byte {
    for (style in arrayOf(child.style, containerStyle)) {
      if (style.isValueInitialized && style.values.get(StyleKeys.LIST_STYLE_TYPE_STATE) != StyleState.INHERIT) {
        return style.values.get(StyleKeys.LIST_STYLE_TYPE)
      }
    }
    // UA lists default to disc; preflight resets them to none.
    return if (containerStyle.node.mason.preflight) ListStyleType.None.value else ListStyleType.Disc.value
  }

  private fun drawMarker(canvas: Canvas, containerStyle: Style, child: TextView, position: Int) {
    val listTypeByte = resolveListStyleType(containerStyle, child)
    if (listTypeByte == ListStyleType.None.value) return

    val basePaint = child.style.paint
    val markerPaint = Paint(basePaint).apply {
      color = child.style.resolvedColor
      style = Paint.Style.FILL
      strokeWidth = 0f
    }

    val fm = basePaint.fontMetrics
    val markerSize = basePaint.textSize * 0.35f
    val gap = basePaint.textSize * 0.5f

    // Centre the marker on the first line's box midpoint (text sits centred in
    // the line-height box) — not the bare font baseline, which drifts off-line.
    val fontLineHeight = fm.descent - fm.ascent
    val lhVal = child.style.resolvedLineHeight
    val lhType = child.style.resolvedLineHeightType
    val lineBox = when {
      lhType == StyleState.SET -> max(lhVal * basePaint.density, fontLineHeight)
      lhVal > 0f -> max(lhVal * basePaint.textSize, fontLineHeight)
      else -> fontLineHeight
    }
    val cy = child.top.toFloat() + lineBox / 2f
    // Baseline of the first line derived from the centred line box (fm.ascent is
    // negative, fm.descent positive on Android).
    val baselineY = cy - (fm.ascent + fm.descent) / 2f

    // The marker sits a gap before the item's start edge.
    val rtl = child.style.isRightToLeft
    val markerRight = if (rtl) child.right + gap + markerSize else child.left - gap

    when (listTypeByte) {
      ListStyleType.Disc.value -> {
        val r = markerSize / 2f
        canvas.drawCircle(markerRight - r, cy, r, markerPaint)
      }

      ListStyleType.Circle.value -> {
        val r = markerSize / 2f
        markerPaint.style = Paint.Style.STROKE
        markerPaint.strokeWidth = max(1f, basePaint.textSize * 0.08f)
        canvas.drawCircle(markerRight - r, cy, r, markerPaint)
      }

      ListStyleType.Square.value -> {
        val half = markerSize / 2f
        val cx = markerRight - half
        canvas.drawRect(cx - half, cy - half, cx + half, cy + half, markerPaint)
      }

      else -> {
        val text = text(listTypeByte, position + 1).ifEmpty { "•" }
        val x = if (rtl) child.right + gap else markerRight - basePaint.measureText(text)
        canvas.drawTextRun(text, 0, text.length, 0, text.length, x, baselineY, rtl, markerPaint)
      }
    }
  }
}
