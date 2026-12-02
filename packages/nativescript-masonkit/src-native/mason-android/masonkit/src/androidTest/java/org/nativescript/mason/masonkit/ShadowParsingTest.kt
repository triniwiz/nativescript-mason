package org.nativescript.mason.masonkit

import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** `box-shadow` and `text-shadow` parsed by mason-core and decoded in device px. */
@RunWith(AndroidJUnit4::class)
class ShadowParsingTest {
  private val context = InstrumentationRegistry.getInstrumentation().targetContext
  private val view = View(context, Mason.shared)
  private val scale get() = Mason.shared.scale

  @Test
  fun boxShadowLayers() {
    val s = Shadow.parseBoxShadow(view.style, "inset 2px 3px 4px 5px red, 0 0 1px blue")
    assertEquals(2, s.size)
    assertTrue(s[0].inset)
    assertEquals(2f * scale, s[0].offsetX, 1e-3f)
    assertEquals(5f * scale, s[0].spreadRadius, 1e-3f)
    assertEquals(Color.RED, s[0].color)
    assertEquals(Color.BLUE, s[1].color)
    assertEquals(Shadow.parseBoxShadow(view.style, "red 1px 1px inset"), Shadow.parseBoxShadow(view.style, "inset 1px 1px red"))
  }

  @Test
  fun colorDefaultsToCurrentColor() {
    view.style.color = Color.GREEN
    assertEquals(Color.GREEN, Shadow.parseBoxShadow(view.style, "1px 1px").single().color)
    assertEquals(Color.GREEN, Shadow.parseTextShadow(view.style, "1px 1px 2px").single().color)
  }

  @Test
  fun invalidValuesAreNoShadows() {
    for (css in listOf("1px", "1px 1px -2px", "1px 1px red blue", "bogus 1px 1px")) {
      assertTrue(css, Shadow.parseBoxShadow(view.style, css).isEmpty())
    }
    assertTrue(Shadow.parseTextShadow(view.style, "inset 1px 1px").isEmpty())
  }
}
