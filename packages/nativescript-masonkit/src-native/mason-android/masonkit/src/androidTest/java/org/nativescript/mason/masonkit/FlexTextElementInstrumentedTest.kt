package org.nativescript.mason.masonkit

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.view.View.MeasureSpec
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.AlignItems
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.JustifyContent
import org.nativescript.mason.masonkit.enums.JustifyItems
import org.nativescript.mason.masonkit.enums.TextType

/** Buttons, links and other text elements with `display: flex` or `grid`. */
@RunWith(AndroidJUnit4::class)
class FlexTextElementInstrumentedTest {

  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val context = instrumentation.targetContext
  private val mason = Mason()

  private fun onMain(block: () -> Unit) {
    var error: Throwable? = null
    instrumentation.runOnMainSync {
      try {
        block()
      } catch (e: Throwable) {
        error = e
      }
    }
    error?.let { throw it }
  }

  private val hosts: List<Pair<String, () -> Element>> = listOf(
    "button" to { mason.createButton(context) },
    "a" to { mason.createTextView(context, TextType.A) },
    "p" to { mason.createTextView(context, TextType.P) },
  )

  private fun icon(color: Int = Color.TRANSPARENT) = mason.createView(context).apply {
    configure {
      it.setSizeWidth(20f, Dimension.Kind.Points.value)
      it.setSizeHeight(20f, Dimension.Kind.Points.value)
      if (color != Color.TRANSPARENT) it.backgroundColor = color
    }
  }

  private fun style(host: Element, display: Display = Display.Flex) = host.configure {
    it.display = display
    it.alignItems = AlignItems.Center
    it.justifyContent = JustifyContent.Center
    it.gap = Size(LengthPercentage.Points(10f), LengthPercentage.Points(10f))
    it.padding = Rect(
      LengthPercentage.Points(0f), LengthPercentage.Points(0f),
      LengthPercentage.Points(0f), LengthPercentage.Points(0f)
    )
    it.border = "0 none"
    it.fontSize = 16f
    it.setSizeWidth(300f, Dimension.Kind.Points.value)
    it.setSizeHeight(100f, Dimension.Kind.Points.value)
  }

  private fun layout(host: Element): Bitmap {
    val view = host.view
    view.measure(
      MeasureSpec.makeMeasureSpec(300, MeasureSpec.EXACTLY),
      MeasureSpec.makeMeasureSpec(100, MeasureSpec.EXACTLY)
    )
    view.layout(0, 0, 300, 100)
    val bitmap = Bitmap.createBitmap(300, 100, Bitmap.Config.ARGB_8888)
    view.draw(Canvas(bitmap))
    return bitmap
  }

  private fun boxes(host: Element): List<TextView> {
    val group = host.view as ViewGroup
    return (0 until group.childCount).map { group.getChildAt(it) }.filterIsInstance<TextView>()
      .filter { it.node.isAnonymous && it.node.parent === host.node && it.visibility == android.view.View.VISIBLE }
  }

  private fun setTextContent(host: Element, value: String) {
    (host as TextView).textContent = value
  }

  @Test
  fun anIconAndLooseTextAreCentredTogetherAsInADiv() = onMain {
    val div = mason.createView(context)
    style(div)
    val divIcon = icon()
    div.append(divIcon)
    div.append("Save")
    layout(div)
    val expected = boxes(div).single()

    for ((name, make) in hosts) {
      val host = make()
      style(host)
      val item = icon()
      host.append(item)
      host.append("Save")
      layout(host)

      assertSame(name, host.view, item.parent)
      assertEquals(name, divIcon.left.toFloat(), item.left.toFloat(), 1f)
      assertEquals(name, 40f, item.top.toFloat(), 1f)
      val text = boxes(host).single()
      assertEquals(name, expected.left.toFloat(), text.left.toFloat(), 1f)
      assertEquals(name, expected.width.toFloat(), text.width.toFloat(), 1f)
      assertEquals(name, 30f, (text.left - item.left).toFloat(), 1f)
    }
  }

  @Test
  fun displayCanBeSetAfterTheChildren() = onMain {
    for ((name, make) in hosts) {
      val host = make()
      val item = icon()
      host.append(item)
      host.append("Save")
      style(host)
      layout(host)
      assertSame(name, host.view, item.parent)
      assertEquals(name, 30f, (boxes(host).single().left - item.left).toFloat(), 1f)
      assertEquals(name, 2, host.node.getChildren().size)

      host.style.display = Display.InlineBlock
      layout(host)
      assertFalse(name, host.node.itemizesChildren)
      assertEquals(name, 2, host.node.children.size)
      assertSame(name, item.node, host.node.children[0])
      assertTrue(name, host.node.children[1] is TextNode)
      assertTrue(name, boxes(host).isEmpty())
      // Back in the text, the icon is an inline box again.
      assertSame(name, host.view, item.parent)
      assertEquals(name, "Save", (host as TextView).text.toString().replace("\uFFFC", "").trim())
    }
  }

  @Test
  fun grid() = onMain {
    for ((name, make) in hosts) {
      val host = make()
      style(host, Display.Grid)
      host.configure {
        it.gridTemplateColumns = "100px 1fr"
        it.justifyItems = JustifyItems.Start
        it.justifyContent = JustifyContent.Start
      }
      val item = icon()
      host.append(item)
      host.append("Save")
      layout(host)
      assertEquals(name, 0, item.left)
      assertTrue(name, boxes(host).single().left >= 100)
    }
  }

  @Test
  fun textOnlyStaysOneTextItem() = onMain {
    for ((name, make) in hosts) {
      val host = make()
      style(host)
      host.append("Save")
      layout(host)
      assertFalse(name, host.node.itemizesChildren)
      assertTrue(name, boxes(host).isEmpty())
    }
  }

  @Test
  fun insertRemoveAndReplaceContent() = onMain {
    for ((name, make) in hosts) {
      val host = make()
      style(host)
      host.append("Save")
      val first = icon()
      host.node.addChildAt(first.node, 0)
      val last = icon()
      host.append(last)
      layout(host)
      val text = boxes(host).single()
      assertTrue(name, first.left < text.left)
      assertTrue(name, last.left > text.left)

      host.node.removeChild(first.node)
      layout(host)
      assertEquals(name, null, first.node.parent)
      assertEquals(name, 2, host.node.getChildren().size)

      setTextContent(host, "Saved")
      layout(host)
      assertEquals(name, null, last.node.parent)
      assertNotSame(name, host.view, last.parent)
      assertFalse(name, host.node.itemizesChildren)
      assertEquals(name, 1, host.node.children.size)
      assertEquals(name, "Saved", (host as TextView).text.toString())
      assertTrue(name, boxes(host).isEmpty())
    }
  }

  @Test
  fun looseTextAroundAnElement() = onMain {
    for ((name, make) in hosts + ("div" to { mason.createView(context) })) {
      val host = make()
      style(host)
      host.append("A")
      val item = icon()
      host.node.addChildAt(item.node, 0)
      val before = TextNode(mason, "B")
      host.node.addChildAt(before, 0)
      layout(host)
      assertEquals(name, 2, boxes(host).size)
      assertEquals(name, 3, host.node.children.size)

      host.node.removeChild(before)
      layout(host)
      val text = boxes(host).single()
      assertEquals(name, 2, host.node.children.size)
      assertTrue(name, text.width > 0)
      assertEquals(name, 30f, (text.left - item.left).toFloat(), 1f)
    }
  }

  @Test
  fun removingAllViewsGoesBackToText() = onMain {
    for ((name, make) in hosts) {
      val host = make()
      style(host)
      host.append(icon())
      host.append("Save")
      (host.view as ViewGroup).removeAllViews()
      assertFalse(name, host.node.itemizesChildren)
      host.append("Again")
      layout(host)
      assertEquals(name, "Again", (host as TextView).text.toString())
      assertEquals(name, 0, (host.view as ViewGroup).childCount)
    }
  }

  @Test
  fun accessibleNameCoversTheItems() = onMain {
    val button = mason.createButton(context)
    style(button)
    button.append(icon())
    button.append(mason.createTextView(context, TextType.Span).apply { append("Save") })
    button.append("draft")
    layout(button)
    assertEquals("Save draft", nodeText(button))

    val link = mason.createTextView(context, TextType.A)
    style(link)
    link.append(icon())
    link.append("Docs")
    layout(link)
    assertEquals("Docs", nodeText(link))
  }

  private fun nodeText(view: android.view.View): String {
    val info = AccessibilityNodeInfo.obtain()
    view.onInitializeAccessibilityNodeInfo(info)
    return info.text.toString()
  }

  @Test
  fun looseTextTakesTheButtonsColor() = onMain {
    val button = mason.createButton(context)
    style(button)
    button.append(icon())
    button.append("Save")
    layout(button)
    button.configure { it.color = Color.RED }
    val bitmap = layout(button)
    val label = boxes(button).single()
    assertEquals(Color.RED, label.style.resolvedColor)
    assertTrue(hasPixel(bitmap, label) { Color.red(it) > 200 && Color.green(it) < 60 && Color.blue(it) < 60 })
  }

  private fun hasPixel(bitmap: Bitmap, view: android.view.View, test: (Int) -> Boolean): Boolean {
    for (y in view.top until view.bottom) for (x in view.left until view.right) if (test(bitmap.getPixel(x, y))) return true
    return false
  }

  @Test
  fun itemsFollowZIndex() = onMain {
    for ((name, make) in hosts) {
      val host = make()
      style(host)
      val under = icon(Color.RED)
      val over = icon(Color.BLUE)
      over.configure {
        it.margin = Rect(
          LengthPercentageAuto.Points(0f), LengthPercentageAuto.Points(0f),
          LengthPercentageAuto.Points(0f), LengthPercentageAuto.Points(-30f)
        )
      }
      host.append(under)
      host.append(over)
      var bitmap = layout(host)
      assertEquals(name, over.left, under.left)
      assertEquals(name, Color.BLUE, bitmap.getPixel(under.left + 10, under.top + 10))
      under.style.zIndex = 1
      bitmap = layout(host)
      assertEquals(name, Color.RED, bitmap.getPixel(under.left + 10, under.top + 10))
    }
  }
}
