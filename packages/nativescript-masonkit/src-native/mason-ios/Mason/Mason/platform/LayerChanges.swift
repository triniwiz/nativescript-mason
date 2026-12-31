//
//  LayerChanges.swift
//  Mason
//
//  Tells whether anything in a layer tree would draw differently than last time.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif
import ObjectiveC

/// What a layer tree looks like, without its pixels. Redrawing a layer keeps its contents object,
/// so `LayerRedraws` covers that.
struct LayerSnapshot: Equatable {
  private var values = Hasher()
  private(set) var hash = 0
  /// Kept alive, so that a new object can't get the address of an old one.
  private var objects: [AnyObject] = []

  init(_ root: CALayer) {
    add(root)
    hash = values.finalize()
  }

  static func == (a: LayerSnapshot, b: LayerSnapshot) -> Bool { a.hash == b.hash }

  private mutating func add(object: Any?) {
    guard let object = object else {
      values.combine(0)
      return
    }
    let reference = object as AnyObject
    objects.append(reference)
    values.combine(ObjectIdentifier(reference))
  }

  private mutating func add(_ rect: CGRect) {
    values.combine(rect.origin.x)
    values.combine(rect.origin.y)
    values.combine(rect.size.width)
    values.combine(rect.size.height)
  }

  private mutating func add(_ layer: CALayer) {
    values.combine(ObjectIdentifier(layer))
    values.combine(layer.isHidden)
    if layer.isHidden { return }
    values.combine(layer.opacity)
    if layer.opacity == 0 { return }
    add(layer.bounds)
    values.combine(layer.position.x)
    values.combine(layer.position.y)
    values.combine(layer.zPosition)
    values.combine(layer.cornerRadius)
    values.combine(layer.borderWidth)
    values.combine(layer.shadowOpacity)
    let t = layer.transform
    if !CATransform3DIsIdentity(t) {
      for v in [t.m11, t.m12, t.m13, t.m14, t.m21, t.m22, t.m23, t.m24, t.m31, t.m32, t.m33, t.m34, t.m41, t.m42, t.m43, t.m44] {
        values.combine(v)
      }
    }
    values.combine(layer.masksToBounds)
    add(layer.contentsRect)
    add(object: layer.contents)
    add(object: layer.backgroundColor)
    add(object: layer.borderColor)
    if let gradient = layer as? CAGradientLayer {
      gradient.colors?.forEach { add(object: $0) }
    } else if let shape = layer as? CAShapeLayer {
      add(object: shape.path)
      add(object: shape.fillColor)
      add(object: shape.strokeColor)
      values.combine(shape.strokeStart)
      values.combine(shape.strokeEnd)
      values.combine(shape.lineWidth)
    }
    if let mask = layer.mask { add(mask) }
    layer.sublayers?.forEach { add($0) }
  }
}

/// The layers that were asked to redraw. Listens from the first use on, to every layer of the app.
enum LayerRedraws {
  private static let pending = NSHashTable<CALayer>.weakObjects()

  private static let listen: Void = {
    let selector = #selector(CALayer.setNeedsDisplay(_:))
    guard let method = class_getInstanceMethod(CALayer.self, selector) else { return }
    typealias Original = @convention(c) (CALayer, Selector, CGRect) -> Void
    let original = unsafeBitCast(method_getImplementation(method), to: Original.self)
    let block: @convention(block) (CALayer, CGRect) -> Void = { layer, rect in
      original(layer, selector, rect)
      if Thread.isMainThread { pending.add(layer) }
    }
    method_setImplementation(method, imp_implementationWithBlock(block))
  }()

  static func start() { _ = listen }

  static func contains(in root: CALayer) -> Bool {
    pending.allObjects.contains { layer in
      var next: CALayer? = layer
      while let l = next {
        if l === root { return true }
        next = l.superlayer
      }
      return false
    }
  }

  static func clear() { pending.removeAllObjects() }
}
