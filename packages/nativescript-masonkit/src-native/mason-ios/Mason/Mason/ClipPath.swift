//
//  ClipPath.swift
//  Mason
//
//  CSS `clip-path` with the CSS Shapes 1 basic shapes. Resolved against the element's boxes at
//  layout and folded into the mask Mask.swift owns, so it composes with the other mask parts.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif
import CoreGraphics

// MARK: - CSS value helpers

/// Splits a CSS value on top-level whitespace; each character in `separators` (`,` or `/`)
/// becomes a token of its own. Parenthesised groups and quoted strings stay whole.
func splitCssValue(_ input: String, separators: Set<Character> = []) -> [String] {
  var tokens: [String] = []
  var current = ""
  var depth = 0
  var quote: Character? = nil
  func flush() {
    let t = current.trimmingCharacters(in: .whitespacesAndNewlines)
    if !t.isEmpty { tokens.append(t) }
    current = ""
  }
  for ch in input {
    if let q = quote {
      current.append(ch)
      if ch == q { quote = nil }
      continue
    }
    switch ch {
    case "\"", "'":
      quote = ch
      current.append(ch)
    case "(":
      depth += 1
      current.append(ch)
    case ")":
      depth = max(0, depth - 1)
      current.append(ch)
    default:
      if depth == 0 && (ch.isWhitespace || separators.contains(ch)) {
        flush()
        if separators.contains(ch) { tokens.append(String(ch)) }
      } else {
        current.append(ch)
      }
    }
  }
  flush()
  return tokens
}

/// Top-level comma-separated groups of a function's arguments (quotes and parentheses kept whole).
func splitCssCommaList(_ input: String) -> [String] {
  var groups: [String] = []
  var current: [String] = []
  for token in splitCssValue(input, separators: [","]) {
    if token == "," {
      groups.append(current.joined(separator: " "))
      current = []
    } else {
      current.append(token)
    }
  }
  groups.append(current.joined(separator: " "))
  return groups
}

/// `name(args)` -> lowercased name and the raw arguments; nil for anything else.
func cssFunction(_ token: String) -> (name: String, args: String)? {
  guard token.hasSuffix(")"), let open = token.firstIndex(of: "("), open > token.startIndex else { return nil }
  let name = token[..<open].trimmingCharacters(in: .whitespaces).lowercased()
  let args = token[token.index(after: open)..<token.index(before: token.endIndex)]
  return (name, String(args))
}

/// A finite plain number (no unit).
func cssNumber(_ token: String) -> CGFloat? {
  guard let v = Double(token), v.isFinite else { return nil }
  return CGFloat(v)
}

/// A `<length-percentage>` in points (CSS px) or a fraction.
enum CssLength: Equatable {
  case points(CGFloat)
  /// 0.5 = 50%.
  case percent(CGFloat)

  func resolve(_ basis: CGFloat) -> CGFloat {
    switch self {
    case .points(let p): return p
    case .percent(let f): return f * basis
    }
  }

  var isNegative: Bool {
    switch self {
    case .points(let p): return p < 0
    case .percent(let f): return f < 0
    }
  }

  /// As a border-radius length (`.Points` holds device px there).
  var mason: MasonLengthPercentage {
    switch self {
    case .points(let p): return .Points(Float(p) * NSCMason.scale)
    case .percent(let f): return .Percent(Float(f))
    }
  }

  /// `em` is the element's font size; other units go through the shared length scanner.
  static func parse(_ token: String, em: CGFloat) -> CssLength? {
    let t = token.lowercased()
    if t.hasSuffix("%") {
      guard let v = cssNumber(String(t.dropLast())) else { return nil }
      return .percent(v / 100)
    }
    if t.hasSuffix("em") && !t.hasSuffix("rem") {
      guard let v = cssNumber(String(t.dropLast(2))) else { return nil }
      return .points(v * em)
    }
    guard let lp = parseLengthPercentage(t) else { return nil }
    switch lp {
    case .Points(let p): return .points(CGFloat(p) / CGFloat(NSCMason.scale))
    case .Percent(let f): return .percent(CGFloat(f))
    case .Zero: return .points(0)
    }
  }
}

/// TRBL / corner expansion of 1-4 values, as margin and border-radius do it.
func expandCssBox<T>(_ values: [T]) -> [T]? {
  switch values.count {
  case 1: return [values[0], values[0], values[0], values[0]]
  case 2: return [values[0], values[1], values[0], values[1]]
  case 3: return [values[0], values[1], values[2], values[1]]
  case 4: return values
  default: return nil
  }
}

// MARK: - Model

/// The reference box. HTML elements have no SVG boxes; CSS maps `fill-box`, `stroke-box` and
/// `view-box` to `border-box` for them.
enum ClipBox: Equatable {
  case borderBox
  case paddingBox
  case contentBox
  case marginBox
}

enum ClipRadius: Equatable {
  case closestSide
  case farthestSide
  case closestCorner
  case farthestCorner
  case length(CssLength)
}

struct ClipCorner: Equatable {
  var x: CssLength
  var y: CssLength
}

struct ClipPoint: Equatable {
  var x: CssLength
  var y: CssLength
}

enum ClipShape: Equatable {
  /// Insets from the reference box edges, top/right/bottom/left.
  case inset([CssLength], radii: [ClipCorner]?)
  /// Edge positions from the box's top and left edges; nil is `auto`.
  case rect([CssLength?], radii: [ClipCorner]?)
  case xywh(x: CssLength, y: CssLength, width: CssLength, height: CssLength, radii: [ClipCorner]?)
  case circle(ClipRadius, at: BackgroundPosition?)
  case ellipse(ClipRadius, ClipRadius, at: BackgroundPosition?)
  case polygon(evenOdd: Bool, points: [ClipPoint])
  case path(evenOdd: Bool, commands: [SvgPathCommand])

  var evenOdd: Bool {
    switch self {
    case .polygon(let e, _), .path(let e, _): return e
    default: return false
    }
  }
}

/// The element's boxes in its own coordinates (the border box starts at the origin).
struct ClipReferenceBoxes {
  var border: CGRect
  var borderWidths: UIEdgeInsets = .zero
  var padding: UIEdgeInsets = .zero
  var margin: UIEdgeInsets = .zero

  func rect(_ box: ClipBox) -> CGRect {
    switch box {
    case .borderBox: return border
    case .paddingBox: return border.inset(by: borderWidths)
    case .contentBox: return border.inset(by: borderWidths).inset(by: padding)
    case .marginBox:
      return border.inset(by: UIEdgeInsets(top: -margin.top, left: -margin.left, bottom: -margin.bottom, right: -margin.right))
    }
  }
}

/// A parsed `clip-path`: a basic shape, a reference box, or both. `none`, `url()` and invalid
/// values parse to nil (an SVG `<clipPath>` reference has nothing to point at here, and CSS
/// ignores a reference that does not resolve).
struct ClipPathValue: Equatable {
  var shape: ClipShape?
  var box: ClipBox = .borderBox

  var evenOdd: Bool { shape?.evenOdd ?? false }

  static func parse(_ value: String, em: CGFloat = 16) -> ClipPathValue? {
    guard let data = BackgroundBufferReader.take(mason_css_parse_clip_path(value)) else { return nil }
    return ClipPathBufferReader.decode(data, em: em)
  }

  /// The clip path in the element's coordinates. `renderer` supplies the element's border radii
  /// (a box alone clips to that box's rounded shape) and the rounded-rect builder.
  func path(_ boxes: ClipReferenceBoxes, renderer: CSSBorderRenderer) -> CGPath {
    let ref = boxes.rect(box)
    guard let shape = shape else { return boxPath(boxes, renderer: renderer) }
    switch shape {
    case let .inset(v, radii):
      var top = v[0].resolve(ref.height), bottom = v[2].resolve(ref.height)
      var left = v[3].resolve(ref.width), right = v[1].resolve(ref.width)
      // Insets that overlap are reduced in proportion until they meet.
      if top + bottom > ref.height, top + bottom > 0 {
        let f = ref.height / (top + bottom)
        top *= f
        bottom *= f
      }
      if left + right > ref.width, left + right > 0 {
        let f = ref.width / (left + right)
        left *= f
        right *= f
      }
      let r = CGRect(x: ref.minX + left, y: ref.minY + top, width: ref.width - left - right, height: ref.height - top - bottom)
      return ClipPathValue.roundedRect(r, radii, renderer)
    case let .rect(edges, radii):
      let top = edges[0]?.resolve(ref.height) ?? 0
      let left = edges[3]?.resolve(ref.width) ?? 0
      // The right and bottom edges never cross the left and top ones.
      let right = max(edges[1]?.resolve(ref.width) ?? ref.width, left)
      let bottom = max(edges[2]?.resolve(ref.height) ?? ref.height, top)
      let r = CGRect(x: ref.minX + left, y: ref.minY + top, width: right - left, height: bottom - top)
      return ClipPathValue.roundedRect(r, radii, renderer)
    case let .xywh(x, y, w, h, radii):
      let r = CGRect(x: ref.minX + x.resolve(ref.width), y: ref.minY + y.resolve(ref.height),
                     width: w.resolve(ref.width), height: h.resolve(ref.height))
      return ClipPathValue.roundedRect(r, radii, renderer)
    case let .circle(radius, at):
      let c = ClipPathValue.center(at, ref)
      let dx = [abs(c.x - ref.minX), abs(ref.maxX - c.x)]
      let dy = [abs(c.y - ref.minY), abs(ref.maxY - c.y)]
      let r: CGFloat
      let corners = dx.flatMap { x in dy.map { y in (x * x + y * y).squareRoot() } }
      switch radius {
      case .closestSide: r = min(dx.min()!, dy.min()!)
      case .farthestSide: r = max(dx.max()!, dy.max()!)
      case .closestCorner: r = corners.min()!
      case .farthestCorner: r = corners.max()!
      // A percentage is of the box's normalized diagonal.
      case .length(let l): r = l.resolve((ref.width * ref.width + ref.height * ref.height).squareRoot() / 2.0.squareRoot())
      }
      return CGPath(ellipseIn: CGRect(x: c.x - r, y: c.y - r, width: 2 * r, height: 2 * r), transform: nil)
    case let .ellipse(rxValue, ryValue, at):
      let c = ClipPathValue.center(at, ref)
      func radius(_ value: ClipRadius, _ near: CGFloat, _ far: CGFloat, _ basis: CGFloat) -> CGFloat {
        switch value {
        case .closestSide: return min(near, far)
        case .farthestSide: return max(near, far)
        // Corner keywords keep the box's aspect ratio (CSS Shapes 2).
        case .closestCorner: return min(near, far) * 2.0.squareRoot()
        case .farthestCorner: return max(near, far) * 2.0.squareRoot()
        case .length(let l): return l.resolve(basis)
        }
      }
      let rx = radius(rxValue, abs(c.x - ref.minX), abs(ref.maxX - c.x), ref.width)
      let ry = radius(ryValue, abs(c.y - ref.minY), abs(ref.maxY - c.y), ref.height)
      return CGPath(ellipseIn: CGRect(x: c.x - rx, y: c.y - ry, width: 2 * rx, height: 2 * ry), transform: nil)
    case let .polygon(_, points):
      let path = CGMutablePath()
      path.addLines(between: points.map { CGPoint(x: ref.minX + $0.x.resolve(ref.width), y: ref.minY + $0.y.resolve(ref.height)) })
      path.closeSubpath()
      return path
    case let .path(_, commands):
      // Path data is in CSS px from the reference box's origin.
      var t = CGAffineTransform(translationX: ref.minX, y: ref.minY)
      return svgCGPath(commands).copy(using: &t) ?? CGMutablePath()
    }
  }

  /// The reference box on its own: its rounded shape (inner radii for padding/content).
  private func boxPath(_ boxes: ClipReferenceBoxes, renderer: CSSBorderRenderer) -> CGPath {
    let ref = boxes.rect(box)
    guard ref.width > 0, ref.height > 0 else { return CGMutablePath() }
    guard renderer.hasRadii() else { return CGPath(rect: ref, transform: nil) }
    let bw = boxes.borderWidths, p = boxes.padding, m = boxes.margin
    let radius: CSSBorderRenderer.BorderRadius
    switch box {
    case .borderBox: radius = renderer.radius
    case .paddingBox: radius = renderer.radius.insetByBorderWidths((bw.top, bw.right, bw.bottom, bw.left))
    case .contentBox:
      radius = renderer.radius.insetByBorderWidths((bw.top + p.top, bw.right + p.right, bw.bottom + p.bottom, bw.left + p.left))
    case .marginBox:
      // The margin box's corners grow by the margin, as shape-outside's do.
      radius = renderer.radius.insetByBorderWidths((-m.top, -m.right, -m.bottom, -m.left))
    }
    return renderer.buildRoundedPath(in: ref, radius: radius).cgPath
  }

  private static func roundedRect(_ r: CGRect, _ radii: [ClipCorner]?, _ renderer: CSSBorderRenderer) -> CGPath {
    guard r.width > 0, r.height > 0 else { return CGMutablePath() }
    guard let c = radii else { return CGPath(rect: r, transform: nil) }
    func corner(_ i: Int) -> CSSBorderRenderer.CornerRadius {
      CSSBorderRenderer.CornerRadius(horizontal: c[i].x.mason, vertical: c[i].y.mason, exponent: 1)
    }
    let radius = CSSBorderRenderer.BorderRadius(topLeft: corner(0), topRight: corner(1), bottomRight: corner(2), bottomLeft: corner(3))
    return renderer.buildRoundedPath(in: r, radius: radius).cgPath
  }

  /// `at <position>` in the reference box; the centre when omitted.
  private static func center(_ at: BackgroundPosition?, _ ref: CGRect) -> CGPoint {
    guard let p = at else { return CGPoint(x: ref.midX, y: ref.midY) }
    return CGPoint(x: ref.minX + p.x.resolve(area: ref.width, drawSize: 0), y: ref.minY + p.y.resolve(area: ref.height, drawSize: 0))
  }
}

// MARK: - Decoding

enum ClipPathBufferReader {
  private static let unitNames = ["px", "%", "em", "rem", "vw", "vh", "vmin", "vmax", "dppx"]

  private static func cssPx(_ unit: UInt8, _ value: Float, em: CGFloat) -> CGFloat {
    switch unit {
    case BackgroundBuffer.Unit.PX: return CGFloat(value)
    case BackgroundBuffer.Unit.EM: return CGFloat(value) * em
    case BackgroundBuffer.Unit.DPPX: return CGFloat(value / NSCMason.scale)
    default:
      let name = Int(unit) < unitNames.count ? unitNames[Int(unit)] : nil
      return CGFloat(cssPxForUnit(value, name, nil))
    }
  }

  private static func length(_ unit: UInt8, _ value: Float, em: CGFloat) -> CssLength? {
    switch unit {
    case BackgroundBuffer.Unit.ABSENT: return nil
    case BackgroundBuffer.Unit.PERCENT: return .percent(CGFloat(value))
    default: return .points(cssPx(unit, value, em: em))
    }
  }

  static func decode(_ data: Data, em: CGFloat) -> ClipPathValue? {
    data.withUnsafeBytes { raw -> ClipPathValue? in
      typealias H = ClipPathBuffer.Header
      guard raw.count >= H.STRIDE else { return nil }
      func u8(_ at: Int) -> UInt8 { raw.load(fromByteOffset: at, as: UInt8.self) }
      func u32(_ at: Int) -> UInt32 { UInt32(littleEndian: raw.loadUnaligned(fromByteOffset: at, as: UInt32.self)) }
      func f32(_ at: Int) -> Float { Float(bitPattern: u32(at)) }
      func len(_ unitAt: Int, _ valueAt: Int) -> CssLength? { length(u8(unitAt), f32(valueAt), em: em) }
      func edges() -> [CssLength?] {
        [len(H.EDGE_0_UNIT, H.EDGE_0), len(H.EDGE_1_UNIT, H.EDGE_1), len(H.EDGE_2_UNIT, H.EDGE_2), len(H.EDGE_3_UNIT, H.EDGE_3)]
      }
      func radii() -> [ClipCorner]? {
        guard u8(H.ROUND) != 0 else { return nil }
        let units = [H.CORNER_0_UNIT, H.CORNER_1_UNIT, H.CORNER_2_UNIT, H.CORNER_3_UNIT, H.CORNER_4_UNIT, H.CORNER_5_UNIT, H.CORNER_6_UNIT, H.CORNER_7_UNIT]
        let values = [H.CORNER_0, H.CORNER_1, H.CORNER_2, H.CORNER_3, H.CORNER_4, H.CORNER_5, H.CORNER_6, H.CORNER_7]
        let l = (0..<8).map { len(units[$0], values[$0]) ?? .points(0) }
        return (0..<4).map { ClipCorner(x: l[$0 * 2], y: l[$0 * 2 + 1]) }
      }
      func radius(_ kindAt: Int, _ unitAt: Int, _ valueAt: Int) -> ClipRadius {
        switch u8(kindAt) {
        case ClipPathBuffer.Radius.FARTHEST_SIDE: return .farthestSide
        case ClipPathBuffer.Radius.CLOSEST_CORNER: return .closestCorner
        case ClipPathBuffer.Radius.FARTHEST_CORNER: return .farthestCorner
        case ClipPathBuffer.Radius.LENGTH: return .length(len(unitAt, valueAt) ?? .points(0))
        default: return .closestSide
        }
      }
      func axis(_ fractionAt: Int, _ unitAt: Int, _ offsetAt: Int) -> BackgroundOffset {
        let unit = u8(unitAt)
        let px = unit == BackgroundBuffer.Unit.ABSENT ? 0 : cssPx(unit, f32(offsetAt), em: em) * CGFloat(NSCMason.scale)
        return BackgroundOffset(fraction: CGFloat(f32(fractionAt)), px: px)
      }
      func center() -> BackgroundPosition? {
        let p = BackgroundPosition(x: axis(H.CENTER_X_FRACTION, H.CENTER_X_UNIT, H.CENTER_X_OFFSET),
                                   y: axis(H.CENTER_Y_FRACTION, H.CENTER_Y_UNIT, H.CENTER_Y_OFFSET))
        // The centre is the default.
        return p == BackgroundPosition(x: BackgroundOffset(fraction: 0.5), y: BackgroundOffset(fraction: 0.5)) ? nil : p
      }
      let evenOdd = u8(H.EVEN_ODD) == 1
      let pointCount = Int(u32(H.POINT_COUNT))
      let commandsAt = H.STRIDE + pointCount * ClipPathBuffer.Point.STRIDE
      let shape: ClipShape?
      switch u8(H.SHAPE) {
      case ClipPathBuffer.Shape.INSET: shape = .inset(edges().map { $0 ?? .points(0) }, radii: radii())
      case ClipPathBuffer.Shape.RECT: shape = .rect(edges(), radii: radii())
      case ClipPathBuffer.Shape.XYWH:
        let e = edges().map { $0 ?? .points(0) }
        shape = .xywh(x: e[0], y: e[1], width: e[2], height: e[3], radii: radii())
      case ClipPathBuffer.Shape.CIRCLE: shape = .circle(radius(H.RADIUS_X_KIND, H.RADIUS_X_UNIT, H.RADIUS_X), at: center())
      case ClipPathBuffer.Shape.ELLIPSE:
        shape = .ellipse(radius(H.RADIUS_X_KIND, H.RADIUS_X_UNIT, H.RADIUS_X), radius(H.RADIUS_Y_KIND, H.RADIUS_Y_UNIT, H.RADIUS_Y), at: center())
      case ClipPathBuffer.Shape.POLYGON:
        typealias P = ClipPathBuffer.Point
        shape = .polygon(evenOdd: evenOdd, points: (0..<pointCount).map {
          let p = H.STRIDE + $0 * P.STRIDE
          return ClipPoint(x: len(p + P.X_UNIT, p + P.X) ?? .points(0), y: len(p + P.Y_UNIT, p + P.Y) ?? .points(0))
        })
      case ClipPathBuffer.Shape.PATH:
        var commands: [SvgPathCommand] = []
        let count = Int(u32(H.COMMAND_COUNT))
        var i = 0
        func f(_ k: Int) -> CGFloat { CGFloat(f32(commandsAt + (i + k) * 4)) }
        while i < count {
          switch UInt8(f32(commandsAt + i * 4)) {
          case ClipPathBuffer.PathOp.MOVE: commands.append(.move(f(1), f(2))); i += 3
          case ClipPathBuffer.PathOp.LINE: commands.append(.line(f(1), f(2))); i += 3
          case ClipPathBuffer.PathOp.CUBIC:
            commands.append(.cubic(f(1), f(2), f(3), f(4), f(5), f(6))); i += 7
          case ClipPathBuffer.PathOp.QUAD: commands.append(.quad(f(1), f(2), f(3), f(4))); i += 5
          default: commands.append(.close); i += 1
          }
        }
        if commands.isEmpty { return nil }
        shape = .path(evenOdd: evenOdd, commands: commands)
      default: shape = nil
      }
      let box: ClipBox
      switch u8(H.BOX) {
      case ClipPathBuffer.GeometryBox.PADDING_BOX: box = .paddingBox
      case ClipPathBuffer.GeometryBox.CONTENT_BOX: box = .contentBox
      case ClipPathBuffer.GeometryBox.MARGIN_BOX: box = .marginBox
      default: box = .borderBox
      }
      return ClipPathValue(shape: shape, box: box)
    }
  }
}

// MARK: - Style hookup

extension MasonStyle {
  /// The element's boxes from its computed layout (device px), in points.
  internal func clipReferenceBoxes(size: CGSize) -> ClipReferenceBoxes {
    let scale = CGFloat(NSCMason.scale)
    let l = node.computedLayout
    func insets(_ t: Float, _ r: Float, _ b: Float, _ lft: Float) -> UIEdgeInsets {
      UIEdgeInsets(top: CGFloat(t) / scale, left: CGFloat(lft) / scale, bottom: CGFloat(b) / scale, right: CGFloat(r) / scale)
    }
    return ClipReferenceBoxes(border: CGRect(origin: .zero, size: size),
                              borderWidths: insets(l.borderTop, l.borderRight, l.borderBottom, l.borderLeft),
                              padding: insets(l.paddingTop, l.paddingRight, l.paddingBottom, l.paddingLeft),
                              margin: insets(l.marginTop, l.marginRight, l.marginBottom, l.marginLeft))
  }

  /// The element's own font size for `em`, falling back to the root size.
  internal var emBasis: CGFloat {
    let size = CGFloat(resolvedFontSize)
    return size > 0 ? size : CGFloat(NSCMason.rootFontSize)
  }

  /// False when `point` (view coordinates) lies outside the view's `clip-path`: CSS gives
  /// clipped-out regions no pointer events. True for every view without one.
  internal static func clipPathAllows(_ view: UIView, _ point: CGPoint) -> Bool {
    guard let mask = view.backingLayer.mask as? MasonMaskLayer, let shape = mask.clipShape else { return true }
    let p = CGPoint(x: point.x - view.bounds.minX, y: point.y - view.bounds.minY)
    return shape.contains(p, using: mask.clipEvenOdd ? .evenOdd : .winding)
  }
}

// MARK: - Hit testing

// Touches outside an element's clip-path miss it and everything inside it, as CSS hit testing does.
extension MasonUIView {
  public override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
    super.point(inside: point, with: event) && MasonStyle.clipPathAllows(self, point)
  }
}

extension Scroll {
  public override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
    super.point(inside: point, with: event) && MasonStyle.clipPathAllows(self, point)
  }
}

extension MasonText {
  public override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
    super.point(inside: point, with: event) && MasonStyle.clipPathAllows(self, point)
  }
}

extension Button {
  public override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
    super.point(inside: point, with: event) && MasonStyle.clipPathAllows(self, point)
  }
}

extension Img {
  public override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
    super.point(inside: point, with: event) && MasonStyle.clipPathAllows(self, point)
  }
}

extension MasonInput {
  public override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
    super.point(inside: point, with: event) && MasonStyle.clipPathAllows(self, point)
  }
}

extension MasonLi {
  public override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
    super.point(inside: point, with: event) && MasonStyle.clipPathAllows(self, point)
  }
}

extension MasonList {
  public override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
    super.point(inside: point, with: event) && MasonStyle.clipPathAllows(self, point)
  }
}
