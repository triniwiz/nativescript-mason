package org.nativescript.mason.masonkit

import android.app.Activity
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.SurfaceTexture
import android.view.Choreographer
import android.view.TextureView
import android.widget.FrameLayout
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.Position
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
@SdkSuppress(minSdkVersion = 31)
class BackdropOnScreenTest {
  private val instr = InstrumentationRegistry.getInstrumentation()

  class Fill(context: Context, color: Int) : android.view.View(context) {
    var software = 0
    var color = color
      set(value) {
        field = value
        invalidate()
      }

    override fun onDraw(canvas: Canvas) {
      if (!canvas.isHardwareAccelerated) software++
      canvas.drawColor(color)
    }
  }

  private class Scene(val activity: Activity, val host: FrameLayout, val mason: Mason) {
    val root: View = mason.createView(activity).apply { setSize(600f, 600f) }

    fun box(color: String, parent: View = root, left: Float = 0f, top: Float = 0f, size: Float = 600f): View {
      val box = mason.createView(activity)
      box.setSize(size, size)
      box.style.position = Position.Absolute
      box.style.setInsetLeft(left, 1)
      box.style.setInsetTop(top, 1)
      if (color.isNotEmpty()) box.style.background = color
      parent.addView(box)
      return box
    }

    fun panel(filter: String, parent: View = root, left: Float = 100f, top: Float = 100f, size: Float = 400f): View =
      box("", parent, left, top, size).apply { style.backdropFilter = filter }
  }

  private fun scene(build: Scene.() -> Unit, check: Scene.() -> Unit) {
    ActivityScenario.launch(BenchmarkActivity::class.java).use { scenario ->
      lateinit var scene: Scene
      scenario.onActivity { activity ->
        val host = FrameLayout(activity)
        host.setBackgroundColor(Color.WHITE)
        val page = FrameLayout(activity)
        page.addView(host, FrameLayout.LayoutParams(600, 600).apply { topMargin = 700 })
        activity.setContentView(page)
        scene = Scene(activity, host, Mason())
        host.addView(scene.root, FrameLayout.LayoutParams(600, 600))
        scene.build()
      }
      settle()
      UiDevice.getInstance(instr).findObject(By.text("Don't Show Again"))?.let {
        it.click()
        settle()
      }
      scene.check()
    }
  }

  private fun settle() {
    instr.waitForIdleSync()
    Thread.sleep(200)
  }

  private fun ui(block: () -> Unit) {
    instr.runOnMainSync(block)
    settle()
  }

  private fun Scene.pixel(x: Int, y: Int): Int {
    val at = IntArray(2)
    host.getLocationOnScreen(at)
    val shot = instr.uiAutomation.takeScreenshot().copy(Bitmap.Config.ARGB_8888, false)
    return shot.getPixel(at[0] + x, at[1] + y)
  }

  private fun assertColor(expected: Int, actual: Int) {
    val near = abs(Color.red(expected) - Color.red(actual)) < 12 && abs(Color.green(expected) - Color.green(actual)) < 12 &&
      abs(Color.blue(expected) - Color.blue(actual)) < 12
    assertTrue("expected ${Integer.toHexString(expected)}, was ${Integer.toHexString(actual)}", near)
  }

  @Test
  fun followsWhatIsBehindWithoutDrawingItInSoftware() {
    lateinit var fill: Fill
    scene({
      fill = Fill(activity, Color.RED)
      host.addView(fill, 0, FrameLayout.LayoutParams(600, 600))
      panel("invert(1)")
    }) {
      assertColor(Color.RED, pixel(50, 50))
      assertColor(Color.CYAN, pixel(300, 300))
      ui { fill.color = Color.BLUE }
      assertColor(Color.YELLOW, pixel(300, 300))
      ui { fill.translationX = 2000f }
      assertColor(Color.BLACK, pixel(300, 300))
      assertEquals(0, fill.software)
    }
  }

  @Test
  fun blursAcrossAnEdge() = scene({
    box("black")
    box("white", left = 300f)
    panel("blur(20px)")
  }) {
    assertColor(Color.BLACK, pixel(120, 300))
    assertColor(Color.WHITE, pixel(480, 300))
    assertTrue(Color.red(pixel(300, 300)) in 90..165)
    val left = Color.red(pixel(290, 300))
    assertTrue(left < Color.red(pixel(310, 300)))
  }

  @Test
  fun leavesOutWhatIsPaintedAbove() = scene({
    box("red")
    panel("invert(1)")
    box("rgba(0,0,0,0)")
  }) {
    val above = root.getChildAt(2) as View
    ui { above.style.background = "rgba(0,255,0,0.5)" }
    val seen = pixel(300, 300)
    assertTrue(Integer.toHexString(seen), Color.red(seen) < 12 && Color.green(seen) > 240 && Color.blue(seen) in 115..140)
  }

  @Test
  fun keepsTheFilterOfAnElementBehind() = scene({
    box("red").style.filter = "invert(1)"
    panel("invert(1)")
  }) {
    assertColor(Color.CYAN, pixel(50, 50))
    assertColor(Color.RED, pixel(300, 300))
  }

  @Test
  fun aPanelInsideAPanelFiltersItAgain() = scene({
    box("red")
    val outer = panel("invert(1)")
    panel("invert(1)", outer, 100f, 100f, 200f)
  }) {
    assertColor(Color.CYAN, pixel(150, 150))
    assertColor(Color.RED, pixel(300, 300))
  }

  @Test
  fun followsATransformedAncestor() = scene({
    val moved = box("", size = 600f)
    moved.translationX = 100f
    box("red", moved, size = 200f)
    box("blue", moved, left = 200f, size = 200f)
    panel("invert(1)", moved, 0f, 0f, 400f)
  }) {
    assertColor(Color.CYAN, pixel(200, 100))
    assertColor(Color.YELLOW, pixel(400, 100))
  }

  @Test
  fun aTextureViewShowsThrough() {
    val drawn = CountDownLatch(1)
    scene({
      val texture = TextureView(activity)
      texture.surfaceTextureListener = object : TextureView.SurfaceTextureListener {
        override fun onSurfaceTextureAvailable(surface: SurfaceTexture, width: Int, height: Int) {
          texture.lockCanvas()?.let {
            it.drawColor(Color.RED)
            texture.unlockCanvasAndPost(it)
          }
          drawn.countDown()
        }

        override fun onSurfaceTextureSizeChanged(surface: SurfaceTexture, width: Int, height: Int) = Unit
        override fun onSurfaceTextureDestroyed(surface: SurfaceTexture) = true
        override fun onSurfaceTextureUpdated(surface: SurfaceTexture) = Unit
      }
      host.addView(texture, 0, FrameLayout.LayoutParams(600, 600))
      panel("invert(1)")
    }) {
      assertTrue(drawn.await(5, TimeUnit.SECONDS))
      settle()
      assertColor(Color.RED, pixel(50, 50))
      assertColor(Color.CYAN, pixel(300, 300))
    }
  }

  @Test
  fun survivesPanelsThatKeepSwappingPlaces() = scene({
    box("red")
    repeat(4) { panel("blur(${8 + it * 4}px)", left = 50f * it, top = 50f * it) }
    panel("blur(6px)", root.getChildAt(2) as View, 20f, 20f, 200f)
  }) {
    val done = CountDownLatch(1)
    instr.runOnMainSync {
      var n = 0
      lateinit var step: Choreographer.FrameCallback
      step = Choreographer.FrameCallback {
        val panel = root.getChildAt(1 + n % 4) as View
        when (n % 5) {
          0 -> panel.style.zIndex = n % 7
          1 -> panel.visibility = android.view.View.INVISIBLE
          2 -> panel.translationZ = (n % 3).toFloat()
          3 -> for (i in 1..4) root.getChildAt(i).visibility = android.view.View.VISIBLE
          4 -> {
            root.removeView(panel)
            root.addView(panel, 1 + (n / 5) % 4)
          }
        }
        if (++n < 240) Choreographer.getInstance().postFrameCallback(step) else done.countDown()
      }
      Choreographer.getInstance().postFrameCallback(step)
    }
    assertTrue(done.await(20, TimeUnit.SECONDS))
    settle()
    assertColor(Color.RED, pixel(300, 300))
  }
}
