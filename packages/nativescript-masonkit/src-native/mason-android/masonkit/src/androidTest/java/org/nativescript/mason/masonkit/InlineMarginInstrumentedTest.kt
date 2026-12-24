package org.nativescript.mason.masonkit

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.view.View.MeasureSpec
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.AlignItems
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.TextType

@RunWith(AndroidJUnit4::class)
class InlineMarginInstrumentedTest {
  private val context = InstrumentationRegistry.getInstrumentation().targetContext

  /** The first and last inked column and the first inked row. */
  private fun ink(root: View): Triple<Int, Int, Int> {
    NativeHelpers.nativeNodeComputeWithSizeAndLayout(root.node.mason.nativePtr, root.node.nativePtr, 1000f, -1f)
    root.measure(
      MeasureSpec.makeMeasureSpec(1000, MeasureSpec.EXACTLY),
      MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
    )
    root.layout(0, 0, 1000, maxOf(root.measuredHeight, 1))
    val bitmap = Bitmap.createBitmap(1000, root.height, Bitmap.Config.ARGB_8888)
    root.draw(Canvas(bitmap).apply { drawColor(Color.WHITE) })
    val pixels = IntArray(bitmap.width * bitmap.height)
    bitmap.getPixels(pixels, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
    val inked = pixels.indices.filter { Color.green(pixels[it]) < 100 }
    return Triple(inked.minOf { it % 1000 }, inked.maxOf { it % 1000 }, inked.first() / 1000)
  }

  private fun line(style: (TextView) -> Unit): Pair<View, TextView> {
    val mason = Mason()
    val div = mason.createView(context)
    val span = mason.createTextView(context, TextType.Span).apply { append("HH") }
    div.append("HH ")
    div.append(span)
    div.append(" HH")
    style(span)
    return div to span
  }

  private fun end(style: (TextView) -> Unit): Int = ink(line(style).first).second

  @Test
  fun marginsOfInlineTextMakeRoomInTheLine() {
    val plain = end {}
    assertEquals(plain + 30, end { it.style.setMargin(30f, 0f, 0f, 0f) })
    assertEquals(plain + 30, end { it.style.setMargin(0f, 0f, 30f, 0f) })
    assertEquals(plain + 50, end { it.style.setMargin(30f, 40f, 20f, 40f) })
    assertEquals(plain - 10, end { it.style.setMargin(-10f, 0f, 0f, 0f) })
  }

  @Test
  fun marginsOfAnInlineBoxSurroundIt() {
    val plain = end { it.style.display = Display.InlineBlock }
    assertEquals(plain + 50, end { it.style.display = Display.InlineBlock; it.style.setMargin(30f, 0f, 20f, 0f) })
    val (_, _, top) = ink(line { it.style.display = Display.InlineBlock }.first)
    val (_, _, lower) = ink(line { it.style.display = Display.InlineBlock; it.style.setMargin(0f, 40f, 0f, 0f) }.first)
    assertEquals(top + 40f, lower.toFloat(), 1f)
  }

  @Test
  fun aMarginSetLaterMovesTheText() {
    val (div, span) = line {}
    val before = ink(div).second
    span.style.setMargin(30f, 0f, 0f, 0f)
    assertEquals(before + 30, ink(div).second)
  }

  @Test
  fun aLoneLineStartsAtTheTopOfATallerBox() {
    fun top(style: (TextView) -> Unit): Int {
      val mason = Mason()
      val div = mason.createView(context)
      val p = mason.createTextView(context, TextType.P).apply { append("HH") }
      div.append(p)
      style(p)
      return ink(div).third
    }
    val alone = top {}
    assertEquals(alone, top { it.style.setSizeHeight(200f, 1) })
    fun aligned(align: AlignItems, height: Float) = top {
      it.style.display = Display.Flex
      it.style.alignItems = align
      it.style.setSizeHeight(height, 1)
    }
    assertEquals(alone, aligned(AlignItems.Start, 200f))
    assertEquals(50f, (aligned(AlignItems.Center, 200f) - aligned(AlignItems.Center, 100f)).toFloat(), 1f)
    assertEquals(100f, (aligned(AlignItems.End, 200f) - aligned(AlignItems.End, 100f)).toFloat(), 1f)
  }
}
