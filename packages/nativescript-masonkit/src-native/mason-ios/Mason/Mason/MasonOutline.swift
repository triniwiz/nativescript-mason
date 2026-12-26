//
//  MasonOutline.swift
//  Mason
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// A resolved CSS `outline`, in points.
struct MasonOutline: Equatable {
  static let auto = UInt8(StyleKeys.OUTLINE_STYLE_AUTO)
  static let none = UInt8(StyleKeys.OUTLINE_STYLE_NONE)

  static var accent: UIColor {
#if canImport(UIKit)
    .tintColor
#else
    .controlAccentColor
#endif
  }

  var width: CGFloat
  var offset: CGFloat
  /// The border style codes, with 1 for `auto`.
  var style: UInt8
  var color: UIColor
}

/// Draws an element's outline. It lives in the superview's layer, above the element, so the
/// element's own overflow clip leaves it alone.
final class MasonOutlineLayer: CALayer {
  private struct Shape: Equatable {
    var outline: MasonOutline
    var size: CGSize
    var radius: CSSBorderRenderer.BorderRadius
  }

  weak var masonStyle: MasonStyle?
  private var drawn: Shape?
  private var siblings = -1

  init(style: MasonStyle) {
    masonStyle = style
    super.init()
    MasonShadowLayer.anyCreated = true
  }

  override init(layer: Any) {
    masonStyle = (layer as? MasonOutlineLayer)?.masonStyle
    super.init(layer: layer)
  }

  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  override func action(forKey event: String) -> CAAction? { NSNull() }

  func sync(_ view: UIView, in superview: UIView, _ outline: MasonOutline) {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    defer { CATransaction.commit() }
    place(view, in: superview)
    let layer = view.backingLayer
    let size = layer.bounds.size
    isHidden = view.isHidden
    bounds = CGRect(origin: .zero, size: size)
    anchorPoint = layer.anchorPoint
    position = layer.position
    transform = layer.transform
    zPosition = layer.zPosition
    compositingFilter = layer.compositingFilter
    opacity = layer.opacity
    guard let border = masonStyle?.mBorderRender else { return }
    border.resolve(for: bounds)
    let shape = Shape(outline: outline, size: size, radius: border.radius)
    if shape == drawn { return }
    drawn = shape
    draw(outline, border)
  }

  /// Above the element and the in-flow siblings after it, below the positioned ones.
  private func place(_ view: UIView, in superview: UIView) {
    let host = superview.backingLayer
    let views = superview.subviews
    if superlayer === host && siblings == views.count { return }
    siblings = views.count
    var last = view.backingLayer
    if var i = views.firstIndex(of: view) {
      while i + 1 < views.count, let next = views[i + 1] as? MasonElement, next.style.getInt8(StyleKeys.POSITION) == 0 {
        i += 1
        last = views[i].backingLayer
      }
    }
    host.insertSublayer(self, above: last)
  }

  private func draw(_ outline: MasonOutline, _ border: CSSBorderRenderer) {
    sublayers?.forEach { $0.removeFromSuperlayer() }
    let w = outline.width
    // Never smaller than the ring itself, however negative the offset.
    let least = -max(0, min(bounds.width, bounds.height) / 2 - w)
    let inner = max(outline.offset, least)

    func edge(_ f: CGFloat) -> CGPath {
      let by = inner + w * (1 - f)
      let rect = bounds.insetBy(dx: -by, dy: -by)
      return border.buildRoundedPath(in: rect, radius: border.absoluteRadius(for: bounds.size, outsetBy: by)).cgPath
    }
    func ring(_ bands: [(CGFloat, CGFloat)], _ color: UIColor) -> CAShapeLayer {
      let path = CGMutablePath()
      for (from, to) in bands {
        path.addPath(edge(from))
        path.addPath(edge(to))
      }
      let shape = CAShapeLayer()
      shape.path = path
      shape.fillRule = .evenOdd
      shape.fillColor = color.cgColor
      return shape
    }
    func add(_ shape: CAShapeLayer) {
      shape.contentsScale = CGFloat(NSCMason.scale)
      addSublayer(shape)
    }

    switch outline.style {
    case 2, 3:
      let dotted = outline.style == 2
      let shape = CAShapeLayer()
      shape.path = edge(0.5)
      shape.fillColor = nil
      shape.strokeColor = outline.color.cgColor
      shape.lineWidth = w
      shape.lineCap = dotted ? .round : .butt
      shape.lineJoin = .round
      shape.lineDashPattern = dotted ? [0, NSNumber(value: Double(w * 2))] : [NSNumber(value: Double(w * 2)), NSNumber(value: Double(w * 2))]
      add(shape)
    case 5:
      add(ring([(0, 1.0 / 3.0), (2.0 / 3.0, 1)], outline.color))
    case 6, 7, 8, 9:
      // groove and inset darken the top and left, ridge and outset the bottom and right
      let darkTopLeft = outline.style == 6 || outline.style == 8
      let box = bounds.insetBy(dx: -(inner + w), dy: -(inner + w))
      let m = min(box.width, box.height) / 2
      for topLeft in [true, false] {
        let corner = topLeft ? CGPoint(x: box.minX, y: box.minY) : CGPoint(x: box.maxX, y: box.maxY)
        let half = CGMutablePath()
        half.addLines(between: [
          CGPoint(x: box.minX, y: box.maxY), corner, CGPoint(x: box.maxX, y: box.minY),
          CGPoint(x: box.maxX - m, y: box.minY + m), CGPoint(x: box.minX + m, y: box.maxY - m),
        ])
        half.closeSubpath()
        let shape = ring([(0, 1)], topLeft == darkTopLeft ? outline.color.masonDarkened(0.6) : outline.color)
        let mask = CAShapeLayer()
        mask.path = half
        shape.mask = mask
        add(shape)
      }
    default:
      add(ring([(0, 1)], outline.color))
    }
  }
}

private extension UIColor {
  func masonDarkened(_ f: CGFloat) -> UIColor {
    var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
    getRGBA(&r, &g, &b, &a)
    return UIColor(red: r * f, green: g * f, blue: b * f, alpha: a)
  }
}

extension CSSBorderRenderer {
  /// The corners in points, scaled down as CSS does for `size`, then grown by `by`; a square
  /// corner stays square.
  func absoluteRadius(for size: CGSize, outsetBy by: CGFloat) -> BorderRadius {
    let rect = CGRect(origin: .zero, size: size)
    let corners = [radius.topLeft, radius.topRight, radius.bottomRight, radius.bottomLeft]
    let r = corners.map { $0.resolved(rect: rect) }
    let w = max(size.width, 1), h = max(size.height, 1)
    let ratio = max((r[0].x + r[1].x) / w, (r[2].x + r[3].x) / w, (r[0].y + r[3].y) / h, (r[1].y + r[2].y) / h)
    let f = ratio > 1 ? 1 / ratio : 1
    func corner(_ i: Int) -> CornerRadius {
      // `.Points` holds device pixels.
      func grown(_ v: CGFloat) -> MasonLengthPercentage { .Points(v > 0 ? Float(max(0, v * f + by)) * NSCMason.scale : 0) }
      return CornerRadius(horizontal: grown(r[i].x), vertical: grown(r[i].y), exponent: corners[i].exponent)
    }
    return BorderRadius(topLeft: corner(0), topRight: corner(1), bottomRight: corner(2), bottomLeft: corner(3))
  }
}

extension MasonStyle {
  internal func outlineChanged() {
    usesOutline = true
    if let view = node.view { syncOutline(view) }
#if canImport(UIKit)
    MasonFocus.shared.ringChanged(node)
#endif
  }

  internal var resolvedOutline: MasonOutline? {
    let key = StateKeys.outline
    let style = resolvePseudoByte(StyleKeys.OUTLINE_STYLE, StyleKeys.OUTLINE_STYLE, getUInt8(StyleKeys.OUTLINE_STYLE), key)
    func word(_ at: Int) -> UInt32 { resolvePseudoUInt32(at, at, getUInt32(at), key) }
    let scale = CGFloat(NSCMason.scale)
    let width = CGFloat(Float(bitPattern: word(StyleKeys.OUTLINE_WIDTH))) / scale
    guard style != 0, style != MasonOutline.none, width > 0 else { return nil }
    let argb = word(StyleKeys.OUTLINE_COLOR)
    var color = UIColor.colorFromARGB(argb == Constants.UNSET_COLOR ? resolvedColor : argb)
    if argb == Constants.UNSET_COLOR, style == MasonOutline.auto { color = MasonOutline.accent }
    return MasonOutline(width: width, offset: CGFloat(Float(bitPattern: word(StyleKeys.OUTLINE_OFFSET))) / scale, style: style, color: color)
  }

  internal func syncOutline(_ view: UIView) {
    guard usesOutline else { return }
    // A mask or clip-path cuts everything outside the box.
    guard !isMasked, !isContents, let superview = view.superview, let outline = resolvedOutline else {
      outlineLayer?.removeFromSuperlayer()
      return
    }
    let layer = outlineLayer ?? MasonOutlineLayer(style: self)
    outlineLayer = layer
    layer.sync(view, in: superview, outline)
  }
}
