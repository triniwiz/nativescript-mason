package org.nativescript.mason.masonkit

import android.graphics.Canvas
import android.graphics.Matrix
import android.os.Build
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import java.util.Collections
import java.util.WeakHashMap

// Placed's flags in mason-core.
private const val IS_3D = 1
private const val HIDDEN = 2

// Boxes closer together than this are at the same depth.
private const val DEPTH_STEPS = 8f

/** Where a box is drawn in 3D. */
internal class Space {
  /** Maps the box in its parent instead of its view properties, about its top left corner. */
  var matrix: Matrix? = null
  var hidden = false
  var depth = 0
  var isPlaced = false
  var drawsItself = false

  // The transform mason-core has.
  var transform = ""
  var basis: List<Float> = emptyList()
}

/**
 * `perspective`, `transform-style`, `backface-visibility` and 3D transforms. A view can't hold a
 * matrix, so mason-core maps the plane of each box and its parent draws it through that.
 */
internal object MasonSpace {
  var used = false
    private set

  // Boxes with a 3D transform, or that keep their children in 3D.
  private val spatial: MutableSet<Node> = Collections.newSetFromMap(WeakHashMap())
  private val values = FloatArray(11)
  private val hosts = LinkedHashSet<View>()
  private val drawn = Matrix()
  private val inverse = Matrix()
  private val drawnValues = FloatArray(9)
  private var delivering: Node? = null
  private val touched = FloatArray(2)

  private fun bits(style: Style): Int =
    if (style.isValueInitialized) style.values.get(StyleKeys.SPACE_3D).toInt() else 0

  private fun keepsChildren(style: Style) = bits(style) and StyleKeys.SPACE_PRESERVE.toInt() != 0

  fun isContext(style: Style): Boolean =
    keepsChildren(style) || style.isValueInitialized && style.values.getFloat(StyleKeys.PERSPECTIVE) > 0f

  /** Whether the element is drawn by a matrix rather than its view's properties. */
  fun transformChanged(node: Node): Boolean {
    val is3d = node.style.mTransformFns.any { it.is3d }
    if (is3d) {
      used = true
      spatial.add(node)
    } else if (!used) {
      return false
    } else if (!keepsChildren(node.style)) {
      spatial.remove(node)
    }
    place(node)
    finish()
    return node.space?.matrix != null
  }

  /** One of the `SPACE_3D` properties of the element changed. */
  fun changed(node: Node) {
    if (keepsChildren(node.style)) {
      used = true
      spatial.add(node)
    }
    if (!used) return
    place(node)
    placeChildren(node)
    finish()
  }

  /** Sizes and places changed. */
  fun settle() {
    if (!used) return
    for (node in held(spatial)) {
      place(node, deep = false)
      if (keepsChildren(node.style)) placeChildren(node)
    }
    finish()
  }

  private fun placeChildren(node: Node) {
    val group = node.view as? ViewGroup ?: return
    for (i in 0 until group.childCount) (group.getChildAt(i) as? Element)?.let { place(it.node) }
  }

  private fun place(node: Node, deep: Boolean = true) {
    val view = node.view as? View ?: return
    if (node.nativePtr == 0L || node.mason.inCompute) return
    val space = node.space ?: Space().also { node.space = it }
    push(node, space)
    val isPlaced = NativeHelpers.nativeNodePlacedIn3d(node.mason.nativePtr, node.nativePtr, values)
    val flags = if (isPlaced) values[0].toInt() else 0
    val hidden = flags and HIDDEN != 0
    val depth = if (isPlaced) Math.round(values[1] * DEPTH_STEPS) else 0
    val matrix = if (flags and IS_3D != 0) Matrix().apply { setValues(values.copyOfRange(2, 11)) } else null
    if (hidden != space.hidden || matrix != space.matrix) (view.parent as? View)?.invalidate()
    if (depth != space.depth) (view.parent as? View)?.let(hosts::add)
    // The platform draws the outermost element.
    val drawsItself = matrix != null && view.parent.let { it != null && it !is Element }
    if ((drawsItself || space.drawsItself) && Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      view.setAnimationMatrix(if (drawsItself) matrix else null)
    }
    space.drawsItself = drawsItself
    space.matrix = matrix
    space.hidden = hidden
    space.depth = depth
    space.isPlaced = isPlaced
    if (deep && keepsChildren(node.style)) placeChildren(node)
  }

  private fun finish() {
    if (hosts.isEmpty()) return
    for (host in hosts) {
      (host as? OrdersChildren)?.childOrderChanged()
      host.invalidate()
    }
    hosts.clear()
  }

  private fun push(node: Node, space: Space) {
    val transform = node.style.mTransformRaw
    if (transform.isEmpty() && space.transform.isEmpty()) return
    val at = LengthContext.forStyle(node.style)
    val basis = listOf(at.emBasis, at.rootFontSize, at.viewportWidth, at.viewportHeight, at.scale)
    if (transform == space.transform && basis == space.basis) return
    space.transform = transform
    space.basis = basis
    NativeHelpers.nativeNodeSetTransform(
      node.mason.nativePtr, node.nativePtr, transform, basis[0], basis[1], basis[2], basis[3], basis[4]
    )
  }

  fun of(view: View): Space? = if (used) (view as? Element)?.node?.space?.takeIf { it.isPlaced } else null

  /** Draws [child] through its matrix until the canvas is restored to the result, -1 without one. */
  fun begin(canvas: Canvas, child: View): Int {
    val matrix = of(child)?.matrix ?: return -1
    val save = canvas.save()
    canvas.translate(child.left.toFloat(), child.top.toFloat())
    canvas.concat(matrix)
    canvas.translate(-child.left.toFloat(), -child.top.toFloat())
    return save
  }

  /** From (x, y) in [parent] to [child], NaN where the child has no such point. */
  fun toChild(parent: ViewGroup, child: View, x: Float, y: Float, point: FloatArray = FloatArray(2)): FloatArray {
    point[0] = x + parent.scrollX - child.left
    point[1] = y + parent.scrollY - child.top
    if (child.isDrawnInPlace) return point
    drawn.reset()
    child.postDrawnMatrix(drawn)
    if (drawn.invert(inverse)) inverse.mapPoints(point) else point.fill(Float.NaN)
    val m = drawnValues.also(drawn::getValues)
    // Behind the viewer.
    if (m[Matrix.MPERSP_0] * point[0] + m[Matrix.MPERSP_1] * point[1] + m[Matrix.MPERSP_2] <= 0f) point.fill(Float.NaN)
    return point
  }

  // Touches. The platform looks for children where their views are.

  /** Whether the platform offers [node] a touch for a place it isn't drawn at. */
  fun isMisplaced(node: Node): Boolean =
    node.space?.let { it.matrix != null || it.hidden } == true && delivering !== node && (node.view as? View)?.parent is Element

  /** Sends [ev] to the child it is for when the platform wouldn't: one in 3D, or with children outside its own box. */
  fun dispatchTouch(element: Element, ev: MotionEvent): Boolean {
    val parent = element.view as? ViewGroup ?: return false
    val node = element.node
    if (ev.actionMasked == MotionEvent.ACTION_DOWN) {
      node.touchedInSpace = null
      if ((0 until parent.childCount).none { i -> parent.getChildAt(i).let { missesTouch(it, toChild(parent, it, ev.x, ev.y, touched)) } }) return false
      var asked = false
      for (i in parent.childCount - 1 downTo 0) {
        val child = HitTesting.painted(parent, i) ?: continue
        val point = toChild(parent, child, ev.x, ev.y)
        if (HitTesting.hits(child, point[0], point[1])) {
          if (!missesTouch(child, point)) return false
          if (!asked && parent.onInterceptTouchEvent(ev)) return false
          asked = true
          if (deliver(child, ev, point)) {
            node.touchedInSpace = child
            return true
          }
        }
      }
      return false
    }
    val child = node.touchedInSpace ?: return false
    val point = toChild(parent, child, ev.x, ev.y)
    if (point[0].isNaN()) return true
    val ends = ev.actionMasked == MotionEvent.ACTION_UP || ev.actionMasked == MotionEvent.ACTION_CANCEL
    if (ends) node.touchedInSpace = null
    if (!ends && parent.onInterceptTouchEvent(ev)) {
      node.touchedInSpace = null
      val action = ev.action
      ev.action = MotionEvent.ACTION_CANCEL
      deliver(child, ev, point)
      ev.action = action
      return false
    }
    deliver(child, ev, point)
    return true
  }

  /** Whether the platform wouldn't offer [child] a touch at [point], in its own coordinates. */
  private fun missesTouch(child: View, point: FloatArray): Boolean =
    of(child)?.matrix != null || HitTesting.overflowMayHit(child, point[0], point[1])

  private fun deliver(child: View, ev: MotionEvent, point: FloatArray): Boolean {
    val event = MotionEvent.obtain(ev)
    event.offsetLocation(point[0] - ev.x, point[1] - ev.y)
    val outer = delivering
    delivering = (child as Element).node
    try {
      return child.dispatchTouchEvent(event)
    } finally {
      delivering = outer
      event.recycle()
    }
  }
}

/** Whether nothing but its left and top map the view in its parent. */
internal val View.isDrawnInPlace: Boolean
  get() = matrix.isIdentity && ((this as? Element)?.style?.transformShear ?: 0f) == 0f && MasonSpace.of(this)?.matrix == null

/** Applies [drawnMatrix] after what [to] holds. */
internal fun View.postDrawnMatrix(to: Matrix) {
  val shear = (this as? Element)?.style?.transformShear ?: 0f
  if (shear != 0f) to.postSkew(shear, 0f, pivotX, pivotY)
  to.postConcat(matrix)
  MasonSpace.of(this)?.matrix?.let(to::postConcat)
}

/** All that maps the view in its parent, about its top left corner. */
internal val View.drawnMatrix: Matrix
  get() {
    val own = matrix
    val style = (this as? Element)?.style
    val shear = style?.transformShear ?: 0f
    val space = MasonSpace.of(this)?.matrix
    if (shear == 0f && space == null) return own
    val out = Matrix(own)
    if (shear != 0f) out.preSkew(shear, 0f, pivotX, pivotY)
    if (space != null) out.postConcat(space)
    return out
  }
