package org.nativescript.mason.masonkit.input

import android.annotation.SuppressLint
import android.text.InputFilter
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.os.Build
import android.os.SystemClock
import android.text.Editable
import android.text.TextDirectionHeuristic
import android.text.TextDirectionHeuristics
import android.text.TextWatcher
import android.util.AttributeSet
import android.view.MotionEvent
import android.view.View
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputConnectionWrapper
import android.widget.EditText
import androidx.core.view.ViewCompat
import kotlin.math.ceil
import kotlin.math.floor
import org.nativescript.mason.masonkit.Input
import org.nativescript.mason.masonkit.Element
import org.nativescript.mason.masonkit.events.Event
import org.nativescript.mason.masonkit.events.EventOptions
import org.nativescript.mason.masonkit.events.InputEvent

interface TextInputOwner : Element {
  fun onBeforeInput(
    type: String,
    data: String? = null,
    options: EventOptions? = null
  ): Boolean

  /** Restyles the field when the direction it inherits changed. */
  fun syncDirection()
}

// How long after focus, a touch or typing the caret may scroll the page.
private const val INTERACTION_WINDOW_MS = 500L

private val LINE_BREAKS = Regex("\\s*[\\r\\n]+\\s*")

@SuppressLint("AppCompatCustomView")
open class TextInput @JvmOverloads constructor(
  context: Context, attrs: AttributeSet? = null
) : EditText(context, attrs) {
  internal var owner: TextInputOwner? = null

  // Every edit passes here once, whether the keyboard, a key or a paste makes it.
  internal val beforeFilter = InputFilter { source, start, end, dest, dstart, dend ->
    if (settingText || isUndoOrRedo) return@InputFilter null
    val kept = dest.subSequence(dstart, dend)
    if (readOnly) return@InputFilter kept
    val inserted = source?.subSequence(start, end)?.toString().orEmpty()
    // The keyboard writes the word again to change its underline.
    if (inserted.contentEquals(kept)) {
      edit = null
      return@InputFilter null
    }
    val edit = edit ?: Edit(
      (if (inserted.isEmpty()) Event.InputType.DeleteContentBackward else Event.InputType.InsertText).value
    )
    if (inserted == "\n" && edit.type == Event.InputType.InsertText.value) {
      edit.type = Event.InputType.InsertLineBreak.value
      edit.data = null
    } else {
      edit.data = inserted.ifEmpty { null }
    }
    this.edit = edit
    val allowed = owner?.onBeforeInput(edit.type, edit.data, edit.options()) ?: true
    if (!allowed) {
      this.edit = null
      return@InputFilter kept
    }
    if (edit.isComposing) dispatchComposition("compositionupdate", edit.data.orEmpty())
    null
  }

  // The edit in progress, as `beforeinput` and `input` describe it.
  private class Edit(var type: String, val isComposing: Boolean = false) {
    var data: String? = null

    fun options() = EventOptions().apply { isComposing = this@Edit.isComposing }
  }

  private var edit: Edit? = null

  private inline fun <T> editing(type: Event.InputType, isComposing: Boolean = false, change: () -> T): T {
    markInteraction()
    edit = Edit(type.value, isComposing)
    try {
      return change()
    } finally {
      edit = null
    }
  }

  /** The most UTF-16 units a user can enter; -1 for no limit. */
  var maxLength: Int = -1
    set(value) {
      field = value
      val limit = InputFilter.LengthFilter(value.coerceAtLeast(0))
      filters = if (value < 0) arrayOf(beforeFilter) else arrayOf(
        // Code can set a longer text.
        InputFilter { source, start, end, dest, from, to ->
          if (settingText || isUndoOrRedo) null else limit.filter(source, start, end, dest, from, to)
        },
        beforeFilter
      )
    }

  /** The text can be selected and copied, but not edited: no keyboard comes up. */
  internal var readOnly = false
    set(value) {
      if (field == value) return
      field = value
      showSoftInputOnFocus = !value
    }

  // What the last `change` reported, or the field held when it got the focus.
  private var committed = ""

  internal fun markCommitted() {
    committed = text?.toString().orEmpty()
  }

  /** Dispatches `change` when the user edited the text since the last one. */
  internal fun commitChange() {
    val value = text?.toString().orEmpty()
    if (value == committed) return
    committed = value
    owner?.let { it.node.mason.dispatch(InputEvent("change", value).apply { target = it }) }
  }

  private val undoStack = ArrayDeque<String>()
  private val redoStack = ArrayDeque<String>()
  private var isUndoOrRedo = false
  // The text the next undo step goes back to.
  private var settled = ""
  private var isComposingText = false
  private var composed = ""

  private fun dispatchComposition(type: String, data: String) {
    owner?.let {
      it.node.mason.dispatch(InputEvent(type, data, null, EventOptions().apply { isComposing = true }).apply { target = it })
    }
  }

  private fun compose(text: String) {
    if (!isComposingText) {
      if (text.isEmpty()) return
      isComposingText = true
      // What it goes in place of: a word the keyboard took up again, or the selection.
      val taken = BaseInputConnection.getComposingSpanStart(editableText)
      val start = if (taken >= 0) taken else selectionStart.coerceAtLeast(0)
      val end = if (taken >= 0) BaseInputConnection.getComposingSpanEnd(editableText) else selectionEnd.coerceAtLeast(0)
      dispatchComposition("compositionstart", editableText.substring(minOf(start, end), maxOf(start, end)))
    }
    composed = text
  }

  private fun endComposition() {
    if (!isComposingText) return
    isComposingText = false
    dispatchComposition("compositionend", composed)
    composed = ""
  }

  private fun settle() {
    val value = text?.toString().orEmpty()
    if (value == settled) return
    undoStack.addLast(settled)
    redoStack.clear()
    settled = value
  }

  // Text set from code is not user input, so it fires no beforeinput or input, as on the web.
  internal var settingText = false
    private set

  fun setTextFromCode(text: CharSequence, type: BufferType) {
    settingText = true
    try {
      setText(text, type)
    } finally {
      settingText = false
    }
    if (text.toString() != settled) {
      undoStack.clear()
      redoStack.clear()
      settled = text.toString()
    }
  }

  init {
    if (Build.VERSION.SDK_INT <= Build.VERSION_CODES.P) {
      isCursorVisible = false
    }

    isFocusable = true
    isFocusableInTouchMode = true
    isEnabled = true

    filters = arrayOf(beforeFilter)

    ViewCompat.setOnReceiveContentListener(
      this,
      ViewCompat.getOnReceiveContentMimeTypes(this) ?: arrayOf(
        "text/plain",
        "text/html",
        "text/uri-list"
      ),
    ) { view, payload ->
      editing(Event.InputType.InsertFromPaste) {
        val clip = payload.clip
        val text = (0 until clip.itemCount).joinToString("\n") { clip.getItemAt(it).coerceToText(view.context) }
        val start = selectionStart.coerceAtLeast(0)
        val end = selectionEnd.coerceAtLeast(0)
        // One line holds no breaks.
        editableText.replace(minOf(start, end), maxOf(start, end), if (maxLines == 1) text.replace(LINE_BREAKS, " ") else text)
      }
      null
    }

    setOnFocusChangeListener { _, hasFocus ->
      if (hasFocus) {
        markCommitted()
      } else {
        endComposition()
        commitChange()
      }
      owner?.let {
        it.node.mason.dispatch(
          Event(
            type = if (hasFocus) "focus" else "blur",
          ).apply {
            target = it
          }
        )
      }
    }

    addTextChangedListener(object : TextWatcher {
      override fun afterTextChanged(s: Editable?) {
        if (settingText || isUndoOrRedo) return
        val done = edit ?: return
        edit = null
        dispatchInput(done.type, done.data, done.options())
        if (!isComposingText) settle()
      }

      override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
      override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
    })
  }

  private fun dispatchInput(type: String, data: String?, options: EventOptions) {
    owner?.let {
      it.node.mason.dispatch(InputEvent("input", data, type, options).apply { target = it })
    }
  }

  fun undo() = travel(undoStack, redoStack, Event.InputType.HistoryUndo.value)

  fun redo() = travel(redoStack, undoStack, Event.InputType.HistoryRedo.value)

  private fun travel(from: ArrayDeque<String>, to: ArrayDeque<String>, type: String) {
    if (readOnly || from.isEmpty()) return
    if (owner?.onBeforeInput(type) == false) return
    to.addLast(settled)
    settled = from.removeLast()
    isUndoOrRedo = true
    try {
      setText(settled)
    } finally {
      isUndoOrRedo = false
    }
    setSelection(text.length)
    dispatchInput(type, null, EventOptions())
  }

  // Until when the user counts as interacting with the field (uptime ms).
  private var interactingUntil = 0L

  private fun markInteraction() {
    interactingUntil = SystemClock.uptimeMillis() + INTERACTION_WINDOW_MS
  }

  /**
   * Bring the caret into view only while the user is using the field, as
   * browsers do. TextView also does it from onPreDraw after any relayout of
   * its text (a restyle, say), which scrolled the page back to a focused
   * field the user had scrolled away from.
   */
  override fun bringPointIntoView(offset: Int): Boolean {
    if (SystemClock.uptimeMillis() > interactingUntil) {
      showLine()
      return false
    }
    return super.bringPointIntoView(offset)
  }

  /** The base direction of the text and the hint; an app without `supportsRtl` ignores a view's own. */
  internal var baseDirection = View.TEXT_DIRECTION_FIRST_STRONG
    set(value) {
      if (field == value) return
      field = value
      onRtlPropertiesChanged(layoutDirection)
    }

  override fun getTextDirectionHeuristic(): TextDirectionHeuristic = when (baseDirection) {
    View.TEXT_DIRECTION_RTL -> TextDirectionHeuristics.RTL
    View.TEXT_DIRECTION_LTR -> TextDirectionHeuristics.LTR
    else -> if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) super.getTextDirectionHeuristic()
    else TextDirectionHeuristics.FIRSTSTRONG_LTR
  }

  // A single line is laid out in an endlessly wide box: scroll to where its alignment put it.
  private fun showLine() {
    val lines = layout ?: return
    if (maxLines != 1 || lines.lineCount == 0) return
    val room = width - compoundPaddingLeft - compoundPaddingRight
    if (room <= 0) return
    val left = floor(lines.getLineLeft(0)).toInt()
    val right = ceil(lines.getLineRight(0)).toInt()
    val x = when {
      right - left > room -> {
        if (isFocused && scrollX in left..(right - room)) return
        if (lines.getParagraphDirection(0) < 0) right - room else left
      }
      left <= 0 -> 0
      right >= lines.width -> lines.width - room
      else -> (left + right - room) / 2
    }
    if (x != scrollX) scrollTo(x, scrollY)
  }

  override fun onFocusChanged(focused: Boolean, direction: Int, previouslyFocusedRect: Rect?) {
    if (focused) markInteraction()
    super.onFocusChanged(focused, direction, previouslyFocusedRect)
  }

  @SuppressLint("ClickableViewAccessibility")
  override fun onTouchEvent(event: MotionEvent): Boolean {
    markInteraction()
    return super.onTouchEvent(event)
  }

  override fun dispatchKeyEvent(event: android.view.KeyEvent): Boolean {
    markInteraction()
    if (event.action == android.view.KeyEvent.ACTION_DOWN && event.keyCode == android.view.KeyEvent.KEYCODE_FORWARD_DEL) {
      return editing(Event.InputType.DeleteContentForward) { super.dispatchKeyEvent(event) }
    }
    return super.dispatchKeyEvent(event)
  }

  override fun onKeyDown(keyCode: Int, event: android.view.KeyEvent): Boolean {
    if (event.isCtrlPressed) {
      when (keyCode) {
        android.view.KeyEvent.KEYCODE_Z -> {
          if (event.isShiftPressed) redo() else undo()
          return true
        }

        android.view.KeyEvent.KEYCODE_Y -> {
          redo()
          return true
        }
      }
    }
    return super.onKeyDown(keyCode, event)
  }

  override fun onCreateInputConnection(outAttrs: EditorInfo?): InputConnection? {
    if (readOnly) return null
    val baseConnection = super.onCreateInputConnection(outAttrs)

    return object : InputConnectionWrapper(baseConnection, true) {

      override fun sendKeyEvent(event: android.view.KeyEvent): Boolean {
        markInteraction()
        return super.sendKeyEvent(event)
      }

      override fun deleteSurroundingText(before: Int, after: Int): Boolean {
        val type = if (before > 0) Event.InputType.DeleteContentBackward else Event.InputType.DeleteContentForward
        return editing(type) { super.deleteSurroundingText(before, after) }
      }

      override fun commitText(text: CharSequence?, newCursorPosition: Int): Boolean {
        if (!isComposingText) return editing(Event.InputType.InsertText) { super.commitText(text, newCursorPosition) }.also { settle() }
        composed = text?.toString().orEmpty()
        return editing(Event.InputType.InsertCompositionText, true) { super.commitText(text, newCursorPosition) }.also {
          endComposition()
          settle()
        }
      }

      override fun setComposingText(text: CharSequence?, newCursorPosition: Int): Boolean {
        compose(text?.toString().orEmpty())
        return editing(Event.InputType.InsertCompositionText, true) { super.setComposingText(text, newCursorPosition) }.also {
          if (text.isNullOrEmpty()) endComposition()
        }
      }

      override fun finishComposingText(): Boolean {
        return super.finishComposingText().also {
          endComposition()
          settle()
        }
      }
    }
  }

  override fun isSuggestionsEnabled(): Boolean {
    return false
  }

  internal val cursorPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
    color = owner?.style?.resolvedColor ?: Color.BLACK
    strokeWidth = resources.displayMetrics.density
  }

  private var showCursor = true
  private val blinkInterval = 500L // milliseconds

  private val blinkRunnable = object : Runnable {
    override fun run() {
      showCursor = !showCursor
      invalidate()
      postDelayed(this, blinkInterval)
    }
  }

  override fun onAttachedToWindow() {
    super.onAttachedToWindow()
    if (Build.VERSION.SDK_INT <= Build.VERSION_CODES.P) {
      post(blinkRunnable)
    }
  }

  override fun onDetachedFromWindow() {
    if (Build.VERSION.SDK_INT <= Build.VERSION_CODES.P) {
      removeCallbacks(blinkRunnable)
    }
    super.onDetachedFromWindow()
  }

  override fun onDraw(canvas: Canvas) {
    super.onDraw(canvas)

    if (!isFocused || selectionStart < 0 || !showCursor) return

    val layout = layout ?: return
    val offset = selectionStart
    val line = layout.getLineForOffset(offset)

    val x = layout.getPrimaryHorizontal(offset) + totalPaddingLeft
    val top = layout.getLineTop(line) + totalPaddingTop
    val bottom = layout.getLineBottom(line) + totalPaddingTop

    // Draw a vertical cursor line
    canvas.drawLine(x, top.toFloat(), x, bottom.toFloat(), cursorPaint)
  }

}
