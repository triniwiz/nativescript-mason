#if !canImport(UIKit)
import AppKit

final class SystemBackdropView: NSVisualEffectView {
  var clipPath: (() -> UIBezierPath?)?

  init(radius: CGFloat, appearance: CSSFilters.SystemAppearance) {
    super.init(frame: .zero)
    blendingMode = .withinWindow
    material = .popover
    state = .active
    switch appearance {
    case .automatic: break
    case .light: self.appearance = NSAppearance(named: .aqua)
    case .dark: self.appearance = NSAppearance(named: .darkAqua)
    }
    backingLayer.name = CSSFilters.backdropLayerName
  }

  required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

  override var isFlipped: Bool { true }

  override func hitTest(_ point: NSPoint) -> NSView? { nil }

  override func layout() {
    super.layout()
    guard bounds.width > 0, bounds.height > 0, let path = clipPath?() else {
      if maskImage != nil { maskImage = nil }
      return
    }
    maskImage = NSImage(size: bounds.size, flipped: true) { _ in
      NSColor.black.setFill()
      path.fill()
      return true
    }
  }
}
#endif
