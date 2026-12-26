package org.nativescript.mason.masonkit

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.Overflow
import org.nativescript.mason.masonkit.enums.Position

/** CSS `outline` on native views. */
@RunWith(AndroidJUnit4::class)
class OutlineInstrumentedTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val mason = Mason()

  private fun box(width: Float, height: Float): View = mason.createView(instrumentation.targetContext).apply {
    style.size = Size(Dimension.Points(width), Dimension.Points(height))
  }

  private fun View.set(property: Int, value: String) = assertTrue(value, style.applyStyle(property, value))

  /** The color at each point, by name: "." where nothing is drawn, "?" for any other. */
  private fun render(root: View, vararg points: Pair<Int, Int>): List<String> {
    val exact = android.view.View.MeasureSpec.makeMeasureSpec(100, android.view.View.MeasureSpec.EXACTLY)
    root.requestLayout()
    root.measure(exact, exact)
    root.layout(0, 0, 100, 100)
    val bitmap = Bitmap.createBitmap(100, 100, Bitmap.Config.ARGB_8888)
    root.draw(Canvas(bitmap))
    return points.map { (x, y) ->
      when (bitmap.getPixel(x, y)) {
        0 -> "."
        Color.RED -> "red"
        Color.GREEN -> "green"
        Color.BLUE -> "blue"
        else -> "?"
      }
    }
  }

  private fun centered(root: View) = box(20f, 20f).also {
    it.set(StyleWrite.Property.MARGIN, "20dppx")
    root.append(it)
  }

  @Test
  fun drawsAroundAClippedBoxWithoutTakingSpace() = instrumentation.runOnMainSync {
    val root = box(100f, 100f)
    val item = centered(root)
    item.style.overflow = Point(Overflow.Hidden, Overflow.Hidden)
    item.set(StyleWrite.Property.OUTLINE, "4dppx solid red")
    val next = box(20f, 20f)
    root.append(next)
    assertEquals(
      listOf("red", "red", "red", "red", ".", ".", "."),
      render(root, 30 to 18, 18 to 30, 30 to 41, 41 to 30, 30 to 14, 30 to 22, 45 to 30)
    )
    assertEquals(60, next.top)
    item.set(StyleWrite.Property.OUTLINE_OFFSET, "3dppx")
    assertEquals(listOf(".", "red"), render(root, 30 to 18, 30 to 15))
    item.set(StyleWrite.Property.OUTLINE_OFFSET, "-6dppx")
    assertEquals(listOf(".", "red"), render(root, 30 to 18, 30 to 24))
    item.set(StyleWrite.Property.OUTLINE_STYLE, "none")
    assertEquals(listOf("."), render(root, 30 to 24))
  }

  @Test
  fun paintsOverTheNextSiblingButUnderAPositionedOne() = instrumentation.runOnMainSync {
    val root = box(100f, 100f)
    val item = box(100f, 20f)
    item.set(StyleWrite.Property.OUTLINE, "4dppx solid red")
    val next = box(100f, 20f).apply { style.backgroundColor = Color.BLUE }
    val over = box(20f, 100f).apply {
      style.position = Position.Absolute
      style.backgroundColor = Color.GREEN
      set(StyleWrite.Property.INSET, "0 auto auto 0")
    }
    listOf(item, next, over).forEach { root.append(it) }
    assertEquals(listOf("red", "blue", "green"), render(root, 50 to 22, 50 to 30, 10 to 22))
  }

  @Test
  fun followsAPseudoClass() = instrumentation.runOnMainSync {
    val root = box(100f, 100f)
    val item = centered(root)
    assertTrue(item.node.applyPseudoStyle(PseudoState.ACTIVE.mask, StyleWrite.Property.OUTLINE, "4dppx solid red"))
    Node.markPseudoSet(item.node.getPseudoBuffer(PseudoState.ACTIVE.mask), StateKeys.OUTLINE)
    assertEquals(listOf("."), render(root, 30 to 18))
    item.node.setPseudo(PseudoState.ACTIVE, true)
    assertEquals(listOf("red"), render(root, 30 to 18))
  }

  @Test
  fun drawsDoubleAndTwoToneStyles() = instrumentation.runOnMainSync {
    val root = box(100f, 100f)
    val item = centered(root)
    item.set(StyleWrite.Property.OUTLINE, "9dppx double red")
    assertEquals(listOf("red", ".", "red"), render(root, 30 to 12, 30 to 15, 30 to 18))
    item.set(StyleWrite.Property.OUTLINE_STYLE, "inset")
    assertEquals(listOf("?", "red"), render(root, 30 to 15, 30 to 45))
  }
}
