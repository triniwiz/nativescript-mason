package org.nativescript.mason.masonkit

import android.app.Activity
import android.graphics.Canvas
import android.graphics.Color
import android.os.SystemClock
import android.view.MotionEvent
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import androidx.core.graphics.createBitmap
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import android.view.View as AndroidView

private const val FACE = "position: absolute; left: 0; top: 0; width: 100px; height: 100px"

/** Boxes in 3D: where they are, which is on top and what a touch reaches. The results are Chrome's. */
@RunWith(AndroidJUnit4::class)
class Transforms3dInstrumentedTest {
  private val instr = InstrumentationRegistry.getInstrumentation()
  private val colors = listOf(Color.RED, Color.GREEN, Color.BLUE, Color.YELLOW, Color.MAGENTA, Color.CYAN)
  private lateinit var activity: Activity
  private lateinit var scene: Element

  private fun box(css: String, transform: String = "", color: Int = 0, vararg children: Element): Element {
    val view = Mason.shared.createView(activity)
    assertEquals(css, 0, view.node.style.applyDeclarations(css).size)
    view.node.style.transform = transform
    if (color != 0) view.node.style.backgroundColor = color
    children.forEach { view.append(it) }
    return view
  }

  private fun page(vararg steps: () -> Unit) {
    ActivityScenario.launch(BenchmarkActivity::class.java).use { scenario ->
      scenario.onActivity { activity = it }
      for (step in steps) {
        instr.runOnMainSync(step)
        instr.waitForIdleSync()
      }
    }
  }

  private fun show(css: String, vararg children: Element) {
    scene = box("position: relative; width: 300px; height: 300px; $css", "", Color.WHITE, *children)
    activity.setContentView(FrameLayout(activity).apply {
      addView(scene as AndroidView, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
    })
  }

  private fun rect(of: Element): List<Float> {
    val from = IntArray(2).also { (scene as AndroidView).getLocationInWindow(it) }
    val scale = Mason.shared.scale
    val (x, y, w, h) = Geometry.clientRects(of as AndroidView).split(' ').map { it.toFloat() }
    assertEquals(1, Geometry.readClientRects(of))
    val read = Geometry.sharedBuffer().asDoubleBuffer()
    listOf(x, y, w, h).forEachIndexed { i, value -> assertEquals(value.toDouble(), read[i], 0.001) }
    return listOf(x - from[0] / scale, y - from[1] / scale, w, h)
  }

  private fun assertRect(expected: String, of: Element) {
    val actual = rect(of)
    val matches = expected.split(' ').map { it.toFloat() }.zip(actual).all { (a, b) -> Math.abs(a - b) < 0.4f }
    assertTrue("$actual is not $expected", matches)
  }

  /** [expected]: what is at each point of a row, `.` for the scene; both painted there and hit. */
  private fun assertRow(expected: String, y: Int, from: Int, step: Int, boxes: List<Element>) {
    val scale = Mason.shared.scale
    val view = scene as AndroidView
    val bitmap = createBitmap(view.width, view.height)
    view.draw(Canvas(bitmap))
    val points = expected.indices.map { ((from + it * step) * scale) to y * scale }
    val hit = points.map { (x, y) -> boxes.indexOfFirst { it === scene.elementFromPoint(x, y) } }
    val painted = points.map { (x, y) ->
      val pixel = bitmap.getPixel(x.toInt(), y.toInt())
      boxes.indexOfFirst { it.node.style.backgroundColor == pixel }
    }
    fun row(of: List<Int>) = of.joinToString("") { if (it < 0) "." else "$it" }
    assertEquals("hit at $y", expected, row(hit))
    assertEquals("painted at $y", expected, row(painted))
  }

  private fun cube(turn: String, faces: List<Element>) =
    box("position: absolute; left: 100px; top: 100px; width: 100px; height: 100px; transform-style: preserve-3d", turn, 0, *faces.toTypedArray())

  private fun faces() = listOf(
    "translateZ(50px)", "rotateY(90deg) translateZ(50px)", "rotateY(180deg) translateZ(50px)",
    "rotateY(-90deg) translateZ(50px)", "rotateX(90deg) translateZ(50px)", "rotateX(-90deg) translateZ(50px)",
  ).mapIndexed { i, transform -> box(FACE, transform, colors[i]) }

  @Test
  fun aCubeShowsItsNearestFaces() {
    lateinit var faces: List<Element>
    lateinit var cube: Element
    page({
      faces = faces()
      cube = cube("rotateX(-20deg) rotateY(-30deg)", faces)
      show("perspective: 400px", cube)
    }, {
      assertRect("75.29 105.46 97.68 124.27", faces[0])
      assertRect("170.74 96.77 47.54 132.96", faces[1])
      assertRect("75.29 87.06 142.99 33.29", faces[4])
      assertRow(".........", 70, 70, 20, faces)
      assertRow(".0000011.", 150, 70, 20, faces)
      assertRow(".0000011.", 170, 70, 20, faces)
      cube.node.style.transform = "rotateX(30deg) rotateY(150deg)"
    }, {
      assertRect("73.93 65.32 99.25 122.72", faces[2])
      assertRow(".2222233.", 130, 70, 20, faces)
      assertRow(".5555553.", 190, 70, 20, faces)
    })
  }

  @Test
  fun aHiddenBackIsNeitherPaintedNorHit() {
    lateinit var front: Element
    lateinit var back: Element
    lateinit var card: Element
    page({
      front = box("$FACE; backface-visibility: hidden", "", Color.RED)
      back = box("$FACE; backface-visibility: hidden", "rotateY(180deg)", Color.BLUE)
      card = cube("rotateY(20deg)", listOf(front, back))
      show("perspective: 400px", card)
    }, {
      assertRow(".000.", 150, 80, 35, listOf(front, back))
      card.node.style.transform = "rotateY(160deg)"
    }, {
      assertRow(".111.", 150, 80, 35, listOf(front, back))
    })
  }

  @Test
  fun perspectiveComesFromTheParentOrTheTransform() {
    lateinit var box: Element
    page({
      box = box("position: absolute; left: 100px; top: 100px; width: 100px; height: 100px", "perspective(200px) rotateY(60deg)", Color.RED)
      show("perspective: 400px", box)
    }, {
      assertRect("112.98 75.95 55.90 148.10", box)
      assertRow("...00000....", 150, 90, 10, listOf(box))
      box.node.style.transform = "rotate(90deg)"
    }, {
      assertRect("100 100 100 100", box)
      box.node.style.transform = ""
    }, {
      assertRow(".0000000000.", 110, 95, 10, listOf(box))
    })
  }

  @Test
  fun aTouchGoesToWhereTheBoxIsDrawn() {
    lateinit var box: Element
    val touched = ArrayList<Float>()
    page({
      box = box("position: absolute; left: 100px; top: 100px; width: 100px; height: 100px", "translate3d(0, 0, 100px)", Color.RED)
      (box as AndroidView).setOnTouchListener { _, event ->
        touched.add(event.x)
        true
      }
      show("perspective: 200px; perspective-origin: 0 0", box)
    }, {
      val scale = Mason.shared.scale
      fun send(action: Int, x: Float) {
        val now = SystemClock.uptimeMillis()
        MotionEvent.obtain(now, now, action, x * scale, 250f * scale, 0).let {
          (scene as AndroidView).dispatchTouchEvent(it)
          it.recycle()
        }
      }
      // Twice as large about the corner of the scene.
      send(MotionEvent.ACTION_DOWN, 150f)
      send(MotionEvent.ACTION_UP, 150f)
      assertTrue(touched.isEmpty())
      send(MotionEvent.ACTION_DOWN, 250f)
      send(MotionEvent.ACTION_MOVE, 260f)
      send(MotionEvent.ACTION_UP, 260f)
      assertEquals(listOf(25, 30, 30), touched.map { Math.round(it / scale) })
    })
  }

  @Test
  fun absoluteBoxesAreHeldByATransformedOne() {
    lateinit var inner: Element
    page({
      inner = box("position: absolute; right: 0; bottom: 0; width: 10px; height: 10px", "", Color.RED)
      show("", box("width: 100px; height: 100px", "translate(20px, 0)", Color.BLUE, inner))
    }, { assertRect("110 90 10 10", inner) })
  }
}
