package org.nativescript.mason.masonkit

import android.view.View.MeasureSpec
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.FlexDirection

/** A data-bound row's root fills the row like a block-level box and keeps its margins. */
@RunWith(AndroidJUnit4::class)
class ListRowInstrumentedTest {

  private fun margin(value: Float) = LengthPercentageAuto.Points(value)

  @Test
  fun aFlexRowFillsTheRowInsideItsMargins() {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    val mason = Mason()

    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      val row = mason.createView(context)
      row.style.display = Display.Flex
      row.style.flexDirection = FlexDirection.Column
      row.style.margin = Rect(margin(6f), margin(12f), margin(6f), margin(12f))
      val child = mason.createView(context)
      child.style.size = Size(Dimension.Points(50f), Dimension.Points(20f))
      row.addView(child)

      val container = ListView.ItemContainer(context)
      container.content = row
      container.measure(
        MeasureSpec.makeMeasureSpec(400, MeasureSpec.AT_MOST),
        MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
      )
      container.layout(0, 0, container.measuredWidth, container.measuredHeight)

      val node = row.node
      val left = node.computedMarginLeft.toInt()
      val right = node.computedMarginRight.toInt()
      val top = node.computedMarginTop.toInt()
      val bottom = node.computedMarginBottom.toInt()
      assertTrue("margins resolve", left > 0 && top > 0)

      assertEquals(400, container.measuredWidth)
      assertEquals(400 - left - right, row.measuredWidth)
      assertEquals(top + row.measuredHeight + bottom, container.measuredHeight)
      assertEquals(left, row.left)
      assertEquals(top, row.top)
    }
  }

  @Test
  fun aRowTakenOutOfItsContainerNoLongerStretches() {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    val mason = Mason()

    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      val row = mason.createView(context)
      row.style.display = Display.Flex
      val container = ListView.ItemContainer(context)
      container.content = row
      assertTrue(row.node.stretchRoot)
      container.content = null
      assertFalse(row.node.stretchRoot)
    }
  }

  @Test
  fun aStaticRowFillsTheRowInsideItsMargins() {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    val mason = Mason()

    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      val list = mason.createListView(context)
      val row = mason.createView(context)
      row.style.display = Display.Flex
      row.style.margin = Rect(margin(6f), margin(12f), margin(6f), margin(12f))
      val child = mason.createView(context)
      child.style.size = Size(Dimension.Points(50f), Dimension.Points(20f))
      row.addView(child)
      list.addStaticView(row)

      list.measure(
        MeasureSpec.makeMeasureSpec(400, MeasureSpec.EXACTLY),
        MeasureSpec.makeMeasureSpec(800, MeasureSpec.EXACTLY)
      )
      list.layout(0, 0, 400, 800)

      val container = list.list.getChildAt(0) as ListView.ItemContainer
      assertSame(row, container.content)
      val node = row.node
      val left = node.computedMarginLeft.toInt()
      val top = node.computedMarginTop.toInt()
      assertTrue("margins resolve", left > 0 && top > 0)
      assertEquals(container.width - left - node.computedMarginRight.toInt(), row.width)
      assertEquals(top + row.height + node.computedMarginBottom.toInt(), container.height)
      assertEquals(left, row.left)
      assertEquals(top, row.top)

      list.removeStaticView(row)
      assertNull(row.parent)
      assertFalse(row.node.stretchRoot)
    }
  }
}
