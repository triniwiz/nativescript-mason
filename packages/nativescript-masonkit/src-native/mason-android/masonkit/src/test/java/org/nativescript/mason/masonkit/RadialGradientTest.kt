package org.nativescript.mason.masonkit

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test
import kotlin.math.hypot

class RadialGradientTest {

  private fun radii(
    circle: Boolean = false,
    size: Int = BackgroundBuffer.RadialSize.FARTHEST_CORNER,
    rx: BackgroundOffset? = null,
    ry: BackgroundOffset? = null,
    cx: Float = 50f,
    cy: Float = 25f,
  ) = radialGradientRadii(Gradient("radial", circle = circle, radialSize = size, radiusX = rx, radiusY = ry), cx, cy, 100f, 50f)

  @Test
  fun defaultIsAnEllipseToTheFarthestCorner() {
    val sqrt2 = 1.4142135f
    assertArrayEquals(floatArrayOf(50f * sqrt2, 25f * sqrt2), radii(), 1e-3f)
  }

  @Test
  fun circleReachesTheFarthestCorner() {
    val r = hypot(50f, 25f)
    assertArrayEquals(floatArrayOf(r, r), radii(circle = true), 1e-3f)
  }

  @Test
  fun sizeKeywordsFollowTheCentre() {
    val s = BackgroundBuffer.RadialSize
    assertArrayEquals(floatArrayOf(10f, 10f), radii(true, s.CLOSEST_SIDE, cx = 20f, cy = 10f), 1e-3f)
    assertArrayEquals(floatArrayOf(80f, 80f), radii(true, s.FARTHEST_SIDE, cx = 20f, cy = 10f), 1e-3f)
    val near = hypot(20f, 10f)
    assertArrayEquals(floatArrayOf(near, near), radii(true, s.CLOSEST_CORNER, cx = 20f, cy = 10f), 1e-3f)
    assertArrayEquals(floatArrayOf(20f, 10f), radii(false, s.CLOSEST_SIDE, cx = 20f, cy = 10f), 1e-3f)
    assertArrayEquals(floatArrayOf(80f, 40f), radii(false, s.FARTHEST_SIDE, cx = 20f, cy = 10f), 1e-3f)
  }

  @Test
  fun explicitRadii() {
    val lengths = BackgroundBuffer.RadialSize.LENGTHS
    assertArrayEquals(floatArrayOf(30f, 30f), radii(true, lengths, BackgroundOffset(0f, 30f), BackgroundOffset(0f, 30f)), 1e-3f)
    assertArrayEquals(floatArrayOf(40f, 10f), radii(false, lengths, BackgroundOffset(0f, 40f), BackgroundOffset(0.2f, 0f)), 1e-3f)
  }

  @Test
  fun stopsResolveLengthsAgainstTheLine() {
    val g = Gradient(
      "linear",
      stops = listOf(GradientStop(0xFFFF0000.toInt(), BackgroundOffset(0f, 50f)), GradientStop(0xFF0000FF.toInt(), null)),
    )
    val (colors, positions) = resolveGradientStops(g, 200f, 0)!!
    assertEquals(2, colors.size)
    assertArrayEquals(floatArrayOf(0.25f, 1f), positions, 1e-6f)
  }

  @Test
  fun hintMovesTheMidpoint() {
    val red = 0xFFFF0000.toInt()
    val blue = 0xFF0000FF.toInt()
    val g = Gradient(
      "linear",
      stops = listOf(GradientStop(red, null), GradientStop(0, BackgroundOffset(0.25f, 0f), hint = true), GradientStop(blue, null)),
    )
    val (colors, positions) = resolveGradientStops(g, 100f, 0)!!
    assertEquals(red, colors.first())
    assertEquals(blue, colors.last())
    // At the hint the colour is the 50% mix.
    val i = positions.indexOfFirst { kotlin.math.abs(it - 0.25f) < 1e-6f }
    assertEquals(0x80, (colors[i] shr 16) and 0xFF, 1)
  }

  @Test
  fun currentColorStopsUseTheElementColor() {
    val g = Gradient("linear", stops = listOf(GradientStop(0, null, currentColor = true), GradientStop(0xFF0000FF.toInt(), null)))
    val (colors, _) = resolveGradientStops(g, 100f, 0xFF00FF00.toInt())!!
    assertEquals(0xFF00FF00.toInt(), colors[0])
  }

  private fun assertEquals(expected: Int, actual: Int, tolerance: Int) {
    org.junit.Assert.assertTrue("expected $expected, got $actual", kotlin.math.abs(expected - actual) <= tolerance)
  }
}
