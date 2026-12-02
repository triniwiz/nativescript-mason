package org.nativescript.mason.masonkit

import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.FlexDirection
import org.nativescript.mason.masonkit.enums.JustifyContent

/** innerHTML `style` attributes, applied by mason-core in one call. */
@RunWith(AndroidJUnit4::class)
class InlineStyleInstrumentedTest {

  @Test
  fun bufferPropertiesAndPassThroughs() {
    val instrumentation = InstrumentationRegistry.getInstrumentation()
    val mason = Mason.shared
    instrumentation.runOnMainSync {
      val root = mason.createView(instrumentation.targetContext)
      root.innerHTML = "<div style=\"display: flex; flex-direction: column; justify-content: space-between; " +
        "padding: 4px 8px; width: 50%; gap: 6px; color: #ff0000; font-size: 2em; font-weight: bold; " +
        "border: 2px dashed blue; background: linear-gradient(red, blue)\"></div>"
      val child = root.getChildAt(0) as Element
      val style = child.style
      val scale = mason.scale
      assertEquals(Display.Flex, style.display)
      assertEquals(FlexDirection.Column, style.flexDirection)
      assertEquals(JustifyContent.SpaceBetween, style.justifyContent)
      assertEquals(LengthPercentage.Points(4f * scale), style.padding.top)
      assertEquals(LengthPercentage.Points(8f * scale), style.padding.left)
      assertEquals(Dimension.Percent(0.5f), style.size.width)
      assertEquals(LengthPercentage.Points(6f * scale), style.gap.width)
      assertEquals(Color.RED, style.color)
      assertEquals(LengthPercentage.Points(2f * scale), style.mBorderTop.width)
      // Left for the platform's own parser.
      assertNotNull(style.mBackground?.layers?.firstOrNull()?.gradient)
    }
  }
}
