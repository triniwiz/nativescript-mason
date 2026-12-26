package org.nativescript.mason.masonkit.input

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.Spinner
import android.widget.TextView
import org.nativescript.mason.masonkit.DISABLED_ALPHA
import org.nativescript.mason.masonkit.Input
import org.nativescript.mason.masonkit.events.Event
import org.nativescript.mason.masonkit.events.InputEvent
import kotlin.math.ceil

private const val ENTRY = '\u001E'
private const val FIELD = '\u001F'
private const val CHEVRON_WIDTH = 9f
private const val CHEVRON_ROOM = 18f

/** The control of a `<select>`: shows the chosen option and opens the menu. */
@SuppressLint("AppCompatCustomView", "ViewConstructor")
class SelectInput(context: Context, private val owner: Input) : Spinner(context, MODE_DROPDOWN) {

  private class Choice(flags: String, val label: String) {
    val isTitle = 'g' in flags
    val isGrouped = 'i' in flags
    val isDisabled = 'd' in flags
  }

  private val density = resources.displayMetrics.density
  private var choices = emptyList<Choice>()

  /** Styles the text of the closed control. */
  internal var styleText: (TextView) -> Unit = {}

  /** Lines split by U+001E, each `flags U+001F label`: `g` titles a group, `i` is in one, `d` is disabled. */
  internal var options: String = ""
    set(value) {
      field = value
      choices = if (value.isEmpty()) emptyList() else value.split(ENTRY).map {
        val at = it.indexOf(FIELD)
        Choice(it.substring(0, at.coerceAtLeast(0)), it.substring(at + 1))
      }
      menu.notifyDataSetChanged()
      showSelected()
    }

  /** The chosen option, counted without group titles; -1 for none. */
  internal var selectedIndex = -1
    set(value) {
      field = value
      showSelected()
    }

  internal var drawsChevron = true
    set(value) {
      field = value
      invalidate()
    }

  private var showing = false

  private fun lineOf(index: Int): Int {
    var left = index
    if (index >= 0) choices.forEachIndexed { line, choice -> if (!choice.isTitle && left-- == 0) return line }
    return -1
  }

  private fun showSelected() {
    val line = lineOf(selectedIndex)
    showing = true
    super.setSelection(line.coerceAtLeast(0))
    showing = false
    menu.notifyDataSetChanged()
    contentDescription = null
  }

  // The menu reports a pick here, also of the line it already shows.
  override fun setSelection(position: Int) {
    super.setSelection(position)
    if (showing) return
    val choice = choices.getOrNull(position) ?: return
    val index = choices.subList(0, position).count { !it.isTitle }
    if (choice.isTitle || choice.isDisabled || index == selectedIndex) return
    selectedIndex = index
    for (type in arrayOf("input", "change")) {
      owner.node.mason.dispatch(
        InputEvent(type, choice.label, Event.InputType.InsertReplacementText.value).apply { target = owner }
      )
    }
  }

  private val menu = object : BaseAdapter() {
    override fun getCount() = choices.size
    override fun getItem(position: Int) = choices[position].label
    override fun getItemId(position: Int) = position.toLong()
    override fun areAllItemsEnabled() = false
    override fun isEnabled(position: Int) = !choices[position].isTitle && !choices[position].isDisabled

    override fun getView(position: Int, convertView: View?, parent: ViewGroup?): View =
      (convertView as? TextView ?: TextView(context)).apply {
        includeFontPadding = false
        isSingleLine = true
        ellipsize = TextUtils.TruncateAt.END
        styleText(this)
        setPadding(0, 0, chevronRoom, 0)
        text = if (selectedIndex < 0) "" else choices[position].label
        layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
      }

    override fun getDropDownView(position: Int, convertView: View?, parent: ViewGroup?): View =
      (convertView as? TextView ?: TextView(context)).apply {
        val choice = choices[position]
        val side = (16 * density).toInt()
        val block = (12 * density).toInt()
        setPadding(if (choice.isGrouped) side * 2 else side, block, side, block)
        gravity = Gravity.CENTER_VERTICAL or Gravity.START
        textSize = 16f
        setTextColor(Color.BLACK)
        setTypeface(Typeface.DEFAULT, if (choice.isTitle) Typeface.BOLD else Typeface.NORMAL)
        alpha = if (choice.isDisabled) DISABLED_ALPHA else 1f
        text = choice.label
        setBackgroundColor(if (!choice.isTitle && position == lineOf(selectedIndex)) 0x14000000 else Color.TRANSPARENT)
      }
  }

  private val chevronRoom: Int
    get() = if (drawsChevron) (CHEVRON_ROOM * density).toInt() else 0

  private val chevron = Paint(Paint.ANTI_ALIAS_FLAG).apply {
    style = Paint.Style.STROKE
    strokeWidth = 1.5f * density
    strokeCap = Paint.Cap.ROUND
    strokeJoin = Paint.Join.ROUND
  }
  private val chevronPath = Path()
  internal var chevronColor = Color.BLACK
    set(value) {
      field = value
      invalidate()
    }

  init {
    background = null
    setPadding(0, 0, 0, 0)
    setPopupBackgroundDrawable(GradientDrawable().apply {
      setColor(Color.WHITE)
      cornerRadius = 4 * density
    })
    adapter = menu
  }

  /** The width that fits the widest option. */
  internal fun widestLabel(paint: Paint, scale: Float): Float =
    ceil((choices.maxOfOrNull { paint.measureText(it.label) } ?: 0f) * scale) + chevronRoom

  /** Restyles the shown option. */
  internal fun restyle() = menu.notifyDataSetChanged()

  override fun dispatchDraw(canvas: Canvas) {
    super.dispatchDraw(canvas)
    if (!drawsChevron) return
    chevron.color = chevronColor
    val half = CHEVRON_WIDTH * density / 2
    val x = if (layoutDirection == LAYOUT_DIRECTION_RTL) half + 4 * density else width - half - 4 * density
    val y = height / 2f
    chevronPath.rewind()
    chevronPath.moveTo(x - half, y - half / 2)
    chevronPath.lineTo(x, y + half / 2)
    chevronPath.lineTo(x + half, y - half / 2)
    canvas.drawPath(chevronPath, chevron)
  }
}
