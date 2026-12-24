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

  /// Content extent of a scroll host, at least its viewport.
  private static func scrollExtent(_ host: UIView) -> CGSize {
    var size = host.bounds.size
    if let scroll = host as? UIScrollView {
      size.width = max(size.width, scroll.contentSize.width)
      size.height = max(size.height, scroll.contentSize.height)
    } else if let mv = host as? MasonUIView {
      size.width = max(size.width, mv.contentSize.width)
      size.height = max(size.height, mv.contentSize.height)
    }
    return size
  }

  /// `side` 0 left, 1 right, 2 top, 3 bottom: a calc() inset is resolved by mason-core.
  private static func resolvedInset(_ style: MasonStyle, _ side: Int, _ v: MasonLengthPercentageAuto, relativeTo dimension: CGFloat) -> CGFloat? {
    switch v {
    case .Auto: return nil
    case .Zero: return 0
    // Lengths are device pixels; the scroller works in points.
    case .Points(let p): return CGFloat(p) / CGFloat(NSCMason.scale)
    case .Percent(let p):
      if style.getInt8(StyleKeys.INSET_LEFT_TYPE + side) == StyleKeys.CALC_TYPE {
        let length = style.getFloat(StyleKeys.INSET_LEFT_CALC_LENGTH + side * 4)
        return CGFloat(mason_css_resolve_calc(p, length, Float(dimension) * NSCMason.scale) / NSCMason.scale)
      }
      // A percentage is stored as a fraction.
      return dimension * CGFloat(p)
    }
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
        original.addSubview(view)
      }
    }
  }

  // MARK: - Sticky

  // Walks the native superview chain, not Mason's node-parent chain, which other mounted screens can corrupt.
  private static func nearestScrollAncestor(of view: UIView) -> UIView? {
    var current = view.superview
    while let v = current {
      if isScrollContainer(v) {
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
    node.stickyViewSize = frame.size
    // A direct child of the scroller is held within its whole scrollable area.
    node.stickyContainingBlockRect = parentView === host
      ? CGRect(origin: .zero, size: scrollExtent(host))
      : CGRect(origin: origin(of: parentView, in: host), size: parentView.bounds.size)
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

  // Shift off natural position to hold the inset, clamped within the containing block.
  private static func stickyDelta(node: MasonNode, host: UIView) -> CGPoint {
    let viewport = host.bounds
    let natural = node.stickyNaturalOrigin
    let size = node.stickyViewSize
    let cb = node.stickyContainingBlockRect
    let inset = node.style.inset

    var dy: CGFloat = 0
    if let top = resolvedInset(node.style, 2, inset.top, relativeTo: cb.height) {
      let minY = viewport.origin.y + top
      if natural.y < minY { dy = minY - natural.y }
    } else if let bottom = resolvedInset(node.style, 3, inset.bottom, relativeTo: cb.height) {
      let maxY = viewport.origin.y + viewport.height - bottom - size.height
      if natural.y > maxY { dy = maxY - natural.y }
    }
    let minDy = cb.minY - natural.y
    let maxDy = cb.maxY - size.height - natural.y
    dy = max(minDy, min(dy, maxDy))

    var dx: CGFloat = 0
    if let left = resolvedInset(node.style, 0, inset.left, relativeTo: cb.width) {
      let minX = viewport.origin.x + left
      if natural.x < minX { dx = minX - natural.x }
    } else if let right = resolvedInset(node.style, 1, inset.right, relativeTo: cb.width) {
      let maxX = viewport.origin.x + viewport.width - right - size.width
      if natural.x > maxX { dx = maxX - natural.x }
    }
    let minDx = cb.minX - natural.x
    let maxDx = cb.maxX - size.width - natural.x
    dx = max(minDx, min(dx, maxDx))

    return CGPoint(x: dx, y: dy)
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
