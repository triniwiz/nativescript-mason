package org.nativescript.mason.masonkit

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Repeating gradient stops (Mask.kt). */
class RepeatingGradientStopsTest {

  @Test
  fun repeatingStopsTileAcrossTheLine() {
    val a = 0xFF000000.toInt()
    val b = 0x00000000
    // black 0 25%, transparent 25% 50%: a 50% period, so two runs.
    val (colors, positions) = repeatGradientStops(intArrayOf(a, a, b, b), floatArrayOf(0f, 0.25f, 0.25f, 0.5f))
    assertEquals(0f, positions.first(), 0f)
    assertEquals(1f, positions.last(), 0f)
    for (i in 1 until positions.size) assertTrue(positions[i] >= positions[i - 1])
    assertEquals(a, colors.first())
    assertEquals(b, colors.last())
    // The second run starts black again at 50%.
    val at50 = positions.indices.filter { positions[it] == 0.5f }.map { colors[it] }
    assertTrue(at50.contains(a) && at50.contains(b))
    assertTrue(positions.count { it == 0.75f } >= 2)
  }

  @Test
  fun repeatingStopsCutMidPeriod() {
    val a = 0xFFFF0000.toInt()
    val b = 0xFF0000FF.toInt()
    // A 0.4 period starting at 0.1: 0 and 1 fall inside a run and get interpolated colours.
    val (colors, positions) = repeatGradientStops(intArrayOf(a, b), floatArrayOf(0.1f, 0.5f))
    assertEquals(0f, positions.first(), 0f)
    assertEquals(1f, positions.last(), 0f)
    // 0 sits 0.3 into the run [-0.3, 0.1]: three quarters of the way to blue.
    val first = colors.first()
    assertEquals(0xFF, first ushr 24)
    assertTrue(((first shr 16) and 0xFF) in 60..70)
    assertTrue((first and 0xFF) in 185..195)
  }

  @Test
  fun zeroPeriodIsLeftAlone() {
    val colors = intArrayOf(1, 2)
    val positions = floatArrayOf(0.5f, 0.5f)
    val (c, p) = repeatGradientStops(colors, positions)
    assertArrayEquals(colors, c)
    assertArrayEquals(positions, p, 0f)
  }
}
