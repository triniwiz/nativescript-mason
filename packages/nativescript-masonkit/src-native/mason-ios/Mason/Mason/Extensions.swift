//
//  Extensions.swift
//  Mason
//
//  Created by Osei Fortune on 24/09/2025.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

let BLACK_COLOR = UInt32(bitPattern:-16777216)
let WHITE_COLOR = UInt32(bitPattern:-1)

protocol Applyable {}
extension Applyable {
    @inline(__always)
    func apply(_ block: (inout Self) -> Void) -> Self {
        var copy = self
        block(&copy)
        return copy
    }
}

extension NSObject: Applyable {}

extension UInt32 {
  internal func rgbaToHexCSS() -> String {
    let color = self
    let a = (color >> 24) & 0xFF
    let r = (color >> 16) & 0xFF
    let g = (color >> 8) & 0xFF
    let b = color & 0xFF
    if(a == 255){
      return String(format: "#%02X%02X%02X", r, g, b)
    }
    return String(format: "#%02X%02X%02X%02X", r, g, b, a)
  }
}

// CGColors are immutable, so one per ARGB value can be shared. Capped because
// animated colors would otherwise grow it without bound.
private final class ARGBColorCache {
  static let shared = ARGBColorCache()
  private let lock: UnsafeMutablePointer<os_unfair_lock> = {
    let lock = UnsafeMutablePointer<os_unfair_lock>.allocate(capacity: 1)
    lock.initialize(to: os_unfair_lock())
    return lock
  }()
  private var colors: [UInt32: CGColor] = [:]

  func color(_ argb: UInt32) -> CGColor {
    os_unfair_lock_lock(lock)
    defer { os_unfair_lock_unlock(lock) }
    if let color = colors[argb] { return color }
    if colors.count >= 256 { colors.removeAll(keepingCapacity: true) }
    let a = CGFloat((argb >> 24) & 0xFF) / 255.0
    let r = CGFloat((argb >> 16) & 0xFF) / 255.0
    let g = CGFloat((argb >> 8) & 0xFF) / 255.0
    let b = CGFloat(argb & 0xFF) / 255.0
    let color = CGColor(srgbRed: r, green: g, blue: b, alpha: a)
    colors[argb] = color
    return color
  }
}

extension UIColor {
  internal static let deviceCS = CGColorSpaceCreateDeviceRGB()
  internal static let greyCS = CGColorSpaceCreateDeviceGray()

  /// A shared CGColor for a packed ARGB value; the same value returns the same object.
  internal static func cgColorFromARGB(_ argb: UInt32) -> CGColor {
    ARGBColorCache.shared.color(argb)
  }

  public static func colorFromARGB(_ argb: UInt32) -> UIColor {
    switch(argb){
    case BLACK_COLOR:
      return .black
    case WHITE_COLOR:
      return .white
    case 0:
      return .clear
    default:
      return UIColor.from(cgColor: cgColorFromARGB(argb))
    }
    
  }
  
  public static func colorFromRGBA(_ rgba: UInt32) -> UIColor {
    let r = CGFloat((rgba >> 24) & 0xFF) / 255.0
    let g = CGFloat((rgba >> 16) & 0xFF) / 255.0
    let b = CGFloat((rgba >> 8) & 0xFF) / 255.0
    let a = CGFloat(rgba & 0xFF) / 255.0
    
    return UIColor.from(cgColor: CGColor(srgbRed: r, green: g, blue: b, alpha: a))
  }
  
  
  public func toUInt32() -> UInt32 {
    var r: CGFloat = 0
    var g: CGFloat = 0
    var b: CGFloat = 0
    var a: CGFloat = 0
    
    self.getRGBA(&r, &g, &b, &a)
    
    let red = UInt8(r * 255)
    let green = UInt8(g * 255)
    let blue = UInt8(b * 255)
    let alpha = UInt8(a * 255)
    
    let argb = (UInt32(alpha) << 24) | (UInt32(red) << 16) | (UInt32(green) << 8) | UInt32(blue)
    return argb
  }
  
  
  func adjustedAlpha(_ multiplier: CGFloat) -> UIColor {
    var r: CGFloat = 0
    var g: CGFloat = 0
    var b: CGFloat = 0
    var a: CGFloat = 0
    
    guard getRGBA(&r, &g, &b, &a) else {
      return self
    }
    
    return UIColor(
      red: r,
      green: g,
      blue: b,
      alpha: min(a * multiplier, 1.0)
    )
  }
  
  
  func lighter(by amount: CGFloat = 0.25) -> UIColor {
    var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
    getRGBA(&r, &g, &b, &a)
    return UIColor(red: min(r + amount, 1),
                   green: min(g + amount, 1),
                   blue: min(b + amount, 1),
                   alpha: a)
  }
  
  func darker(by amount: CGFloat = 0.25) -> UIColor {
    var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
    getRGBA(&r, &g, &b, &a)
    return UIColor(red: max(r - amount, 0),
                   green: max(g - amount, 0),
                   blue: max(b - amount, 0),
                   alpha: a)
  }
  
}


extension UIFont {
  /// Returns true if the font is italic or oblique
  var isItalicOrOblique: Bool {
    // Check symbolic traits
    if fontDescriptor.symbolicTraits.contains(.traitItalic) {
      return true
    }
    
    // As a fallback, check Core Text traits
    let ctFont = CTFontCreateWithName(self.fontName as CFString, self.pointSize, nil)
    let traitsDict = CTFontCopyTraits(ctFont) as? [CFString: Any]
    if let symbolicTraitsValue = traitsDict?[kCTFontSymbolicTrait] as? UInt32 {
      let symbolicTraits = CTFontSymbolicTraits(rawValue: symbolicTraitsValue)
      return symbolicTraits.contains(.traitItalic)
    }
    
    return false
  }
}

let attachmentKey = NSAttributedString.Key(Constants.VIEW_PLACEHOLDER)
extension NSAttributedString {
  var containsAttachments: Bool {
    var found = false
    self.enumerateAttribute(attachmentKey, in: NSRange(location: 0, length: length)) { value, _, stop in
      if value != nil {
        found = true
        stop.pointee = true
      }
    }
    return found
  }
}

public extension UIImage {
  
  static func triangle(
    direction: Direction,
    color: UIColor,
    size: CGSize = CGSize(width: 8, height: 5),
    scale: CGFloat = CGFloat(NSCMason.scale)
  ) -> UIImage {
    let renderer = UIGraphicsImageRenderer(size: size, format: {
      let f = UIGraphicsImageRendererFormat()
      f.scale = scale
      f.opaque = false
      return f
    }())
    
    return renderer.image { ctx in
      ctx.cgContext.setFillColor(color.cgColor)
      
      let path = UIBezierPath()
      switch direction {
      case .up:
        path.move(to: CGPoint(x: size.width / 2, y: 0))
        path.addLine(to: CGPoint(x: size.width, y: size.height))
        path.addLine(to: CGPoint(x: 0, y: size.height))
      case .down:
        path.move(to: CGPoint(x: 0, y: 0))
        path.addLine(to: CGPoint(x: size.width, y: 0))
        path.addLine(to: CGPoint(x: size.width / 2, y: size.height))
      }
      path.close()
      path.fill()
    }
  }
  
  enum Direction {
    case up, down
  }
  
  enum ChevronDirection {
    case up, down, left, right
  }
  
  static func chevron(
          direction: ChevronDirection,
          color: UIColor,
          size: CGSize = CGSize(width: 16, height: 6),
          lineWidth: CGFloat = 1.5,
          scale: CGFloat = CGFloat(NSCMason.scale)
      ) -> UIImage {

          let format = UIGraphicsImageRendererFormat()
          format.scale = scale
          format.opaque = false

          let renderer = UIGraphicsImageRenderer(size: size, format: format)

          return renderer.image { ctx in
              let cg = ctx.cgContext
              cg.setStrokeColor(color.cgColor)
              cg.setLineWidth(lineWidth)
              cg.setLineCap(.round)
              cg.setLineJoin(.round)

              let midX = size.width / 2
              let midY = size.height / 2

              let path = UIBezierPath()

              switch direction {
              case .up:
                  path.move(to: CGPoint(x: 0, y: size.height))
                  path.addLine(to: CGPoint(x: midX, y: 0))
                  path.move(to: CGPoint(x: midX, y: 0))
                  path.addLine(to: CGPoint(x: size.width, y: size.height))

              case .down:
                  path.move(to: CGPoint(x: 0, y: 0))
                  path.addLine(to: CGPoint(x: midX, y: size.height))
                  path.move(to: CGPoint(x: midX, y: size.height))
                  path.addLine(to: CGPoint(x: size.width, y: 0))

              case .left:
                  path.move(to: CGPoint(x: size.width, y: 0))
                  path.addLine(to: CGPoint(x: 0, y: midY))
                  path.move(to: CGPoint(x: 0, y: midY))
                  path.addLine(to: CGPoint(x: size.width, y: size.height))

              case .right:
                  path.move(to: CGPoint(x: 0, y: 0))
                  path.addLine(to: CGPoint(x: size.width, y: midY))
                  path.move(to: CGPoint(x: size.width, y: midY))
                  path.addLine(to: CGPoint(x: 0, y: size.height))
              }
            
              path.stroke()
          }
      }
  
  
  func mason_resize(to size: CGSize) -> UIImage? {
    guard let cgImage = self.cgImage else { return nil }
    
    let width = Int(size.width)
    let height = Int(size.height)
    
    guard let colorSpace = cgImage.colorSpace,
          let context = CGContext(
            data: nil,
            width: width,
            height: height,
            bitsPerComponent: cgImage.bitsPerComponent,
            bytesPerRow: 0,
            space: colorSpace,
            bitmapInfo: cgImage.bitmapInfo.rawValue
          ) else { return nil }
    
    context.interpolationQuality = .high  // use .none for fastest
    context.draw(cgImage, in: CGRect(origin: .zero, size: size))
    
    guard let scaledImage = context.makeImage() else { return nil }
    return UIImage(cgImage: scaledImage)
  }
}



func markNodeDirty<T: MasonElement>(_ element: T) {
  element.markNodeDirty()
}

func isNodeDirty<T: MasonElement>(_ element: T) -> Bool {
  element.isNodeDirty()
}

func configure<T: MasonElement>(_ element: T, _ block: (MasonStyle) -> Void) {
  element.configure(block)
}

func layout<T: MasonElement>(_ element: T) -> MasonLayout {
  element.layout()
}

func compute<T: MasonElement>(_ element: T) {
  element.compute()
}

func compute<T: MasonElement>(_ element: T, width: Float, height: Float) {
  element.compute(width, height)
}

func computeMinContent<T: MasonElement>(_ element: T) {
  element.computeMinContent()
}

func computeMaxContent<T: MasonElement>(_ element: T) {
  element.computeMaxContent()
}

func computeWidthSize<T: MasonElement>(_ element: T, width: Float, height: Float) {
  element.computeWithSize(width, height)
}

func computeWithViewSize<T: MasonElement>(_ element: T) {
  element.computeWithViewSize()
}

func computeWithViewSize<T: MasonElement>(_ element: T, layout: Bool) {
  element.computeWithViewSize(layout: layout)
}

func computeWithMinContent<T: MasonElement>(_ element: T) {
  element.computeWithMinContent()
}

func computeWithMaxContent<T: MasonElement>(_ element: T) {
  element.computeWithMaxContent()
}

func markRootComputeApplied<T: MasonElement>(_ element: T) {
  element.markRootComputeApplied()
}

func markRootComputeApplied<T: MasonElement>(_ element: T, width: Float, height: Float) {
  element.markRootComputeApplied(width, height)
}

func attachAndApply<T: MasonElement>(_ element: T) {
  element.attachAndApply()
}

func requestLayout<T: MasonElement>(_ element: T) {
  element.requestLayout()
}

func append<T: MasonElement>(_ element: T, _ child: T) {
  element.append(child)
}

func append<T: MasonElement>(_ element: T, text: String) {
  element.append(text: text)
}

func append<T: MasonElement>(_ element: T, node: MasonNode) {
  element.append(node: node)
}

func append<T: MasonElement>(_ element: T, _ elements: [T]) {
  element.append(elements: elements)
}

func append<T: MasonElement>(_ element: T, texts: [String]) {
  element.append(texts: texts)
}

func append<T: MasonElement>(_ element: T, nodes: [MasonNode]) {
  element.append(nodes: nodes)
}

func prepend<T: MasonElement>(_ element: T, _ child: T) {
  element.prepend(child)
}

func prepend<T: MasonElement>(_ element: T, text: String) {
  element.prepend(string: text)
}

func prepend<T: MasonElement>(_ element: T, node: MasonNode) {
  element.prepend(node: node)
}

func prepend<T: MasonElement>(_ element: T, _ elements: [T]) {
  element.prepend(elements: elements)
}

func prepend<T: MasonElement>(_ element: T, texts: [String]) {
  element.prepend(strings: texts)
}

func prepend<T: MasonElement>(_ element: T, nodes: [MasonNode]) {
  element.prepend(nodes: nodes)
}


func addChildAt<T: MasonElement>(_ element: T, text: String, index: Int) {
  element.addChildAt(text: text, index)
}

func addChildAt<T: MasonElement>(_ element: T, child: MasonElement, index: Int) {
  element.addChildAt(element: child, index)
}

func addChildAt<T: MasonElement>(_ element: T, node: MasonNode, index: Int) {
  element.addChildAt(node: node, index)
}


func replaceChildAt<T: MasonElement>(_ element: T, text: String, index: Int) {
  element.replaceChildAt(text: text, index)
}

func replaceChildAt<T: MasonElement>(_ element: T, child: MasonElement, index: Int) {
  element.replaceChildAt(element: child, index)
}

func replaceChildAt<T: MasonElement>(_ element: T, node: MasonNode, index: Int) {
  element.replaceChildAt(node: node, index)
}

func syncStyle<T: MasonElement>(_ element: T,_ low: String, _ high: String) {
  element.syncStyle(low, high)
}

func getInnerHTML<T: MasonElement>(_ element: T) -> String {
  return element.innerHTML
}

func setInnerHTML<T: MasonElement>(_ element: T,_ value: String) {
  element.innerHTML = value
}



@objc extension NSObject {
  
  @objc
  public var mason_innerHTML: String {
    set {
      guard let element = self as? MasonElement else { return }
      element.innerHTML = newValue
    }
    get {
      guard let element = self as? MasonElement else { return "" }
      return element.innerHTML
    }
  }

  /// <details>/<summary>: 0 none, 1 details, 2 summary.
  @objc
  public var mason_detailsRole: Int {
    set {
      guard let element = self as? MasonElement else { return }
      MasonDetails.setRole(element.node, newValue)
    }
    get {
      return (self as? MasonElement)?.node.detailsRole ?? 0
    }
  }

  /// Whether a <details> is open. Set from code, it doesn't dispatch "toggle".
  @objc
  public var mason_detailsOpen: Bool {
    set {
      guard let element = self as? MasonElement else { return }
      MasonDetails.setOpen(element.node, newValue)
    }
    get {
      return (self as? MasonElement)?.node.detailsOpen ?? false
    }
  }
  
  @discardableResult
  @objc public func mason_addEventListener(_ event: String, _ listener: @escaping (MasonEvent) -> Void) -> UUID {
    guard let element = self as? MasonEventTarget else { return UUID()}
    return element.addEventListener(event, listener)
  }

  @discardableResult
  @objc public func mason_removeEventListener(_ event: String, id: UUID) -> Bool {
    guard let element = self as? MasonEventTarget else { return false}
    return element.removeEventListener(event, id: id)
  }
  
  @discardableResult
  @objc public func mason_removeEventListener(_ event: String) -> Bool {
    guard let element = self as? MasonEventTarget else { return false}
    return element.removeEventListener(event)
  }
  

  // Scroll offsets and sizes, in points. NaN keeps an axis in mason_scrollTo.
  @objc public var mason_scrollLeft: Double {
    guard let element = self as? MasonElement else { return 0 }
    return Double(MasonWebScroll.offset(element).x)
  }

  @objc public var mason_scrollTop: Double {
    guard let element = self as? MasonElement else { return 0 }
    return Double(MasonWebScroll.offset(element).y)
  }

  @objc public var mason_scrollWidth: Double {
    guard let element = self as? MasonElement else { return 0 }
    return Double(MasonWebScroll.scrollSize(element).width)
  }

  @objc public var mason_scrollHeight: Double {
    guard let element = self as? MasonElement else { return 0 }
    return Double(MasonWebScroll.scrollSize(element).height)
  }

  @objc public var mason_clientWidth: Double {
    guard let element = self as? MasonElement else { return 0 }
    return Double(MasonWebScroll.clientSize(element).width)
  }

  @objc public var mason_clientHeight: Double {
    guard let element = self as? MasonElement else { return 0 }
    return Double(MasonWebScroll.clientSize(element).height)
  }

  @objc public func mason_scrollTo(_ x: Double, _ y: Double, _ smooth: Bool) {
    guard let element = self as? MasonElement else { return }
    MasonWebScroll.scrollTo(element, CGFloat(x), CGFloat(y), smooth: smooth)
  }

  /// A `scrollBy`, given where it ends: it snaps in its own direction.
  @objc public func mason_scrollRelative(_ x: Double, _ y: Double, _ smooth: Bool) {
    guard let element = self as? MasonElement else { return }
    MasonWebScroll.scrollTo(element, CGFloat(x), CGFloat(y), smooth: smooth, relative: true)
  }

  /// `block`/`inline`: 0 start, 1 center, 2 end, 3 nearest.
  @objc public func mason_scrollIntoView(_ block: Int, _ inline: Int, _ smooth: Bool) {
    guard let element = self as? MasonElement else { return }
    MasonWebScroll.scrollIntoView(element, block: block, inline: inline, smooth: smooth)
  }

  @objc public func mason_dispatch(_ event: MasonEvent) {
    guard let element = self as? MasonEventTarget else { return}
    element.dispatch(event)
  }
  
  @objc public func mason_syncStyle(_ low: String, _ high: String){
    guard let element = self as? MasonElement else { return }
    element.syncStyle(low, high)
  }

  /// The node's own style buffer (copied off the shared default if needed), in one call.
  /// The node's own style slot index (taking one if it shares a default), or -1 outside the shared Mason.
  @objc public func mason_prepareStyleSlot() -> Int32 {
    let style = (self as? MasonUIView)?.node.style ?? (self as? MasonText)?.node.style ?? (self as? MasonElement)?.style ?? NSCMason.shared.styleForViewOrNode(self)
    guard let style, style.node.mason === NSCMason.shared, !style.node.isPlaceholder else { return -1 }
    return style.prepareSlot()
  }

  @objc public func mason_writableStyleValues() -> NSMutableData? {
    let style = (self as? MasonUIView)?.node.style ?? (self as? MasonText)?.node.style ?? (self as? MasonElement)?.style ?? NSCMason.shared.styleForViewOrNode(self)
    guard let style else { return nil }
    style.prepareMut()
    return style.values
  }

  @objc public func mason_syncStyleParts(_ lowLow: Int32, _ lowHigh: Int32, _ highLow: Int32, _ highHigh: Int32){
    if let element = self as? MasonElement {
      element.syncStyleParts(lowLow, lowHigh, highLow, highHigh)
      return
    }
    let low = UInt64(UInt32(bitPattern: lowHigh)) << 32 | UInt64(UInt32(bitPattern: lowLow))
    let high = UInt64(UInt32(bitPattern: highHigh)) << 32 | UInt64(UInt32(bitPattern: highLow))
    guard let view = self as? UIView else { return }
    let node = NSCMason.shared.nodeForView(view)
    node.style.setStateFromHalves(low, high)
    // Foreign views do not have a MasonElement requestLayout path to clear cached geometry.
    node.markDirty()
    (node.getRoot() ?? view).setNeedsLayout()
  }
  
  @objc public func mason_addView(_ view: UIView){
    guard let element = self as? MasonElement else { return }
    if(view.superview == element.uiView){
      return
    }
    if(view is MasonElement){
      element.append((view as! MasonElement))
    }else {
      element.append(node: element.node.mason.nodeForView(view))
    }
  }
  
  @objc public func mason_addView(_ view: UIView, at: Int){
    guard let element = self as? MasonElement else { return }
    if(view.superview == element.uiView){
      return
    }
    
    if(view is MasonElement){
      element.node.addChildAt((view as! MasonElement).node, at)
    }else {
      element.node.addChildAt(element.node.mason.nodeForView(view), at)
    }
  }
  
  
  @objc public func mason_markNodeDirty() {
    guard let element = self as? MasonElement else { return }
    markNodeDirty(element)
  }
  
  @objc public func mason_isNodeDirty() -> Bool {
    guard let element = self as? MasonElement else { return false }
    return isNodeDirty(element)
  }
  
  @objc public func mason_configure(_ block: (MasonStyle) -> Void) {
    guard let element = self as? MasonElement else { return }
    configure(element, block)
  }
  
  @discardableResult @objc public func mason_layout() -> MasonLayout {
    guard let element = self as? MasonElement else { return MasonLayout.empty}
    return layout(element)
  }
  
  @objc public func mason_compute(){
    guard let element = self as? MasonElement else { return }
    compute(element)
  }
  
  @objc public func mason_compute(width: Float, height: Float){
    guard let element = self as? MasonElement else { return }
    compute(element, width: width, height: height)
  }
  
  @objc public func mason_computeMaxContent() {
    guard let element = self as? MasonElement else { return }
    computeMaxContent(element)
  }
  
  @objc public func mason_computeMinContent() {
    guard let element = self as? MasonElement else { return }
    computeMinContent(element)
  }
  
  @objc public func mason_computeWithSize(_ width: Float, _ height: Float){
    guard let element = self as? MasonElement else { return }
    computeWidthSize(element, width: width, height: height)
  }
  
  @objc public func mason_computeWithViewSize() {
    guard let element = self as? MasonElement else { return }
    computeWithViewSize(element)
  }
  
  @objc public func mason_computeWithViewSize(layout: Bool) {
    guard let element = self as? MasonElement else { return }
    computeWithViewSize(element, layout: layout)
  }
  
  @objc public func mason_computeWithMaxContent(){
    guard let element = self as? MasonElement else { return }
    computeWithMaxContent(element)
  }

  /// Core's onMeasure in one call, see `MasonElement.measure`.
  @objc public func mason_measure(_ widthSpec: Int, _ heightSpec: Int, _ root: Bool, _ viewport: Bool) -> Double {
    guard let element = self as? MasonElement else { return 0 }
    return element.measure(widthSpec, heightSpec, root: root, viewport: viewport)
  }

  @objc public func mason_markRootComputeApplied(){
    guard let element = self as? MasonElement else { return }
    markRootComputeApplied(element)
  }

  /// `mason_markRootComputeApplied` plus the box the host measured against, so
  /// a later `autoComputeIfRoot` reuses it rather than the superview's bounds.
  @objc public func mason_markRootComputeAppliedWithSize(_ width: Float, _ height: Float){
    guard let element = self as? MasonElement else { return }
    markRootComputeApplied(element, width: width, height: height)
  }

  @objc public func mason_computeWithMinContent(){
    guard let element = self as? MasonElement else { return }
    computeWithMinContent(element)
  }
  
  @objc public func mason_attachAndApply(){
    guard let element = self as? MasonElement else { return }
    attachAndApply(element)
  }
  
  @objc public func mason_requestLayout(){
    guard let element = self as? MasonElement else { return }
    requestLayout(element)
  }
  
  @objc public func mason_invalidateLayout(){
    guard let element = self as? MasonElement else { return }
    requestLayout(element)
  }
  
  @objc public func mason_append(_ element: MasonElementObjc){
    guard let parent = self as? MasonElement else { return }
    guard let element = element as? MasonElement else { return }
    parent.append(element)
  }
  
  @objc public func mason_append(text: String){
    guard let element = self as? MasonElement else { return }
    append(element, text: text)
  }
  
  @objc public func mason_append(node: MasonNode){
    guard let element = self as? MasonElement else { return }
    append(element, node: node)
  }
  
  @objc public func mason_append(texts: [String]){
    guard let parent = self as? MasonElement else { return }
    append(parent, texts: texts)
  }
  
  @objc public func mason_append(elements: [MasonElementObjc]){
    guard let parent = self as? MasonElement else { return }
    guard let elements = elements as? [MasonElement] else { return }
    parent.append(elements: elements)
  }
  
  @objc public func mason_append(nodes: [MasonNode]){
    guard let parent = self as? MasonElement else { return }
    append(parent, nodes: nodes)
  }
  
  @objc public func mason_prepend(_ element: MasonElementObjc){
    guard let parent = self as? MasonElement else { return }
    guard let element = element as? MasonElement else { return }
    parent.prepend(element)
  }
  
  @objc public func mason_prepend(text: String){
    guard let parent = self as? MasonElement else { return }
    prepend(parent, text: text)
  }
  
  @objc public func mason_prepend(node: MasonNode){
    guard let parent = self as? MasonElement else { return }
    prepend(parent, node: node)
  }
  
  @objc public func mason_prepend(texts: [String]){
    guard let parent = self as? MasonElement else { return }
    prepend(parent, texts: texts)
  }
  
  @objc public func mason_prepend(elements: [MasonElementObjc]){
    guard let parent = self as? MasonElement else { return }
    guard let elements = elements as? [MasonElement] else { return }
    parent.prepend(elements: elements)
  }
  
  @objc public func mason_prepend(nodes: [MasonNode]){
    guard let parent = self as? MasonElement else { return }
    prepend(parent, nodes: nodes)
  }
  
  @objc public func mason_addChildAt(text: String, _ index: Int){
    guard let parent = self as? MasonElement else { return }
    addChildAt(parent, text: text, index: index)
  }
  
  @objc public func mason_addChildAt(element: MasonElementObjc, _ index: Int){
    guard let parent = self as? MasonElement else { return }
    guard let element = element as? MasonElement else { return }
    parent.addChildAt(element: element, index)
  }
  
  @objc public func mason_addChildAt(node: MasonNode, _ index: Int){
    guard let parent = self as? MasonElement else { return }
    addChildAt(parent, node: node, index: index)
  }
  
  @objc public func mason_replaceChildAt(text: String, _ index: Int){
    guard let parent = self as? MasonElement else { return }
    replaceChildAt(parent, text: text, index: index)
  }
  
  @objc public func mason_replaceChildAt(element: MasonElementObjc, _ index: Int){
    guard let parent = self as? MasonElement else { return }
    guard let element = element as? MasonElement else { return }
    parent.replaceChildAt(element: element, index)
  }
  
  @objc public func mason_replaceChildAt(node: MasonNode, _ index: Int){
    guard let parent = self as? MasonElement else { return }
    replaceChildAt(parent, node: node, index: index)
  }

  /// Remove the child node (view or text node) at `index` from the mason tree.
  /// Counterpart to `mason_addChildAt`; `MasonNode.removeChildAt` already
  /// handles both `MasonTextNode` and element children.
  @objc public func mason_removeChildAt(_ index: Int){
    guard let parent = self as? MasonElement else { return }
    _ = parent.node.removeChildAt(index: index)
  }

  /// Remove a specific child node (e.g. the `MasonTextNode` a framework stamped
  /// onto its JS text node) without needing its index.
  @objc public func mason_removeChildNode(_ node: MasonNode){
    guard let parent = self as? MasonElement else { return }
    _ = parent.node.removeChild(node)
  }
}
