package org.nativescript.mason.masonkit

import kotlin.math.max
import kotlin.math.min

/*
 * The SVG document model Background.kt draws; mason-core parses documents into it (SvgCore).
 */

/** One absolute path segment. Arcs, H/V, S and T are already normalised away. */
sealed class SvgPathCommand {
  data class MoveTo(val x: Float, val y: Float) : SvgPathCommand()
  data class LineTo(val x: Float, val y: Float) : SvgPathCommand()
  data class CubicTo(
    val x1: Float, val y1: Float, val x2: Float, val y2: Float, val x: Float, val y: Float
  ) : SvgPathCommand()

  data class QuadTo(val x1: Float, val y1: Float, val x: Float, val y: Float) : SvgPathCommand()
  object Close : SvgPathCommand() {
    override fun toString() = "Close"
  }
}

sealed class SvgPaint {
  object None : SvgPaint() {
    override fun toString() = "None"
  }

  /** The element's CSS `color`, supplied when rendering. */
  object CurrentColor : SvgPaint() {
    override fun toString() = "CurrentColor"
  }

  data class Color(val argb: Int) : SvgPaint()

  /** A gradient in the shape's own user space. */
  data class Gradient(val gradient: SvgGradient) : SvgPaint()

  /** A `<pattern>` tile in the shape's own user space. */
  data class Pattern(val pattern: SvgPattern) : SvgPaint()

  /** `url(#id)` while parsing, resolved per shape; never reaches a shape. */
  internal data class Ref(val id: String, val fallback: SvgPaint?) : SvgPaint()
}

enum class SvgSpread { PAD, REFLECT, REPEAT }

/** [offset] in 0..1; [argb] includes stop-opacity. With [currentColor] only its alpha is used. */
data class SvgGradientStop(val offset: Float, val argb: Int, val currentColor: Boolean = false)

class SvgGradient(
  val radial: Boolean,
  /** Linear: the gradient vector. */
  val x1: Float, val y1: Float, val x2: Float, val y2: Float,
  /** Radial: the end circle and the focal point. */
  val cx: Float, val cy: Float, val r: Float, val fx: Float, val fy: Float,
  val stops: List<SvgGradientStop>,
  val spread: SvgSpread,
  /** Gradient space to the shape's user space (bounding-box units and gradientTransform). */
  val transform: FloatArray,
)

/**
 * A `<pattern>` resolved for one shape: [ops] draw one [width] x [height] tile, and [transform] maps
 * tile space (origin at a tile corner) to the shape's user space.
 */
class SvgPattern(val width: Float, val height: Float, val transform: FloatArray, val ops: List<SvgOp>)

/** A `<mask>` resolved for one element: [ops] (root user space) inside [region], read as luminance or alpha. */
class SvgMask(val ops: List<SvgOp>, val region: SvgClip, val luminance: Boolean)

/** One clip shape, with the transform to root user space. */
class SvgClipPath(val commands: List<SvgPathCommand>, val transform: FloatArray, val evenOdd: Boolean)

/** A clip region: the union of its paths. */
class SvgClip(val paths: List<SvgClipPath>)

/** An `<image>`; [width]/[height] null means the image's own size. */
class SvgImage(
  val href: String,
  val x: Float, val y: Float, val width: Float?, val height: Float?,
  val alignX: Int?, val alignY: Int?, val slice: Boolean,
  val transform: FloatArray,
  val opacity: Float,
)

enum class SvgLineCap { BUTT, ROUND, SQUARE }
enum class SvgLineJoin { MITER, ROUND, BEVEL }

/** A paintable shape in the root's user space (`transform` maps it there). */
data class SvgShape(
  val commands: List<SvgPathCommand>,
  /** Affine [a, b, c, d, e, f]: x' = a x + c y + e, y' = b x + d y + f. */
  val transform: FloatArray,
  val fill: SvgPaint,
  val fillOpacity: Float,
  val evenOdd: Boolean,
  val stroke: SvgPaint,
  val strokeOpacity: Float,
  val strokeWidth: Float,
  val lineCap: SvgLineCap,
  val lineJoin: SvgLineJoin,
  val miterLimit: Float,
  val dashArray: FloatArray?,
  val dashOffset: Float,
) {
  val hasFill: Boolean get() = fill != SvgPaint.None && fillOpacity > 0f
  val hasStroke: Boolean get() = stroke != SvgPaint.None && strokeOpacity > 0f && strokeWidth > 0f

  override fun equals(other: Any?) = this === other
  override fun hashCode() = System.identityHashCode(this)
}

sealed class SvgOp {
  data class Shape(val shape: SvgShape) : SvgOp()

  /** Children until the matching [EndGroup] composite as one layer at [opacity]. */
  data class BeginGroup(val opacity: Float) : SvgOp()
  object EndGroup : SvgOp() {
    override fun toString() = "EndGroup"
  }

  /** Children until the matching [EndClip] are clipped to [clip]. */
  data class BeginClip(val clip: SvgClip) : SvgOp()
  object EndClip : SvgOp() {
    override fun toString() = "EndClip"
  }

  data class Image(val image: SvgImage) : SvgOp()

  /** [content] drawn through [mask]. */
  data class Masked(val mask: SvgMask, val content: List<SvgOp>) : SvgOp()
}

class SvgDocument(
  /** Intrinsic size in CSS px. */
  val width: Float,
  val height: Float,
  /** x, y, width, height; null without a (valid) viewBox. */
  val viewBox: FloatArray?,
  /** null = `none`, else one of xMin/xMid/xMax for x and y, as -1/0/1 fractions of the slack. */
  val alignX: Int?,
  val alignY: Int?,
  val slice: Boolean,
  val ops: List<SvgOp>,
  /** Some paint still needs the element's CSS `color`. */
  val usesCurrentColor: Boolean,
) {
  val shapes: List<SvgShape> get() = ops.mapNotNull { (it as? SvgOp.Shape)?.shape }

  /** The affine that maps root user space onto a [outW] x [outH] viewport. */
  fun viewportTransform(outW: Float, outH: Float): FloatArray {
    val vb = viewBox ?: return floatArrayOf(outW / width, 0f, 0f, outH / height, 0f, 0f)
    return svgViewBoxTransform(vb, alignX, alignY, slice, outW, outH)
  }
}

/** Maps viewBox [vb] (x, y, w, h) onto a [outW] x [outH] viewport per preserveAspectRatio. */
internal fun svgViewBoxTransform(vb: FloatArray, alignX: Int?, alignY: Int?, slice: Boolean, outW: Float, outH: Float): FloatArray {
  val sx = outW / vb[2]
  val sy = outH / vb[3]
  if (alignX == null || alignY == null) {
    return floatArrayOf(sx, 0f, 0f, sy, 0f - vb[0] * sx, 0f - vb[1] * sy)
  }
  val s = if (slice) max(sx, sy) else min(sx, sy)
  var tx = 0f - vb[0] * s
  var ty = 0f - vb[1] * s
  tx += (outW - vb[2] * s) * (alignX + 1) / 2f
  ty += (outH - vb[3] * s) * (alignY + 1) / 2f
  return floatArrayOf(s, 0f, 0f, s, tx, ty)
}

// MARK: - Number scanning

/** Parses an SVG document with mason-core; null when it isn't a usable SVG. */
fun parseSvgDocument(svg: String): SvgDocument? = SvgCore.parse(svg)

/** Percent-decode a data URI payload; malformed escapes stay as written and `+` stays `+`. */
fun percentDecodeBytes(payload: String): ByteArray {
  val bytes = java.io.ByteArrayOutputStream(payload.length)
  var i = 0
  while (i < payload.length) {
    if (payload[i] == '%' && i + 2 < payload.length) {
      val hi = Character.digit(payload[i + 1], 16)
      val lo = Character.digit(payload[i + 2], 16)
      if (hi >= 0 && lo >= 0) {
        bytes.write(hi * 16 + lo)
        i += 3
        continue
      }
    }
    val cp = payload.codePointAt(i)
    val enc = String(Character.toChars(cp)).toByteArray(Charsets.UTF_8)
    bytes.write(enc, 0, enc.size)
    i += Character.charCount(cp)
  }
  return bytes.toByteArray()
}

fun decodeSvgDataPayload(payload: String): String =
  if (payload.indexOf('%') < 0) payload else String(percentDecodeBytes(payload), Charsets.UTF_8)
