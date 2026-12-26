package org.nativescript.mason.masonkit.input

import android.app.Activity
import android.app.DatePickerDialog
import android.content.Context
import android.text.Editable
import android.text.InputFilter
import android.text.InputType
import android.text.TextWatcher
import android.text.format.DateFormat
import android.util.TypedValue
import android.view.Gravity
import android.view.KeyEvent
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.TextView
import org.nativescript.mason.masonkit.Input
import org.nativescript.mason.masonkit.R
import org.nativescript.mason.masonkit.events.Event
import org.nativescript.mason.masonkit.events.InputEvent
import java.util.Calendar
import java.util.Locale
import kotlin.math.max

class DateInput(context: Context) : FrameLayout(context) {
  internal var owner: Input? = null
  private fun clampAndNormalize(): String {
    // Left as it was: no date, as on the web.
    if (yearInput.text.isEmpty() && monthInput.text.isEmpty() && dayInput.text.isEmpty()) return ""
    val now = Calendar.getInstance()
    val yInt = yearInput.text.toString().toIntOrNull() ?: now.get(Calendar.YEAR)
    var mInt = monthInput.text.toString().toIntOrNull() ?: 1
    var dInt = dayInput.text.toString().toIntOrNull() ?: 1

    if (mInt < 1) mInt = 1
    if (mInt > 12) mInt = 12

    val cal = Calendar.getInstance().apply {
      set(Calendar.YEAR, yInt)
      set(Calendar.MONTH, mInt - 1)
      set(Calendar.DAY_OF_MONTH, 1)
    }
    val maxDay = cal.getActualMaximum(Calendar.DAY_OF_MONTH)

    if (dInt < 1) dInt = 1
    if (dInt > maxDay) dInt = maxDay

    val yrStr = String.Companion.format(Locale.getDefault(), "%04d", yInt)
    val monthStr = String.Companion.format(Locale.getDefault(), "%02d", mInt)
    val dayStr = String.Companion.format(Locale.getDefault(), "%02d", dInt)

    if (yearInput.text.toString() != yrStr) yearInput.setText(yrStr)
    if (monthInput.text.toString() != monthStr) monthInput.setText(monthStr)
    if (dayInput.text.toString() != dayStr) dayInput.setText(dayStr)

    return "$yrStr-$monthStr-$dayStr"
  }

  // Each of 'y', 'M' and 'd' once; a locale's date pattern can repeat them, as in "dd/MM/y".
  private val order = DateFormat.getDateFormatOrder(context)

  internal val yearInput = createField(4).apply {
    hint = "yyyy"
  }
  internal val monthInput = createField(2).apply {
    hint = "mm"
  }
  internal val dayInput = createField(2).apply {
    hint = "dd"
  }

  private val fields = mutableListOf<EditText>()
  private var lastChangeValue = ""
  private val showButton = ImageButton(context).apply {
    background = null
    // scaleType = ImageView.ScaleType.CENTER_INSIDE
    setImageResource(R.drawable.ic_calendar_web)
    val size = (20 * resources.displayMetrics.density).toInt()
    minimumWidth = size
    minimumHeight = size
  }

  private fun createSeparator(): TextView {
    return TextView(context).apply {
      text = "/"
      scaleY = 2f
      gravity = Gravity.CENTER
      setPadding(
        (2 * resources.displayMetrics.density).toInt(),
        0,
        (2 * resources.displayMetrics.density).toInt(),
        0
      )
    }
  }

  init {
    // Add fields to layout in correct order
    order.forEachIndexed { index, it ->
      when (it) {
        'y' -> {
          addView(
            yearInput, LayoutParams(
              LayoutParams.WRAP_CONTENT,
              LayoutParams.MATCH_PARENT,
            )
          ); fields.add(yearInput)
        }

        'M' -> {
          addView(
            monthInput, LayoutParams(
              LayoutParams.WRAP_CONTENT,
              LayoutParams.MATCH_PARENT,
            )
          ); fields.add(monthInput)
        }

        'd' -> {
          addView(
            dayInput, LayoutParams(
              LayoutParams.WRAP_CONTENT,
              LayoutParams.MATCH_PARENT,
            )
          ); fields.add(dayInput)
        }
      }
      // Add separator after each field except the last
      if (index < order.size - 1) {
        addView(
          createSeparator(), LayoutParams(
            LayoutParams.WRAP_CONTENT,
            LayoutParams.MATCH_PARENT
          )
        )
      }
    }

    fields.forEachIndexed { i, field ->
      field.addTextChangedListener(object : TextWatcher {
        override fun afterTextChanged(s: Editable?) {
          if (settingValue) return
          if (s?.length == (field.filters.firstOrNull() as? InputFilter.LengthFilter)?.max) {
            if (i + 1 < fields.size) fields[i + 1].requestFocus()
          }

          val y = yearInput.text.toString()
          val m = monthInput.text.toString()
          val d = dayInput.text.toString()
          val dateStr = "$y-$m-$d"

          if (dateStr == entered) return
          entered = dateStr
          dispatch("input", dateStr)
        }

        override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
        override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
      })

      field.onFocusChangeListener = OnFocusChangeListener { _, hasFocus ->
        // if focus was lost and no other field has focus, normalize/clamp values and emit change if different
        if (!hasFocus) {
          val anyFocused = fields.any { it.isFocused }
          if (!anyFocused) {
            commitChange()
          }
        }
      }

      field.setOnEditorActionListener { _, actionId, _ ->
        if (actionId == EditorInfo.IME_ACTION_DONE) {
          commitChange()
          true
        } else false
      }

      field.setOnKeyListener { _, keyCode, event ->
        if (keyCode == KeyEvent.KEYCODE_ENTER && event.action == KeyEvent.ACTION_UP) {
          commitChange()
          true
        } else false
      }
    }

    addView(showButton)

    showButton.setOnClickListener { showPicker() }
  }

  private var minDate: Long? = null
  private var maxDate: Long? = null

  internal fun setLimits(min: String, max: String) {
    minDate = parse(min)?.timeInMillis
    maxDate = parse(max)?.timeInMillis
  }

  private fun parse(date: String): Calendar? {
    val parts = date.split("-").map { it.toIntOrNull() ?: return null }
    if (parts.size != 3) return null
    return Calendar.getInstance().apply {
      clear()
      set(parts[0], parts[1] - 1, parts[2])
    }
  }

  /** Runs [write] without its texts counting as typed, which would move the focus on. */
  internal inline fun setFromCode(write: () -> Unit) {
    settingValue = true
    try {
      write()
    } finally {
      settingValue = false
    }
  }

  internal fun showPicker() {
    (this.context as? Activity)?.let {
      val today = parse(value) ?: Calendar.getInstance()
      DatePickerDialog(
        it,
        { _, year, month, dayOfMonth ->
          // month is 0-based
          val yrStr = String.Companion.format(Locale.getDefault(), "%04d", year)
          val monthStr = String.Companion.format(Locale.getDefault(), "%02d", month + 1)
          val dayStr = String.Companion.format(Locale.getDefault(), "%02d", dayOfMonth)
          val dateStr = "$yrStr-$monthStr-$dayStr"
          value = dateStr
          owner?.node?.mason?.dispatch(
            InputEvent("input", dateStr, Event.InputType.InsertText.value).apply {
              target = owner
            }
          )
          owner?.node?.mason?.dispatch(
            InputEvent("change", dateStr, Event.InputType.InsertText.value).apply {
              target = owner
            }
          )
          lastChangeValue = dateStr
        },
        today.get(Calendar.YEAR),
        today.get(Calendar.MONTH),
        today.get(Calendar.DAY_OF_MONTH)
      ).apply {
        minDate?.let { limit -> datePicker.minDate = limit }
        maxDate?.let { limit -> datePicker.maxDate = limit }
      }.show()
    }
  }

  override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
    var totalWidth = 0
    var maxHeight = 0

    val childCount = childCount
    val size = TypedValue.applyDimension(
      TypedValue.COMPLEX_UNIT_SP,
      16f,
      resources.displayMetrics
    )
    val wh = MeasureSpec.makeMeasureSpec(size.toInt(), MeasureSpec.EXACTLY)

    for (i in 0 until childCount) {
      val child = getChildAt(i)
      if (child === showButton) {
        measureChild(child, wh, wh)
      } else {
        measureChild(child, widthMeasureSpec, heightMeasureSpec)
      }
      totalWidth += child.measuredWidth
      maxHeight = max(maxHeight, child.measuredHeight)
    }

    val width = resolveSize(totalWidth, widthMeasureSpec)
    val height = resolveSize(maxHeight, heightMeasureSpec)
    setMeasuredDimension(width, height)
  }

  override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
    var left = 0

    val childCount = childCount
    for (i in 0 until childCount) {
      val child = getChildAt(i)
      val right = left + child.measuredWidth
      child.layout(left, 0, right, child.measuredHeight)
      left = right
    }
  }

  private fun createField(maxDigits: Int): EditText {
    return EditText(context).apply {
      isSingleLine = true
      maxLines = 1
      setHorizontallyScrolling(true)
      filters = arrayOf(InputFilter.LengthFilter(maxDigits))
      inputType = InputType.TYPE_CLASS_NUMBER
      hint = "_".repeat(maxDigits)
      background = null
      setPadding(0, 0, 0, 0)
    }
  }

  // What the fields held at the last `input`: restyling them writes the same text again.
  private var entered = ""

  private fun dispatch(type: String, date: String) {
    owner?.let { it.node.mason.dispatch(InputEvent(type, date, Event.InputType.InsertText.value).apply { target = it }) }
  }

  private fun commitChange() {
    val date = clampAndNormalize()
    if (lastChangeValue == date) return
    dispatch("input", date)
    dispatch("change", date)
    lastChangeValue = date
  }

  // A value set from code is not user input: no input events and no focus moves.
  private var settingValue = false

  /** `yyyy-mm-dd`, or empty until every part is filled in. */
  var value: String
    get() {
      if (yearInput.text.isEmpty() || monthInput.text.isEmpty() || dayInput.text.isEmpty()) return ""
      val y = yearInput.text.toString().padStart(4, '0')
      val m = monthInput.text.toString().padStart(2, '0')
      val d = dayInput.text.toString().padStart(2, '0')
      return "$y-$m-$d"
    }
    set(v) {
      val parts = if (v.isEmpty()) listOf("", "", "") else v.split("-")
      if (parts.size == 3) {
        setFromCode {
          yearInput.setText(parts[0])
          monthInput.setText(parts[1])
          dayInput.setText(parts[2])
        }
        lastChangeValue = value
        entered = "${yearInput.text}-${monthInput.text}-${dayInput.text}"
      }
    }
}
