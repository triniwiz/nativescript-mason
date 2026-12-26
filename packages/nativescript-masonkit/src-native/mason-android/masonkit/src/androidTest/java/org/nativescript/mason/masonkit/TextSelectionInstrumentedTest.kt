package org.nativescript.mason.masonkit

import android.os.SystemClock
import android.view.MotionEvent
import android.widget.FrameLayout
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.TextType

/** Mirrors `TextSelectionTests.swift` and `selection_tests.rs`; keep them in step. */
@RunWith(AndroidJUnit4::class)
class TextSelectionInstrumentedTest {
  private val instr = InstrumentationRegistry.getInstrumentation()

  private class Page(val root: View) {
    val events = ArrayList<String>()
    fun text(data: String, type: TextType = TextType.P, parent: View = root): TextView {
      val text = root.node.mason.createTextView(root.context, type)
      text.append(data)
      parent.append(text)
      return text
    }
  }

  private fun withPage(build: (Page) -> Unit, block: (Page) -> Unit) {
    ActivityScenario.launch(BenchmarkActivity::class.java).use { scenario ->
      lateinit var page: Page
      scenario.onActivity { activity ->
        val host = FrameLayout(activity)
        activity.setContentView(host)
        page = Page(Mason().createView(activity))
        page.root.node.userSelect = UserSelect.TEXT
        for (type in listOf("selectstart", "selectionchange", "click")) page.root.addEventListener(type) { page.events += it.type }
        build(page)
        host.addView(page.root, FrameLayout.LayoutParams(1000, 1400))
      }
      instr.waitForIdleSync()
      block(page)
      instr.runOnMainSync { TextSelection.clear() }
    }
  }

  private var downTime = 0L

  private fun send(page: Page, action: Int, x: Float, y: Float) = instr.runOnMainSync {
    if (action == MotionEvent.ACTION_DOWN) downTime = SystemClock.uptimeMillis()
    val event = MotionEvent.obtain(downTime, SystemClock.uptimeMillis(), action, x, y, 0)
    page.root.dispatchTouchEvent(event)
    event.recycle()
  }

  /** The middle of the character at [at], in the page. */
  private fun point(page: Page, text: TextView, at: Int): Pair<Float, Float> {
    lateinit var point: Pair<Float, Float>
    instr.runOnMainSync {
      val box = text.rangeRects(at, at + 1).first()
      val matrix = Geometry.toRoot(text)
      val back = android.graphics.Matrix().also { Geometry.toRoot(page.root).invert(it) }
      matrix.mapRect(box)
      back.mapRect(box)
      point = box.centerX() to box.centerY()
    }
    return point
  }

  private fun hold(page: Page, text: TextView, at: Int, then: Pair<TextView, Int>? = null): String {
    val (x, y) = point(page, text, at)
    send(page, MotionEvent.ACTION_DOWN, x, y)
    SystemClock.sleep(android.view.ViewConfiguration.getLongPressTimeout() + 150L)
    var end = x to y
    if (then != null) {
      end = point(page, then.first, then.second)
      send(page, MotionEvent.ACTION_MOVE, end.first, end.second)
    }
    send(page, MotionEvent.ACTION_UP, end.first, end.second)
    return selection()
  }

  private fun selection(): String {
    var text = ""
    instr.runOnMainSync { text = TextSelection.text() }
    instr.waitForIdleSync()
    return text
  }

  @Test
  fun aLongPressSelectsAWordAndDraggingMore() {
    lateinit var first: TextView
    lateinit var last: TextView
    withPage({
      first = it.text("Hello wide world")
      it.text("Second paragraph")
      last = it.text("Third one")
    }) { page ->
      assertEquals("wide", hold(page, first, 7))
      assertEquals(listOf("selectstart", "selectionchange"), page.events)
      assertEquals(4, TextSelection.rects().split(" ").size)
      assertEquals("wide world\nSecond paragraph\nThird", hold(page, first, 7, last to 2))
      assertEquals("Hello wide world\nSecond paragraph\nThird", hold(page, last, 2, first to 1))
      // A tap drops the selection and is still a click.
      page.events.clear()
      val (x, y) = point(page, last, 7)
      send(page, MotionEvent.ACTION_DOWN, x, y)
      send(page, MotionEvent.ACTION_UP, x, y)
      assertEquals("", selection())
      assertTrue(page.events.toString(), "selectionchange" in page.events)
    }
  }

  @Test
  fun aHandleMovesItsEndOfTheSelection() {
    lateinit var first: TextView
    withPage({ first = it.text("Hello wide world, and more") }) { page ->
      assertEquals("wide", hold(page, first, 7))
      lateinit var from: android.graphics.RectF
      instr.runOnMainSync { from = first.caretBox(10, true)!!.also { Geometry.toRoot(first).mapRect(it) } }
      val back = android.graphics.Matrix().also { m -> instr.runOnMainSync { Geometry.toRoot(page.root).invert(m) } }
      val grip = floatArrayOf(from.left + 6, from.bottom + 12).also { back.mapPoints(it) }
      var by = 0f
      instr.runOnMainSync { by = first.caretBox(17, true)!!.left - first.caretBox(10, true)!!.left }
      send(page, MotionEvent.ACTION_DOWN, grip[0], grip[1])
      send(page, MotionEvent.ACTION_MOVE, grip[0] + by, grip[1])
      send(page, MotionEvent.ACTION_UP, grip[0] + by, grip[1])
      assertEquals("wide world,", selection())
    }
  }

  @Test
  fun userSelectSaysWhatCanBeSelected() {
    lateinit var label: TextView
    lateinit var line: TextView
    lateinit var last: TextView
    withPage({ page ->
      label = page.text("A label")
      label.node.userSelect = UserSelect.NONE
      val price = page.root.node.mason.createTextView(page.root.context, TextType.Span)
      price.append("two ")
      price.node.userSelect = UserSelect.NONE
      val first = page.text("One ")
      first.append(price)
      first.append("three")
      val code = page.root.node.mason.createView(page.root.context)
      code.node.userSelect = UserSelect.ALL
      page.root.append(code)
      line = page.text("npm install", parent = code)
      page.text("npm start", parent = code)
      last = page.text("Last")
    }) { page ->
      assertEquals("", hold(page, label, 2))
      assertEquals("npm install\nnpm start", hold(page, line, 1))
      assertEquals("npm install\nnpm start\nLast", hold(page, last, 1, line to 4))
      instr.runOnMainSync { TextSelection.select(page.root) }
      assertEquals("One three\nnpm install\nnpm start\nLast", selection())
      instr.runOnMainSync { TextSelection.select(label) }
      assertEquals("", selection())
    }
  }

  @Test
  fun theWordThatEndsAtTheCaretIsTaken() {
    assertEquals(0..3, TextSelection.wordAt("wide, open", 4))
    assertEquals(6..9, TextSelection.wordAt("wide, open", 6))
    assertEquals(6..9, TextSelection.wordAt("wide, open", 10))
  }
}
