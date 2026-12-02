package org.nativescript.mason.masonkit

import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.BorderStyle

/** Box shorthands parsed by mason-core straight into the style buffer. */
@RunWith(AndroidJUnit4::class)
class BoxShorthandTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val context = instrumentation.targetContext
  private val mason = Mason().apply { setDeviceScale(2f) }

  private fun style(): Style {
    val view = View(context, mason)
    return view.style
  }

  @Test
  fun sidesFollowTheShorthandOrder() {
    val s = style()
    s.paddingCss = "1px 10% 3px"
    assertEquals(LengthPercentage.Points(2f), s.padding.top)
    assertEquals(LengthPercentage.Percent(0.1f), s.padding.right)
    assertEquals(LengthPercentage.Points(6f), s.padding.bottom)
    assertEquals(LengthPercentage.Percent(0.1f), s.padding.left)

    s.marginCss = "auto 4px"
    assertEquals(LengthPercentageAuto.Auto, s.margin.top)
    assertEquals(LengthPercentageAuto.Points(8f), s.margin.left)

    s.insetCss = "1px 2px 3px 4px"
    assertEquals(LengthPercentageAuto.Points(8f), s.inset.left)
    assertEquals(LengthPercentageAuto.Points(6f), s.inset.bottom)
  }

  @Test
  fun invalidValuesAreIgnoredWhole() {
    val s = style()
    s.marginCss = "5px"
    s.marginCss = "1px red"
    s.paddingCss = "-1px"
    assertEquals(LengthPercentageAuto.Points(10f), s.margin.top)
    assertEquals(LengthPercentage.Points(0f), s.padding.top)
  }

  @Test
  fun borderFillsLeftOutParts() {
    val s = style()
    s.border = "2px dashed red"
    assertEquals(LengthPercentage.Points(4f), s.mBorderTop.width)
    assertEquals(BorderStyle.Dashed, s.mBorderLeft.style)
    assertEquals(Color.RED, s.mBorderBottom.color)
    assertEquals("2px dashed red", s.border)

    s.borderLeft = "thick"
    assertEquals(LengthPercentage.Points(10f), s.mBorderLeft.width)
    assertEquals(BorderStyle.Solid, s.mBorderLeft.style)
    assertEquals(Color.BLACK, s.mBorderLeft.color)
    assertEquals(BorderStyle.Dashed, s.mBorderRight.style)

    s.border = ""
    assertEquals(LengthPercentage.Points(0f), s.mBorderRight.width)
    assertEquals(BorderStyle.None, s.mBorderRight.style)
  }

  @Test
  fun radiusKeepsCornerShape() {
    val s = style()
    s.cornerShape = "squircle bevel"
    s.borderRadius = "4px 50% / 2px"
    assertEquals(Point(LengthPercentage.Points(8f), LengthPercentage.Points(4f)), s.borderTopLeftRadius)
    assertEquals(Point(LengthPercentage.Percent(0.5f), LengthPercentage.Points(4f)), s.borderTopRightRadius)
    assertEquals("squircle", s.cornerShapeTopLeft)
    assertEquals("bevel", s.cornerShapeTopRight)

    s.cornerShapeBottomRight = "superellipse(3)"
    assertEquals("superellipse(3)", s.cornerShapeBottomRight)
    s.cornerShapeBottomRight = "round round"
    assertEquals("superellipse(3)", s.cornerShapeBottomRight)
  }

  @Test
  fun textDecorationShorthandAndLonghands() {
    val s = style()
    s.setTextDecoration("underline line-through wavy red")
    assertEquals(Styles.DecorationLine.from(Styles.DecorationLine.UNDERLINE or Styles.DecorationLine.LINE_THROUGH), s.decorationLine)
    assertEquals(Styles.DecorationStyle.Wavy, s.decorationStyle)
    assertEquals(Color.RED, s.decorationColor)

    s.textDecorationStyle = "dotted"
    assertEquals(Styles.DecorationStyle.Dotted, s.decorationStyle)
    s.textDecorationStyle = "squiggly"
    assertEquals(Styles.DecorationStyle.Dotted, s.decorationStyle)
    s.textDecorationColor = "currentcolor"
    assertEquals("currentcolor", s.textDecorationColor)
    s.textDecorationLine = "overline"
    assertEquals("overline", s.textDecorationLine)

    s.setTextDecoration("dashed")
    assertEquals("none", s.textDecorationLine)
    assertEquals(Styles.DecorationStyle.Dashed, s.decorationStyle)
  }

  @Test
  fun borderSideLists() {
    val s = style()
    s.applyStyle(StyleWrite.Property.BORDER_WIDTH, "1px 2px")
    assertEquals(LengthPercentage.Points(2f), s.mBorderTop.width)
    assertEquals(LengthPercentage.Points(4f), s.mBorderLeft.width)
    s.applyStyle(StyleWrite.Property.BORDER_STYLE, "solid dashed")
    assertEquals(BorderStyle.Dashed, s.mBorderRight.style)
    s.applyStyle(StyleWrite.Property.BORDER_COLOR, "red green blue")
    assertEquals(Color.RED, s.mBorderTop.color)
    assertEquals(Color.BLUE, s.mBorderBottom.color)
  }
}
