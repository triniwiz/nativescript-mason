package org.nativescript.mason.masonkit

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** calc() mixing a percentage with a length resolves against the containing block. */
@RunWith(AndroidJUnit4::class)
class CalcLengthInstrumentedTest {

  @Test
  fun insetsSizesAndMarginsMixPercentAndLength() {
    val instrumentation = InstrumentationRegistry.getInstrumentation()
    val mason = Mason.shared
    val scale = mason.scale
    instrumentation.runOnMainSync {
      val root = mason.createView(instrumentation.targetContext)
      root.innerHTML = "<div style=\"position: relative; width: 300px; height: 200px\">" +
        "<div style=\"position: absolute; width: 16px; height: 16px; left: calc(50% - 8px); top: calc(25% + 2px)\"></div>" +
        "<div style=\"position: absolute; width: 10px; height: 10px; right: calc(10% + 5px); bottom: calc((100% - 20px) / 2)\"></div>" +
        "<div style=\"width: calc(20% + 10px); height: 10px; margin-left: calc(10% - 20px)\"></div>" +
        "</div>"
      val tree = root.computeAndLayout(400f * scale, -1f)
      if (tree.nodeCount > 0) root.applyLayoutFlat(root.node, tree)

      val (dot, end, block) = root.node.getChildren()[0].getChildren()
      val css = { px: Float -> px / scale }
      assertEquals(142f, css(dot.computedX), 0.5f)
      assertEquals(52f, css(dot.computedY), 0.5f)
      assertEquals(255f, css(end.computedX), 0.5f)
      assertEquals(100f, css(end.computedY), 0.5f)
      assertEquals(10f, css(block.computedX), 0.5f)
      assertEquals(70f, css(block.computedWidth), 0.5f)
      // The getter keeps the percentage; layout adds the length from the buffer.
      assertEquals(LengthPercentageAuto.Percent(0.5f), dot.style.inset.left)
    }
  }
}
