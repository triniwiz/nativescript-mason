package org.nativescript.mason.masonkit

import android.graphics.Canvas
import android.graphics.Color
import androidx.core.graphics.createBitmap
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.Direction
import org.nativescript.mason.masonkit.enums.Display

/** Mirrors `DirectionTests.swift`; keep the two in step. */
@RunWith(AndroidJUnit4::class)
class DirectionInstrumentedTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val mason = Mason.shared
  private val text = "a long line that does not fit in it"

  private fun show(html: String): View {
    val root = mason.createView(instrumentation.targetContext)
    root.innerHTML = html
    return layOut(root)
  }

  private fun layOut(root: View): View {
    val tree = root.computeAndLayout(300f * mason.scale, -1f)
    if (tree.nodeCount > 0) root.applyLayoutFlat(root.node, tree)
    return root
  }

  /** The first and last column of dark pixels across the lines [y], in dips, from [left] to [right]. */
  private fun ink(root: View, y: IntRange, left: Float = 0f, right: Float = 300f): Pair<Float, Float>? {
    val scale = mason.scale
    val bitmap = createBitmap((300 * scale).toInt(), (y.count() * scale).toInt())
    val canvas = Canvas(bitmap)
    canvas.drawColor(Color.WHITE)
    canvas.translate(0f, -y.first * scale)
    root.draw(canvas)
    val columns = ((left * scale).toInt() until minOf(bitmap.width, (right * scale).toInt())).filter { x ->
      (0 until bitmap.height).any { Color.red(bitmap.getPixel(x, it)) < 128 }
    }
    if (columns.isEmpty()) return null
    return columns.first() / scale to columns.last() / scale
  }

  @Test
  fun looseTextStartsAtTheInheritedSide() = instrumentation.runOnMainSync {
    val root = show(
      "<div style=\"direction: rtl\"><div style=\"height: 20px\">text</div>" +
        "<div style=\"height: 20px; text-align: end\">text</div>" +
        "<div style=\"height: 20px; direction: ltr\">text</div></div>"
    )
    assertTrue(ink(root, 0..19)!!.second > 295)
    assertTrue(ink(root, 20..39)!!.first < 5)
    assertTrue(ink(root, 40..59)!!.first < 5)
  }

  @Test
  fun unwrappedTextStartsAtTheRightAndSticksOutLeft() = instrumentation.runOnMainSync {
    val style = "margin: 0; height: 20px; width: 100px; white-space: nowrap"
    val root = show(
      "<div style=\"padding-left: 100px\"><p style=\"$style; direction: rtl\">$text</p>" +
        "<p style=\"$style; overflow: hidden; direction: rtl\">$text</p>" +
        "<p style=\"$style\">$text</p><p style=\"$style; text-align: right\">$text</p></div>"
    )
    val out = ink(root, 0..19)!!
    assertTrue(out.first < 60)
    assertEquals(198f, out.second, 3f)
    val cut = ink(root, 20..39)!!
    assertEquals(100f, cut.first, 3f)
    assertEquals(198f, cut.second, 3f)
    for (y in listOf(40..59, 60..79)) {
      val ltr = ink(root, y)!!
      assertEquals(101f, ltr.first, 3f)
      assertTrue(ltr.second > 240)
    }
  }

  @Test
  fun looseTextEndsInItsBlocksEllipsis() = instrumentation.runOnMainSync {
    val style = "height: 20px; width: 100px; white-space: nowrap; overflow: hidden"
    val wide = "W".repeat(22)
    val root = show("<div style=\"$style; text-overflow: ellipsis\">$wide</div><div style=\"$style\">$wide</div>")
    // The dots sit on the baseline, so the top of the last columns is empty.
    assertTrue(ink(root, 5..11)!!.second < 90)
    assertTrue(ink(root, 25..31)!!.second > 95)
  }

  @Test
  fun justifiedLinesFillTheirBox() = instrumentation.runOnMainSync {
    val root = show(
      "<p style=\"margin: 0; width: 200px; line-height: 20px; direction: rtl; text-align: justify\">" +
        "justified text goes over more than one line and ends short</p>"
    )
    val first = ink(root, 0..19)!!
    assertTrue(first.first < 4)
    assertTrue(first.second > 195)
  }

  @Test
  fun markersSitOnTheRight() = instrumentation.runOnMainSync {
    val root = show(
      "<div style=\"direction: rtl\"><ul style=\"margin: 0; padding: 0 40px 0 0\">" +
        "<li style=\"height: 20px\">item</li></ul></div>"
    )
    val marker = ink(root, 0..19)!!
    assertTrue(marker.second > 262)
    assertTrue(marker.second < 285)
  }

  @Test
  fun fieldsFollowTheInheritedDirection() = instrumentation.runOnMainSync {
    val root = mason.createView(instrumentation.targetContext)
    val input = mason.createInput(instrumentation.targetContext)
    val area = mason.createTextArea(instrumentation.targetContext)
    for (field in listOf<Element>(input, area)) {
      field.style.size = Size(Dimension.Points(200f * mason.scale), Dimension.Points(30f * mason.scale))
      field.style.display = Display.Block
      root.append(field)
    }
    input.value = "abc."
    area.value = "abc."
    layOut(root)
    for (y in listOf(4..25, 34..55)) assertTrue(ink(root, y, 4f, 196f)!!.second < 60)
    root.style.direction = Direction.RTL
    layOut(root)
    // Before the next frame in a window.
    input.textInput.bringPointIntoView(0)
    for (y in listOf(4..25, 34..55)) assertTrue(ink(root, y, 104f, 296f)!!.first > 240)
  }
}
