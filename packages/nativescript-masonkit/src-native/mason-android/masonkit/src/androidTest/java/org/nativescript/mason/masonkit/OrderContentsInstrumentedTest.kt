package org.nativescript.mason.masonkit

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.Overflow

/** CSS `order` and `display: contents` on native views. */
@RunWith(AndroidJUnit4::class)
class OrderContentsInstrumentedTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val mason = Mason()

  private fun box(width: Float, height: Float = 10f): View = mason.createView(instrumentation.targetContext).apply {
    style.size = Size(Dimension.Points(width), Dimension.Points(height))
  }

  private fun flexRoot(vararg children: View): View = box(200f, 50f).apply {
    style.display = Display.Flex
    children.forEach { append(it) }
  }

  private fun layout(root: View) {
    val exact = { size: Int -> android.view.View.MeasureSpec.makeMeasureSpec(size, android.view.View.MeasureSpec.EXACTLY) }
    root.requestLayout()
    root.measure(exact(200), exact(50))
    root.layout(0, 0, 200, 50)
  }

  private fun pixel(view: View, x: Int, y: Int): Int {
    val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
    view.draw(Canvas(bitmap))
    return bitmap.getPixel(x, y)
  }

  @Test
  fun orderMovesItemsWithoutMovingViews() = instrumentation.runOnMainSync {
    val items = listOf(box(10f), box(20f), box(30f))
    val root = flexRoot(*items.toTypedArray())
    items[2].style.order = -1
    layout(root)
    assertEquals(listOf(30, 40, 0), items.map { it.left })
    assertEquals(items, List(3) { root.getChildAt(it) })
  }

  @Test
  fun maxWidthTakesASizingKeyword() = instrumentation.runOnMainSync {
    val item = box(150f)
    item.append(box(40f))
    val root = flexRoot(item)
    item.style.maxWidth = Dimension.MaxContent
    layout(root)
    assertEquals(40, item.width)
  }

  @Test
  fun contentsLaysOutItsChildrenInItsParentAndDrawsNothing() = instrumentation.runOnMainSync {
    val wrapper = box(100f, 100f)
    val first = box(10f)
    val child = box(20f)
    val last = box(30f)
    wrapper.style.display = Display.Contents
    wrapper.style.backgroundColor = Color.RED
    wrapper.style.setPadding(9f, 9f, 9f, 9f)
    wrapper.style.overflow = Point(Overflow.Hidden, Overflow.Hidden)
    wrapper.append(child)
    val root = flexRoot(first, wrapper, last)
    layout(root)

    assertEquals(Display.Contents, wrapper.style.display)
    assertEquals(10, wrapper.left + child.left)
    assertEquals(0, wrapper.top + child.top)
    assertEquals(30, last.left)
    assertEquals(0, pixel(wrapper, 5, 20))
    assertSame(child.node, HitTesting.pointerTarget(root, 15f, 5f))
    assertSame(root.node, HitTesting.pointerTarget(root, 150f, 40f))

    wrapper.style.display = Display.Block
    layout(root)
    assertEquals(110, last.left)
    assertEquals(Color.RED, pixel(wrapper, 50, 40))
  }
}
