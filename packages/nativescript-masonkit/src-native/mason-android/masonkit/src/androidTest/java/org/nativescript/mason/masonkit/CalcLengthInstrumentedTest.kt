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

  @Test
  fun mathFunctionsMixPercentAndLength() {
    val instrumentation = InstrumentationRegistry.getInstrumentation()
    val mason = Mason.shared
    val scale = mason.scale
    instrumentation.runOnMainSync {
      for ((width, box, cell) in listOf(Triple(200f, 168f, 200f), Triple(1000f, 600f, 500f))) {
        val root = mason.createView(instrumentation.targetContext)
        root.innerHTML = "<div style=\"width: min(100% - 32px, 600px); height: 10px\"></div><div></div><div></div>"
        val children = root.node.getChildren()
        val narrow = children[1]
        narrow.style.applyStyle(StyleWrite.Property.WIDTH, "clamp(10px, 50%, 300px)")
        val grid = children[2]
        grid.style.display = org.nativescript.mason.masonkit.enums.Display.Grid
        grid.style.gridTemplateColumns = "repeat(auto-fit, minmax(min(100%, 300px), 1fr))"
        val cells = List(2) { mason.createView(instrumentation.targetContext) }
        cells.forEach { (grid.view as View).append(it) }
        val tree = root.computeAndLayout(width * scale, -1f)
        if (tree.nodeCount > 0) root.applyLayoutFlat(root.node, tree)
        assertEquals(box, children[0].computedWidth / scale, 0.5f)
        assertEquals(minOf(width / 2, 300f), narrow.computedWidth / scale, 0.5f)
        assertEquals(cell, cells[0].node.computedWidth / scale, 0.5f)
      }
    }
  }
}
