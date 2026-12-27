package org.nativescript.mason.masonkit

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.BoxSizing
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.FlexDirection
import org.nativescript.mason.masonkit.enums.Overflow

/** Overflow clips at the padding box: content shows in the padding, never over the border. */
@RunWith(AndroidJUnit4::class)
class OverflowClipInstrumentedTest {
  private val instr = InstrumentationRegistry.getInstrumentation()

  /** A 300x100 row with 40px of padding at each side, holding a blue child 900px wide. */
  private fun render(
    nested: Boolean, scroller: Boolean, overflow: Point<Overflow>, border: Float = 0f, childHeight: Float = 40f,
    scrollX: Int = 0
  ): Bitmap {
    val bitmap = Bitmap.createBitmap(300, 100, Bitmap.Config.ARGB_8888)
    ActivityScenario.launch(BenchmarkActivity::class.java).use { scenario ->
      lateinit var box: View
      scenario.onActivity { activity ->
        val host = FrameLayout(activity)
        activity.setContentView(host)
        val mason = Mason()
        box = if (scroller) mason.createScrollView(activity) else mason.createView(activity)
        val style = (box as Element).style
        style.boxSizing = BoxSizing.BorderBox
        style.display = Display.Flex
        style.flexDirection = FlexDirection.Row
        style.overflow = overflow
        style.background = "white"
        style.setPadding(40f, 20f, 40f, 20f)
        if (border > 0f) {
          val width = LengthPercentage.Points(border)
          style.border = "1px solid red"
          style.borderWidth = Rect(width, width, width, width)
        }
        style.setSizePoints(300f, 100f)
        val child = mason.createView(activity)
        child.setSize(900f, childHeight)
        child.style.flexShrink = 0f
        child.style.background = "blue"
        (box as ViewGroup).addView(child)
        val root = if (nested) mason.createView(activity).apply { addView(box) } else box
        host.addView(root, FrameLayout.LayoutParams(300, 100))
      }
      instr.waitForIdleSync()
      instr.runOnMainSync {
        if (scrollX > 0) (box as Scroll).scrollTo(scrollX, 0)
        // Through the parent: a view's own scroll offset is applied by whoever draws it.
        (box.parent as View).draw(Canvas(bitmap))
      }
    }
    return bitmap
  }

  /** As a child of a Mason view, and as the root of its own layout. */
  private fun both(check: (nested: Boolean) -> Unit) {
    check(true)
    check(false)
  }

  private fun assertRow(bitmap: Bitmap, y: Int, vararg expected: Pair<Int, Int>) {
    for ((x, color) in expected) {
      assertEquals("pixel at $x,$y", Integer.toHexString(color), Integer.toHexString(bitmap.getPixel(x, y)))
    }
  }

  @Test
  fun paddedAutoRowShowsItsContentUpToTheEdges() = both { nested ->
    val auto = Point(Overflow.Auto, Overflow.Hidden)
    assertRow(render(nested, true, auto), 50, 2 to Color.WHITE, 38 to Color.WHITE, 42 to Color.BLUE, 262 to Color.BLUE, 297 to Color.BLUE)
    assertRow(render(nested, true, auto, scrollX = 200), 50, 2 to Color.BLUE, 38 to Color.BLUE, 150 to Color.BLUE, 262 to Color.BLUE, 297 to Color.BLUE)
  }

  @Test
  fun contentStopsAtTheBorder() = both { nested ->
    val bitmap = render(nested, true, Point(Overflow.Auto, Overflow.Hidden), border = 10f, scrollX = 200)
    assertRow(bitmap, 50, 4 to Color.RED, 14 to Color.BLUE, 150 to Color.BLUE, 285 to Color.BLUE, 295 to Color.RED)
  }

  @Test
  fun hiddenBoxClipsAtThePaddingBoxOnBothAxes() = both { nested ->
    val bitmap = render(nested, false, Point(Overflow.Hidden, Overflow.Hidden), border = 10f, childHeight = 400f)
    assertRow(bitmap, 50, 20 to Color.WHITE, 60 to Color.BLUE, 285 to Color.BLUE, 295 to Color.RED)
    assertRow(bitmap, 85, 60 to Color.BLUE)
    assertRow(bitmap, 95, 60 to Color.RED)
  }
}
