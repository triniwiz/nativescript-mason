package org.nativescript.mason.masonkit

import android.view.MotionEvent
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.widget.EditText
import android.widget.FrameLayout
import androidx.core.widget.CompoundButtonCompat
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.AlignItems
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.FlexDirection
import org.nativescript.mason.masonkit.enums.JustifyContent
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

@RunWith(AndroidJUnit4::class)
class InputInstrumentedTest {

  private fun layoutInput(configure: (Input) -> Unit): Pair<Input, MasonNodeView> {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    val mason = Mason()
    mason.setDeviceScale(context.resources.displayMetrics.density)

    val root = mason.createView(context)
    root.style.display = Display.Flex
    root.style.flexDirection = FlexDirection.Column

    val input = Input(context, mason)
    configure(input)
    root.addView(input)

    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      val tree = root.computeAndLayout(400f, -1f)
      if (tree.nodeCount > 0) {
        root.applyLayoutFlat(root.node, tree)
      }
    }
    val nv = root.node.layoutTree.cursor
    nv.pointTo(1)
    return input to nv
  }

  @Test
  fun textFieldIsInsetByCssPaddingAndBorder() {
    val (input, nv) = layoutInput {
      it.configure { style ->
        style.border = "2 solid #000000"
        style.paddingCss = "10 12"
      }
    }

    val left = nv.paddingLeft.toInt() + nv.borderLeft.toInt()
    val top = nv.paddingTop.toInt() + nv.borderTop.toInt()
    val right = input.width - nv.paddingRight.toInt() - nv.borderRight.toInt()
    val bottom = input.height - nv.paddingBottom.toInt() - nv.borderBottom.toInt()

    assertTrue("padding+border must be non-zero (left=$left)", left > 0)
    assertEquals("textInput.left", left, input.textInput.left)
    assertEquals("textInput.top", top, input.textInput.top)
    assertEquals("textInput.right", right, input.textInput.right)
    assertEquals("textInput.bottom", bottom, input.textInput.bottom)
  }

  @Test
  fun aTouchOnThePaddingReachesTheControl() {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    val input = Mason().createInput(context).apply { style.paddingCss = "20" }
    layOutField(input, inText = false)
    assertTrue(input.textInput.left > 5 && input.textInput.top > 5)
    val touches = mutableListOf<Pair<Float, Float>>()
    input.textInput.setOnTouchListener { _, event -> touches.add(event.x to event.y) }
    for ((action, x) in listOf(MotionEvent.ACTION_DOWN to 3f, MotionEvent.ACTION_MOVE to 13f)) {
      val event = MotionEvent.obtain(0, 0, action, x, 3f, 0)
      input.dispatchTouchEvent(event)
      assertEquals(x, event.x)
      event.recycle()
    }
    assertEquals(listOf(0f to 0f, 10f to 0f), touches)
  }

  private fun layOutField(field: Element, inText: Boolean) {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    val mason = field.node.mason
    val root = mason.createView(context)
    if (inText) {
      val p = mason.createTextView(context, org.nativescript.mason.masonkit.enums.TextType.P)
      p.append("Name ")
      p.append(field)
      root.append(p)
    } else {
      root.append(field)
    }
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      val tree = root.computeAndLayout(400f, -1f)
      if (tree.nodeCount > 0) root.applyLayoutFlat(root.node, tree)
    }
  }

  private fun insetLeft(node: Node) = node.computedPaddingLeft.toInt() + node.computedBorderLeft.toInt()
  private fun insetTop(node: Node) = node.computedPaddingTop.toInt() + node.computedBorderTop.toInt()

  @Test
  fun textFieldInsideTextIsInsetByCssPaddingAndBorder() {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    val mason = Mason().apply { setDeviceScale(context.resources.displayMetrics.density) }
    val input = mason.createInput(context).apply {
      configure { style -> style.paddingCss = "10 12" }
    }
    layOutField(input, inText = true)

    assertTrue("the input is laid out inside the text (${input.width}x${input.height})", input.width > 0 && input.height > 0)
    assertEquals("textInput.left", insetLeft(input.node), input.textInput.left)
    assertEquals("textInput.top", insetTop(input.node), input.textInput.top)
  }

  @Test
  fun textAreaIsInsetByCssPaddingAndBorder() {
    for (inText in listOf(false, true)) {
      val context = InstrumentationRegistry.getInstrumentation().targetContext
      val mason = Mason().apply { setDeviceScale(context.resources.displayMetrics.density) }
      val area = mason.createTextArea(context).apply {
        configure { style -> style.paddingCss = "10 12" }
      }
      layOutField(area, inText)

      val where = if (inText) "inside text" else "in a block"
      assertTrue("padding+border is more than the UA default (${insetLeft(area.node)})", insetLeft(area.node) > 12)
      assertEquals("paddingLeft $where", insetLeft(area.node), area.paddingLeft)
      assertEquals("paddingTop $where", insetTop(area.node), area.paddingTop)
    }
  }

  @Test
  fun defaultTextFieldKeepsUserAgentPadding() {
    val (input, nv) = layoutInput { }
    assertTrue("default padding left > 0", nv.paddingLeft > 0f)
    assertTrue("default border left > 0", nv.borderLeft > 0f)
    assertEquals(
      "textInput.left = padding + border",
      nv.paddingLeft.toInt() + nv.borderLeft.toInt(), input.textInput.left
    )
  }

  @Test
  fun textAndPasswordFieldsAreNotMonospace() {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    val mason = Mason()
    for (type in listOf(Input.Type.Text, Input.Type.Password, Input.Type.Email)) {
      val input = Input(context, mason, type)
      assertTrue(
        "$type typeface must not be monospace",
        input.textInput.typeface !== android.graphics.Typeface.MONOSPACE
      )
    }
  }

  @Test
  fun placeholderFollowsFontSizeAndTextAlign() {
    val (input, _) = layoutInput {
      it.placeholder = "hint"
      it.configure { style ->
        style.fontSize = 24f
        style.textAlign = org.nativescript.mason.masonkit.enums.TextAlign.Center
      }
    }
    val tv = input.textInput
    val density = tv.resources.displayMetrics.density
    assertEquals("hint size", 24 * density, tv.textSize, 0.5f)
    assertTrue(
      "hint centered",
      tv.gravity and android.view.Gravity.HORIZONTAL_GRAVITY_MASK == android.view.Gravity.CENTER_HORIZONTAL
    )
  }

  @Test
  fun checkedSurvivesTypeChangeAndTracksTheUser() {
    val (input, _) = layoutInput { }
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      input.checked = true
      input.type = Input.Type.Checkbox
      assertTrue("checkbox shows checked set before the type", input.checkBoxInput.isChecked)

      input.checkBoxInput.performClick()
      assertEquals("a tap updates checked", false, input.checked)
      assertEquals("value stays the submitted string", "on", input.value)
    }
  }

  @Test
  fun settingCheckedFromCodeFiresNoInputEvent() {
    val (input, _) = layoutInput { it.type = Input.Type.Checkbox }
    var inputs = 0
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      input.addEventListener("input") { inputs++ }
      input.checked = true
      input.checked = false
      assertEquals("programmatic sets", 0, inputs)

      input.checkBoxInput.performClick()
      assertEquals("a user tap", 1, inputs)
    }
  }

  @Test
  fun radioFiresInputWhenChecked() {
    val (input, _) = layoutInput { it.type = Input.Type.Radio }
    val events = mutableListOf<String>()
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      input.addEventListener("input") { events += "input" }
      input.addEventListener("change") { events += "change" }
      input.radioInput.performClick()
      assertEquals(listOf("input", "change"), events)
      assertTrue(input.checked)
    }
  }

  @Test
  fun writingBackTypedValueKeepsCaret() {
    val (input, _) = layoutInput { it.value = "ab" }
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      val tv = input.textInput
      tv.setSelection(2)
      tv.text.insert(2, "c")
      input.value = "abc"
      assertEquals("abc", tv.text.toString())
      assertEquals("caret stays after typed char", 3, tv.selectionStart)
    }
  }

  @Test
  fun restylingKeepsCaret() {
    val (input, _) = layoutInput { it.value = "hello" }
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      val tv = input.textInput
      tv.setSelection(3)
      input.configure { style -> style.fontSize = 20f }
      assertEquals("caret survives a style change", 3, tv.selectionStart)
    }
  }

  @Test
  fun placeholderKeepsThemeColorsUntilPlaceholderColorIsSet() {
    val (input, _) = layoutInput { it.placeholder = "you@example.com" }
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      val themeDefault = android.widget.EditText(input.context).hintTextColors
      val initial = input.placeholderTextColors
      assertEquals("theme hint color, as in core", themeDefault.defaultColor, initial.defaultColor)

      input.setPlaceholderTextColor(0xFFFF0000.toInt())
      assertEquals("placeholder-color applies", 0xFFFF0000.toInt(), input.textInput.currentHintTextColor)

      input.setPlaceholderTextColor(initial)
      assertEquals("unset restores the theme colors", themeDefault.defaultColor, input.textInput.currentHintTextColor)
    }
  }

  private fun relayout(input: Input): MasonNodeView {
    val root = input.parent as View
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      root.applyLayoutFlat(root.node, root.computeAndLayout(400f, -1f))
    }
    return root.node.layoutTree.cursor.also { it.pointTo(1) }
  }

  @Test
  fun nonTextTypesGetNoUserAgentPadding() {
    for (type in listOf(Input.Type.Checkbox, Input.Type.Radio, Input.Type.Range, Input.Type.Date)) {
      val (input, nv) = layoutInput { it.type = type }
      assertEquals("$type padding", 0f, nv.paddingLeft)
      assertEquals("$type border", 0f, nv.borderLeft)
      val widget = input.getChildAt(0)
      assertEquals("$type widget is not inset", 0, widget.left)
    }
  }

  @Test
  fun dateFieldsFollowTheLocalesOrder() {
    val base = InstrumentationRegistry.getInstrumentation().targetContext
    val expected = mapOf(
      "en-US" to listOf("mm", "dd", "yyyy"),
      "en-AU" to listOf("dd", "mm", "yyyy"),
      "de-DE" to listOf("dd", "mm", "yyyy"),
      "ja-JP" to listOf("yyyy", "mm", "dd"),
      "bg-BG" to listOf("dd", "mm", "yyyy"),
    )
    val default = Locale.getDefault()
    try {
      for ((tag, hints) in expected) {
        val locale = Locale.forLanguageTag(tag)
        Locale.setDefault(locale)
        val context = base.createConfigurationContext(
          Configuration(base.resources.configuration).apply { setLocale(locale) }
        )
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
          val dateInput = Mason().createInput(context, Input.Type.Date).getChildAt(0) as FrameLayout
          val fields = (0 until dateInput.childCount).mapNotNull { dateInput.getChildAt(it) as? EditText }
          assertEquals(tag, hints, fields.map { it.hint.toString() })
        }
      }
    } finally {
      Locale.setDefault(default)
    }
  }

  @Test
  fun switchingBetweenTextTypesKeepsAuthorPadding() {
    val (input, before) = layoutInput {
      it.configure { style -> style.paddingCss = "8 12" }
    }
    val authorPadding = before.paddingLeft
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      input.value = "secret"
      input.type = Input.Type.Password
    }
    val after = relayout(input)
    assertEquals("padding survives text -> password", authorPadding, after.paddingLeft)
    assertEquals("text survives text -> password", "secret", input.value)
  }

  @Test
  fun checkboxValueIsHeldApartFromChecked() {
    val (input, _) = layoutInput { it.type = Input.Type.Checkbox }
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      assertEquals("default value", "on", input.value)
      input.checked = true
      input.value = "yes"
      assertTrue("setting value leaves checked alone", input.checked)
      assertEquals("yes", input.value)
    }
  }

  @Test
  fun paddingChangeWithAnUnchangedFrameReinsetsTheField() {
    val (input, _) = layoutInput {
      it.configure { style ->
        style.size = Size(Dimension.Points(300f), Dimension.Points(60f))
        style.paddingCss = "4"
      }
    }
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      input.configure { style -> style.paddingCss = "10" }
    }
    val nv = relayout(input)
    assertEquals("frame unchanged", 300, input.width)
    assertEquals("field follows the new padding", (nv.paddingLeft + nv.borderLeft).toInt(), input.textInput.left)
  }

  @Test
  fun insetNeverGoesNegative() {
    val (input, _) = layoutInput {
      it.configure { style ->
        style.size = Size(Dimension.Points(10f), Dimension.Points(10f))
        style.paddingCss = "20"
      }
    }
    assertTrue("width ${input.textInput.width}", input.textInput.width >= 0)
    assertTrue("height ${input.textInput.height}", input.textInput.height >= 0)
  }

  @Test
  fun newValueFromCodePutsTheCaretAtTheEnd() {
    val (input, _) = layoutInput { it.value = "hello" }
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      input.textInput.setSelection(2)
      input.value = "goodbye world"
      assertEquals(13, input.textInput.selectionStart)
    }
  }

  @Test
  fun settingAValueFromCodeFiresNoInputEvents() {
    val types = listOf(Input.Type.Text, Input.Type.Password, Input.Type.Date, Input.Type.Range)
    val values = mapOf(Input.Type.Date to "2026-12-25", Input.Type.Range to "30")
    for (type in types) {
      val (input, _) = layoutInput { it.type = type }
      val events = mutableListOf<String>()
      InstrumentationRegistry.getInstrumentation().runOnMainSync {
        input.addEventListener("input") { events += "input" }
        input.addEventListener("beforeinput") { events += "beforeinput" }
        input.value = values[type] ?: "hello"
      }
      assertEquals("$type value set from code", emptyList<String>(), events)
    }
  }

  @Test
  fun typingStillFiresInput() {
    val (input, _) = layoutInput { }
    var inputs = 0
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      input.addEventListener("input") { inputs++ }
      input.textInput.text.append("a")
    }
    assertEquals(1, inputs)
  }

  @Test
  fun placeholderFollowsItalic() {
    val (input, _) = layoutInput {
      it.placeholder = "hint"
      it.configure { style -> style.fontStyle = org.nativescript.fontmanager.FontStyle.Italic }
    }
    assertTrue("hint is italic", input.textInput.typeface?.isItalic == true)
  }

  @Test
  fun rangeValuesFollowTheWeb() {
    val (range, _) = layoutInput { it.type = Input.Type.Range }
    val sync = InstrumentationRegistry.getInstrumentation()
    assertEquals("a fresh range sits at its midpoint", "50", range.value)
    sync.runOnMainSync { range.value = "42.6" }
    assertEquals("a number rounds to the step", "43", range.value)
    sync.runOnMainSync { range.value = "250" }
    assertEquals("and clamps to max", "100", range.value)
    sync.runOnMainSync { range.value = "hello" }
    assertEquals("anything else is the midpoint", "50", range.value)
  }

  @Test
  fun valueSurvivesATypeChangeExceptIntoACheckbox() {
    val (range, _) = layoutInput {
      it.value = "30"
      it.type = Input.Type.Range
    }
    assertEquals("text -> range keeps the value", 30, range.rangeInput.progress)

    val (checkbox, _) = layoutInput {
      it.value = "hello"
      it.type = Input.Type.Checkbox
    }
    assertEquals("a checkbox keeps its own value", "on", checkbox.value)
  }

  @Test
  fun disabledReachesTheHostedControl() {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      val nodes = HTMLParser(Mason(), context).parse("<input disabled><input type=\"checkbox\" disabled>")
      val (text, checkbox) = nodes.map { it.view as Input }
      assertFalse(text.textInput.isEnabled)
      assertFalse(checkbox.checkBoxInput.isEnabled)

      text.type = Input.Type.Range
      assertFalse("kept across a type change", text.rangeInput.isEnabled)
      text.isEnabled = true
      assertTrue(text.rangeInput.isEnabled)
    }
  }

  @Test
  fun checkboxIsNotClippedOnTheRight() {
    val (input, _) = layoutInput {
      it.type = Input.Type.Checkbox
      it.checked = true
    }

    val drawableWidth = CompoundButtonCompat.getButtonDrawable(input.checkBoxInput)?.intrinsicWidth ?: 0
    assertTrue("buttonDrawable intrinsicWidth must be positive ($drawableWidth)", drawableWidth > 0)
    assertTrue(
      "checkbox width (${input.width}) must fit buttonDrawable ($drawableWidth)",
      input.width >= drawableWidth
    )

    val bitmap = Bitmap.createBitmap(input.width, input.height, Bitmap.Config.ARGB_8888)
    try {
      InstrumentationRegistry.getInstrumentation().runOnMainSync {
        input.checkBoxInput.jumpDrawablesToCurrentState()
        input.draw(Canvas(bitmap))
      }

      val rightEdgePixels = (0 until bitmap.height).count { y ->
        Color.alpha(bitmap.getPixel(bitmap.width - 1, y)) > 0
      }
      val interiorPixels = (0 until bitmap.width - 1).sumOf { x ->
        (0 until bitmap.height).count { y ->
          Color.alpha(bitmap.getPixel(x, y)) > 0
        }
      }
      assertTrue("checkbox interior must contain drawn pixels", interiorPixels > 0)
      assertEquals(
        "checkbox rightmost column (x=${bitmap.width - 1}) must not be clipped",
        0,
        rightEdgePixels
      )
    } finally {
      bitmap.recycle()
    }
  }

  @Test
  fun hiddenInputTakesNoSpaceInFlexSwitchTrack() {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    val density = context.resources.displayMetrics.density
    val mason = Mason().apply { setDeviceScale(density) }

    val track = mason.createView(context).apply {
      configure { style ->
        style.display = Display.Flex
        style.flexDirection = FlexDirection.Row
        style.alignItems = AlignItems.Center
        style.justifyContent = JustifyContent.FlexEnd
        style.size = Size(Dimension.Points(48f * density), Dimension.Points(28f * density))
        val pad = LengthPercentage.Points(4f * density)
        style.padding = Rect(pad, pad, pad, pad)
      }
    }

    val hidden = mason.createInput(context, Input.Type.Hidden).apply {
      name = "haptics"
      value = "on"
    }

    val thumb = mason.createView(context).apply {
      configure { style ->
        style.size = Size(Dimension.Points(20f * density), Dimension.Points(20f * density))
      }
    }

    track.addView(hidden)
    track.addView(thumb)

    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      val tree = track.computeAndLayout(48f * density, 28f * density)
      if (tree.nodeCount > 0) {
        track.applyLayoutFlat(track.node, tree)
      }
    }

    assertEquals("hidden input adds no child view", 0, hidden.childCount)
    assertEquals("hidden input is INVISIBLE", android.view.View.INVISIBLE, hidden.visibility)
    assertEquals("hidden width is 0", 0, hidden.width)
    assertEquals("hidden height is 0", 0, hidden.height)
    assertFalse("hidden input is not focusable", hidden.isFocusable)
    assertFalse("hidden input has no focusable descendants", hidden.hasFocusable())
    assertEquals(Input.Type.Hidden, hidden.type)
    assertEquals("haptics", hidden.name)
    assertEquals("on", hidden.value)

    val expectedThumb = (20f * density).roundToInt()
    val expectedLeft = (24f * density).roundToInt()
    assertTrue("thumb width=$expectedThumb got=${thumb.width}", abs(thumb.width - expectedThumb) <= 1)
    assertTrue("thumb height=$expectedThumb got=${thumb.height}", abs(thumb.height - expectedThumb) <= 1)
    assertTrue("thumb aligned right expectedLeft=$expectedLeft got=${thumb.left}", abs(thumb.left - expectedLeft) <= 1)
  }

  @Test
  fun hiddenInputMutatesValueWithoutAddingChildView() {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    val mason = Mason().apply { setDeviceScale(context.resources.displayMetrics.density) }
    val hidden = mason.createInput(context, Input.Type.Hidden)

    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      hidden.value = "on"
      assertEquals("on", hidden.value)
      assertEquals(0, hidden.childCount)

      hidden.value = "off"
      assertEquals("off", hidden.value)
      assertEquals(0, hidden.childCount)
    }
  }

  @Test
  fun hiddenInputEnforcesDisplayNoneAndRestoresAuthorDisplayOnTypeChange() {
    val (input, _) = layoutInput {
      it.type = Input.Type.Hidden
      it.style.display = Display.Flex
    }

    assertEquals("display stays none while hidden", Display.None, input.style.display)
    assertEquals("visibility stays INVISIBLE while hidden", android.view.View.INVISIBLE, input.visibility)
    assertEquals(0, input.width)
    assertEquals(0, input.height)

    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      input.type = Input.Type.Text
    }

    assertEquals("author display restored on transition to text", Display.Flex, input.style.display)
    assertEquals("visibility restored on transition to text", android.view.View.VISIBLE, input.visibility)
  }

  @Test
  fun dynamicTransitionTextToHiddenAndBackToTextPreservesValueAndLayout() {
    val (input, _) = layoutInput {
      it.value = "persist-me"
    }
    assertTrue("initial text input has non-zero width", input.width > 0)
    assertTrue("initial text input has non-zero height", input.height > 0)
    assertEquals(1, input.childCount)

    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      input.type = Input.Type.Hidden
    }
    relayout(input)

    assertEquals(0, input.childCount)
    assertEquals(android.view.View.INVISIBLE, input.visibility)
    assertEquals(0, input.width)
    assertEquals(0, input.height)
    assertEquals("value preserved when switching to hidden", "persist-me", input.value)

    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      input.type = Input.Type.Text
    }
    relayout(input)

    assertEquals(1, input.childCount)
    assertTrue("restored child is EditText", input.getChildAt(0) is EditText)
    assertEquals(android.view.View.VISIBLE, input.visibility)
    assertTrue("restored width > 0 (got ${input.width})", input.width > 0)
    assertTrue("restored height > 0 (got ${input.height})", input.height > 0)
    assertEquals("value preserved when returning to text", "persist-me", input.value)
  }

  @Test
  fun htmlParserParsesHiddenInput() {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      val nodes = HTMLParser(Mason(), context).parse("<input type=\"hidden\" name=\"haptics\" value=\"on\">")
      assertEquals(1, nodes.size)
      val input = nodes[0].view as Input
      assertEquals(Input.Type.Hidden, input.type)
      assertEquals("haptics", input.name)
      assertEquals("on", input.value)
      assertEquals(0, input.childCount)
      assertEquals(Display.None, input.style.display)
      assertEquals(android.view.View.INVISIBLE, input.visibility)
    }
  }
}
