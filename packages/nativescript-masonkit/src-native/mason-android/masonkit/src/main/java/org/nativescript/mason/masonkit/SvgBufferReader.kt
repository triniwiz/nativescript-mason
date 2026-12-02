package org.nativescript.mason.masonkit

import java.nio.ByteBuffer
import java.nio.ByteOrder

private const val PATH_MOVE = 0
private const val PATH_LINE = 1
private const val PATH_CUBIC = 2
private const val PATH_QUAD = 3
private const val PATH_CLOSE = 4

private val LINE_CAPS = arrayOf(SvgLineCap.BUTT, SvgLineCap.ROUND, SvgLineCap.SQUARE)
private val LINE_JOINS = arrayOf(SvgLineJoin.MITER, SvgLineJoin.ROUND, SvgLineJoin.BEVEL)
private val SPREADS = arrayOf(SvgSpread.PAD, SvgSpread.REFLECT, SvgSpread.REPEAT)

/** Reads a mason-core SVG buffer (svg-buffer.schema) into an [SvgDocument]. */
internal class SvgBufferReader(source: ByteBuffer, length: Int) {
  private val b: ByteBuffer = source.duplicate().order(ByteOrder.LITTLE_ENDIAN).apply {
    limit(length)
    position(SvgBuffer.Header.STRIDE)
  }

  fun document(): SvgDocument {
    val viewBox = if (b.get(SvgBuffer.Header.HAS_VIEWBOX).toInt() != 0) floatArrayOf(
      b.getFloat(SvgBuffer.Header.VIEWBOX_X), b.getFloat(SvgBuffer.Header.VIEWBOX_Y),
      b.getFloat(SvgBuffer.Header.VIEWBOX_WIDTH), b.getFloat(SvgBuffer.Header.VIEWBOX_HEIGHT)
    ) else null
    val alignX = align(b.get(SvgBuffer.Header.ALIGN_X).toInt())
    val alignY = align(b.get(SvgBuffer.Header.ALIGN_Y).toInt())
    return SvgDocument(
      b.getFloat(SvgBuffer.Header.WIDTH), b.getFloat(SvgBuffer.Header.HEIGHT), viewBox, alignX, alignY,
      b.get(SvgBuffer.Header.SLICE).toInt() != 0, ops(), b.get(SvgBuffer.Header.USES_CURRENT_COLOR).toInt() != 0
    )
  }

  private fun align(v: Int): Int? = if (v == SvgBuffer.Align.NONE) null else v

  private fun flag() = b.get().toInt() != 0

  private fun ops(): List<SvgOp> {
    val count = b.int
    val out = ArrayList<SvgOp>(count)
    repeat(count) {
      out += when (val op = b.get().toInt()) {
        SvgBuffer.Op.SHAPE -> SvgOp.Shape(shape())
        SvgBuffer.Op.BEGIN_GROUP -> SvgOp.BeginGroup(b.float)
        SvgBuffer.Op.END_GROUP -> SvgOp.EndGroup
        SvgBuffer.Op.BEGIN_CLIP -> SvgOp.BeginClip(clip())
        SvgBuffer.Op.END_CLIP -> SvgOp.EndClip
        SvgBuffer.Op.IMAGE -> SvgOp.Image(image())
        SvgBuffer.Op.MASKED -> {
          val maskOps = ops()
          val region = clip()
          val luminance = flag()
          SvgOp.Masked(SvgMask(maskOps, region, luminance), ops())
        }
        else -> error("unknown SVG op $op")
      }
    }
    return out
  }

  private fun shape(): SvgShape {
    val commands = path()
    val transform = affine()
    val fill = paint()
    val fillOpacity = b.float
    val evenOdd = flag()
    val stroke = paint()
    val strokeOpacity = b.float
    val strokeWidth = b.float
    val cap = LINE_CAPS[b.get().toInt()]
    val join = LINE_JOINS[b.get().toInt()]
    val miter = b.float
    val dashCount = b.int
    val dashes = if (dashCount == 0) null else FloatArray(dashCount) { b.float }
    return SvgShape(
      commands, transform, fill, fillOpacity, evenOdd, stroke, strokeOpacity, strokeWidth, cap, join, miter, dashes, b.float
    )
  }

  private fun path(): List<SvgPathCommand> {
    var left = b.int
    val out = ArrayList<SvgPathCommand>(left / 3)
    while (left > 0) {
      left--
      out += when (b.float.toInt()) {
        PATH_MOVE -> { left -= 2; SvgPathCommand.MoveTo(b.float, b.float) }
        PATH_LINE -> { left -= 2; SvgPathCommand.LineTo(b.float, b.float) }
        PATH_CUBIC -> { left -= 6; SvgPathCommand.CubicTo(b.float, b.float, b.float, b.float, b.float, b.float) }
        PATH_QUAD -> { left -= 4; SvgPathCommand.QuadTo(b.float, b.float, b.float, b.float) }
        PATH_CLOSE -> SvgPathCommand.Close
        else -> error("unknown path tag")
      }
    }
    return out
  }

  private fun affine() = FloatArray(6) { b.float }

  private fun clip(): SvgClip {
    val count = b.int
    return SvgClip(List(count) {
      val commands = path()
      val transform = affine()
      SvgClipPath(commands, transform, flag())
    })
  }

  private fun paint(): SvgPaint = when (b.get().toInt()) {
    SvgBuffer.Paint.NONE -> SvgPaint.None
    SvgBuffer.Paint.CURRENT_COLOR -> SvgPaint.CurrentColor
    SvgBuffer.Paint.COLOR -> SvgPaint.Color(b.int)
    SvgBuffer.Paint.GRADIENT -> SvgPaint.Gradient(gradient())
    SvgBuffer.Paint.PATTERN -> {
      val width = b.float
      val height = b.float
      val transform = affine()
      SvgPaint.Pattern(SvgPattern(width, height, transform, ops()))
    }
    else -> error("unknown SVG paint")
  }

  private fun gradient(): SvgGradient {
    val radial = flag()
    val x1 = b.float
    val y1 = b.float
    val x2 = b.float
    val y2 = b.float
    val cx = b.float
    val cy = b.float
    val r = b.float
    val fx = b.float
    val fy = b.float
    val spread = SPREADS[b.get().toInt()]
    val transform = affine()
    val stops = List(b.int) { SvgGradientStop(b.float, b.int, flag()) }
    return SvgGradient(radial, x1, y1, x2, y2, cx, cy, r, fx, fy, stops, spread, transform)
  }

  private fun image(): SvgImage {
    val href = string()
    val x = b.float
    val y = b.float
    val width = b.float.takeUnless { it.isNaN() }
    val height = b.float.takeUnless { it.isNaN() }
    val alignX = align(b.get().toInt())
    val alignY = align(b.get().toInt())
    val slice = flag()
    return SvgImage(href, x, y, width, height, alignX, alignY, slice, affine(), b.float)
  }

  private fun string(): String {
    val length = b.int
    val bytes = ByteArray(length)
    b.get(bytes)
    return String(bytes, Charsets.UTF_8)
  }
}

/** mason-core's SVG parser; `<text>` is shaped through [SvgCoreShaper]. */
internal object SvgCore {
  init {
    NativeHelpers.initLib()
  }

  @JvmStatic
  external fun nativeParse(svg: String, out: ByteBuffer): Int

  @JvmStatic
  external fun nativeTake(out: ByteBuffer): Int

  /** Parses [svg]; null when it isn't a usable SVG document. */
  fun parse(svg: String): SvgDocument? {
    var buffer = ParseScratch.local.get() ?: ParseScratch.allocate(ParseScratch.INITIAL)
    var length = nativeParse(svg, buffer)
    if (length < 0) return null
    if (length > buffer.capacity()) {
      buffer = ParseScratch.allocate(Integer.highestOneBit(length) shl 1)
      length = nativeTake(buffer)
      if (length < 0) return null
    }
    return SvgBufferReader(buffer, length).document()
  }
}
