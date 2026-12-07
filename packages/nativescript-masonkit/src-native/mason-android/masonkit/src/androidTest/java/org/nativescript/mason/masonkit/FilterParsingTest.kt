package org.nativescript.mason.masonkit

import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** `filter` parsed by mason-core and decoded into [CSSFilters.Filter]s. */
@RunWith(AndroidJUnit4::class)
class FilterParsingTest {
  private val scale get() = Mason.shared.scale

  private fun parse(css: String, current: Int = Color.BLACK) = CSSFilters.parse(css, current).filters

  @Test
  fun functionDefaultsFollowCss() {
    assertEquals(
      listOf(CSSFilters.Filter.Grayscale(1f), CSSFilters.Filter.Sepia(1f), CSSFilters.Filter.Invert(1f), CSSFilters.Filter.Brightness(1f)),
      parse("grayscale() sepia() invert() brightness()"),
    )
    assertEquals(listOf(CSSFilters.Filter.Brightness(1.5f), CSSFilters.Filter.HueRotate(180f)), parse("brightness(150%) hue-rotate(0.5turn)"))
  }

  @Test
  fun blurInDevicePx() {
    assertEquals(listOf(CSSFilters.Filter.Blur(4f * scale)), parse("blur(4px)"))
    assertEquals(listOf(CSSFilters.Filter.Blur(4f)), parse("blur(4dppx)"))
  }

  @Test
  fun dropShadowColorOnEitherSide() {
    val a = parse("drop-shadow(red 2px 3px 4px)")
    assertEquals(a, parse("drop-shadow(2px 3px 4px red)"))
    val s = a.single() as CSSFilters.Filter.DropShadow
    assertEquals(2f * scale, s.offsetX, 1e-3f)
    assertEquals(2f * scale, s.blur, 1e-3f)
    assertEquals(Color.RED, s.color)
    val current = parse("drop-shadow(1px 1px)", Color.GREEN).single() as CSSFilters.Filter.DropShadow
    assertEquals(Color.GREEN, current.color)
  }

  @Test
  fun invalidValuesDrawNothing() {
    for (css in listOf("blur(-1px)", "bogus(1)", "drop-shadow(1px)", "grayscale(1 2)")) {
      assertTrue(css, parse(css).isEmpty())
    }
    assertEquals("", CSSFilters.parse("bogus(1)").css)
  }
}
