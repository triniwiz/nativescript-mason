package org.nativescript.mason.masonkit

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.view.View
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import androidx.core.graphics.createBitmap
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** z-index, stacking contexts and what is on top at a point; the results are Chrome's. */
@RunWith(AndroidJUnit4::class)
class StackingInstrumentedTest {
  private val instr = InstrumentationRegistry.getInstrumentation()

  private inner class Page(val scenario: ActivityScenario<BenchmarkActivity>, val activity: Activity, val scrolls: Boolean) {
    lateinit var root: Element

    fun box(css: String, color: Int, vararg children: Element): Element {
      val mason = Mason.shared
      val view = if (scrolls) mason.createScrollView(activity).also { it.visibleOverflowScrolls = false } else mason.createView(activity)
      assertEquals(css, 0, view.node.style.applyDeclarations(css).size)
      if (color != 0) view.node.style.backgroundColor = color
      children.forEach { view.append(it) }
      return view
    }

    fun show(vararg children: Element) {
      root = box("position: relative; width: 300px; height: 300px", Color.WHITE, *children)
      activity.setContentView(FrameLayout(activity).apply { addView(root as View, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT)) })
    }

    // The element there, which has to be the one painted there and the one a touch would go to.
    fun top(expected: Element, x: Int, y: Int) {
      val scale = Mason.shared.scale
      val view = root as View
      assertSame(expected, root.elementFromPoint(x * scale, y * scale))
      val bitmap: Bitmap = createBitmap(view.width, view.height)
      view.draw(Canvas(bitmap))
      assertEquals("painted at $x, $y", expected.node.style.backgroundColor, bitmap.getPixel((x * scale).toInt(), (y * scale).toInt()))
    }

    fun place(of: Element): List<Int> {
      val at = IntArray(2)
      val from = IntArray(2)
      (of as View).getLocationInWindow(at)
      (root as View).getLocationInWindow(from)
      return listOf(at[0] - from[0], at[1] - from[1], of.width, of.height).map { Math.round(it / Mason.shared.scale) }
    }
  }

  // Runs each step after the layout the one before it asked for.
  private fun page(vararg steps: Page.() -> Unit) {
    for (scrolls in listOf(false, true)) {
      ActivityScenario.launch(BenchmarkActivity::class.java).use { scenario ->
        lateinit var page: Page
        scenario.onActivity { page = Page(scenario, it, scrolls) }
        for (step in steps) {
          instr.runOnMainSync { page.step() }
          instr.waitForIdleSync()
        }
      }
    }
  }

  @Test
  fun positionedBoxesAreOverLaterPlainOnes() {
    lateinit var over: Element
    lateinit var later: Element
    page({
      over = box("position: relative; height: 40px", Color.RED)
      show(over, box("height: 40px; margin-top: -40px", Color.GREEN))
    }, {
      top(over, 10, 10)
      later = box("position: relative; height: 40px; margin-top: -40px", Color.BLUE)
      root.append(later)
    }, { top(later, 10, 10) })
  }

  @Test
  fun zIndexNeedsAPositionOrAFlexParent() {
    lateinit var first: Element
    lateinit var second: Element
    page({
      first = box("z-index: 5; height: 40px", Color.RED)
      second = box("height: 40px; margin-top: -40px", Color.GREEN)
      show(first, second)
    }, {
      top(second, 10, 10)
      root.style.applyDeclarations("display: flex; flex-direction: column")
    }, { top(first, 10, 10) })
  }

  @Test
  fun aMenuIsOverWhatFollowsItsParent() {
    lateinit var menu: Element
    lateinit var bar: Element
    lateinit var content: Element
    page({
      menu = box("position: absolute; top: 30px; left: 5px; width: 100px; height: 60px; z-index: 10", Color.RED)
      bar = box("position: relative; height: 40px", Color.GREEN, menu)
      content = box("position: relative; height: 100px", Color.BLUE)
      show(box("height: 10px", 0), bar, content)
    }, {
      top(menu, 20, 70)
      assertEquals(listOf(5, 40, 100, 60), place(menu))
      assertSame(bar.node, menu.node.parent)
      bar.style.applyDeclarations("margin-top: 20px")
    }, {
      assertEquals(listOf(5, 60, 100, 60), place(menu))
      menu.style.applyDeclarations("display: none")
    }, {
      top(content, 20, 90)
      menu.style.applyDeclarations("display: block")
    }, {
      top(menu, 20, 90)
      menu.style.applyDeclarations("z-index: auto")
    }, {
      assertSame(bar, (menu as View).parent)
      assertEquals(listOf(5, 60, 100, 60), place(menu))
      top(content, 20, 90)
    })
  }

  @Test
  fun aContextKeepsItsBoxes() {
    for (css in listOf("z-index: 0", "isolation: isolate", "opacity", "transform")) {
      lateinit var menu: Element
      lateinit var bar: Element
      lateinit var content: Element
      page({
        menu = box("position: absolute; top: 30px; left: 5px; width: 100px; height: 60px; z-index: 10", Color.RED)
        bar = box("position: relative; height: 40px; " + if (css.contains(":")) css else "", Color.GREEN, menu)
        if (css == "opacity") (bar as View).alpha = 0.9f
        if (css == "transform") bar.style.transform = "translateX(1px)"
        content = box("position: relative; height: 100px", Color.BLUE)
        show(bar, content)
      }, {
        assertSame(css, bar, (menu as View).parent)
        top(content, 20, 60)
      })
    }
  }

  @Test
  fun aNegativeZIndexIsBehindItsParent() {
    lateinit var glow: Element
    lateinit var tile: Element
    page({
      glow = box("position: absolute; inset: -4px; z-index: -1", Color.RED)
      tile = box("position: relative; height: 40px; margin: 10px", Color.GREEN, glow)
      show(tile)
    }, {
      top(tile, 20, 20)
      top(glow, 8, 8)
      tile.style.applyDeclarations("isolation: isolate")
    }, {
      assertSame(tile, (glow as View).parent)
      top(glow, 20, 20)
    })
  }

  @Test
  fun removingTheParentTakesTheMenuAlong() {
    lateinit var menu: Element
    lateinit var bar: Element
    lateinit var content: Element
    page({
      menu = box("position: absolute; top: 30px; left: 5px; width: 100px; height: 60px; z-index: 10", Color.RED)
      bar = box("position: relative; height: 40px", Color.GREEN, menu)
      content = box("position: relative; height: 100px", Color.BLUE)
      show(bar, content)
    }, { bar.node.parent!!.removeChild(bar.node) }, {
      top(content, 20, 50)
      assertNotSame(root, (menu as View).parent)
      root.append(bar)
    }, { top(menu, 20, 135) })
  }

  @Test
  fun theElementAtLooseTextIsItsParent() {
    lateinit var tile: Element
    page({
      tile = box("height: 40px", 0)
      tile.append("text")
      show(tile)
    }, { assertSame(tile, root.elementFromPoint(5f, 5f)) })
  }

  private fun Page.colorAt(x: Int, y: Int): Int {
    val scale = Mason.shared.scale
    val view = root as View
    val bitmap = createBitmap(view.width, view.height)
    view.draw(Canvas(bitmap))
    return bitmap.getPixel((x * scale).toInt(), (y * scale).toInt())
  }

  private fun assertNear(expected: Int, color: Int) {
    val apart = listOf(0, 8, 16).maxOf { kotlin.math.abs((expected shr it and 0xff) - (color shr it and 0xff)) }
    assertTrue("${Integer.toHexString(expected)} but was ${Integer.toHexString(color)}", apart <= 2)
  }

  @Test
  fun aBlendedBoxMixesWithWhatItsContextPaintedBefore() {
    lateinit var bar: Element
    page({
      val blended = box("width: 100px; height: 60px; mix-blend-mode: multiply", Color.YELLOW)
      bar = box("height: 40px", Color.CYAN, blended)
      show(bar)
    }, {
      assertEquals(Color.GREEN, colorAt(10, 10))
      assertEquals("past its parent, over the white page", Color.YELLOW, colorAt(10, 50))
      bar.style.applyDeclarations("isolation: isolate")
    }, {
      assertEquals(Color.GREEN, colorAt(10, 10))
      assertEquals(Color.YELLOW, colorAt(10, 50))
      bar.style.backgroundColor = Color.TRANSPARENT
    }, { assertEquals("nothing to mix with", Color.YELLOW, colorAt(10, 10)) })
  }

  @Test
  fun boxesOverABlendedOneStayOverIt() {
    lateinit var over: Element
    page({
      val blended = box("width: 100px; height: 60px; mix-blend-mode: multiply", Color.YELLOW)
      over = box("position: relative; height: 40px", Color.RED)
      show(box("height: 40px", Color.CYAN, blended), over)
    }, {
      assertEquals(Color.GREEN, colorAt(10, 10))
      top(over, 10, 50)
    })
  }

  @Test
  fun opacityFadesTheShadowAndWhatSticksOut() {
    lateinit var tile: Element
    page({
      val badge = box("position: absolute; left: 90px; top: 0; width: 30px; height: 10px", Color.BLUE)
      tile = box("position: relative; margin: 20px; width: 100px; height: 40px", Color.RED, badge)
      tile.style.boxShadow = "0 0 0 10px black"
      show(tile)
    }, {
      assertEquals(Color.BLACK, colorAt(15, 40))
      (tile as View).alpha = 0.5f
    }, {
      assertEquals(0.5f, (tile as View).alpha)
      assertNear(Color.rgb(127, 127, 127), colorAt(15, 40))
      assertNear(Color.rgb(127, 127, 255), colorAt(135, 25))
      (tile as View).alpha = 0f
    }, {
      assertEquals(Color.WHITE, colorAt(15, 40))
      assertEquals(Color.WHITE, colorAt(135, 25))
      (tile as View).alpha = 1f
    }, {
      // The platform clips the first software drawing after an alpha of 0.
      colorAt(0, 0)
      assertEquals(Color.BLACK, colorAt(15, 40))
      assertEquals(Color.BLUE, colorAt(135, 25))
    })
  }

  @Test
  fun aShadowTurnsWithItsElement() {
    page({
      val tile = box("margin: 100px; width: 100px; height: 20px", Color.RED)
      tile.style.boxShadow = "0 0 0 5px black"
      tile.style.transform = "rotate(90deg)"
      show(tile)
    }, {
      assertEquals(Color.BLACK, colorAt(150, 57))
      assertEquals(Color.WHITE, colorAt(97, 110))
    })
  }

  @Test
  fun anAutoBoxThatOverflowsClips() {
    page({
      show(box("width: 50px; height: 40px; overflow: auto", Color.RED, box("width: 80px; height: 40px", Color.BLUE)))
    }, {
      assertEquals(Color.BLUE, colorAt(40, 10))
      assertEquals(Color.WHITE, colorAt(60, 10))
    })
  }
}
