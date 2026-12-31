package org.nativescript.mason.masonkit

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.os.Build
import android.widget.FrameLayout
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.Overflow
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class BackdropInstrumentedTest {
  private val instr = InstrumentationRegistry.getInstrumentation()

  @Before
  fun drawInSoftware() {
    BackdropHelper.gpuAllowed = false
  }

  @After
  fun allowGpu() {
    BackdropHelper.gpuAllowed = true
  }

  class Probe(context: Context, color: Int) : android.view.View(context) {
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

  private class Scene(val activity: android.app.Activity, val host: FrameLayout, val mason: Mason) {
    lateinit var behind: Probe

    fun panel(filter: String, left: Int = 0, top: Int = 0): View {
      val panel = mason.createView(activity)
      panel.setSize(200f, 200f)
      panel.style.backdropFilter = filter
      host.addView(panel, FrameLayout.LayoutParams(200, 200).apply { leftMargin = left; topMargin = top })
      return panel
    }
  }

  private fun scene(build: Scene.() -> Unit, check: Scene.() -> Unit) {
    ActivityScenario.launch(BenchmarkActivity::class.java).use { scenario ->
      lateinit var scene: Scene
      scenario.onActivity { activity ->
        val host = FrameLayout(activity)
        activity.setContentView(host)
        scene = Scene(activity, host, Mason())
        scene.behind = Probe(activity, Color.RED)
        host.addView(scene.behind, FrameLayout.LayoutParams(400, 400))
        scene.build()
      }
      settle()
      scene.check()
    }
  }

  private fun settle() {
    instr.waitForIdleSync()
    Thread.sleep(100)
    instr.waitForIdleSync()
  }

  private fun ui(block: () -> Unit) {
    instr.runOnMainSync(block)
    settle()
  }

  private fun Scene.pixel(x: Int, y: Int): Int {
    val bitmap = Bitmap.createBitmap(400, 400, Bitmap.Config.ARGB_8888)
    instr.runOnMainSync { host.draw(Canvas(bitmap)) }
    settle()
    return bitmap.getPixel(x, y)
  }

  private fun Scene.blurred(index: Int): Int {
    val helper = (host.getChildAt(index) as View).style.mBackdropHelper!!
    val out = Bitmap.createBitmap(200, 200, Bitmap.Config.ARGB_8888)
    instr.runOnMainSync { helper.draw(Canvas(out), null) }
    return out.getPixel(100, 100)
  }

  private fun assertColor(expected: Int, actual: Int) {
    val near = abs(Color.red(expected) - Color.red(actual)) < 6 && abs(Color.green(expected) - Color.green(actual)) < 6 &&
      abs(Color.blue(expected) - Color.blue(actual)) < 6
    assertTrue("expected ${Integer.toHexString(expected)}, was ${Integer.toHexString(actual)}", near)
  }

  @Test
  fun aChangeBehindIsCapturedOnce() = scene({ panel("blur(20px)") }) {
    behind.software = 0
    ui { behind.color = Color.BLUE }
    assertEquals(1, behind.software)
    ui { }
    assertEquals(1, behind.software)
    assertColor(Color.BLUE, pixel(100, 100))
  }

  @Test
  fun aSiblingThatMovesIsCaptured() = scene({
    host.addView(Probe(activity, Color.GREEN), FrameLayout.LayoutParams(400, 400).apply { leftMargin = 1000 })
    panel("invert(1)")
  }) {
    assertColor(Color.CYAN, pixel(100, 100))
    ui { host.getChildAt(1).translationX = -1000f }
    assertColor(Color.MAGENTA, pixel(100, 100))
  }

  @Test
  fun contentPaintedAboveDoesNotRepaintIt() = scene({
    panel("invert(1)")
    host.addView(Probe(activity, Color.TRANSPARENT), FrameLayout.LayoutParams(400, 400))
  }) {
    val above = host.getChildAt(2) as Probe
    val helper = (host.getChildAt(1) as View).style.mBackdropHelper
    val shown = BackdropHelper::class.java.getDeclaredField("blurredBitmap").apply { isAccessible = true }
    val first = shown.get(helper)
    assertNotNull(first)
    ui { above.color = Color.GREEN }
    assertSame(first, shown.get(helper))
  }

  @Test
  fun hardwareBitmapsShowThrough() {
    assumeTrue(Build.VERSION.SDK_INT >= Build.VERSION_CODES.O)
    scene({
      val img = mason.createImageView(activity)
      val green = Bitmap.createBitmap(600, 400, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.GREEN) }
      img.setImageBitmap(green.copy(Bitmap.Config.HARDWARE, false))
      img.style.setSizePoints(400f, 400f)
      host.addView(img, FrameLayout.LayoutParams(400, 400))
      panel("invert(1)")
    }) {
      ui { behind.color = Color.BLUE }
      assertColor(Color.MAGENTA, blurred(2))
    }
  }

  @Test
  fun anElementWithADropShadowBehindIsCaptured() = scene({
    val card = mason.createView(activity)
    card.setSize(400f, 400f)
    card.style.background = "lime"
    card.style.filter = "drop-shadow(0px 0px 4px black)"
    host.addView(card, FrameLayout.LayoutParams(400, 400))
    panel("invert(1)")
  }) {
    assertColor(Color.MAGENTA, blurred(2))
  }

  @Test
  fun aTranslucentAncestorKeepsWhatIsBehind() = scene({
    host.alpha = 0.99f
    panel("invert(1)")
  }) {
    ui { behind.color = Color.BLUE }
    assertColor(Color.YELLOW, blurred(1))
  }

  @Test
  fun aPanelOverAnotherShowsItsNewColour() = scene({
    panel("invert(1)")
    panel("invert(1)")
  }) {
    assertColor(Color.RED, pixel(100, 100))
    ui { behind.color = Color.BLUE }
    assertColor(Color.BLUE, pixel(100, 100))
    behind.software = 0
    ui { behind.color = Color.GREEN }
    assertTrue("captures ${behind.software}", behind.software in 2..3)
  }

  @Test
  fun activeStateChangesTheFilter() = scene({
    val panel = panel("invert(1)")
    panel.node.setPseudoString(PseudoState.ACTIVE.mask, "backdrop-filter", "none")
    panel.node.setPseudoString(PseudoState.HOVER.mask, "backdrop-filter", "grayscale(1)")
  }) {
    val node = (host.getChildAt(1) as View).node
    assertColor(Color.CYAN, pixel(100, 100))
    ui { node.setPseudo(PseudoState.ACTIVE, true) }
    assertColor(Color.RED, pixel(100, 100))
    ui { node.setPseudo(PseudoState.ACTIVE, false) }
    assertColor(Color.CYAN, pixel(100, 100))
    ui { node.setPseudo(PseudoState.HOVER, true) }
    val grey = pixel(100, 100)
    assertEquals(Color.red(grey), Color.blue(grey))
    ui { node.clearPseudoString(PseudoState.HOVER.mask, "backdrop-filter") }
    assertColor(Color.CYAN, pixel(100, 100))
  }

  @Test
  fun onlyWhatReachesThePanelIsDrawn() = scene({
    val list = mason.createView(activity)
    list.setSize(2000f, 2000f)
    repeat(2) {
      val far = mason.createView(activity)
      far.setSize(400f, 300f)
      far.style.setMargin(900f, 0f, 0f, 0f)
      far.addView(Probe(activity, Color.GREEN))
      list.addView(far)
    }
    host.addView(list, FrameLayout.LayoutParams(2000, 2000))
    panel("invert(1)")
  }) {
    val list = host.getChildAt(1) as View
    val reaching = (list.getChildAt(0) as View).getChildAt(0) as Probe
    val hidden = (list.getChildAt(1) as View).getChildAt(0) as Probe
    ui {
      reaching.layout(-900, 0, -500, 400)
      hidden.layout(0, 0, 100, 100)
      hidden.software = 0
      behind.color = Color.BLUE
    }
    assertEquals(0, hidden.software)
    assertTrue(reaching.software > 0)
    assertColor(Color.MAGENTA, blurred(2))
  }

  @Test
  fun aCaptureKeepsTheShadowsOnScreen() {
    assumeTrue(Build.VERSION.SDK_INT >= Build.VERSION_CODES.S)
    scene({
      val card = mason.createView(activity)
      card.setSize(150f, 150f)
      card.style.background = "white"
      card.style.boxShadow = "0px 4px 12px rgba(0,0,0,0.4), inset 0px 0px 6px black"
      val parent = mason.createView(activity)
      parent.setSize(400f, 400f)
      parent.addView(card)
      host.addView(parent, FrameLayout.LayoutParams(400, 400))
      panel("blur(4px)")
    }) {
      val renderer = ((host.getChildAt(1) as View).getChildAt(0) as View).style.mBoxShadowRenderer
      val fields = listOf("outsetShadowNodes", "insetShadowNodes").map {
        BoxShadowRenderer::class.java.getDeclaredField(it).apply { isAccessible = true }
      }
      val before = fields.map { it.get(renderer) }
      before.forEach { assertNotNull(it) }
      ui { behind.color = Color.BLUE }
      fields.forEachIndexed { i, field -> assertSame(before[i], field.get(renderer)) }
    }
  }
}
