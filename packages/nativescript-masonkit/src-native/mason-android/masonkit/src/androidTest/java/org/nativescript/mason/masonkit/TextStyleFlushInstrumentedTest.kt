package org.nativescript.mason.masonkit

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.text.Spanned
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.fontmanager.FontWeight
import org.nativescript.mason.masonkit.enums.TextAlign
import org.nativescript.mason.masonkit.enums.TextType

@RunWith(AndroidJUnit4::class)
class TextStyleFlushInstrumentedTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()

  private fun syncFlags(mason: Mason, view: android.view.View, vararg keys: StateKeys) {
    var low = 0L
    var high = 0L
    for (key in keys) {
      low = low or key.low
      high = high or key.high
    }
    mason.syncStyleParts(
      view,
      low.toInt(),
      (low ushr 32).toInt(),
      high.toInt(),
      (high ushr 32).toInt()
    )
  }

  private fun countNearColor(bitmap: Bitmap, target: Int, tolerance: Int = 35): Int {
    val tr = Color.red(target)
    val tg = Color.green(target)
    val tb = Color.blue(target)
    var count = 0
    for (x in 0 until bitmap.width) {
      for (y in 0 until bitmap.height) {
        val p = bitmap.getPixel(x, y)
        if (kotlin.math.abs(Color.red(p) - tr) <= tolerance &&
          kotlin.math.abs(Color.green(p) - tg) <= tolerance &&
          kotlin.math.abs(Color.blue(p) - tb) <= tolerance
        ) {
          count++
        }
      }
    }
    return count
  }

  private fun drawOnWhite(element: Element): Bitmap {
    val view = element.view
    return Bitmap.createBitmap(maxOf(view.width, 1), maxOf(view.height, 1), Bitmap.Config.ARGB_8888).also {
      val canvas = Canvas(it)
      canvas.drawColor(Color.WHITE)
      view.draw(canvas)
    }
  }

  private fun decorationSpans(text: CharSequence): Array<Spans.DecorationSpan> {
    val spanned = text as? Spanned ?: return emptyArray()
    return spanned.getSpans(0, spanned.length, Spans.DecorationSpan::class.java)
  }

  private fun runBatchedUnchangedLayoutAndChangedColor(prepared: Boolean, quietFlush: Boolean) {
    val dark = 0xFF09090B.toInt()
    val light = 0xFFFAFAFA.toInt()
    val darkBg = 0xFF18181B.toInt()

    instrumentation.runOnMainSync {
      withPreparedText(prepared) {
        val mason = Mason()
        val div = mason.createView(instrumentation.targetContext).apply {
          append("Save")
          configure { s ->
            s.setSizeWidth(200f, Dimension.Kind.Points.value)
            s.setSizeHeight(60f, Dimension.Kind.Points.value)
            s.fontSize = 16f
            s.fontWeight = FontWeight.from(600)
            s.textAlign = TextAlign.Center
            s.color = dark
            s.backgroundColor = light
          }
        }

        val first = layOutAndDraw(div, 200)
        assertTrue(
          "initial render should draw dark text on light background (prepared=$prepared)",
          countNearColor(first, dark) > 20
        )

        div.configure { s ->
          s.color = light
          s.backgroundColor = darkBg
        }
        TextEngine.flushPendingTextStyles()
        val inverted = drawn(div)
        assertTrue(
          "second render should draw light text on dark background (prepared=$prepared)",
          countNearColor(inverted, light) > 20
        )

        val style = div.style
        style.prepareMut()
        val values = style.values
        values.putFloat(StyleKeys.FONT_SIZE, 16f)
        values.put(StyleKeys.FONT_SIZE_TYPE, 0)
        values.put(StyleKeys.FONT_SIZE_STATE, StyleState.SET)
        values.putInt(StyleKeys.FONT_WEIGHT, 600)
        values.put(StyleKeys.FONT_WEIGHT_STATE, StyleState.SET)
        values.put(StyleKeys.TEXT_ALIGN, TextAlign.Center.value)
        values.put(StyleKeys.TEXT_ALIGN_STATE, StyleState.SET)
        values.putInt(StyleKeys.FONT_COLOR, dark)
        values.put(StyleKeys.FONT_COLOR_STATE, StyleState.SET)
        values.putInt(StyleKeys.BACKGROUND_COLOR, light)
        values.put(StyleKeys.BACKGROUND_COLOR_STATE, StyleState.SET)
        syncFlags(
          mason,
          div,
          StateKeys.FONT_SIZE,
          StateKeys.FONT_WEIGHT,
          StateKeys.TEXT_ALIGN,
          StateKeys.FONT_COLOR,
          StateKeys.BACKGROUND_COLOR
        )
        if (quietFlush) {
          TextEngine.flushPendingTextStyles(div.node)
        } else {
          TextEngine.flushPendingTextStyles()
        }

        val restored = drawn(div)
        val darkPixels = countNearColor(restored, dark)
        assertTrue(
          "batched sync with unchanged layout flags and changed color should render dark text, got $darkPixels dark pixels (prepared=$prepared, quiet=$quietFlush)",
          darkPixels > 20
        )
        mason.clear()
      }
    }
  }

  @Test
  fun batchedUnchangedLayoutAndChangedColorUpdatesRenderedText() {
    runBatchedUnchangedLayoutAndChangedColor(prepared = true, quietFlush = false)
    runBatchedUnchangedLayoutAndChangedColor(prepared = false, quietFlush = false)
  }

  @Test
  fun batchedUnchangedLayoutAndChangedColorUpdatesRenderedTextOnQuietFlush() {
    runBatchedUnchangedLayoutAndChangedColor(prepared = true, quietFlush = true)
    runBatchedUnchangedLayoutAndChangedColor(prepared = false, quietFlush = true)
  }

  private fun runLineThroughToggle(prepared: Boolean) {
    instrumentation.runOnMainSync {
      withPreparedText(prepared) {
        val mason = Mason()
        val p = mason.createTextView(instrumentation.targetContext, TextType.P).apply {
          configure { s ->
            s.setSizeWidth(240f, Dimension.Kind.Points.value)
            s.setSizeHeight(60f, Dimension.Kind.Points.value)
            s.fontSize = 24f
            s.color = Color.BLACK
          }
          append("I I I I")
        }

        layOutAndDraw(p, 240)
        if (prepared && PreparedText.enabled) {
          assertNotNull("baseline plain text should start on PreparedRun", p.engine.preparedText)
        }
        val baselineDark = countNearColor(drawOnWhite(p), Color.BLACK)
        assertTrue("baseline should draw text glyphs", baselineDark > 20)

        p.style.decorationLine = Styles.DecorationLine.LineThrough
        TextEngine.flushPendingTextStyles()
        val strikeBitmap = layOutAndDraw(p, 240).let { drawOnWhite(p) }
        val strikeSpans = decorationSpans(p.engine.applyTextIfNeeded())
        assertEquals(
          "line-through should add one DecorationSpan (prepared=$prepared)",
          1,
          strikeSpans.size
        )
        assertEquals(Styles.DecorationLine.LineThrough, strikeSpans[0].line)
        val strikeDark = countNearColor(strikeBitmap, Color.BLACK)
        assertTrue(
          "line-through should draw extra dark pixels ($strikeDark vs baseline $baselineDark, prepared=$prepared)",
          strikeDark > baselineDark + 15
        )

        p.style.decorationLine = Styles.DecorationLine.None
        TextEngine.flushPendingTextStyles()
        val clearedBitmap = drawOnWhite(p)
        val clearedSpans = decorationSpans(p.engine.applyTextIfNeeded())
        assertEquals(
          "resetting text-decoration to none should remove DecorationSpan (prepared=$prepared)",
          0,
          clearedSpans.size
        )
        val drawnLayoutSpans = p.cachedStaticLayout?.text?.let { decorationSpans(it) } ?: emptyArray()
        assertEquals(
          "drawn StaticLayout should contain no DecorationSpan after reset (prepared=$prepared)",
          0,
          drawnLayoutSpans.size
        )
        val clearedDark = countNearColor(clearedBitmap, Color.BLACK)
        assertTrue(
          "clearing line-through should remove strikethrough pixels ($clearedDark vs strike $strikeDark, baseline $baselineDark, prepared=$prepared)",
          clearedDark < strikeDark - 10
        )
        mason.clear()
      }
    }
  }

  @Test
  fun removingLineThroughClearsDecorationSpanAndDrawnStrikethrough() {
    runLineThroughToggle(prepared = true)
    runLineThroughToggle(prepared = false)
  }

  @Test
  fun changingVisualDecorationAndFlattenedChildDecorationRebuildsSpans() {
    instrumentation.runOnMainSync {
      val mason = Mason()
      val p = mason.createTextView(instrumentation.targetContext, TextType.P).apply {
        configure { s ->
          s.setSizeWidth(240f, Dimension.Kind.Points.value)
          s.setSizeHeight(60f, Dimension.Kind.Points.value)
          s.fontSize = 20f
          s.color = Color.BLACK
          s.decorationLine = Styles.DecorationLine.LineThrough
          s.decorationColor = Color.RED
        }
        append("Hello")
      }

      layOutAndDraw(p, 240)
      val redSpans = decorationSpans(p.engine.applyTextIfNeeded())
      assertEquals(1, redSpans.size)
      assertEquals(Color.RED, redSpans[0].color)

      p.style.decorationColor = Color.BLUE
      TextEngine.flushPendingTextStyles()
      drawOnWhite(p)
      val blueSpans = decorationSpans(p.engine.applyTextIfNeeded())
      assertEquals(1, blueSpans.size)
      assertEquals("decoration color span should update to BLUE", Color.BLUE, blueSpans[0].color)

      val outer = mason.createTextView(instrumentation.targetContext, TextType.P).apply {
        configure { s ->
          s.setSizeWidth(240f, Dimension.Kind.Points.value)
          s.setSizeHeight(60f, Dimension.Kind.Points.value)
          s.fontSize = 20f
          s.color = Color.BLACK
        }
        append("before ")
      }
      val span = mason.createTextView(instrumentation.targetContext, TextType.Span).apply {
        style.decorationLine = Styles.DecorationLine.LineThrough
        append("middle")
      }
      outer.append(span)
      outer.append(" after")

      layOutAndDraw(outer, 240)
      assertTrue(
        "flattened span with line-through should emit DecorationSpan",
        decorationSpans(outer.engine.applyTextIfNeeded()).isNotEmpty()
      )

      span.style.decorationLine = Styles.DecorationLine.None
      TextEngine.flushPendingTextStyles()
      drawOnWhite(outer)
      assertEquals(
        "clearing decoration on a flattened span should remove DecorationSpan from parent text",
        0,
        decorationSpans(outer.engine.applyTextIfNeeded()).size
      )
      assertFalse(
        "parent drawn layout should drop child DecorationSpan",
        outer.cachedStaticLayout?.text?.let { decorationSpans(it).isNotEmpty() } == true
      )
      mason.clear()
    }
  }
}
