//
//  MasonStacking.swift
//  Mason
//
//  Paint order of siblings, and boxes whose z-index reaches past their parent.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

enum MasonStacking {

  // MARK: - Order

  // Positioned boxes without a z-index: over plain ones, under any z-index above 0.
  private static let positioned: CGFloat = 0.5

  private static func numbered(_ node: MasonNode) -> Bool {
    guard node.style.getUInt8(StyleKeys.STACKING) & UInt8(StyleKeys.STACKING_Z_INDEX) != 0 else { return false }
    if node.style.position != .Static { return true }
    var parent = node.layoutParent
    while let at = parent, at.style.isContents { parent = at.layoutParent }
    switch parent?.style.display {
    case .Flex, .Grid, .GridLanes, .InlineFlex, .InlineGrid, .InlineGridLanes: return true
    default: return false
    }
  }

  private static func order(_ node: MasonNode, _ view: UIView) -> CGFloat {
    let z = numbered(node) ? node.style.zIndex : 0
    if z != 0 { return CGFloat(z) }
    return node.style.position != .Static || view.alpha < 1 || hasTransform(node, view) ? positioned : 0
  }

  static func syncOrder(_ node: MasonNode, _ view: UIView) {
    let layer = view.backingLayer
    let order = order(node, view)
    if layer.zPosition == order { return }
    // Under text its parent draws, which has to leave room for it.
    let below = order < 0 || layer.zPosition < 0
    layer.zPosition = order
    node.style.syncSiblingLayers(order)
    if below { view.superview?.backingLayer.setNeedsDisplay() }
  }

  static func zIndexChanged(_ node: MasonNode) {
    if node.style.getUInt8(StyleKeys.STACKING) & UInt8(StyleKeys.STACKING_Z_INDEX) != 0 { candidates.add(node) }
    if let view = node.view { syncOrder(node, view) }
  }

  /// Whether touches have to look for the topmost subview by z-position.
  static func reorders(_ view: UIView) -> Bool {
    var last = -CGFloat.greatestFiniteMagnitude
    for subview in view.subviews {
      let z = subview.backingLayer.zPosition
      if z < last { return true }
      last = z
    }
    return false
  }

  // MARK: - Contexts

  private static func isTransformed(_ view: UIView) -> Bool {
    !view.transform.isIdentity || !CATransform3DIsIdentity(view.backingLayer.transform)
  }

  // The view gets its style's transform a turn late.
  private static func hasTransform(_ node: MasonNode, _ view: UIView) -> Bool {
    let style = node.style
    return style.getUInt8(StyleKeys.TRANSFORM_COUNT) != 0 || style.getUInt8(StyleKeys.TRANSFORM_FLAGS) != 0 || isTransformed(view)
  }

  private static func isContext(_ view: UIView, _ element: MasonElement) -> Bool {
    let style = element.style
    if style.getUInt8(StyleKeys.STACKING) & UInt8(StyleKeys.STACKING_ISOLATE) != 0 || numbered(element.node) { return true }
    let position = style.position
    return position == .Fixed || position == .Sticky || view.alpha < 1 || hasTransform(element.node, view) || view.backingLayer.mask != nil
      || !style.resolvedFilterString.isEmpty || !style.resolvedBackdropFilterString.isEmpty
  }

  // A box can't leave what clips or scrolls it.
  private static func confines(_ element: MasonElement) -> Bool {
    let overflow = element.style.overflow
    return overflow.x != .Visible || overflow.y != .Visible || element is Scroll
  }

  // MARK: - Lifting

  private static let candidates = NSHashTable<MasonNode>.weakObjects()

  /// Whether a view is moving between its parent and the context it paints in.
  private(set) static var isMoving = false

  static func moving(_ move: () -> Void) {
    let was = isMoving
    isMoving = true
    move()
    isMoving = was
  }

  /// Puts boxes with a z-index that reach outside their parent in the element they stack in.
  static func settle(_ root: MasonNode) {
    guard candidates.count > 0 else { return }
    for node in candidates.allObjects where node.getRootNode() === root {
      guard let view = node.view else { continue }
      // Its parent may have become a flex or grid container.
      syncOrder(node, view)
      if node.style.position == .Fixed || !(numbered(node) && node.style.zIndex != 0) {
        if node.isLifted { lower(node, view) }
        continue
      }
      guard node.style.position != .Sticky, !view.isHidden, node.parent != nil else { continue }
      place(node, view)
    }
  }

  private static func place(_ node: MasonNode, _ view: UIView) {
    guard let home = node.isLifted ? node.fixedOriginalSuperview : view.superview else { return }
    let natural = node.isLifted ? node.liftedOrigin : layoutFrame(view).origin
    var frame = CGRect(origin: natural, size: view.bounds.size)
    // Behind its parent's background, or somewhere its parent isn't.
    var leaves = node.style.zIndex < 0
    var at = home
    if home is MasonText && !node.isOutOfFlowBox { return }
    while let element = at as? MasonElement, !isContext(at, element), !confines(element), element.node.parent != nil,
          let parent = at.superview, parent is MasonElement {
      if !leaves { leaves = !at.bounds.insetBy(dx: -0.5, dy: -0.5).contains(frame) }
      let origin = layoutFrame(at).origin
      frame.origin.x += origin.x
      frame.origin.y += origin.y
      at = parent
    }
    guard leaves, at !== home, at is MasonUIView || at is Scroll else {
      if node.isLifted { lower(node, view) }
      return
    }
    if view.superview !== at {
      moving {
        node.fixedOriginalSuperview = home
        node.liftedOrigin = natural
        node.isLifted = true
        at.addSubview(view)
      }
      MasonPositioning.lifted(node, view)
    }
    move(view, to: frame.origin)
    node.style.updateShadowLayer(for: CGRect(origin: .zero, size: view.bounds.size))
  }

  private static func lower(_ node: MasonNode, _ view: UIView) {
    let origin = node.liftedOrigin
    MasonPositioning.clearPositioning(node: node, view: view)
    move(view, to: origin)
    node.style.updateShadowLayer(for: CGRect(origin: .zero, size: view.bounds.size))
  }

  /// Keeps a lifted box where it is painted while its parent gives it `frame`.
  static func applyLifted(_ node: MasonNode, _ view: UIView, _ frame: inout CGRect) {
    node.liftedOrigin = frame.origin
    frame.origin = layoutFrame(view).origin
  }

  // The frame before transforms.
  private static func layoutFrame(_ view: UIView) -> CGRect {
    guard isTransformed(view) else { return view.frame }
    let size = view.bounds.size
    return CGRect(x: view.center.x - size.width / 2, y: view.center.y - size.height / 2, width: size.width, height: size.height)
  }

  private static func move(_ view: UIView, to origin: CGPoint) {
    if isTransformed(view) {
      let center = CGPoint(x: origin.x + view.bounds.width / 2, y: origin.y + view.bounds.height / 2)
      if view.center != center { view.center = center }
    } else if view.frame.origin != origin {
      view.frame.origin = origin
    }
  }
}
