package org.nativescript.mason.masonkit

import android.view.View
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.roundToInt

/** The positions are Chrome's for the same boxes. */
@RunWith(AndroidJUnit4::class)
class StickyInstrumentedTest {
  private val instr = InstrumentationRegistry.getInstrumentation()

  // Where the sticky box is seen in a 200px scroller at 0, 50, 150 and 400.
  private fun seen(sticky: String, scroller: String = "", parent: String? = null): List<Int> {
    lateinit var held: View
    lateinit var scroll: Scroll
    val result = mutableListOf<Int>()
    ActivityScenario.launch(BenchmarkActivity::class.java).use { scenario ->
      scenario.onActivity { activity ->
        val mason = Mason.shared
        fun box(css: String, vararg children: Element): Element {
          val view = mason.createView(activity) as Element
          assertEquals(css, 0, view.node.style.applyDeclarations(css).size)
          children.forEach { view.append(it) }
          return view
        }
        val target = box("position: sticky; height: 30px; $sticky")
        val content = if (parent == null) target else box(parent, box("height: 40px"), target, box("height: 150px"))
        scroll = mason.createScrollView(activity)
        scroll.node.style.applyDeclarations("width: 200px; height: 200px; box-sizing: content-box; overflow: auto; $scroller")
        listOf(box("height: 100px"), content, box("height: 600px")).forEach { scroll.append(it) }
        held = target as View
        activity.setContentView(FrameLayout(activity).apply { addView(scroll, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT)) })
      }
      instr.waitForIdleSync()
      val scale = Mason.shared.scale
      for (y in listOf(0, 50, 150, 400)) {
        instr.runOnMainSync { scroll.scrollTo(0, (y * scale).roundToInt()) }
        instr.waitForIdleSync()
        instr.runOnMainSync {
          val at = IntArray(2)
          val from = IntArray(2)
          held.getLocationInWindow(at)
          scroll.getLocationInWindow(from)
          result.add(((at[1] - from[1]) / scale).roundToInt())
        }
      }
    }
    return result
  }

  @Test
  fun aBoxIsHeldInTheScrollersContentBox() {
    assertEquals(listOf(100, 50, 0, 0), seen("top: 0"))
    assertEquals(listOf(115, 65, 15, 15), seen("top: 0", "padding: 10px; border: 5px solid black"))
    assertEquals(listOf(110, 60, 30, 30), seen("top: 10%", "padding: 10px"))
    assertEquals(listOf(100, 100, 100, 100), seen("top: 100px; bottom: 100px"))
  }

  @Test
  fun aBoxStaysInItsParentsContentBox() {
    assertEquals(listOf(140, 90, 0, -110), seen("top: 0", parent = ""))
    assertEquals(listOf(163, 113, 13, -87), seen("top: 0", parent = "padding: 20px; border: 3px solid black"))
    assertEquals(listOf(147, 97, 0, -103), seen("top: 0; margin: 7px 0 9px", parent = "display: flow-root"))
    assertEquals(listOf(140, 90, -10, -260), seen("top: 0", parent = "overflow: hidden"))
  }

  @Test
  fun aFixedBoxKeepsItsPlaceAmongItsSiblings() {
    ActivityScenario.launch(BenchmarkActivity::class.java).use { scenario ->
      val mason = Mason.shared
      lateinit var root: Scroll
      lateinit var boxes: List<Element>
      scenario.onActivity { activity ->
        root = mason.createScrollView(activity)
        root.node.style.applyDeclarations("width: 200px; height: 300px")
        boxes = List(3) { mason.createView(activity) as Element }
        boxes.forEach { it.node.style.applyDeclarations("height: 40px"); root.append(it) }
        boxes[1].node.style.applyDeclarations("position: fixed; bottom: 0; width: 20px")
        activity.setContentView(FrameLayout(activity).apply { addView(root, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT)) })
      }
      val at40 = (40 * mason.scale).roundToInt()
      fun css(element: Element, block: String) = instr.runOnMainSync { element.node.style.applyDeclarations(block) }
      fun settled(block: () -> Unit) {
        instr.waitForIdleSync()
        instr.runOnMainSync(block)
      }
      val fixed = boxes[1] as View
      val last = boxes[2] as View
      settled {
        assertNotSame(root, fixed.parent)
        assertEquals(boxes.map { it.node }, root.node.children.toList())
        assertEquals(at40, last.top)
      }
      css(boxes[2], "height: 50px")
      settled { assertEquals((50 * mason.scale).roundToInt(), last.height) }
      css(root, "display: none")
      settled { assertEquals(View.INVISIBLE, fixed.visibility) }
      css(root, "display: block")
      css(boxes[1], "position: static")
      settled {
        assertEquals(View.VISIBLE, fixed.visibility)
        assertEquals(boxes, List(root.childCount) { root.getChildAt(it) })
        assertEquals(2 * at40, last.top)
      }
    }
  }
}
