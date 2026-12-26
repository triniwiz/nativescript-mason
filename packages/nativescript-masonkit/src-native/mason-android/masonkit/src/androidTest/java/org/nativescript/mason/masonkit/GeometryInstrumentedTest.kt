package org.nativescript.mason.masonkit

import android.view.View.MeasureSpec
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.Position
import org.nativescript.mason.masonkit.enums.TextType

/** Mirrors `GeometryTests.swift`; keep the two in step. */
@RunWith(AndroidJUnit4::class)
class GeometryInstrumentedTest {
  private val context = InstrumentationRegistry.getInstrumentation().targetContext
  private val density = context.resources.displayMetrics.density
  private val mason = Mason().apply { setDeviceScale(density) }

  private fun onMain(block: () -> Unit) = InstrumentationRegistry.getInstrumentation().runOnMainSync(block)

  private fun show(root: View) {
    val width = (400 * density).toInt()
    root.computeAndLayout(width.toFloat(), 700 * density)
    root.measure(MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec((700 * density).toInt(), MeasureSpec.EXACTLY))
    root.layout(0, 0, root.measuredWidth, root.measuredHeight)
  }

  private fun box(view: android.view.View, from: android.view.View?) =
    Geometry.offsetBox(view, from).split(" ").map { it.toFloat() }

  private fun assertNear(expected: List<Float>, actual: List<Float>) =
    expected.zip(actual).forEach { (a, b) -> assertEquals("$expected / $actual", a, b, 1f) }

  @Test
  fun offsetsCountFromThePaddingEdgeOfAnAncestor() = onMain {
    val root = mason.createView(context)
    val outer = mason.createView(context).apply {
      style.border = "2 solid black"
      style.paddingCss = "5"
    }
    val item = mason.createView(context).apply { style.setSizeHeight(100 * density, 1) }
    outer.append(item)
    root.append(outer)
    show(root)
    assertNear(listOf(5f, 5f), box(item, outer))
    assertNear(listOf(7f, 7f), box(item, null))
    val own = box(outer, null)
    assertNear(List(4) { 2f } + List(4) { 5f }, own.subList(4, 12))
    item.rotation = 90f
    assertEquals(box(item, outer)[3], 100f, 1f)
    assertEquals("", Geometry.clientRects(item))
  }

  @Test
  fun aBoxWithoutASizeIsHitThroughWhatOverflowsIt() = onMain {
    val root = mason.createView(context)
    val empty = mason.createView(context).apply {
      style.setSizeHeight(0f, 1)
      style.position = Position.Relative
      style.zIndex = 1
    }
    val under = mason.createView(context).apply { style.setSizeHeight(50 * density, 1) }
    val item = mason.createView(context).apply { style.setSizeHeight(20 * density, 1) }
    empty.append(item)
    root.append(empty)
    root.append(under)
    show(root)
    assertEquals(listOf(1, 0), listOf(root.paintedAt(0), root.paintedAt(1)))
    assertEquals(item, root.elementFromPoint(5f, 10 * density))
    assertEquals(under, root.elementFromPoint(5f, 30 * density))
  }

  @Test
  fun anInlineElementHasABoxForEachLine() = onMain {
    val root = mason.createView(context)
    val text = mason.createTextView(context, TextType.P)
    text.style.setSizeWidth(150 * density, 1)
    text.append("Some words ")
    val inside = mason.createTextView(context, TextType.Span)
    inside.append("a part that is long enough to wrap onto more lines")
    text.append(inside)
    root.append(text)
    show(root)
    val rects = text.inlineRects(inside.node)
    assertTrue("$rects", rects.size > 1 && rects[0].left > 20 * density && rects[1].left < 1 && rects[1].top >= rects[0].bottom - 1)
    val all = box(inside, text)
    assertNear(listOf(0f, rects[0].top / density), all)
    assertEquals(rects.last().bottom / density, all[1] + all[3], 1f)
  }
}
