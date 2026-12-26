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

@RunWith(AndroidJUnit4::class)
class ScrollSnapInstrumentedTest {
  private val instr = InstrumentationRegistry.getInstrumentation()

  private fun css(element: Element, block: String) =
    assertEquals(block, 0, element.node.style.applyDeclarations(block).size)

  // Four 300-pixel pages in a 300 by 200 row.
  private fun withPager(page: String = "", block: (Scroll) -> Unit) {
    ActivityScenario.launch(BenchmarkActivity::class.java).use { scenario ->
      lateinit var pager: Scroll
      scenario.onActivity { activity ->
        val mason = Mason.shared
        val px = { v: Int -> "${v / mason.scale}px" }
        pager = mason.createScrollView(activity)
        css(pager, "display: flex; width: ${px(300)}; height: ${px(200)}; overflow: auto; scroll-snap-type: x mandatory")
        repeat(4) {
          val child = mason.createView(activity)
          css(child, "flex: 0 0 ${px(300)}; height: ${px(150)}; scroll-snap-align: start; $page")
          pager.append(child as Element)
        }
        val host = FrameLayout(activity)
        host.addView(pager, FrameLayout.LayoutParams(300, 200))
        activity.setContentView(host)
      }
      instr.waitForIdleSync()
      block(pager)
    }
  }

  private fun settle(pager: Scroll): Int {
    val end = SystemClock.uptimeMillis() + 4000
    var moving = true
    while (moving && SystemClock.uptimeMillis() < end) {
      SystemClock.sleep(30)
      instr.runOnMainSync { moving = pager.isScrollInMotion }
    }
    return pager.scrollX
  }

  private fun drag(pager: Scroll, by: Float, stepMs: Long, holdMs: Long = 0): Int {
    val down = SystemClock.uptimeMillis()
    var time = down
    fun send(action: Int, x: Float) = instr.runOnMainSync {
      val event = MotionEvent.obtain(down, time, action, x, 100f, 0)
      pager.dispatchTouchEvent(event)
      event.recycle()
    }
    val from = 150f + by / 2
    send(MotionEvent.ACTION_DOWN, from)
    for (i in 1..10) {
      time += stepMs
      send(MotionEvent.ACTION_MOVE, from - by * i / 10)
    }
    if (holdMs > 0) {
      time += holdMs
      send(MotionEvent.ACTION_MOVE, from - by)
      time += 10
      send(MotionEvent.ACTION_MOVE, from - by)
    }
    send(MotionEvent.ACTION_UP, from - by)
    return settle(pager)
  }

  @Test
  fun aDragRestsOnTheNearestPageAndAFlickOnTheNext() = withPager { pager ->
    assertEquals(0, drag(pager, 100f, 16, 300))
    assertEquals(300, drag(pager, 260f, 16, 300))
    assertEquals(600, drag(pager, 90f, 12))
    assertEquals(300, drag(pager, -90f, 12))
  }

  @Test
  fun aStopCatchesAFling() = withPager("scroll-snap-stop: always") { pager ->
    assertEquals(300, drag(pager, 250f, 3))
  }

  @Test
  fun seeksSnapAndRelativeOnesInTheirDirection() = withPager { pager ->
    instr.runOnMainSync {
      WebScroll.scrollTo(pager, 100f, 0f, false)
      assertEquals(0, pager.scrollX)
      WebScroll.scrollRelative(pager, 10f, Float.NaN, false)
      assertEquals(300, pager.scrollX)
      WebScroll.scrollRelative(pager, 290f, Float.NaN, false)
      assertEquals(0, pager.scrollX)
      WebScroll.scrollTo(pager, 460f, 0f, true)
    }
    assertEquals(600, settle(pager))
  }

  @Test
  fun aLayoutKeepsTheSnappedPage() = withPager { pager ->
    val scale = Mason.shared.scale
    instr.runOnMainSync {
      WebScroll.scrollTo(pager, 600f, 0f, false)
      css(pager.getChildAt(0) as Element, "flex-basis: ${350 / scale}px")
    }
    instr.waitForIdleSync()
    SystemClock.sleep(100)
    assertEquals(650, pager.scrollX)
    instr.runOnMainSync { css(pager, "scroll-snap-type: none; scroll-padding-left: 10%") }
    instr.waitForIdleSync()
    instr.runOnMainSync {
      WebScroll.scrollTo(pager, 610f, 0f, false)
      assertEquals(610, pager.scrollX)
      css(pager.getChildAt(1) as Element, "scroll-margin-left: ${5 / scale}px")
      WebScroll.scrollIntoView(pager.getChildAt(1), 0, 0, false)
      assertEquals(350 - 30 - 5, pager.scrollX)
    }
  }

  @Test
  fun theSpringDoesNotOvershoot() {
    for ((distance, velocity) in listOf(300f to 0f, 300f to 600f, 40f to 3000f, 2500f to 5000f)) {
      val spring = SnapSpring()
      assertTrue(spring.start(distance, velocity) in 30..4000)
      var last = 0f
      for (i in 0..100) {
        val p = spring.getInterpolation(i / 100f)
        assertTrue("$distance $velocity $i", p >= last && p <= 1f)
        last = p
      }
    }
  }
}
