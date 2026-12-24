package org.nativescript.mason.masonkit

import android.graphics.Point
import android.view.animation.Interpolator
import java.lang.Float.intBitsToFloat
import kotlin.math.exp
import kotlin.math.ln
import kotlin.math.max
import kotlin.math.roundToInt

private const val MARGIN_EDGES = 4

/** CSS scroll snap, in device pixels. mason-core picks the positions. */
internal object ScrollSnap {
  fun isOn(node: Node): Boolean = node.style.values.get(StyleKeys.SCROLL_SNAP_TYPE) != 0.toByte()

  /** Where [scroll] comes to rest for a scroll to ([x], [y]); null when it doesn't snap. */
  fun rest(scroll: TwoDScrollView, node: Node, x: Int, y: Int, directional: Boolean): Point? =
    unpack(
      NativeHelpers.nativeNodeSnapScroll(
        node.mason.nativePtr, node.nativePtr, scroll.scrollX.toFloat(), scroll.scrollY.toFloat(),
        x.toFloat(), y.toFloat(), scroll.maxScrollX.toFloat(), scroll.maxScrollY.toFloat(), directional
      )
    )

  /** The offset after a layout: what [scroll] snapped to stays snapped. */
  fun afterLayout(scroll: TwoDScrollView, node: Node): Point? =
    unpack(
      NativeHelpers.nativeNodeResnapScroll(
        node.mason.nativePtr, node.nativePtr, scroll.scrollX.toFloat(), scroll.scrollY.toFloat(),
        scroll.maxScrollX.toFloat(), scroll.maxScrollY.toFloat()
      )
    )

  private fun unpack(bits: Long): Point? {
    val x = intBitsToFloat((bits ushr 32).toInt())
    if (x.isNaN()) return null
    return Point(x.roundToInt(), intBitsToFloat(bits.toInt()).roundToInt())
  }

  /** `scroll-padding` of a scroll container; [edge] is 0 top, 1 right, 2 bottom, 3 left. */
  fun padding(node: Node, edge: Int): Float =
    NativeHelpers.nativeNodeScrollEdge(node.mason.nativePtr, node.nativePtr, edge)

  fun margin(node: Node, edge: Int): Float =
    NativeHelpers.nativeNodeScrollEdge(node.mason.nativePtr, node.nativePtr, MARGIN_EDGES + edge)
}

/** A critically damped spring that carries on at the speed the finger left off. */
internal class SnapSpring : Interpolator {
  private var frequency = 0f
  private var speed = 0f
  private var seconds = 0f

  /** Sets up a move of [distance] CSS pixels from [velocity] per second; returns its milliseconds. */
  fun start(distance: Float, velocity: Float): Int {
    speed = max(velocity, 0f) / distance
    frequency = max(1.5f * speed, (4000f / distance).coerceIn(3f, 12f))
    seconds = (ln(distance * 2 + 1) + 2) / frequency
    return (seconds * 1000).roundToInt()
  }

  override fun getInterpolation(input: Float): Float {
    if (input >= 1f) return 1f
    val t = input * seconds
    return 1 - (1 + (frequency - speed) * t) * exp(-frequency * t)
  }
}
