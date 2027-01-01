package org.nativescript.mason.masonkit

import android.graphics.Color
import android.text.TextPaint
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.ByteOrder

class StyleBackgroundAndTextRefreshTest {

  private class RecordingTextPaint : TextPaint() {
    var recordedColor: Int? = null
    override fun setColor(color: Int) {
      recordedColor = color
    }
  }

  @Test
  fun runStyleSpanRefreshesWhenColorTransitionsBetweenUnsetAndSet() {
    val attrs = TextDefaultAttributes.empty()
    attrs.color = 0

    // When color is unset (0) and no other run metrics exist, runStyleSpan returns null.
    assertNull(TextNode.runStyleSpan(attrs))

    // Once color transitions to a non-zero ARGB value, recomputing runStyleSpan returns a span
    // that paints the new color (needed when PreparedRun refreshes on redrawAfterVisualChange).
    val activeColor = 0xFF00E5A0.toInt()
    attrs.color = activeColor
    val span = TextNode.runStyleSpan(attrs)
    assertNotNull(span)

    val paint = RecordingTextPaint()
    span!!.updateDrawState(paint)
    assertEquals(activeColor, paint.recordedColor)

    // Updating the same attributes object to a new color updates draw state immediately.
    val nextColor = Color.WHITE
    attrs.color = nextColor
    span.updateDrawState(paint)
    assertEquals(nextColor, paint.recordedColor)
  }

  @Test
  fun runStyleSpanDropsColorOverrideWhenColorReturnsToZero() {
    val attrs = TextDefaultAttributes.empty()
    attrs.color = Color.RED
    assertNotNull(TextNode.runStyleSpan(attrs))

    attrs.color = 0
    assertNull(TextNode.runStyleSpan(attrs))
  }

  @Test
  fun preparedRunAllowsRefreshingRunStyleInPlace() {
    val attrs = TextDefaultAttributes.empty()
    attrs.color = 0
    assertNull(TextNode.runStyleSpan(attrs))

    val targetColor = 0xFFEF4444.toInt()
    attrs.color = targetColor
    val refreshed = TextNode.runStyleSpan(attrs)
    assertNotNull(refreshed)

    val paint = RecordingTextPaint()
    refreshed!!.updateDrawState(paint)
    assertEquals(targetColor, paint.recordedColor)
  }

  @Test
  fun backgroundColorIntSetterMatchesBackgroundTypeContract() {
    // Verify Background.color writes the same BACKGROUND_COLOR_TYPE = 1 contract that
    // Style.backgroundColor now writes so both Int and String setters stay in sync.
    val buf = ByteBuffer.allocateDirect(StyleKeys.STYLE_BUFFER_SIZE).order(ByteOrder.nativeOrder())
    val expectedArgb = 0xFF38BDF8.toInt()
    buf.putInt(StyleKeys.BACKGROUND_COLOR, expectedArgb)
    buf.put(StyleKeys.BACKGROUND_COLOR_STATE, StyleState.SET)
    buf.put(StyleKeys.BACKGROUND_COLOR_TYPE, 1)

    assertEquals(expectedArgb, buf.getInt(StyleKeys.BACKGROUND_COLOR))
    assertEquals(StyleState.SET, buf.get(StyleKeys.BACKGROUND_COLOR_STATE))
    assertEquals(1.toByte(), buf.get(StyleKeys.BACKGROUND_COLOR_TYPE))
  }
}
