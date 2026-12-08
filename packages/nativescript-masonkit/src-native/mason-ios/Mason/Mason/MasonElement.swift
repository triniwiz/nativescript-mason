//
//  MasonElement.swift
//  Mason
//
//  Created by Osei Fortune on 02/10/2025.
//
#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif
import FontManager

internal func create_layout(_ floats: UnsafePointer<Float>?, _ count: UInt) -> UnsafeMutableRawPointer? {
  guard let floats = floats else {return nil}
  let tree = MasonLayoutTree()
  tree.fromFloatPointer(floats, count: Int(count))
  let layout = MasonLayout(tree: tree, index: 0)
  return Unmanaged.passRetained(layout).toOpaque()
}

internal func apply_layout_delta_entries(
  _ context: UnsafeMutableRawPointer?,
  _ entries: UnsafePointer<CMasonLayoutDeltaEntry>?,
  _ count: UInt
) {
  guard let entries = entries, count > 0 else { return }
  let n = Int(count)
  for i in 0..<n {
    let entry = entries[i]
    guard let ptr = entry.apple_node else { continue }
    let node = Unmanaged<MasonNode>.fromOpaque(ptr).takeUnretainedValue()
    node.updateLayoutBox(entry.layout)
    node.markNeedsViewApply()
  }
}

@objc public protocol MasonElementObjc: NSObjectProtocol {
  @objc var style: MasonStyle { get }
  
  @objc var node: MasonNode { get }
  
  @objc var uiView: UIView { get }
}

public protocol MasonElement: NSObjectProtocol {
  var style: MasonStyle { get }
  
  var node: MasonNode { get }
  
  var uiView: UIView { get }
  
  var innerHTML: String {get set}
  
  func markNodeDirty()
  
  func isNodeDirty() -> Bool
  
  func configure(_ block: (MasonStyle) -> Void)
  
  @discardableResult func layout() -> MasonLayout
  
  func compute()
  
  func compute(_ width: Float, _ height: Float)
  
  func computeMaxContent()
  
  func computeMinContent()
  
  func computeWithSize(_ width: Float, _ height: Float)
  
  func computeWithViewSize()
  
  func computeWithViewSize(layout: Bool)
  
  func computeWithMaxContent()
  
  func computeWithMinContent()
  
  func attachAndApply()
  
  func requestLayout()
  
  func append(_ element: MasonElement)
  
  func append(text: String)
  
  func append(node: MasonNode)
  
  func append(texts: [String])
  
  func append(elements: [MasonElement])
  
  func append(nodes: [MasonNode])
  
  func prepend(_ element: MasonElement)
  
  func prepend(string: String)
  
  func prepend(node: MasonNode)
  
  func prepend(strings: [String])
  
  func prepend(elements: [MasonElement])
  
  func prepend(nodes: [MasonNode])
  
  func addChildAt(text: String, _ index: Int)
  
  func addChildAt(element: MasonElement, _ index: Int)
  
  func addChildAt(node: MasonNode, _ index: Int)
  
  func replaceChildAt(text: String, _ index: Int)
  
  func replaceChildAt(element: MasonElement, _ index: Int)
  
  func replaceChildAt(node: MasonNode, _ index: Int)
}


// Resolved CTFonts by face, size, weight and style: building one goes through
// font descriptors and is costly, and every text view asks for one.
private let ctFontCache: NSCache<NSString, CTFont> = {
  let cache = NSCache<NSString, CTFont>()
  cache.countLimit = 256
  // A font registered later (e.g. a `FontFace` that finished loading) can change a family's face.
  _ = NotificationCenter.default.addObserver(forName: NSNotification.Name(kCTFontManagerRegisteredFontsChangedNotification as String), object: nil, queue: nil) { [weak cache] _ in
    cache?.removeAllObjects()
  }
  return cache
}()

func ctFont(from cgFont: CGFont, fontSize: CGFloat, weight: UIFont.Weight, style: NSCFontStyle) -> CTFont {
  let key = "\(cgFont.postScriptName.map { $0 as String } ?? "")|\(fontSize)|\(weight.rawValue)|\(style.type.rawValue)" as NSString
  if let cached = ctFontCache.object(forKey: key) { return cached }
  let font = makeCTFont(from: cgFont, fontSize: fontSize, weight: weight, style: style)
  ctFontCache.setObject(font, forKey: key)
  return font
}

private func systemFontDesign(_ postScriptName: String) -> UIFontDescriptor.SystemDesign? {
  if postScriptName.contains("Mono") { return .monospaced }
  if postScriptName.contains("NewYork") { return .serif }
  if postScriptName.contains("Rounded") { return .rounded }
  return nil
}

// UIFont.Weight from `NSCUIFontWeight` → CSS weight.
private let cssWeights: [(CGFloat, Int)] = [
  (UIFont.Weight.thin.rawValue, 100), (UIFont.Weight.ultraLight.rawValue, 200),
  (UIFont.Weight.light.rawValue, 300), (UIFont.Weight.regular.rawValue, 400),
  (UIFont.Weight.medium.rawValue, 500), (UIFont.Weight.semibold.rawValue, 600),
  (UIFont.Weight.bold.rawValue, 700), (UIFont.Weight.heavy.rawValue, 800),
  (UIFont.Weight.black.rawValue, 900)
]

/// The CSS weight nearest a CoreText weight trait.
func cssWeight(trait: CGFloat) -> Int {
  return cssWeights.min { abs($0.0 - trait) < abs($1.0 - trait) }!.1
}

/// The CSS weight of a face: its OS/2 `usWeightClass`, else its weight trait.
///
/// Static faces report their trait on their own scale (Inter ExtraBold 0.6, Black 0.8),
/// so it can't rank them; a variable instance shares its file's OS/2 table, so it can't use that.
private func cssWeight(of face: CTFontDescriptor) -> Int {
  let traits = CTFontDescriptorCopyAttribute(face, kCTFontTraitsAttribute) as? [CFString: Any]
  let trait = CGFloat((traits?[kCTFontWeightTrait] as? NSNumber)?.doubleValue ?? 0)
  if CTFontDescriptorCopyAttribute(face, kCTFontVariationAttribute) == nil,
     let table = CTFontCopyTable(CTFontCreateWithFontDescriptor(face, 12, nil), CTFontTableTag(kCTFontTableOS2), []) as Data?,
     table.count >= 6 {
    let weight = Int(table[4]) << 8 | Int(table[5])
    if weight >= 1 && weight <= 1000 { return weight < 10 ? weight * 100 : weight }
  }
  return cssWeight(trait: trait)
}

/// CSS font matching order for `weight` when `desired` is asked for: lower sorts first.
private func weightRank(_ weight: Int, desired: Int) -> (Int, Int) {
  if desired >= 400 && desired <= 500 {
    if weight >= desired && weight <= 500 { return (0, weight - desired) }
    if weight < desired { return (1, desired - weight) }
    return (2, weight - 500)
  }
  if desired < 400 {
    return weight <= desired ? (0, desired - weight) : (1, weight - desired)
  }
  return weight >= desired ? (0, weight - desired) : (1, desired - weight)
}

private final class AppFaceEntry {
  let face: CTFontDescriptor?
  init(_ face: CTFontDescriptor?) { self.face = face }
}

private let appFaceCache: NSCache<NSString, AppFaceEntry> = {
  let cache = NSCache<NSString, AppFaceEntry>()
  cache.countLimit = 128
  _ = NotificationCenter.default.addObserver(forName: NSNotification.Name(kCTFontManagerRegisteredFontsChangedNotification as String), object: nil, queue: nil) { [weak cache] _ in
    cache?.removeAllObjects()
  }
  return cache
}()

/// The app's face for `family`, or nil when the family has no app faces.
///
/// As with several `@font-face` rules, the app's faces are matched the CSS way: style first,
/// then weight. This also keeps a hidden system font sharing the family name (iOS ships a
/// Bebas Neue in CoreUI) from winning.
private func appFace(family: String, weight: Int, italic: Bool) -> CTFontDescriptor? {
  let key = "\(family)|\(weight)|\(italic)" as NSString
  if let cached = appFaceCache.object(forKey: key) { return cached.face }
  let face = findAppFace(family: family, weight: weight, italic: italic)
  appFaceCache.setObject(AppFaceEntry(face), forKey: key)
  return face
}

private func findAppFace(family: String, weight: Int, italic: Bool) -> CTFontDescriptor? {
  let query = CTFontDescriptorCreateWithAttributes([kCTFontFamilyNameAttribute: family] as CFDictionary)
  let mandatory: Set<String> = [kCTFontFamilyNameAttribute as String]
  guard let faces = CTFontDescriptorCreateMatchingFontDescriptors(query, mandatory as CFSet) as? [CTFontDescriptor] else { return nil }
  // Faces registered from data have no URL.
  let appFaces = faces.filter { face in
    guard let url = CTFontDescriptorCopyAttribute(face, kCTFontURLAttribute) as? URL else { return true }
    return !url.path.contains("/System/Library/")
  }
  if appFaces.isEmpty { return nil }
  let candidates = appFaces.map { face -> (face: CTFontDescriptor, weight: Int, italic: Bool) in
    let traits = CTFontDescriptorCopyAttribute(face, kCTFontTraitsAttribute) as? [CFString: Any]
    let symbolic = CTFontSymbolicTraits(rawValue: (traits?[kCTFontSymbolicTrait] as? NSNumber)?.uint32Value ?? 0)
    return (face, cssWeight(of: face), symbolic.contains(.traitItalic))
  }
  // The requested style if the family has it, else the other one (synthesized).
  let styled = candidates.contains { $0.italic == italic } ? candidates.filter { $0.italic == italic } : candidates
  return styled.min { weightRank($0.weight, desired: weight) < weightRank($1.weight, desired: weight) }?.face
}

private func makeCTFont(from cgFont: CGFont, fontSize: CGFloat, weight: UIFont.Weight, style: NSCFontStyle) -> CTFont {
  // UIFont.Weight is already on CoreText's weight trait scale.
  let weightValue = weight.rawValue

  var traits: [CFString: Any] = [
    kCTFontWeightTrait: weightValue
  ]
  
  var symbolicTraits: CTFontSymbolicTraits = []
  switch(style.type) {
  case .normal:
    // noop
    break
  case .italic:
    symbolicTraits.insert(.traitItalic)
  case .oblique:
    symbolicTraits.insert(.traitItalic)
//    if style.obliqueAngle != nil {
//      // todo handle slant value
//      symbolicTraits.insert(.traitItalic)
//    }else {
//      symbolicTraits.insert(.traitItalic)
//    }
  @unknown default:
    //noop
    break
  }
  if weightValue >= UIFont.Weight.bold.rawValue {
    symbolicTraits.insert(.traitBold)
  }
  
  if !symbolicTraits.isEmpty {
    traits[kCTFontSymbolicTrait] = symbolicTraits.rawValue
  }
  
  let postScriptName = cgFont.postScriptName! as String
  
  // System fonts (PostScript names starting with ".") can't be resolved by name alone —
  // CoreText ignores weight traits when an explicit name like ".SFUI-Regular" is given.
  // Use the family name + traits so CoreText selects the correct weight variant.
  let isSystemFont = postScriptName.hasPrefix(".")

  var attributes: [CFString: Any] = [
    kCTFontSizeAttribute: fontSize,
    kCTFontTraitsAttribute: traits
  ]

  if isSystemFont {
    // Keep the system design ui-monospace, ui-serif and ui-rounded resolved to.
    var descriptor = UIFont.systemFont(ofSize: fontSize, weight: weight).fontDescriptor
    if let design = systemFontDesign(postScriptName), let designed = descriptor.withDesign(design) {
      descriptor = designed
    }
    return CTFontCreateWithFontDescriptor(descriptor as CTFontDescriptor, fontSize, nil)
  } else {
    // Resolve by FAMILY name + traits, not the exact PostScript name: pinning a
    // face makes CoreText ignore the weight trait. Fall back to the PostScript
    // name only if the family can't be determined.
    let baseCT = CTFontCreateWithGraphicsFont(cgFont, fontSize, nil, nil)
    if let familyName = CTFontCopyFamilyName(baseCT) as String? {
      if let face = appFace(family: familyName, weight: cssWeight(trait: weightValue), italic: symbolicTraits.contains(.traitItalic)) {
        return CTFontCreateWithFontDescriptor(face, fontSize, nil)
      }
      attributes[kCTFontFamilyNameAttribute] = familyName as CFString
    } else {
      attributes[kCTFontNameAttribute] = postScriptName as CFString
    }
  }

  let descriptor = CTFontDescriptorCreateWithAttributes(attributes as CFDictionary)

  return CTFontCreateWithFontDescriptor(descriptor, fontSize, nil)
}

extension MasonElement {
  
  /**
   * Serialising the live tree back to HTML is not implemented; the getter
   * returns the markup last assigned, which is what a round-trip through
   * `innerHTML` needs and is honest about the rest.
   */
  public var innerHTML: String {
    get {
      return node.assignedInnerHTML
    }
    set {
      node.assignedInnerHTML = newValue
      node.mason.htmlParser.parseInto(newValue, element: self)
    }
  }
  
  public func dispatch(_ event: MasonEvent) {
    node.mason.dispatch(event, node)
  }

  public func elementFromPoint(_ x: CGFloat, _ y: CGFloat) -> UIView? {
    return MasonElementHelpers.elementFromPoint(uiView, x: x, y: y)
  }
  
  /// Helper to get default text attributes for new text nodes
  public func getDefaultAttributes() -> [NSAttributedString.Key: Any] {
    return node.getDefaultAttributes()
  }
  

  public func syncStyle(_ low: String, _ high: String) {
    // JS sends each half as a signed 64-bit decimal, so a half with its top
    // bit set (white-space is bit 63) arrives negative.
    func parse(_ s: String) -> UInt64? {
      if let v = UInt64(s) { return v }
      return Int64(s).map { UInt64(bitPattern: $0) }
    }
    let lowValue = parse(low)
    let highValue = parse(high)
    if lowValue != nil || highValue != nil {
      syncStyle(low: lowValue ?? 0, high: highValue ?? 0)
    }
  }

  /// The dirty mask as four 32-bit parts, low to high; no string round trip.
  public func syncStyleParts(_ lowLow: Int32, _ lowHigh: Int32, _ highLow: Int32, _ highHigh: Int32) {
    let low = UInt64(UInt32(bitPattern: lowHigh)) << 32 | UInt64(UInt32(bitPattern: lowLow))
    let high = UInt64(UInt32(bitPattern: highHigh)) << 32 | UInt64(UInt32(bitPattern: highLow))
    syncStyle(low: low, high: high)
  }

  public func syncStyle(low l: UInt64, high h: UInt64) {
    // Border radii and colors written from JS only touch the buffer: load
    // the radii the renderer keeps, and refresh the cached draw flags as
    // the native setters do.
    let state = StateKeys(low: l, high: h)
    if state.contains(.borderRadius) {
      CSSBorderRenderer.syncBorderRadiusFromBuffer(style)
    }
    style.setStateFromHalves(l, h)
    let borderChanged = state.contains(.border) || state.contains(.borderStyle)
    if borderChanged || state.contains(.borderColor) || state.contains(.borderRadius) {
      // The renderer caches resolved widths per box size; a JS write keeps the size.
      style.mBorderRender.invalidateCache()
      if let view = node.view as? MasonUIView {
        view.invalidateDrawFlags()
      } else {
        node.view?.setNeedsDisplay()
      }
    }
  }
  
  public func addChildAt(text: String, _ index: Int) {
    node.addChildAt(MasonTextNode(mason: node.mason, data: text), index)
  }
  
  public func addChildAt(element: MasonElement, _ index: Int) {
    node.addChildAt(element.node, index)
  }
  
  public func addChildAt(node: MasonNode, _ index: Int) {
    self.node.addChildAt(node, index)
  }
  
  public func replaceChildAt(text: String, _ index: Int) {
    node.replaceChildAt(MasonTextNode(mason: node.mason, data: text), index)
  }
  
  public func replaceChildAt(element: MasonElement, _ index: Int) {
    node.replaceChildAt(element.node, index)
  }
  
  public func replaceChildAt(node: MasonNode, _ index: Int) {
    self.node.replaceChildAt(node, index)
  }
  
  public func removeAllChildren(){
    node.removeAllChildren()
  }
  
  public var style: MasonStyle {
    get {
      return node.style
    }
  }
  
  public func configure(_ block :(MasonStyle) -> Void) {
    node.inBatch = true
    block(node.style)
    node.inBatch = false
  }
  
  
  /// The MasonElement a layout pass has to start from — the document element
  /// when this node hangs off a document, otherwise the tree's own root.
  internal func rootLayoutElement() -> MasonElement? {
    let root = node.getRootNode()
    if root.type == .document {
      return MasonViewKind.element(root.document?.documentElement)
    }
    return MasonViewKind.element(root.view)
  }

  public func requestLayout() {
    node.markDirty()
    rootLayoutElement()?.setNeedsLayoutPass()
  }

  /// Runs a pending layout pass now, as geometry reads do on the web.
  /// Returns false when layout is still out of date (detached, or mid-layout).
  @discardableResult
  internal func flushPendingLayout() -> Bool {
    guard let root = rootLayoutElement() else { return false }
    guard root.computeCacheDirty || root.node.isDirty else { return true }
    guard !node.mason.inCompute, !root.isInLayout else { return false }
    root.autoComputeIfRoot()
    return !(root.computeCacheDirty || root.node.isDirty)
  }
  
  public func invalidate(markDirty: Bool = false) {
    //    if(markDirty){
    //      node.markDirty()
    //    }
    //    uiView.setNeedsDisplay()
  }
  
  public func invalidateLayout(){
    requestLayout()
  }
  
  
  public func addView(_ view: UIView){
    if(view.superview == uiView){
      return
    }
    
    if(!MasonViewKind.isTextContainer(self)){
      uiView.addSubview(view)
    }
    
    if(view is MasonElement){
      if let textView = self as? MasonText {
        textView.addChild((view as! MasonElement).node)
      }else {
        append((view as! MasonElement))
      }
    } else {
      let childNode = node.mason.nodeForView(view)
      
      if let textView = self as? MasonText {
        textView.addChild(childNode)
      } else {
        append(node: childNode)
      }
    }
  }
  
  public func addView(_ view: UIView, at: Int){
    if(view.superview == uiView){
      return
    }
    if(!MasonViewKind.isTextContainer(self)){
      if(at <= -1){
        uiView.addSubview(view)
      }else {
        uiView.insertSubview(view, at: at)
      }
    }
    
    
    if(view is MasonElement){
      node.addChildAt((view as! MasonElement).node, at)
    }else {
      node.addChildAt(node.mason.nodeForView(view), at)
    }
  }
  
  
  internal var computeCacheDirty: Bool {
    get { node.elementComputeCacheDirty }
    set { node.elementComputeCacheDirty = newValue }
  }

  internal var isInLayout: Bool {
    get { node.elementIsInLayout }
    set { node.elementIsInLayout = newValue }
  }
  
  internal func computeCache() -> CGSize {
    return node.elementComputeCache
  }
  
  internal func setComputeCache(_ value: CGSize) {
    node.elementComputeCache = value
    computeCacheDirty = true
  }

  private var _lastAutoComputeSize: CGSize {
    get { node.elementLastAutoComputeSize }
    set { node.elementLastAutoComputeSize = newValue }
  }

  /// The box the host framework measured this root against, in device pixels.
  ///
  /// `.zero` means "no host is driving this root", and `autoComputeIfRoot`
  /// falls back to the superview's bounds. See `markRootComputeApplied`.
  private var _hostRootSize: CGSize {
    get { node.elementHostRootSize }
    set { node.elementHostRootSize = newValue }
  }

  private var layoutPassScheduled: Bool {
    get { node.elementLayoutPassScheduled }
    set { node.elementLayoutPassScheduled = newValue }
  }

  /// Ask for one layout pass over this root, at most once per run-loop turn.
  ///
  /// Building a screen is thousands of individual mutations, each calling
  /// `requestLayout()`; running a synchronous full pass per mutation makes the
  /// page quadratic in node count. Worse, a pass itself produces mutations
  /// (measurement resolving text styles calls back into `requestLayout()`),
  /// so an uncoalesced queued pass per mutation grows without bound.
  ///
  /// `setNeedsLayout()` lets UIKit run the pass at the normal point in the
  /// frame via `autoComputeIfRoot()`; the queued block is the backstop for a
  /// root not yet in a window, and no-ops once UIKit already did the work.
  internal func setNeedsLayoutPass() {
    uiView.setNeedsLayout()

    if layoutPassScheduled { return }
    layoutPassScheduled = true

    DispatchQueue.main.async { [weak self] in
      guard let self = self else { return }
      self.layoutPassScheduled = false
      guard !self.isInLayout else {
        // A pass is running right now; it will observe the dirt we just
        // marked, or the next mutation reschedules. Never queue a second one.
        return
      }
      // Queued while detached and attached since: laying this out as a root now
      // would move it to the origin. Hand the pass to the tree's real root.
      if let root = self.rootLayoutElement(), root.uiView !== self.uiView {
        root.setNeedsLayoutPass()
        return
      }
      guard self.node.isDirty || self.computeCacheDirty else { return }
      // UIKit is about to run autoComputeIfRoot for this root at the host's box;
      // computing here at the frame size as well would lay the tree out twice.
      if self.autoComputeWillRun { return }
      self.isInLayout = true
      defer { self.isInLayout = false }
      self.computeWithViewSize(layout: true)
    }
  }

  /// True when the pending setNeedsLayout is guaranteed to reach autoComputeIfRoot.
  private var autoComputeWillRun: Bool {
    guard let view = uiView as? MasonUIView, view.window != nil, !view.isScrollingNow else { return false }
    guard let superview = view.superview, !MasonViewKind.isElement(superview) else { return false }
    let size = superview.bounds.size
    return size.width > 0 || size.height > 0
  }

  /// Auto-compute layout when this is a root Mason view (parent isn't a
  /// MasonElement). Call from layoutSubviews; mirrors Android's onMeasure.
  public func autoComputeIfRoot() {
    guard !MasonViewKind.isElement(uiView.superview) else { return }
    guard let parentSize = uiView.superview?.bounds.size else { return }
    // Zero parent bounds (transitions, pre-Auto-Layout): skip but keep dirty
    // flags so the next real-size call recomputes instead of hitting stale cache.
    guard parentSize.width > 0 || parentSize.height > 0 else { return }
    // Once a view has measured, stop recomputing it while it sits off-window in
    // a navigation back stack. New pages still get their first pre-window pass.
    if _lastAutoComputeSize != .zero, uiView.window == nil { return }
    if _lastAutoComputeSize != parentSize || computeCacheDirty || node.isDirty {
      _lastAutoComputeSize = parentSize
      let scale = NSCMason.scale
      // A host's measure pass hands us the box it wants, which isn't always
      // the superview's bounds — a Page measures against the safe area while
      // its own view spans the whole screen. Prefer that box; the superview
      // is only the fallback for a root nobody else measures.
      let hostSize = _hostRootSize
      let w: Float
      let h: Float
      if hostSize != .zero {
        w = Float(hostSize.width)
        h = Float(hostSize.height)
      } else {
        w = scale * Float(parentSize.width)
        h = scale * Float(parentSize.height)
      }

      // A foreign ancestor is laying us out (e.g. via layoutIfNeeded) while
      // an outer Mason tree's compute already holds Rust's lock — defer
      // instead of re-entering Rust on the same thread.
      if node.mason.inCompute {
        computeNestedRootLater(w, h)
        return
      }
      node.nestedComputePending = false
      let stale = computeStale(w, h)

      // Preserve root view's frame — managed by the parent, not Mason.
      let savedFrame = uiView.frame
      isInLayout = true
      defer { isInLayout = false }
      computeWithSize(w, h)
      computeCacheDirty = false
      if uiView.frame != savedFrame {
        uiView.frame = savedFrame
      }
      if stale { invalidateForeignHost() }
    }
  }

  /// NativeScript's JS measure pass computes+applies a root view directly,
  /// then sets its frame (triggering layoutSubviews). Call this right after so
  /// autoComputeIfRoot treats the parent size as already satisfied, instead of
  /// recomputing and overriding a max-content measurement with exact bounds.
  ///
  /// This no-argument form says nothing about the box the host used, so a later
  /// pass (a style mutation redirties the node) falls back to the superview's
  /// bounds. Prefer `markRootComputeApplied(_:_:)` whenever the host has a size
  /// to give.
  public func markRootComputeApplied() {
    guard !MasonViewKind.isElement(uiView.superview) else { return }
    guard let parentSize = uiView.superview?.bounds.size else { return }
    _hostRootSize = .zero
    _lastAutoComputeSize = parentSize
    computeCacheDirty = false
  }

  /// As above, but records the box (in device pixels) the host measured this
  /// root against, so any later `autoComputeIfRoot` reuses it instead of the
  /// superview's bounds. Marking is not optional for a root the host drives:
  /// without it the first style mutation redirties the node and the next
  /// `layoutSubviews` silently recomputes the whole subtree at the wrong size.
  public func markRootComputeApplied(_ width: Float, _ height: Float) {
    guard !MasonViewKind.isElement(uiView.superview) else { return }
    guard let parentSize = uiView.superview?.bounds.size else { return }
    _hostRootSize = CGSize(width: CGFloat(width), height: CGFloat(height))
    _lastAutoComputeSize = parentSize
    computeCacheDirty = false
  }

  public func append(_ element: MasonElement){
    node.appendChild(element.node)
  }
  
  public func append(text: String){
    if(MasonViewKind.isTextContainer(uiView)){
      node.appendChild(MasonTextNode(mason: node.mason, data: text, attributes: (uiView as! TextContainer).defaultAttributes))
    }else {
      node.appendChild(MasonTextNode(mason: node.mason, data: text))
    }
  }
  
  public func append(node childNode: MasonNode){
    node.appendChild(childNode)
  }
  
  
  public func append(texts: [String]){
    guard !texts.isEmpty else { return }
    
    let nodes = texts.map { text in
      MasonTextNode(mason: node.mason, data: text)
    }
    
    for node in nodes {
      self.node.appendChild(node)
    }
    
  }
  
  public func append(nodes: [MasonNode]){
    guard !nodes.isEmpty else { return }
    for node in nodes {
      self.node.appendChild(node)
    }
  }
  
  public func append(elements: [MasonElement]){
    guard !elements.isEmpty else { return }
    
    for element in elements {
      self.node.appendChild(element.node)
    }
    
  }
  
  public func markNodeDirty() {
    node.markDirty()
  }
  
  public func isNodeDirty() -> Bool {
    return node.isDirty
  }
  
  
  @discardableResult public func layout() -> MasonLayout {
    
    let points = mason_node_layout(node.mason.nativePtr,
                                   node.nativePtr, create_layout)
    
    guard let points = points else {
      return MasonLayout.empty
    }
    
    let layout: MasonLayout = Unmanaged.fromOpaque(points).takeRetainedValue()
    return layout
  }
  
  public func compute() {
    let mason = node.mason
    if mason.inCompute { return } // re-entrant compute → skip to avoid Rust RWLock deadlock
    runPass { mason_node_compute(mason.nativePtr, node.nativePtr); return nil }
  }

  public func compute(_ width: Float, _ height: Float) {
    let mason = node.mason
    if mason.inCompute { return } // re-entrant compute → skip to avoid Rust RWLock deadlock
    runPass { mason_node_compute_wh(mason.nativePtr, node.nativePtr, width, height); return nil }
    setComputeCache(CGSize(width: CGFloat(width), height: CGFloat(height)))
  }

  public func computeMaxContent() {
    let mason = node.mason
    if mason.inCompute { return } // re-entrant compute → skip to avoid Rust RWLock deadlock
    runPass { mason_node_compute_max_content(mason.nativePtr, node.nativePtr); return nil }
    setComputeCache(CGSize(width: CGFloat(-2), height: CGFloat(-2)))
  }

  public func computeMinContent() {
    let mason = node.mason
    if mason.inCompute { return } // re-entrant compute → skip to avoid Rust RWLock deadlock
    runPass { mason_node_compute_min_content(mason.nativePtr, node.nativePtr); return nil }
    setComputeCache(CGSize(width: CGFloat(-1), height: CGFloat(-1)))
  }

  public func computeWithSize(_ width: Float, _ height: Float){
    let mason = node.mason
    if mason.inCompute { return } // re-entrant compute → skip to avoid Rust RWLock deadlock
    setComputeCache(CGSize(width: CGFloat(width), height: CGFloat(height)))
    runDeltaPass { sinceEpoch in
      mason_node_compute_wh_and_layout_delta(
        mason.nativePtr, node.nativePtr, width, height, sinceEpoch, nil, apply_layout_delta_entries
      )
    }
  }

  public func computeWithViewSize(){
    computeWithViewSize(layout: false)
  }

  public func computeWithViewSize(layout: Bool){
    let w = Float(uiView.frame.size.width) * NSCMason.scale
    let h = Float(uiView.frame.size.height) * NSCMason.scale
    if(layout){
      computeWithSize(w, h)
    } else {
      compute(w, h)
    }
  }

  public func computeWithMaxContent(){
    let mason = node.mason
    if mason.inCompute { return } // re-entrant compute → skip to avoid Rust RWLock deadlock
    runDeltaPass { sinceEpoch in
      mason_node_compute_max_content_and_layout_delta(
        mason.nativePtr, node.nativePtr, sinceEpoch, nil, apply_layout_delta_entries
      )
    }
    setComputeCache(CGSize(width: CGFloat(-2), height: CGFloat(-2)))
  }

  public func computeWithMinContent(){
    let mason = node.mason
    if mason.inCompute { return } // re-entrant compute → skip to avoid Rust RWLock deadlock
    runDeltaPass { sinceEpoch in
      mason_node_compute_min_content_and_layout_delta(
        mason.nativePtr, node.nativePtr, sinceEpoch, nil, apply_layout_delta_entries
      )
    }
    setComputeCache(CGSize(width: CGFloat(-1), height: CGFloat(-1)))
  }

  /// Runs a compute with Rust's lock held and applies the layout it returns.
  /// Roots a foreign host measured meanwhile are computed right after, and the
  /// pass reruns (at most twice) when one of them had reported a stale size.
  private func runPass(_ compute: () -> UnsafeMutableRawPointer?) {
    let mason = node.mason
    mason.passDepth += 1
    defer {
      mason.passDepth -= 1
      if mason.passDepth == 0 { mason.endPass() }
    }
    for _ in 0..<3 {
      mason.inCompute = true
      let points = compute()
      mason.inCompute = false
      if let points = points {
        let layout: MasonLayout = Unmanaged.fromOpaque(points).takeRetainedValue()
        MasonElementHelpers.applyToView(node, layout)
      }
      if !mason.settleDeferredRoots() { return }
    }
  }

  /// Runs a compute + incremental delta push with Rust's lock held and applies only dirty subtrees.
  private func runDeltaPass(_ compute: (UInt64) -> UInt64) {
    let mason = node.mason
    mason.passDepth += 1
    defer {
      mason.passDepth -= 1
      if mason.passDepth == 0 { mason.endPass() }
    }
    for _ in 0..<3 {
      let sinceEpoch = node.lastExportedEpoch
      mason.inCompute = true
      let newEpoch = compute(sinceEpoch)
      mason.inCompute = false
      node.lastExportedEpoch = newEpoch
      MasonElementHelpers.applyDirtySubtrees(node)
      if !mason.settleDeferredRoots() { return }
    }
  }

  /// Computes this root for the box its host offers (device px, -2 is
  /// max-content per axis) and claims it for autoComputeIfRoot. Returns its size.
  internal func computeRoot(_ width: Float, _ height: Float) -> CGSize {
    if width == -2 && height == -2 {
      computeWithMaxContent()
      markRootComputeApplied()
    } else {
      computeWithSize(width, height)
      markRootComputeApplied(width, height)
    }
    return layoutSize
  }

  private var layoutSize: CGSize {
    let box = node.layoutBox
    return CGSize(width: CGFloat(box.width), height: CGFloat(box.height))
  }

  /// Core's onMeasure. A root computes for its host's specs, each axis on its
  /// own (UNSPECIFIED or AT_MOST 0 is max-content); `viewport` clamps a scroll
  /// container to them. Returns device px packed as width * 2^24 + height.
  public func measure(_ widthSpec: Int, _ heightSpec: Int, root: Bool, viewport: Bool) -> Double {
    var size: CGSize
    if root {
      let (width, widthMode) = MasonElementHelpers.decodeMeasureSpec(widthSpec)
      let (height, heightMode) = MasonElementHelpers.decodeMeasureSpec(heightSpec)
      let w: Float = widthMode == .unspecified || (widthMode == .atMost && width == 0) ? -2 : Float(width)
      let h: Float = heightMode == .unspecified || (heightMode == .atMost && height == 0) ? -2 : Float(height)
      size = node.mason.inCompute ? deferredRootSize(w, h) : computeRoot(w, h)
      if viewport {
        if w != -2 { size.width = widthMode == .exactly ? CGFloat(width) : min(size.width, CGFloat(width)) }
        if h != -2 { size.height = heightMode == .exactly ? CGFloat(height) : min(size.height, CGFloat(height)) }
      }
    } else {
      size = layoutSize
    }
    let w = max(0, size.width.rounded()), h = max(0, size.height.rounded())
    return Double(w) * 16_777_216 + Double(h)
  }

  /// A root measured while an outer compute holds Rust's lock can't compute
  /// now. Reuse a size settled earlier in this pass, or queue the compute for
  /// when the outer one returns and report the current size until then.
  private func deferredRootSize(_ width: Float, _ height: Float) -> CGSize {
    let available = CGSize(width: CGFloat(width), height: CGFloat(height))
    if let settled = node.settledRootSizes.first(where: { $0.available == available }) {
      return settled.size
    }
    let current = layoutSize
    let mason = node.mason
    if node.deferredRootSizes.isEmpty { mason.deferredRoots.append(node) }
    if !node.deferredRootSizes.contains(where: { $0.available == available }) {
      node.deferredRootSizes.append(MasonRootSize(available: available, size: current))
    }
    if node.deferredRootLeaf == nil { node.deferredRootLeaf = mason.measuringForeignView }
    return current
  }

  /// Runs the computes `deferredRootSize` queued. True when one differs from
  /// the size reported, after dirtying the foreign leaf that hosts this root.
  internal func settleDeferredSizes() -> Bool {
    let queued = node.deferredRootSizes
    let leaf = node.deferredRootLeaf
    node.deferredRootSizes.removeAll()
    node.deferredRootLeaf = nil
    var stale = false
    for entry in queued {
      let size = computeRoot(Float(entry.available.width), Float(entry.available.height))
      node.settledRootSizes.append(MasonRootSize(available: entry.available, size: size))
      if size != entry.size { stale = true }
    }
    if !queued.isEmpty { node.mason.settledRoots.append(node) }
    guard stale, let host = leaf ?? foreignHostLeaf()?.leaf else { return false }
    host.setNeedsLayout()
    node.mason.nodeForView(host).markDirty()
    return true
  }

  public func attachAndApply(){
    let newEpoch = mason_node_layout_delta(
      node.mason.nativePtr,
      node.nativePtr,
      node.lastExportedEpoch,
      nil,
      apply_layout_delta_entries
    )
    node.lastExportedEpoch = newEpoch
    MasonElementHelpers.applyDirtySubtrees(node)
  }

  /// Whether a compute for `(width, height)` would change anything already applied.
  internal func computeStale(_ width: Float, _ height: Float) -> Bool {
    if computeCacheDirty || !node.isLayoutValid { return true }
    let cache = computeCache()
    return Float(cache.width) != width || Float(cache.height) != height
  }

  /// The nearest foreign (non-Mason) ancestor `leaf` and the Mason `host`
  /// whose tree it's a leaf of; nil if this element's own parent is a MasonElement.
  private func foreignHostLeaf() -> (leaf: UIView, host: MasonElement)? {
    var leaf: UIView = uiView
    var parent: UIView? = uiView.superview
    while let candidate = parent, !(candidate is MasonElement) {
      leaf = candidate
      parent = candidate.superview
    }
    guard let host = parent as? MasonElement else { return nil }
    return (leaf, host)
  }

  /// Nudge the nearest foreign host to re-measure this root now that it has a real size.
  internal func invalidateForeignHost() {
    guard let (leaf, host) = foreignHostLeaf() else { return }
    uiView.setNeedsLayout()
    leaf.setNeedsLayout()
    host.node.mason.nodeForView(leaf).markDirty()
    host.invalidateLayout()
  }

  /// Compute once the outer pass releases Rust's lock, then nudge the
  /// foreign host to re-measure now that this root has a real size.
  internal func computeNestedRootLater(_ widthArg: Float, _ heightArg: Float) {
    guard computeStale(widthArg, heightArg) else { return }
    // A later re-measure with different sizes must win over the values that scheduled this.
    node.nestedComputeWidth = widthArg
    node.nestedComputeHeight = heightArg
    if node.nestedComputePending { return }
    node.nestedComputePending = true
    DispatchQueue.main.async { [weak self] in
      guard let self = self else { return }
      guard self.node.nestedComputePending else { return }
      self.node.nestedComputePending = false
      self.computeWithSize(self.node.nestedComputeWidth, self.node.nestedComputeHeight)
      self.computeCacheDirty = false
      self.invalidateForeignHost()
    }
  }
}


extension MasonElement {
  
  public func prepend(_ element: MasonElement) {
    node.addChildAt(element.node, 0)
  }
  
  public func prepend(string: String) {
    let textNode = MasonTextNode(mason: node.mason, data: string)
    node.addChildAt(textNode, 0)
  }
  
  public func prepend(node childNode: MasonNode) {
    node.addChildAt(childNode, 0)
  }
  
  public func prepend(strings: [String]) {
    guard !strings.isEmpty else { return }
    
    // Create text nodes
    let textNodes = strings.map { text in
      MasonTextNode(mason: node.mason, data: text)
    }
    
    // Insert at beginning of author tree
    node.children.insert(contentsOf: textNodes, at: 0)
    for textNode in textNodes {
      textNode.parent = node
    }
    
    // Handle via anonymous containers
    for (index, textNode) in textNodes.enumerated() {
      let container = node.getOrCreateAnonymousTextContainer()
      if let masonText = container.view as? MasonText {
        masonText.insertChild(textNode, at: index)
      }
    }
    
    node.markDirty()
  }
  
  public func prepend(elements: [MasonElement]) {
    guard !elements.isEmpty else { return }
    
    let nodes = elements.map { $0.node }
    prepend(nodes: nodes)
  }
  
  public func prepend(nodes: [MasonNode]) {
    guard !nodes.isEmpty else { return }
    
    // Separate real nodes from text nodes
    var realNodes: [OpaquePointer] = []
    var textNodes: [MasonNode] = []
    
    for childNode in nodes {
      // Remove from old parent
      if let oldParent = childNode.parent {
        oldParent.removeChild(childNode)
      }
      
      if let childPtr = childNode.nativePtr {
        realNodes.append(childPtr)
      } else if childNode.type == .text {
        textNodes.append(childNode)
      }
    }
    
    // Insert at beginning of author tree
    node.children.insert(contentsOf: nodes, at: 0)
    for childNode in nodes {
      childNode.parent = node
      if let childView = childNode.view {
        if(!MasonViewKind.isTextContainer(self.uiView)){
          node.view?.addSubview(childView)
        }
      }
    }
    
    // Batch prepend real nodes to layout tree (reversed to maintain order)
    if !realNodes.isEmpty {
      var optionalNodes = realNodes.reversed().map { Optional($0) }
      mason_node_prepend_children(node.mason.nativePtr, node.nativePtr, &optionalNodes, UInt(realNodes.count))
    }
    
    // Handle text nodes via anonymous containers
    if !textNodes.isEmpty {
      for (index, textNode) in textNodes.enumerated() {
        let container = node.getOrCreateAnonymousTextContainer()
        if let masonText = container.view as? MasonText {
          masonText.insertChild(textNode, at: index)
        }
      }
    }
    
    node.markDirty()
  }
}

extension UIView {
  @objc(mason_elementFromPoint:y:)
  public func mason_elementFromPoint(_ x: CGFloat, y: CGFloat) -> UIView? {
    return MasonElementHelpers.elementFromPoint(self, x: x, y: y)
  }
}


/// A root's size for the box (device px, -2 max-content) its host measured it in.
internal struct MasonRootSize {
  let available: CGSize
  let size: CGSize
}

internal enum MasonSpecMode {
  case unspecified, exactly, atMost
}

class MasonElementHelpers: NSObject {
  /// Decodes a core measure spec: mode in the top two bits, device px below.
  static func decodeMeasureSpec(_ spec: Int) -> (Int, MasonSpecMode) {
    let bits = UInt32(truncatingIfNeeded: spec)
    let size = Int(bits & 0x3FFF_FFFF)
    switch bits >> 30 {
    case 1: return (size, .exactly)
    case 2: return (size, .atMost)
    default: return (size, .unspecified)
    }
  }

  @objc public static func elementFromPoint(_ root: UIView, x: CGFloat, y: CGFloat) -> UIView? {
    return hitTest(root, CGPoint(x: x + root.bounds.origin.x, y: y + root.bounds.origin.y))
  }

  private static func contains(_ view: UIView, _ point: CGPoint) -> Bool {
    return view.bounds.contains(point)
  }

  private static func clipsAxis(_ value: Overflow, _ contentExtent: CGFloat, _ viewExtent: CGFloat) -> Bool {
    switch value {
    case .Hidden, .Scroll, .Clip:
      return true
    case .Auto:
      return contentExtent > viewExtent
    default:
      return false
    }
  }

  private static func clippedOutside(_ view: UIView, _ point: CGPoint) -> Bool {
    guard let element = view as? MasonElement else {
      return !contains(view, point)
    }
    if !element.style.isValueInitialized {
      return false
    }

    let overflow = element.style.overflow
    let layout = element.node.layoutBox
    let contentWidth = CGFloat(layout.contentWidth.isNaN ? 0 : layout.contentWidth / NSCMason.scale)
    let contentHeight = CGFloat(layout.contentHeight.isNaN ? 0 : layout.contentHeight / NSCMason.scale)
    let clipsX = clipsAxis(overflow.x, contentWidth, view.bounds.width)
    let clipsY = clipsAxis(overflow.y, contentHeight, view.bounds.height)

    return (clipsX && (point.x < view.bounds.minX || point.x >= view.bounds.maxX))
      || (clipsY && (point.y < view.bounds.minY || point.y >= view.bounds.maxY))
  }

  private static func zSortedSubviews(_ view: UIView) -> [UIView] {
    return view.subviews.enumerated().sorted { lhs, rhs in
      let left = lhs.element
      let right = rhs.element
      if left.backingLayer.zPosition == right.backingLayer.zPosition {
        return lhs.offset < rhs.offset
      }
      return left.backingLayer.zPosition < right.backingLayer.zPosition
    }.map { $0.element }
  }

  /// True when overflowing, unclipped children of `view` may be hit at `point` outside its bounds.
  internal static func overflowMayHit(_ view: UIView, _ point: CGPoint) -> Bool {
    guard let element = view as? MasonElement, !view.isHidden, view.alpha > 0.01,
          view.isUserInteractionEnabled, !view.clipsToBounds, !view.subviews.isEmpty else { return false }
    let layout = element.node.layoutBox
    let contentWidth = CGFloat(layout.contentWidth.isNaN ? 0 : layout.contentWidth / NSCMason.scale)
    let contentHeight = CGFloat(layout.contentHeight.isNaN ? 0 : layout.contentHeight / NSCMason.scale)
    guard contentWidth > view.bounds.width || contentHeight > view.bounds.height else { return false }
    return !clippedOutside(view, point) && MasonStyle.clipPathAllows(view, point)
  }

  private static func hitTest(_ view: UIView, _ point: CGPoint) -> UIView? {
    // A 0x0 box can still have visible overflowing children; only it can't be hit itself.
    if view.isHidden || view.alpha <= 0.01 {
      return nil
    }
    if clippedOutside(view, point) || !MasonStyle.clipPathAllows(view, point) {
      return nil
    }

    let children = zSortedSubviews(view)
    for child in children.reversed() {
      let childPoint = child.convert(point, from: view)
      if let hit = hitTest(child, childPoint) {
        return hit
      }
    }

    let skipped = (view as? MasonElement)?.node.pointerEvents == MasonPointerEventsValue.none
    return contains(view, point) && !skipped ? view : nil
  }
  
  public static func applyToView(_ node: MasonNode , _ layout: MasonLayout){
    let previousBox = node.appliedLayoutBox
    let hadApplied = node.hasAppliedLayoutBox
    node.computedLayout = layout
    node.needsViewApply = false
    node.hasPendingViewApply = false
    node.needsShadowReconcile = false
    if let view = node.view, !(view is MasonBr.FakeView) {
      // Keep `display: none` out of the render tree. The style setter already
      // does this, but a view can be created after its style was applied (the
      // native view is built lazily), so reassert it here where every laid-out
      // node passes through — otherwise a hidden subtree keeps painting at
      // whatever frame it last had, on top of the content that replaced it.
      let removed = node.style.display == .None || MasonDetails.isHidden(node)
      let hidden = removed || node.style.hidesView
      if view.isHidden != hidden {
        view.isHidden = hidden
      }
      if removed {
        return
      }
      // Same box, style and view as the last pass: only the children can need work.
      // Foreign views (sizeThatFits fallback) and inline boxes (placed by their text) always apply.
      let unchanged = node.appliedView === view && node.appliedStyleVersion == node.style.styleVersion
        && hadApplied && previousBox.sameBox(as: node.layoutBox)
        && MasonViewKind.isElement(view) && !(view.superview is MasonText)
      if !unchanged {
        _ = applyBox(node, view, node.layoutBox)
        node.appliedView = view
        node.appliedStyleVersion = node.style.styleVersion
        node.appliedLayoutBox = node.layoutBox
        node.hasAppliedLayoutBox = true
      }
    }
    
    if layout.hasChildren {
      // Sweep orphaned outset-shadow layers (safety net for missed per-child
      // willMove cleanup under heavy churn).
      reconcileShadowLayers(node.view)
      applyToChildren(node, layout)
    }

    if node.hasPendingScroll { (node.view as? MasonUIView)?.applyPendingScroll() }
  }

  /// Applies only subtrees marked dirty by Rust delta push or local side-effect flags
  /// (visual-only styleVersion changes, lazy views, pending scrolls, shadow-layer churn,
  /// flattened text / inline boxes, and fixed/sticky descendants of shifted ancestors).
  internal static func applyDirtySubtrees(
    _ node: MasonNode,
    ancestorMoved: Bool = false,
    forceInlineBoxes: Bool = false
  ) {
    let selfDirty = node.needsViewApply
    let descDirty = node.hasPendingViewApply
    let shadowDirty = node.needsShadowReconcile
    let needsFixedSticky = ancestorMoved && (node.hasFixedOrStickyDescendant || node.isFixedOrSticky)
    if !selfDirty && !descDirty && !shadowDirty && !needsFixedSticky && !forceInlineBoxes && !node.hasPendingScroll {
      return
    }
    node.needsViewApply = false
    node.hasPendingViewApply = false
    node.needsShadowReconcile = false

    var moved = false
    var appliedTextContainer = false

    if let view = node.view, !(view is MasonBr.FakeView) {
      let removed = node.style.display == .None || MasonDetails.isHidden(node)
      let hidden = removed || node.style.hidesView
      if view.isHidden != hidden {
        view.isHidden = hidden
      }
      if removed {
        return
      }
      let isInlineBox = view.superview is MasonText
      let forceSelf = (ancestorMoved && node.isFixedOrSticky) || (forceInlineBoxes && isInlineBox)
      if selfDirty || forceSelf || node.appliedView !== view || node.appliedStyleVersion != node.style.styleVersion {
        let unchanged = !forceSelf
          && node.appliedView === view
          && node.appliedStyleVersion == node.style.styleVersion
          && node.hasAppliedLayoutBox
          && node.appliedLayoutBox.sameBox(as: node.layoutBox)
          && MasonViewKind.isElement(view)
          && !isInlineBox
        if !unchanged {
          moved = applyBox(node, view, node.layoutBox)
          node.appliedView = view
          node.appliedStyleVersion = node.style.styleVersion
          node.appliedLayoutBox = node.layoutBox
          node.hasAppliedLayoutBox = true
          if view is MasonText {
            appliedTextContainer = true
          }
        }
      }
    }

    let passMoved = ancestorMoved || moved
    let passForceInlineBoxes = forceInlineBoxes || appliedTextContainer
    let hasChildren = node.layoutBox.childCount > 0 || !node.children.isEmpty
    if hasChildren {
      if selfDirty || descDirty || shadowDirty {
        reconcileShadowLayers(node.view)
      }
      if descDirty || (passMoved && node.hasFixedOrStickyDescendant) || passForceInlineBoxes {
        applyDirtyChildren(node, ancestorMoved: passMoved, forceInlineBoxes: passForceInlineBoxes)
      }
    }

    if node.hasPendingScroll { (node.view as? MasonUIView)?.applyPendingScroll() }
  }

  private static func applyDirtyChildren(
    _ node: MasonNode,
    ancestorMoved: Bool,
    forceInlineBoxes: Bool
  ) {
    let parentText = MasonViewKind.textContainer(node.view)
    for child in node.children where child.nativePtr != nil {
      if child.type == .text {
        continue
      }

      // A flattened text container is drawn by its parent, but its inline boxes are still laid out.
      if let parentText = parentText, let childText = MasonViewKind.textContainer(child.view),
         parentText.engine.shouldFlattenTextContainer(childText) {
        if child.needsViewApply || child.hasPendingViewApply || forceInlineBoxes || child.view?.frame != .zero {
          child.needsViewApply = false
          child.hasPendingViewApply = false
          child.view?.frame = .zero
          applyDirtyChildren(child, ancestorMoved: ancestorMoved, forceInlineBoxes: forceInlineBoxes)
        }
        continue
      }

      applyDirtySubtrees(child, ancestorMoved: ancestorMoved, forceInlineBoxes: forceInlineBoxes)
    }
  }
  
  
  
  private static func applyToChildren(_ node: MasonNode, _ layout: MasonLayout) {
    if layout.isInlineBacked {
      let parentText = MasonViewKind.textContainer(node.view)
      for child in node.children where child.nativePtr != nil {
        if child.type == .text {
          continue
        }
        let childLayout = child.computedLayout
        if let parentText = parentText, let childText = MasonViewKind.textContainer(child.view),
           parentText.engine.shouldFlattenTextContainer(childText) {
          child.view?.frame = .zero
          child.computedLayout = childLayout
          applyToChildren(child, childLayout)
          continue
        }
        applyToView(child, childLayout)
      }
      return
    }
    let tree = layout.tree
    let childCount = tree.childCount[layout.index]
    guard childCount > 0 else { return }
    let parentText = MasonViewKind.textContainer(node.view)
    let start = tree.childStart[layout.index]
    // Children with a nativePtr line up with the Rust layout tree's children,
    // flattened text containers included.
    var i = 0
    for child in node.children where child.nativePtr != nil {
      if i >= childCount { break }
      let childLayout = MasonLayout(tree: tree, index: tree.childIndices[start + i])
      i += 1
      if child.type == .text {
        continue
      }

      // A flattened text container is drawn by its parent, but its inline boxes are still laid out.
      if let parentText = parentText, let childText = MasonViewKind.textContainer(child.view),
         parentText.engine.shouldFlattenTextContainer(childText) {
        child.view?.frame = .zero
        child.computedLayout = childLayout
        applyToChildren(child, childLayout)
        continue
      }

      applyToView(child, childLayout)
    }
  }

  /// Applies `layout` to `view`: frame, clipping, mask, shadow and scroll content size.
  /// Returns true when the view's frame changed.
  @discardableResult
  private static func applyBox(_ node: MasonNode, _ view: UIView, _ layout: MasonLayoutBox) -> Bool {
    var isTextView = false
    var realLayout = layout
    var hasWidthConstraint: Bool = false
    var hasHeightConstraint: Bool = false
    // One read each: these getters decode the style buffer every call.
    let nodeOverflow = node.style.overflow
    if let view = view as? MasonText {
      isTextView = true
      realLayout = view.node.layoutBox
      let styleSize = view.node.style.size
      hasWidthConstraint = styleSize.width != .Auto
      hasHeightConstraint = styleSize.height != .Auto
    }
    
    let widthIsNan = realLayout.width.isNaN
    
    let heightIsNan = realLayout.height.isNaN
    
    let x = CGFloat(realLayout.x.isNaN ? 0 : realLayout.x/NSCMason.scale)
    
    let y = CGFloat(realLayout.y.isNaN ? 0 : realLayout.y/NSCMason.scale)
    
    var width = CGFloat(widthIsNan ? 0 : realLayout.width/NSCMason.scale)
    
    var height = CGFloat(heightIsNan ? 0 : realLayout.height/NSCMason.scale)
    
    if(isTextView){
      // Only grow past the resolved size for overflow:visible content. With
      // hidden/clip/scroll/auto, keep the resolved size so content clips instead.
      let overflow = nodeOverflow
      if(overflow.x == .Visible && !hasWidthConstraint && realLayout.contentWidth > realLayout.width){
        var grown = CGFloat(realLayout.contentWidth.isNaN ? 0 : realLayout.contentWidth/NSCMason.scale)
        // Rust measures the runs as one line; wrapping text only overflows by
        // what CoreText can't break (a long word).
        if let textView = view as? MasonText, textView.engine.canWrap {
          grown = min(grown, max(width, textView.engine.widestWrappedLine(at: width)))
        }
        width = grown
      }

      if(overflow.y == .Visible && !hasHeightConstraint && realLayout.contentHeight > realLayout.height){
        height = CGFloat(realLayout.contentHeight.isNaN ? 0 : realLayout.contentHeight/NSCMason.scale)
      }
    }

    // Foreign (non-Mason) leaf with an empty auto-sized axis: remeasure via
    // sizeThatFits (a plain UIKit call, safe mid-compute) in case a nested
    // Mason root inside it hasn't laid itself out yet on this first pass.
    if !MasonViewKind.isElement(view) {
      let styleSize = node.style.size
      let fallbackWidth = width <= 0 && styleSize.width == .Auto
      let fallbackHeight = height <= 0 && styleSize.height == .Auto
      if fallbackWidth || fallbackHeight {
        let assignedWidth = width
        let assignedHeight = height
        let fitted = view.masonSizeThatFits(CGSize(
          width: assignedWidth > 0 ? assignedWidth : .greatestFiniteMagnitude,
          height: assignedHeight > 0 ? assignedHeight : .greatestFiniteMagnitude
        ))
        if fallbackWidth { width = fitted.width }
        if fallbackHeight { height = fitted.height }
        if width != assignedWidth || height != assignedHeight {
          node.markDirty()
          if let rootElement = MasonViewKind.element(node.getRootNode().view) {
            rootElement.computeCacheDirty = true
            rootElement.requestLayout()
          }
        }
      }
    }

    let point = CGPoint(x: x, y: y)
    
    let size = CGSizeMake(width, height)
    
    var newFrame = CGRect(origin: point, size: size)
    
    if(!realLayout.paddingIsEmpty){
      var top: CGFloat = 0
      if !realLayout.paddingTop.isZero {
        top = CGFloat(realLayout.paddingTop / NSCMason.scale)
      }
      
      var left: CGFloat = 0
      if !realLayout.paddingLeft.isZero {
        left = CGFloat(realLayout.paddingLeft / NSCMason.scale)
      }
      
      var bottom: CGFloat = 0
      if !realLayout.paddingBottom.isZero {
        bottom = CGFloat(realLayout.paddingBottom / NSCMason.scale)
      }
      
      var right: CGFloat = 0
      if !realLayout.paddingRight.isZero {
        right = CGFloat(realLayout.paddingRight / NSCMason.scale)
      }
      
      let insets = UIEdgeInsets(top: top, left: left, bottom: bottom, right: right)
      newFrame.inset(by: insets)
    }

    // Root scroll container is a VIEWPORT: Mason sizes a height:auto/visible
    // node to its full content, but the on-screen box must be clamped to the
    // superview so content can overflow it and scrolling engages. Only roots
    // self-size; nested nodes keep their Mason-computed frame.
    if let mv = view as? MasonUIView, mv.isScrollContainer,
       !MasonViewKind.isElement(view.superview),
       let avail = view.superview?.bounds.size,
       avail.width > 0, avail.height > 0 {
      if newFrame.size.height > avail.height { newFrame.size.height = avail.height }
      if newFrame.size.width > avail.width { newFrame.size.width = avail.width }
    }

    switch node.style.position {
    case .Fixed:
      MasonPositioning.applyFixed(node: node, view: view, frame: &newFrame)
    case .Sticky:
      MasonPositioning.captureSticky(node: node, view: view, frame: &newFrame)
    default:
      MasonPositioning.clearPositioning(node: node, view: view)
    }

    let sizeBefore = view.bounds.size
    let frameBefore = view.frame
    // An inline box inside text: its text view knows where the text left room.
    if let text = view.superview as? MasonText, text.ownsInlineBox(view) {
      text.placeInlineBox(node, view, newFrame)
    } else if view.transform.isIdentity && CATransform3DIsIdentity(view.backingLayer.transform) {
      if view.frame != newFrame {
        view.frame = newFrame
      }
    } else {
      let newBounds = CGRect(origin: view.bounds.origin, size: newFrame.size)
      let newCenter = CGPoint(x: newFrame.midX, y: newFrame.midY)
      if view.bounds.size != newBounds.size {
        view.bounds = newBounds
      }
      if view.center != newCenter {
        view.center = newCenter
      }
    }
    // A transform about a set transform-origin depends on the size.
    if view.bounds.size != sizeBefore && node.style.transformDependsOnOrigin {
      node.style.applyTransformFromBuffer()
    }
    // Text-clipped backgrounds above paint through the text in this box.
    if Background.textClipsInUse && view.frame != frameBefore {
      Background.repaintTextClips(above: view)
    }

    // Reposition the outset box-shadow layer here (where the frame is applied):
    // layoutSubviews only fires on size changes, so position-only moves during
    // reflow would otherwise leave the shadow stranded.
    node.style.updateShadowLayer(for: CGRect(origin: .zero, size: view.bounds.size))

    // Clipping per the CSS overflow spec: Hidden/Scroll/Clip always clip the
    // axis, Auto clips only on overflow, Visible never. Border-radius always
    // clips children to the rounded rect regardless of overflow.
    let overflow = nodeOverflow
    // Scroll container: default `visible` acts as `auto` on the Y axis only;
    // horizontal stays visible to avoid surprise sideways scrolling.
    let masonView = node.view as? MasonUIView
    let _isScrollContainer = masonView?.isScrollContainer ?? false
    let clipX = overflow.x == .Hidden || overflow.x == .Scroll || overflow.x == .Clip
      || (overflow.x == .Auto && realLayout.contentWidth > realLayout.width)
    let clipY = overflow.y == .Hidden || overflow.y == .Scroll || overflow.y == .Clip
      || (overflow.y == .Auto && realLayout.contentHeight > realLayout.height)
      || (overflow.y == .Visible && _isScrollContainer && realLayout.contentHeight > realLayout.height)
    // A scroll container clips both axes (CSS turns the other axis' visible into auto), as
    // Android does. Only clip + visible clips one axis: that needs a mask, rendered offscreen.
    let scrollAxisX = overflow.x == .Hidden || overflow.x == .Scroll || overflow.x == .Auto
    let scrollAxisY = overflow.y == .Hidden || overflow.y == .Scroll || overflow.y == .Auto
      || (overflow.y == .Visible && _isScrollContainer)
    let clipBoth = (clipX && clipY) || ((clipX || clipY) && (scrollAxisX || scrollAxisY))

    let borderRender = node.style.mBorderRender
    borderRender.resolve(for: view.bounds)
    let hasRadii = borderRender.hasRadii()
    // Mask paths are viewport-local; the mask layer sits at bounds.origin so it follows scrolling.
    let localBounds = CGRect(origin: .zero, size: view.bounds.size)

    // A CSS mask takes over layer.mask; the overflow clip below is then folded into it.
    if node.style.maskEverSet || node.style.hasPseudoMask { node.style.syncMask(view) }

    // Never touch clipsToBounds on UIScrollView here: changing it during
    // layoutSubviews corrupts UIKit's gesture graph (UIGestureGraphEdge
    // assertions). It's fixed to true at init.
    let clipWork = !(view is UIScrollView) && (clipX || clipY || view.clipsToBounds || view.backingLayer.mask != nil)
    if clipWork {
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      var cornerClip: (radius: CGFloat, corners: CACornerMask)? = nil
      if clipBoth {
        // Both axes clip — use clipsToBounds (+ border-radius mask if needed)
        view.clipsToBounds = true
        if MasonStyle.routeOverflowClip(view, hasRadii ? borderRender.getClipPath(rect: localBounds, radius: borderRender.radius).cgPath : nil) {
          // The CSS mask clips to the rounded box.
        } else if hasRadii, let corner = masonView?.layerCornerRadius(borderRender.radius) {
          // One circular radius: the layer's own corners clip it, no mask needed.
          cornerClip = corner
          if view.backingLayer.mask is CAShapeLayer { view.backingLayer.mask = nil }
        } else if hasRadii {
          let clipPath = borderRender.getClipPath(rect: localBounds, radius: borderRender.radius)
          let newCGPath = clipPath.cgPath
          if let existing = view.backingLayer.mask as? CAShapeLayer {
            if existing.path == nil || existing.path!.boundingBoxOfPath != newCGPath.boundingBoxOfPath {
              existing.path = newCGPath
            }
            existing.frame = view.bounds
          } else {
            let maskLayer = CAShapeLayer()
            maskLayer.path = newCGPath
            maskLayer.frame = view.bounds
            view.backingLayer.mask = maskLayer
          }
        } else if view.backingLayer.mask != nil {
          view.backingLayer.mask = nil
        }
      } else if clipX || clipY {
        // Only one axis clips — use a layer mask that extends beyond
        // the view on the non-clipped axis so shadows/content can overflow.
        view.clipsToBounds = false

        // Large overflow allowance for the unclipped axis
        let overflowPad: CGFloat = 10000

        let clipRect: CGRect
        if clipX && !clipY {
          clipRect = CGRect(x: 0, y: -overflowPad, width: view.bounds.width, height: view.bounds.height + overflowPad * 2)
        } else {
          clipRect = CGRect(x: -overflowPad, y: 0, width: view.bounds.width + overflowPad * 2, height: view.bounds.height)
        }

        let clipPath = hasRadii
          ? borderRender.getClipPath(rect: localBounds, radius: borderRender.radius).cgPath
          : UIBezierPath(rect: clipRect).cgPath
        if !MasonStyle.routeOverflowClip(view, clipPath) {
          let maskLayer = (view.backingLayer.mask as? CAShapeLayer) ?? CAShapeLayer()
          maskLayer.path = clipPath
          maskLayer.frame = view.bounds
          view.backingLayer.mask = maskLayer
        }
      } else {
        // Overflow visible: border-radius alone doesn't clip children (only the
        // element's own bg/border are rounded, drawn in draw()). A mask here would
        // clip the border stroke and overflowing children, so clear it.
        view.clipsToBounds = false
        if MasonStyle.routeOverflowClip(view, nil) {
          // The CSS mask stays, without an overflow clip.
        } else if view.backingLayer.mask != nil {
          view.backingLayer.mask = nil
        }
      }
      if let masonView, masonView.overflowCornerClip?.radius != cornerClip?.radius
          || masonView.overflowCornerClip?.corners != cornerClip?.corners {
        masonView.overflowCornerClip = cornerClip
      }
      CATransaction.commit()
    }

    node.isLayoutValid = true
    
    // Compute content size for any scrollable view (Scroll or MasonUIView).
    let _overflow = nodeOverflow
    let _ox = _overflow.x
    let _oy: Overflow = (_overflow.y == .Visible && _isScrollContainer) ? .Auto : _overflow.y
    let _hasScrollOverflow = _ox == .Scroll || _ox == .Auto
      || _oy == .Scroll || _oy == .Auto
    if _hasScrollOverflow {
      let cw = CGFloat(realLayout.contentWidth.isNaN ? 0 : realLayout.contentWidth/NSCMason.scale)
      let ch = CGFloat(realLayout.contentHeight.isNaN ? 0 : realLayout.contentHeight/NSCMason.scale)
      let bw = CGFloat(realLayout.width.isNaN ? 0 : realLayout.width/NSCMason.scale)
      let bh = CGFloat(realLayout.height.isNaN ? 0 : realLayout.height/NSCMason.scale)

      // For `scroll`: always use content size (allow scrolling even if smaller)
      // For `auto`: use content size only when it overflows the box
      // For `visible`/`hidden`/`clip`: use box size (no scrolling)
      let scrollWidth: CGFloat
      switch _ox {
      case .Scroll: scrollWidth = max(cw, bw)
      case .Auto:   scrollWidth = cw > bw ? cw : bw
      default:      scrollWidth = bw
      }
      let scrollHeight: CGFloat
      switch _oy {
      case .Scroll: scrollHeight = max(ch, bh)
      case .Auto:   scrollHeight = ch > bh ? ch : bh
      default:      scrollHeight = bh
      }
      let newContentSize = CGSize(width: scrollWidth, height: scrollHeight)
      // vertical-rl content starts at the right (mason-core moves its left overflow into the
      // content box): the horizontal offset keeps its distance from the end, starting there.
      let fromEnd = node.style.resolvedWritingMode == 1

      if let scroll = node.view as? Scroll {
        let oldEnd = max(0, scroll.contentSize.width - bw) - scroll.contentOffset.x
        if scroll.contentSize != newContentSize { scroll.contentSize = newContentSize }
        MasonElementHelpers.handleOverflow(_overflow.x, scroll)
        MasonElementHelpers.handleOverflow(_overflow.y, scroll, true)
        // A shrinking contentSize can leave contentOffset past the new range.
        let maxX = max(0, newContentSize.width - scroll.bounds.width)
        let maxY = max(0, newContentSize.height - scroll.bounds.height)
        var off = scroll.contentOffset
        if fromEnd { off.x = maxX - oldEnd }
        let clamped = CGPoint(x: min(max(0, off.x), maxX), y: min(max(0, off.y), maxY))
        if clamped != scroll.contentOffset { scroll.setContentOffset(clamped, animated: false) }
      } else if let masonView = masonView {
        if masonView.contentSize != newContentSize {
          let oldEnd = max(0, masonView.contentSize.width - bw) - masonView.contentOffset.x
          masonView.contentSize = newContentSize
          if fromEnd {
            masonView.contentOffset = CGPoint(x: max(0, newContentSize.width - bw) - oldEnd, y: masonView.contentOffset.y)
          }
        }
      }
    }
    // Reassigning through the setter re-clamps a scrolled view after a content size
    // or overflow change, including overflow that no longer scrolls on either axis.
    if let masonView = masonView, masonView.bounds.origin != .zero {
      masonView.contentOffset = masonView.bounds.origin
    }
    return view.frame != frameBefore
  }

  /// Remove outset-shadow sublayers in `container` whose owner is no longer a
  /// direct child (or whose style was freed). Safety net for per-child cleanup.
  internal static func reconcileShadowLayers(_ container: UIView?) {
    guard MasonShadowLayer.anyCreated || CSSFilters.FilterOutputLayer.anyCreated,
          let container = container, let sublayers = container.backingLayer.sublayers else { return }
    for layer in sublayers {
      if let output = layer as? CSSFilters.FilterOutputLayer {
        let ownerView = output.owner?.elementView
        if ownerView == nil || (ownerView !== container && ownerView?.superview !== container) {
          output.removeFromSuperlayer()
        }
        continue
      }
      guard let shadow = layer as? MasonShadowLayer else { continue }
      let ownerView = shadow.masonStyle?.node.view
      if ownerView == nil || ownerView?.superview !== container {
        shadow.removeFromSuperlayer()
        // Reset bookkeeping so the owner re-attaches cleanly if it returns.
        shadow.masonStyle?.markShadowLayerDetached()
      }
    }
  }

  private static func setIfNeeded<T: Equatable>(_ keyPath: ReferenceWritableKeyPath<UIScrollView, T>, on scroll: UIScrollView, to value: T) {
    if scroll[keyPath: keyPath] != value {
      scroll[keyPath: keyPath] = value
    }
  }

  /// Configure scroll indicators and bounce behaviour for a single axis.
  /// Clipping (clipsToBounds / layer mask) is handled in the layout pass,
  /// not here, so that per-axis clipping works correctly.
  internal static func handleOverflow(_ overflow: Overflow, _ scroll: UIScrollView, _ vertical: Bool = false) {
    switch overflow {
    case .Scroll:
      if vertical {
        setIfNeeded(\.alwaysBounceVertical, on: scroll, to: true)
        setIfNeeded(\.showsVerticalScrollIndicator, on: scroll, to: true)
      } else {
        setIfNeeded(\.alwaysBounceHorizontal, on: scroll, to: true)
        setIfNeeded(\.showsHorizontalScrollIndicator, on: scroll, to: true)
      }
    case .Auto:
      if vertical {
        let overflows = scroll.contentSize.height > scroll.bounds.size.height
        setIfNeeded(\.showsVerticalScrollIndicator, on: scroll, to: overflows)
        setIfNeeded(\.alwaysBounceVertical, on: scroll, to: overflows)
      } else {
        let overflows = scroll.contentSize.width > scroll.bounds.size.width
        setIfNeeded(\.showsHorizontalScrollIndicator, on: scroll, to: overflows)
        setIfNeeded(\.alwaysBounceHorizontal, on: scroll, to: overflows)
      }
    default:
      // Visible, Hidden, Clip — no scrolling on this axis
      if vertical {
        setIfNeeded(\.alwaysBounceVertical, on: scroll, to: false)
        setIfNeeded(\.showsVerticalScrollIndicator, on: scroll, to: false)
      } else {
        setIfNeeded(\.alwaysBounceHorizontal, on: scroll, to: false)
        setIfNeeded(\.showsHorizontalScrollIndicator, on: scroll, to: false)
      }
    }
  }
}

/// Class-keyed answers to "is this a MasonElement / TextContainer". Both refine
/// NSObjectProtocol, so a plain `is`/`as?` walks the ObjC protocol list each time.
/// Main-thread only, like the layout that calls it.
internal enum MasonViewKind {
  private static var cache: [ObjectIdentifier: UInt8] = [:]
  private static let elementBit: UInt8 = 1
  private static let textBit: UInt8 = 2

  @inline(__always)
  private static func bits(_ obj: AnyObject) -> UInt8 {
    let key = ObjectIdentifier(type(of: obj))
    if let b = cache[key] { return b }
    var b: UInt8 = 0
    if obj is MasonElement { b |= elementBit }
    if obj is TextContainer { b |= textBit }
    cache[key] = b
    return b
  }

  static func isElement(_ obj: AnyObject?) -> Bool {
    guard let obj = obj else { return false }
    return bits(obj) & elementBit != 0
  }

  static func element(_ obj: AnyObject?) -> MasonElement? {
    guard let obj = obj, bits(obj) & elementBit != 0 else { return nil }
    return obj as? MasonElement
  }

  static func isTextContainer(_ obj: AnyObject?) -> Bool {
    guard let obj = obj else { return false }
    return bits(obj) & textBit != 0
  }

  static func textContainer(_ obj: AnyObject?) -> TextContainer? {
    guard let obj = obj, bits(obj) & textBit != 0 else { return nil }
    // Only these two conform; a class cast skips the protocol walk.
    if let text = obj as? MasonText { return text }
    if let button = obj as? Button { return button }
    return obj as? TextContainer
  }
}
