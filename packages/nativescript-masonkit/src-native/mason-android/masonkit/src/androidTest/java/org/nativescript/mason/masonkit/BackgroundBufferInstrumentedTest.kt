package org.nativescript.mason.masonkit

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class BackgroundBufferInstrumentedTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val context = instrumentation.targetContext
  private val mason = Mason().apply { setDeviceScale(context.resources.displayMetrics.density) }

  private fun view(w: Int = 200, h: Int = 100, configure: (Style) -> Unit = {}): View {
    val view = View(context, mason)
    instrumentation.runOnMainSync {
      configure(view.style)
      view.style.isValueInitialized = true
      view.measure(
        android.view.View.MeasureSpec.makeMeasureSpec(w, android.view.View.MeasureSpec.EXACTLY),
        android.view.View.MeasureSpec.makeMeasureSpec(h, android.view.View.MeasureSpec.EXACTLY)
      )
      view.layout(0, 0, w, h)
    }
    return view
  }

  @Test
  fun shorthandSetsLayersAndColor() {
    val style = view().style
    style.background = "url(a.png) no-repeat right 10px top / 50% auto, linear-gradient(red, blue) #00ff00"
    val bg = style.mBackground!!
    assertEquals(2, bg.layers.size)
    assertEquals("a.png", bg.layers[0].image)
    assertEquals(BackgroundRepeat.NO_REPEAT, bg.layers[0].repeat)
    assertEquals(1f, bg.layers[0].position!!.x.fraction)
    assertEquals(-10f * Mason.shared.scale, bg.layers[0].position!!.x.px, 1e-3f)
    assertEquals(0.5f, bg.layers[0].size!!.width!!.fraction)
    assertNull(bg.layers[0].size!!.height)
    assertEquals("linear", bg.layers[1].gradient!!.type)
    assertEquals(0xFF00FF00.toInt(), bg.color)
  }

  @Test
  fun longhandsSurviveALaterShorthand() {
    val style = view().style
    style.backgroundSize = "cover"
    style.background = "url(a.png), url(b.png)"
    assertEquals("cover", style.mBackground!!.layers[1].size!!.keyword)
    assertEquals("cover, cover", style.backgroundSize)
    assertEquals("url(a.png), url(b.png)", style.background)
  }

  @Test
  fun invalidValuesAreIgnored() {
    val style = view().style
    style.background = "url(a.png) red"
    style.background = "url(b.png) bogus"
    style.backgroundRepeat = "sideways"
    assertEquals("a.png", style.mBackground!!.layers.single().image)
    assertEquals(BackgroundRepeat.REPEAT, style.mBackground!!.layers.single().repeat)
  }

  @Test
  fun emptyShorthandClears() {
    val style = view().style
    style.background = "linear-gradient(red, blue) red"
    style.background = ""
    assertTrue(style.mBackground!!.layers.isEmpty())
    assertEquals(0, style.mBackground!!.color)
  }

  @Test
  fun maskGradients() {
    val linear = parseMaskGradient("linear-gradient(black, transparent)")!!
    assertEquals("linear", linear.type)
    assertFalse(linear.repeating)
    assertEquals(listOf(Color.BLACK, Color.TRANSPARENT), linear.stops.map { it.color })

    val repeating = parseMaskGradient("repeating-linear-gradient(45deg, black 0 10%, transparent 10% 20%)")!!
    assertTrue(repeating.repeating)
    assertEquals(45f, repeating.angle)
    assertEquals(4, repeating.stops.size)

    val radial = parseMaskGradient("repeating-radial-gradient(circle at center, black, transparent 25%)")!!
    assertEquals("radial", radial.type)
    assertTrue(radial.circle)

    val conic = parseMaskGradient("conic-gradient(from 90deg at 25% 75%, red, rgba(0, 0, 255, 0.5))")!!
    assertEquals("conic", conic.type)
    assertEquals(90f, conic.angle)
    assertEquals(0.25f, conic.center.x.fraction)
    assertEquals(0x800000FF.toInt(), conic.stops[1].color)

    assertNotNull(parseMaskGradient("repeating-conic-gradient(black 0 25%, white 0 50%)"))
    assertNull(parseMaskGradient("linear-gradient"))
    assertNull(parseMaskGradient("foo-gradient(red, blue)"))
  }

  @Test
  fun colorHintShiftsTheMidpoint() {
    val w = 400
    val v = view(w, 20) { it.background = "linear-gradient(to right, rgb(255, 0, 0), 25%, rgb(0, 0, 255))" }
    val bitmap = Bitmap.createBitmap(w, 20, Bitmap.Config.ARGB_8888)
    instrumentation.runOnMainSync { v.draw(Canvas(bitmap)) }
    val atHint = bitmap.getPixel(w / 4, 10)
    assertEquals(128.0, Color.red(atHint).toDouble(), 8.0)
    assertEquals(128.0, Color.blue(atHint).toDouble(), 8.0)
    assertTrue(Color.blue(bitmap.getPixel(w / 2, 10)) > 170)
  }
}
