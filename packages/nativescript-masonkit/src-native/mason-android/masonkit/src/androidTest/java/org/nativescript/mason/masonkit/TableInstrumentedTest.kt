package org.nativescript.mason.masonkit

import android.view.MotionEvent
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test
import org.junit.runner.RunWith

/** Mirrors `TableTests.swift`; keep the two in step. */
@RunWith(AndroidJUnit4::class)
class TableInstrumentedTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val mason = Mason.shared

  private fun show(html: String): View {
    val root = mason.createView(instrumentation.targetContext)
    root.innerHTML = html
    val tree = root.computeAndLayout(300f * mason.scale, -1f)
    if (tree.nodeCount > 0) root.applyLayoutFlat(root.node, tree)
    return root
  }

  private fun css(px: Float) = px / mason.scale

  @Test
  fun markupMakesATable() = instrumentation.runOnMainSync {
    val root = show(
      """
      <table>
        <tr> <th style="width: 50px; height: 24px">a <td style="width: 30px; height: 24px">b <td rowspan="0">c
        <tr> <td colspan="2" style="height: 30px"> </td> </tr>
      </table>
      <p>after</p>
      """
    )
    val table = root.node.getChildren().first { it.view is View && !it.isAnonymous }
    val rows = table.getChildren()
    assertEquals(listOf(3, 1), rows.map { it.getChildren().size })
    val first = rows[0].getChildren()
    val second = rows[1].getChildren()
    // Sizes include the padding; 2px between the cells and around them.
    assertEquals(50f, css(first[0].computedWidth), 0.5f)
    assertEquals(24f, css(first[0].computedHeight), 0.5f)
    assertEquals(2f, css(first[1].computedX - first[0].computedX - first[0].computedWidth), 0.5f)
    assertEquals(82f, css(second[0].computedWidth), 0.5f)
    assertEquals(56f, css(first[2].computedHeight), 0.5f)
    assertEquals(60f, css(table.computedHeight), 0.5f)
  }

  @Test
  fun aRowPaintsBehindItsCellsOnly() = instrumentation.runOnMainSync {
    val cell = "<td style=\"width: 20px; height: 20px\"></td>"
    val root = show("<table><tr style=\"background-color: red\">$cell$cell</tr></table>")
    val row = root.node.getChildren()[0].getChildren()[0]
    val cells = row.style.tableBackdrop()!!.map { css(it) }
    listOf(0f, 0f, 20f, 20f, 22f, 0f, 20f, 20f).zip(cells).forEach { (expected, actual) ->
      assertEquals(expected, actual, 0.5f)
    }
    assertEquals(8, cells.size)
    assertNull(root.style.tableBackdrop())
  }

  @Test
  fun aRowIsNeverHit() = instrumentation.runOnMainSync {
    val size = "style=\"width: 20px; height: 20px\""
    val root = show("<table><tr><td rowspan=\"2\" $size></td><td $size></td></tr><tr style=\"background-color: red\"><td $size></td></tr></table>")
    val table = root.node.getChildren()[0]
    val (first, second) = table.getChildren()
    fun hit(x: Float) = HitTesting.elementFromPoint(root, x * mason.scale, 35f * mason.scale)
    // The second row's box covers the lower half of the spanning cell.
    assertSame(first.getChildren()[0].view, hit(12f))
    assertSame(second.getChildren()[0].view, hit(34f))
    assertSame(table.view, hit(23f))
  }

  @Test
  fun aSpanningCellTakesTapsBelowItsRow() = instrumentation.runOnMainSync {
    val size = "style=\"width: 20px; height: 20px\""
    val root = show("<table><tr><td rowspan=\"2\" $size></td><td $size></td></tr><tr><td $size></td></tr></table>")
    val spanning = root.node.getChildren()[0].getChildren()[0].getChildren()[0].view as android.view.View
    var taps = 0
    spanning.setOnTouchListener { _, ev -> if (ev.actionMasked == MotionEvent.ACTION_DOWN) taps++; true }
    val at = android.os.SystemClock.uptimeMillis()
    for (y in listOf(10f, 35f)) {
      val down = MotionEvent.obtain(at, at, MotionEvent.ACTION_DOWN, 12f * mason.scale, y * mason.scale, 0)
      root.dispatchTouchEvent(down)
      down.recycle()
    }
    assertEquals(2, taps)
  }

  @Test
  fun mixedTextInAShrunkBoxStaysOnOneLine() = instrumentation.runOnMainSync {
    val root = show(
      "<div style=\"display: flex\"><div>text <b>bold</b> and <i>more</i></div></div>" +
        "<div style=\"display: flex\"><div>text</div></div>"
    )
    val (mixed, plain) = root.node.getChildren().map { it.getChildren()[0].computedHeight }
    assertEquals(css(plain), css(mixed), 1f)
  }

  @Test
  fun cellsAndItemsLineUpOnTheirFirstBaseline() = instrumentation.runOnMainSync {
    val big = "font-size: 40px"
    val root = show(
      "<div style=\"display: flex; align-items: baseline\"><div>in</div><div style=\"$big\">big<br>more</div></div>" +
        "<div style=\"display: table\"><div style=\"display: table-row\">" +
        "<div style=\"display: table-cell\">in</div><div style=\"display: table-cell; $big\">big<br>more</div></div></div>"
    )
    val (flex, table) = root.node.getChildren()
    val flexTop = css(flex.getChildren()[0].computedY)
    // The big text's first line leaves about this much above the small one's.
    assertEquals(24f, flexTop, 3f)
    val cell = table.getChildren()[0].getChildren()[0]
    assertEquals(css(table.computedHeight), css(cell.computedHeight), 0.5f)
    assertEquals(flexTop, css(cell.getChildren()[0].layoutParent!!.computedY), 1f)
  }

  @Test
  fun aLineGrowsForTallerTextOnIt() = instrumentation.runOnMainSync {
    fun heightOf(html: String) = css(show("<div style=\"width: 120px\">$html</div>").node.getChildren()[0].computedHeight)
    val small = heightOf("text")
    val big = heightOf("<span style=\"font-size: 28px\">text</span>")
    assertEquals(big, heightOf("text <span style=\"font-size: 28px\">big</span>"), 1f)
    assertEquals(big + small, heightOf("text <span style=\"font-size: 28px\">big</span><br>more text"), 1.5f)
    assertEquals(40f + small, heightOf("text <span style=\"line-height: 40px\">tall</span><br>more"), 1.5f)
  }
}
