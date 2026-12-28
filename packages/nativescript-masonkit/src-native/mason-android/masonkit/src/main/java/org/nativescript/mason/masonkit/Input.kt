package org.nativescript.mason.masonkit

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.PorterDuff
import android.graphics.drawable.Drawable
import android.graphics.drawable.StateListDrawable
import android.net.Uri
import android.os.Build
import android.provider.OpenableColumns
import android.text.InputType
import android.text.SpannableStringBuilder
import android.util.AttributeSet
import android.util.TypedValue
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.AdapterView
import android.widget.CheckBox
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.RadioButton
import android.widget.SeekBar
import android.widget.TextView
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.content.res.AppCompatResources
import androidx.core.content.ContextCompat
import androidx.core.graphics.toColorInt
import androidx.core.widget.CompoundButtonCompat
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.TextAlign
import org.nativescript.mason.masonkit.events.Event
import org.nativescript.mason.masonkit.events.EventOptions
import org.nativescript.mason.masonkit.events.FileInputEvent
import org.nativescript.mason.masonkit.events.InputEvent
import org.nativescript.mason.masonkit.events.KeyboardEvent
import org.nativescript.mason.masonkit.input.ColorInput
import org.nativescript.mason.masonkit.input.DateInput
import org.nativescript.mason.masonkit.input.FileInputControl
import org.nativescript.mason.masonkit.input.SelectInput
import org.nativescript.mason.masonkit.input.TextInput
import org.nativescript.mason.masonkit.input.TextInputOwner
import java.math.BigDecimal
import java.math.RoundingMode
import java.util.Calendar
import java.util.Date
import java.util.Locale
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.roundToInt
import org.nativescript.mason.masonkit.enums.Direction

// How finely a range with `step="any"` slides.
private const val FREE_RANGE_STEPS = 1000

@SuppressLint("DiscouragedPrivateApi")
class Input @JvmOverloads constructor(
  context: Context, attrs: AttributeSet? = null, override: Boolean = false
) : FrameLayout(context, attrs), Element, MeasureFunc, StyleChangeListener, TextInputOwner {

  override val view: View
    get() = this

  override val style: Style
    get() = node.style

  override lateinit var node: Node
    private set

  override fun getAlpha(): Float = (if (::node.isInitialized) node.fade else null) ?: super.getAlpha()

  override fun setAlpha(alpha: Float) =
    if (::node.isInitialized) Opacity.set(node, this, alpha) { super.setAlpha(it) } else super.setAlpha(alpha)

  // As in core's TextField, the hint keeps the theme's colors unless CSS sets placeholder-color.
  val placeholderTextColors: ColorStateList
    get() = textInput.hintTextColors

  fun setPlaceholderTextColor(color: Int) {
    textInput.setHintTextColor(color)
  }

  fun setPlaceholderTextColor(colors: ColorStateList) {
    textInput.setHintTextColor(colors)
  }

  override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
    style.mBackground?.layers?.forEach {
      it.shader = null
      it.shaderWidth = -1
      it.shaderHeight = -1
    } // force rebuild on next draw
    style.invalidateBorderRendererSize()
    style.onViewSizeChanged(this)
    super.onSizeChanged(w, h, oldw, oldh)
  }


  // The mask and clip-path cover the whole draw: own box, content and children (see Mask.kt).
  override fun draw(canvas: Canvas) {
    if (type == Type.Hidden) return
    val save = beginMask(this, style, canvas)
    super.draw(canvas)
    endMask(style, canvas, save)
  }

  // A touch outside the clip-path passes through to what's beneath (see ClipPath.kt).
  override fun dispatchTouchEvent(ev: android.view.MotionEvent): Boolean =
    dispatchMasonTouch(ev) { event ->
      if (event.actionMasked == android.view.MotionEvent.ACTION_DOWN) moveTouchIntoControl(event)
      event.offsetLocation(touchShiftX, touchShiftY)
      super.dispatchTouchEvent(event).also { event.offsetLocation(-touchShiftX, -touchShiftY) }
    }

  private var touchShiftX = 0f
  private var touchShiftY = 0f

  /** The padding and border belong to the control: a touch there lands on its nearest edge. */
  private fun moveTouchIntoControl(event: android.view.MotionEvent) {
    touchShiftX = 0f
    touchShiftY = 0f
    val control = (0 until childCount).map { getChildAt(it) }.firstOrNull { it.visibility == VISIBLE } ?: return
    if (control.width == 0 || control.height == 0) return
    touchShiftX = event.x.coerceIn(control.left.toFloat(), control.right - 1f) - event.x
    touchShiftY = event.y.coerceIn(control.top.toFloat(), control.bottom - 1f) - event.y
  }

  override fun dispatchHoverEvent(event: android.view.MotionEvent): Boolean =
    dispatchMasonHover(event) { super.dispatchHoverEvent(it) }

  override fun drawChild(canvas: Canvas, child: android.view.View, drawingTime: Long): Boolean =
    drawChildAndOutline(style, canvas, child) { super.drawChild(canvas, child, drawingTime) }

  override fun dispatchDraw(canvas: Canvas) {
    // Draw children's outset box shadows at parent level, after this view's own
    // background/border so an opaque parent background can't paint over them.
    ViewUtils.dispatchDraw(
      this,
      canvas,
      style,
      ignoreBorder = type.isCheckable && drawsNativeControl,
      beforeChildren = { c -> ViewUtils.drawChildrenOutsetShadows(this, c) }
    ) {
      super.dispatchDraw(it)
      Outline.flush(style, it)
    }
  }


  override fun onBeforeInput(
    type: String,
    data: String?,
    options: EventOptions?
  ): Boolean {
    val event = InputEvent(
      type = "beforeinput",
      data = data,
      inputType = type,
      options
    ).apply {
      target = this@Input
    }

    node.mason.dispatch(event)

    return !event.defaultPrevented
  }

  internal val textInput: TextInput by lazy {
    TextInput(context).apply {
      owner = this@Input
      isSingleLine = true
      maxLines = 1
      textSize = style.fontSize.toFloat()
      setHorizontallyScrolling(true)
      setPadding(0, 0, 0, 0)
      includeFontPadding = false
      background = null
      ellipsize = null
      inputType =
        InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD // disable spell checker
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        textCursorDrawable = null
      }
      maxLength = this@Input.maxLength
      readOnly = this@Input.readOnly
      setOnEditorActionListener { _, _, key ->
        // The keyboard's action key comes without a key event, a hardware Enter on its way down.
        if (key != null && (key.action != android.view.KeyEvent.ACTION_DOWN || key.repeatCount > 0)) {
          return@setOnEditorActionListener false
        }
        val event = KeyboardEvent("keydown", "Enter").apply { target = this@Input }
        node.mason.dispatch(event)
        if (!event.defaultPrevented) commitChange()
        event.defaultPrevented
      }
    }
  }

  internal val selectInput: SelectInput by lazy {
    SelectInput(context, this).apply {
      styleText = { applyFieldStyle(it) }
      chevronColor = style.resolvedColor
      drawsChevron = appearance == Appearance.Auto
    }
  }

  /** The lines of a `<select>`; see [SelectInput.options]. */
  var options: String
    get() = selectInput.options
    set(value) {
      selectInput.options = value
      invalidateLayout()
    }

  /** The chosen option of a `<select>`, counted without group titles; -1 for none. */
  var selectedIndex: Int
    get() = selectInput.selectedIndex
    set(value) {
      selectInput.selectedIndex = value
    }

  /** The text can be selected and copied but not edited. */
  var readOnly: Boolean = false
    set(value) {
      field = value
      if (type.isTextLike) textInput.readOnly = value
    }

  /** Where the text's selection starts and ends, in UTF-16 units; 0 for a type without a text field. */
  val selectionStart: Int
    get() = if (type.isTextLike) textInput.selectionStart.coerceAtLeast(0) else 0

  val selectionEnd: Int
    get() = if (type.isTextLike) textInput.selectionEnd.coerceAtLeast(0) else 0

  fun setSelection(start: Int, end: Int) {
    if (type.isTextLike) textInput.setSelection(start, end)
  }

  /** Does what a tap on the control does: toggles it, or opens its picker or menu. */
  fun activateControl() {
    when (type) {
      Type.Checkbox -> checkBoxInput.toggle()
      Type.Radio -> radioInput.isChecked = true
      Type.Color -> colorInput.performClick()
      Type.File -> fileInput.onPickFile?.invoke()
      Type.Date -> dateInput.showPicker()
      Type.Select -> selectInput.performClick()
      else -> {}
    }
  }

  private var dateLimits = "" to ""
  private var rangeMin = 0.0
  private var rangeMax = 100.0
  private var rangeStep = 1.0

  /** `min`, `max` and `step` as written; an empty or invalid one takes HTML's default. */
  fun setBounds(min: String, max: String, step: String) {
    val kept = if (type == Type.Range) value else null
    rangeMin = min.toFiniteOrNull() ?: 0.0
    rangeMax = max.toFiniteOrNull() ?: 100.0
    rangeStep = step.toFiniteOrNull()?.takeIf { it > 0 } ?: if (step.trim().equals("any", true)) 0.0 else 1.0
    dateLimits = min to max
    if (type == Type.Date) dateInput.setLimits(min, max)
    if (kept != null) {
      rangeInput.max = rangeSteps
      value = kept
    }
  }

  private fun String.toFiniteOrNull(): Double? = trim().toDoubleOrNull()?.takeIf { it.isFinite() }

  private val rangeUnit: Double
    get() = if (rangeStep > 0) rangeStep else (rangeMax - rangeMin) / FREE_RANGE_STEPS

  // How many steps fit; the slider's own unit.
  private val rangeSteps: Int
    get() = if (rangeMax <= rangeMin) 0 else floor((rangeMax - rangeMin) / rangeUnit + 1e-9).toInt()

  // Formats as JavaScript does: no trailing zeros, no error from adding up steps such as 0.1.
  private fun rangeValueAt(progress: Int): String =
    BigDecimal(rangeMin + progress * rangeUnit).setScale(10, RoundingMode.HALF_EVEN).stripTrailingZeros()
      .let { if (it.signum() == 0) "0" else it.toPlainString() }

  internal val buttonInput: TextView by lazy {
    TextView(context).apply {
      background = null
      includeFontPadding = false
      setPadding(0, 0, 0, 0)
      isAllCaps = false
      gravity = android.view.Gravity.CENTER_HORIZONTAL or android.view.Gravity.CENTER_VERTICAL
      setOnClickListener {
        node.mason.dispatch(
          Event(
            type = "click",
          ).apply {
            target = this@Input
          }
        )
      }
    }
  }

  internal val submitInput: TextView by lazy {
    TextView(context).apply {
      background = null
      includeFontPadding = false
      setPadding(0, 0, 0, 0)
      isAllCaps = false
      gravity = android.view.Gravity.CENTER_HORIZONTAL or android.view.Gravity.CENTER_VERTICAL
      setOnClickListener {
        node.mason.dispatch(
          Event(
            type = "click",
          ).apply {
            target = this@Input
          }
        )
      }
    }
  }

  private val systemGreen = "#4CAF50".toColorInt()

  private val systemGray = "#9E9E9E".toColorInt()

  fun setCheckboxColors(
    checkBox: CheckBox,
    checkedColor: Int = systemGreen,
    uncheckedColor: Int = systemGray
  ) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.LOLLIPOP) {
      checkBox.buttonTintList = ColorStateList(
        arrayOf(
          intArrayOf(android.R.attr.state_checked),
          intArrayOf(-android.R.attr.state_checked)
        ),
        intArrayOf(
          checkedColor,
          uncheckedColor
        )
      )
    } else {
      setCheckboxColorsPre21(checkBox, checkedColor, uncheckedColor)
    }

  }

  private fun setCheckboxColorsPre21(
    checkBox: CheckBox,
    checkedColor: Int,
    uncheckedColor: Int
  ) {
    fun makeDrawable(color: Int): Drawable {
      val d = ContextCompat.getDrawable(
        checkBox.context,
        android.R.drawable.checkbox_off_background
      )!!.mutate()

      d.setColorFilter(color, PorterDuff.Mode.SRC_IN)
      return d
    }

    val checked = makeDrawable(checkedColor)
    val unchecked = makeDrawable(uncheckedColor)

    val states = StateListDrawable().apply {
      addState(intArrayOf(android.R.attr.state_checked), checked)
      addState(intArrayOf(), unchecked)
    }

    checkBox.buttonDrawable = states
  }

  internal val checkBoxInput: CheckBox by lazy {
    CheckBox(context).apply {
      setCheckboxColors(this)
      setOnCheckedChangeListener { checkBox, isChecked ->
        if (settingChecked) return@setOnCheckedChangeListener
        val before = InputEvent(
          type = "beforeinput",
          data = isChecked,
          inputType = Event.InputType.InsertReplacementText.value
        ).apply {
          target = this@Input
        }

        node.mason.dispatch(before)

        if (before.defaultPrevented) {
          setCheckedWidget(!isChecked)
          return@setOnCheckedChangeListener
        }

        checkedState = isChecked
        node.mason.dispatch(
          InputEvent("input", isChecked, Event.InputType.InsertReplacementText.value).apply {
            target = this@Input
          }
        )

        node.mason.dispatch(
          InputEvent("change", isChecked, Event.InputType.InsertReplacementText.value).apply {
            target = this@Input
          }
        )
      }
    }
  }

  internal val dateInput: DateInput by lazy {
    DateInput(context).apply {
      owner = this@Input
    }
  }

  internal val radioInput: RadioButton by lazy {
    RadioButton(context).apply {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.LOLLIPOP) {
        buttonTintList = ColorStateList(
          arrayOf(
            intArrayOf(android.R.attr.state_checked),
            intArrayOf(-android.R.attr.state_checked)
          ),
          intArrayOf(
            systemGreen,
            systemGray
          )
        )
      }

      setOnCheckedChangeListener { _, isChecked ->
        if (settingChecked) return@setOnCheckedChangeListener
        checkedState = isChecked
        if (isChecked) {
          node.mason.dispatch(InputEvent("input", true).apply { target = this@Input })
          node.mason.dispatch(InputEvent("change", true).apply { target = this@Input })
        }
      }
    }
  }

  internal val rangeInput: SeekBar by lazy {
    SeekBar(context).apply {
      max = rangeSteps
      // A range starts at its midpoint, as on the web.
      progress = (max + 1) / 2
      isClickable = true
      isFocusable = true
      thumb = AppCompatResources.getDrawable(context, R.drawable.seekbar_thumb_web)
      progressDrawable =
        AppCompatResources.getDrawable(context, R.drawable.seekbar_track_web_bordered)
      setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {

        override fun onProgressChanged(sb: SeekBar, value: Int, fromUser: Boolean) {
          if (!fromUser) return

          val before = InputEvent(
            "beforeinput", rangeValueAt(value),
            Event.InputType.InsertReplacementText.value
          ).apply {
            target = this@Input
          }

          node.mason.dispatch(before)
          if (before.defaultPrevented) return

          node.mason.dispatch(
            InputEvent(
              "input", rangeValueAt(value),
              Event.InputType.InsertReplacementText.value
            ).apply {
              target = this@Input
            }
          )
        }

        override fun onStopTrackingTouch(sb: SeekBar) {
          node.mason.dispatch(
            InputEvent(
              "change", rangeValueAt(sb.progress),
              Event.InputType.InsertReplacementText.value
            ).apply {
              target = this@Input
            }
          )
        }

        override fun onStartTrackingTouch(sb: SeekBar) {}
      })
    }
  }

  internal val colorInput: ColorInput by lazy {
    ColorInput(context).apply {
      owner = this@Input
    }
  }

  var multiple: Boolean = false
  var accept: String = "*/*"
  val fileInput = FileInputControl(context).apply {
    owner = this@Input
    onPickFile = {
      pickFile(multiple = this@Input.multiple, accept)
    }
    onContentSizeChanged = {
      invalidateLayout()
    }
  }

  private var filePickerLauncher: ActivityResultLauncher<Array<String>>? = null

  private var multiFilePickerLauncher: ActivityResultLauncher<Array<String>>? = null

  private fun dispatchInput(files: List<Uri>) {
    val payload = files.map { getFileName(it) }

    node.mason.dispatch(
      FileInputEvent(
        type = "input",
        data = payload,
        inputType = "insertFromFile",
        EventOptions().apply {
          bubbles = true
          cancelable = false
        }, files
      ).apply {
        target = this@Input
      }
    )
  }

  private fun dispatchBeforeInput(files: List<Uri>): Boolean {
    val event = InputEvent(
      type = "beforeinput",
      data = null,
      inputType = "insertFromFile",
      EventOptions().apply {
        bubbles = true
        cancelable = true
      }
    ).apply {
      target = this@Input
    }

    node.mason.dispatch(event)
    return !event.defaultPrevented
  }


  private fun dispatchChange(files: List<Uri>) {
    val payload = files.map { getFileName(it) }
    node.mason.dispatch(
      FileInputEvent(
        type = "change",
        data = payload,
        null,
        EventOptions().apply {
          bubbles = true
        },
        emptyList()
      ).apply {
        target = this@Input
      },
    )
  }

  private fun handlePickedFiles(uris: List<Uri>) {
    if (uris.isEmpty()) return

    val allowed = dispatchBeforeInput(uris)
    if (!allowed) return

    if (multiple) {
      fileInput.labelText =
        if (uris.size == 1) getFileName(uris.first())
        else "${uris.size} files selected"
    } else {
      fileInput.labelText = getFileName(uris.first())
    }

    dispatchInput(uris)

    dispatchChange(uris)
  }

  private fun getFileName(uri: Uri): String {
    return context.contentResolver.query(uri, null, null, null, null)?.use { cursor ->
      val nameIndex = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
      if (cursor.moveToFirst() && nameIndex >= 0) {
        cursor.getString(nameIndex)
      } else ""
    } ?: ""
  }


  override fun onDetachedFromWindow() {
    super.onDetachedFromWindow()
    filePickerLauncher?.unregister()
    multiFilePickerLauncher?.unregister()
    filePickerLauncher = null
    multiFilePickerLauncher = null
  }

  private fun pickFile(multiple: Boolean, accept: String) {
    val mimeTypes = accept.split(",").map { it.trim() }

    val hash = hashCode()
    (context as? androidx.activity.ComponentActivity)?.let {
      if (filePickerLauncher == null) {
        filePickerLauncher = it.activityResultRegistry.register(
          "picker:${hash}",
          ActivityResultContracts.OpenDocument()
        ) { uri ->
          if (uri != null) {
            handlePickedFiles(listOf(uri))
          }
        }
      }

      if (multiFilePickerLauncher == null) {
        multiFilePickerLauncher = it.activityResultRegistry.register(
          "picker:${hash}",
          ActivityResultContracts.OpenMultipleDocuments()
        ) { uris ->
          if (uris.isNotEmpty()) {
            handlePickedFiles(uris)
          }
        }
      }

    }

    if (multiple) {
      multiFilePickerLauncher?.launch(mimeTypes.toTypedArray())
    } else {
      filePickerLauncher?.launch(mimeTypes.toTypedArray())
    }
  }

  private fun resetFileInput() {
    fileInput.labelText = ""
    node.mason.dispatch(
      FileInputEvent(
        type = "input",
        data = emptyList(),
        inputType = "deleteContent",
        EventOptions().apply { bubbles = true },
        emptyList()
      ).apply { target = this@Input }
    )
  }


  enum class Type {
    Text, Button, Checkbox, Email, Password, Date, Radio, Number, Range, Tel, Url, Color, File, Submit, Search, Time, DatetimeLocal, Month, Week, Reset, Hidden, Select
  }

  /** CSS `appearance`. */
  enum class Appearance {
    Auto, None;

    companion object {
      // Only `none` turns the native control off; `menulist-button`, `textfield` and every
      // other keyword render the control as `auto` does.
      @JvmStatic
      fun fromCss(value: String?): Appearance =
        if (value?.trim().equals("none", ignoreCase = true)) None else Auto
    }
  }

  // With `appearance: none` a checkbox or radio draws as its CSS box (background, border,
  // border-radius). The native control stays, invisible, so taps still toggle it and fire events.
  var appearance: Appearance = Appearance.Auto
    set(value) {
      if (field == value) return
      field = value
      applyAppearance()
    }

  internal val drawsNativeControl: Boolean
    get() = appearance == Appearance.Auto || !type.isCheckable

  private val hiddenControlBackgrounds = HashMap<View, Drawable?>(2)

  private fun setControlHidden(control: View, hidden: Boolean) {
    if (hidden) {
      // The theme's ripple is borderless and would still draw over the CSS box.
      if (!hiddenControlBackgrounds.containsKey(control)) {
        hiddenControlBackgrounds[control] = control.background
        control.background = null
      }
      control.alpha = 0f
    } else {
      if (hiddenControlBackgrounds.containsKey(control)) {
        control.background = hiddenControlBackgrounds.remove(control)
      }
      control.alpha = if (isEnabled) 1f else DISABLED_ALPHA
    }
  }

  private fun applyAppearance() {
    when (type) {
      Type.Checkbox -> setControlHidden(checkBoxInput, !drawsNativeControl)
      Type.Radio -> setControlHidden(radioInput, !drawsNativeControl)
      Type.Select -> {
        selectInput.drawsChevron = appearance == Appearance.Auto
        invalidateLayout()
      }
      else -> {}
    }
    invalidate()
  }

  private var initializing = true
  var type: Type = Type.Text
    set(value) {
      if (initializing) {
        field = value
        return
      }
      if (field == value) return
      val previous = field
      // As on the web, the value survives a type change; a checkbox or radio keeps its own.
      val previousValue = if (!previous.isCheckable && !value.isCheckable) this.value else null
      field = value
      setupType(previous)
      previousValue?.let { this.value = it }
    }

  private enum class UaStyle { Field, Button, Swatch, Bare }

  private val Type.isTextLike: Boolean
    get() = when (this) {
      Type.Text, Type.Email, Type.Password, Type.Tel, Type.Url, Type.Number, Type.Search, Type.Time, Type.DatetimeLocal, Type.Month, Type.Week -> true
      else -> false
    }

  private val Type.isCheckable: Boolean
    get() = this == Type.Checkbox || this == Type.Radio

  private val Type.uaStyle: UaStyle
    get() = when {
      isTextLike || this == Type.Select -> UaStyle.Field
      this == Type.Button || this == Type.Submit || this == Type.Reset -> UaStyle.Button
      this == Type.Color -> UaStyle.Swatch
      else -> UaStyle.Bare
    }

  // The UA defaults act like a user-agent stylesheet: they change only with the kind of
  // control, so switching text to password keeps the author's padding and border.
  private fun applyUaStyle() {
    val kind = type.uaStyle
    node.isButton = kind == UaStyle.Button
    configure {
      style.paddingCss = when (kind) {
        UaStyle.Field -> "1 2"
        UaStyle.Button -> "1 6"
        else -> "0"
      }
      style.background = if (kind == UaStyle.Button) "#efefef" else ""
      style.border = if (kind == UaStyle.Bare) "" else "1 solid #767676"
      style.borderRadius = if (kind == UaStyle.Field || kind == UaStyle.Button) "4" else ""
      style.textAlign = when (kind) {
        UaStyle.Field -> TextAlign.Start
        UaStyle.Button -> TextAlign.Center
        else -> TextAlign.Auto
      }
    }
  }

  private var hiddenValue: String = ""
  private var displayBeforeHidden: Display? = null
  private var enforcingHiddenDisplay = false

  internal fun interceptDisplayWhileHidden(value: Display): Boolean {
    if (type != Type.Hidden || enforcingHiddenDisplay) return false
    displayBeforeHidden = value
    return true
  }

  internal fun enforceHiddenDisplay() {
    if (type != Type.Hidden || enforcingHiddenDisplay) return
    val current = node.style.display
    displayBeforeHidden = current
    if (current != Display.None) {
      enforcingHiddenDisplay = true
      try {
        node.style.display = Display.None
      } finally {
        enforcingHiddenDisplay = false
      }
    }
  }

  /** [previous] is null on construction. */
  private fun setupType(previous: Type? = null) {
    if (previous != null) {
      removeAllViews()
      style.inBatch = true
    }
    if (previous == Type.Hidden && type != Type.Hidden) {
      node.style.display = displayBeforeHidden ?: Display.InlineBlock
      displayBeforeHidden = null
      importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_AUTO
    }
    val kindChanged = if (previous == null) type.uaStyle != UaStyle.Bare else previous.uaStyle != type.uaStyle
    if (kindChanged) {
      applyUaStyle()
    }
    when (type) {
      Type.Text, Type.Email, Type.Password, Type.Tel, Type.Url, Type.Number, Type.Search, Type.Time, Type.DatetimeLocal, Type.Month, Type.Week -> {
        textInput.imeOptions = EditorInfo.IME_ACTION_DONE
        when (type) {
          Type.Email -> {
            textInput.inputType =
              InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS
          }

          Type.Password -> {
            textInput.inputType =
              InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
          }

          Type.Tel -> {
            textInput.inputType =
              InputType.TYPE_CLASS_PHONE
          }

          Type.Url -> {
            textInput.inputType =
              InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
          }

          Type.Number -> {
            textInput.inputType =
              InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL or InputType.TYPE_NUMBER_FLAG_SIGNED
          }

          Type.Search -> {
            textInput.inputType =
              InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_NORMAL
            textInput.imeOptions = EditorInfo.IME_ACTION_SEARCH
          }

          Type.Time -> {
            textInput.inputType =
              InputType.TYPE_CLASS_DATETIME or InputType.TYPE_DATETIME_VARIATION_TIME
          }

          Type.DatetimeLocal -> {
            textInput.inputType =
              InputType.TYPE_CLASS_DATETIME or InputType.TYPE_DATETIME_VARIATION_NORMAL
          }

          Type.Month, Type.Week -> {
            textInput.inputType =
              InputType.TYPE_CLASS_DATETIME or InputType.TYPE_DATETIME_VARIATION_DATE
          }

          else -> {
            textInput.inputType =
              InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD // disable spell checker
          }
        }
        syncHintStyle()
        textInput.readOnly = readOnly
        addView(textInput)
      }

      Type.Button, Type.Submit, Type.Reset -> {
        if (type == Type.Submit) {
          addView(
            submitInput, -2, -2
          )
        } else {
          addView(
            buttonInput, -2, -2
          )
        }
      }

      Type.Checkbox -> {
        setCheckedWidget(checkedState)
        setControlHidden(checkBoxInput, !drawsNativeControl)
        addView(checkBoxInput)
      }

      Type.Date -> {
        dateInput.setLimits(dateLimits.first, dateLimits.second)
        addView(dateInput)
      }

      Type.Radio -> {
        setCheckedWidget(checkedState)
        setControlHidden(radioInput, !drawsNativeControl)
        addView(radioInput)
      }

      Type.Range -> {
        addView(rangeInput)
      }

      Type.Color -> {
        addView(colorInput)
      }

      Type.File -> {
        addView(fileInput)
      }

      Type.Select -> {
        addView(selectInput)
      }

      Type.Hidden -> {
        if (previous != Type.Hidden) {
          displayBeforeHidden = if (previous == null) Display.InlineBlock else node.style.display
        }
        enforcingHiddenDisplay = true
        try {
          node.style.display = Display.None
        } finally {
          enforcingHiddenDisplay = false
        }
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        if (hasFocus()) {
          clearFocus()
        }
      }
    }
    syncChildrenEnabled()
    if (!isEnabled) syncDisabledLook()
    style.inBatch = false
  }

  // A disabled FrameLayout still lets its hosted control take input.
  override fun setEnabled(enabled: Boolean) {
    super.setEnabled(enabled)
    syncChildrenEnabled()
    if (node.isDisabledControl == !enabled) return
    node.isDisabledControl = !enabled
    syncDisabledLook()
  }

  // Controls that show text fade it; the others fade as a whole.
  private fun syncDisabledLook() {
    onChange(StateKeys.FONT_COLOR.low, StateKeys.FONT_COLOR.high)
    if (type.isCheckable) applyAppearance()
    else getChildAt(0)?.alpha = if (!isEnabled && (type == Type.Range || type == Type.Color)) DISABLED_ALPHA else 1f
  }

  private fun syncChildrenEnabled() {
    fun sync(group: ViewGroup) {
      for (i in 0 until group.childCount) group.getChildAt(i).let {
        it.isEnabled = isEnabled
        // The date and file controls are made of several.
        if (it is ViewGroup && it !is AdapterView<*>) sync(it)
      }
    }
    sync(this)
  }

  @JvmOverloads
  constructor(context: Context, mason: Mason, type: Type = Type.Text) : this(ThemelessContext.themed(context), null, true) {
    setup(mason, type)
  }

  init {
    if (!::node.isInitialized && !override) {
      setup(Mason.shared, type)
    }

    isFocusable = false
    isFocusableInTouchMode = false

    descendantFocusability = ViewGroup.FOCUS_AFTER_DESCENDANTS
  }

  private fun setup(mason: Mason, type: Type) {
    node = mason.createNode(this).apply {
      view = this@Input
    }
    node.style.values.put(StyleKeys.ITEM_IS_REPLACED, 1.toByte())
    node.style.display = Display.InlineBlock
    this.type = type
    this.setupType()
    node.style.setStyleChangeListener(this)
    initializing = false
  }

  var placeholder: String = ""
    set(value) {
      field = value
      when (type) {
        Type.Text, Type.Email,
        Type.Password, Type.Url, Type.Tel, Type.Number, Type.Search, Type.Time, Type.DatetimeLocal, Type.Month, Type.Week -> {
          textInput.hint = value
        }

        else -> {}
      }
    }

  var name: String = ""

  /** The most UTF-16 units a user can enter; -1 for no limit. */
  var maxLength: Int = -1
    set(value) {
      field = value
      if (type.isTextLike) textInput.maxLength = value
    }

  private fun syncTextStyle(value: String, view: TextView, ignoreLineHeight: Boolean = false) {
    val text = SpannableStringBuilder(TextNode.processText(value, style))
    val attributes = node.getDefaultAttributes()
    if (ignoreLineHeight) {
      attributes.lineHeight = null
    }
    TextNode.applyAttributes(text, 0, text.length, attributes)
    if (view is EditText) {
      // A restyle keeps the caret; a new value puts it at the end, as on the web.
      val restyle = view.text.toString() == value
      val start = view.selectionStart
      val end = view.selectionEnd
      if (view is TextInput) view.setTextFromCode(text, TextView.BufferType.SPANNABLE) else view.setText(text, TextView.BufferType.SPANNABLE)
      if (restyle && start >= 0) {
        view.setSelection(start.coerceAtMost(text.length), end.coerceAtMost(text.length))
      } else {
        view.setSelection(text.length)
      }
    } else {
      view.setText(text, TextView.BufferType.SPANNABLE)
    }
  }

  // The hint is drawn with the view's own paint and gravity, not the spans syncTextStyle applies to the text.
  // So is text the user types: syncTextStyle's spans end where the value did, and an emptied field has
  // none, so without the CSS color on the view typed characters take the theme's default instead. The
  // caret is synced here too, since the first color arrives before onChange is listening.
  private fun syncHintStyle() {
    applyFieldStyle(textInput)
    textInput.cursorPaint.color = style.resolvedCaretColor
  }

  private fun applyFieldStyle(field: TextView) {
    val attributes = node.getDefaultAttributes()
    attributes.fontSize?.takeIf { it > 0 }?.let {
      field.setTextSize(TypedValue.COMPLEX_UNIT_PX, it * resources.displayMetrics.density)
    }
    attributes.color?.let { field.setTextColor(it) }
    val face = attributes.font
    val typeface = face?.resolvedTypeface
    if (face != null && typeface != null) {
      val bold = if (TextNode.isBold(face)) android.graphics.Typeface.BOLD else 0
      val italic = if (TextNode.isItalic(face)) android.graphics.Typeface.ITALIC else 0
      field.setTypeface(typeface, bold or italic)
    } else {
      // Also undoes the monospace face that setInputType forces for passwords.
      field.typeface = android.graphics.Typeface.DEFAULT
    }
    if (field is TextInput) field.baseDirection = style.controlTextDirection
    else field.textDirection = style.controlTextDirection
    field.gravity = style.controlGravity or android.view.Gravity.CENTER_VERTICAL
  }

  var value: String
    set(value) {
      when (type) {
        Type.Tel, Type.Url, Type.Text, Type.Email, Type.Password, Type.Number, Type.Search, Type.Time, Type.DatetimeLocal, Type.Month, Type.Week -> {
          // Two-way bindings write back what was just typed; re-setting it would reset the caret.
          if (textInput.text.toString() == value) return
          syncTextStyle(value, textInput)
          textInput.markCommitted()
        }

        Type.Button, Type.Reset -> {
          syncTextStyle(value, buttonInput)
        }

        Type.Submit -> {
          syncTextStyle(value, submitInput)
        }

        Type.Checkbox -> {
          checkableValue = value
        }

        Type.Date -> {
          dateInput.value = value
        }

        Type.Radio -> {
          checkableValue = value
        }

        Type.Range -> {
          // As on the web: a number rounds to the step and clamps, anything else is the midpoint.
          val number = value.toFiniteOrNull() ?: ((rangeMin + rangeMax) / 2)
          rangeInput.progress = Math.round((number - rangeMin) / rangeUnit).coerceIn(0L, rangeInput.max.toLong()).toInt()
        }

        Type.Color -> {
          parseColor(value)?.let {
            colorInput.selectedColor = it
            colorInput.colorView.setBackgroundColor(it)
          }
        }

        Type.File -> {
          if (value.isEmpty()) {
            resetFileInput()
          }
          fileInput.labelText = value
        }

        Type.Hidden -> {
          hiddenValue = value
        }

        Type.Select -> {}
      }
    }
    get() {
      return when (type) {
        Type.Text, Type.Email, Type.Password, Type.Tel, Type.Url, Type.Number, Type.Search, Type.Time, Type.DatetimeLocal, Type.Month, Type.Week -> {
          textInput.text.toString()
        }

        Type.Button, Type.Reset -> {
          buttonInput.text.toString()
        }

        Type.Submit -> {
          submitInput.text.toString()
        }

        Type.Checkbox, Type.Radio -> checkableValue

        Type.Date -> {
          dateInput.value
        }

        Type.Range -> rangeValueAt(rangeInput.progress)
        Type.Color -> {
          if (colorInput.selectedColorHex == null) {
            colorInput.syncSelectedColor()
          }
          return colorInput.selectedColorHex ?: "#000000"
        }

        Type.File -> {
          fileInput.labelText
        }

        Type.Hidden -> hiddenValue
        Type.Select -> ""
      }
    }

  var valueAsNumber: Double
    get() = when (type) {
      Type.Range -> rangeValueAt(rangeInput.progress).toDouble()
      Type.Text, Type.Email, Type.Password, Type.Tel, Type.Url, Type.Number, Type.Search, Type.Time, Type.DatetimeLocal, Type.Month, Type.Week -> textInput.text.toString()
        .toDoubleOrNull()
        ?: Double.NaN

      else -> Double.NaN
    }
    set(v) {
      when (type) {
        Type.Range -> value = v.toString()
        Type.Text, Type.Email, Type.Password, Type.Tel, Type.Url, Type.Number, Type.Search, Type.Time, Type.DatetimeLocal, Type.Month, Type.Week -> textInput.setText(v.toString())
        else -> {}
      }
    }

  var valueAsDate: Date
    get() {
      return when (type) {
        Type.Date -> {
          val parts = dateInput.value.split("-")
          if (parts.size == 3) {
            val y = parts[0].toIntOrNull() ?: 0
            val m = (parts[1].toIntOrNull() ?: 1) - 1
            val d = parts[2].toIntOrNull() ?: 1
            Calendar.getInstance().apply {
              set(Calendar.YEAR, y)
              set(Calendar.MONTH, m)
              set(Calendar.DAY_OF_MONTH, d)
              set(Calendar.HOUR_OF_DAY, 0)
              set(Calendar.MINUTE, 0)
              set(Calendar.SECOND, 0)
              set(Calendar.MILLISECOND, 0)
            }.time
          } else {
            Date(0)
          }
        }

        else -> Date(0)
      }
    }
    set(v) {
      if (type == Type.Date) {
        val cal = Calendar.getInstance().apply { time = v }
        val yr = cal.get(Calendar.YEAR)
        val mon = cal.get(Calendar.MONTH) + 1
        val day = cal.get(Calendar.DAY_OF_MONTH)
        val formatted = String.format(Locale.getDefault(), "%04d-%02d-%02d", yr, mon, day)
        dateInput.value = formatted
      }
    }

  // The checked state outlives widget swaps on `type` changes; the widgets mirror it.
  private var checkedState = false
    set(value) {
      if (field == value) return
      field = value
      onCheckedChange?.invoke(value)
    }

  /** Called whenever the checked state changes, from a tap or from code. */
  var onCheckedChange: ((Boolean) -> Unit)? = null

  // A checkbox or radio value is the string it submits, "on" unless set, never its checked state.
  private var checkableValue = "on"
  private var settingChecked = false

  // Setting `checked` from code fires no events, as on the web.
  private fun setCheckedWidget(value: Boolean) {
    settingChecked = true
    try {
      when (type) {
        Type.Checkbox -> checkBoxInput.isChecked = value
        Type.Radio -> radioInput.isChecked = value
        else -> {}
      }
    } finally {
      settingChecked = false
    }
  }

  var checked: Boolean
    get() = checkedState
    set(value) {
      checkedState = value
      setCheckedWidget(value)
    }

  var size: Int = 20
    set(value) {
      field = value
      node.dirty()
      if (!style.inBatch) {
        invalidateLayout()
      }
    }

  internal fun layoutChildInside(width: Int, height: Int, insetLeft: Int, insetTop: Int, insetRight: Int, insetBottom: Int) {
    val right = maxOf(insetLeft, width - insetRight)
    val bottom = maxOf(insetTop, height - insetBottom)
    val child = getChildAt(0)
    if (child != null && !child.isLayoutRequested && child.left == insetLeft && child.top == insetTop && child.right == right && child.bottom == bottom) return
    layoutChild(insetLeft, insetTop, right, bottom)
  }

  internal fun layoutChild(l: Int, t: Int, r: Int, b: Int) {
    val width = r - l
    val height = b - t
    when (type) {
      Type.Text, Type.Email, Type.Password, Type.Tel, Type.Url, Type.Number, Type.Search, Type.Time, Type.DatetimeLocal, Type.Month, Type.Week -> {
        textInput.measure(
          MeasureSpec.makeMeasureSpec(
            width, MeasureSpec.EXACTLY
          ),
          MeasureSpec.makeMeasureSpec(
            height, MeasureSpec.EXACTLY
          )
        )
        textInput.layout(l, t, r, b)
      }

      Type.Button, Type.Reset -> {
        buttonInput.measure(
          MeasureSpec.makeMeasureSpec(
            width, MeasureSpec.EXACTLY
          ),
          MeasureSpec.makeMeasureSpec(
            height, MeasureSpec.EXACTLY
          )
        )
        buttonInput.layout(l, t, r, b)
      }

      Type.Submit -> {
        submitInput.measure(
          MeasureSpec.makeMeasureSpec(
            width, MeasureSpec.EXACTLY
          ),
          MeasureSpec.makeMeasureSpec(
            height, MeasureSpec.EXACTLY
          )
        )
        submitInput.layout(l, t, r, b)
      }

      Type.Checkbox -> {
        checkBoxInput.measure(
          MeasureSpec.makeMeasureSpec(
            width, MeasureSpec.EXACTLY
          ),
          MeasureSpec.makeMeasureSpec(
            height, MeasureSpec.EXACTLY
          )
        )
        checkBoxInput.layout(l, t, r, b)
      }

      Type.Date -> {
        dateInput.measure(
          MeasureSpec.makeMeasureSpec(
            width, MeasureSpec.EXACTLY
          ),
          MeasureSpec.makeMeasureSpec(
            height, MeasureSpec.EXACTLY
          )
        )
        dateInput.layout(l, t, r, b)
      }

      Type.Radio -> {
        radioInput.measure(
          MeasureSpec.makeMeasureSpec(
            width, MeasureSpec.EXACTLY
          ),
          MeasureSpec.makeMeasureSpec(
            height, MeasureSpec.EXACTLY
          )
        )
        radioInput.layout(l, t, r, b)
      }

      Type.Range -> {
        rangeInput.measure(
          MeasureSpec.makeMeasureSpec(
            width, MeasureSpec.EXACTLY
          ),
          MeasureSpec.makeMeasureSpec(
            height, MeasureSpec.EXACTLY
          )
        )
        rangeInput.layout(l, t, r, b)
      }

      Type.Color -> {
        colorInput.measure(
          MeasureSpec.makeMeasureSpec(
            width, MeasureSpec.EXACTLY
          ),
          MeasureSpec.makeMeasureSpec(
            height, MeasureSpec.EXACTLY
          )
        )
        colorInput.layout(l, t, r, b)
      }

      Type.File -> {
        fileInput.measure(
          MeasureSpec.makeMeasureSpec(
            width, MeasureSpec.EXACTLY
          ),
          MeasureSpec.makeMeasureSpec(
            height, MeasureSpec.EXACTLY
          )
        )
        fileInput.layout(l, t, r, b)
      }

      Type.Select -> {
        selectInput.measure(
          MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY),
          MeasureSpec.makeMeasureSpec(height, MeasureSpec.EXACTLY)
        )
        selectInput.layout(l, t, r, b)
      }

      Type.Hidden -> {}
    }
  }

  // Where the text sits in a content box [height] tall, which centers it. Controls without text
  // have no baseline and sit on their bottom edge.
  private fun baseline(height: Float): Float? = when (type) {
    // The drawn box ends above the view's edge.
    Type.Checkbox, Type.Radio -> if (drawsNativeControl) height - 3 * resources.displayMetrics.density else null
    Type.Range, Type.Color, Type.Hidden -> null
    else -> {
      val scale = style.resolvedFontSize.toFloat() * resources.displayMetrics.density / style.paint.textSize
      val fm = style.paint.fontMetrics
      (height - (fm.descent - fm.ascent) * scale) / 2f - fm.ascent * scale
    }
  }

  override fun measure(
    knownWidth: Float, knownHeight: Float,
    availableWidth: Float, availableHeight: Float
  ): Long {
    if (type == Type.Hidden) {
      return MeasureOutput.make(0f, 0f)
    }
    if (availableWidth == MeasureOutput.BASELINE_QUERY) {
      return baseline(knownHeight)?.let { MeasureOutput.make(it, MeasureOutput.BASELINE_QUERY) }
        ?: MeasureOutput.make(knownWidth, knownHeight)
    }
    var sizeWidth = 300f
    var sizeHeight = 150f

    var ch: Float? = null
    var fontScale = 1f
    when (type) {
      Type.Checkbox -> {
        val dim = TypedValue.applyDimension(
          TypedValue.COMPLEX_UNIT_DIP,
          24F,
          resources.displayMetrics
        )
        val drawableWidth =
          CompoundButtonCompat.getButtonDrawable(checkBoxInput)?.intrinsicWidth ?: 0
        sizeWidth = max(dim, drawableWidth.toFloat())
        sizeHeight = dim
      }

      Type.Radio -> {
        val width = TypedValue.applyDimension(
          TypedValue.COMPLEX_UNIT_DIP,
          32F,
          resources.displayMetrics
        )
        val height = TypedValue.applyDimension(
          TypedValue.COMPLEX_UNIT_DIP,
          24F,
          resources.displayMetrics
        )
        val drawableWidth =
          CompoundButtonCompat.getButtonDrawable(radioInput)?.intrinsicWidth ?: 0
        sizeWidth = max(width, drawableWidth.toFloat())
        sizeHeight = height
      }

      Type.Color -> {
        val width = TypedValue.applyDimension(
          TypedValue.COMPLEX_UNIT_DIP,
          64F,
          resources.displayMetrics
        )
        val height = TypedValue.applyDimension(
          TypedValue.COMPLEX_UNIT_DIP,
          24F,
          resources.displayMetrics
        )
        sizeWidth = width
        sizeHeight = height
      }

      Type.File -> {
        fileInput.measure(0, 0)
        sizeWidth = fileInput.measuredWidth.toFloat()
        sizeHeight = fileInput.measuredHeight.toFloat()
      }

      else -> {
        // style.paint keeps the default size for non-text views, scaled by the system font scale.
        fontScale = style.resolvedFontSize.toFloat() * resources.displayMetrics.density / style.paint.textSize
        ch = style.paint.measureText("0") * fontScale
      }
    }

    val knownW = knownWidth
    if (knownW != -3F) {
      sizeWidth = knownW
    } else {
      ch?.let {
        sizeWidth = when (type) {
          Type.Select -> selectInput.widestLabel(style.paint, fontScale)
          Type.Button, Type.Reset, Type.Submit -> (if (type == Type.Submit) submitInput else buttonInput).run {
            measure(0, 0)
            measuredWidth.toFloat()
          }
          else -> max(ch * this.size, 150f)
        }
      }
    }

    val knownH = knownHeight
    if (knownH != -3F) {
      sizeHeight = knownH
    } else {
      ch?.let {
        val fm = style.paint.fontMetrics
        // The field draws with its ascent and descent each rounded to whole pixels.
        sizeHeight = ((fm.descent * fontScale).roundToInt() + (-fm.ascent * fontScale).roundToInt()).toFloat()
      }
    }


    return MeasureOutput.make(sizeWidth, sizeHeight)
  }

  private var syncedDirection = Direction.Inherit

  override fun syncDirection() {
    if (syncedDirection == style.resolvedDirection) return
    syncedDirection = style.resolvedDirection
    onChange(StateKeys.DIRECTION.low, StateKeys.DIRECTION.high)
  }

  override fun onChange(low: Long, high: Long) {
    val fontColor = StateKeys.hasFlag(low, high, StateKeys.FONT_COLOR)
    val fontSize = StateKeys.hasFlag(low, high, StateKeys.FONT_SIZE)
    val caretColorChanged = StateKeys.hasFlag(low, high, StateKeys.CARET_COLOR)

    val font =
      StateKeys.hasFlag(low, high, StateKeys.FONT_WEIGHT) ||
        StateKeys.hasFlag(low, high, StateKeys.FONT_STYLE) ||
        StateKeys.hasFlag(low, high, StateKeys.FONT_FAMILY)


    val textAlign = StateKeys.hasFlag(low, high, StateKeys.TEXT_ALIGN) ||
      StateKeys.hasFlag(low, high, StateKeys.DIRECTION)

    when (type) {
      Type.Text, Type.Email, Type.Password, Type.Tel, Type.Url, Type.Number, Type.Search, Type.Time, Type.DatetimeLocal, Type.Month, Type.Week -> {
        if (fontSize || fontColor || font || textAlign) {
          textInput.cursorPaint.textSize = style.resolvedFontSize.toFloat()
          textInput.cursorPaint.color = style.resolvedCaretColor
          syncTextStyle(textInput.text.toString(), textInput)
          syncHintStyle()
        } else if (caretColorChanged) {
          textInput.cursorPaint.color = style.resolvedCaretColor
          textInput.invalidate()
        }
      }

      Type.Button, Type.Reset -> {
        if (fontSize || fontColor || font || textAlign) {
          syncTextStyle(buttonInput.text.toString(), buttonInput)
        }
      }

      Type.Submit -> {
        if (fontSize || fontColor || font || textAlign) {
          syncTextStyle(submitInput.text.toString(), submitInput)
        }
      }

      Type.Checkbox -> {}
      Type.Date -> {
        if (fontSize || fontColor || font || textAlign) {
          dateInput.setFromCode {
            syncTextStyle(dateInput.dayInput.text.toString(), dateInput.dayInput)
            syncTextStyle(dateInput.monthInput.text.toString(), dateInput.monthInput)
            syncTextStyle(dateInput.yearInput.text.toString(), dateInput.yearInput)
          }
        }
      }

      Type.Radio -> {}
      Type.Range -> {}
      Type.Color -> {}
      Type.File -> {
        if (fontSize || fontColor || font || textAlign) {
          syncTextStyle(fileInput.fileButton.text.toString(), fileInput.fileButton)
          syncTextStyle(fileInput.fileLabel.text.toString(), fileInput.fileLabel)
        }
      }

      Type.Select -> {
        if (fontSize || fontColor || font || textAlign) {
          selectInput.chevronColor = style.resolvedColor
          selectInput.restyle()
        }
      }

      Type.Hidden -> {}
    }
  }
}
