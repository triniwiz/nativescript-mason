package org.nativescript.mason.masonkit

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

class GradientStopsTest {

  private fun resolved(vararg positions: Float?) = resolveStopPositions(positions.toList())

  @Test
  fun unpositionedStopsSpreadEvenly() {
    assertArrayEquals(floatArrayOf(0f, 0.5f, 1f), resolved(null, null, null), 1e-6f)
  }

  @Test
  fun unpositionedStopsSpreadBetweenTheirNeighbours() {
    assertArrayEquals(floatArrayOf(0f, 0.8f, 0.9f, 1f), resolved(null, 0.8f, null, null), 1e-6f)
    assertArrayEquals(floatArrayOf(0.1f, 0.55f, 1f), resolved(0.1f, null, null), 1e-6f)
  }

  @Test
  fun aPositionBeforeAnEarlierOneMovesUpToIt() {
    assertArrayEquals(floatArrayOf(0.5f, 0.5f, 1f), resolved(0.5f, 0.2f, null), 1e-6f)
  }

  @Test
  fun aLoneStopSitsAtTheStart() {
    assertArrayEquals(floatArrayOf(0f), resolved(null), 1e-6f)
  }
}
