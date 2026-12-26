//
//  MasonScroll.swift
//  Mason
//
//  Created by Osei Fortune on 16/08/2025.
//
#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

@objc(MasonScroll)
@objcMembers
public class Scroll: UIScrollView, UIScrollViewDelegate,MasonEventTarget, MasonElement, MasonElementObjc, StyleChangeListener {
  func onStyleChange(_ low: UInt64, _ high: UInt64) {
    if isScrollHandlingStyleChange { return }
    isScrollHandlingStyleChange = true
    defer { isScrollHandlingStyleChange = false }

    MasonNode.invalidateDescendantTextViews(inheritedBy: node, low, high)
  }

  // Same as MasonUIView.didMoveToSuperview -- see the reasoning there. Regular
  // view composition attaches through UIKit's generic addViewAt/insertSubview,
  // which never sets `node.parent`, and text descendants may have cached their
  // default attributes while this subtree was still unreachable from its
  // ancestor, so CSS inheritance resolved to nothing.
  public override func didMoveToSuperview() {
    super.didMoveToSuperview()
    guard !MasonStacking.isMoving, let sv = superview as? MasonElement else { return }
    // A fixed box moved into its containing block keeps its tree parent.
    if node.layoutParent !== sv.node && node.fixedOriginalSuperview == nil {
      node.parent = sv.node
    }
    MasonNode.invalidateDescendantDefaultAttributes(node)
    if !style.inBatch {
      invalidateLayout()
    }
  }

  public override func draw(_ rect: CGRect) {

    let hasBackground = style.mBackground.color != nil || !style.mBackground.layers.isEmpty
    let hasBoxShadow = !style.boxShadows.isEmpty
    let hasBorder = style.mBorderRender.hasVisibleBorder || style.hasBorderImage

    // Early-out: skip all CoreGraphics work for plain views with no decoration
    guard hasBackground || hasBoxShadow || hasBorder else { return }

    guard let context = UIGraphicsGetCurrentContext() else {
      return
    }

    if style.drawTableBackdrop(on: self, in: context) { return }

    style.mBorderRender.resolve(for: bounds)
    let hasRadii = style.mBorderRender.hasRadii()

    // Outset shadows are handled by MasonShadowLayer

    // Block 1: Background across the full border box (border drawn on top), like
    // MasonUIView, so background-clip/origin insets resolve from the real box.
    if hasBackground {
      // Expand by a fractional device pixel to avoid 1px hairline gaps
      let expand: CGFloat = 1.0 / CGFloat(NSCMason.scale)
      let innerRect = bounds.insetBy(dx: -expand, dy: -expand)

      context.saveGState()
      if hasRadii {
        let innerPath = style.mBorderRender.getClipPath(rect: innerRect, radius: style.mBorderRender.radius)
        context.addPath(innerPath.cgPath)
        context.clip()
      }
      style.mBackground.draw(on: self, in: context, rect: innerRect)
      context.restoreGState()
    }

    // Inset box shadows (render on top of background)
    if hasBoxShadow {
      style.mBoxShadowRenderer.drawInsetShadows(in: context, rect: bounds, borderRenderer: style.mBorderRender)
    }

    // Border drawn OUTSIDE any clip scope so strokes aren't clipped
    if hasBorder {
      style.mBorderRender.draw(in: context, rect: bounds)
    }

    style.applyResolvedFilter(in: context, rect: bounds, view: self)
  }

  public override func layoutSubviews() {
    // UIScrollView scrolls by moving bounds.origin, which would carry a CSS mask
    // along with the content; keep it on the element box.
    (backingLayer.mask as? MasonMaskLayer)?.follow(viewBounds: bounds)

    if isApplyingLayout {
      super.layoutSubviews()
      return
    }

    isApplyingLayout = true
    isInLayout = true  // MasonElement associated-object — seen by autoComputeIfRoot
    defer {
      isApplyingLayout = false
      isInLayout = false
    }

    super.layoutSubviews()

    // Only update shadow layer / recompute if bounds actually changed
    if !bounds.equalTo(lastBounds) {
      style.updateShadowLayer(for: bounds)
      autoComputeIfRoot()
      lastBounds = bounds
    }
  }

  public let node: MasonNode
  public let mason: NSCMason

  public var uiView: UIView {
    return self
  }

  public var style: MasonStyle {
    return node.style
  }

  private var isApplyingLayout: Bool = false
  private var isScrollHandlingStyleChange: Bool = false
  private var lastBounds: CGRect = .null

  internal var canScroll: (Bool, Bool) {
    let flow = node.style.overflow
    let viewBounds = bounds.size

    var canScrollHorizontally: Bool = false
    var canScrollVertically: Bool = false

    switch flow.x {
    case .Scroll:
      canScrollHorizontally = true
    case .Auto:
      // Only scroll when content actually overflows
      canScrollHorizontally = contentSize.width > viewBounds.width
    case .Visible, .Hidden, .Clip:
      canScrollHorizontally = false
    }

    switch flow.y {
    case .Scroll:
      canScrollVertically = true
    case .Auto:
      canScrollVertically = contentSize.height > viewBounds.height
    case .Visible, .Hidden, .Clip:
      canScrollVertically = false
    }

    return (canScrollHorizontally, canScrollVertically)
  }

  init(mason doc: NSCMason) {
    node = doc.createNode()
    mason = doc
    super.init(frame: .zero)
    node.view = self
    self.delegate = self
    style.setStyleChangeListener(listener: self)
    isOpaque = false
    // Must always be true — changing this during touch processing corrupts
    // UIKit's gesture graph and causes UIGestureGraphEdge assertion failures.
    // Border-radius is painted manually in draw() so this doesn't affect visuals.
    clipsToBounds = true
  }

  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  private var lastContentOffset: CGPoint = .zero
  // position: sticky descendants of this scroll container — see MasonPositioning.swift.
  fileprivate lazy var stickyDescendants = NSHashTable<UIView>.weakObjects()

  func registerSticky(_ view: UIView) {
    stickyDescendants.add(view)
  }

  public func scrollViewWillBeginDragging(_ scrollView: UIScrollView) {
    lastContentOffset = scrollView.contentOffset
  }


  public func scrollViewDidScroll(_ scrollView: UIScrollView) {
    let (canScrollHorizontally, canScrollVertically) = canScroll

    var targetOffset = scrollView.contentOffset

    if !canScrollHorizontally {
        targetOffset.x = lastContentOffset.x
    }
    if !canScrollVertically {
        targetOffset.y = lastContentOffset.y
    }

    if targetOffset != scrollView.contentOffset {
        scrollView.contentOffset = targetOffset
    }

    lastContentOffset = targetOffset

    // local/fixed layers are positioned against the content or the window, so they repaint on scroll.
    if style.mBackground.needsRedrawOnScroll { setNeedsDisplay() }
    Background.invalidateFixedDescendants(self)

    MasonPositioning.recomputeSticky(scrollHost: self, descendants: stickyDescendants)
  }


  /// A child already in this node's tree isn't added again. Only a direct layout child is a
  /// subview; an inline run draws its members.
  private func attachExistingChild(_ view: UIView) -> Bool {
    let childNode = (view as? MasonElement)?.node ?? mason.nodeForView(view)
    guard childNode.parent === node else { return false }
    if childNode.layoutParent === node && view.superview == nil {
      node.suppressChildOperations { addSubview(view) }
    }
    return true
  }

  public func addView(_ view: UIView){
    if(view.superview == self){
      return
    }
    if attachExistingChild(view) { return }
    if(view is MasonElement){
      append((view as! MasonElement))
    }else {
      append(node: mason.nodeForView(view))
    }
  }

  public func addView(_ view: UIView, at: Int){
    if(view.superview == self){
      return
    }
    if attachExistingChild(view) { return }

    if(view is MasonElement){
      node.addChildAt((view as! MasonElement).node, at)
    }else {
      node.addChildAt(mason.nodeForView(view), at)
    }
  }

  // Inverse of addView — unlink the mason node so removals don't orphan it.
  public func removeView(_ view: UIView) {
    let childNode = (view as? MasonElement)?.node ?? mason.nodeForView(view)
    _ = node.removeChild(childNode)
  }

  public func removeView(at index: Int) {
    _ = node.removeChildAt(index: index)
  }


  func checkAndUpdateStyle() {
      if (!node.inBatch) {
        node.style.updateNativeStyle()
      }
  }

  @objc public func setSize(_ width: Float,_  height: Float) {
      node.style.size = MasonSize(
          MasonDimension.Points(width),
          MasonDimension.Points(height)
      )
      checkAndUpdateStyle()
  }

}
