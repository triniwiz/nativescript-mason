#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif
import CoreGraphics

struct DecodedBackground {
  var layers: [BackgroundLayer]
  var color: UIColor?
  var colorSet: Bool
}

enum BackgroundBufferReader {
  private static let unitNames = ["px", "%", "em", "rem", "vw", "vh", "vmin", "vmax", "dppx"]
  private static let interpolation: [ColorInterpolation.Space?] = [
    nil, .srgb, .srgbLinear, .oklab, .oklch, .lab, .lch, .xyzD65, .xyzD50, .hsl, .hwb, .srgb,
  ]
  private static let hue: [ColorInterpolation.HueMethod] = [.shorter, .longer, .increasing, .decreasing]
  private static let repeats: [RepeatStyle] = [.repeat, .noRepeat, .space, .round]
  private static let boxes: [BackgroundClip] = [.borderBox, .paddingBox, .contentBox, .text]
  private static let attachments: [BackgroundAttachment] = [.scroll, .fixed, .local]
  private static let blends: [BackgroundBlendMode] = [
    .normal, .multiply, .screen, .overlay, .darken, .lighten, .colorDodge, .colorBurn,
    .hardLight, .softLight, .difference, .exclusion, .hue, .saturation, .color, .luminosity,
  ]

  static func take(_ buffer: UnsafeMutablePointer<CMasonBuffer>?) -> Data? {
    guard let buffer = buffer else { return nil }
    defer { mason_background_buffer_release(buffer) }
    let b = buffer.pointee
    guard let data = b.data, b.size > 0 else { return Data() }
    return Data(bytes: data, count: Int(b.size))
  }

  private static func lengthPx(_ unit: UInt8, _ value: Float) -> CGFloat {
    let scale = NSCMason.scale
    switch unit {
    case BackgroundBuffer.Unit.DPPX: return CGFloat(value)
    case BackgroundBuffer.Unit.PX: return CGFloat(value * scale)
    default:
      let name = Int(unit) < unitNames.count ? unitNames[Int(unit)] : nil
      return CGFloat(cssPxForUnit(value, name, nil) * scale)
    }
  }

  private static func offset(_ fraction: Float, _ unit: UInt8, _ value: Float) -> BackgroundOffset {
    BackgroundOffset(fraction: CGFloat(fraction), px: unit == BackgroundBuffer.Unit.ABSENT ? 0 : lengthPx(unit, value))
  }

  private static func length(_ unit: UInt8, _ value: Float) -> BackgroundOffset? {
    switch unit {
    case BackgroundBuffer.Unit.ABSENT: return nil
    case BackgroundBuffer.Unit.PERCENT: return BackgroundOffset(fraction: CGFloat(value), px: 0)
    default: return BackgroundOffset(fraction: 0, px: lengthPx(unit, value))
    }
  }

  private struct RawLayer {
    let paint: BackgroundLayer
    let isNone: Bool
    let clip: UInt8
    let mode: UInt8
    let composite: UInt8
  }

  static func decode(_ data: Data) -> DecodedBackground {
    let (layers, color, colorSet) = decodeRaw(data)
    return DecodedBackground(layers: layers.filter { !$0.isNone }.map { $0.paint }, color: color, colorSet: colorSet)
  }

  /// Mask layers; a `none` layer keeps its slot and geometry with no image.
  static func decodeMask(_ data: Data) -> [MaskLayer] {
    decodeRaw(data).0.map { raw in
      let layer = MaskLayer(paint: raw.paint, isNone: raw.isNone)
      switch raw.clip {
      case BackgroundBuffer.BgBox.PADDING_BOX: layer.clip = .paddingBox
      case BackgroundBuffer.BgBox.CONTENT_BOX: layer.clip = .contentBox
      case BackgroundBuffer.BgBox.NO_CLIP: layer.clip = .noClip
      default: layer.clip = .borderBox
      }
      layer.mode = [MaskMode.matchSource, .alpha, .luminance][Int(min(raw.mode, 2))]
      layer.composite = [MaskComposite.add, .subtract, .intersect, .exclude][Int(min(raw.composite, 3))]
      return layer
    }
  }

  private static func decodeRaw(_ data: Data) -> ([RawLayer], UIColor?, Bool) {
    data.withUnsafeBytes { raw -> ([RawLayer], UIColor?, Bool) in
      guard raw.count >= BackgroundBuffer.Header.STRIDE else { return ([], nil, false) }
      func u8(_ at: Int) -> UInt8 { raw.load(fromByteOffset: at, as: UInt8.self) }
      func i8(_ at: Int) -> Int { Int(raw.load(fromByteOffset: at, as: Int8.self)) }
      func u32(_ at: Int) -> UInt32 { UInt32(littleEndian: raw.loadUnaligned(fromByteOffset: at, as: UInt32.self)) }
      func f32(_ at: Int) -> Float { Float(bitPattern: u32(at)) }

      let layerCount = Int(u32(BackgroundBuffer.Header.LAYER_COUNT))
      let stopCount = Int(u32(BackgroundBuffer.Header.STOP_COUNT))
      let flags = u32(BackgroundBuffer.Header.COLOR_FLAGS)
      let colorSet = flags & UInt32(BackgroundBuffer.ColorFlag.SET) != 0
      let color = colorSet && flags & UInt32(BackgroundBuffer.ColorFlag.CURRENT_COLOR) == 0
        ? UIColor.colorFromARGB(u32(BackgroundBuffer.Header.COLOR)) : nil

      let layersAt = BackgroundBuffer.Header.STRIDE
      let stopsAt = layersAt + layerCount * BackgroundBuffer.Layer.STRIDE
      let urlsAt = stopsAt + stopCount * BackgroundBuffer.Stop.STRIDE
      var layers: [RawLayer] = []
      for i in 0..<layerCount {
        let l = layersAt + i * BackgroundBuffer.Layer.STRIDE
        let kind = u8(l + BackgroundBuffer.Layer.IMAGE_KIND)
        let clip = u8(l + BackgroundBuffer.Layer.CLIP)
        let mode = u8(l + BackgroundBuffer.Layer.MASK_MODE)
        let composite = u8(l + BackgroundBuffer.Layer.COMPOSITE)
        let layer = BackgroundLayer()
        if kind == BackgroundBuffer.ImageKind.NONE {
          // Keeps its slot and geometry in the longhand lists.
        } else if kind == BackgroundBuffer.ImageKind.URL {
          let off = Int(u32(l + BackgroundBuffer.Layer.URL_OFFSET))
          let len = Int(u32(l + BackgroundBuffer.Layer.URL_LENGTH))
          // An empty url() is a transparent layer, like an image that fails to load.
          if len > 0 { layer.image = String(decoding: UnsafeRawBufferPointer(rebasing: raw[(urlsAt + off)..<(urlsAt + off + len)]), as: UTF8.self) }
        } else {
          var stops: [GradientStop] = []
          let first = Int(u32(l + BackgroundBuffer.Layer.STOP_START))
          let count = Int(u32(l + BackgroundBuffer.Layer.STOP_COUNT))
          for k in 0..<count {
            let s = stopsAt + (first + k) * BackgroundBuffer.Stop.STRIDE
            let stopFlags = u8(s + BackgroundBuffer.Stop.FLAGS)
            stops.append(GradientStop(
              color: u32(s + BackgroundBuffer.Stop.ARGB),
              position: length(u8(s + BackgroundBuffer.Stop.POSITION_UNIT), f32(s + BackgroundBuffer.Stop.POSITION)),
              hint: stopFlags & BackgroundBuffer.StopFlag.HINT != 0,
              currentColor: stopFlags & BackgroundBuffer.StopFlag.CURRENT_COLOR != 0
            ))
          }
          let corner = u8(l + BackgroundBuffer.Layer.DIRECTION) == BackgroundBuffer.Direction.CORNER
          let lengths = u8(l + BackgroundBuffer.Layer.RADIAL_SIZE) == BackgroundBuffer.RadialSize.LENGTHS
          let space = Int(u8(l + BackgroundBuffer.Layer.INTERPOLATION))
          layer.gradient = Gradient(
            type: kind == BackgroundBuffer.ImageKind.RADIAL ? "radial" : kind == BackgroundBuffer.ImageKind.CONIC ? "conic" : "linear",
            repeating: u8(l + BackgroundBuffer.Layer.REPEATING) != 0,
            interpolation: (space < interpolation.count ? interpolation[space] : nil).map {
              ColorInterpolation(space: $0, hue: hue[Int(u8(l + BackgroundBuffer.Layer.HUE))])
            },
            angle: CGFloat(f32(l + BackgroundBuffer.Layer.ANGLE)),
            cornerX: corner ? i8(l + BackgroundBuffer.Layer.CORNER_X) : 0,
            cornerY: corner ? i8(l + BackgroundBuffer.Layer.CORNER_Y) : 0,
            circle: u8(l + BackgroundBuffer.Layer.SHAPE) == BackgroundBuffer.Shape.CIRCLE,
            radialSize: u8(l + BackgroundBuffer.Layer.RADIAL_SIZE),
            radiusX: lengths ? length(u8(l + BackgroundBuffer.Layer.RADIUS_X_UNIT), f32(l + BackgroundBuffer.Layer.RADIUS_X)) : nil,
            radiusY: lengths ? length(u8(l + BackgroundBuffer.Layer.RADIUS_Y_UNIT), f32(l + BackgroundBuffer.Layer.RADIUS_Y)) : nil,
            center: BackgroundPosition(
              x: offset(f32(l + BackgroundBuffer.Layer.CENTER_X_FRACTION), u8(l + BackgroundBuffer.Layer.CENTER_X_UNIT), f32(l + BackgroundBuffer.Layer.CENTER_X_OFFSET)),
              y: offset(f32(l + BackgroundBuffer.Layer.CENTER_Y_FRACTION), u8(l + BackgroundBuffer.Layer.CENTER_Y_UNIT), f32(l + BackgroundBuffer.Layer.CENTER_Y_OFFSET))
            ),
            stops: stops
          )
        }
        layer.repeatType = BackgroundRepeat(x: repeats[Int(u8(l + BackgroundBuffer.Layer.REPEAT_X))], y: repeats[Int(u8(l + BackgroundBuffer.Layer.REPEAT_Y))])
        layer.attachment = attachments[Int(u8(l + BackgroundBuffer.Layer.ATTACHMENT))]
        layer.origin = boxes[Int(u8(l + BackgroundBuffer.Layer.ORIGIN))]
        layer.clip = Int(clip) < boxes.count ? boxes[Int(clip)] : .borderBox
        if layer.clip == .text { Background.textClipsInUse = true }
        layer.blendMode = blends[Int(u8(l + BackgroundBuffer.Layer.BLEND))]

        let x = offset(f32(l + BackgroundBuffer.Layer.POS_X_FRACTION), u8(l + BackgroundBuffer.Layer.POS_X_UNIT), f32(l + BackgroundBuffer.Layer.POS_X_OFFSET))
        let y = offset(f32(l + BackgroundBuffer.Layer.POS_Y_FRACTION), u8(l + BackgroundBuffer.Layer.POS_Y_UNIT), f32(l + BackgroundBuffer.Layer.POS_Y_OFFSET))
        layer.position = x == BackgroundOffset() && y == BackgroundOffset() ? nil : BackgroundPosition(x: x, y: y)

        switch u8(l + BackgroundBuffer.Layer.SIZE_KIND) {
        case BackgroundBuffer.Size.COVER: layer.size = BackgroundSize(keyword: "cover")
        case BackgroundBuffer.Size.CONTAIN: layer.size = BackgroundSize(keyword: "contain")
        case BackgroundBuffer.Size.EXPLICIT:
          layer.size = BackgroundSize(
            width: length(u8(l + BackgroundBuffer.Layer.SIZE_W_UNIT), f32(l + BackgroundBuffer.Layer.SIZE_W)),
            height: length(u8(l + BackgroundBuffer.Layer.SIZE_H_UNIT), f32(l + BackgroundBuffer.Layer.SIZE_H))
          )
        default: layer.size = nil
        }
        layers.append(RawLayer(paint: layer, isNone: kind == BackgroundBuffer.ImageKind.NONE, clip: clip, mode: mode, composite: composite))
      }
      return (layers, color, colorSet)
    }
  }

  /// One `<image>` (masks, border-image) as a layer with initial values, or nil when invalid.
  static func parseImage(_ css: String) -> BackgroundLayer? {
    guard let data = take(mason_css_parse_images(css)) else { return nil }
    return decode(data).layers.first
  }
}
