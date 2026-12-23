package org.nativescript.mason.masonkit

import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.TextType

@RunWith(AndroidJUnit4::class)
class HeadingAccessibilityInstrumentedTest {
  private val instr = InstrumentationRegistry.getInstrumentation()

  @Test
  fun onlyHeadingElementsAreHeadings() {
    instr.runOnMainSync {
      val mason = Mason()
      for (type in TextType.values()) {
        val view = TextView(instr.targetContext, mason, type).apply { textContent = "Orders" }
        val info = AccessibilityNodeInfoCompat.wrap(view.createAccessibilityNodeInfo())
        val expected = type.name.matches(Regex("H[1-6]"))
        assertEquals("$type heading", expected, info.isHeading)
      }
    }
  }
}
