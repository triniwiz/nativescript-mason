package org.nativescript.mason.masonkit

import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.tan

/** A CSS transform list; lengths resolve once the box is known (translate percentages are of the border box). */
internal sealed class TransformFn {
  data class Translate(val x: CssLength, val y: CssLength, val z: CssLength = CssLength.ZERO) : TransformFn()
  data class Scale(val x: Float, val y: Float, val z: Float = 1f) : TransformFn()
  /** Rotation about ([x], [y], [z]) by [degrees]; a 2D rotate is about z. */
  data class Rotate(val x: Float, val y: Float, val z: Float, val degrees: Float) : TransformFn()
  data class Skew(val xDegrees: Float, val yDegrees: Float) : TransformFn()
  /** Column-major 4x4. */
  class Matrix(val m: FloatArray) : TransformFn()
  /** `perspective()`: kept so a list round-trips, but a flat element ignores it (see [projectAffine]). */
  data class Perspective(val length: CssLength?) : TransformFn()

  /** Whether it leaves the plane of the box. */
  val is3d: Boolean
    get() = when (this) {
      is Translate -> z.value != 0f
      is Scale -> z != 1f
      is Rotate -> x != 0f || y != 0f
      is Skew -> false
      is Matrix -> FLAT.any { m[it] != 0f } || m[10] != 1f || m[15] != 1f
      is Perspective -> length != null
    }

  private companion object {
    // What is zero in a matrix that keeps to the plane.
    val FLAT = intArrayOf(2, 3, 6, 7, 8, 9, 11, 14)
  }
}

private val TRANSFORM_UNITS = arrayOf<String?>("px", "%", "em", "rem", "vw", "vh", "vmin", "vmax", "dppx")

private fun transformLength(unit: Int, value: Float): CssLength? = when {
  unit == BackgroundBuffer.Unit.ABSENT -> null
  value == 0f -> CssLength.ZERO
  unit == BackgroundBuffer.Unit.PERCENT -> CssLength(value * 100f, "%")
  else -> CssLength(value, TRANSFORM_UNITS.getOrNull(unit))
}

/** The functions of a `transform` value, or null when any of it is invalid. `none` is empty. */
internal fun parseTransformList(value: String): List<TransformFn>? {
  if (value.isBlank()) return emptyList()
  val b = ParseScratch.parse { Style.nativeParseTransform(value, it) } ?: return null
  val f = TransformBuffer.Func
  val count = b.getInt(TransformBuffer.Header.COUNT)
  val matricesAt = TransformBuffer.Header.STRIDE + count * f.STRIDE
  return List(count) { i ->
    val r = TransformBuffer.Header.STRIDE + i * f.STRIDE
    fun u8(at: Int) = b.get(r + at).toInt() and 0xFF
    fun v(at: Int) = b.getFloat(r + at)
    when (u8(f.KIND)) {
      TransformBuffer.Kind.TRANSLATE -> TransformFn.Translate(
        transformLength(u8(f.UNIT_0), v(f.VALUE_0)) ?: CssLength.ZERO,
        transformLength(u8(f.UNIT_1), v(f.VALUE_1)) ?: CssLength.ZERO,
        transformLength(u8(f.UNIT_2), v(f.VALUE_2)) ?: CssLength.ZERO,
      )
      TransformBuffer.Kind.SCALE -> TransformFn.Scale(v(f.VALUE_0), v(f.VALUE_1), v(f.VALUE_2))
      TransformBuffer.Kind.ROTATE -> TransformFn.Rotate(v(f.VALUE_0), v(f.VALUE_1), v(f.VALUE_2), v(f.VALUE_3))
      TransformBuffer.Kind.SKEW -> TransformFn.Skew(v(f.VALUE_0), v(f.VALUE_1))
      TransformBuffer.Kind.MATRIX -> {
        val at = matricesAt + b.getInt(r + f.MATRIX) * 64
        TransformFn.Matrix(FloatArray(16) { k -> b.getFloat(at + k * 4) })
      }
      else -> TransformFn.Perspective(transformLength(u8(f.UNIT_0), v(f.VALUE_0)))
    }
  }
}

/** A 2D affine map in device px: x' = a x + c y + tx, y' = b x + d y + ty. */
internal data class Affine(val a: Float, val b: Float, val c: Float, val d: Float, val tx: Float, val ty: Float) {
  companion object {
    val IDENTITY = Affine(1f, 0f, 0f, 1f, 0f, 0f)
  }
}

/** [left] * [right], both column-major 4x4. */
private fun multiply(left: FloatArray, right: FloatArray): FloatArray {
  val out = FloatArray(16)
  for (col in 0 until 4) for (row in 0 until 4) {
    var s = 0f
    for (k in 0 until 4) s += left[k * 4 + row] * right[col * 4 + k]
    out[col * 4 + row] = s
  }
  return out
}

private fun identity4() = floatArrayOf(1f, 0f, 0f, 0f, 0f, 1f, 0f, 0f, 0f, 0f, 1f, 0f, 0f, 0f, 0f, 1f)

private fun matrixFor(fn: TransformFn, width: Float, height: Float, ctx: LengthContext): FloatArray {
  val m = identity4()
  when (fn) {
    is TransformFn.Translate -> {
      m[12] = fn.x.toPx(width, ctx)
      m[13] = fn.y.toPx(height, ctx)
      m[14] = fn.z.toPx(0f, ctx)
    }
    is TransformFn.Scale -> {
      m[0] = fn.x; m[5] = fn.y; m[10] = fn.z
    }
    is TransformFn.Rotate -> {
      val len = sqrt(fn.x * fn.x + fn.y * fn.y + fn.z * fn.z)
      if (len == 0f) return m
      val x = fn.x / len
      val y = fn.y / len
      val z = fn.z / len
      val r = Math.toRadians(fn.degrees.toDouble())
      val s = sin(r).toFloat()
      val c = cos(r).toFloat()
      val t = 1f - c
      // CSS Transforms 2, rotate3d(): column-major.
      m[0] = c + x * x * t; m[1] = y * x * t + z * s; m[2] = z * x * t - y * s
      m[4] = x * y * t - z * s; m[5] = c + y * y * t; m[6] = z * y * t + x * s
      m[8] = x * z * t + y * s; m[9] = y * z * t - x * s; m[10] = c + z * z * t
    }
    is TransformFn.Skew -> {
      m[4] = tan(Math.toRadians(fn.xDegrees.toDouble())).toFloat()
      m[1] = tan(Math.toRadians(fn.yDegrees.toDouble())).toFloat()
    }
    // The translation components are CSS px.
    is TransformFn.Matrix -> return fn.m.copyOf().also {
      it[12] *= ctx.scale; it[13] *= ctx.scale; it[14] *= ctx.scale
    }
    is TransformFn.Perspective -> {
      val d = fn.length?.toPx(0f, ctx) ?: return m
      if (d > 0f) m[11] = -1f / d
    }
  }
  return m
}

/** The list's 4x4 over a [width] x [height] box in device px, flattened as for a parent without perspective. */
internal fun projectAffine(fns: List<TransformFn>, width: Float, height: Float, ctx: LengthContext): Affine {
  if (fns.isEmpty()) return Affine.IDENTITY
  var m = identity4()
  for (fn in fns) m = multiply(m, matrixFor(fn, width, height, ctx))
  val w = m[15].takeIf { it != 0f } ?: 1f
  return Affine(m[0] / w, m[1] / w, m[4] / w, m[5] / w, m[12] / w, m[13] / w)
}

/** An affine as view translation, rotation and scale about the pivot, plus [shear] for the view's own draw. */
internal data class ViewTransform(
  val translationX: Float, val translationY: Float, val rotation: Float,
  val scaleX: Float, val scaleY: Float, val shear: Float,
)

/** QR-decompose the linear part: L = R(rotation) * diag(scaleX, scaleY) * [[1, shear], [0, 1]]. */
internal fun decompose(m: Affine): ViewTransform {
  val sx = sqrt(m.a * m.a + m.b * m.b)
  if (sx == 0f) {
    // Degenerate x column: no rotation is recoverable, draw nothing on that axis.
    return ViewTransform(m.tx, m.ty, 0f, 0f, m.d, 0f)
  }
  val rotation = Math.toDegrees(atan2(m.b.toDouble(), m.a.toDouble())).toFloat()
  val upper = (m.a * m.c + m.b * m.d) / sx
  val sy = (m.a * m.d - m.b * m.c) / sx
  return ViewTransform(m.tx, m.ty, rotation, sx, sy, upper / sx)
}
