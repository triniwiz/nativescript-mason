package org.nativescript.mason.masonkit

import android.view.View
import android.view.View.MeasureSpec
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.roundToInt

/** A root as wide as its host says is a block-level box: it fills that width and so do its children. */
@RunWith(AndroidJUnit4::class)
class RootWidthInstrumentedTest {
  private val instr = InstrumentationRegistry.getInstrumentation()

  private fun widths(css: String, mode: Int, scroll: Boolean = false): Pair<Int, Int> {
    var result = 0 to 0
    instr.runOnMainSync {
      val mason = Mason()
      val root = (if (scroll) mason.createScrollView(instr.targetContext) else mason.createView(instr.targetContext)) as Element
      val child = mason.createView(instr.targetContext)
      val inner = mason.createView(instr.targetContext)
      root.node.style.applyDeclarations("padding: 0 10px; $css")
      inner.node.style.applyDeclarations("width: 50px; height: 20px")
      child.append(inner)
      root.append(child)
      val view = root as View
      val scale = mason.scale
      view.measure(MeasureSpec.makeMeasureSpec((300 * scale).roundToInt(), mode), MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED))
      view.layout(0, 0, view.measuredWidth, view.measuredHeight)
      result = (view.width / scale).roundToInt() to (child.width / scale).roundToInt()
    }
    return result
  }

  @Test
  fun fillsAnExactWidth() {
    for (css in listOf("display: flex; flex-direction: column", "display: grid", "display: block")) {
      assertEquals(css, 300 to 280, widths(css, MeasureSpec.EXACTLY))
      assertEquals("scroll $css", 300 to 280, widths(css, MeasureSpec.EXACTLY, scroll = true))
    }
  }

  @Test
  fun fitsItsContentWhenTheHostLeavesTheWidthOpen() {
    assertEquals(70 to 50, widths("display: flex; flex-direction: column", MeasureSpec.AT_MOST))
    assertEquals(70 to 50, widths("display: inline-flex; flex-direction: column", MeasureSpec.EXACTLY))
  }
}
