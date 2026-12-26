//
//  MasonSpace.swift
//  Mason
//
//  perspective, transform-style, backface-visibility and 3D transforms. mason-core maps the plane
//  of each box, which its layer takes as a transform; siblings in one 3D space sort by depth.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// Where a box is drawn in 3D.
final class MasonPlacement {
  /// Its layer's transform, nil when that is the 2D transform of its style.
  fileprivate(set) var transform: CATransform3D?
  fileprivate(set) var isHidden = false
  /// Among its siblings, when its parent keeps them in 3D.
  fileprivate(set) var depth: CGFloat?
  // The transform mason-core has.
  fileprivate var sent = ""
}

enum MasonSpace {
  // Placed's flags in mason-core.
  private static let is3D: UInt32 = 1
  private static let hidden: UInt32 = 2
  private static let in3D: UInt32 = 4

  // A hidden box is this far out of sight, as its view keeps its own `isHidden`.
  private static let away: CGFloat = 1e6

  private static var used = false
  /// Boxes with a 3D transform, or that keep their children in 3D.
  private static let spatial = NSHashTable<MasonNode>.weakObjects()

  private static func keepsChildren(_ style: MasonStyle) -> Bool {
    style.getUInt8(StyleKeys.SPACE_3D) & UInt8(StyleKeys.SPACE_PRESERVE) != 0
  }

  static func isContext(_ style: MasonStyle) -> Bool {
    keepsChildren(style) || style.getFloat(StyleKeys.PERSPECTIVE) > 0
  }

  // MARK: - Changes

  /// Whether the layer's transform is taken care of.
  static func transformChanged(_ node: MasonNode) -> Bool {
    if node.style.getUInt8(StyleKeys.TRANSFORM_FLAGS) & StyleKeys.TRANSFORM_FLAG_IS_3D != 0 {
      used = true
      spatial.add(node)
    } else if !used {
      return false
    } else if !keepsChildren(node.style) {
      spatial.remove(node)
    }
    place(node, isApplying: true)
    return node.placement?.transform != nil
  }

  /// One of the `SPACE_3D` properties of the element changed.
  static func changed(_ node: MasonNode) {
    if keepsChildren(node.style) {
      used = true
      spatial.add(node)
    }
    if let view = node.view { MasonStacking.syncOrder(node, view) }
    guard used else { return }
    place(node)
    placeChildren(node)
  }

  /// Sizes and places changed.
  static func settle() {
    guard used else { return }
    for node in spatial.allObjects {
      place(node, deep: false)
      if keepsChildren(node.style) { placeChildren(node) }
    }
  }

  // MARK: - Placing

  private static func placeChildren(_ node: MasonNode) {
    for child in node.view?.subviews ?? [] { if let element = child as? MasonElement { place(element.node) } }
  }

  private static func place(_ node: MasonNode, deep: Bool = true, isApplying: Bool = false) {
    guard let view = node.view, let ptr = node.nativePtr, !node.mason.inCompute else { return }
    send(node)
    let placement = node.placement ?? MasonPlacement()
    node.placement = placement
    var values = [Float](repeating: 0, count: 11)
    let isPlaced = mason_node_placed_in_3d(node.mason.nativePtr, ptr, &values)
    let flags = isPlaced ? UInt32(values[0]) : 0
    placement.isHidden = flags & hidden != 0
    placement.depth = flags & in3D != 0 ? CGFloat(values[1]) / CGFloat(NSCMason.scale) : nil
    MasonStacking.syncOrder(node, view)

    let had = placement.transform != nil
    if flags & (is3D | hidden) != 0 {
      var transform = layerTransform(Array(values[2...]), view.bounds.size, turn: node.inlineTurn)
      if placement.isHidden { transform = CATransform3DConcat(transform, CATransform3DMakeTranslation(away, 0, 0)) }
      placement.transform = transform
      apply(transform, view, node)
    } else if had {
      placement.transform = nil
      if !isApplying { node.style.applyTransformFromBuffer() }
    }
    if deep && keepsChildren(node.style) { placeChildren(node) }
  }

  private static func apply(_ transform: CATransform3D, _ view: UIView, _ node: MasonNode) {
    if CATransform3DEqualToTransform(view.backingLayer.transform, transform) { return }
    view.backingLayer.transform = transform
    node.style.updateShadowLayer(for: view.bounds)
  }

  // A layer's transform is about its middle; the matrix is about the corner, in device px.
  private static func layerTransform(_ m: [Float], _ size: CGSize, turn: CGFloat) -> CATransform3D {
    let scale = CGFloat(NSCMason.scale)
    let v = m.map { CGFloat($0) }
    var t = CATransform3DIdentity
    t.m11 = v[0]; t.m21 = v[1]; t.m41 = v[2] / scale
    t.m12 = v[3]; t.m22 = v[4]; t.m42 = v[5] / scale
    t.m14 = v[6] * scale; t.m24 = v[7] * scale; t.m44 = v[8]
    let (x, y) = (size.width / 2, size.height / 2)
    t = CATransform3DConcat(CATransform3DConcat(CATransform3DMakeTranslation(x, y, 0), t), CATransform3DMakeTranslation(-x, -y, 0))
    return turn == 0 ? t : CATransform3DConcat(CATransform3DMakeRotation(turn, 0, 0, 1), t)
  }

  private static func send(_ node: MasonNode) {
    let value = node.style.transform
    if value.isEmpty && node.placement == nil { return }
    let units = CssUnitScan(value)
    let viewport = units.viewport ? NSCMason.viewportSize : .zero
    let em = units.em ? node.style.resolvedFontSize : 0
    let sent = "\(value)|\(em)|\(NSCMason.rootFontSize)|\(viewport.width)|\(viewport.height)"
    if sent == node.placement?.sent { return }
    let placement = node.placement ?? MasonPlacement()
    placement.sent = sent
    node.placement = placement
    _ = mason_node_set_transform(
      node.mason.nativePtr, node.nativePtr, value, em, NSCMason.rootFontSize, Float(viewport.width), Float(viewport.height), NSCMason.scale)
  }

  // MARK: - Geometry

  /// Whether a child can be out of its parent without overflowing it.
  static func movesChildren(_ view: UIView) -> Bool {
    view.subviews.contains { !CATransform3DIsIdentity($0.backingLayer.transform) }
  }

#if canImport(UIKit)
  /// `rects` of `view` in its window, nil when no box around it is in 3D: UIKit maps those one
  /// view at a time, and loses what is behind the viewer on the way.
  static func inWindow(_ rects: [CGRect], of view: UIView) -> [CGRect]? {
    guard used else { return nil }
    var isIn3D = false
    var map = CATransform3DIdentity
    var at: UIView? = view
    while let current = at, !(current is UIWindow) {
      let layer = current.layer
      let placement = (current as? MasonElement)?.node.placement
      if placement?.transform != nil { isIn3D = true }
      var transform = layer.transform
      if placement?.isHidden == true { transform = CATransform3DConcat(transform, CATransform3DMakeTranslation(-away, 0, 0)) }
      let (x, y) = (layer.bounds.minX + layer.bounds.width * layer.anchorPoint.x, layer.bounds.minY + layer.bounds.height * layer.anchorPoint.y)
      map = CATransform3DConcat(map, CATransform3DMakeTranslation(-x, -y, 0))
      map = CATransform3DConcat(map, transform)
      map = CATransform3DConcat(map, CATransform3DMakeTranslation(layer.position.x, layer.position.y, 0))
      at = current.superview
    }
    guard isIn3D else { return nil }
    return rects.map { rect in
      let corners = [(rect.minX, rect.minY), (rect.maxX, rect.minY), (rect.minX, rect.maxY), (rect.maxX, rect.maxY)].map { x, y -> CGPoint in
        let w = x * map.m14 + y * map.m24 + map.m44
        return CGPoint(x: (x * map.m11 + y * map.m21 + map.m41) / w, y: (x * map.m12 + y * map.m22 + map.m42) / w)
      }
      return corners.dropFirst().reduce(CGRect(origin: corners[0], size: .zero)) { $0.union(CGRect(origin: $1, size: .zero)) }
    }
  }
#endif
}
