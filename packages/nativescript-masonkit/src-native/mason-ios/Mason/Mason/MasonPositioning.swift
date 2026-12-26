//
//  MasonPositioning.swift
//  Mason
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

enum MasonPositioning {

  // MARK: - Shared

  static func rootView(of node: MasonNode) -> UIView? {
    let root = node.getRootNode()
    if root.type == .document {
      return (root.document?.documentElement as? MasonElement)?.uiView
    }
    return root.view
  }

  // `MasonUIView.isScrollContainer` is true for most plain divs; check the actual overflow instead.
  static func isScrollContainer(_ view: UIView) -> Bool {
    if view is Scroll { return true }
    guard let element = view as? MasonElement else { return false }
    let overflow = element.style.overflow
    return overflow.x == .Scroll || overflow.x == .Auto || overflow.y == .Scroll || overflow.y == .Auto
  }

  private static func hidesOverflow(_ view: UIView) -> Bool {
    guard let overflow = (view as? MasonElement)?.style.overflow else { return false }
    return overflow.x == .Hidden || overflow.y == .Hidden
  }

  /// `view`'s origin in `host`'s content space, ignoring scroll offsets; zero when `view` is `host`.
  static func origin(of view: UIView, in host: UIView) -> CGPoint {
    var origin = CGPoint.zero
    var current: UIView? = view
    while let cur = current, cur !== host {
      origin.x += cur.frame.origin.x
      origin.y += cur.frame.origin.y
      current = cur.superview
    }
    return origin
  }

  /// `base`, given in `view.superview`'s space, moved into `host`'s content space.
  static func accumulateOrigin(_ base: CGPoint, from view: UIView, upTo host: UIView) -> CGPoint {
    guard let parent = view.superview else { return base }
    let offset = origin(of: parent, in: host)
    return CGPoint(x: base.x + offset.x, y: base.y + offset.y)
  }

  // MARK: - Fixed

  // `fixed`'s containing block: the tree root's nearest non-scrolling ancestor.
  static func fixedHost(for node: MasonNode) -> UIView? {
    guard let rootView = rootView(of: node) else { return nil }
    if isScrollContainer(rootView), let superview = rootView.superview {
      return superview
    }
    return rootView
  }

  // Reparents to the fixed host once, then rewrites `frame` from root-relative to the host's space.
  static func applyFixed(node: MasonNode, view: UIView, frame: inout CGRect) {
    // A detached fixed box is its own root (or sits above its host): nothing to escape to.
    guard node.parent != nil, let host = fixedHost(for: node), let rootView = rootView(of: node),
          host !== view, !host.isDescendant(of: view) else {
      clearPositioning(node: node, view: view)
      return
    }
    if view.superview !== host {
      if node.fixedOriginalSuperview == nil {
        node.fixedOriginalSuperview = view.superview
      }
      host.addSubview(view)
      if hasAncestor(node, where: { $0.hasClickGesture }) { (view as? MasonEventTarget)?.ensureClickGesture() }
    }
    host.bringSubviewToFront(view)
    node.fixedRootOrigin = frame.origin
    fixedViews.add(view)
    let offset = origin(of: rootView, in: host)
    frame.origin.x += offset.x
    frame.origin.y += offset.y
  }

  // Views placed by applyFixed, so rootDidMove can find them.
  private static let fixedViews = NSHashTable<UIView>.weakObjects()

  // The host keeps its place when the root moves (e.g. NativeScript lays the page
  // out below the action bar after mason's layout), so re-offset fixed boxes.
  static func rootDidMove(_ root: UIView) {
    guard fixedViews.count > 0 else { return }
    for case let view as UIView in fixedViews.allObjects {
      guard let element = view as? MasonElement, element.node.style.position == .Fixed,
            rootView(of: element.node) === root, let host = view.superview else { continue }
      let offset = origin(of: root, in: host)
      let target = CGPoint(x: element.node.fixedRootOrigin.x + offset.x, y: element.node.fixedRootOrigin.y + offset.y)
      if view.transform.isIdentity && CATransform3DIsIdentity(view.backingLayer.transform) {
        if view.frame.origin != target { view.frame.origin = target }
      } else {
        let center = CGPoint(x: target.x + view.bounds.width / 2, y: target.y + view.bounds.height / 2)
        if view.center != center { view.center = center }
      }
    }
  }

  private static func hasAncestor(_ node: MasonNode, where matches: (MasonNode) -> Bool) -> Bool {
    var current = node.parent
    while let n = current {
      if matches(n) { return true }
      current = n.parent
    }
    return false
  }

  /// A tap on a fixed box doesn't reach the views around its place in the tree, so the box sends the click.
  static func clickListenerAdded(_ added: MasonNode) {
    guard fixedViews.count > 0 else { return }
    for case let element as MasonEventTarget in fixedViews.allObjects where hasAncestor(element.node, where: { $0 === added }) {
      element.ensureClickGesture()
    }
  }

  /// A `display: none` subtree hides its fixed boxes too; laying them out again shows them.
  static func subtreeHidden(_ hidden: MasonNode) {
    guard fixedViews.count > 0 else { return }
    for case let view as UIView in fixedViews.allObjects {
      var current = (view as? MasonElement)?.node
      while let n = current, n !== hidden { current = n.parent }
      if current != nil { view.isHidden = true }
    }
  }

  /// A removed subtree takes its fixed boxes back out of their hosts.
  static func subtreeDetached(_ removed: MasonNode) {
    guard fixedViews.count > 0 else { return }
    for case let view as UIView in fixedViews.allObjects {
      guard let element = view as? MasonElement else { continue }
      var current: MasonNode? = element.node
      while let n = current, n !== removed { current = n.parent }
      guard current != nil else { continue }
      // The removed root itself leaves the tree; a descendant goes back to its tree parent.
      if element.node === removed { element.node.fixedOriginalSuperview = nil }
      let original = element.node.fixedOriginalSuperview
      clearPositioning(node: element.node, view: view)
      if original == nil { view.removeFromSuperview() }
    }
  }

  // Undoes applyFixed once a node stops being fixed.
  static func clearPositioning(node: MasonNode, view: UIView) {
    node.stickyScrollHost = nil
    if fixedViews.count > 0 { fixedViews.remove(view) }
    if let original = node.fixedOriginalSuperview {
      node.fixedOriginalSuperview = nil
      if view.superview !== original {
        let siblings = node.layoutParent?.children.prefix { $0 !== node } ?? []
        let before = siblings.last { $0.view?.superview === original }?.view
        if let before { original.insertSubview(view, aboveSubview: before) } else { original.insertSubview(view, at: 0) }
      }
    }
  }

  // MARK: - Sticky

  // Walks the native superview chain, not Mason's node-parent chain, which other mounted screens can corrupt.
  private static func nearestScrollAncestor(of view: UIView) -> UIView? {
    var current = view.superview
    while let v = current {
      if isScrollContainer(v) || hidesOverflow(v) {
        return v
      }
      current = v.superview
    }
    return nil
  }

  // Captures a sticky node's natural position, registers it, and applies its current offset.
  static func captureSticky(node: MasonNode, view: UIView, frame: inout CGRect) {
    guard let host = nearestScrollAncestor(of: view), let parentView = view.superview else {
      node.stickyScrollHost = nil
      node.isStickyEngaged = false
      return
    }

    node.stickyLocalOrigin = frame.origin
    node.stickyNaturalOrigin = accumulateOrigin(frame.origin, from: view, upTo: host)
    node.stickyScrollHost = host

    if let scroll = host as? Scroll {
      scroll.registerSticky(view)
    } else if let mv = host as? MasonUIView {
      mv.registerSticky(view)
    }

    let delta = stickyDelta(node: node, host: host)
    frame.origin.x += delta.x
    frame.origin.y += delta.y
    updateEngagement(node: node, view: view, delta: delta)
  }

  // Called on scroll: recomputes every registered sticky descendant's offset.
  static func recomputeSticky(scrollHost: UIView, descendants: NSHashTable<UIView>) {
    for case let view as UIView in descendants.allObjects {
      guard let element = view as? MasonElement else { continue }
      let node = element.node
      guard node.style.position == .Sticky, node.stickyScrollHost === scrollHost else { continue }
      let delta = stickyDelta(node: node, host: scrollHost)
      let newOrigin = CGPoint(x: node.stickyLocalOrigin.x + delta.x, y: node.stickyLocalOrigin.y + delta.y)
      if view.frame.origin != newOrigin {
        view.frame.origin = newOrigin
      }
      updateEngagement(node: node, view: view, delta: delta)
    }
  }

  // Shift off its natural position that holds the box in the host's sight and in its own parent.
  private static func stickyDelta(node: MasonNode, host: UIView) -> CGPoint {
    guard let scroller = (host as? MasonElement)?.node else { return .zero }
    let scale = CGFloat(NSCMason.scale)
    let natural = node.stickyNaturalOrigin
    let offset = host.bounds.origin
    var by: [Float] = [0, 0]
    _ = mason_node_sticky_shift(node.mason.nativePtr, node.nativePtr, scroller.nativePtr,
                                Float(natural.x * scale), Float(natural.y * scale),
                                Float(offset.x * scale), Float(offset.y * scale), nil, &by)
    return CGPoint(x: CGFloat(by[0]) / scale, y: CGFloat(by[1]) / scale)
  }

  private static func updateEngagement(node: MasonNode, view: UIView, delta: CGPoint) {
    let engaged = delta.x != 0 || delta.y != 0
    if engaged != node.isStickyEngaged {
      node.isStickyEngaged = engaged
      if engaged, let superview = view.superview {
        superview.bringSubviewToFront(view)
      }
    }
  }
}
