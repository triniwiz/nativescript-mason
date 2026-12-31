package org.nativescript.mason.masonkit

import android.graphics.Canvas
import android.graphics.ColorMatrixColorFilter
import android.graphics.Rect
import android.graphics.RenderEffect
import android.graphics.RenderNode
import android.graphics.Shader
import android.os.Build
import android.view.View
import android.view.ViewGroup
import androidx.annotation.RequiresApi
import androidx.core.graphics.withSave
import kotlin.math.max

@RequiresApi(Build.VERSION_CODES.S)
internal class BackdropRecorder(private val target: View) {
  private val node = RenderNode("masonBackdrop")
  private val path = ArrayList<View>()
  private val clip = Rect()
  private var reached = false
  private var sigma = 0f
  private var colorFilter: ColorMatrixColorFilter? = null

  val hasContent: Boolean get() = node.hasDisplayList()

  fun setFilter(sigma: Float, colorFilter: ColorMatrixColorFilter?) {
    this.sigma = sigma
    this.colorFilter = colorFilter
  }

  private fun createEffect(): RenderEffect? {
    val radius = skiaBlurRadius(sigma)
    val blur = if (sigma > 0f) RenderEffect.createBlurEffect(radius, radius, Shader.TileMode.CLAMP) else null
    val color = colorFilter?.let { RenderEffect.createColorFilterEffect(it) }
    return if (blur != null && color != null) RenderEffect.createChainEffect(color, blur) else blur ?: color
  }

  fun record(root: View, left: Int, top: Int, width: Int, height: Int): Boolean {
    path.clear()
    var view: View = target
    while (true) {
      path.add(view)
      if (view === root) break
      view = view.parent as? View ?: break
    }
    reached = false
    node.setPosition(0, 0, width, height)
    node.setRenderEffect(createEffect())
    val canvas = node.beginRecording(width, height)
    val previous = active
    active = this
    try {
      canvas.scale(width / target.width.toFloat(), height / target.height.toFloat())
      canvas.translate(-left.toFloat() - root.scrollX, -top.toFloat() - root.scrollY)
      if (path.last() === root) paint(canvas, root)
    } finally {
      active = previous
      node.endRecording()
      path.clear()
    }
    if (!reached) discard()
    return reached
  }

  fun discard() = node.discardDisplayList()

  fun draw(canvas: Canvas, width: Float, height: Float) {
    if (!node.hasDisplayList() || node.width == 0 || node.height == 0) return
    canvas.withSave {
      scale(width / node.width, height / node.height)
      drawRenderNode(node)
    }
  }

  fun handles(canvas: Canvas, child: View): Boolean {
    if (reached) return true
    if (path.any { it === child }) {
      enter(canvas, child)
      return true
    }
    return MasonSpace.of(child) == null && canvas.getClipBounds(clip) && BackdropBounds.isOutside(child, clip)
  }

  private fun enter(canvas: Canvas, view: View) {
    if (view === target) {
      reached = true
      return
    }
    canvas.withSave {
      translate(view.left.toFloat(), view.top.toFloat())
      if (!view.isDrawnInPlace) concat(view.drawnMatrix)
      if ((view.parent as? ViewGroup)?.clipChildren == true) clipRect(0, 0, view.width, view.height)
      translate(-view.scrollX.toFloat(), -view.scrollY.toFloat())
      paint(this, view)
    }
  }

  private fun paint(canvas: Canvas, view: View) {
    if (view is OrdersChildren || view is Input || view is ListView) {
      view.draw(canvas)
      return
    }
    val group = view as? ViewGroup ?: return
    group.background?.let { background ->
      background.setBounds(0, 0, group.width, group.height)
      canvas.withSave {
        translate(group.scrollX.toFloat(), group.scrollY.toFloat())
        background.draw(this)
      }
    }
    var children = (0 until group.childCount).map { group.getChildAt(group.getChildDrawingOrder(it)) }
    if (children.any { it.z != 0f }) children = children.sortedBy { it.z }
    for (child in children) {
      if (child.visibility != View.VISIBLE && child.animation == null) continue
      if (handles(canvas, child)) continue
      active = null
      DRAW_CHILD.invoke(group, canvas, child, group.drawingTime)
      active = this
    }
  }

  companion object {
    private val DRAW_CHILD = ViewGroup::class.java
      .getDeclaredMethod("drawChild", Canvas::class.java, View::class.java, Long::class.javaPrimitiveType)
      .apply { isAccessible = true }

    var active: BackdropRecorder? = null
  }
}

internal object BackdropBounds {
  fun isOutside(child: View, clip: Rect): Boolean =
    isOutside(child, clip.left - child.left, clip.top - child.top, clip.right - child.left, clip.bottom - child.top)

  private fun isOutside(view: View, left: Int, top: Int, right: Int, bottom: Int): Boolean {
    if (view.translationX != 0f || view.translationY != 0f || view.scaleX != 1f || view.scaleY != 1f ||
      view.rotation != 0f || view.rotationX != 0f || view.rotationY != 0f
    ) return false
    val element = view as? Element
    val style = element?.style
    var width = view.width
    var height = view.height
    var reach = 0
    if (style != null) {
      if (style.usesOutline || style.mBorderImage != null || style.transformShear != 0f) return false
      reach = style.outsetShadowReach().toInt()
      if (view is TextView) {
        width = max(width, element.node.overflowWidth)
        height = max(height, element.node.overflowHeight)
        reach = max(reach, height)
      }
    }
    if (right > -reach && left < width + reach && bottom > -reach && top < height + reach) return false
    if (view !is ViewGroup || (style == null && view.clipChildren)) return true
    val x = view.scrollX
    val y = view.scrollY
    for (i in 0 until view.childCount) {
      val child = view.getChildAt(i)
      if (!isOutside(child, left + x - child.left, top + y - child.top, right + x - child.left, bottom + y - child.top)) return false
    }
    return true
  }
}
