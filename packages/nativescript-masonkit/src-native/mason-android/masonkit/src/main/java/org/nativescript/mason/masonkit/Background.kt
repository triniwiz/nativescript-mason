package org.nativescript.mason.masonkit

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BlendMode
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.os.Build
import androidx.annotation.RequiresApi
import kotlin.math.ceil
import kotlin.math.floor
import android.graphics.BitmapFactory
import android.graphics.BitmapShader
import android.graphics.ColorMatrixColorFilter
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.DashPathEffect
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.SweepGradient
import android.graphics.drawable.Drawable
import android.util.Base64
import android.view.View
import com.bumptech.glide.Glide
import com.bumptech.glide.request.target.CustomTarget
import com.bumptech.glide.request.transition.Transition
import java.nio.charset.StandardCharsets
import kotlin.math.hypot


// Reusable objects to avoid per-frame allocations in draw paths
private val gradientPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { isDither = true }
private val bitmapPaint = Paint(Paint.ANTI_ALIAS_FLAG)
private val bitmapDstRect = RectF()

private val WHITESPACE_REGEX = Regex("""\s+""")
private val COMMA_WHITESPACE_REGEX = Regex("""[\s,]+""")
private val COLOR_REGEX = Regex("(?i)^#([0-9a-f]{8}|[0-9a-f]{6}|[0-9a-f]{4}|[0-9a-f]{3})")
private val RGBA_REGEX =
  Regex(
    """rgba?\(\s*([^)]+)\s*\)""",
    RegexOption.IGNORE_CASE
  )

/**
 * CSS pseudo-state specificity order.
 * Later entries override earlier ones when multiple states are active.
 * Matches CSS spec: :active overrides :focus overrides :hover.
 */
internal val PSEUDO_CSS_ORDER = arrayOf(
  PseudoState.HOVER, PseudoState.FOCUS, PseudoState.ACTIVE, PseudoState.DISABLED
)

enum class BackgroundClip(val css: String) {
  BORDER_BOX("border-box"), PADDING_BOX("padding-box"), CONTENT_BOX("content-box"), TEXT("text")
}

/** `background-origin` uses the same box keywords as `background-clip`, bar `text`. */
typealias BackgroundOrigin = BackgroundClip

enum class BackgroundAttachment(val css: String) {
  SCROLL("scroll"), FIXED("fixed"), LOCAL("local");
}

enum class BackgroundBlendMode(val css: String) {
  NORMAL("normal"), MULTIPLY("multiply"), SCREEN("screen"), OVERLAY("overlay"), DARKEN("darken"),
  LIGHTEN("lighten"), COLOR_DODGE("color-dodge"), COLOR_BURN("color-burn"), HARD_LIGHT("hard-light"),
  SOFT_LIGHT("soft-light"), DIFFERENCE("difference"), EXCLUSION("exclusion"), HUE("hue"),
  SATURATION("saturation"), COLOR("color"), LUMINOSITY("luminosity");

  @RequiresApi(Build.VERSION_CODES.Q)
  fun toBlendMode(): BlendMode? = when (this) {
    NORMAL -> null
    MULTIPLY -> BlendMode.MULTIPLY
    SCREEN -> BlendMode.SCREEN
    OVERLAY -> BlendMode.OVERLAY
    DARKEN -> BlendMode.DARKEN
    LIGHTEN -> BlendMode.LIGHTEN
    COLOR_DODGE -> BlendMode.COLOR_DODGE
    COLOR_BURN -> BlendMode.COLOR_BURN
    HARD_LIGHT -> BlendMode.HARD_LIGHT
    SOFT_LIGHT -> BlendMode.SOFT_LIGHT
    DIFFERENCE -> BlendMode.DIFFERENCE
    EXCLUSION -> BlendMode.EXCLUSION
    HUE -> BlendMode.HUE
    SATURATION -> BlendMode.SATURATION
    COLOR -> BlendMode.COLOR
    LUMINOSITY -> BlendMode.LUMINOSITY
  }

  /** Pre-Q fallback: the modes PorterDuff matches exactly; the rest draw normally. */
  fun toPorterDuff(): PorterDuff.Mode? = when (this) {
    SCREEN -> PorterDuff.Mode.SCREEN
    OVERLAY -> PorterDuff.Mode.OVERLAY
    DARKEN -> PorterDuff.Mode.DARKEN
    LIGHTEN -> PorterDuff.Mode.LIGHTEN
    else -> null
  }

  fun apply(paint: Paint) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      paint.blendMode = toBlendMode()
    } else {
      paint.xfermode = toPorterDuff()?.let { PorterDuffXfermode(it) }
    }
  }

  fun clear(paint: Paint) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      paint.blendMode = null
    } else {
      paint.xfermode = null
    }
  }
}

/**
 * One axis of `background-position`: a fraction of the free space plus a
 * device-pixel offset, so `right 10px` is (1, -10 * scale).
 */
data class BackgroundOffset(var fraction: Float = 0f, var px: Float = 0f) {
  fun resolve(area: Float, drawSize: Float): Float = fraction * (area - drawSize) + px

  fun cssValue(horizontal: Boolean): String = when {
    px == 0f -> "${(fraction * 100f).toInt()}%"
    fraction == 0f -> "${(px / Mason.shared.scale).toInt()}px"
    fraction == 1f -> "${if (horizontal) "right" else "bottom"} ${(-px / Mason.shared.scale).toInt()}px"
    else -> "calc(${(fraction * 100f).toInt()}% + ${(px / Mason.shared.scale).toInt()}px)"
  }
}

data class BackgroundPosition(
  var x: BackgroundOffset = BackgroundOffset(),
  var y: BackgroundOffset = BackgroundOffset()
) {
  val cssValue: String get() = "${x.cssValue(true)} ${y.cssValue(false)}"
}

/** `background-size` for one axis: `auto`, a fraction of the area, or device px. */
data class BackgroundSize(var width: BackgroundOffset? = null, var height: BackgroundOffset? = null, var keyword: String? = null) {
  val cssValue: String
    get() = keyword ?: "${width?.cssValue(true) ?: "auto"} ${height?.cssValue(false) ?: "auto"}"
}

data class BackgroundLayer(
  var image: String? = null,             // URL or asset path
  var repeat: BackgroundRepeat = BackgroundRepeat.REPEAT,
  var position: BackgroundPosition? = null,
  var size: BackgroundSize? = null,
  var gradient: Gradient? = null,
  var shader: Shader? = null,
  // remember the dimensions used to create `shader`; if the view resizes we
  // need to invalidate the cache so the gradient scales correctly.  Without
  // this, a zero‑sized element (common during initial layout) would leave a
  // degenerate shader that never repaints when the real size arrives.
  var shaderWidth: Int = -1,
  var shaderHeight: Int = -1,
  var shaderColor: Int = 0,
  var bitmap: Bitmap? = null,                  // cached image
  var clip: BackgroundClip = BackgroundClip.BORDER_BOX,
  var origin: BackgroundOrigin = BackgroundOrigin.PADDING_BOX,
  var attachment: BackgroundAttachment = BackgroundAttachment.SCROLL,
  var blendMode: BackgroundBlendMode = BackgroundBlendMode.NORMAL,
  /** Raster images are 1 image px = 1 CSS px; SVGs are rasterized at device scale already. */
  var bitmapIsDevicePx: Boolean = false,
  /** A `data:image/svg+xml` image, parsed once; `bitmap` is its raster at the drawn size. */
  var svg: SvgDocument? = null,
  /** The SVG didn't parse; don't retry every frame. */
  var svgFailed: Boolean = false,
  /** The `currentColor` that `bitmap` was rasterized with (0 when the SVG doesn't use it). */
  var svgColor: Int = 0,
) {
  val isDefault: Boolean
    get() = image == null && gradient == null && position == null && size == null &&
      repeat == BackgroundRepeat.REPEAT && clip == BackgroundClip.BORDER_BOX &&
      origin == BackgroundOrigin.PADDING_BOX && attachment == BackgroundAttachment.SCROLL &&
      blendMode == BackgroundBlendMode.NORMAL
}

class Background(
  val style: Style
) {

  // Solid fills set the colour right before each draw and the canvas copies the paint when
  // recording, so every background shares one (draws run on the UI thread).
  internal val bgPaint: Paint
    get() = sharedFillPaint

  var color: Int?
    set(value) {
      if (value == null) {
        style.values.put(StyleKeys.BACKGROUND_COLOR_STATE, StyleState.INHERIT)
        style.values.putInt(StyleKeys.BACKGROUND_COLOR, 0)
        style.values.put(StyleKeys.BACKGROUND_COLOR_TYPE, 0)
        return
      }

      style.values.put(StyleKeys.BACKGROUND_COLOR_STATE, StyleState.SET)
      style.values.putInt(StyleKeys.BACKGROUND_COLOR, value)
      style.values.put(StyleKeys.BACKGROUND_COLOR_TYPE, 1)
    }
    get() {
      val baseValue: Int =
        if (style.values.get(StyleKeys.BACKGROUND_COLOR_STATE) == StyleState.SET) {
          style.values.getInt(StyleKeys.BACKGROUND_COLOR)
        } else {
          0
        }

      return style.resolvePseudoInt(
        StyleKeys.BACKGROUND_COLOR,
        StyleKeys.BACKGROUND_COLOR_STATE,
        baseValue,
        StateKeys.BACKGROUND_COLOR
      )
    }

  var layers: MutableList<BackgroundLayer> = mutableListOf()

  /** Whether a layer paints through the text (`background-clip: text`). */
  val hasTextClip: Boolean
    get() {
      for (i in layers.indices) if (layers[i].clip == BackgroundClip.TEXT) return true
      return false
    }

  private fun invalidateView() {
    (style.node.view as? android.view.View)?.invalidate()
  }

  internal fun apply(decoded: DecodedBackground) {
    layers = decoded.layers
    if (decoded.colorSet) color = decoded.color
    invalidateView()
  }

  fun hasLocalLayer(): Boolean = layers.any { it.attachment == BackgroundAttachment.LOCAL }

  companion object {
    private val sharedFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
      this.style = Paint.Style.FILL
      isDither = true
    }

    /** Views that drew a `fixed` layer; a scroll repaints only these. Main thread only. */
    private val fixedViews = java.util.Collections.newSetFromMap(java.util.WeakHashMap<android.view.View, Boolean>())

    internal fun registerFixed(view: android.view.View) {
      fixedViews.add(view)
    }

    /** Invalidate the registered fixed-attachment views inside [root] after it scrolls. */
    fun invalidateFixedDescendants(root: android.view.ViewGroup) {
      if (fixedViews.isEmpty()) return
      val stale = ArrayList<android.view.View>()
      for (view in fixedViews) {
        val bg = (view as? Element)?.style?.mBackground
        if (bg == null || bg.layers.none { it.attachment == BackgroundAttachment.FIXED }) {
          stale.add(view)
          continue
        }
        var p = view.parent
        while (p != null && p !== root) p = p.parent
        if (p === root) view.invalidate()
      }
      fixedViews.removeAll(stale.toSet())
    }

    /**
     * The positioning area for a layer, in the coordinates the caller draws in
     * (viewport-anchored for `scroll`/`fixed`, content for `local`).
     */
    /** The only layer, when it is a gradient covering the border box in one tile. */
    fun boxGradientLayer(background: Background, view: android.view.View, node: Node, width: Float, height: Float): BackgroundLayer? {
      val layer = background.layers.singleOrNull() ?: return null
      if (layer.gradient == null || layer.image != null || layer.size != null || layer.position != null ||
        layer.clip != BackgroundClip.BORDER_BOX || layer.attachment != BackgroundAttachment.SCROLL ||
        layer.blendMode != BackgroundBlendMode.NORMAL
      ) return null
      val area = positioningArea(layer, view, node, width, height)
      return if (area.left == 0f && area.top == 0f && area.right == width && area.bottom == height) layer else null
    }

    internal fun fillBorderBox(canvas: Canvas, border: BorderRenderer, width: Float, height: Float, paint: Paint) {
      val r = border.uniformRadius(width, height)
      when {
        r == 0f -> canvas.drawRect(0f, 0f, width, height, paint)
        r > 0f -> canvas.drawRoundRect(0f, 0f, width, height, r, r, paint)
        else -> {
          val outerPath = border.getOuterClipPath(width, height)
          if (!outerPath.isEmpty) canvas.drawPath(outerPath, paint) else canvas.drawRect(0f, 0f, width, height, paint)
        }
      }
    }

    internal fun fillBoxGradient(canvas: Canvas, layer: BackgroundLayer, border: BorderRenderer, width: Float, height: Float, currentColor: Int) {
      val shader = gradientShader(layer, width.toInt(), height.toInt(), currentColor) ?: return
      gradientPaint.shader = shader
      fillBorderBox(canvas, border, width, height, gradientPaint)
    }

    fun positioningArea(layer: BackgroundLayer, view: android.view.View, node: Node, width: Float, height: Float): RectF {
      val area = when (layer.attachment) {
        BackgroundAttachment.FIXED -> {
          val loc = IntArray(2)
          view.getLocationInWindow(loc)
          val root = view.rootView
          RectF(-loc[0].toFloat(), -loc[1].toFloat(), root.width - loc[0].toFloat(), root.height - loc[1].toFloat())
        }
        BackgroundAttachment.LOCAL -> {
          val content = localContentSize(view, width, height)
          RectF(0f, 0f, content.first, content.second)
        }
        BackgroundAttachment.SCROLL -> RectF(0f, 0f, width, height)
      }
      if (layer.attachment != BackgroundAttachment.FIXED) {
        when (layer.origin) {
          BackgroundOrigin.BORDER_BOX, BackgroundOrigin.TEXT -> {}
          BackgroundOrigin.PADDING_BOX -> area.inset(node.computedBorderLeft, node.computedBorderTop, node.computedBorderRight, node.computedBorderBottom)
          BackgroundOrigin.CONTENT_BOX -> area.inset(
            node.computedBorderLeft + node.computedPaddingLeft,
            node.computedBorderTop + node.computedPaddingTop,
            node.computedBorderRight + node.computedPaddingRight,
            node.computedBorderBottom + node.computedPaddingBottom
          )
        }
      }
      return area
    }

    /** The whole scrollable border box of a scroll container, else the view box. */
    internal fun localContentSize(view: android.view.View, width: Float, height: Float): Pair<Float, Float> {
      val scroll = view as? TwoDScrollView ?: return width to height
      val w = scroll.scrollContentWidth + view.paddingLeft + view.paddingRight
      val h = scroll.scrollContentHeight + view.paddingTop + view.paddingBottom
      return maxOf(width, w.toFloat()) to maxOf(height, h.toFloat())
    }

    private fun RectF.inset(l: Float, t: Float, r: Float, b: Float) {
      left += l; top += t; right -= r; bottom -= b
    }
  }

  fun clear() {
    layers = mutableListOf()
    color = null
  }
}

/** One axis of `background-repeat` / `mask-repeat`. */
enum class RepeatStyle(val value: String) {
  REPEAT("repeat"), SPACE("space"), ROUND("round"), NO_REPEAT("no-repeat");

  companion object {
    fun parse(value: String): RepeatStyle? = entries.firstOrNull { it.value == value }
  }
}

/** `background-repeat` / `mask-repeat`, per axis. */
data class BackgroundRepeat(val x: RepeatStyle, val y: RepeatStyle) {
  val value: String
    get() = when {
      x == y -> x.value
      x == RepeatStyle.REPEAT && y == RepeatStyle.NO_REPEAT -> "repeat-x"
      x == RepeatStyle.NO_REPEAT && y == RepeatStyle.REPEAT -> "repeat-y"
      else -> "${x.value} ${y.value}"
    }

  companion object {
    @JvmField val REPEAT = BackgroundRepeat(RepeatStyle.REPEAT, RepeatStyle.REPEAT)
    @JvmField val REPEAT_X = BackgroundRepeat(RepeatStyle.REPEAT, RepeatStyle.NO_REPEAT)
    @JvmField val REPEAT_Y = BackgroundRepeat(RepeatStyle.NO_REPEAT, RepeatStyle.REPEAT)
    @JvmField val NO_REPEAT = BackgroundRepeat(RepeatStyle.NO_REPEAT, RepeatStyle.NO_REPEAT)

    /** `repeat-x`, `repeat-y`, or one or two axis keywords; null when invalid. */
    fun parse(value: String): BackgroundRepeat? {
      val tokens = value.trim().lowercase().split(WHITESPACE_REGEX).filter { it.isNotEmpty() }
      return when (tokens.size) {
        1 -> when (tokens[0]) {
          "repeat-x" -> REPEAT_X
          "repeat-y" -> REPEAT_Y
          else -> RepeatStyle.parse(tokens[0])?.let { BackgroundRepeat(it, it) }
        }

        2 -> {
          val x = RepeatStyle.parse(tokens[0]) ?: return null
          val y = RepeatStyle.parse(tokens[1]) ?: return null
          BackgroundRepeat(x, y)
        }

        else -> null
      }
    }
  }
}

data class GradientStop(
  val color: Int,
  /** A fraction of the gradient line (conic: of a turn) plus device px; null when omitted. */
  val position: BackgroundOffset?,
  val hint: Boolean = false,
  val currentColor: Boolean = false,
)

data class Gradient(
  val type: String,
  val repeating: Boolean = false,
  val interpolation: ColorInterpolation? = null,
  /** Linear angle or conic start, CSS degrees. */
  val angle: Float = 180f,
  val cornerX: Int = 0,
  val cornerY: Int = 0,
  val circle: Boolean = false,
  val radialSize: Int = BackgroundBuffer.RadialSize.FARTHEST_CORNER,
  val radiusX: BackgroundOffset? = null,
  val radiusY: BackgroundOffset? = null,
  val center: BackgroundPosition = BackgroundPosition(BackgroundOffset(0.5f), BackgroundOffset(0.5f)),
  val stops: List<GradientStop> = emptyList(),
) {
  val usesCurrentColor: Boolean get() = stops.any { it.currentColor }
}

/** Glide model for a CSS image URL: `~/` is the app folder and an absolute path is a file. */
internal fun imageSource(context: Context, url: String): Any = when {
  url.startsWith("~/") -> java.io.File(Mason.shared.appFolder?.let { java.io.File(it) } ?: java.io.File(context.filesDir, "app"), url.substring(2))
  url.startsWith("/") -> java.io.File(url)
  else -> url
}

/** [currentColor] is the element's resolved CSS `color`, for SVG `currentColor` paints. */
fun drawBackground(
  context: Context, view: View?, layer: BackgroundLayer, canvas: Canvas, paintRect: RectF, area: RectF,
  currentColor: Int = 0xFF000000.toInt()
) {
  layer.gradient?.let { drawGradient(layer, canvas, paintRect, area, currentColor) }

  layer.image?.let { imageUrl ->
    if (isSvgSource(imageUrl)) {
      drawSvgLayer(context, layer, imageUrl, canvas, paintRect, area, currentColor)
      return
    }

    // Use cached bitmap if available
    layer.bitmap?.let { bitmap ->
      drawBitmapLayer(bitmap, layer, canvas, paintRect, area)
      return
    }

    decodeDataUrlBitmap(imageUrl)?.let { bitmap ->
      layer.bitmap = bitmap
      layer.bitmapIsDevicePx = false
      drawBitmapLayer(bitmap, layer, canvas, paintRect, area)
      return
    }

    // Load bitmap asynchronously
    Glide.with(context).asBitmap().load(imageSource(context, imageUrl)).into(object : CustomTarget<Bitmap>() {
      override fun onResourceReady(resource: Bitmap, transition: Transition<in Bitmap>?) {
        layer.bitmap = resource
        layer.bitmapIsDevicePx = false
        view?.invalidate()
      }

      override fun onLoadCleared(placeholder: Drawable?) {}
    })
  }
}

/** Largest SVG raster edge, in device px; anything bigger is drawn scaled up. */
private const val MAX_SVG_RASTER_PX = 4096

/**
 * An SVG layer keeps its parsed document and rasterizes it at the size it is drawn, in device px
 * (so `background-size` scales stay sharp). The raster is cached on the layer and redone only
 * when that size or the `currentColor` it used changes.
 */
private fun drawSvgLayer(
  context: Context, layer: BackgroundLayer, url: String, canvas: Canvas, paintRect: RectF, area: RectF, currentColor: Int
) {
  if (layer.svgFailed) return
  val doc = layer.svg ?: decodeSvgSource(context, url)?.also { layer.svg = it }
  if (doc == null) {
    layer.svgFailed = true
    return
  }
  val density = context.resources.displayMetrics.density
  // Intrinsic size in device px: 1 SVG px is 1 CSS px.
  val (drawW, drawH) = resolveTileSize(layer, doc.width * density, doc.height * density, area.width(), area.height())
  if (drawW <= 0f || drawH <= 0f) return
  val fit = minOf(1f, MAX_SVG_RASTER_PX / maxOf(drawW, drawH))
  val pxW = ceil(drawW * fit).toInt().coerceAtLeast(1)
  val pxH = ceil(drawH * fit).toInt().coerceAtLeast(1)
  val color = if (doc.usesCurrentColor) currentColor else 0
  val cached = layer.bitmap
  val bitmap = if (cached != null && cached.width == pxW && cached.height == pxH && layer.svgColor == color) {
    cached
  } else {
    renderSvgDocument(doc, pxW, pxH, color)?.also {
      layer.bitmap = it
      layer.svgColor = color
      layer.bitmapIsDevicePx = true
    } ?: return
  }
  drawBitmapLayer(bitmap, layer, canvas, paintRect, area, drawW, drawH)
}

/** Payload bytes of a `data:` URL, or null. */
private fun decodeDataUrlBytes(url: String): ByteArray? {
  if (!url.startsWith("data:", ignoreCase = true)) return null
  val comma = url.indexOf(',')
  if (comma < 0) return null

  val meta = url.substring(5, comma).lowercase()
  val payload = url.substring(comma + 1)
  return try {
    if (meta.contains(";base64")) {
      Base64.decode(payload, Base64.DEFAULT)
    } else {
      percentDecodeBytes(payload)
    }
  } catch (_: Throwable) {
    null
  }
}

internal fun decodeDataUrlBitmap(url: String): Bitmap? {
  val bytes = decodeDataUrlBytes(url) ?: return null
  return BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
}

/** An SVG data URL, or a local `.svg` file (`~/` or an absolute path). */
internal fun isSvgSource(url: String): Boolean =
  url.startsWith("data:image/svg", ignoreCase = true) ||
    ((url.startsWith("~/") || url.startsWith("/")) && url.substringBefore('?').endsWith(".svg", ignoreCase = true))

internal fun decodeSvgSource(context: Context, url: String): SvgDocument? {
  if (url.startsWith("data:", ignoreCase = true)) return decodeSvgDataUrl(url)
  val file = imageSource(context, url.substringBefore('?')) as? java.io.File ?: return null
  return try {
    parseSvgDocument(file.readText())
  } catch (_: Throwable) {
    null
  }
}

internal fun decodeSvgDataUrl(url: String): SvgDocument? {
  val bytes = decodeDataUrlBytes(url) ?: return null
  return try {
    parseSvgDocument(String(bytes, StandardCharsets.UTF_8))
  } catch (_: Throwable) {
    null
  }
}

private fun svgMatrix(t: FloatArray) = Matrix().apply {
  setValues(floatArrayOf(t[0], t[2], t[4], t[1], t[3], t[5], 0f, 0f, 1f))
}

private fun svgPaintColor(paint: SvgPaint, opacity: Float, currentColor: Int): Int {
  val argb = when (paint) {
    is SvgPaint.Color -> paint.argb
    SvgPaint.CurrentColor -> currentColor
    else -> 0
  }
  val alpha = (((argb ushr 24) and 0xFF) * opacity.coerceIn(0f, 1f)).toInt().coerceIn(0, 255)
  return (alpha shl 24) or (argb and 0x00FFFFFF)
}

private fun buildSvgPath(path: Path, commands: List<SvgPathCommand>) {
  path.reset()
  for (c in commands) {
    when (c) {
      is SvgPathCommand.MoveTo -> path.moveTo(c.x, c.y)
      is SvgPathCommand.LineTo -> path.lineTo(c.x, c.y)
      is SvgPathCommand.CubicTo -> path.cubicTo(c.x1, c.y1, c.x2, c.y2, c.x, c.y)
      is SvgPathCommand.QuadTo -> path.quadTo(c.x1, c.y1, c.x, c.y)
      SvgPathCommand.Close -> path.close()
    }
  }
}

private fun svgStopColor(stop: SvgGradientStop, currentColor: Int): Int {
  if (!stop.currentColor) return stop.argb
  val alpha = ((currentColor ushr 24) and 0xFF) * ((stop.argb ushr 24) and 0xFF) / 255
  return (alpha shl 24) or (currentColor and 0xFFFFFF)
}

/** A shader for [g], in the shape's user space. */
private fun svgGradientShader(g: SvgGradient, currentColor: Int): Shader {
  val colors = IntArray(g.stops.size) { svgStopColor(g.stops[it], currentColor) }
  val positions = FloatArray(g.stops.size) { g.stops[it].offset }
  val tile = when (g.spread) {
    SvgSpread.PAD -> Shader.TileMode.CLAMP
    SvgSpread.REFLECT -> Shader.TileMode.MIRROR
    SvgSpread.REPEAT -> Shader.TileMode.REPEAT
  }
  val shader = if (!g.radial) {
    LinearGradient(g.x1, g.y1, g.x2, g.y2, colors, positions, tile)
  } else if ((g.fx != g.cx || g.fy != g.cy) && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
    // Two-point conical: from the focal point (radius 0) out to the end circle.
    val longs = LongArray(colors.size) { Color.pack(colors[it]) }
    RadialGradient(g.fx, g.fy, 0f, g.cx, g.cy, g.r, longs, positions, tile)
  } else {
    RadialGradient(g.cx, g.cy, g.r, colors, positions, tile)
  }
  shader.setLocalMatrix(svgMatrix(g.transform))
  return shader
}

/** Colour, or shader for a gradient or pattern, of [paint] at [opacity]; false when it draws nothing. */
private fun applySvgPaint(canvas: Canvas, target: Paint, paint: SvgPaint, opacity: Float, currentColor: Int): Boolean {
  when (paint) {
    is SvgPaint.Gradient -> target.shader = svgGradientShader(paint.gradient, currentColor)
    is SvgPaint.Pattern -> target.shader = svgPatternShader(canvas, paint.pattern, currentColor) ?: return false
    else -> {
      target.color = svgPaintColor(paint, opacity, currentColor)
      return true
    }
  }
  target.color = Color.BLACK
  target.alpha = (opacity.coerceIn(0f, 1f) * 255f + 0.5f).toInt()
  return true
}

private fun svgClipPath(clip: SvgClip): Path {
  val out = Path()
  val evenOdd = clip.paths.first().evenOdd
  if (clip.paths.all { it.evenOdd == evenOdd }) {
    val p = Path()
    for (c in clip.paths) {
      buildSvgPath(p, c.commands)
      p.transform(svgMatrix(c.transform))
      out.addPath(p)
    }
    out.fillType = if (evenOdd) Path.FillType.EVEN_ODD else Path.FillType.WINDING
    return out
  }
  // Mixed clip-rules: union paths that each keep their own rule.
  for (c in clip.paths) {
    val p = Path()
    buildSvgPath(p, c.commands)
    p.transform(svgMatrix(c.transform))
    p.fillType = if (c.evenOdd) Path.FillType.EVEN_ODD else Path.FillType.WINDING
    out.op(p, Path.Op.UNION)
  }
  return out
}

private fun drawSvgImage(canvas: Canvas, image: SvgImage, paint: Paint) {
  val bitmap = decodeDataUrlBitmap(image.href) ?: return
  val iw = bitmap.width.toFloat()
  val ih = bitmap.height.toFloat()
  if (iw <= 0f || ih <= 0f) return
  // An auto side keeps the image's aspect ratio.
  val w = image.width ?: image.height?.let { it * iw / ih } ?: iw
  val h = image.height ?: image.width?.let { it * ih / iw } ?: ih
  val m = svgViewBoxTransform(floatArrayOf(0f, 0f, iw, ih), image.alignX, image.alignY, image.slice, w, h)
  canvas.save()
  canvas.concat(svgMatrix(image.transform))
  canvas.translate(image.x, image.y)
  if (image.slice) canvas.clipRect(0f, 0f, w, h)
  canvas.concat(svgMatrix(m))
  paint.reset()
  paint.isAntiAlias = true
  paint.isFilterBitmap = true
  paint.alpha = (image.opacity.coerceIn(0f, 1f) * 255f + 0.5f).toInt()
  canvas.drawBitmap(bitmap, 0f, 0f, paint)
  canvas.restore()
}

/** Rasterize [doc] into a [w] x [h] px bitmap; `currentColor` paints use [currentColor]. */
internal fun renderSvgDocument(doc: SvgDocument, w: Int, h: Int, currentColor: Int): Bitmap? {
  if (w <= 0 || h <= 0 || doc.ops.isEmpty()) return null
  val bitmap = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).apply {
    setHasAlpha(true)
    eraseColor(Color.TRANSPARENT)
  }
  val canvas = Canvas(bitmap)
  canvas.concat(svgMatrix(doc.viewportTransform(w.toFloat(), h.toFloat())))
  drawSvgOps(canvas, doc.ops, currentColor)
  return bitmap
}

/** Largest pattern tile edge, in device px. */
private const val MAX_SVG_PATTERN_TILE_PX = 2048

private val svgLuminanceFilter = ColorMatrixColorFilter(LUMINANCE_MATRIX)

/** Draws [ops] into [canvas], whose matrix maps the SVG's root user space to device px. */
internal fun drawSvgOps(canvas: Canvas, ops: List<SvgOp>, currentColor: Int) {
  val paint = Paint(Paint.ANTI_ALIAS_FLAG)
  val path = Path()
  // A clip draws its content into a layer, then erases outside it with the inverse path (AA).
  val clips = ArrayList<SvgClip>()
  val clipPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { xfermode = PorterDuffXfermode(PorterDuff.Mode.DST_OUT) }
  for (op in ops) {
    when (op) {
      is SvgOp.BeginGroup -> {
        @Suppress("DEPRECATION")
        canvas.saveLayerAlpha(null, (op.opacity * 255f).toInt().coerceIn(0, 255))
      }

      SvgOp.EndGroup -> canvas.restore()
      is SvgOp.BeginClip -> {
        clips.add(op.clip)
        canvas.saveLayer(null, null)
      }

      SvgOp.EndClip -> {
        if (clips.isNotEmpty()) {
          val outside = svgClipPath(clips.removeAt(clips.size - 1)).apply { toggleInverseFillType() }
          canvas.drawPath(outside, clipPaint)
          canvas.restore()
        }
      }

      is SvgOp.Image -> drawSvgImage(canvas, op.image, paint)
      is SvgOp.Masked -> drawSvgMasked(canvas, op.mask, op.content, currentColor)
      is SvgOp.Shape -> {
        val shape = op.shape
        buildSvgPath(path, shape.commands)
        path.fillType = if (shape.evenOdd) Path.FillType.EVEN_ODD else Path.FillType.WINDING
        canvas.save()
        canvas.concat(svgMatrix(shape.transform))
        if (shape.hasFill) {
          paint.reset()
          paint.isAntiAlias = true
          paint.style = Paint.Style.FILL
          if (applySvgPaint(canvas, paint, shape.fill, shape.fillOpacity, currentColor)) canvas.drawPath(path, paint)
        }
        if (shape.hasStroke) {
          paint.reset()
          paint.isAntiAlias = true
          paint.style = Paint.Style.STROKE
          paint.strokeWidth = shape.strokeWidth
          paint.strokeCap = when (shape.lineCap) {
            SvgLineCap.BUTT -> Paint.Cap.BUTT
            SvgLineCap.ROUND -> Paint.Cap.ROUND
            SvgLineCap.SQUARE -> Paint.Cap.SQUARE
          }
          paint.strokeJoin = when (shape.lineJoin) {
            SvgLineJoin.MITER -> Paint.Join.MITER
            SvgLineJoin.ROUND -> Paint.Join.ROUND
            SvgLineJoin.BEVEL -> Paint.Join.BEVEL
          }
          paint.strokeMiter = shape.miterLimit
          shape.dashArray?.let { paint.pathEffect = DashPathEffect(it, shape.dashOffset) }
          if (applySvgPaint(canvas, paint, shape.stroke, shape.strokeOpacity, currentColor)) canvas.drawPath(path, paint)
        }
        canvas.restore()
      }
    }
  }
}

/**
 * A repeating shader for [pattern], its tile rasterized at the scale it lands at on [canvas]
 * (whose matrix is the shape's user space); null when it has nothing to draw.
 */
private fun svgPatternShader(canvas: Canvas, pattern: SvgPattern, currentColor: Int): Shader? {
  @Suppress("DEPRECATION")
  val m = Matrix(canvas.matrix).apply { preConcat(svgMatrix(pattern.transform)) }
  val v = FloatArray(9).also { m.getValues(it) }
  val pw = ceil(pattern.width * hypot(v[Matrix.MSCALE_X], v[Matrix.MSKEW_Y])).toInt().coerceIn(1, MAX_SVG_PATTERN_TILE_PX)
  val ph = ceil(pattern.height * hypot(v[Matrix.MSKEW_X], v[Matrix.MSCALE_Y])).toInt().coerceIn(1, MAX_SVG_PATTERN_TILE_PX)
  val tile = Bitmap.createBitmap(pw, ph, Bitmap.Config.ARGB_8888)
  val tileCanvas = Canvas(tile)
  tileCanvas.scale(pw / pattern.width, ph / pattern.height)
  tileCanvas.clipRect(0f, 0f, pattern.width, pattern.height)
  drawSvgOps(tileCanvas, pattern.ops, currentColor)
  return BitmapShader(tile, Shader.TileMode.REPEAT, Shader.TileMode.REPEAT).apply {
    setLocalMatrix(svgMatrix(pattern.transform).apply { preScale(pattern.width / pw, pattern.height / ph) })
  }
}

/** Draws [content] through [mask]: the content in a layer, multiplied by the mask's coverage. */
private fun drawSvgMasked(canvas: Canvas, mask: SvgMask, content: List<SvgOp>, currentColor: Int) {
  val region = svgClipPath(mask.region)
  val bounds = RectF()
  region.computeBounds(bounds, true)
  val outer = canvas.saveLayer(bounds, null)
  drawSvgOps(canvas, content, currentColor)
  canvas.saveLayer(bounds, Paint().apply { xfermode = PorterDuffXfermode(PorterDuff.Mode.DST_IN) })
  canvas.clipPath(region)
  if (mask.luminance) {
    // Drawn over black, luminance x alpha becomes the layer's alpha.
    canvas.saveLayer(bounds, Paint().apply { colorFilter = svgLuminanceFilter })
    canvas.drawColor(Color.BLACK)
    drawSvgOps(canvas, mask.ops, currentColor)
    canvas.restore()
  } else {
    drawSvgOps(canvas, mask.ops, currentColor)
  }
  canvas.restoreToCount(outer)
}

fun drawGradient(layer: BackgroundLayer, canvas: Canvas, paintRect: RectF, area: RectF, currentColor: Int = 0xFF000000.toInt()) {
  val (tileW, tileH) = resolveTileSize(layer, area.width(), area.height(), area.width(), area.height())
  val shader = gradientShader(layer, tileW.toInt(), tileH.toInt(), currentColor) ?: return
  gradientPaint.shader = shader
  layer.blendMode.apply(gradientPaint)
  forEachTile(layer, paintRect, area, tileW, tileH) { x, y ->
    val save = canvas.save()
    canvas.translate(x, y)
    canvas.drawRect(0f, 0f, tileW, tileH, gradientPaint)
    canvas.restoreToCount(save)
  }
  layer.blendMode.clear(gradientPaint)
}

/** The layer's gradient over a `width` x `height` tile, cached on the layer. */
internal fun gradientShader(layer: BackgroundLayer, width: Int, height: Int, currentColor: Int = 0xFF000000.toInt()): Shader? {
  val gradient = layer.gradient ?: return null
  if (width <= 0 || height <= 0) return null
  val colorKey = if (gradient.usesCurrentColor) currentColor else 0
  if (layer.shader != null && (layer.shaderWidth != width || layer.shaderHeight != height || layer.shaderColor != colorKey)) {
    layer.shader = null
  }
  if (layer.shader != null) return layer.shader

  val w = width.toFloat()
  val h = height.toFloat()
  var x0 = 0f
  var y0 = 0f
  var x1 = 0f
  var y1 = 0f
  var radius = 0f
  var radiusY = 0f
  val lineLength = when (gradient.type) {
    "linear" -> {
      val ep = linearGradientEndpoints(gradient, w, h)
      x0 = ep[0]; y0 = ep[1]; x1 = ep[2]; y1 = ep[3]
      hypot(x1 - x0, y1 - y0)
    }
    "radial" -> {
      x0 = gradient.center.x.resolve(w, 0f)
      y0 = gradient.center.y.resolve(h, 0f)
      val radii = radialGradientRadii(gradient, x0, y0, w, h)
      radius = radii[0]
      radiusY = radii[1]
      // Stops sit on the horizontal ray, so lengths resolve against rx.
      radius
    }
    else -> {
      x0 = gradient.center.x.resolve(w, 0f)
      y0 = gradient.center.y.resolve(h, 0f)
      0f
    }
  }

  val (stopColors, stopPositions) = resolveGradientStops(gradient, lineLength, currentColor) ?: return null
  var (shaderColors, positionsArray) = expandInterpolatedStops(stopColors, stopPositions, gradient.interpolation)
  if (gradient.repeating) {
    val repeated = repeatGradientStops(shaderColors, positionsArray)
    shaderColors = repeated.first
    positionsArray = repeated.second
  }
  if (shaderColors.size == 1) {
    shaderColors = intArrayOf(shaderColors[0], shaderColors[0])
    positionsArray = floatArrayOf(0f, 1f)
  }

  layer.shader = when (gradient.type) {
    "linear" -> LinearGradient(x0, y0, x1, y1, shaderColors, positionsArray, Shader.TileMode.CLAMP)
    // An ellipse is the circle of radius rx scaled vertically about the centre.
    "radial" -> RadialGradient(x0, y0, radius, shaderColors, positionsArray, Shader.TileMode.CLAMP).apply {
      if (radiusY != radius) setLocalMatrix(Matrix().apply { setScale(1f, radiusY / radius, x0, y0) })
    }
    // SweepGradient starts at 3 o'clock; CSS conic starts at 12 o'clock, both clockwise.
    else -> SweepGradient(x0, y0, shaderColors, positionsArray).apply {
      setLocalMatrix(Matrix().apply { setRotate(gradient.angle - 90f, x0, y0) })
    }
  }
  layer.shaderWidth = width
  layer.shaderHeight = height
  layer.shaderColor = colorKey
  return layer.shader
}

/** Largest stop list a repeating gradient expands to; finer periods are cut off. */
private const val MAX_REPEATED_STOPS = 2048

/**
 * Tiles a repeating gradient's stops across [0, 1]: the run from the first to the last stop
 * repeats with that length as its period, and the ends are cut at 0 and 1 with the colour
 * interpolated there, since the platform shaders only take stops inside [0, 1].
 */
internal fun repeatGradientStops(colors: IntArray, positions: FloatArray): Pair<IntArray, FloatArray> {
  val n = positions.size
  if (n < 2 || colors.size != n) return colors to positions
  val first = positions[0]
  val period = positions[n - 1] - first
  // CSS paints a zero-length period as one averaged colour; not worth tiling.
  if (period <= 1e-4f) return colors to positions

  val tiledColors = ArrayList<Int>()
  val tiledPositions = ArrayList<Float>()
  var k = kotlin.math.floor(-first / period).toInt()
  while (first + k * period <= 1f && tiledPositions.size < MAX_REPEATED_STOPS) {
    val shift = k * period
    for (i in 0 until n) {
      tiledColors.add(colors[i])
      tiledPositions.add(positions[i] + shift)
    }
    k++
  }

  val outColors = ArrayList<Int>(tiledColors.size + 2)
  val outPositions = ArrayList<Float>(tiledColors.size + 2)
  outColors.add(stopColorAt(tiledColors, tiledPositions, 0f, fromRight = true))
  outPositions.add(0f)
  for (i in tiledPositions.indices) {
    val p = tiledPositions[i]
    if (p > 0f && p < 1f) {
      outColors.add(tiledColors[i])
      outPositions.add(p)
    }
  }
  outColors.add(stopColorAt(tiledColors, tiledPositions, 1f, fromRight = false))
  outPositions.add(1f)
  return outColors.toIntArray() to outPositions.toFloatArray()
}

/**
 * The colour of a stop list at [t]. At a hard stop, [fromRight] picks the colour that
 * follows it, otherwise the one before it.
 */
private fun stopColorAt(colors: List<Int>, positions: List<Float>, t: Float, fromRight: Boolean): Int {
  val n = positions.size
  if (t <= positions[0] && !(fromRight && t == positions[0])) return colors[0]
  if (t >= positions[n - 1] && !(!fromRight && t == positions[n - 1])) return colors[n - 1]
  val i = if (fromRight) positions.indexOfLast { it <= t } else positions.indexOfFirst { it >= t } - 1
  if (i < 0) return colors[0]
  if (i >= n - 1) return colors[n - 1]
  val span = positions[i + 1] - positions[i]
  if (span <= 0f) return if (fromRight) colors[i + 1] else colors[i]
  return lerpArgb(colors[i], colors[i + 1], (t - positions[i]) / span)
}

private fun lerpArgb(a: Int, b: Int, f: Float): Int {
  fun ch(shift: Int): Int {
    val x = (a ushr shift) and 0xFF
    val y = (b ushr shift) and 0xFF
    return (x + (y - x) * f + 0.5f).toInt().coerceIn(0, 255)
  }
  return (ch(24) shl 24) or (ch(16) shl 16) or (ch(8) shl 8) or ch(0)
}

/** Most tiles drawn per axis; finer tilings are cut off. */
private const val MAX_TILES_PER_AXIS = 4096

/** Per-axis tiling scratch: first origin, step, count. Draws run on the UI thread. */
private val tileAxisX = FloatArray(3)
private val tileAxisY = FloatArray(3)

/** One axis's tiles, written to [out] as first origin, step and count; `space` spreads whole tiles edge to edge. */
internal fun tileAxis(
  style: RepeatStyle, areaStart: Float, areaLength: Float, paintStart: Float, paintEnd: Float,
  tile: Float, offset: Float, out: FloatArray
) {
  out[0] = areaStart + offset
  out[1] = tile
  out[2] = 1f
  if (tile <= 0f) {
    out[2] = 0f
    return
  }
  val start = when (style) {
    RepeatStyle.NO_REPEAT -> return
    RepeatStyle.SPACE -> {
      val n = floor(areaLength / tile + 1e-4f).toInt()
      if (n <= 1) return
      out[1] = tile + (areaLength - n * tile) / (n - 1)
      areaStart
    }
    RepeatStyle.REPEAT, RepeatStyle.ROUND -> areaStart + offset
  }
  val step = out[1]
  val first = start - ceil((start - paintStart) / step) * step
  out[0] = first
  out[2] = ceil((paintEnd - first) / step).coerceIn(0f, MAX_TILES_PER_AXIS.toFloat())
}

/** Visit each tile origin of a `drawW`x`drawH` image placed and repeated per the layer. */
private inline fun forEachTile(layer: BackgroundLayer, paintRect: RectF, area: RectF, drawW: Float, drawH: Float, draw: (Float, Float) -> Unit) {
  val pos = layer.position
  val offsetX = pos?.x?.resolve(area.width(), drawW) ?: 0f
  val offsetY = pos?.y?.resolve(area.height(), drawH) ?: 0f
  tileAxis(layer.repeat.x, area.left, area.width(), paintRect.left, paintRect.right, drawW, offsetX, tileAxisX)
  tileAxis(layer.repeat.y, area.top, area.height(), paintRect.top, paintRect.bottom, drawH, offsetY, tileAxisY)
  val x0 = tileAxisX[0]
  val stepX = tileAxisX[1]
  val countX = tileAxisX[2].toInt()
  val y0 = tileAxisY[0]
  val stepY = tileAxisY[1]
  val countY = tileAxisY[2].toInt()
  for (j in 0 until countY) {
    val py = y0 + j * stepY
    for (i in 0 until countX) draw(x0 + i * stepX, py)
  }
}

private val gradientEndpoints = FloatArray(4)

private fun linearGradientEndpoints(g: Gradient, width: Float, height: Float): FloatArray {
  val ep = gradientEndpoints
  if (g.cornerX != 0 && g.cornerY != 0) return cornerGradientEndpoints(ep, g.cornerX.toFloat(), g.cornerY.toFloat(), width, height)
  val deg = ((g.angle % 360f) + 360f) % 360f
  val rad = Math.toRadians(g.angle.toDouble())
  val sinA = when (deg) { 0f, 180f -> 0f; 90f -> 1f; 270f -> -1f; else -> kotlin.math.sin(rad).toFloat() }
  val cosA = when (deg) { 90f, 270f -> 0f; 0f -> 1f; 180f -> -1f; else -> kotlin.math.cos(rad).toFloat() }
  val halfLen = (kotlin.math.abs(width * sinA) + kotlin.math.abs(height * cosA)) / 2f
  ep[0] = width / 2f - halfLen * sinA
  ep[1] = height / 2f + halfLen * cosA
  ep[2] = width / 2f + halfLen * sinA
  ep[3] = height / 2f - halfLen * cosA
  return ep
}

/** The ending shape's radii [rx, ry] in px, per CSS Images 3; the default is an ellipse to the farthest corner. */
internal fun radialGradientRadii(g: Gradient, cx: Float, cy: Float, width: Float, height: Float): FloatArray {
  val rx = g.radiusX
  if (g.radialSize == BackgroundBuffer.RadialSize.LENGTHS && rx != null) {
    val x = rx.fraction * width + rx.px
    val y = if (g.circle) x else g.radiusY?.let { it.fraction * height + it.px } ?: x
    return floatArrayOf(x.coerceAtLeast(MIN_RADIAL_RADIUS), y.coerceAtLeast(MIN_RADIAL_RADIUS))
  }
  val closest = g.radialSize == BackgroundBuffer.RadialSize.CLOSEST_SIDE || g.radialSize == BackgroundBuffer.RadialSize.CLOSEST_CORNER
  val corner = g.radialSize == BackgroundBuffer.RadialSize.CLOSEST_CORNER || g.radialSize == BackgroundBuffer.RadialSize.FARTHEST_CORNER
  val sideX = if (closest) minOf(cx, width - cx) else maxOf(cx, width - cx)
  val sideY = if (closest) minOf(cy, height - cy) else maxOf(cy, height - cy)
  val out = when {
    g.circle && corner -> hypot(sideX, sideY).let { floatArrayOf(it, it) }
    g.circle -> (if (closest) minOf(sideX, sideY) else maxOf(sideX, sideY)).let { floatArrayOf(it, it) }
    corner -> floatArrayOf(sideX * SQRT_2, sideY * SQRT_2)
    else -> floatArrayOf(sideX, sideY)
  }
  out[0] = out[0].coerceAtLeast(MIN_RADIAL_RADIUS)
  out[1] = out[1].coerceAtLeast(MIN_RADIAL_RADIUS)
  return out
}

private const val MIN_RADIAL_RADIUS = 1f
private const val SQRT_2 = 1.4142135f
private const val HINT_SAMPLES = 16

/** Stop colours and positions along the line, with colour hints expanded into samples. */
internal fun resolveGradientStops(g: Gradient, lineLength: Float, currentColor: Int): Pair<IntArray, FloatArray>? {
  fun fraction(o: BackgroundOffset): Float? = when {
    o.px == 0f -> o.fraction
    lineLength > 0f -> o.fraction + o.px / lineLength
    else -> null
  }
  val colors = ArrayList<Int>(g.stops.size)
  val given = ArrayList<Float?>(g.stops.size)
  val hints = ArrayList<Float?>(g.stops.size)
  for (stop in g.stops) {
    val pos = stop.position?.let(::fraction)
    if (stop.hint) {
      if (hints.isNotEmpty()) hints[hints.lastIndex] = pos
      continue
    }
    colors.add(if (stop.currentColor) currentColor else stop.color)
    given.add(if (g.repeating) pos else pos?.coerceIn(0f, 1f))
    hints.add(null)
  }
  if (colors.isEmpty()) return null
  val positions = resolveStopPositions(given)
  if (hints.all { it == null }) return colors.toIntArray() to positions

  val interpolation = g.interpolation?.takeIf { it.space != ColorInterpolation.Space.SRGB }
  val outColors = ArrayList<Int>(colors.size * HINT_SAMPLES)
  val outPositions = ArrayList<Float>(colors.size * HINT_SAMPLES)
  for (i in colors.indices) {
    outColors.add(colors[i])
    outPositions.add(positions[i])
    val h = hints[i] ?: continue
    if (i == colors.lastIndex) break
    val a = positions[i]
    val b = positions[i + 1]
    if (b - a <= 1e-6f) continue
    val hint = (h.coerceIn(a, b) - a) / (b - a)
    if (kotlin.math.abs(hint - 0.5f) < 1e-3f) continue
    if (hint <= 0f || hint >= 1f) {
      outColors.add(if (hint <= 0f) colors[i + 1] else colors[i])
      outPositions.add(if (hint <= 0f) a else b)
      continue
    }
    val exponent = kotlin.math.ln(0.5) / kotlin.math.ln(hint.toDouble())
    val samples = if (lineLength > 0f) ((b - a) * lineLength / 4f).toInt().coerceIn(2, HINT_SAMPLES) else HINT_SAMPLES
    for (k in 1 until samples) {
      val t = k.toDouble() / samples
      val weight = Math.pow(t, exponent)
      outColors.add(interpolation?.let { interpolateArgb(colors[i], colors[i + 1], weight, it) } ?: lerpArgb(colors[i], colors[i + 1], weight.toFloat()))
      outPositions.add(a + (b - a) * t.toFloat())
    }
  }
  return outColors.toIntArray() to outPositions.toFloatArray()
}

/** A corner keyword: perpendicular to the diagonal through the other two corners. */
private fun cornerGradientEndpoints(ep: FloatArray, x: Float, y: Float, width: Float, height: Float): FloatArray {
  val n = hypot(width, height)
  val dx = if (n > 0f) x * height / n else 0f
  val dy = if (n > 0f) y * width / n else 1f
  val half = (kotlin.math.abs(width * dx) + kotlin.math.abs(height * dy)) / 2f
  ep[0] = width / 2f - half * dx
  ep[1] = height / 2f - half * dy
  ep[2] = width / 2f + half * dx
  ep[3] = height / 2f + half * dy
  return ep
}

/**
 * Parse a CSS angle string (e.g. "135deg", "0.75turn", "1.5rad", "200grad")
 * to radians. Returns null if the string cannot be parsed.
 */
internal fun parseCssAngleToRadians(value: String): Double? {
  val v = value.trim().lowercase()
  return when {
    v.endsWith("deg") -> v.removeSuffix("deg").toDoubleOrNull()
      ?.let { it * Math.PI / 180.0 }

    v.endsWith("grad") -> v.removeSuffix("grad").toDoubleOrNull()
      ?.let { it * Math.PI / 200.0 }

    v.endsWith("turn") -> v.removeSuffix("turn").toDoubleOrNull()
      ?.let { it * 2.0 * Math.PI }

    v.endsWith("rad") -> v.removeSuffix("rad").toDoubleOrNull()
    else -> null
  }
}


/** [drawW]/[drawH], when given, are the already-resolved tile size. */
private fun drawBitmapLayer(
  bitmap: Bitmap, layer: BackgroundLayer, canvas: Canvas, paintRect: RectF, area: RectF,
  drawW: Float? = null, drawH: Float? = null
) {
  val areaW = area.width()
  val areaH = area.height()
  val imgScale = if (layer.bitmapIsDevicePx) 1f else Mason.shared.scale
  val (drawWidth, drawHeight) = if (drawW != null && drawH != null) drawW to drawH
  else resolveTileSize(layer, bitmap.width * imgScale, bitmap.height * imgScale, areaW, areaH)
  if (drawWidth <= 0f || drawHeight <= 0f) return

  // Reuse cached RectF and Paint to avoid per-tile allocations
  val dst = bitmapDstRect
  val paint = bitmapPaint
  layer.blendMode.apply(paint)
  forEachTile(layer, paintRect, area, drawWidth, drawHeight) { px, py ->
    dst.set(px, py, px + drawWidth, py + drawHeight)
    canvas.drawBitmap(bitmap, null, dst, paint)
  }
  layer.blendMode.clear(paint)
}

/** The tile size: `background-size`, then `round` fits a whole number of tiles. */
internal fun resolveTileSize(layer: BackgroundLayer, imgW: Float, imgH: Float, areaW: Float, areaH: Float): Pair<Float, Float> {
  var (w, h) = resolveBitmapSize(layer.size, imgW, imgH, areaW, areaH)
  val size = layer.size
  val autoW = size == null || (size.keyword == null && size.width == null)
  val autoH = size == null || (size.keyword == null && size.height == null)
  val roundX = layer.repeat.x == RepeatStyle.ROUND
  val roundY = layer.repeat.y == RepeatStyle.ROUND
  if (roundX && w > 0f && areaW > 0f) {
    val old = w
    w = areaW / maxOf(1f, Math.round(areaW / w).toFloat())
    if (autoH && !roundY) h *= w / old
  }
  if (roundY && h > 0f && areaH > 0f) {
    val old = h
    h = areaH / maxOf(1f, Math.round(areaH / h).toFloat())
    if (autoW && !roundX) w *= h / old
  }
  return w to h
}

/** Resolve `background-size` against the positioning area, keeping the image ratio for `auto`. */
internal fun resolveBitmapSize(size: BackgroundSize?, imgW: Float, imgH: Float, areaW: Float, areaH: Float): Pair<Float, Float> {
  if (size == null) return imgW to imgH
  val ratio = if (imgH > 0f) imgW / imgH else 1f
  when (size.keyword) {
    "cover" -> {
      val scale = maxOf(areaW / imgW, areaH / imgH)
      return imgW * scale to imgH * scale
    }
    "contain" -> {
      val scale = minOf(areaW / imgW, areaH / imgH)
      return imgW * scale to imgH * scale
    }
  }
  val w = size.width?.let { it.fraction * areaW + it.px }
  val h = size.height?.let { it.fraction * areaH + it.px }
  return when {
    w != null && h != null -> w to h
    w != null -> w to w / ratio
    h != null -> h * ratio to h
    else -> imgW to imgH
  }
}

fun parseHexColor(hex: String): Int? {
  // extract a leading hex token like "#FFF", "#FFFF", "#RRGGBB" or "#RRGGBBAA"
  val match = COLOR_REGEX.find(hex.trim())
  val token = match?.value ?: return null
  val s = token.removePrefix("#")
  val len = s.length

  fun hexCharToInt(c: Char): Int = when (c) {
    in '0'..'9' -> c - '0'
    in 'a'..'f' -> c - 'a' + 10
    in 'A'..'F' -> c - 'A' + 10
    else -> -1
  }

  fun twoChar(c1: Char, c2: Char): Int {
    val hi = hexCharToInt(c1)
    val lo = hexCharToInt(c2)
    if (hi == -1 || lo == -1) return -1
    return (hi shl 4) or lo
  }

  return when (len) {
    3 -> { // RGB, alpha=255
      val r = hexCharToInt(s[0])
      val g = hexCharToInt(s[1])
      val b = hexCharToInt(s[2])
      if (r == -1 || g == -1 || b == -1) return null
      (255 shl 24) or ((r shl 4 or r) shl 16) or ((g shl 4 or g) shl 8) or (b shl 4 or b)
    }

    4 -> { // RGBA
      val r = hexCharToInt(s[0])
      val g = hexCharToInt(s[1])
      val b = hexCharToInt(s[2])
      val a = hexCharToInt(s[3])
      if (r == -1 || g == -1 || b == -1 || a == -1) return null
      ((a shl 4 or a) shl 24) or ((r shl 4 or r) shl 16) or ((g shl 4 or g) shl 8) or (b shl 4 or b)
    }

    6 -> { // RRGGBB, alpha=255
      val r = twoChar(s[0], s[1])
      val g = twoChar(s[2], s[3])
      val b = twoChar(s[4], s[5])
      if (r == -1 || g == -1 || b == -1) return null
      (255 shl 24) or (r shl 16) or (g shl 8) or b
    }

    8 -> { // RRGGBBAA
      val r = twoChar(s[0], s[1])
      val g = twoChar(s[2], s[3])
      val b = twoChar(s[4], s[5])
      val a = twoChar(s[6], s[7])
      if (r == -1 || g == -1 || b == -1 || a == -1) return null
      (a shl 24) or (r shl 16) or (g shl 8) or b
    }

    else -> null
  }
}

private fun parseColorChannel(token: String): Int? {
  val t = token.trim()

  return when {
    t.endsWith("%") -> {
      val v = t.dropLast(1).toFloatOrNull() ?: return null
      ((v.coerceIn(0f, 100f) / 100f) * 255f).toInt()
    }

    else -> {
      val v = t.toFloatOrNull() ?: return null
      v.coerceIn(0f, 255f).toInt()
    }
  }
}

private fun parseAlpha(token: String?): Int {
  if (token == null) return 255

  val t = token.trim()

  val alpha = when {
    t.endsWith("%") -> {
      val v = t.dropLast(1).toFloatOrNull() ?: return 255
      v.coerceIn(0f, 100f) / 100f
    }

    else -> {
      val v = t.toFloatOrNull() ?: return 255
      v.coerceIn(0f, 1f)
    }
  }

  return (alpha * 255f).toInt()
}

fun parseRgbColor(input: String): Int? {
  val match = RGBA_REGEX.find(input.trim()) ?: return null
  val body = match.groupValues[1]

  val (rgbPart, alphaPart) =
    if (body.contains('/')) {
      val parts = body.split('/', limit = 2)
      parts[0] to parts[1]
    } else {
      body to null
    }

  val components = rgbPart
    .trim()
    .split(COMMA_WHITESPACE_REGEX)
    .filter { it.isNotEmpty() }

  return when (components.size) {
    3 -> {
      val r = parseColorChannel(components[0]) ?: return null
      val g = parseColorChannel(components[1]) ?: return null
      val b = parseColorChannel(components[2]) ?: return null
      val a = parseAlpha(alphaPart)
      (a shl 24) or (r shl 16) or (g shl 8) or b
    }

    4 -> {
      // Legacy rgba(r, g, b, a) comma-separated format
      val r = parseColorChannel(components[0]) ?: return null
      val g = parseColorChannel(components[1]) ?: return null
      val b = parseColorChannel(components[2]) ?: return null
      val a = if (alphaPart != null) parseAlpha(alphaPart) else parseAlpha(components[3])
      (a shl 24) or (r shl 16) or (g shl 8) or b
    }

    else -> null
  }
}

fun parseColor(value: String): Int? {
  return try {
    val color = value.trim().trimEnd(';')
    COLOR_MAP[color.lowercase()]?.let { return it }
    parseHexColor(color) ?: parseRgbColor(color)
  } catch (_: Exception) {
    null
  }
}

/** One `<length>` or `<percentage>` of a background position/size, or null. */
private fun parseBackgroundLength(token: String): BackgroundOffset? {
  val t = token.trim().lowercase()
  if (t.endsWith("%")) {
    return t.dropLast(1).toFloatOrNull()?.let { BackgroundOffset(it / 100f, 0f) }
  }
  val match = lengthPercentageRegex.matchEntire(t) ?: return null
  val num = match.groupValues[1].toFloatOrNull() ?: return null
  val unit = match.groupValues.getOrNull(2)
  val px = if (unit == "dppx") num else cssPxForUnit(num, unit, null) * Mason.shared.scale
  return BackgroundOffset(0f, px)
}

private fun isHorizontalKeyword(t: String) = t == "left" || t == "right"
private fun isVerticalKeyword(t: String) = t == "top" || t == "bottom"

private fun keywordOffset(t: String): BackgroundOffset? = when (t) {
  "left", "top" -> BackgroundOffset(0f, 0f)
  "center" -> BackgroundOffset(0.5f, 0f)
  "right", "bottom" -> BackgroundOffset(1f, 0f)
  else -> null
}

/** `background-position-x`/`-y`: a keyword, a length, or `<edge> <offset>`. */
fun parseAxisPosition(parts: List<String>, horizontal: Boolean): BackgroundOffset? {
  val tokens = parts.map { it.trim().lowercase() }.filter { it.isNotEmpty() }
  if (tokens.isEmpty()) return null
  val first = tokens[0]
  val edgeOk = if (horizontal) isHorizontalKeyword(first) || first == "center" else isVerticalKeyword(first) || first == "center"
  if (tokens.size == 1) {
    return if (edgeOk) keywordOffset(first) else parseBackgroundLength(first)
  }
  if (tokens.size == 2 && edgeOk && first != "center") {
    val offset = parseBackgroundLength(tokens[1]) ?: return null
    val edge = keywordOffset(first)!!
    // `right 10px` means 10px in from the right: a negative device offset.
    return if (edge.fraction == 1f) BackgroundOffset(1f - offset.fraction, -offset.px) else offset
  }
  return null
}

/** CSS `background-position` with the 1-, 2-, 3- and 4-value syntaxes. */
fun parsePosition(parts: List<String>): BackgroundPosition? {
  val tokens = parts.map { it.trim().lowercase() }.filter { it.isNotEmpty() }
  if (tokens.isEmpty() || tokens.size > 4) return null
  when (tokens.size) {
    1 -> {
      val t = tokens[0]
      return when {
        isVerticalKeyword(t) -> BackgroundPosition(BackgroundOffset(0.5f), keywordOffset(t)!!)
        else -> BackgroundPosition(
          keywordOffset(t) ?: parseBackgroundLength(t) ?: return null,
          BackgroundOffset(0.5f)
        )
      }
    }
    2 -> {
      var a = tokens[0]
      var b = tokens[1]
      // `top left` is legal: keywords may swap axes, lengths may not.
      if (isVerticalKeyword(a) || isHorizontalKeyword(b)) {
        val tmp = a; a = b; b = tmp
      }
      val x = keywordOffset(a)?.takeIf { !isVerticalKeyword(a) } ?: parseBackgroundLength(a) ?: return null
      val y = keywordOffset(b)?.takeIf { !isHorizontalKeyword(b) } ?: parseBackgroundLength(b) ?: return null
      return BackgroundPosition(x, y)
    }
    else -> {
      // 3/4-value: edge keywords each optionally followed by an offset.
      var x: BackgroundOffset? = null
      var y: BackgroundOffset? = null
      var i = 0
      while (i < tokens.size) {
        val kw = tokens[i]
        val offset = tokens.getOrNull(i + 1)?.let { parseBackgroundLength(it) }
        val pair = if (offset != null) listOf(kw, tokens[i + 1]) else listOf(kw)
        when {
          isHorizontalKeyword(kw) || (kw == "center" && x == null && !isVerticalKeyword(tokens.getOrNull(i + 1) ?: "")) ->
            x = parseAxisPosition(pair, horizontal = true) ?: return null
          isVerticalKeyword(kw) || kw == "center" ->
            y = parseAxisPosition(pair, horizontal = false) ?: return null
          else -> return null
        }
        i += pair.size
      }
      return BackgroundPosition(x ?: BackgroundOffset(0.5f), y ?: BackgroundOffset(0.5f))
    }
  }
}

fun parseSize(value: String): BackgroundSize? {
  val s = value.trim().lowercase()
  return when (s) {
    "cover", "contain" -> BackgroundSize(keyword = s)
    "auto", "auto auto" -> BackgroundSize()
    else -> {
      val tokens = s.split(WHITESPACE_REGEX)
      if (tokens.isEmpty() || tokens.size > 2) return null
      val w = if (tokens[0] == "auto") null else parseBackgroundLength(tokens[0]) ?: return null
      val h = tokens.getOrNull(1)?.let { if (it == "auto") null else parseBackgroundLength(it) ?: return null }
      BackgroundSize(w, h)
    }
  }
}

fun splitTopLevelCommas(input: String): List<String> {
  val result = mutableListOf<String>()
  val current = StringBuilder()
  var depth = 0

  for (c in input) {
    when (c) {
      '(' -> {
        depth++
        current.append(c)
      }

      ')' -> {
        depth--
        current.append(c)
      }

      ',' -> {
        if (depth == 0) {
          result += current.toString()
          current.setLength(0)
        } else {
          current.append(c)
        }
      }

      else -> current.append(c)
    }
  }

  if (current.isNotEmpty()) {
    result += current.toString()
  }

  return result
}

