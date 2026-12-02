//
//  SvgParser.swift
//  Mason
//
//  The SVG document model Background.swift draws; mason-core parses documents into it.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif
import CoreGraphics

/// One absolute path segment. Arcs, H/V, S and T are already normalised away.
enum SvgPathCommand: Equatable {
  case move(CGFloat, CGFloat)
  case line(CGFloat, CGFloat)
  case cubic(CGFloat, CGFloat, CGFloat, CGFloat, CGFloat, CGFloat)
  case quad(CGFloat, CGFloat, CGFloat, CGFloat)
  case close

  var endPoint: CGPoint? {
    switch self {
    case let .move(x, y), let .line(x, y): return CGPoint(x: x, y: y)
    case let .cubic(_, _, _, _, x, y): return CGPoint(x: x, y: y)
    case let .quad(_, _, x, y): return CGPoint(x: x, y: y)
    case .close: return nil
    }
  }
}

enum SvgPaint: Equatable {
  case none
  /// The element's CSS `color`, supplied when rendering.
  case currentColor
  /// 0xAARRGGBB
  case color(UInt32)
  /// A gradient in the shape's own user space.
  case gradient(SvgGradient)
  /// A `<pattern>` tile in the shape's own user space.
  case pattern(SvgPattern)
}

enum SvgSpread { case pad, reflect, `repeat` }

/// `offset` in 0...1; `argb` includes stop-opacity. With `currentColor` only its alpha is used.
struct SvgGradientStop: Equatable {
  var offset: CGFloat
  var argb: UInt32
  var currentColor = false
}

struct SvgGradient: Equatable {
  var radial: Bool
  /// Linear: the gradient vector.
  var x1: CGFloat, y1: CGFloat, x2: CGFloat, y2: CGFloat
  /// Radial: the end circle and the focal point.
  var cx: CGFloat, cy: CGFloat, r: CGFloat, fx: CGFloat, fy: CGFloat
  var stops: [SvgGradientStop]
  var spread: SvgSpread
  /// Gradient space to the shape's user space (bounding-box units and gradientTransform).
  var transform: CGAffineTransform
}

/// A `<pattern>` resolved for one shape: `ops` draw one `width` x `height` tile, and `transform` maps
/// tile space (origin at a tile corner) to the shape's user space.
final class SvgPattern: Equatable {
  let width: CGFloat
  let height: CGFloat
  let transform: CGAffineTransform
  let ops: [SvgOp]

  init(width: CGFloat, height: CGFloat, transform: CGAffineTransform, ops: [SvgOp]) {
    self.width = width
    self.height = height
    self.transform = transform
    self.ops = ops
  }

  static func == (a: SvgPattern, b: SvgPattern) -> Bool { a === b }
}

/// A `<mask>` resolved for one element: `ops` (root user space) inside `region`, read as luminance
/// or alpha.
final class SvgMask {
  let ops: [SvgOp]
  let region: SvgClip
  let luminance: Bool

  init(ops: [SvgOp], region: SvgClip, luminance: Bool) {
    self.ops = ops
    self.region = region
    self.luminance = luminance
  }
}

/// One clip shape, with the transform to root user space.
struct SvgClipPath {
  var commands: [SvgPathCommand]
  var transform: CGAffineTransform
  var evenOdd: Bool
}

/// A clip region: the union of its paths.
final class SvgClip {
  let paths: [SvgClipPath]
  init(_ paths: [SvgClipPath]) { self.paths = paths }
}

/// An `<image>`; nil `width`/`height` means the image's own size.
struct SvgImage {
  var href: String
  var x: CGFloat, y: CGFloat
  var width: CGFloat?, height: CGFloat?
  var alignX: Int?, alignY: Int?
  var slice: Bool
  var transform: CGAffineTransform
  var opacity: CGFloat
}

enum SvgLineCap { case butt, round, square }
enum SvgLineJoin { case miter, round, bevel }

/// A paintable shape in the root's user space (`transform` maps it there).
struct SvgShape {
  var commands: [SvgPathCommand]
  var transform: CGAffineTransform
  var fill: SvgPaint
  var fillOpacity: CGFloat
  var evenOdd: Bool
  var stroke: SvgPaint
  var strokeOpacity: CGFloat
  var strokeWidth: CGFloat
  var lineCap: SvgLineCap
  var lineJoin: SvgLineJoin
  var miterLimit: CGFloat
  var dashArray: [CGFloat]?
  var dashOffset: CGFloat

  var hasFill: Bool { fill != .none && fillOpacity > 0 }
  var hasStroke: Bool { stroke != .none && strokeOpacity > 0 && strokeWidth > 0 }
}

enum SvgOp {
  case shape(SvgShape)
  /// Children until the matching `endGroup` composite as one layer at this opacity.
  case beginGroup(CGFloat)
  case endGroup
  /// Children until the matching `endClip` are clipped to the clip.
  case beginClip(SvgClip)
  case endClip
  case image(SvgImage)
  /// `content` drawn through the mask.
  case masked(SvgMask, [SvgOp])
}

final class SvgDocument {
  /// Intrinsic size in CSS px.
  let width: CGFloat
  let height: CGFloat
  let viewBox: CGRect?
  /// nil = `none`, else xMin/xMid/xMax (and y) as -1/0/1.
  let alignX: Int?
  let alignY: Int?
  let slice: Bool
  let ops: [SvgOp]
  /// Some paint still needs the element's CSS `color`.
  let usesCurrentColor: Bool

  init(width: CGFloat, height: CGFloat, viewBox: CGRect?, alignX: Int?, alignY: Int?, slice: Bool, ops: [SvgOp], usesCurrentColor: Bool) {
    self.width = width
    self.height = height
    self.viewBox = viewBox
    self.alignX = alignX
    self.alignY = alignY
    self.slice = slice
    self.ops = ops
    self.usesCurrentColor = usesCurrentColor
  }

  var shapes: [SvgShape] {
    ops.compactMap { if case let .shape(s) = $0 { return s } else { return nil } }
  }

  /// The affine that maps root user space onto an `outW` x `outH` viewport.
  func viewportTransform(_ outW: CGFloat, _ outH: CGFloat) -> CGAffineTransform {
    guard let vb = viewBox else {
      return CGAffineTransform(a: outW / width, b: 0, c: 0, d: outH / height, tx: 0, ty: 0)
    }
    return svgViewBoxTransform(vb, alignX, alignY, slice, outW, outH)
  }
}

/// Maps viewBox `vb` onto an `outW` x `outH` viewport per preserveAspectRatio.
func svgViewBoxTransform(_ vb: CGRect, _ alignX: Int?, _ alignY: Int?, _ slice: Bool, _ outW: CGFloat, _ outH: CGFloat) -> CGAffineTransform {
  let sx = outW / vb.width
  let sy = outH / vb.height
  guard let ax = alignX, let ay = alignY else {
    return CGAffineTransform(a: sx, b: 0, c: 0, d: sy, tx: 0 - vb.minX * sx, ty: 0 - vb.minY * sy)
  }
  let s = slice ? max(sx, sy) : min(sx, sy)
  let tx = 0 - vb.minX * s + (outW - vb.width * s) * CGFloat(ax + 1) / 2
  let ty = 0 - vb.minY * s + (outH - vb.height * s) * CGFloat(ay + 1) / 2
  return CGAffineTransform(a: s, b: 0, c: 0, d: s, tx: tx, ty: ty)
}

/// Parses an SVG document with mason-core; nil when it isn't a usable SVG.
func parseSvgDocument(_ svg: String) -> SvgDocument? { parseSvgDocumentInCore(svg) }

/// Percent-decode a data URI payload; malformed escapes stay as written and `+` stays `+`.
func percentDecodeBytes(_ payload: String) -> Data {
  let s = Array(payload.utf8)
  var out = Data(capacity: s.count)
  var i = 0
  func hex(_ c: UInt8) -> UInt8? {
    switch c {
    case 48...57: return c - 48
    case 65...70: return c - 55
    case 97...102: return c - 87
    default: return nil
    }
  }
  while i < s.count {
    if s[i] == UInt8(ascii: "%"), i + 2 < s.count, let hi = hex(s[i + 1]), let lo = hex(s[i + 2]) {
      out.append(hi << 4 | lo)
      i += 3
      continue
    }
    out.append(s[i])
    i += 1
  }
  return out
}

func decodeSvgDataPayload(_ payload: String) -> String {
  guard payload.contains("%") else { return payload }
  return String(decoding: percentDecodeBytes(payload), as: UTF8.self)
}
