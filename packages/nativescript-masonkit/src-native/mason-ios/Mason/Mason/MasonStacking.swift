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
  private static let inSpace: CGFloat = 5000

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

  private static func isIsolated(_ node: MasonNode) -> Bool {
    node.blendMode != 0 || node.style.getUInt8(StyleKeys.STACKING) & UInt8(StyleKeys.STACKING_ISOLATE) != 0 || MasonSpace.isContext(node.style)
  }

  private static func order(_ node: MasonNode, _ view: UIView) -> CGFloat {
    let flat = flatOrder(node, view)
    guard let depth = node.placement?.depth else { return flat }
    // By depth first, to a quarter of a pixel, all of them over plain boxes.
    return inSpace + (depth * 4).rounded() / 4 + min(max(flat, -100), 100) * 0.002
  }

  private static func flatOrder(_ node: MasonNode, _ view: UIView) -> CGFloat {
    let z = numbered(node) ? node.style.zIndex : 0
    if z != 0 { return CGFloat(z) }
    return node.style.position != .Static || isIsolated(node) || view.alpha < 1 || hasTransform(node, view) ? positioned : 0
  }

  static func syncOrder(_ node: MasonNode, _ view: UIView) {
    let layer = view.backingLayer
    let order = order(node, view)
    if layer.zPosition == order { return }
    // Under text its parent draws, which has to leave room for it.
    let below = order < 0 || layer.zPosition < 0
    layer.zPosition = order
    if order != 0 { ordered.add(node) } else if !node.isLifted { ordered.remove(node) }
    node.style.syncSiblingLayers(order)
    if below { view.superview?.backingLayer.setNeedsDisplay() }
  }

  static func zIndexChanged(_ node: MasonNode) {
    syncBlend(node)
    if node.blendMode != 0 || node.style.getUInt8(StyleKeys.STACKING) != 0 { candidates.add(node) }
    if let view = node.view { syncOrder(node, view) }
  }

  // Core Animation's names, in the order of the core's `BLEND_MODES`.
  private static let filters = [
    nil, "multiply", "screen", "overlay", "darken", "lighten", "colorDodge", "colorBurn", "hardLight", "softLight",
    "difference", "exclusion", "hue", "saturation", "color", "luminosity",
  ].map { $0.map { $0 + "BlendMode" } }

  // A layer blends with its superlayer and what is below it there, never with what is under the superlayer.
  private static func syncBlend(_ node: MasonNode) {
    let mode = Int(node.style.getUInt8(StyleKeys.MIX_BLEND_MODE))
    guard mode != node.blendMode, filters.indices.contains(mode), let view = node.view else { return }
    // Inline text of its own mode isn't merged into its parent's.
    if (mode == 0) != (node.blendMode == 0), let text = node.parent?.view as? MasonText { text.requestLayout() }
    node.blendMode = mode
    view.backingLayer.compositingFilter = filters[mode]
    node.style.syncSiblingBlend(view.backingLayer)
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
    if isIsolated(element.node) || numbered(element.node) { return true }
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
  /// Everything that paints over plain boxes, looked at when one of the candidates is lifted.
  private static let ordered = NSHashTable<MasonNode>.weakObjects()
  private static var hasLifted = false

  /// Whether a view is moving between its parent and the context it paints in.
  private(set) static var isMoving = false

  static func moving(_ move: () -> Void) {
    let was = isMoving
    isMoving = true
    move()
    isMoving = was
  }

  private struct Placement {
    let node: MasonNode
    let view: UIView
    let home: UIView
    let natural: CGPoint
    /// The element it stacks in, and what it is written in as a subview of that.
    let host: UIView
    let branch: UIView
    let frame: CGRect

    /// The box with what overflows it.
    var reach: CGRect {
      let content = node.computedLayout.contentSize
      let scale = CGFloat(NSCMason.scale)
      return CGRect(
        x: frame.minX, y: frame.minY,
        width: max(frame.width, CGFloat(content.width) / scale), height: max(frame.height, CGFloat(content.height) / scale))
    }
  }

  /// Puts boxes that blend, or have a z-index and reach outside their parent, in the element they stack in,
  /// and with them the boxes there that they overlap.
  static func settle(_ root: MasonNode) {
    guard candidates.count > 0 else { return }
    var lifted: [Placement] = []
    var rest: [Placement] = []
    func sort(_ node: MasonNode) {
      guard node.getRootNode() === root, let view = node.view else { return }
      // Its parent may have become a flex or grid container.
      syncOrder(node, view)
      if node.style.position == .Fixed || order(node, view) == 0 {
        if node.isLifted { lower(node, view) }
        return
      }
      guard node.style.position != .Sticky, !view.isHidden, node.parent != nil else { return }
      guard let (placement, leaves) = plan(node, view) else {
        if node.isLifted { lower(node, view) }
        return
      }
      if leaves { lifted.append(placement) } else { rest.append(placement) }
    }
    candidates.allObjects.forEach(sort)
    if !lifted.isEmpty || hasLifted {
      for node in ordered.allObjects where !candidates.contains(node) { sort(node) }
    }
    var next = 0
    while next < lifted.count {
      let box = lifted[next]
      let split = rest.partition { $0.host === box.host && $0.reach.intersects(box.reach) }
      lifted += rest[split...]
      rest.removeSubrange(split...)
      next += 1
    }
    for box in rest where box.node.isLifted { lower(box.node, box.view) }
    lifted.forEach(place)
    hasLifted = !lifted.isEmpty
  }

  private static func plan(_ node: MasonNode, _ view: UIView) -> (Placement, leaves: Bool)? {
    guard let home = node.isLifted ? node.fixedOriginalSuperview : view.superview else { return nil }
    if home is MasonText && !node.isOutOfFlowBox { return nil }
    let natural = node.isLifted ? node.liftedOrigin : layoutFrame(view).origin
    var frame = CGRect(origin: natural, size: view.bounds.size)
    let z = numbered(node) ? node.style.zIndex : 0
    // Behind its parent's background, mixed with what is around it, or somewhere its parent isn't.
    var leaves = z < 0 || node.blendMode != 0
    var at = home
    var branch = view
    while let element = at as? MasonElement, !isContext(at, element), !confines(element), element.node.parent != nil,
          let parent = at.superview, parent is MasonElement {
      if !leaves && z != 0 { leaves = !at.bounds.insetBy(dx: -0.5, dy: -0.5).contains(frame) }
      let origin = layoutFrame(at).origin
      frame.origin.x += origin.x
      frame.origin.y += origin.y
      branch = at
      at = parent
    }
    guard at !== home, at is MasonUIView || at is Scroll else { return nil }
    return (Placement(node: node, view: view, home: home, natural: natural, host: at, branch: branch, frame: frame), leaves)
  }

  private static func place(_ box: Placement) {
    let node = box.node
    let view = box.view
    if view.superview !== box.host {
      moving {
        node.fixedOriginalSuperview = box.home
        node.liftedOrigin = box.natural
        node.isLifted = true
        insert(view, node, after: box.branch, in: box.host)
      }
      MasonPositioning.lifted(node, view)
    } else {
      moving { insert(view, node, after: box.branch, in: box.host) }
    }
    move(view, to: box.frame.origin)
    node.style.updateShadowLayer(for: CGRect(origin: .zero, size: view.bounds.size))
  }

  // Boxes with the same z-index paint in document order.
  private static func insert(_ view: UIView, _ node: MasonNode, after branch: UIView, in host: UIView) {
    let siblings = host.subviews.filter { $0 !== view }
    guard var at = siblings.firstIndex(of: branch) else { return host.addSubview(view) }
    while at + 1 < siblings.count, let next = (siblings[at + 1] as? MasonElement)?.node, next.isLifted, precedes(next, node) { at += 1 }
    if view.superview === host, host.subviews.count > at + 1, host.subviews[at + 1] === view { return }
    host.insertSubview(view, aboveSubview: siblings[at])
  }

  private static func precedes(_ a: MasonNode, _ b: MasonNode) -> Bool {
    func path(_ node: MasonNode) -> [Int] {
      var path: [Int] = []
      var at = node
      while let parent = at.layoutParent {
        path.append(parent.children.firstIndex { $0 === at } ?? 0)
        at = parent
      }
      return path.reversed()
    }
    return path(a).lexicographicallyPrecedes(path(b))
  }

  /// Where the subview that would be at `index` goes among the lifted boxes in `host`.
  static func subviewIndex(_ index: Int, in host: UIView) -> Int {
    guard candidates.count > 0 else { return index }
    var left = index
    for (at, subview) in host.subviews.enumerated() where (subview as? MasonElement)?.node.isLifted != true {
      if left == 0 { return at }
      left -= 1
    }
    return host.subviews.count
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
