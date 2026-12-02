package org.nativescript.mason.masonkit

import java.nio.ByteBuffer
import java.nio.ByteOrder

internal class DecodedBackground(val layers: MutableList<BackgroundLayer>, val color: Int?, val colorSet: Boolean)

internal object BackgroundBufferReader {
  private val UNIT_NAMES = arrayOf("px", "%", "em", "rem", "vw", "vh", "vmin", "vmax", "dppx")

  private val INTERPOLATION = arrayOf(
    null,
    ColorInterpolation.Space.SRGB,
    ColorInterpolation.Space.SRGB_LINEAR,
    ColorInterpolation.Space.OKLAB,
    ColorInterpolation.Space.OKLCH,
    ColorInterpolation.Space.LAB,
    ColorInterpolation.Space.LCH,
    ColorInterpolation.Space.XYZ_D65,
    ColorInterpolation.Space.XYZ_D50,
    ColorInterpolation.Space.HSL,
    ColorInterpolation.Space.HWB,
    ColorInterpolation.Space.SRGB,
  )

  private val REPEAT = arrayOf(RepeatStyle.REPEAT, RepeatStyle.NO_REPEAT, RepeatStyle.SPACE, RepeatStyle.ROUND)

  private fun u8(b: ByteBuffer, at: Int) = b.get(at).toInt() and 0xFF

  private fun lengthPx(unit: Int, value: Float): Float = when (unit) {
    BackgroundBuffer.Unit.DPPX -> value
    BackgroundBuffer.Unit.PX -> value * Mason.shared.scale
    else -> cssPxForUnit(value, UNIT_NAMES.getOrNull(unit), null) * Mason.shared.scale
  }

  private fun offset(fraction: Float, unit: Int, value: Float): BackgroundOffset =
    BackgroundOffset(fraction, if (unit == BackgroundBuffer.Unit.ABSENT) 0f else lengthPx(unit, value))

  private fun length(unit: Int, value: Float): BackgroundOffset? = when (unit) {
    BackgroundBuffer.Unit.ABSENT -> null
    BackgroundBuffer.Unit.PERCENT -> BackgroundOffset(value, 0f)
    else -> BackgroundOffset(0f, lengthPx(unit, value))
  }

  fun decode(bytes: ByteArray): DecodedBackground {
    val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
    val layerCount = b.getInt(BackgroundBuffer.Header.LAYER_COUNT)
    val stopCount = b.getInt(BackgroundBuffer.Header.STOP_COUNT)
    val flags = b.getInt(BackgroundBuffer.Header.COLOR_FLAGS)
    val colorSet = flags and BackgroundBuffer.ColorFlag.SET != 0
    val color = if (colorSet && flags and BackgroundBuffer.ColorFlag.CURRENT_COLOR == 0) b.getInt(BackgroundBuffer.Header.COLOR) else null

    val layersAt = BackgroundBuffer.Header.STRIDE
    val stopsAt = layersAt + layerCount * BackgroundBuffer.Layer.STRIDE
    val urlsAt = stopsAt + stopCount * BackgroundBuffer.Stop.STRIDE
    val layers = ArrayList<BackgroundLayer>(layerCount)
    for (i in 0 until layerCount) {
      val l = layersAt + i * BackgroundBuffer.Layer.STRIDE
      if (u8(b, l + BackgroundBuffer.Layer.IMAGE_KIND) == BackgroundBuffer.ImageKind.NONE) continue
      layers.add(layer(bytes, b, l, stopsAt, urlsAt))
    }
    return DecodedBackground(layers, color, colorSet)
  }

  private fun layer(bytes: ByteArray, b: ByteBuffer, l: Int, stopsAt: Int, urlsAt: Int): BackgroundLayer {
    val kind = u8(b, l + BackgroundBuffer.Layer.IMAGE_KIND)
    val layer = BackgroundLayer()
    when (kind) {
      BackgroundBuffer.ImageKind.URL -> {
        val off = b.getInt(l + BackgroundBuffer.Layer.URL_OFFSET)
        val len = b.getInt(l + BackgroundBuffer.Layer.URL_LENGTH)
        // An empty url() is a transparent layer, like an image that fails to load.
        if (len > 0) layer.image = String(bytes, urlsAt + off, len, Charsets.UTF_8)
      }
      else -> layer.gradient = gradient(b, l, kind, stopsAt)
    }
    layer.repeat = BackgroundRepeat(REPEAT[u8(b, l + BackgroundBuffer.Layer.REPEAT_X)], REPEAT[u8(b, l + BackgroundBuffer.Layer.REPEAT_Y)])
    layer.attachment = BackgroundAttachment.entries[u8(b, l + BackgroundBuffer.Layer.ATTACHMENT)]
    layer.origin = BackgroundClip.entries[u8(b, l + BackgroundBuffer.Layer.ORIGIN)]
    layer.clip = BackgroundClip.entries.getOrElse(u8(b, l + BackgroundBuffer.Layer.CLIP)) { BackgroundClip.BORDER_BOX }
    layer.blendMode = BackgroundBlendMode.entries[u8(b, l + BackgroundBuffer.Layer.BLEND)]

    val x = offset(b.getFloat(l + BackgroundBuffer.Layer.POS_X_FRACTION), u8(b, l + BackgroundBuffer.Layer.POS_X_UNIT), b.getFloat(l + BackgroundBuffer.Layer.POS_X_OFFSET))
    val y = offset(b.getFloat(l + BackgroundBuffer.Layer.POS_Y_FRACTION), u8(b, l + BackgroundBuffer.Layer.POS_Y_UNIT), b.getFloat(l + BackgroundBuffer.Layer.POS_Y_OFFSET))
    layer.position = if (x.fraction == 0f && x.px == 0f && y.fraction == 0f && y.px == 0f) null else BackgroundPosition(x, y)

    layer.size = when (u8(b, l + BackgroundBuffer.Layer.SIZE_KIND)) {
      BackgroundBuffer.Size.COVER -> BackgroundSize(keyword = "cover")
      BackgroundBuffer.Size.CONTAIN -> BackgroundSize(keyword = "contain")
      BackgroundBuffer.Size.EXPLICIT -> BackgroundSize(
        length(u8(b, l + BackgroundBuffer.Layer.SIZE_W_UNIT), b.getFloat(l + BackgroundBuffer.Layer.SIZE_W)),
        length(u8(b, l + BackgroundBuffer.Layer.SIZE_H_UNIT), b.getFloat(l + BackgroundBuffer.Layer.SIZE_H)),
      )
      else -> null
    }
    return layer
  }

  /** Mask layers; a `none` layer has no source. */
  fun decodeMask(bytes: ByteArray): List<MaskLayer> {
    val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
    val layerCount = b.getInt(BackgroundBuffer.Header.LAYER_COUNT)
    val stopCount = b.getInt(BackgroundBuffer.Header.STOP_COUNT)
    val layersAt = BackgroundBuffer.Header.STRIDE
    val stopsAt = layersAt + layerCount * BackgroundBuffer.Layer.STRIDE
    val urlsAt = stopsAt + stopCount * BackgroundBuffer.Stop.STRIDE
    return List(layerCount) { i ->
      val l = layersAt + i * BackgroundBuffer.Layer.STRIDE
      val none = u8(b, l + BackgroundBuffer.Layer.IMAGE_KIND) == BackgroundBuffer.ImageKind.NONE
      MaskLayer(
        if (none) null else layer(bytes, b, l, stopsAt, urlsAt),
        when (u8(b, l + BackgroundBuffer.Layer.CLIP)) {
          BackgroundBuffer.BgBox.PADDING_BOX -> MaskClip.PADDING_BOX
          BackgroundBuffer.BgBox.CONTENT_BOX -> MaskClip.CONTENT_BOX
          BackgroundBuffer.BgBox.NO_CLIP -> MaskClip.NO_CLIP
          else -> MaskClip.BORDER_BOX
        },
        MaskMode.entries[u8(b, l + BackgroundBuffer.Layer.MASK_MODE)],
        MaskComposite.entries[u8(b, l + BackgroundBuffer.Layer.COMPOSITE)],
      )
    }
  }

  private fun gradient(b: ByteBuffer, l: Int, kind: Int, stopsAt: Int): Gradient {
    val type = when (kind) {
      BackgroundBuffer.ImageKind.RADIAL -> "radial"
      BackgroundBuffer.ImageKind.CONIC -> "conic"
      else -> "linear"
    }
    val interpolation = INTERPOLATION.getOrNull(u8(b, l + BackgroundBuffer.Layer.INTERPOLATION))?.let {
      ColorInterpolation(it, ColorInterpolation.HueMethod.entries[u8(b, l + BackgroundBuffer.Layer.HUE)])
    }
    val corner = u8(b, l + BackgroundBuffer.Layer.DIRECTION) == BackgroundBuffer.Direction.CORNER
    val lengths = u8(b, l + BackgroundBuffer.Layer.RADIAL_SIZE) == BackgroundBuffer.RadialSize.LENGTHS
    val first = b.getInt(l + BackgroundBuffer.Layer.STOP_START)
    val count = b.getInt(l + BackgroundBuffer.Layer.STOP_COUNT)
    val stops = ArrayList<GradientStop>(count)
    for (k in 0 until count) {
      val s = stopsAt + (first + k) * BackgroundBuffer.Stop.STRIDE
      val unit = u8(b, s + BackgroundBuffer.Stop.POSITION_UNIT)
      val flags = u8(b, s + BackgroundBuffer.Stop.FLAGS)
      stops.add(
        GradientStop(
          color = b.getInt(s + BackgroundBuffer.Stop.ARGB),
          position = length(unit, b.getFloat(s + BackgroundBuffer.Stop.POSITION)),
          hint = flags and BackgroundBuffer.StopFlag.HINT != 0,
          currentColor = flags and BackgroundBuffer.StopFlag.CURRENT_COLOR != 0,
        )
      )
    }
    return Gradient(
      type = type,
      repeating = u8(b, l + BackgroundBuffer.Layer.REPEATING) != 0,
      interpolation = interpolation,
      angle = b.getFloat(l + BackgroundBuffer.Layer.ANGLE),
      cornerX = if (corner) b.get(l + BackgroundBuffer.Layer.CORNER_X).toInt() else 0,
      cornerY = if (corner) b.get(l + BackgroundBuffer.Layer.CORNER_Y).toInt() else 0,
      circle = u8(b, l + BackgroundBuffer.Layer.SHAPE) == BackgroundBuffer.Shape.CIRCLE,
      radialSize = u8(b, l + BackgroundBuffer.Layer.RADIAL_SIZE),
      radiusX = if (lengths) length(u8(b, l + BackgroundBuffer.Layer.RADIUS_X_UNIT), b.getFloat(l + BackgroundBuffer.Layer.RADIUS_X)) else null,
      radiusY = if (lengths) length(u8(b, l + BackgroundBuffer.Layer.RADIUS_Y_UNIT), b.getFloat(l + BackgroundBuffer.Layer.RADIUS_Y)) else null,
      center = BackgroundPosition(
        offset(b.getFloat(l + BackgroundBuffer.Layer.CENTER_X_FRACTION), u8(b, l + BackgroundBuffer.Layer.CENTER_X_UNIT), b.getFloat(l + BackgroundBuffer.Layer.CENTER_X_OFFSET)),
        offset(b.getFloat(l + BackgroundBuffer.Layer.CENTER_Y_FRACTION), u8(b, l + BackgroundBuffer.Layer.CENTER_Y_UNIT), b.getFloat(l + BackgroundBuffer.Layer.CENTER_Y_OFFSET)),
      ),
      stops = stops,
    )
  }
}
