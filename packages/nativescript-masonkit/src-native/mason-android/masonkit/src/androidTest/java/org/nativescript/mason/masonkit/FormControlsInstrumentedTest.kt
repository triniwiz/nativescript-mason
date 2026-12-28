package org.nativescript.mason.masonkit

import android.content.ClipData
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.TextView
import androidx.core.view.ContentInfoCompat
import androidx.core.view.ViewCompat
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.events.InputEvent
import org.nativescript.mason.masonkit.events.KeyboardEvent
import org.nativescript.mason.masonkit.input.TextInput
import org.nativescript.mason.masonkit.enums.TextType

private const val FRUIT = "\u001FApple\u001Eg\u001FCitrus\u001Ei\u001FLemon\u001Eid\u001FLime\u001E\u001FPear"

@RunWith(AndroidJUnit4::class)
class FormControlsInstrumentedTest {
  private val context get() = InstrumentationRegistry.getInstrumentation().targetContext

  private fun onMain(block: () -> Unit) = InstrumentationRegistry.getInstrumentation().runOnMainSync(block)

  private fun input(type: Input.Type) = Input(context, Mason(), type)

  private fun log(input: Element, vararg types: String): MutableList<String> {
    val log = mutableListOf<String>()
    for (type in types) input.addEventListener(type) { log.add(it.type) }
    return log
  }

  @Test
  fun selectReportsThePickedOptionOnce() = onMain {
    val input = input(Input.Type.Select)
    input.options = FRUIT
    assertEquals(-1, input.selectedIndex)
    input.selectedIndex = 1
    assertEquals(2, input.selectInput.selectedItemPosition)
    val log = log(input, "input", "change")
    input.selectedIndex = 0
    assertTrue(log.isEmpty())
    // What the menu calls for a tap on a line.
    input.selectInput.setSelection(4)
    assertEquals(3, input.selectedIndex)
    assertEquals(listOf("input", "change"), log)
    input.selectInput.setSelection(4)
    input.selectInput.setSelection(1)
    input.selectInput.setSelection(3)
    assertEquals(3, input.selectedIndex)
    assertEquals(2, log.size)
  }

  @Test
  fun selectWithNothingChosenShowsNothingAndTakesTheFirstOption() = onMain {
    val input = input(Input.Type.Select)
    input.options = FRUIT
    val shown = { (input.selectInput.adapter.getView(0, null, null) as TextView).text.toString() }
    assertEquals("", shown())
    val log = log(input, "change")
    input.selectInput.setSelection(0)
    assertEquals(0, input.selectedIndex)
    assertEquals("Apple", shown())
    assertEquals(listOf("change"), log)
    assertFalse((input.selectInput.adapter as android.widget.ListAdapter).isEnabled(1))
    assertFalse((input.selectInput.adapter as android.widget.ListAdapter).isEnabled(3))
    assertTrue((input.selectInput.adapter as android.widget.ListAdapter).isEnabled(2))
  }

  @Test
  fun rangeKeepsToItsLimitsAndSteps() = onMain {
    val input = input(Input.Type.Range)
    assertEquals("50", input.value)
    input.setBounds("10", "20", "4")
    input.value = "15.5"
    assertEquals("14", input.value)
    input.value = "99"
    assertEquals("18", input.value)
    input.setBounds("0", "1", "0.1")
    input.value = "0.3"
    assertEquals("0.3", input.value)
    input.setBounds("-1", "1", "any")
    input.value = "0.25"
    assertEquals(0.25, input.valueAsNumber, 0.002)
    input.value = "nope"
    assertEquals("0", input.value)
  }

  private fun focusOn(field: View) {
    field.onFocusChangeListener.onFocusChange(field, true)
  }

  private fun leave(field: View) {
    field.onFocusChangeListener.onFocusChange(field, false)
  }

  @Test
  fun leavingAnEditedFieldReportsChange() = onMain {
    val input = input(Input.Type.Text)
    val area = TextArea(context, Mason())
    for ((element, field) in listOf<Pair<Element, EditText>>(input to input.textInput, area to area)) {
      val log = log(element, "change", "blur")
      focusOn(field)
      leave(field)
      assertEquals(listOf("blur"), log)
      log.clear()
      focusOn(field)
      field.append("hi")
      leave(field)
      assertEquals(listOf("change", "blur"), log)
    }
    input.value = "from code"
    val log = log(input, "change")
    leave(input.textInput)
    assertTrue(log.isEmpty())
  }

  @Test
  fun theActionKeyIsAnEnterAndCommits() = onMain {
    val input = input(Input.Type.Text)
    focusOn(input.textInput)
    input.textInput.append("hi")
    val log = mutableListOf<String>()
    input.addEventListener("keydown") { log.add((it as KeyboardEvent).key) }
    input.addEventListener("change") { log.add("change") }
    input.textInput.onEditorAction(EditorInfo.IME_ACTION_DONE)
    assertEquals(listOf("Enter", "change"), log)
    input.textInput.append("!")
    input.addEventListener("keydown") { it.preventDefault() }
    input.textInput.onEditorAction(EditorInfo.IME_ACTION_DONE)
    assertEquals(listOf("Enter", "change", "Enter"), log)
  }

  @Test
  fun aReadOnlyFieldTakesNoEdits() = onMain {
    val input = input(Input.Type.Text)
    val area = TextArea(context, Mason())
    input.value = "kept"
    area.value = "kept"
    input.readOnly = true
    area.readOnly = true
    for (field in listOf(input.textInput, area)) {
      field.append("x")
      field.text.delete(0, 2)
      assertEquals("kept", field.text.toString())
      assertNull(field.onCreateInputConnection(EditorInfo()))
    }
    input.value = "code"
    assertEquals("code", input.value)
    input.type = Input.Type.Password
    input.textInput.append("x")
    assertEquals("code", input.value)
    input.readOnly = false
    input.textInput.append("x")
    assertEquals("codex", input.value)
  }

  @Test
  fun activatingTogglesACheckboxAndOnlyChecksARadio() = onMain {
    val box = input(Input.Type.Checkbox)
    val log = log(box, "change")
    box.activateControl()
    assertTrue(box.checked)
    box.activateControl()
    assertFalse(box.checked)
    assertEquals(2, log.size)
    val radio = input(Input.Type.Radio)
    radio.activateControl()
    radio.activateControl()
    assertTrue(radio.checked)
  }

  @Test
  fun aDateIsEmptyUntilFilledIn() = onMain {
    val input = input(Input.Type.Date)
    assertEquals("", input.value)
    input.value = "2024-02-29"
    assertEquals("2024-02-29", input.value)
    input.value = ""
    assertEquals("", input.value)
    val log = log(input, "change")
    leave(input.dateInput.dayInput)
    assertEquals("", input.value)
    assertTrue(log.isEmpty())
    input.isEnabled = false
    assertFalse(input.dateInput.dayInput.isEnabled)
  }

  @Test
  fun pastingInsertsTheText() = onMain {
    val input = input(Input.Type.Text)
    input.value = "ab"
    input.textInput.setSelection(1)
    val log = log(input, "beforeinput", "input")
    // What the paste menu does; the clipboard itself is only open to a focused app.
    val paste = {
      val clip = ClipData.newPlainText("", "two\nlines")
      ViewCompat.performReceiveContent(input.textInput, ContentInfoCompat.Builder(clip, ContentInfoCompat.SOURCE_CLIPBOARD).build())
    }
    paste()
    assertEquals("atwo linesb", input.value)
    assertEquals(listOf("beforeinput", "input"), log)
    input.addEventListener("beforeinput") { it.preventDefault() }
    paste()
    assertEquals("atwo linesb", input.value)
  }

  @Test
  fun eachEditRaisesOneBeforeinputAndOneInput() = onMain {
    for (element in listOf<Element>(input(Input.Type.Text), TextArea(context, Mason()))) {
      val field = if (element is Input) element.textInput else element as TextInput
      val log = mutableListOf<String>()
      var prevent = false
      for (type in arrayOf("beforeinput", "input")) element.addEventListener(type) {
        it as InputEvent
        log.add("$type ${it.inputType} ${it.data}")
        if (prevent) it.preventDefault()
      }
      val keyboard = field.onCreateInputConnection(EditorInfo())!!
      keyboard.commitText("a", 1)
      assertEquals(listOf("beforeinput insertText a", "input insertText a"), log)
      log.clear()
      keyboard.setComposingText("he", 1)
      keyboard.setComposingText("hey", 1)
      keyboard.commitText("hey", 1)
      assertEquals("ahey", field.text.toString())
      assertEquals(
        listOf("he", "hey").flatMap { listOf("beforeinput insertCompositionText $it", "input insertCompositionText $it") },
        log
      )
      log.clear()
      keyboard.deleteSurroundingText(1, 0)
      assertEquals(listOf("beforeinput deleteContentBackward null", "input deleteContentBackward null"), log)
      log.clear()
      prevent = true
      keyboard.deleteSurroundingText(1, 0)
      keyboard.commitText("b", 1)
      assertEquals("ahe", field.text.toString())
      assertEquals(2, log.size)
    }
  }

  @Test
  fun compositionEventsFollowTheKeyboard() = onMain {
    for (element in listOf<Element>(input(Input.Type.Text), TextArea(context, Mason()))) {
      val field = if (element is Input) element.textInput else element as TextInput
      val log = mutableListOf<String>()
      for (type in arrayOf("compositionstart", "compositionupdate", "compositionend", "beforeinput", "input")) element.addEventListener(type) {
        it as InputEvent
        log.add(listOfNotNull(type, it.inputType, it.data, if (it.isComposing) "composing" else null).joinToString(" "))
      }
      fun taken() = log.toList().also { log.clear() }
      val keyboard = field.onCreateInputConnection(EditorInfo())!!
      keyboard.commitText("a", 1)
      assertEquals(listOf("beforeinput insertText a", "input insertText a"), taken())

      keyboard.setComposingText("に", 1)
      assertEquals(
        listOf(
          "compositionstart  composing",
          "beforeinput insertCompositionText に composing",
          "compositionupdate に composing",
          "input insertCompositionText に composing"
        ), taken()
      )
      keyboard.commitText("二", 1)
      assertEquals("a二", field.text.toString())
      assertEquals(
        listOf(
          "beforeinput insertCompositionText 二 composing",
          "compositionupdate 二 composing",
          "input insertCompositionText 二 composing",
          "compositionend 二 composing"
        ), taken()
      )

      keyboard.setComposingRegion(0, 1)
      keyboard.setComposingText("ab", 1)
      assertEquals("compositionstart a composing", taken().first())
      keyboard.finishComposingText()
      assertEquals(listOf("compositionend ab composing"), taken())

      field.setSelection(field.length())
      keyboard.setComposingText("x", 1)
      taken()
      keyboard.setComposingText("", 1)
      assertEquals("ab二", field.text.toString())
      assertEquals("compositionend  composing", taken().last())
      keyboard.finishComposingText()
      assertTrue(taken().isEmpty())
    }
  }

  @Test
  fun enterInATextAreaIsALineBreak() = onMain {
    val area = TextArea(context, Mason())
    val log = mutableListOf<String>()
    for (type in arrayOf("beforeinput", "input")) area.addEventListener(type) { log.add("$type ${(it as InputEvent).inputType} ${it.data}") }
    area.onCreateInputConnection(EditorInfo())!!.commitText("\n", 1)
    assertEquals("\n", area.value)
    assertEquals(listOf("beforeinput insertLineBreak null", "input insertLineBreak null"), log)
  }

  @Test
  fun theSelectionCanBeReadAndSet() = onMain {
    for (type in listOf(Input.Type.Text, Input.Type.Password)) {
      val input = input(type)
      input.value = "h\uD83D\uDC4Dllo"
      assertEquals(listOf(6, 6), listOf(input.selectionStart, input.selectionEnd))
      input.setSelection(1, 3)
      assertEquals(listOf(1, 3), listOf(input.selectionStart, input.selectionEnd))
    }
    assertEquals(0, input(Input.Type.Checkbox).selectionEnd)
  }

  @Test
  fun undoAndRedoStepThroughTheEdits() = onMain {
    val input = input(Input.Type.Text)
    input.value = "x"
    val field = input.textInput
    val keyboard = field.onCreateInputConnection(EditorInfo())!!
    keyboard.commitText("a", 1)
    keyboard.setComposingText("hey", 1)
    keyboard.finishComposingText()
    val log = log(input, "input")
    val seen = mutableListOf<String>()
    repeat(3) { field.undo(); seen.add(input.value) }
    repeat(3) { field.redo(); seen.add(input.value) }
    assertEquals(listOf("xa", "x", "x", "xa", "xahey", "xahey"), seen)
    assertEquals(4, log.size)
  }

  @Test
  fun settingATextAreaFromCodeFiresNoInput() = onMain {
    val area = TextArea(context, Mason())
    val log = log(area, "beforeinput", "input")
    area.value = "from code"
    assertTrue(log.isEmpty())
    area.maxLength = 3
    area.onCreateInputConnection(EditorInfo())!!.commitText("x", 1)
    assertEquals("from code", area.value)
  }

  @Test
  fun aSelectIsAsWideAsItsWidestOptionAndDrawsAChevron() = onMain {
    fun widthOf(options: String): Pair<Int, Input> {
      val mason = Mason()
      mason.setDeviceScale(context.resources.displayMetrics.density)
      val root = mason.createView(context)
      val input = Input(context, mason, Input.Type.Select)
      input.options = options
      input.selectedIndex = 0
      root.addView(input)
      val tree = root.computeAndLayout(2000f, -1f)
      root.applyLayoutFlat(root.node, tree)
      return input.width to input
    }
    val (narrow, input) = widthOf("\u001FA")
    val (wide, _) = widthOf("\u001FA\u001E\u001FA much longer option")
    assertTrue("$wide $narrow", wide > narrow * 2)

    val bitmap = Bitmap.createBitmap(input.width, input.height, Bitmap.Config.ARGB_8888)
    input.draw(Canvas(bitmap))
    val x = input.width - (10 * context.resources.displayMetrics.density).toInt()
    val inked = { (0 until input.height).count { bitmap.getPixel(x, it) ushr 24 > 128 } }
    val withChevron = inked()
    input.appearance = Input.Appearance.None
    bitmap.eraseColor(0)
    input.draw(Canvas(bitmap))
    assertTrue("$withChevron ${inked()}", withChevron > inked())
  }

  @Test
  fun markupGivesControlsTheirAttributes() = onMain {
    val root = Mason().createView(context)
    root.innerHTML = """
      <input type="range" value="300" max="400" step="50">
      <input type="checkbox" checked>
      <input maxlength="3" readonly value="abcd">
      <textarea>
      two &amp; lines
      </textarea>
      <select><option> One <option value="2" selected>Two</option>
        <optgroup label="More" disabled><option label="Three">3</option></optgroup></select>
      <p>after</p>
    """
    val inputs = mutableListOf<Input>()
    val areas = mutableListOf<TextArea>()
    fun visit(node: Node) {
      (node.view as? Input)?.let { inputs.add(it) }
      (node.view as? TextArea)?.let { areas.add(it) }
      node.children.forEach(::visit)
    }
    visit(root.node)
    assertEquals(listOf(Input.Type.Range, Input.Type.Checkbox, Input.Type.Text, Input.Type.Select), inputs.map { it.type })
    assertEquals("300", inputs[0].value)
    assertTrue(inputs[1].checked)
    assertEquals("abcd", inputs[2].value)
    assertEquals(3, inputs[2].maxLength)
    assertTrue(inputs[2].readOnly)
    assertEquals("two & lines", areas.single().value.trim())
    assertEquals("\u001FOne\u001E\u001FTwo\u001Eg\u001FMore\u001Eid\u001FThree", inputs[3].options)
    assertEquals(1, inputs[3].selectedIndex)
  }

  @Test
  fun maxLengthStopsTypingButNotCode() = onMain {
    val input = input(Input.Type.Text)
    val area = TextArea(context, Mason())
    input.maxLength = 4
    area.maxLength = 4
    for (field in listOf(input.textInput, area)) {
      field.append("abc")
      field.append("de")
      field.append("f")
      assertEquals("abcd", field.text.toString())
    }
    input.value = "longer than that"
    area.value = "longer than that"
    assertEquals("longer than that", input.value)
    assertEquals("longer than that", area.value)
    input.type = Input.Type.Password
    input.value = ""
    input.textInput.append("abcdef")
    assertEquals("abcd", input.value)
  }

  @Test
  fun aDisabledControlFadesItsTextUnlessCssColorsIt() = onMain {
    val field = input(Input.Type.Text)
    val area = TextArea(context, Mason())
    val button = Mason().createButton(context)
    for (view in listOf(field, area, button)) {
      view.isEnabled = false
      assertEquals(0x66000000, (view as Element).style.resolvedColor)
    }
    field.style.color = 0xFF112233.toInt()
    assertEquals(0xFF112233.toInt(), field.style.resolvedColor)
    for (view in listOf(area, button)) {
      view.isEnabled = true
      assertEquals(0xFF000000.toInt(), (view as Element).style.resolvedColor)
    }
  }

  @Test
  fun aDateSetFromCodeIsNotInput() = onMain {
    val input = input(Input.Type.Date)
    val log = log(input, "input", "change")
    input.value = "2024-02-29"
    input.style.fontSize = 20f
    input.style.color = 0xFF112233.toInt()
    assertTrue(log.isEmpty())
    assertEquals("2024-02-29", input.value)
  }

  @Test
  fun aButtonKeepsItsOwnTextColor() = onMain {
    val mason = Mason()
    val root = mason.createView(context)
    root.style.color = -1
    val button = mason.createButton(context)
    val label = mason.createTextView(context, TextType.Span)
    val submit = input(Input.Type.Submit)
    val field = input(Input.Type.Text)
    button.addView(label)
    for (view in listOf(button, submit, field)) root.addView(view)
    for (style in listOf(button.style, label.style, submit.style)) assertEquals(0xFF000000.toInt(), style.resolvedColor)
    assertEquals(-1, field.style.resolvedColor)
    field.style.prepareMut()
    field.style.values.putInt(StyleKeys.FONT_COLOR, 0xFF112233.toInt())
    field.style.values.put(StyleKeys.FONT_COLOR_STATE, StyleState.INHERITED)
    field.isEnabled = false
    assertEquals(0x66112233, field.style.resolvedColor)
    button.style.color = 0xFF00FF00.toInt()
    assertEquals(0xFF00FF00.toInt(), label.style.resolvedColor)
  }
}
