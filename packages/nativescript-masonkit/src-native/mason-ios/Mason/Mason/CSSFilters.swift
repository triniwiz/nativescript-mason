//
//  CSSFilters.swift
//  Mason
//
//  Created by Osei Fortune on 20/11/2025.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif
import CoreImage
import CoreImage.CIFilterBuiltins
import Metal

public class CSSFilters {
  /// The sublayer a backdrop-filter paints into, at the bottom of the view's layer.
  static let backdropLayerName = "_mason_backdrop_layer"
  
  enum Filter {
    case blur(radius: CGFloat)
    case brightness(value: CGFloat)
    case contrast(value: CGFloat)
    case saturate(value: CGFloat)
    case hueRotate(degrees: CGFloat)
    case invert(amount: CGFloat)
    case opacity(amount: CGFloat)
    case sepia(amount: CGFloat)
    case grayscale(amount: CGFloat)
    case dropShadow(offsetX: CGFloat, offsetY: CGFloat, blur: CGFloat, color: UIColor)
  }
  
  
  private static var device: MTLDevice?
  private static var ciContext: CIContext?

  // Shared color space — avoids CGColorSpaceCreateDeviceRGB() allocation per texture/image creation
  private static let deviceRGB = CGColorSpaceCreateDeviceRGB()

  private static func createCIImageFromLayerContents(view: UIView, scale: CGFloat, excludeLayer: CALayer?) -> CIImage? {
    // Only use fast path if:
    // 1. Layer has direct contents (CGImage)
    // 2. No sublayers (except our filter layer)
    // 3. No transforms on the view
    // 4. No corner radius or other layer effects
    let sublayersExcludingFilter = view.backingLayer.sublayers?.filter { $0 !== excludeLayer }
    guard let contents = view.backingLayer.contents,
          sublayersExcludingFilter == nil || sublayersExcludingFilter?.isEmpty == true,
          view.transform.isIdentity,
          view.backingLayer.cornerRadius == 0,
          view.backingLayer.borderWidth == 0,
          CFGetTypeID(contents as CFTypeRef) == CGImage.typeID else {
      return nil
    }
    
    let cgImage = contents as! CGImage
    let imageWidth = CGFloat(cgImage.width)
    let imageHeight = CGFloat(cgImage.height)
    
    let targetWidth = view.bounds.width * scale
    let targetHeight = view.bounds.height * scale
    
    guard imageWidth > 0 && imageHeight > 0 && targetWidth > 0 && targetHeight > 0 else { return nil }
    
    var ciImage = CIImage(cgImage: cgImage)
    
    let contentMode = view.contentMode
    
    let imageAspect = imageWidth / imageHeight
    let targetAspect = targetWidth / targetHeight
    
    var scaleX: CGFloat = 1
    var scaleY: CGFloat = 1
    var offsetX: CGFloat = 0
    var offsetY: CGFloat = 0
    
    switch contentMode {
    case .scaleToFill:
      scaleX = targetWidth / imageWidth
      scaleY = targetHeight / imageHeight
      
    case .scaleAspectFit:
      let fitScale: CGFloat
      if imageAspect > targetAspect {
        fitScale = targetWidth / imageWidth
      } else {
        fitScale = targetHeight / imageHeight
      }
      scaleX = fitScale
      scaleY = fitScale
      let scaledWidth = imageWidth * fitScale
      let scaledHeight = imageHeight * fitScale
      offsetX = (targetWidth - scaledWidth) / 2
      offsetY = (targetHeight - scaledHeight) / 2
      
    case .scaleAspectFill:
      let fillScale: CGFloat
      if imageAspect > targetAspect {
        fillScale = targetHeight / imageHeight
      } else {
        fillScale = targetWidth / imageWidth
      }
      scaleX = fillScale
      scaleY = fillScale
      let scaledWidth = imageWidth * fillScale
      let scaledHeight = imageHeight * fillScale
      offsetX = (targetWidth - scaledWidth) / 2
      offsetY = (targetHeight - scaledHeight) / 2
      
    case .center:
      offsetX = (targetWidth - imageWidth) / 2
      offsetY = (targetHeight - imageHeight) / 2
      
    case .top:
      offsetX = (targetWidth - imageWidth) / 2
      offsetY = targetHeight - imageHeight
      
    case .bottom:
      offsetX = (targetWidth - imageWidth) / 2
      offsetY = 0
      
    case .left:
      offsetX = 0
      offsetY = (targetHeight - imageHeight) / 2
      
    case .right:
      offsetX = targetWidth - imageWidth
      offsetY = (targetHeight - imageHeight) / 2
      
    case .topLeft:
      offsetX = 0
      offsetY = targetHeight - imageHeight
      
    case .topRight:
      offsetX = targetWidth - imageWidth
      offsetY = targetHeight - imageHeight
      
    case .bottomLeft:
      offsetX = 0
      offsetY = 0
      
    case .bottomRight:
      offsetX = targetWidth - imageWidth
      offsetY = 0
      
    case .redraw:
      return nil
      
    @unknown default:
      return nil
    }
    
    var transform = CGAffineTransform.identity
    transform = transform.scaledBy(x: scaleX, y: scaleY)
    transform = transform.translatedBy(x: offsetX / scaleX, y: offsetY / scaleY)
    
    ciImage = ciImage.transformed(by: transform)
    
    let targetRect = CGRect(x: 0, y: 0, width: targetWidth, height: targetHeight)
    ciImage = ciImage.cropped(to: targetRect)
    
    return ciImage
  }
  
  static func captureViewToCIImage(view: UIView, scale: CGFloat, excludeLayer: CALayer?) -> CIImage? {
    guard view.bounds.width > 0 && view.bounds.height > 0 else { return nil }
    
    if let fastImage = createCIImageFromLayerContents(view: view, scale: scale, excludeLayer: excludeLayer) {
      return fastImage
    }
    
    let wasHidden = excludeLayer?.isHidden ?? true
    excludeLayer?.isHidden = true
    
    view.layoutIfNeeded()
    
    let fmt = UIGraphicsImageRendererFormat()
    fmt.scale = scale
    fmt.opaque = false
    let renderer = UIGraphicsImageRenderer(bounds: view.bounds, format: fmt)
    let image = renderer.image { ctx in
      view.backingLayer.render(in: ctx.cgContext)
    }
    
    excludeLayer?.isHidden = wasHidden
    
    if let cg = image.cgImage {
      return CIImage(cgImage: cg)
    }
    return CIImage(image: image)
  }

  /// An element filter's output, shown from the superview's layer next to the element.
  final class FilterOutputLayer: CALayer {
    weak var owner: CSSFilter?
    /// Set once an element filter painted; until then there is nothing to sweep.
    static var anyCreated = false

    override func action(forKey event: String) -> CAAction? { NSNull() }
  }

  final class ReplacedElementMask: CALayer {
    var original: CALayer?
  }

  /// Where an element filter's output goes relative to the element.
  enum OutputPlacement: Equatable {
    /// Only the chain's drop shadows, under the element.
    case under
    /// The whole filtered element, over it.
    case over
  }

  public class CSSFilter: NSObject {
    let layer = FilterOutputLayer()
    var filters: [Filter]
    private weak var view: UIView?

    // MARK: - backdrop-filter live-render state
    private weak var backdropView: UIView?
    private var backdropRenderLayer: CALayer?
    private var systemBackdrop: SystemBackdropView?
    private var backdropClipPathProvider: (() -> UIBezierPath?)?
    private var backdropPaintObservations: [NSKeyValueObservation] = []

    // MARK: - element filter state
    /// The painted area in the view's local points, relative to its bounds origin.
    private var outputRegion: CGRect = .zero
    private var placement: OutputPlacement = .over
    private var replacesElement = false
    private var snapshot: LayerSnapshot?
    private var appliedAlpha: CGFloat?
    private var alphaBefore: CGFloat = 1

    public override init() {
      filters = []
      super.init()
      layer.owner = self
    }

    init(default filters: [Filter] = []) {
      self.filters = filters
      super.init()
      layer.owner = self
    }

    public func reset() {
      filters = []
      detachOutput()
      restoreViewAlpha()
      boundsObservation = nil
      contentsObservation = nil
      sublayersObservation = nil
      sublayerContentObservations.removeAll()
      view = nil
      tearDownBackdropRendering()
    }

    /// Stops live backdrop rendering and removes the render layer. Does not touch `filters`.
    private func tearDownBackdropRendering() {
      BackdropScheduler.shared.remove(self)
      backdropPaintObservations.removeAll()
      backdropRenderLayer?.removeFromSuperlayer()
      backdropRenderLayer = nil
      systemBackdrop?.removeFromSuperview()
      systemBackdrop = nil
      backdropClipPathProvider = nil
      snapshot = nil
      if let view = backdropView { BackdropPaint.sync(view.backingLayer) }
      backdropView = nil
    }

    public func parse(css: String, currentColor: UIColor = .black) {
      let isEmpty = filters.count == 0
      filters = CSSFilters.parse(css, currentColor: currentColor)
      if(!isEmpty && filters.count == 0){
        reset()
      }
    }

    /// Removes the element output layer; the view keeps rendering unfiltered.
    func detachOutput() {
      layer.removeFromSuperlayer()
      layer.contents = nil
      setReplacesElement(false)
      BackdropScheduler.shared.remove(self)
    }

    private func setReplacesElement(_ replaces: Bool) {
      if replaces {
        hideElement()
      } else if let view = view {
        showElement(view)
      }
      guard replaces != replacesElement else { return }
      replacesElement = replaces
      snapshot = nil
    }

    private func hideElement() {
      guard let view = view, !(view.backingLayer.mask is ReplacedElementMask) else { return }
      let hide = ReplacedElementMask()
      hide.original = view.backingLayer.mask
      setMask(view, hide)
    }

    private func showElement(_ view: UIView) {
      if let hide = view.backingLayer.mask as? ReplacedElementMask { setMask(view, hide.original) }
    }

    private func setMask(_ view: UIView, _ mask: CALayer?) {
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      view.backingLayer.mask = mask
      CATransaction.commit()
    }

    private func setViewAlpha(_ view: UIView, _ alpha: CGFloat) {
      if appliedAlpha == nil { alphaBefore = view.alpha }
      view.alpha = alpha
      appliedAlpha = alpha
    }

    private func restoreViewAlpha() {
      guard let alpha = appliedAlpha else { return }
      if let view = view, view.alpha == alpha { view.alpha = alphaBefore }
      appliedAlpha = nil
    }

    /// The layer the output lives in: the superview's, unless a CSS mask or clip-path has to clip it.
    private func outputHost(for view: UIView) -> CALayer {
      if view.backingLayer.mask is MasonMaskLayer { return view.backingLayer }
      return view.superview?.backingLayer ?? view.backingLayer
    }

    /// Keeps the output layer over (or under) the view, matching its box, transform and visibility.
    func syncOutputGeometry() {
      guard let view = view else { return }
      if replacesElement, layer.superlayer != nil, !(view.backingLayer.mask is MasonMaskLayer) { hideElement() }
      guard let host = layer.superlayer, host === outputHost(for: view) else {
        // Detached with the view, or the view moved: put the last output back next to it.
        if layer.contents != nil, !filters.isEmpty, view.superview != nil { installOutput(on: view) }
        return
      }
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      defer { CATransaction.commit() }
      let v = view.backingLayer
      let region = outputRegion.offsetBy(dx: v.bounds.minX, dy: v.bounds.minY)
      if host === v {
        if !CATransform3DIsIdentity(layer.transform) { layer.transform = CATransform3DIdentity }
        if layer.anchorPoint != CGPoint(x: 0.5, y: 0.5) { layer.anchorPoint = CGPoint(x: 0.5, y: 0.5) }
        if layer.frame != region { layer.frame = region }
        if layer.isHidden { layer.isHidden = false }
        if layer.opacity != 1 { layer.opacity = 1 }
        if host.sublayers?.last !== layer { host.addSublayer(layer) }
        return
      }
      let anchor = CGPoint(x: v.bounds.minX + v.anchorPoint.x * v.bounds.width,
                           y: v.bounds.minY + v.anchorPoint.y * v.bounds.height)
      let anchorPoint = CGPoint(x: region.width > 0 ? (anchor.x - region.minX) / region.width : 0.5,
                                y: region.height > 0 ? (anchor.y - region.minY) / region.height : 0.5)
      if layer.bounds != region { layer.bounds = region }
      if layer.anchorPoint != anchorPoint { layer.anchorPoint = anchorPoint }
      if layer.position != v.position { layer.position = v.position }
      if !CATransform3DEqualToTransform(layer.transform, v.transform) { layer.transform = v.transform }
      if layer.zPosition != v.zPosition { layer.zPosition = v.zPosition }
      if layer.isHidden != v.isHidden { layer.isHidden = v.isHidden }
      if layer.opacity != v.opacity { layer.opacity = v.opacity }
      if let subs = host.sublayers, let i = subs.firstIndex(where: { $0 === v }) {
        switch placement {
        case .over:
          if i + 1 >= subs.count || subs[i + 1] !== layer { host.insertSublayer(layer, above: v) }
        case .under:
          if i == 0 || subs[i - 1] !== layer { host.insertSublayer(layer, below: v) }
        }
      }
    }

    /// The element this filter paints for.
    var elementView: UIView? { view }

    private func installOutput(on view: UIView) {
      FilterOutputLayer.anyCreated = true
      let host = outputHost(for: view)
      if layer.superlayer !== host {
        layer.removeFromSuperlayer()
        if host === view.backingLayer {
          host.addSublayer(layer)
        } else if placement == .under {
          host.insertSublayer(layer, below: view.backingLayer)
        } else {
          host.insertSublayer(layer, above: view.backingLayer)
        }
      }
      layer.contentsScale = CGFloat(NSCMason.scale)
      syncOutputGeometry()
    }

    private var pendingInvalidate = false

    public func invalidate() {
      guard view != nil else { return }

      guard !pendingInvalidate else { return }
      pendingInvalidate = true

      // Defer to next run loop to ensure sublayers have finished rendering
      DispatchQueue.main.async { [weak self] in
        guard let self = self else { return }
        self.pendingInvalidate = false
        guard let view = self.view else { return }
        self.apply(to: view)
      }
    }

    private var boundsObservation: NSKeyValueObservation?
    private var contentsObservation: NSKeyValueObservation?
    private var sublayersObservation: NSKeyValueObservation?
    private var sublayerContentObservations: [NSKeyValueObservation] = []
    private var isApplying = false

    private func observeSublayerContents(layer: CALayer) {
      guard let sublayers = layer.sublayers else { return }
      for sublayer in sublayers {
        if sublayer === self.layer { continue }

        let observation = sublayer.observe(\.contents, options: [.new]) { [weak self] _, _ in
          guard let self = self, !self.isApplying, !CSSFilters.capturing else { return }
          self.invalidate()
        }
        sublayerContentObservations.append(observation)

        observeSublayerContents(layer: sublayer)
      }
    }

    private func setupSublayerObservation(for view: UIView) {
      sublayerContentObservations.removeAll()

      sublayersObservation = view.backingLayer.observe(\.sublayers, options: [.new]) { [weak self] layer, _ in
        guard let self = self, !self.isApplying else { return }
        self.sublayerContentObservations.removeAll()
        self.observeSublayerContents(layer: layer)
        self.invalidate()
      }

      observeSublayerContents(layer: view.backingLayer)
    }

    public func apply(to view: UIView) {
      // The capture draws the view again, which lands back here.
      guard !isApplying else { return }
      isApplying = true
      defer { isApplying = false }

      if(device == nil){
        device = MTLCreateSystemDefaultDevice()
        guard let device = device else {return}
        ciContext = CSSFilters.makeContext(device)
      }
      if(self.view != view){
        boundsObservation = view.observe(\.bounds) { [weak self] _, _ in
          guard let self = self, !self.isApplying, !CSSFilters.capturing else { return }
          self.invalidate()
        }
        contentsObservation = view.backingLayer.observe(\.contents) { [weak self] _, _ in
          guard let self = self, !self.isApplying, !CSSFilters.capturing else { return }
          self.invalidate()
        }
        setupSublayerObservation(for: view)
        self.view = view
      }

      let visual = filters.contains { if case .opacity = $0 { return false } else { return true } }
      guard visual else {
        // opacity() alone is group opacity, which the view's own alpha already is.
        detachOutput()
        let alpha = filters.reduce(CGFloat(1)) { acc, f in
          if case .opacity(let a) = f { return acc * min(max(a, 0), 1) }
          return acc
        }
        setViewAlpha(view, alpha)
        return
      }
      restoreViewAlpha()

      guard view.bounds.width > 0, view.bounds.height > 0, let context = ciContext else { return }
      let scale = CGFloat(NSCMason.scale)
      let box = CGRect(origin: .zero, size: view.bounds.size)
      let masked = view.backingLayer.mask is MasonMaskLayer
      placement = !masked && view.superview != nil && CSSFilters.isShadowOnly(filters) ? .under : .over

      let regionPx = CSSFilters.paintRegionPixels(filters, box: box, scale: scale)
      outputRegion = CGRect(x: regionPx.minX / scale, y: box.height - regionPx.maxY / scale,
                            width: regionPx.width / scale, height: regionPx.height / scale)

      showElement(view)
      defer { if replacesElement, !masked { hideElement() } }
      guard let content = CSSFilters.captureViewToCIImage(view: view, scale: scale, excludeLayer: layer) else { return }
      var output = placement == .under
        ? CSSFilters.applyShadowsOnly(filters, to: content, scale: scale)
        : CSSFilters.applyElementChain(filters, to: content, scale: scale)

      let seeThrough = placement == .over && CSSFilters.needsBackdropCover(filters)
      if seeThrough, masked, let behind = CSSFilters.captureBackdropToCIImage(view: view, scale: scale, alsoHiding: layer) {
        output = output.composited(over: behind.cropped(to: CGRect(x: 0, y: 0, width: box.width * scale, height: box.height * scale)))
      }

      guard let image = context.createCGImage(output, from: regionPx, format: .BGRA8, colorSpace: CSSFilters.sRGB) else { return }
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      installOutput(on: view)
      layer.contents = image
      CATransaction.commit()
      setReplacesElement(seeThrough && !masked && layer.superlayer !== view.backingLayer)
      if replacesElement || (seeThrough && masked) {
        BackdropScheduler.shared.add(self)
      } else {
        BackdropScheduler.shared.remove(self)
      }
    }

    /// CSS backdrop-filter: a filtered snapshot of what is behind the view, under its content.
    public func applyAsBackdrop(to view: UIView, system: String = "", clipPathProvider: (() -> UIBezierPath?)? = nil) {
      isApplying = true
      defer { isApplying = false }

      tearDownBackdropRendering()
      view.backingLayer.sublayers?.first(where: { $0.name == CSSFilters.backdropLayerName })?.removeFromSuperlayer()
      // The box's background and contents go above the backdrop, or back once it is gone.
      defer { BackdropPaint.sync(view.backingLayer) }

      let active = filters.contains { if case .dropShadow = $0 { return false } else { return true } }
      guard active else { return }

      let blur = CSSFilters.blurRadius(filters)
      if blur > 0, let appearance = CSSFilters.systemAppearance(system) {
        let backdrop = SystemBackdropView(radius: blur, appearance: appearance)
        backdrop.clipPath = clipPathProvider
        backdrop.frame = view.bounds
        view.insertSubview(backdrop, at: 0)
        systemBackdrop = backdrop
        backdropView = view
        backdropPaintObservations = BackdropPaint.observe(view.backingLayer)
        return
      }

      if device == nil {
        device = MTLCreateSystemDefaultDevice()
        guard let device = device else { return }
        ciContext = CSSFilters.makeContext(device)
      }

      backdropView = view
      backdropClipPathProvider = clipPathProvider
      setupBackdropRenderLayer(on: view)
      backdropPaintObservations = BackdropPaint.observe(view.backingLayer)
      renderBackdropFrame()
      BackdropScheduler.shared.add(self)
    }

    private func setupBackdropRenderLayer(on view: UIView) {
      let renderLayer = CALayer()
      renderLayer.name = CSSFilters.backdropLayerName
      renderLayer.frame = view.bounds
      renderLayer.masksToBounds = true
      renderLayer.contentsScale = CGFloat(NSCMason.scale)
      view.backingLayer.insertSublayer(renderLayer, at: 0)
      backdropRenderLayer = renderLayer
    }

    private func updateBackdropMask(_ renderLayer: CALayer) {
      guard let provider = backdropClipPathProvider, let path = provider() else {
        if renderLayer.mask != nil { renderLayer.mask = nil }
        return
      }
      if let existing = renderLayer.mask as? CAShapeLayer {
        existing.path = path.cgPath
      } else {
        let maskLayer = CAShapeLayer()
        maskLayer.path = path.cgPath
        renderLayer.mask = maskLayer
      }
    }

    private var backdropCaptureScale: CGFloat {
      CSSFilters.backdropCaptureScale(blur: CSSFilters.blurRadius(filters))
    }

    var needsRefresh: Bool {
      guard let source = refreshSource else { return false }
      return snapshot == nil || LayerRedraws.contains(in: source) || LayerSnapshot(source) != snapshot
    }

    private var refreshSource: CALayer? {
      if let view = backdropView {
        return backdropRenderLayer == nil || view.window == nil ? nil : CSSFilters.root(of: view).backingLayer
      }
      guard let view = view, view.window != nil else { return nil }
      return replacesElement ? view.backingLayer : CSSFilters.root(of: view).backingLayer
    }

    func refresh() {
      if backdropView != nil {
        renderBackdropFrame()
      } else if !isApplying, let view = view {
        apply(to: view)
      }
    }

    func remember() {
      snapshot = refreshSource.map { LayerSnapshot($0) }
    }

    func keepBackdropBehind() {
      guard let backdrop = systemBackdrop, let view = backdropView else { return }
      if view.subviews.first !== backdrop { view.sendSubviewToBack(backdrop) }
      if backdrop.frame != view.bounds { backdrop.frame = view.bounds }
      BackdropPaint.sync(view.backingLayer)
      backdrop.setNeedsLayout()
    }

    private func renderBackdropFrame() {
      guard let view = backdropView, let renderLayer = backdropRenderLayer,
            view.bounds.width > 0, view.bounds.height > 0, let context = ciContext else { return }
      let scale = backdropCaptureScale
      guard let input = CSSFilters.captureBackdropToCIImage(view: view, scale: scale) else { return }
      let output = CSSFilters.applyBackdropChain(filters, to: input, scale: scale)
      guard let cgImage = context.createCGImage(output, from: input.extent, format: .BGRA8, colorSpace: CSSFilters.sRGB) else {
        return
      }
      updateBackdropMask(renderLayer)
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      if renderLayer.frame != view.bounds { renderLayer.frame = view.bounds }
      if let paint = BackdropPaint.layer(of: view.backingLayer), paint.frame != view.backingLayer.bounds {
        paint.frame = view.backingLayer.bounds
      }
      renderLayer.contents = cgImage
      CATransaction.commit()
    }
  }

  /// A view's own background colour and contents while a backdrop-filter is active. A layer's
  /// background and contents draw under all its sublayers, but CSS puts the backdrop under the
  /// background, borders and content, so they move to a sublayer just above the backdrop layer.
  /// Works on any view's layer: the observers catch whatever the view paints on its own layer.
  enum BackdropPaint {
    static let layerName = "mason.backdropPaint"
    /// Set while paint is being moved, so the moves don't re-enter the observers.
    private static var moving = false

    static func layer(of host: CALayer) -> CALayer? {
      host.sublayers?.first { $0.name == layerName }
    }

    /// Moves the paint above the backdrop layer, or back onto `host` once the backdrop is gone.
    static func sync(_ host: CALayer) {
      let backdrop = host.sublayers?.first { $0.name == CSSFilters.backdropLayerName }
      let existing = layer(of: host)
      guard backdrop != nil || existing != nil else { return }
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      moving = true
      defer {
        moving = false
        CATransaction.commit()
      }
      guard let backdrop = backdrop else {
        let paint = existing!
        host.backgroundColor = paint.backgroundColor
        host.contents = paint.contents
        paint.removeFromSuperlayer()
        return
      }
      let paint = existing ?? {
        let l = CALayer()
        l.name = layerName
        return l
      }()
      if let sublayers = host.sublayers, let i = sublayers.firstIndex(of: backdrop),
         i + 1 >= sublayers.count || sublayers[i + 1] !== paint {
        host.insertSublayer(paint, above: backdrop)
      }
      if existing == nil {
        paint.backgroundColor = host.backgroundColor
        paint.contents = host.contents
        host.backgroundColor = nil
        host.contents = nil
      }
      matchGeometry(paint, host)
    }

    /// Clears the moved paint before `host` repaints, for a view that may leave its layer's
    /// background or contents unset (setting an unchanged value notifies no observer).
    static func willRepaint(_ host: CALayer) {
      guard let paint = layer(of: host) else { return }
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      paint.backgroundColor = nil
      paint.contents = nil
      CATransaction.commit()
    }

    /// Moves a background or contents the view sets on its own layer while the backdrop is up.
    static func observe(_ host: CALayer) -> [NSKeyValueObservation] {
      [
        host.observe(\.contents) { host, _ in
          move(host) { paint in
            paint.contents = host.contents
            host.contents = nil
          }
        },
        host.observe(\.backgroundColor) { host, _ in
          move(host) { paint in
            paint.backgroundColor = host.backgroundColor
            host.backgroundColor = nil
          }
        },
      ]
    }

    private static func move(_ host: CALayer, _ body: (CALayer) -> Void) {
      guard !moving, !CSSFilters.capturing, let paint = layer(of: host) else { return }
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      moving = true
      body(paint)
      matchGeometry(paint, host)
      moving = false
      CATransaction.commit()
    }

    private static func matchGeometry(_ paint: CALayer, _ host: CALayer) {
      if paint.frame != host.bounds { paint.frame = host.bounds }
      paint.contentsScale = host.contentsScale
      paint.contentsGravity = host.contentsGravity
      paint.contentsRect = host.contentsRect
      paint.contentsCenter = host.contentsCenter
      paint.cornerRadius = host.cornerRadius
      paint.maskedCorners = host.maskedCorners
      paint.cornerCurve = host.cornerCurve
    }
  }

  /// Re-renders backdrops after the main run loop did any work, from one shared display link (up to 30 fps).
  final class BackdropScheduler: NSObject {
    static let shared = BackdropScheduler()
    private let filters = NSHashTable<CSSFilter>.weakObjects()
    private var link: CADisplayLink?
    private var observer: CFRunLoopObserver?
    private var dirty = false
    /// The run loop pass that ran our own render, which changes nothing behind.
    private var ownPass = false

    func add(_ filter: CSSFilter) {
      LayerRedraws.start()
      filters.add(filter)
      if observer == nil {
        let obs = CFRunLoopObserverCreateWithHandler(kCFAllocatorDefault, CFRunLoopActivity.beforeWaiting.rawValue, true, 0) { [weak self] _, _ in
          self?.runLoopDidWork()
        }
        CFRunLoopAddObserver(CFRunLoopGetMain(), obs, .commonModes)
        observer = obs
      }
      if link == nil {
        let l = masonDisplayLink(self, #selector(tick))
        l.preferredFrameRateRange = CAFrameRateRange(minimum: 10, maximum: 30, preferred: 30)
        l.isPaused = true
        link = l
      }
    }

    func remove(_ filter: CSSFilter) {
      filters.remove(filter)
      if filters.allObjects.isEmpty { stop() }
    }

    private func stop() {
      link?.invalidate()
      link = nil
      if let obs = observer {
        CFRunLoopRemoveObserver(CFRunLoopGetMain(), obs, .commonModes)
        observer = nil
      }
      dirty = false
      CSSFilters.forgetSmallCopies()
    }

    private func runLoopDidWork() {
      if ownPass {
        ownPass = false
        return
      }
      if !dirty {
        dirty = true
        link?.isPaused = false
      }
    }

    @objc private func tick() {
      link?.isPaused = true
      guard dirty else { return }
      dirty = false
      let live = filters.allObjects
      if live.isEmpty {
        stop()
        return
      }
      let changed = live.filter { $0.needsRefresh }
      LayerRedraws.clear()
      guard !changed.isEmpty else { return }
      changed.forEach { $0.refresh() }
      live.forEach { $0.remember() }
      LayerRedraws.clear()
      ownPass = true
    }
  }

  // MARK: - Filter functions

  static let sRGB = CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB()

  /// Browsers run CSS filter functions on gamma-encoded sRGB, not Core Image's linear default.
  static func makeContext(_ device: MTLDevice) -> CIContext {
    CIContext(mtlDevice: device, options: [.workingColorSpace: sRGB, .outputColorSpace: sRGB])
  }

  /// The row-major 3x3 matrix and per-channel bias of a CSS colour filter function, as Filter
  /// Effects 1 defines them; nil for blur, opacity and drop-shadow.
  static func colorMatrix(for filter: Filter) -> (m: [CGFloat], bias: CGFloat)? {
    func unit(_ v: CGFloat) -> CGFloat { min(max(v, 0), 1) }
    switch filter {
    case .brightness(let v):
      let v = max(v, 0)
      return ([v, 0, 0, 0, v, 0, 0, 0, v], 0)
    case .contrast(let v):
      let v = max(v, 0)
      return ([v, 0, 0, 0, v, 0, 0, 0, v], 0.5 - 0.5 * v)
    case .saturate(let v):
      let s = max(v, 0)
      return ([0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s,
               0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s,
               0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s], 0)
    case .grayscale(let amount):
      let s = 1 - unit(amount)
      return ([0.2126 + 0.7874 * s, 0.7152 - 0.7152 * s, 0.0722 - 0.0722 * s,
               0.2126 - 0.2126 * s, 0.7152 + 0.2848 * s, 0.0722 - 0.0722 * s,
               0.2126 - 0.2126 * s, 0.7152 - 0.7152 * s, 0.0722 + 0.9278 * s], 0)
    case .sepia(let amount):
      let s = 1 - unit(amount)
      return ([0.393 + 0.607 * s, 0.769 - 0.769 * s, 0.189 - 0.189 * s,
               0.349 - 0.349 * s, 0.686 + 0.314 * s, 0.168 - 0.168 * s,
               0.272 - 0.272 * s, 0.534 - 0.534 * s, 0.131 + 0.869 * s], 0)
    case .hueRotate(let degrees):
      let r = degrees * .pi / 180
      let c = cos(r), n = sin(r)
      return ([0.213 + c * 0.787 - n * 0.213, 0.715 - c * 0.715 - n * 0.715, 0.072 - c * 0.072 + n * 0.928,
               0.213 - c * 0.213 + n * 0.143, 0.715 + c * 0.285 + n * 0.140, 0.072 - c * 0.072 - n * 0.283,
               0.213 - c * 0.213 - n * 0.787, 0.715 - c * 0.715 + n * 0.715, 0.072 + c * 0.928 + n * 0.072], 0)
    case .invert(let amount):
      let a = unit(amount)
      return ([1 - 2 * a, 0, 0, 0, 1 - 2 * a, 0, 0, 0, 1 - 2 * a], a)
    default:
      return nil
    }
  }

  /// One colour filter function, clamped to 0...1 as each step is in a browser.
  static func applyColorFunction(_ filter: Filter, to image: CIImage) -> CIImage {
    guard let (m, bias) = colorMatrix(for: filter) else { return image }
    let f = CIFilter.colorMatrix()
    f.inputImage = image
    f.rVector = CIVector(x: m[0], y: m[1], z: m[2], w: 0)
    f.gVector = CIVector(x: m[3], y: m[4], z: m[5], w: 0)
    f.bVector = CIVector(x: m[6], y: m[7], z: m[8], w: 0)
    f.aVector = CIVector(x: 0, y: 0, z: 0, w: 1)
    f.biasVector = CIVector(x: bias, y: bias, z: bias, w: 0)
    let clamp = CIFilter.colorClamp()
    clamp.inputImage = f.outputImage
    clamp.minComponents = CIVector(x: 0, y: 0, z: 0, w: 0)
    clamp.maxComponents = CIVector(x: 1, y: 1, z: 1, w: 1)
    return clamp.outputImage ?? image
  }

  /// `image` with reflected copies across each edge and corner, cropped `margin` past its extent.
  static func mirrored(_ image: CIImage, margin: CGFloat) -> CIImage {
    let e = image.extent
    var out = image
    for sx in [-1, 0, 1] {
      for sy in [-1, 0, 1] where sx != 0 || sy != 0 {
        var t = CGAffineTransform.identity
        if sx != 0 { t = t.concatenating(CGAffineTransform(a: -1, b: 0, c: 0, d: 1, tx: 2 * (sx < 0 ? e.minX : e.maxX), ty: 0)) }
        if sy != 0 { t = t.concatenating(CGAffineTransform(a: 1, b: 0, c: 0, d: -1, tx: 0, ty: 2 * (sy < 0 ? e.minY : e.maxY))) }
        out = image.transformed(by: t).composited(over: out)
      }
    }
    return out.cropped(to: e.insetBy(dx: -margin, dy: -margin))
  }

  /// A backdrop-filter chain over `image`, captured at `scale` pixels per point.
  static func applyBackdropChain(_ filters: [Filter], to image: CIImage, scale: CGFloat) -> CIImage {
    let extent = image.extent
    var output = image
    for filter in filters {
      switch filter {
      case .blur(let radius):
        // CSS blur() is the Gaussian's standard deviation; the backdrop reflects at its edges.
        let sigma = Float(radius * scale)
        guard sigma > 0 else { continue }
        let blur = CIFilter.gaussianBlur()
        blur.inputImage = mirrored(output, margin: CGFloat(sigma) * 3).clampedToExtent()
        blur.radius = sigma
        if let result = blur.outputImage { output = result.cropped(to: extent) }
      case .opacity(let amount):
        let f = CIFilter.colorMatrix()
        f.inputImage = output
        f.aVector = CIVector(x: 0, y: 0, z: 0, w: min(max(amount, 0), 1))
        if let result = f.outputImage { output = result }
      case .dropShadow:
        break
      default:
        output = applyColorFunction(filter, to: output)
      }
    }
    return output
  }

  // MARK: - Element filter chain

  /// The area a chain paints, in the box's local points: the box grown by each blur and shadow.
  static func paintRegion(_ filters: [Filter], box: CGRect) -> CGRect {
    var r = box
    for filter in filters {
      switch filter {
      case .blur(let radius) where radius > 0:
        r = r.insetBy(dx: -3 * radius, dy: -3 * radius)
      case .dropShadow(let x, let y, let blur, _):
        r = r.union(r.offsetBy(dx: x, dy: y).insetBy(dx: -3 * blur, dy: -3 * blur))
      default:
        break
      }
    }
    // Keep the bitmap bounded for huge blur radii.
    let limit = max(box.width, box.height) + 1024
    return r.intersection(box.insetBy(dx: -limit, dy: -limit))
  }

  /// `paintRegion` in whole Core Image pixels (y up, origin at the box's bottom left).
  static func paintRegionPixels(_ filters: [Filter], box: CGRect, scale: CGFloat) -> CGRect {
    let r = paintRegion(filters, box: box)
    return CGRect(x: r.minX * scale, y: (box.height - r.maxY) * scale, width: r.width * scale, height: r.height * scale).integral
  }

  static func backdropCaptureScale(blur: CGFloat) -> CGFloat {
    blur >= 2 ? min(1, max(0.25, 5 / blur)) : CGFloat(NSCMason.scale)
  }

  static func blurRadius(_ filters: [Filter]) -> CGFloat {
    filters.reduce(CGFloat(0)) { widest, filter in
      if case .blur(let radius) = filter { return max(widest, radius) }
      return widest
    }
  }

  enum SystemAppearance {
    case automatic, light, dark
  }

  static func systemAppearance(_ value: String) -> SystemAppearance? {
    switch value.trimmingCharacters(in: .whitespaces).lowercased() {
    case "system": return .automatic
    case "system-light": return .light
    case "system-dark": return .dark
    default: return nil
    }
  }

  /// Whether the chain is only drop shadows, which can be painted under the live element.
  static func isShadowOnly(_ filters: [Filter]) -> Bool {
    !filters.isEmpty && filters.allSatisfy { if case .dropShadow = $0 { return true } else { return false } }
  }

  /// Whether the output can be more transparent than the element, so the element would show through it.
  static func needsBackdropCover(_ filters: [Filter]) -> Bool {
    filters.contains { filter in
      switch filter {
      case .blur(let radius): return radius > 0
      case .opacity(let amount): return amount < 1
      default: return false
      }
    }
  }

  /// `image`'s alpha in `color`, offset and blurred; drop-shadow()'s third length is the standard deviation.
  static func dropShadow(of image: CIImage, dx: CGFloat, dy: CGFloat, blur: CGFloat, color: UIColor, scale: CGFloat) -> CIImage {
    var shadow = CIImage(color: CIColor(masonColor: color)).cropped(to: image.extent)
      .applyingFilter("CISourceInCompositing", parameters: [kCIInputBackgroundImageKey: image])
    let sigma = blur * scale
    if sigma > 0 { shadow = shadow.applyingGaussianBlur(sigma: Double(sigma)) }
    return shadow.transformed(by: CGAffineTransform(translationX: dx * scale, y: -dy * scale))
  }

  /// An element filter chain over `image` (the element at `scale` pixels per point); blurs and shadows spread past it.
  static func applyElementChain(_ filters: [Filter], to image: CIImage, scale: CGFloat) -> CIImage {
    var output = image
    for filter in filters {
      switch filter {
      case .blur(let radius):
        let sigma = radius * scale
        if sigma > 0 { output = output.applyingGaussianBlur(sigma: Double(sigma)) }
      case .dropShadow(let dx, let dy, let blur, let color):
        output = output.composited(over: dropShadow(of: output, dx: dx, dy: dy, blur: blur, color: color, scale: scale))
      case .opacity(let amount):
        output = output.applyingFilter("CIColorMatrix", parameters: ["inputAVector": CIVector(x: 0, y: 0, z: 0, w: min(max(amount, 0), 1))])
      default:
        output = applyColorFunction(filter, to: output)
      }
    }
    return output
  }

  /// The shadows a drop-shadow() only chain paints under `image`, without the image.
  static func applyShadowsOnly(_ filters: [Filter], to image: CIImage, scale: CGFloat) -> CIImage {
    var current = image
    var shadows = CIImage.empty()
    for filter in filters {
      guard case .dropShadow(let dx, let dy, let blur, let color) = filter else { continue }
      let shadow = dropShadow(of: current, dx: dx, dy: dy, blur: blur, color: color, scale: scale)
      shadows = shadows.composited(over: shadow)
      current = current.composited(over: shadow)
    }
    return shadows
  }

  private final class GradientImage {
    let key: [AnyHashable]
    let image: CGImage
    init(key: [AnyHashable], image: CGImage) { self.key = key; self.image = image }
  }
  private static let gradientImages = NSMapTable<CAGradientLayer, GradientImage>.weakToStrongObjects()

  /// Draws axial gradients over `rect` with CoreGraphics while capturing; returns what to restore.
  static func substituteGradients(in root: CALayer, rect: CGRect, scale: CGFloat) -> [(CAGradientLayer, [Any]?, Any?)] {
    var swapped: [(CAGradientLayer, [Any]?, Any?)] = []
    func visit(_ layer: CALayer) {
      if layer.isHidden || layer.opacity == 0 { return }
      if let g = layer as? CAGradientLayer, g.type == .axial, let colors = g.colors, !colors.isEmpty,
         g.bounds.width > 0, g.bounds.height > 0, g.convert(g.bounds, to: root).intersects(rect),
         let image = gradientImage(g, colors: colors, scale: scale) {
        swapped.append((g, colors, g.contents))
        g.colors = nil
        g.contents = image
      }
      layer.sublayers?.forEach(visit)
    }
    visit(root)
    return swapped
  }

  private static func gradientImage(_ g: CAGradientLayer, colors: [Any], scale: CGFloat) -> CGImage? {
    let cgColors = colors.map { $0 as! CGColor }
    let locations = g.locations?.map { CGFloat(truncating: $0) }
    var key: [AnyHashable] = [g.bounds.width, g.bounds.height, scale, g.startPoint.x, g.startPoint.y, g.endPoint.x, g.endPoint.y]
    key += cgColors.flatMap { ($0.converted(to: sRGB, intent: .defaultIntent, options: nil)?.components ?? []).map { AnyHashable($0) } }
    key += (locations ?? []).map { AnyHashable($0) }
    if let cached = gradientImages.object(forKey: g), cached.key == key { return cached.image }
    let w = Int(ceil(g.bounds.width * scale)), h = Int(ceil(g.bounds.height * scale))
    guard w > 0, h > 0, w * h <= 16_000_000,
          let gradient = CGGradient(colorsSpace: deviceRGB, colors: cgColors as CFArray, locations: locations),
          let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: sRGB,
                              bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
    // Unit-square points, y down as the layer's; the bitmap context is y up.
    let start = CGPoint(x: g.startPoint.x * CGFloat(w), y: (1 - g.startPoint.y) * CGFloat(h))
    let end = CGPoint(x: g.endPoint.x * CGFloat(w), y: (1 - g.endPoint.y) * CGFloat(h))
    ctx.drawLinearGradient(gradient, start: start, end: end, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    guard let image = ctx.makeImage() else { return nil }
    gradientImages.setObject(GradientImage(key: key, image: image), forKey: g)
    return image
  }

  private struct Contents: Equatable {
    static let unit = CGRect(x: 0, y: 0, width: 1, height: 1)
    let image: AnyObject
    let pixels: CGSize
    var rect = unit
    var center = unit
    var gravity = CALayerContentsGravity.resize
    var scale: CGFloat = 1

    init(image: CGImage) {
      self.image = image
      pixels = CGSize(width: image.width, height: image.height)
    }

    init?(_ layer: CALayer) {
      guard let contents = layer.contents else { return nil }
      if CFGetTypeID(contents as CFTypeRef) == CGImage.typeID {
        let image = contents as! CGImage
        guard !image.isMask else { return nil }
        pixels = CGSize(width: image.width, height: image.height)
      } else {
        pixels = CGSize(width: layer.bounds.width * layer.contentsScale, height: layer.bounds.height * layer.contentsScale)
      }
      image = contents as AnyObject
      rect = layer.contentsRect
      center = layer.contentsCenter
      gravity = layer.contentsGravity
      scale = layer.contentsScale
    }

    func apply(to layer: CALayer) {
      layer.contents = image
      layer.contentsRect = rect
      layer.contentsCenter = center
      layer.contentsGravity = gravity
      layer.contentsScale = scale
    }

    static func == (a: Contents, b: Contents) -> Bool {
      a.image === b.image && a.rect == b.rect && a.center == b.center && a.gravity == b.gravity && a.scale == b.scale
    }
  }

  private final class SmallCopy {
    let source: Contents
    let size: CGSize
    let copy: Contents
    init(source: Contents, size: CGSize, copy: Contents) { self.source = source; self.size = size; self.copy = copy }
  }
  private static let smallCopies = NSMapTable<CALayer, SmallCopy>.weakToStrongObjects()
  private static var capturing = false

  static func substituteImages(in root: CALayer, rect: CGRect, scale: CGFloat) -> [() -> Void] {
    var restore: [() -> Void] = []
    func visit(_ layer: CALayer) {
      if layer.isHidden || layer.opacity == 0 { return }
      let frame = layer.convert(layer.bounds, to: root)
      if !frame.intersects(rect) {
        if let old = smallCopies.object(forKey: layer), old.source.image !== layer.contents as AnyObject? {
          smallCopies.removeObject(forKey: layer)
        }
        if layer.sublayers?.isEmpty ?? true, layer.shadowOpacity == 0 {
          layer.isHidden = true
          restore.append { layer.isHidden = false }
          return
        }
      } else if let source = Contents(layer), !layer.needsDisplay() {
        if let copy = smallCopy(source, of: layer, size: frame.size, scale: scale) {
          copy.apply(to: layer)
          restore.append { source.apply(to: layer) }
        }
      }
      layer.sublayers?.forEach(visit)
    }
    visit(root)
    return restore
  }

  private static func smallCopy(_ source: Contents, of layer: CALayer, size: CGSize, scale: CGFloat) -> Contents? {
    let bounds = layer.bounds
    let w = Int(ceil(size.width * scale)), h = Int(ceil(size.height * scale))
    guard w > 0, h > 0, bounds.width > 0, bounds.height > 0,
          source.gravity == .resize || source.gravity == .resizeAspect || (source.gravity == .resizeAspectFill && layer.masksToBounds),
          source.pixels.width * source.rect.width >= CGFloat(2 * w),
          source.pixels.height * source.rect.height >= CGFloat(2 * h) else { return nil }
    let pixels = CGSize(width: w, height: h)
    if let cached = smallCopies.object(forKey: layer), cached.source == source, cached.size == pixels { return cached.copy }
    guard let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: sRGB,
                              bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
    let stand = CALayer()
    stand.frame = CGRect(origin: .zero, size: bounds.size)
    stand.masksToBounds = true
    source.apply(to: stand)
    ctx.translateBy(x: 0, y: CGFloat(h))
    ctx.scaleBy(x: CGFloat(w) / bounds.width, y: -CGFloat(h) / bounds.height)
    stand.render(in: ctx)
    guard let image = ctx.makeImage() else { return nil }
    let copy = Contents(image: image)
    smallCopies.setObject(SmallCopy(source: source, size: pixels, copy: copy), forKey: layer)
    return copy
  }

  static func forgetSmallCopy(of layer: CALayer) { smallCopies.removeObject(forKey: layer) }

  static func forgetSmallCopies() { smallCopies.removeAllObjects() }

  private static func root(of view: UIView) -> UIView {
    var root = view
    while let superview = root.superview { root = superview }
    return root
  }

  /// The window's layers behind `view` over its region, rendered with `view` hidden.
  private static func captureBackdropToCIImage(view: UIView, scale: CGFloat, alsoHiding extra: CALayer? = nil) -> CIImage? {
    guard view.bounds.width > 0 && view.bounds.height > 0 else { return nil }

    let root = root(of: view)
    guard root !== view else { return nil }
    // render(in:) lays out what still needs it, and layout shows the view again (applyToView
    // reasserts isHidden), so the box would land in its own backdrop: lay out before hiding it.
    root.backingLayer.layoutIfNeeded()

    let frameInRoot = view.convert(view.bounds, to: root)
    guard frameInRoot.width > 0 && frameInRoot.height > 0 else { return nil }

    let size = scale < 1
      ? CGSize(width: (frameInRoot.width * scale).rounded(.up), height: (frameInRoot.height * scale).rounded(.up))
      : frameInRoot.size
    let fmt = UIGraphicsImageRendererFormat()
    fmt.scale = scale < 1 ? 1 : scale
    fmt.opaque = false
    // 8-bit sRGB is all the filter chain reads, at half the memory of the wide-colour default.
    fmt.preferredRange = .standard
    let renderer = UIGraphicsImageRenderer(size: size, format: fmt)

    CATransaction.begin()
    CATransaction.setDisableActions(true)
    let wasHidden = view.backingLayer.isHidden
    view.backingLayer.isHidden = true
    let extraWasHidden = extra?.isHidden ?? true
    extra?.isHidden = true
    let swapped = substituteGradients(in: root.backingLayer, rect: frameInRoot, scale: scale)
    capturing = true
    let images = scale <= 1 ? substituteImages(in: root.backingLayer, rect: frameInRoot, scale: scale) : []
    let image = renderer.image { ctx in
      ctx.cgContext.scaleBy(x: size.width / frameInRoot.width, y: size.height / frameInRoot.height)
      ctx.cgContext.translateBy(x: -frameInRoot.minX, y: -frameInRoot.minY)
      root.backingLayer.render(in: ctx.cgContext)
    }
    images.forEach { $0() }
    capturing = false
    for (layer, colors, contents) in swapped {
      layer.colors = colors
      layer.contents = contents
    }
    view.backingLayer.isHidden = wasHidden
    extra?.isHidden = extraWasHidden
    CATransaction.commit()

    if let cg = image.cgImage {
      return CIImage(cgImage: cg)
    }
    return CIImage(image: image)
  }

  private static let unitNames = ["px", "%", "em", "rem", "vw", "vh", "vmin", "vmax", "dppx"]

  /// Points for a filter length.
  private static func points(_ unit: UInt8, _ value: Float) -> CGFloat {
    switch unit {
    case BackgroundBuffer.Unit.PX: return CGFloat(value)
    case BackgroundBuffer.Unit.DPPX: return CGFloat(value / NSCMason.scale)
    default:
      let name = Int(unit) < unitNames.count ? unitNames[Int(unit)] : nil
      return CGFloat(cssPxForUnit(value, name, nil))
    }
  }

  /// A `filter` / `backdrop-filter` value; `currentColor` fills a drop-shadow without a colour.
  /// Invalid values are an empty list.
  static func parse(_ value: String, currentColor: UIColor = .black) -> [Filter] {
    if value.isEmpty { return [] }
    return BackgroundBufferReader.read(mason_css_parse_filter(value)) { raw -> [Filter] in
      typealias F = FilterBuffer.Func
      guard raw.count >= FilterBuffer.Header.STRIDE else { return [] }
      func u8(_ at: Int) -> UInt8 { raw.load(fromByteOffset: at, as: UInt8.self) }
      func u32(_ at: Int) -> UInt32 { UInt32(littleEndian: raw.loadUnaligned(fromByteOffset: at, as: UInt32.self)) }
      let count = Int(u32(FilterBuffer.Header.COUNT))
      return (0..<count).map { i in
        let r = FilterBuffer.Header.STRIDE + i * F.STRIDE
        func v(_ at: Int) -> Float { Float(bitPattern: u32(r + at)) }
        let amount = CGFloat(v(F.VALUE_0))
        switch u8(r + F.KIND) {
        case FilterBuffer.Kind.BLUR: return .blur(radius: points(u8(r + F.UNIT_0), v(F.VALUE_0)))
        case FilterBuffer.Kind.BRIGHTNESS: return .brightness(value: amount)
        case FilterBuffer.Kind.CONTRAST: return .contrast(value: amount)
        case FilterBuffer.Kind.GRAYSCALE: return .grayscale(amount: amount)
        case FilterBuffer.Kind.HUE_ROTATE: return .hueRotate(degrees: amount)
        case FilterBuffer.Kind.INVERT: return .invert(amount: amount)
        case FilterBuffer.Kind.OPACITY: return .opacity(amount: amount)
        case FilterBuffer.Kind.SATURATE: return .saturate(value: amount)
        case FilterBuffer.Kind.SEPIA: return .sepia(amount: amount)
        default:
          let color = u8(r + F.FLAGS) & FilterBuffer.Flag.CURRENT_COLOR != 0 ? currentColor : UIColor.colorFromARGB(u32(r + F.ARGB))
          return .dropShadow(offsetX: points(u8(r + F.UNIT_0), v(F.VALUE_0)), offsetY: points(u8(r + F.UNIT_1), v(F.VALUE_1)),
                             blur: points(u8(r + F.UNIT_2), v(F.VALUE_2)), color: color)
        }
      }
    } ?? []
  }

}
