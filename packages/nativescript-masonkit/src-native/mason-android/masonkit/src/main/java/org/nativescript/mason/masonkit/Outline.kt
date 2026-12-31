package org.nativescript.mason.masonkit

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.os.Build
import android.view.View
import android.view.ViewGroup
import androidx.core.graphics.withSave
import org.nativescript.mason.masonkit.enums.Position
import kotlin.math.max
import kotlin.math.min

private const val STYLE_AUTO = StyleKeys.OUTLINE_STYLE_AUTO.toInt()
private const val STYLE_NONE = StyleKeys.OUTLINE_STYLE_NONE.toInt()
private const val STYLE_DOTTED = 2
private const val STYLE_DASHED = 3
private const val STYLE_DOUBLE = 5
private const val STYLE_GROOVE = 6
private const val STYLE_OUTSET = 9
private const val AUTO_COLOR = 0xFF005FCC.toInt()

/**
 * CSS `outline`. An element's parent draws it, so the element's own overflow clip leaves it
 * alone: over the in-flow siblings that follow the element, under the positioned ones.
 */
internal object Outline {
  /** Set once any element has an outline; until then parents draw their children untouched. */
  var used = false

  private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
  private val path = Path()
  private val part = Path()

  /** Call before a parent draws [child]. */
  fun beforeChild(parent: Style, canvas: Canvas, child: View) {
    val position = (child as? Element)?.style?.let { if (it.isValueInitialized) it.position else Position.Static }
    if (position != Position.Static) flush(parent, canvas)
  }

  /** Call after a parent draws [child]. */
  fun afterChild(parent: Style, child: View) {
    if ((child as? Element)?.style?.usesOutline != true) return
    (parent.pendingOutlines ?: ArrayList<View>().also { parent.pendingOutlines = it }).add(child)
  }

  /** Draws the outlines still waiting, once the last child is drawn. */
  fun flush(parent: Style, canvas: Canvas) {
    val pending = parent.pendingOutlines?.takeIf { it.isNotEmpty() } ?: return
    for (child in pending) {
      canvas.withSave {
        translate(child.left.toFloat(), child.top.toFloat())
        concat(child.drawnMatrix)
        draw(this, child, (child as Element).style)
      }
    }
    pending.clear()
  }

  private fun draw(canvas: Canvas, view: View, style: Style) {
    if (style.isContents || style.mMask?.isActive() == true || style.mClipPath?.isActive() == true) return
    val kind = style.outlineByte()
    if (kind == 0 || kind == STYLE_NONE) return
    val w = style.outlineFloat(StyleKeys.OUTLINE_WIDTH)
    if (w <= 0f) return
    val argb = style.outlineInt(StyleKeys.OUTLINE_COLOR)
    val color = when {
      argb != Constants.UNSET_COLOR.toInt() -> argb
      kind == STYLE_AUTO -> AUTO_COLOR
      else -> style.resolvedColor
    }
    val alpha = Color.alpha(color) * view.alpha
    if (alpha <= 0f) return

    val width = view.width.toFloat()
    val height = view.height.toFloat()
    val border = style.mBorderRenderer
    border.updateCache(width, height)
    // Never smaller than the ring itself, however negative the offset.
    val inner = max(style.outlineFloat(StyleKeys.OUTLINE_OFFSET), -max(0f, min(width, height) / 2f - w))

    paint.color = color
    paint.alpha = alpha.toInt()
    paint.style = Paint.Style.FILL
    paint.pathEffect = null
    path.reset()
    if (kind == STYLE_DOTTED || kind == STYLE_DASHED) {
      val dotted = kind == STYLE_DOTTED
      paint.style = Paint.Style.STROKE
      paint.strokeWidth = w
      paint.strokeJoin = Paint.Join.ROUND
      paint.strokeCap = if (dotted) Paint.Cap.ROUND else Paint.Cap.BUTT
      paint.pathEffect = DashPathEffect(if (dotted) floatArrayOf(0f, w * 2) else floatArrayOf(w * 2, w * 2), 0f)
      border.addOutsetPath(path, inner + w / 2f, width, height, part)
      canvas.drawPath(path, paint)
      paint.pathEffect = null
      return
    }

    path.fillType = Path.FillType.EVEN_ODD
    fun edge(f: Float) = border.addOutsetPath(path, inner + w * (1 - f), width, height, part)
    edge(0f)
    if (kind == STYLE_DOUBLE) {
      edge(1f / 3f)
      edge(2f / 3f)
    }
    edge(1f)
    if (kind !in STYLE_GROOVE..STYLE_OUTSET) {
      canvas.drawPath(path, paint)
      return
    }
    // groove and inset darken the top and left, ridge and outset the bottom and right
    val darkTopLeft = kind % 2 == 0
    val l = -(inner + w)
    val r = width - l
    val b = height - l
    val m = min(r - l, b - l) / 2f
    for (topLeft in booleanArrayOf(true, false)) {
      part.reset()
      part.moveTo(l, b)
      if (topLeft) part.lineTo(l, l) else part.lineTo(r, b)
      part.lineTo(r, l)
      part.lineTo(r - m, l + m)
      part.lineTo(l + m, b - m)
      part.close()
      val f = if (topLeft == darkTopLeft) 0.6f else 1f
      paint.color = Color.argb(alpha.toInt(), (Color.red(color) * f).toInt(), (Color.green(color) * f).toInt(), (Color.blue(color) * f).toInt())
      canvas.withSave {
        clipPath(part)
        drawPath(path, paint)
      }
    }
  }
}

internal inline fun ViewGroup.drawChildAndOutline(style: Style, canvas: Canvas, child: View, draw: () -> Boolean): Boolean {
  if (MasonSpace.of(child)?.hidden == true) return false
  if (BackdropHelper.active?.misses(canvas, child) == true) return false
  val recorder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) BackdropRecorder.active else null
  if (recorder != null) {
    if (recorder.handles(canvas, child)) return false
    BackdropRecorder.active = null
  }
  val placed = MasonSpace.begin(canvas, child)
  val group = if (MasonStacking.usesGroups) MasonStacking.beginGroup(canvas, child) else -1
  val more = drawWithOutline(style, canvas, child, draw)
  if (group != -1) MasonStacking.endGroup(canvas, child, group)
  if (placed != -1) canvas.restoreToCount(placed)
  if (recorder != null) BackdropRecorder.active = recorder
  return more
}

internal inline fun ViewGroup.drawWithOutline(style: Style, canvas: Canvas, child: View, draw: () -> Boolean): Boolean {
  if (!Outline.used) return draw()
  Outline.beforeChild(style, canvas, child)
  val more = draw()
  Outline.afterChild(style, child)
  return more
}
