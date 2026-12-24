package org.nativescript.mason.masonkit

import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View.MeasureSpec
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.AlignItems
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.JustifyContent
import org.nativescript.mason.masonkit.enums.Position
import org.nativescript.mason.masonkit.enums.TextType

/**
 * A block's inline children share one anonymous text container per run, as one inline flow,
 * and taps on inline elements drawn by a text container reach those elements.
 */
@RunWith(AndroidJUnit4::class)
class InlineRunsInstrumentedTest {

  private val context = InstrumentationRegistry.getInstrumentation().targetContext

  private fun blockDiv(mason: Mason) = mason.createView(context).apply {
    node.style.display = Display.Block
  }

  private fun bold(mason: Mason, text: String) = mason.createTextView(context, TextType.B).apply { append(text) }

  private fun block(mason: Mason) = mason.createView(context).apply { node.style.display = Display.Block }

  @Test
  fun inlineChildrenShareOneRun() {
    val mason = Mason()
    val div = blockDiv(mason)
    div.append("a ")
    div.append(bold(mason, "b"))
    div.append(" c")

    Assert.assertEquals(3, div.node.getChildren().size)
    Assert.assertEquals(1, div.node.children.size)
    Assert.assertTrue(div.node.children[0].isAnonymous)
  }

  @Test
  fun blockChildSplitsRunsAndRemovingItMergesThem() {
    val mason = Mason()
    val div = blockDiv(mason)
    val middle = block(mason)
    div.append("one ")
    div.append(bold(mason, "two"))
    div.append(middle)
    div.append("three")

    Assert.assertEquals(3, div.node.children.size)
    Assert.assertTrue(div.node.children[0].isAnonymous)
    Assert.assertSame(middle.node, div.node.children[1])
    Assert.assertTrue(div.node.children[2].isAnonymous)

    div.node.removeChild(middle.node)
    Assert.assertEquals(1, div.node.children.size)
    Assert.assertEquals(3, div.node.getChildren().size)
  }

  @Test
  fun displayChangeRebuildsRuns() {
    val mason = Mason()
    val div = blockDiv(mason)
    val b = bold(mason, "b")
    div.append("a ")
    div.append(b)
    div.append(" c")
    Assert.assertEquals(1, div.node.children.size)

    b.node.style.display = Display.Block
    Assert.assertEquals(3, div.node.children.size)
    Assert.assertSame(b.node, div.node.children[1])

    b.node.style.display = Display.Inline
    Assert.assertEquals(1, div.node.children.size)
  }

  @Test
  fun outOfFlowSpanInAFlattenedLinkCoversItsPositionedAncestor() {
    val mason = Mason()
    val card = blockDiv(mason)
    val title = mason.createTextView(context, TextType.P)
    val link = mason.createTextView(context, TextType.A)
    val cover = mason.createTextView(context, TextType.Span)
    card.node.style.position = Position.Relative
    card.node.style.size = Size(Dimension.Points(200f), Dimension.Points(100f))
    title.node.style.margin =
      Rect(LengthPercentageAuto.Points(20f), LengthPercentageAuto.Points(0f), LengthPercentageAuto.Points(0f), LengthPercentageAuto.Points(30f))
    cover.node.style.position = Position.Absolute
    val zero = LengthPercentageAuto.Points(0f)
    cover.node.style.inset = Rect(zero, zero, zero, zero)
    card.append(title)
    title.append("Read ")
    title.append(link)
    link.append(cover)
    link.append("more")
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      card.measure(MeasureSpec.makeMeasureSpec(400, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(400, MeasureSpec.EXACTLY))
      card.layout(0, 0, 400, 400)
    }
    Assert.assertSame(title, cover.parent)
    Assert.assertEquals(listOf(-30, -20, 200, 100), listOf(cover.left, cover.top, cover.width, cover.height))
  }

  @Test
  fun aFloatSitsBesideItsLineAndTheTextWraps() {
    val mason = Mason()
    val div = blockDiv(mason)
    val heading = block(mason).apply { style.size = Size(Dimension.Points(300f), Dimension.Points(30f)) }
    val pin = block(mason).apply {
      style.float = org.nativescript.mason.masonkit.enums.Float.Right
      style.size = Size(Dimension.Points(80f), Dimension.Points(12f))
    }
    div.append(heading)
    div.append("one ")
    div.append(pin)
    div.append("two")
    Assert.assertEquals(3, div.node.children.size)
    div.applyLayoutFlat(div.node, div.computeAndLayout(300f, -1f))
    val line = div.node.children[1]
    Assert.assertEquals(listOf(220f, 30f, 30f), listOf(pin.node.computedX, pin.node.computedY, line.computedY))
    val floats = (line.view as TextView).engine.floatExclusions()
    Assert.assertEquals(listOf(220f, 0f, 300f, 12f, 2f), floats?.toList())

    pin.style.float = org.nativescript.mason.masonkit.enums.Float.None
    Assert.assertEquals(4, div.node.children.size)
    pin.style.float = org.nativescript.mason.masonkit.enums.Float.Left
    Assert.assertEquals(3, div.node.children.size)
  }

  @Test
  fun outOfFlowChildStaysInTheLine() {
    val mason = Mason()
    val div = blockDiv(mason)
    val pin = block(mason).apply { node.style.position = Position.Absolute }
    val end = bold(mason, "end")
    div.append("one ")
    div.append(pin)
    div.append("two ")
    div.append(end)

    val run = div.node.children[0]
    fun order() = div.node.getChildren().map { (it as? TextNode)?.data ?: if (it === pin.node) "pin" else "end" }
    Assert.assertEquals(listOf(run, pin.node), div.node.children.toList())
    Assert.assertEquals(listOf("one ", "pin", "two ", "end"), order())
    Assert.assertSame(div.node, pin.node.parent)

    div.node.addChildAt(TextNode(mason, "zero "), 0)
    Assert.assertEquals(listOf("zero ", "one ", "pin", "two ", "end"), order())
    Assert.assertEquals(2, div.node.children.size)

    pin.node.style.position = Position.Relative
    Assert.assertEquals(3, div.node.children.size)
    pin.node.style.position = Position.Absolute
    Assert.assertEquals(2, div.node.children.size)
    Assert.assertEquals(listOf("zero ", "one ", "pin", "two ", "end"), order())

    div.node.removeChild(pin.node)
    Assert.assertEquals(1, div.node.children.size)
    Assert.assertEquals(listOf("zero ", "one ", "two ", "end"), order())
  }

  private fun layOut(view: TextView, mason: Mason, width: Int) {
    NativeHelpers.nativeNodeComputeWithSizeAndLayout(mason.nativePtr, view.node.nativePtr, width.toFloat(), -1f)
    view.measure(
      MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY),
      MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
    )
    val height = maxOf(view.measuredHeight, view.node.computedHeight.toInt(), 1)
    view.layout(0, 0, width, height)
    view.draw(Canvas(Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)))
  }

  private fun tap(view: TextView, x: Float, y: Float) {
    val time = SystemClock.uptimeMillis()
    val down = MotionEvent.obtain(time, time, MotionEvent.ACTION_DOWN, x, y, 0)
    val up = MotionEvent.obtain(time, time + 50, MotionEvent.ACTION_UP, x, y, 0)
    view.onTouchEvent(down)
    view.onTouchEvent(up)
    down.recycle()
    up.recycle()
  }

  @Test
  fun inlineBoxIsARealChildLaidOutInItsText() {
    val mason = Mason()
    val div = blockDiv(mason)
    val box = mason.createView(context).apply {
      node.style.display = Display.InlineBlock
      node.style.setSizeWidth(60f, Dimension.Kind.Points.value)
      node.style.setSizeHeight(30f, Dimension.Kind.Points.value)
    }
    div.append("some text before ")
    div.append(box)
    div.append(" and after")

    NativeHelpers.nativeNodeComputeWithSizeAndLayout(mason.nativePtr, div.node.nativePtr, 1000f, -1f)
    div.measure(
      MeasureSpec.makeMeasureSpec(1000, MeasureSpec.EXACTLY),
      MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
    )
    div.layout(0, 0, 1000, maxOf(div.measuredHeight, 1))
    div.draw(Canvas(Bitmap.createBitmap(1000, maxOf(div.height, 1), Bitmap.Config.ARGB_8888)))

    val run = div.node.children[0].view as TextView
    Assert.assertSame(run, box.parent)
    Assert.assertEquals(60, box.width)
    Assert.assertEquals(30, box.height)
    Assert.assertTrue("box sits after the leading text", box.left > 0)
    Assert.assertTrue("box sits inside its text", box.right <= run.width && box.bottom <= run.height)

    box.node.style.display = Display.None
    run.engine.applyTextIfNeeded()
    Assert.assertNull("hidden box leaves its text", box.parent)
  }

  @Test
  fun spannedTextIsShownAsGivenWithItsSpans() {
    val mason = Mason()
    val tv = mason.createTextView(context, TextType.P)
    val spanned = android.text.SpannableString("red  and plain").apply {
      setSpan(android.text.style.ForegroundColorSpan(0xFFFF0000.toInt()), 0, 3, android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    }
    tv.text = spanned
    val built = tv.engine.applyTextIfNeeded()

    Assert.assertEquals("red  and plain", built.toString())
    val colors = built.getSpans(0, 3, android.text.style.ForegroundColorSpan::class.java)
    Assert.assertTrue("the text's own color span is kept", colors.any { it.foregroundColor == 0xFFFF0000.toInt() })
    Assert.assertEquals("red  and plain", tv.text.toString())
  }

  @Test
  fun tapOnFlattenedLinkClicksTheLinkThenBubbles() {
    val mason = Mason()
    val p = mason.createTextView(context, TextType.P)
    val link = mason.createTextView(context, TextType.A).apply { append("link") }
    p.append(link)
    p.append(" and some plain text after it")

    val order = mutableListOf<String>()
    link.addEventListener("click") { order.add("link") }
    p.addEventListener("click") { order.add("p") }

    layOut(p, mason, 1000)
    tap(p, p.paddingLeft + 4f, p.height / 2f)
    Assert.assertEquals(listOf("link", "p"), order)
  }

  @Test
  fun stopPropagationOnTheLinkKeepsTheClickFromTheParagraph() {
    val mason = Mason()
    val p = mason.createTextView(context, TextType.P)
    val link = mason.createTextView(context, TextType.A).apply { append("link") }
    p.append(link)
    p.append(" and more")

    val order = mutableListOf<String>()
    link.addEventListener("click") {
      order.add("link")
      it.stopPropagation()
    }
    p.addEventListener("click") { order.add("p") }

    layOut(p, mason, 1000)
    tap(p, p.paddingLeft + 4f, p.height / 2f)
    Assert.assertEquals(listOf("link"), order)
  }

  @Test
  fun inlineFlexDivInBlockKeepsPaddingAndCenteringAfterDraw() {
    val mason = Mason()
    val parent = mason.createScrollView(context).apply {
      visibleOverflowScrolls = false
      node.style.display = Display.Block
    }
    val box = mason.createScrollView(context).apply {
      visibleOverflowScrolls = false
      node.style.display = Display.InlineFlex
      node.style.alignItems = AlignItems.Center
      node.style.justifyContent = JustifyContent.Center
      node.style.setSizeHeight(100f, Dimension.Kind.Points.value)
      node.style.setPaddingLeft(40f, LengthPercentage.Kind.Points.value)
      node.style.setPaddingRight(40f, LengthPercentage.Kind.Points.value)
    }
    box.append("Click")
    // Preceding text shifts the inline box along the line, so TextView.layoutInlineBoxes
    // repositions `box` during onDraw after applyLayoutFlat has already placed its child.
    parent.append("Prefix ")
    parent.append(box)

    parent.measure(
      MeasureSpec.makeMeasureSpec(1000, MeasureSpec.EXACTLY),
      MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
    )
    parent.layout(0, 0, 1000, maxOf(parent.measuredHeight, 1))
    parent.draw(Canvas(Bitmap.createBitmap(1000, maxOf(parent.height, 1), Bitmap.Config.ARGB_8888)))

    val textChild = box.getChildAt(0)
    Assert.assertNotNull("inline-flex div should host its text child view", textChild)
    Assert.assertTrue(
      "text child should keep 40px left padding after inline-box layout, got left=${textChild.left}",
      textChild.left >= 39
    )
    Assert.assertTrue(
      "text child should stay vertically centered inside 100px box after inline-box layout, got top=${textChild.top} height=${textChild.height}",
      textChild.top > 10
    )
  }
}
