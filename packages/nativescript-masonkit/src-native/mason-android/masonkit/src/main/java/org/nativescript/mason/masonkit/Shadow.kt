package org.nativescript.mason.masonkit

import java.nio.ByteBuffer
import java.nio.ByteOrder

private val SHADOW_UNITS = arrayOf("px", "%", "em", "rem", "vw", "vh", "vmin", "vmax", "dppx")

class Shadow {
  data class TextShadow(
    val offsetX: Float,
    val offsetY: Float,
    val blurRadius: Float,
    val color: Int
  )

  data class BoxShadow(
    val offsetX: Float,
    val offsetY: Float,
    val blurRadius: Float,
    val spreadRadius: Float,
    val color: Int,
    val inset: Boolean
  )

  companion object {
    /** Shadows in device px; [text] parses `text-shadow`. An invalid value is no shadows. */
    private inline fun <T> decode(style: Style, value: String, text: Boolean, make: (ByteBuffer, Int, (Int, Int) -> Float, Int) -> T): List<T> {
      if (value.isBlank()) return emptyList()
      val bytes = Style.nativeParseShadows(value, text) ?: return emptyList()
      val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
      val s = ShadowBuffer.Shadow
      val em = style.resolvedFontSize
      val scale = Mason.shared.scale
      return List(b.getInt(ShadowBuffer.Header.COUNT)) { i ->
        val r = ShadowBuffer.Header.STRIDE + i * s.STRIDE
        val px = { unitAt: Int, valueAt: Int ->
          val unit = b.get(r + unitAt).toInt() and 0xFF
          val v = b.getFloat(r + valueAt)
          if (unit == BackgroundBuffer.Unit.DPPX) v else cssPxForUnit(v, SHADOW_UNITS.getOrNull(unit), em) * scale
        }
        val flags = b.get(r + s.FLAGS).toInt()
        val color = if (flags and ShadowBuffer.Flag.CURRENT_COLOR != 0) style.resolvedColor else b.getInt(r + s.ARGB)
        make(b, r, px, color)
      }
    }

    fun parseTextShadow(style: Style, value: String): List<TextShadow> =
      decode(style, value, true) { _, _, px, color ->
        val s = ShadowBuffer.Shadow
        TextShadow(px(s.X_UNIT, s.X), px(s.Y_UNIT, s.Y), px(s.BLUR_UNIT, s.BLUR), color)
      }

    /** CSS `box-shadow`: `inset? <x> <y> <blur>? <spread>? <color>?`, comma separated. */
    fun parseBoxShadow(style: Style, value: String): List<BoxShadow> =
      decode(style, value, false) { b, r, px, color ->
        val s = ShadowBuffer.Shadow
        BoxShadow(
          px(s.X_UNIT, s.X), px(s.Y_UNIT, s.Y), px(s.BLUR_UNIT, s.BLUR), px(s.SPREAD_UNIT, s.SPREAD), color,
          b.get(r + s.FLAGS).toInt() and ShadowBuffer.Flag.INSET != 0,
        )
      }
  }
}
