//
//  SystemBackdrop+UIKit.swift
//  Mason
//
//  `-mason-backdrop: system`: a backdrop-filter blur drawn by the system.
//

#if canImport(UIKit)
import UIKit

final class SystemBackdropView: UIVisualEffectView {
  var clipPath: (() -> UIBezierPath?)?

  init(radius: CGFloat, appearance: UIUserInterfaceStyle) {
    super.init(effect: UIBlurEffect(style: SystemBackdropView.style(for: radius)))
    overrideUserInterfaceStyle = appearance
    isUserInteractionEnabled = false
    autoresizingMask = [.flexibleWidth, .flexibleHeight]
    layer.name = CSSFilters.backdropLayerName
  }

  required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

  /// The system has no radius, only thicker and thinner materials.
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
    // An effect view loses its blur under a layer mask, but takes a view.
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
