//
//  Hover+Catalyst.swift
//  Mason
//

#if targetEnvironment(macCatalyst)
import AppKit
import UIKit

/// CSS `cursor` and `title` tooltips, looked up under the pointer so inline text elements have them too.
@objc(MasonHover)
final class MasonHover: NSObject, UIToolTipInteractionDelegate {
  static let shared = MasonHover()
  private var windows = NSHashTable<UIWindow>.weakObjects()
  private var changedCursor = false

  func start() {
    guard windows.count == 0 else { return }
    NotificationCenter.default.addObserver(self, selector: #selector(windowShown), name: UIWindow.didBecomeVisibleNotification, object: nil)
    for case let scene as UIWindowScene in UIApplication.shared.connectedScenes {
      scene.windows.forEach(follow)
    }
  }

  @objc private func windowShown(_ note: Notification) {
    if let window = note.object as? UIWindow { follow(window) }
  }

  private func follow(_ window: UIWindow) {
    guard !windows.contains(window) else { return }
    windows.add(window)
    let hover = UIHoverGestureRecognizer(target: self, action: #selector(hovered))
    hover.cancelsTouchesInView = false
    window.addGestureRecognizer(hover)
    let tips = UIToolTipInteraction()
    tips.delegate = self
    window.addInteraction(tips)
  }

  @objc private func hovered(_ hover: UIHoverGestureRecognizer) {
    guard let window = hover.view as? UIWindow else { return }
    let ended = hover.state == .ended || hover.state == .cancelled
    let at = hover.location(in: window)
    let name = ended ? nil : Self.nearest(in: window, at: at) { $0.masonCursor }?.value ?? Self.textCursor(in: window, at: at)
    guard name != nil || changedCursor else { return }
    changedCursor = name != nil
    Self.cursor(name).set()
  }

  private static func textCursor(in window: UIWindow, at point: CGPoint) -> String? {
    guard MasonTextSelection.used, let hit = window.hitTest(point, with: nil), hit is MasonText,
          let node = MasonPointerDispatch.target(hitView: hit, point: window.convert(point, to: hit)) else { return nil }
    return MasonTextSelection.isSelectable(node) ? "text" : nil
  }

  func toolTipInteraction(_ interaction: UIToolTipInteraction, configurationAt point: CGPoint) -> UIToolTipConfiguration? {
    guard let window = interaction.view as? UIWindow,
          let (view, title) = Self.nearest(in: window, at: point, { $0.masonTitle }) else { return nil }
    guard view.window != nil else { return UIToolTipConfiguration(toolTip: title) }
    return UIToolTipConfiguration(toolTip: title, in: view.convert(view.bounds, to: window))
  }

  static func nearest(in root: UIView, at point: CGPoint, _ get: (UIView) -> String?) -> (view: UIView, value: String)? {
    guard let hit = root.hitTest(point, with: nil) else { return nil }
    var node = MasonPointerDispatch.target(hitView: hit, point: root.convert(point, to: hit))
    while let current = node, let view = current.view, view !== hit {
      if let value = get(view) { return (view, value) }
      node = current.parent
    }
    var view: UIView? = hit
    while let current = view {
      if let value = get(current) { return (current, value) }
      view = current.superview
    }
    return nil
  }

  static func cursor(_ name: String?) -> NSCursor {
    switch name {
    case "pointer": return .pointingHand
    case "text": return .iBeam
    case "vertical-text": return .iBeamCursorForVerticalLayout
    case "crosshair", "cell": return .crosshair
    case "grab": return .openHand
    case "grabbing", "move", "all-scroll": return .closedHand
    case "not-allowed", "no-drop": return .operationNotAllowed
    case "copy": return .dragCopy
    case "alias": return .dragLink
    case "context-menu": return .contextualMenu
    case "col-resize", "ew-resize", "e-resize", "w-resize": return .resizeLeftRight
    case "row-resize", "ns-resize", "n-resize", "s-resize": return .resizeUpDown
    default: return .arrow
    }
  }
}

private var cursorKey: UInt8 = 0
private var titleKey: UInt8 = 0

extension UIView {
  var masonCursor: String? { objc_getAssociatedObject(self, &cursorKey) as? String }
  var masonTitle: String? { objc_getAssociatedObject(self, &titleKey) as? String }

  /// A CSS keyword, or empty for a view that takes its parent's.
  @objc public func mason_setCursor(_ name: String) {
    objc_setAssociatedObject(self, &cursorKey, name.isEmpty ? nil : name, .OBJC_ASSOCIATION_COPY_NONATOMIC)
    MasonHover.shared.start()
  }

  @objc public func mason_setTitle(_ title: String) {
    objc_setAssociatedObject(self, &titleKey, title.isEmpty ? nil : title, .OBJC_ASSOCIATION_COPY_NONATOMIC)
    MasonHover.shared.start()
  }
}
#endif
