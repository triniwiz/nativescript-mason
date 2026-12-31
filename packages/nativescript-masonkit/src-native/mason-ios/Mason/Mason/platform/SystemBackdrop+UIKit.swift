#if canImport(UIKit)
import UIKit

final class SystemBackdropView: UIVisualEffectView {
  var clipPath: (() -> UIBezierPath?)?

  init(radius: CGFloat, appearance: CSSFilters.SystemAppearance) {
    super.init(effect: UIBlurEffect(style: SystemBackdropView.style(for: radius)))
    switch appearance {
    case .automatic: break
    case .light: overrideUserInterfaceStyle = .light
    case .dark: overrideUserInterfaceStyle = .dark
    }
    isUserInteractionEnabled = false
    layer.name = CSSFilters.backdropLayerName
  }

  required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

  static func style(for radius: CGFloat) -> UIBlurEffect.Style {
    #if os(tvOS)
    return .regular
    #else
    switch radius {
    case ..<10: return .systemUltraThinMaterial
    case ..<25: return .systemThinMaterial
    case ..<40: return .systemMaterial
    default: return .systemThickMaterial
    }
    #endif
  }

  override func layoutSubviews() {
    super.layoutSubviews()
    guard let path = clipPath?() else {
      if mask != nil { mask = nil }
      return
    }
    let clip = mask ?? UIView()
    let shape = clip.layer.sublayers?.first as? CAShapeLayer ?? CAShapeLayer()
    if shape.superlayer == nil { clip.layer.addSublayer(shape) }
    clip.frame = bounds
    shape.path = path.cgPath
    if mask == nil { mask = clip }
  }
}
#endif
