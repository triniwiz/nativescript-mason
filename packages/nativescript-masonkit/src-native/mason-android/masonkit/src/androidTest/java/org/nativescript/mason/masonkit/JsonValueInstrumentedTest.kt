package org.nativescript.mason.masonkit

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class JsonValueInstrumentedTest {
  @Test
  fun lengthsAreAValueAndAUnitAndKeywordsAreStrings() {
    assertEquals("""{"value":12.5,"unit":"px"}""", Dimension.Points(12.5f).jsonValue)
    assertEquals("""{"value":0.5,"unit":"%"}""", LengthPercentage.Percent(0.5f).jsonValue)
    assertEquals("\"min-content\"", Dimension.MinContent.jsonValue)
    assertEquals("\"auto\"", LengthPercentageAuto.Auto.jsonValue)
    assertEquals(
      """{"width":{"value":4,"unit":"px"},"height":"auto"}""",
      Size<Dimension>(Dimension.Points(4f), Dimension.Auto).jsonValue
    )
  }

  @Test
  fun gridValuesAreTheirCssText() {
    assertEquals("\"span 2\"", GridPlacement.Span(2).jsonValue)
    assertEquals("""["1.0fr","auto"]""", arrayOf(MinMax.Fraction(1f), MinMax.Auto).jsonValue)
  }
}
