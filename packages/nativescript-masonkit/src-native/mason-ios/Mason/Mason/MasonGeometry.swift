//
//  MasonGeometry.swift
//  Mason
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// Element geometry for `getBoundingClientRect` and `offset*`, in points.
enum MasonGeometry {
  private static func px(_ value: Float) -> CGFloat {
    value.isFinite ? CGFloat(value) / CGFloat(NSCMason.scale) : 0
  }

  /// The view that draws `view`: itself, or the text it is a part of.
  static func host(of view: UIView) -> UIView {
    if view.superview != nil { return view }
    var node = (view as? MasonElement)?.node.layoutParent
    while let current = node {
      if let text = current.view as? MasonText, text.superview != nil { return text }
      node = current.layoutParent
    }
    return view
  }

  private static func localRects(of view: UIView, in host: UIView) -> [CGRect] {
    if host === view { return [CGRect(origin: view.bounds.origin, size: view.bounds.size)] }
    guard let text = host as? MasonText, let node = (view as? MasonElement)?.node else { return [] }
    text.displayTextIfNeeded()
    return text.engine.inlineRects(of: node)
  }

  private static func isShown(_ view: UIView) -> Bool {
    guard view.window != nil else { return false }
    var current: UIView? = view
    while let v = current {
      if v.isHidden { return false }
      current = v.superview
    }
    return true
  }

  /// In the window with transforms applied: one box, or one for each line of an inline element.
  static func clientRects(_ view: UIView) -> [CGRect] {
    let element = view as? MasonElement
    element?.flushPendingLayout()
    let host = host(of: view)
    guard isShown(host), element?.node.style.isContents != true else { return [] }
    return inWindow(localRects(of: view, in: host), of: host)
  }

  static func inWindow(_ rects: [CGRect], of host: UIView) -> [CGRect] {
#if canImport(UIKit)
    if let placed = MasonSpace.inWindow(rects, of: host) { return placed }
#endif
    return rects.map { rect in
#if canImport(UIKit)
      return host.convert(rect, to: nil)
#else
      guard let content = host.window?.contentView else { return rect }
      let box = host.convert(rect, to: content)
      return content.isFlipped ? box : CGRect(x: box.minX, y: content.bounds.height - box.maxY, width: box.width, height: box.height)
#endif
    }
  }

  private static func origin(of view: UIView) -> CGPoint {
#if canImport(UIKit)
    let size = view.bounds.size
    let anchor = view.layer.anchorPoint
    return CGPoint(x: view.center.x - size.width * anchor.x, y: view.center.y - size.height * anchor.y)
#else
    return view.frame.origin
#endif
  }

  /// left and top from the padding edge of `ancestor` (or the outermost Mason element), width and
  /// height, then the borders and the paddings (top, right, bottom, left), before transforms and scrolling.
  static func offsetBox(_ view: UIView, from ancestor: UIView?) -> [CGFloat] {
    let element = view as? MasonElement
    element?.flushPendingLayout()
    let host = host(of: view)
    var box = CGRect(origin: .zero, size: view.bounds.size)
    if host !== view {
      box = localRects(of: view, in: host).reduce(CGRect.null) { $0.union($1) }
      if box.isNull { box = .zero }
    }
    var at = host
    while at !== ancestor, let parent = at.superview {
      if ancestor == nil && !MasonViewKind.isElement(parent) { break }
      let node = MasonViewKind.element(at)?.node
      let lifted = node?.isLifted == true ? node?.fixedOriginalSuperview : nil
      let origin = lifted == nil ? origin(of: at) : node?.liftedOrigin ?? .zero
      box = box.offsetBy(dx: origin.x, dy: origin.y)
      at = lifted ?? parent
    }
    if at !== host, let edge = (at as? MasonElement)?.node.computedLayout {
      box = box.offsetBy(dx: -px(edge.borderLeft), dy: -px(edge.borderTop))
    }
    var values = [box.minX, box.minY, box.width, box.height]
    if let l = element?.node.computedLayout {
      for side in [l.borderTop, l.borderRight, l.borderBottom, l.borderLeft, l.paddingTop, l.paddingRight, l.paddingBottom, l.paddingLeft] {
        values.append(px(side))
      }
    } else {
      values += [CGFloat](repeating: 0, count: 8)
    }
    return values
  }

  // MARK: - Results for script

  static let maxRects = 64
  static let shared = NSMutableData(length: maxRects * 4 * MemoryLayout<Double>.size)!
  private static let values = shared.mutableBytes.assumingMemoryBound(to: Double.self)

  static func readClientRects(_ view: UIView) -> Int {
    let rects = clientRects(view)
    if rects.count > maxRects { return -1 }
    var at = values
    for rect in rects {
      at[0] = Double(rect.minX)
      at[1] = Double(rect.minY)
      at[2] = Double(rect.width)
      at[3] = Double(rect.height)
      at += 4
    }
    return rects.count
  }

  static func readOffsetBox(_ view: UIView, from ancestor: UIView?) {
    for (i, value) in offsetBox(view, from: ancestor).enumerated() { values[i] = Double(value) }
  }

  static func join(_ values: [CGFloat]) -> String {
    values.map { "\(Double($0))" }.joined(separator: " ")
  }
}

extension UIView {
  /// x, y, width and height of each box, space separated.
  @objc public var mason_clientRects: String {
    var values: [CGFloat] = []
    for rect in MasonGeometry.clientRects(self) { values += [rect.minX, rect.minY, rect.width, rect.height] }
    return MasonGeometry.join(values)
  }

  /// Where `mason_readClientRects` and `mason_readOffsetBox` leave their results, as doubles.
  @objc public var mason_geometryBuffer: NSMutableData { MasonGeometry.shared }

  /// `mason_clientRects` into the buffer: how many boxes there are, or -1 when they don't fit.
  @objc public func mason_readClientRects() -> Int {
    MasonGeometry.readClientRects(self)
  }

  /// `mason_offsetBox` into the buffer.
  @objc public func mason_readOffsetBox(_ ancestor: UIView?) {
    MasonGeometry.readOffsetBox(self, from: ancestor)
  }

  @objc public func mason_offsetBox(_ ancestor: UIView?) -> String {
    MasonGeometry.join(MasonGeometry.offsetBox(self, from: ancestor))
  }
}
