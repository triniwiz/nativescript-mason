//
//  MasonNode.swift
//  Mason
//
//  Created by Osei Fortune on 28/11/2022.
//

import Foundation
#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif
import FontManager

private func measure(_ node: UnsafeRawPointer?, _ knownDimensionsWidth: Float, _ knownDimensionsHeight: Float, _ availableSpaceWidth: Float, _ availableSpaceHeight: Float) -> Int64 {
  let node: MasonNode = Unmanaged.fromOpaque(node!).takeUnretainedValue()

  // Guard: Rust holds a read lock during measure — no buffer writes allowed
  node.style.inMeasure = true
  defer {
    node.style.inMeasure = false
    // If style writes were deferred (pendingMetricsSync), schedule a
    // re-layout after Rust releases the read lock via DispatchQueue.main.async.
    // Queue at most one flush per node: measurement runs several times per
    // node in a single pass, and an unguarded queue-per-measure never drains.
    if node.style.pendingMetricsSync && !node.metricsSyncScheduled {
      node.metricsSyncScheduled = true
      DispatchQueue.main.async { [weak node] in
        guard let node = node else { return }
        node.metricsSyncScheduled = false
        if node.style.flushPendingMetricsSync() {
          node.markDirty()
          // requestLayout coalesces, so however many nodes flush metrics this
          // turn, the tree lays out once.
          if let element = node.view as? MasonElement {
            element.requestLayout()
          } else {
            node.view?.setNeedsLayout()
          }
        }
      }
    }
  }

  guard let size = node.measureFunc?(CGSize(width: CGFloat(knownDimensionsWidth), height: CGFloat(knownDimensionsHeight)), CGSize(width: CGFloat(availableSpaceWidth), height: CGFloat(availableSpaceHeight))) else {
    return MeasureOutput.make(Float.nan, Float.nan)
  }

  return MeasureOutput.make(width: size.width, height: size.height)
}

@objc(MasonNodeType)
public enum MasonNodeType: Int32, RawRepresentable {
  case element
  case text
  case document
  
  public typealias RawValue = Int32
  public var rawValue: Int32 {
    switch self {
    case .element:
      return 0
    case .text:
      return 1
    case .document:
      return 2
    }
  }
  
  public init?(rawValue: Int32) {
    switch rawValue {
    case 0:
      self = .element
    case 1:
      self = .text
    case 2:
      self = .document
    default:
      return nil
    }
  }
}


// MARK: - Pseudo State Support

@objc(PseudoState)
public enum PseudoState: UInt16 {
  case `default` = 0
  case hover     = 0x01
  case active    = 0x02
  case focus     = 0x04
  case focusWithin  = 0x08
  case focusVisible = 0x10
  case disabled  = 0x40
  case checked   = 0x80
}

/// CSS cascade order for pseudo state resolution, last wins.
internal let PSEUDO_CSS_ORDER: [PseudoState] = [.hover, .focusWithin, .focus, .focusVisible, .active, .disabled]


@objc(MasonNode)
@objcMembers
public class MasonNode: NSObject {
  public internal(set) var mason: NSCMason
  
  internal var isAnonymous = false {
    didSet {
      if isAnonymous { layoutParent?.hasAnonymousChild = true }
      MasonStyle.resolveEpoch &+= 1
    }
  }

  // Set once an anonymous node is linked under this one (sticky). Without one,
  // the author children are exactly `children`, so no walk is needed.
  private var hasAnonymousChild = false

  // Set once this node is itself a text/field/br node or any such descendant is
  // linked under it (sticky). Lets `invalidateDescendantTextViews` skip entire
  // non-text subtrees in O(1).
  internal var hasTextDescendant = false

  internal var isTextOrFieldNode: Bool {
    type == .text || MasonViewKind.isTextContainer(view) || MasonViewKind.isField(view)
  }

  internal func propagateTextDescendantUp() {
    var current: MasonNode? = self
    while let n = current {
      if n.hasTextDescendant { return }
      n.hasTextDescendant = true
      current = n.layoutParent
    }
  }

  /// Out-of-flow boxes don't break a line. The ones met inside a run are laid out right after it:
  /// on the run container, where each sat among the run's children.
  private var runGaps: [Int] = []
  private var plannedBesideLine = false
  // Inline-run bookkeeping, see normalizeInlineRuns.
  fileprivate var normalizingRuns = false
  // Radians an inline box is turned to follow vertical text, on top of its own transform.
  internal var inlineTurn: CGFloat = 0
  fileprivate var runsEstablished = false
  internal private(set) var itemizesChildren = false
  internal var isPlaceholder: Bool = false

  /// True while a deferred font-metrics flush is already queued for this node
  /// — see the `measure` callback's `defer` block.
  internal var metricsSyncScheduled = false

  /// The markup last assigned through `innerHTML`, so the getter can return it.
  /// Serialising the live tree back to HTML is a separate piece of work.
  internal var assignedInnerHTML: String = ""

  /// Attributes carried over from parsed HTML (`class`, `id`, `href`, `alt`,
  /// `title`). Recorded, not acted on by the cascade — see applyAttributes in
  /// HTMLParser for why.
  public var htmlAttributes: [String: String] = [:]
  
  internal var cachedWidth: CGFloat = 0
  internal var cachedHeight: CGFloat = 0
  
  public var onNodeAttached: (() -> Void)? = nil
  public var onNodeDetached: (() -> Void)? = nil
  
  
  /// The user's text size as a factor, for this node and what it holds; 0 takes the parent's.
  internal private(set) var textScale: Float = 0
  // Whether any node has one: most apps never do, and font sizes are read all the time.
  private static var scalesText = false

  internal var resolvedTextScale: Float {
    guard MasonNode.scalesText else { return 1 }
    var current: MasonNode? = self
    while let node = current {
      if node.textScale > 0 { return node.textScale }
      current = node.parent
    }
    return 1
  }

  internal func applyTextScale(_ scale: Float) {
    guard scale != textScale, scale > 0 || textScale > 0 else { return }
    let old = resolvedTextScale
    textScale = scale
    if scale > 0 { MasonNode.scalesText = true }
    guard resolvedTextScale != old else { return }
    refreshTextScale()
  }

  private func refreshTextScale() {
    invalidateDefaultAttributes()
    if style.isValueInitialized { style.syncFontMetrics() }
    (view as? StyleChangeListener)?.onStyleChange(StateKeys.fontSize.low, StateKeys.fontSize.high)
    markDirty()
    for child in children where child.textScale == 0 { child.refreshTextScale() }
  }

  static func invalidateDescendantTextViews(_ node: MasonNode, _ state: StateKeys) {
    // Sticky O(1) subtree skip when neither this node nor any descendant renders text.
    guard node.hasTextDescendant || node.isTextOrFieldNode else {
      return
    }
    
    // Inherited values can change without bumping this node's styleVersion.
    node.invalidateDefaultAttributes()

    // Direct invalidation if this is a MasonText
    if let view = MasonViewKind.textContainer(node.view) {
      // Notify all text style changes to ensure paint is fully updated
      view.onStyleChange(state)
    } else if MasonViewKind.isField(node.view) {
      (node.view as? StyleChangeListener)?.onStyleChange(state.low, state.high)
    }

    // Iterate children (only layout children, not author children)
    for child in node.children where child.hasTextDescendant {
      invalidateDescendantTextViews(child, state)
    }
  }
  
  
  static func invalidateDescendantTextViews(_ node: MasonNode, _ low: UInt64, _ high: UInt64) {
    invalidateDescendantTextViews(node,StateKeys(low: low, high: high))
  }

  // Text keys a descendant never reads from an ancestor: each box paints its
  // own background, and vertical-align / text-overflow aren't inherited.
  private static let notInheritedTextKeys = StateKeys.backgroundColor.union(.verticalAlign).union(.textOverflow)

  /// A box's own style change, forwarded to the text below it: only what
  /// descendants inherit, and nothing when that leaves no change.
  static func invalidateDescendantTextViews(inheritedBy node: MasonNode, _ low: UInt64, _ high: UInt64) {
    // Loose text is cut by its block's text-overflow.
    if StateKeys(low: low, high: high).contains(.textOverflow) {
      for child in node.children where child.isAnonymous { invalidateDescendantTextViews(child, .textOverflow) }
    }
    let low = low & ~notInheritedTextKeys.low
    let high = high & ~notInheritedTextKeys.high
    if low == 0 && high == 0 { return }
    invalidateDescendantTextViews(node, StateKeys(low: low, high: high))
  }

  // getDefaultAttributes() only recomputes when style.styleVersion changes on
  // the node itself -- it has no way to notice that an *ancestor* newly
  // became reachable (or changed), so a text run built while its subtree was
  // still unparented keeps its stale, uninherited attributes (font-size,
  // line-height, color, ...) forever unless something calls this explicitly.
  static func invalidateDescendantDefaultAttributes(_ node: MasonNode) {
    guard node.hasTextDescendant || node.isTextOrFieldNode else {
      return
    }
    node.invalidateDefaultAttributes()
    for child in node.children where child.hasTextDescendant {
      invalidateDescendantDefaultAttributes(child)
    }
  }
  
  
  internal var suppressChildOps = 0
  
  @inline(__always)
  internal func suppressChildOperations<T>(_ block: () -> T) -> T {
    suppressChildOps += 1
    defer { suppressChildOps -= 1 }
    return block()
  }
  
  @objc private dynamic func setComputedSize(_ width: CGFloat, height: CGFloat){
    cachedWidth = width
    cachedHeight = height
    reportedSize = CGSize(width: width, height: height)
  }

  // Border box from the core's last sizing of this node; a view's own measure overwrites
  // cachedWidth/Height with its content size, so inline boxes read this before layout.
  internal var reportedSize: CGSize = .zero
  
  
  // `cachedWidth`/`cachedHeight` are written only from the measure-function
  // path, so they stay 0 for a plain container node with no custom measure
  // callback. Fall back to `computedLayout` (set every layout pass), which is
  // what's actually trusted elsewhere as the node's real box size.
  @objc private dynamic var computedWidth: CGFloat {
    if cachedWidth > 0 { return cachedWidth }
    let w = computedLayout.width
    return w.isNaN ? 0 : CGFloat(w)
  }

  @objc private dynamic var computedHeight: CGFloat {
    if cachedHeight > 0 { return cachedHeight }
    let h = computedLayout.height
    return h.isNaN ? 0 : CGFloat(h)
  }
  
  
  public internal(set) var nativePtr: OpaquePointer?
  
  public internal(set) var computedLayout = MasonLayout.empty

  // The view and style version the last applyToView applied.
  internal weak var appliedView: UIView? = nil
  internal var appliedStyleVersion: UInt64 = .max

  // position: fixed / sticky state — see MasonPositioning.swift.
  internal weak var fixedOriginalSuperview: UIView? = nil
  // Painted in the element it stacks in, see MasonStacking.swift; its parent put it at liftedOrigin.
  internal var isLifted = false
  internal var blendMode = 0
  /// See MasonSpace.swift.
  internal var placement: MasonPlacement?
  internal var liftedOrigin: CGPoint = .zero
  // Root-relative origin of a fixed box, re-applied when the root view moves.
  internal var fixedRootOrigin: CGPoint = .zero
  internal var stickyLocalOrigin: CGPoint = .zero
  internal var stickyNaturalOrigin: CGPoint = .zero
  internal weak var stickyScrollHost: UIView? = nil
  internal var isStickyEngaged: Bool = false

  // Cached default attributes — invalidated when style version changes
  private var _cachedDefaultAttributes: [NSAttributedString.Key: Any]?
  private var _defaultAttrsStyleVersion: UInt64 = 0
  
  /// Invalidate the cached default attributes (call when style changes that
  /// affect text rendering).
  internal func invalidateDefaultAttributes() {
    _cachedDefaultAttributes = nil
  }
  
  /// Set to true by applyToView after Mason has applied layout to this node's view.
  /// NativeScript can read this to skip redundant layout passes for Mason-managed children.
  @objc public var isLayoutValid: Bool = false

  /// CSS `touch-action` as pan flags (1 pan-x, 2 pan-y, 4 pinch-zoom; 7 is
  /// `auto`). A Mason scroll view only pans along an axis every element from
  /// the touched one up to it allows.
  @objc public var touchAction: Int = 7
  /// CSS `pointer-events`: 1 (`none`) leaves the element itself out of hit testing.
  @objc public var pointerEvents: Int = 0
  /// CSS `user-select`, one of `MasonUserSelect`.
  @objc public var userSelect: Int = 0 {
    didSet { if userSelect != oldValue { MasonTextSelection.userSelectChanged(self) } }
  }

  /// A click on a table row or column is the cell's, or the table's between the cells.
  internal var takesPointer: Bool {
    pointerEvents != MasonPointerEventsValue.none && !style.isContents && !style.isTableTrack
  }
  /// `Int32.min` without a `tabindex`.
  internal var tabIndex = Int(Int32.min)
  internal var drawsFocusRing = true
  internal var listensForPointer: Bool = false
  internal var hasClickGesture: Bool = false
  // Set when a "scroll"/"scrollend" listener is added; until then scrolling queues no events.
  internal var listensForScroll: Bool = false
  // A scrollTo made before this node was laid out, applied by the next layout pass.
  internal var hasPendingScroll: Bool = false
  // <details>/<summary> (see MasonDetails): 0 none, 1 details, 2 summary.
  internal var detailsRole = 0
  internal var detailsOpen = false

  // Layout state of this node's element. The MasonElement protocol can't hold
  // stored properties, and associated objects cost a locked global lookup per access.
  internal var elementComputeCache: CGSize = .zero
  internal var elementComputeCacheDirty = false
  internal var elementIsInLayout = false
  internal var elementLastAutoComputeSize: CGSize = .zero
  internal var elementHostRootSize: CGSize = .zero
  internal var elementLayoutPassScheduled = false

  // Deferred-compute bookkeeping — see `computeNestedRootLater` in MasonElement.swift.
  internal var nestedComputePending = false
  internal var nestedComputeWidth: Float = 0
  internal var nestedComputeHeight: Float = 0
  // Root measures made during an outer compute, see `deferredRootSize` in MasonElement.swift.
  internal var deferredRootSizes: [MasonRootSize] = []
  internal var settledRootSizes: [MasonRootSize] = []
  internal weak var deferredRootLeaf: UIView? = nil
  
  public internal(set) var document: MasonDocument? = nil
  
  public typealias MeasureFunc = (CGSize?, CGSize) -> CGSize
  
  internal weak var view: UIView? = nil {
    didSet {
      syncRetainedView()
      if isTextOrFieldNode { propagateTextDescendantUp() }
    }
  }

  // `view` above is weak and only the view hierarchy keeps it alive. A text container draws its
  // children or attaches them at layout, so while under one the node holds its own view.
  internal var retainedView: UIView? = nil

  private var isUnderTextContainer: Bool {
    MasonViewKind.isTextContainer(layoutParent?.view)
  }

  private func syncRetainedView() {
    if isUnderTextContainer {
      if retainedView == nil { retainedView = view }
    } else if retainedView != nil {
      // A rebuild can detach and re-attach in one pass: let go only once it has settled.
      DispatchQueue.main.async { [weak self] in
        guard let self, !self.isUnderTextContainer else { return }
        self.retainedView = nil
      }
    }
  }

  internal var children: [MasonNode] = []

  /// A disabled control: its text fades unless CSS gives the control a color.
  internal var isDisabledControl = false

  /// A button keeps its own text color over an inherited one.
  internal var isButton = false

  internal func dimmed(_ color: UInt32) -> UInt32 {
    guard isDisabledControl else { return color }
    return UInt32(Float(color >> 24) * 0.4) << 24 | (color & 0xFFFFFF)
  }
  
  internal var measureFunc: MeasureFunc? = nil

  // Storage for pseudo string properties (keyed by pseudo state value)
  // Example: pseudoStrings[active.rawValue] = ["filter": "brightness(0.88)"]
  private var pseudoStrings: [UInt16: [String: String]] = [:]

  public func setPseudoString(_ pseudoState: UInt16, _ key: String, _ value: String) {
    var dict = pseudoStrings[pseudoState] ?? [:]
    dict[key] = value
    pseudoStrings[pseudoState] = dict
    // Masks are not drawn in draw(_:), so a pseudo mask needs its own refresh.
    if key.hasPrefix("mask-") || key == "clip-path" {
      style.hasPseudoMask = true
      style.maskChanged()
    } else if key == "border-image" {
      style.hasPseudoBorderImage = true
      style.borderImageChanged()
    } else if key == "backdrop-filter" || key == "-mason-backdrop" {
      style.hasPseudoBackdrop = true
      style.pseudoBackdropChanged()
    }
  }

  public func getPseudoString(_ pseudoState: UInt16, _ key: String) -> String? {
    return pseudoStrings[pseudoState]?[key]
  }

  public func clearPseudoString(_ pseudoState: UInt16, _ key: String) {
    guard var dict = pseudoStrings[pseudoState] else { return }
    dict.removeValue(forKey: key)
    pseudoStrings[pseudoState] = dict.isEmpty ? nil : dict
    if key.hasPrefix("mask-") || key == "clip-path" { style.maskChanged() }
    if key == "border-image" { style.borderImageChanged() }
    if key == "backdrop-filter" || key == "-mason-backdrop" { style.pseudoBackdropChanged() }
  }
  
  // MARK: - Pseudo State Read/Write

  /// Current active pseudo state bitmask read from the native state buffer.
  public var pseudoMask: UInt16 {
    var len: Int = 0
    let ptr = mason_node_get_state_buffer(mason.nativePtr, nativePtr, &len)
    guard let ptr = ptr, len >= 5 else { return 0 }
    // Pseudo flags are at indices 3 (low byte) and 4 (high byte)
    let low = UInt16(ptr[3])
    let high = UInt16(ptr[4])
    return low | (high << 8)
  }

  /// A baseline-aligned inline box's baseline from its bottom edge in pixels, set by mason-core
  /// when its line is laid out.
  var inlineBaseline: Float {
    var len: Int = 0
    guard let ptr = mason_node_get_state_buffer(mason.nativePtr, nativePtr, &len), len >= 12 else { return 0 }
    return UnsafeRawPointer(ptr).loadUnaligned(fromByteOffset: 8, as: Float.self)
  }

  public func hasPseudo(_ state: PseudoState) -> Bool {
    if state == .default { return pseudoMask == 0 }
    return (pseudoMask & state.rawValue) != 0
  }

  public func setPseudo(_ state: PseudoState, _ enabled: Bool, autoDirty: Bool = true) {
    var len: Int = 0
    let ptr = mason_node_get_state_buffer_mut(mason.nativePtr, nativePtr, &len)
    guard let ptr = ptr, len >= 5 else { return }
    let orig = UInt16(ptr[3]) | (UInt16(ptr[4]) << 8)
    let updated = enabled ? (orig | state.rawValue) : (orig & ~state.rawValue)
    ptr[3] = UInt8(updated & 0xFF)
    ptr[4] = UInt8((updated >> 8) & 0xFF)
    if autoDirty {
      mason_node_mark_dirty(mason.nativePtr, nativePtr)
    }
    if style.usesOutline && updated != orig { style.outlineChanged() }
    if style.hasPseudoMask && updated != orig { style.maskChanged() }
    if style.hasPseudoBorderImage && updated != orig { style.borderImageChanged() }
    if style.hasPseudoBackdrop && updated != orig { style.pseudoBackdropChanged() }
  }

  var isActive: Bool { hasPseudo(.active) }
  var isHover: Bool  { hasPseudo(.hover) }
  var isFocused: Bool { hasPseudo(.focus) }
  var isDisabledState: Bool { hasPseudo(.disabled) }

  // MARK: - Pseudo Style Buffers

  private static var pseudoBufferCache = NSMapTable<MasonNode, NSMutableDictionary>.weakToStrongObjects()

  private var pseudoCache: NSMutableDictionary {
    if let existing = MasonNode.pseudoBufferCache.object(forKey: self) {
      return existing
    }
    let dict = NSMutableDictionary()
    MasonNode.pseudoBufferCache.setObject(dict, forKey: self)
    return dict
  }

  /// Get existing pseudo style buffer (read-only).
  internal func getPseudoBufferRaw(_ flags: UInt16) -> UnsafeBufferPointer<UInt8>? {
    var len: Int = 0
    let ptr = mason_node_get_pseudo_style_buffer(mason.nativePtr, nativePtr, flags, &len)
    guard let ptr = ptr, len > 0 else { return nil }
    return UnsafeBufferPointer(start: ptr, count: len)
  }

  /// Prepare (create if needed) a mutable pseudo style buffer.
  /// Clones from base style on first call for a given state.
  internal func preparePseudoBufferRaw(_ flags: UInt16) -> UnsafeMutableBufferPointer<UInt8> {
    var len: Int = 0
    let ptr = mason_node_prepare_pseudo_style_buffer(mason.nativePtr, nativePtr, flags, &len)
    guard let ptr = ptr, len > 0 else {
      return UnsafeMutableBufferPointer(start: nil, count: 0)
    }
    return UnsafeMutableBufferPointer(start: ptr, count: len)
  }
  
  /// Get existing pseudo style buffer (read-only).
  public func getPseudoBuffer(_ flags: UInt16) -> NSMutableData? {
    var length = 0
    guard let bytes = mason_node_get_pseudo_style_buffer(mason.nativePtr, nativePtr, flags, &length), length > 0 else { return nil }
    return MasonSlotData(UnsafeMutableRawPointer(mutating: bytes), length, owner: mason)
  }

  /// Prepare (create if needed) a mutable pseudo style buffer.
  /// Clones from base style on first call for a given state.
  public func preparePseudoBuffer(_ flags: UInt16) -> NSMutableData {
    let buffer = preparePseudoBufferRaw(flags)
    guard let bytes = buffer.baseAddress else {
      return NSMutableData()
    }
    return MasonSlotData(UnsafeMutableRawPointer(bytes), buffer.count, owner: mason)
  }

  /// Parses a `StyleWrite.Property` value into a pseudo-class buffer; the caller marks it set.
  public func applyPseudoStyle(_ flags: UInt16, _ property: Int, _ value: String) -> Bool {
    let buffer = preparePseudoBufferRaw(flags)
    guard let bytes = buffer.baseAddress else { return false }
    let property = UInt8(truncatingIfNeeded: property)
    if property >= StyleWrite.Property.OUTLINE, property <= StyleWrite.Property.OUTLINE_OFFSET { style.usesOutline = true }
    return style.writeStyle(bytes, buffer.count, property, value)
  }

  /// Returns true when any active pseudo buffer explicitly set the given StateKeys.
  public func hasPseudoSetFor(_ key: StateKeys) -> Bool {
    let mask = pseudoMask
    guard mask != 0 else { return false }
    let knownStates: [PseudoState] = [.hover, .active, .focus, .focusWithin, .focusVisible, .disabled, .checked]
    for state in knownStates {
      guard (mask & state.rawValue) != 0 else { continue }
      if hasPseudoSetInBuffer(UInt16(state.rawValue), key) {
        return true
      }
    }
    return false
  }

  /// Returns true when the specified pseudo buffer explicitly set the given StateKeys,
  /// regardless of whether that pseudo-state is currently active.
  public func hasPseudoSetInBuffer(_ flags: UInt16, _ key: StateKeys) -> Bool {
    guard let buf = getPseudoBufferRaw(flags),
          buf.count >= StyleKeys.PSEUDO_SET_MASK_HIGH + 8 else { return false }
    let base = buf.baseAddress!
    var setLow: UInt64 = 0
    var setHigh: UInt64 = 0
    memcpy(&setLow, base + StyleKeys.PSEUDO_SET_MASK_LOW, 8)
    memcpy(&setHigh, base + StyleKeys.PSEUDO_SET_MASK_HIGH, 8)
    return (setLow & key.low) != 0 || (setHigh & key.high) != 0
  }

  public func getPseudoSetFlags(_ flags: UInt16) -> StateKeys {
    guard let buf = getPseudoBufferRaw(flags),
          buf.count >= StyleKeys.PSEUDO_SET_MASK_HIGH + 8 else { return .none }
    let base = buf.baseAddress!
    var setLow: UInt64 = 0
    var setHigh: UInt64 = 0
    memcpy(&setLow, base + StyleKeys.PSEUDO_SET_MASK_LOW, 8)
    memcpy(&setHigh, base + StyleKeys.PSEUDO_SET_MASK_HIGH, 8)
    return StateKeys(low: setLow, high: setHigh)
  }

  /// Mark a property as explicitly set in a pseudo style buffer's bitmask.
  public static func markPseudoSet(buf: UnsafeMutableBufferPointer<UInt8>, key: StateKeys) {
    let lowOfs = StyleKeys.PSEUDO_SET_MASK_LOW
    let highOfs = StyleKeys.PSEUDO_SET_MASK_HIGH
    guard buf.count >= highOfs + 8 else { return }

    let base = buf.baseAddress!
    var low: UInt64 = 0
    memcpy(&low, base + lowOfs, 8)
    low |= key.low
    memcpy(base + lowOfs, &low, 8)

    var high: UInt64 = 0
    memcpy(&high, base + highOfs, 8)
    high |= key.high
    memcpy(base + highOfs, &high, 8)
  }
  
  
  public static func markPseudoSet(_ buf: NSMutableData, _ key: StateKeys) {
    let lowOfs = StyleKeys.PSEUDO_SET_MASK_LOW
    let highOfs = StyleKeys.PSEUDO_SET_MASK_HIGH
    guard buf.count >= highOfs + 8 else { return }

    let base = buf.mutableBytes
    var low: UInt64 = 0
    memcpy(&low, base + lowOfs, 8)
    low |= key.low
    memcpy(base + lowOfs, &low, 8)

    var high: UInt64 = 0
    memcpy(&high, base + highOfs, 8)
    high |= key.high
    memcpy(base + highOfs, &high, 8)
  }
  
  
  public func getRootNode() -> MasonNode {
    var current = self
    while current.parent != nil {
      current = current.parent!
    }
    return current
  }
  
  lazy internal var style: MasonStyle = {
    MasonStyle(node: self)
  }()
  
  
  /// Inherited text values resolve through this link, so changing it bumps `MasonStyle.resolveEpoch`.
  internal weak var layoutParent: MasonNode? = nil {
    didSet {
      if isAnonymous { layoutParent?.hasAnonymousChild = true }
      if hasTextDescendant || isTextOrFieldNode { layoutParent?.propagateTextDescendantUp() }
      MasonStyle.resolveEpoch &+= 1
      syncRetainedView()
    }
  }
  public internal(set) var parent: MasonNode? {
    get {
      var p = layoutParent
      while p?.isAnonymous == true {
        p = p?.parent
      }
      return p
    }
    set {
      layoutParent = newValue
    }
  }
  
  public var parentNode: MasonNode? {
    return parent
  }
  
  public var parentElement: MasonElement? {
    guard let parent = parent else {return nil}
    return parent.type == .element ? parent.view as? MasonElement : nil
  }
  
  public internal(set) var type: MasonNodeType = .element
  
  public func getChildren() -> [MasonNode] {
    if !hasAnonymousChild { return children }
    var out: [MasonNode] = []
    collectAuthorChildren(into: &out, from: children)
    return out
  }

  /// The count of getChildren(), without building the list.
  private func authorChildCount() -> Int {
    if !hasAnonymousChild { return children.count }
    var count = 0
    for child in children {
      count += child.isAnonymous ? child.authorChildCount() : 1
    }
    return count
  }
  
  
  public func getLayoutChildren() -> [MasonNode] {
    return children
  }
  
  // MARK: - Helpers
  
  private func collectAuthorChildren(into out: inout [MasonNode], from nodes: [MasonNode]) {
    var index = 0
    while index < nodes.count {
      let child = nodes[index]
      index += 1
      if !child.isAnonymous {
        out.append(child)
      } else if child.runGaps.isEmpty {
        collectAuthorChildren(into: &out, from: child.children)
      } else {
        var gap = 0
        for (i, member) in child.children.enumerated() {
          while gap < child.runGaps.count, child.runGaps[gap] == i, index < nodes.count {
            out.append(nodes[index])
            index += 1
            gap += 1
          }
          out.append(member)
        }
      }
    }
  }
  
  
  public var inBatch = false {
    didSet {
      style.inBatch = inBatch
    }
  }
  
  
  internal init(dataNode doc: NSCMason) {
    mason = doc
    nativePtr = nil
    type = .text
    hasTextDescendant = true
    super.init()
    MasonNode.liveCount += 1
  }
  
  
  internal init(masonLineBreak doc: NSCMason) {
    mason = doc
    nativePtr = mason_node_new_line_break_node(mason.nativePtr)
    type = .element
    hasTextDescendant = true
    super.init()
    MasonNode.liveCount += 1
    mason_node_set_apple_node(mason.nativePtr, nativePtr, Unmanaged.passUnretained(self).toOpaque())
  }
  
  
  internal init(masonImage doc: NSCMason) {
    mason = doc
    nativePtr = mason_node_new_image_node(mason.nativePtr)
    type = .element
    super.init()
    MasonNode.liveCount += 1
    mason_node_set_apple_node(mason.nativePtr, nativePtr, Unmanaged.passUnretained(self).toOpaque())
  }

  internal init(masonButton doc: NSCMason) {
    mason = doc
    nativePtr = mason_node_new_button_node(mason.nativePtr)
    type = .element
    hasTextDescendant = true
    super.init()
    MasonNode.liveCount += 1
    mason_node_set_apple_node(mason.nativePtr, nativePtr, Unmanaged.passUnretained(self).toOpaque())
  }
  
  
  internal init(mason doc: NSCMason, _ isAnonymous: Bool = false) {
    mason = doc
    nativePtr = mason_node_new_node(mason.nativePtr, isAnonymous)
    type = .element
    super.init()
    MasonNode.liveCount += 1
    self.isAnonymous = isAnonymous
    mason_node_set_apple_node(mason.nativePtr, nativePtr, Unmanaged.passUnretained(self).toOpaque())
  }
  
  
  internal init(textNode doc: NSCMason, _ isAnonymous: Bool = false) {
    mason = doc
    nativePtr = mason_node_new_text_node(mason.nativePtr, isAnonymous)
    type = .element
    hasTextDescendant = true
    super.init()
    MasonNode.liveCount += 1
    self.isAnonymous = isAnonymous
    mason_node_set_apple_node(mason.nativePtr, nativePtr, Unmanaged.passUnretained(self).toOpaque())
  }
  
  
  public init(mason doc: NSCMason, children nodes: [MasonNode]) {
    var childrenMap = nodes.map { node in
      node.nativePtr
    }
    mason = doc
    nativePtr = mason_node_new_node_with_children(mason.nativePtr, &childrenMap, UInt(childrenMap.count))
    
    children = nodes
    hasAnonymousChild = nodes.contains { $0.isAnonymous }
    type = .element
    super.init()
    MasonNode.liveCount += 1
    
    children.forEach { node in
      node.parent = self
    }
    mason_node_set_apple_node(mason.nativePtr, nativePtr, Unmanaged.passUnretained(self).toOpaque())
  }
  
  
  internal init(mason doc : NSCMason, measureFunc function: @escaping MeasureFunc) {
    measureFunc = function
    mason = doc
    nativePtr = mason_node_new_node(mason.nativePtr, false)
    super.init()
    MasonNode.liveCount += 1
    mason_node_set_context(mason.nativePtr, nativePtr, Unmanaged.passUnretained(self).toOpaque(), measure)
    mason_node_set_apple_node(mason.nativePtr, nativePtr, Unmanaged.passUnretained(self).toOpaque())
  }
  
  internal init(listItem doc : NSCMason) {
    mason = doc
    nativePtr = mason_node_new_list_item_node(mason.nativePtr)
    super.init()
    MasonNode.liveCount += 1
    mason_node_set_apple_node(mason.nativePtr, nativePtr, Unmanaged.passUnretained(self).toOpaque())
  }
  
  internal init(listItem doc : NSCMason, measureFunc function: @escaping MeasureFunc) {
    measureFunc = function
    mason = doc
    nativePtr = mason_node_new_list_item_node(mason.nativePtr)
    super.init()
    MasonNode.liveCount += 1
    mason_node_set_apple_node(mason.nativePtr, nativePtr, Unmanaged.passUnretained(self).toOpaque())
    mason_node_set_context(mason.nativePtr, nativePtr, Unmanaged.passUnretained(self).toOpaque(), measure)
  }
  
  /// Live MasonNode instances, for NSCMason.debugStats. Main-thread only, like the tree.
  internal static var liveCount = 0

  deinit {
    MasonNode.liveCount -= 1
    // Children's weak parent links go nil without a didSet, so cached inherited values must go too.
    MasonStyle.resolveEpoch &+= 1
    // A child under a text container keeps its own view alive, and the view owns that node:
    // release the pair with this parent.
    for child in children where child.retainedView != nil {
      child.retainedView = nil
    }
    // Clean up event listeners to break strong reference from NSCMason
    mason.removeAllEventListeners(self)
    guard let nativePtr else { return }
    // Rust only borrows this node (apple data, measure context): drop both before it goes away.
    mason_node_set_apple_node(mason.nativePtr, nativePtr, nil)
    mason_node_remove_context(mason.nativePtr, nativePtr)
    mason_node_destroy(nativePtr)
  }
  
  
  public var isDirty: Bool {
    return mason_node_dirty(mason.nativePtr, nativePtr)
  }
  
  public func markDirty(){
    mason_node_mark_dirty(mason.nativePtr, nativePtr)
    isLayoutValid = false
  }

  private var isStretchRoot = false
  private var stretchedByHost = false

  /// As a layout root, fill the offered width like a block-level box (a list row).
  public func setStretchRoot(_ value: Bool) {
    isStretchRoot = value
    mason_node_set_stretch_root(mason.nativePtr, nativePtr, value)
  }

  /// A root whose host settles its width fills it, whatever its display is. A list row always does.
  internal func stretchToHost(_ fills: Bool) {
    if mason.inCompute || fills == stretchedByHost || (fills && isStretchRoot) { return }
    setStretchRoot(fills)
    stretchedByHost = fills
  }
  
  public func getRoot() -> UIView? {
    return getRootNode().view
  }
  
  private func getDecorationColor() -> UIColor {
    let decColor = style.resolvedDecorationColor
    if decColor == Constants.UNSET_COLOR {
      return UIColor.colorFromARGB(style.resolvedColor)
    }
    return UIColor.colorFromARGB(decColor)
  }
  
  /// The advance of a space in `font`, in points.
  private func spaceAdvance(_ font: CTFont) -> CGFloat {
    var char: UniChar = 0x20
    var glyph: CGGlyph = 0
    guard CTFontGetGlyphsForCharacters(font, &char, &glyph, 1) else { return CTFontGetSize(font) / 4 }
    return CGFloat(CTFontGetAdvancesForGlyphs(font, .horizontal, &glyph, nil, 1))
  }

  /// Helper to get default text attributes for new text nodes
  public func getDefaultAttributes() -> [NSAttributedString.Key: Any] {
    // Return cached result if style hasn't changed
    let currentVersion = style.styleVersion
    if let cached = _cachedDefaultAttributes, _defaultAttrsStyleVersion == currentVersion {
      return cached
    }
    
    let attrs = _buildDefaultAttributes()
    _cachedDefaultAttributes = attrs
    _defaultAttrsStyleVersion = currentVersion
    return attrs
  }
  
  private func _buildDefaultAttributes() -> [NSAttributedString.Key: Any] {
    var attrs: [NSAttributedString.Key: Any] = [:]
    
    let paragraphStyle = NSMutableParagraphStyle()
    var fontNaturalLineHeight: CGFloat = 0
    var normalBlockLineHeight: CGFloat = 0

    var type = MasonTextType.None
    
    if let view = view as? MasonText {
      type = view.type
    }
    
    switch(type){
    case .H1:
      paragraphStyle.paragraphSpacing = CGFloat(8)
      break
    case .H2:
      paragraphStyle.paragraphSpacing = CGFloat(7)
      break
    case .H3:
      paragraphStyle.paragraphSpacing = CGFloat(6)
      break
    case .H4:
      paragraphStyle.paragraphSpacing = CGFloat(5)
      break
    case .H5:
      paragraphStyle.paragraphSpacing = CGFloat(4)
      break
    case .H6:
      paragraphStyle.paragraphSpacing = CGFloat(3)
      break
    case .Blockquote:
      break
    default:
      //noop
      break
    }
    
    // Only the family and PostScript name are read from the face: ctFont applies
    // the resolved size, weight and style itself.
    var fontFace = style.resolvedFontFace
    if fontFace.font == nil {
      if let shared = MasonStyle.loadedGenericFace(like: fontFace) {
        fontFace = shared
      } else {
        fontFace.loadSync(nil)
      }
    }
    
    if let font = fontFace.font {
      // Font
      let fontSize = style.textSize
      let weight = style.resolvedFontWeight
      let fontStyle = style.resolvedInternalFontStyle
      var font = ctFont(from: font, fontSize: CGFloat(fontSize), weight: NSCUIFontWeight(weight), style: fontStyle)

      // font-variant-numeric (AAT selectors) and font-feature-settings (OpenType tags).
      var features: [CFDictionary] = []
      let variantNumeric = style.resolvedFontVariantNumeric
      if variantNumeric.rawValue != 0 {
        features += variantNumeric.fontFeatureSettings.map { (type, selector) in
          [
            kCTFontFeatureTypeIdentifierKey: type,
            kCTFontFeatureSelectorIdentifierKey: selector
          ] as CFDictionary
        }
      }
      for (tag, value) in parseFontFeatureSettings(style.resolvedFontFeatureSettings) {
        features.append([kCTFontOpenTypeFeatureTag: tag, kCTFontOpenTypeFeatureValue: value] as CFDictionary)
      }
      if !features.isEmpty {
        let attrs = [kCTFontFeatureSettingsAttribute: features as CFArray] as CFDictionary
        let desc = CTFontDescriptorCreateWithAttributes(attrs)
        font = CTFontCreateCopyWithAttributes(font, 0, nil, desc)
      }

      let stretch = style.resolvedFontStretch
      if stretch > 0 && stretch != 10000 {
        font = applyingFontStretch(font, percent: CGFloat(stretch) / 100)
      }

      if let spacing = style.resolvedWordSpacingValue {
        let points = spacing.isPercent
          ? spaceAdvance(font) * CGFloat(spacing.value) / 100
          : CGFloat(spacing.value) / CGFloat(NSCMason.scale)
        if points != 0 { attrs[Constants.WORD_SPACING_KEY] = points }
      }

      attrs[.font] = font
      attrs[NSAttributedString.Key(Constants.FONT_WEIGHT)] = weight.rawValue
      attrs[NSAttributedString.Key(Constants.FONT_STYLE)] = fontStyle
      fontNaturalLineHeight = CTFontGetAscent(font) + CTFontGetDescent(font)
      normalBlockLineHeight = max(fontNaturalLineHeight + CTFontGetLeading(font), CGFloat(fontSize) * 1.2)
    }
    
    
    // Color
    attrs[.foregroundColor] =  UIColor.colorFromARGB(style.resolvedColor)
    
    
    // Background color — only for inline text spans. Block-level elements
    // (those with a view) already draw their background via mBackground.draw();
    // setting .backgroundColor on the attributed string would create a
    // redundant colored rect behind the text glyphs.
    if view == nil {
      let backgroundColorValue = style.resolvedBackgroundColor
      if backgroundColorValue != 0 {
        attrs[.backgroundColor] = UIColor.colorFromARGB(backgroundColorValue)
      }
    }
    
    
    let decorationLine = style.resolvedDecorationLine
    if decorationLine != .None {
      let decorationColor = getDecorationColor()
      // UIKit consumers (inputs) render these natively; TextEngine draws DECORATION_KEY.
      if decorationLine.hasUnderline {
        attrs[.underlineStyle] = NSUnderlineStyle.single.rawValue
        attrs[.underlineColor] = decorationColor
      }
      if decorationLine.hasLineThrough {
        attrs[.strikethroughStyle] = NSUnderlineStyle.single.rawValue
        attrs[.strikethroughColor] = decorationColor
      }
      let rawColor = style.resolvedDecorationColor
      attrs[Constants.DECORATION_KEY] = MasonTextDecoration(
        line: decorationLine,
        style: style.resolvedDecorationStyle,
        color: rawColor == Constants.UNSET_COLOR ? nil : decorationColor,
        thickness: CGFloat(style.resolvedDecorationThickness) / CGFloat(NSCMason.scale)
      )
    }
    
    
    let ws = style.resolvedWhiteSpace
    let noWrap = (style.resolvedTextWrap == .NoWrap)
    // Allow wrap unless textWrap=NoWrap or white-space forbids it
    let allowWrap = !(noWrap || ws == .Pre || ws == .NoWrap)

    switch ws {
    case .Normal, .PreWrap, .PreLine, .BreakSpaces:
      paragraphStyle.lineBreakMode = allowWrap ? .byWordWrapping : .byClipping
    case .Pre, .NoWrap:
      paragraphStyle.lineBreakMode = .byClipping
    }

    if #available(iOS 14.0, *) {
      paragraphStyle.lineBreakStrategy = allowWrap ? [.standard, .hangulWordPriority, .pushOut] : []
    }
    
    // Preserve spacing better when wrapping
    paragraphStyle.allowsDefaultTighteningForTruncation = false
    
    // letter spacing
    let letterSpacing = style.resolvedLetterSpacing
    if(letterSpacing != 0){
      let scaleF = CGFloat(NSCMason.scale)
      attrs[.kern] = CGFloat(letterSpacing) / scaleF
    }

    let spacingTrim = style.resolvedTextSpacingTrim
    if spacingTrim != 0 && spacingTrim != 6 { attrs[Constants.SPACING_TRIM_KEY] = spacingTrim }

    // Vertical text reads text-orientation per run, as an inline element can set its own.
    if style.resolvedWritingMode != 0 {
      attrs[Constants.TEXT_ORIENTATION_KEY] = style.resolvedTextOrientation
      let combine = style.resolvedTextCombineUpright
      if combine != 0 { attrs[Constants.TEXT_COMBINE_KEY] = combine }
    }

    let lineHeightType = style.resolvedLineHeightType
    let lineHeight = style.resolvedLineHeight
    // Absolute line-height is a dip value (dip == pt on iOS); a unitless one is
    // em-relative (multiplier * font-size). Either way set a fixed min==max box
    // so every line advances uniformly (lineHeightMultiple would over-space lines
    // with taller inline content like <code>).
    var lineBox: CGFloat = 0
    if(lineHeightType == 1){
      lineBox = CGFloat(lineHeight)
    } else if(lineHeight > 0){
      lineBox = CGFloat(lineHeight) * CGFloat(style.textSize)
    }
    // `normal` on block text: every line gets the box a single line is measured with
    // (TextEngine.measureUncached), not CoreText's tighter natural line pitch. An anonymous
    // container is the block box around a div's own text.
    let isOwnParagraph = view is MasonText && style.display != .Inline
    if lineBox == 0 && (!TextEngine.isInlineTextType(type) || isAnonymous || isOwnParagraph) {
      lineBox = normalBlockLineHeight
    }
    if view is MasonText && style.display == .Inline {
      attrs[Constants.LINE_BOX_KEY] = lineBox > 0 ? lineBox : normalBlockLineHeight
    }
    if lineBox > 0 {
      paragraphStyle.minimumLineHeight = lineBox
      paragraphStyle.maximumLineHeight = lineBox
      // min==max adds all the extra leading ABOVE the glyphs, sinking the text to
      // the bottom of the box; Android splits it evenly (centred). Raise the
      // glyphs by half the extra so the text is vertically centred to match.
      if fontNaturalLineHeight > 0 && lineBox > fontNaturalLineHeight {
        attrs[.baselineOffset] = (lineBox - fontNaturalLineHeight) / 2.0
      }
    }
    
    // text alignment
    switch style.resolvedTextAlign {
    case .Auto:
      paragraphStyle.alignment = .natural
    case .Left:
      paragraphStyle.alignment = .left
    case .Right:
      paragraphStyle.alignment = .right
    case .Center:
      paragraphStyle.alignment = .center
    case .Justify:
      // TextEngine spreads each line's slack itself: CoreText also widens letters.
      paragraphStyle.alignment = .natural
    case .Start:
      let isLTR = style.startsAtLeft
      if(isLTR){
        paragraphStyle.alignment = .left
      }else {
        paragraphStyle.alignment = .right
      }
      break
    case .End:
      let isLTR = style.startsAtLeft
      if(isLTR){
        paragraphStyle.alignment = .right
      }else {
        paragraphStyle.alignment = .left
      }
      break
    }
    
    // Base writing direction from unicode-bidi + direction
    let bidi = Int(style.resolvedUnicodeBidi)
    let direction = style.resolvedDirection
    
    switch bidi {
    case 1, 2, 4: // embed, bidi-override, isolate-override → force direction
      if direction == .RTL {
        paragraphStyle.baseWritingDirection = .rightToLeft
      } else {
        paragraphStyle.baseWritingDirection = .leftToRight
      }
    default: // normal, isolate, plaintext → natural
      if direction == .RTL {
        paragraphStyle.baseWritingDirection = .rightToLeft
      } else if direction == .LTR {
        paragraphStyle.baseWritingDirection = .leftToRight
      } else {
        paragraphStyle.baseWritingDirection = .natural
      }
    }
    
    // Paragraph style
    attrs[.paragraphStyle] = paragraphStyle
    
    // Per-run bidi overrides via .writingDirection attribute
    // Values are NSNumber arrays combining NSWritingDirection and NSWritingDirectionFormatType
    if bidi > 0 {
      let baseDir: NSWritingDirection = (direction == .RTL) ? .rightToLeft : .leftToRight
      var dirValues: [NSNumber] = []
      
      switch bidi {
      case 1: // embed
        dirValues = [NSNumber(value: baseDir.rawValue | NSWritingDirectionFormatType.embedding.rawValue)]
      case 2: // bidi-override
        dirValues = [NSNumber(value: baseDir.rawValue | NSWritingDirectionFormatType.override.rawValue)]
      case 3: // isolate
        dirValues = [NSNumber(value: baseDir.rawValue | NSWritingDirectionFormatType.embedding.rawValue)]
      case 4: // isolate-override
        dirValues = [NSNumber(value: baseDir.rawValue | NSWritingDirectionFormatType.override.rawValue)]
      default:
        break
      }
      
      if !dirValues.isEmpty {
        attrs[.writingDirection] = dirValues
      }
    }
    
    
    return attrs
  }
}


// MARK: - Child Management
extension MasonNode {
  
  func getChildAt(_ index: Int) -> MasonNode? {
    guard !children.isEmpty else { return nil }
    guard index >= 0 && index < children.count else { return nil }
    return children[index]
  }
  
  public func setChildren(value: [MasonNode]) {
    // Remove old children
    for child in children {
      child.parent = nil
      child.view?.removeFromSuperview()
    }
    
    // Set new children
    children = value
    
    // Update parent references and add views
    for child in value {
      child.parent = self
      if let childView = child.view {
        view?.addSubview(childView)
      }
    }
    
    // Sync to native layer (only real nodes with nativePtr)
    let nativeChildren = value.compactMap { Optional($0.nativePtr) }
    mason_node_set_children(mason.nativePtr, nativePtr, nativeChildren, UInt(nativeChildren.count))
    
    markDirty()
  }
  
  
  public func appendChild(_ child: MasonNode) {
    updateItemization(incoming: child)
    if establishesInlineRuns() {
      runsEstablished = true
      if joinsInlineRun(child, runOpen: openRunIndex() != nil) {
        appendToRun(child)
        return
      }
      child.plannedBesideLine = leavesLine(child)
    }
    if (child is MasonTextNode) {
      let container = if isTextHost {
        self
      } else {
        getOrCreateAnonymousTextContainer()
      }
    
  
      container.children.append(child)
      if let child = child as? MasonTextNode, let it = MasonViewKind.textContainer(container.view) {
        child.attributesStale = true  // built on first use, once the container is in its tree
        child.container = it
        it.engine.invalidateInlineSegments()
      }
      MasonViewKind.textContainer(container.view)?.engine.invalidateInlineSegments()
      NodeUtils.invalidateLayout(self)
    } else {
      children.append(child)
      child.parent = self
      NativeHelpers.nativeNodeAddChild(mason, self, child)
      NodeUtils.addView(self, child.view)
      // A non-text child (e.g. a Br) changes the parent's composed text —
      // rebuild the inline segment cache when the parent renders text.
      if let tc = textHost {
        tc.engine.invalidateInlineSegments()
      }
      // Single pass invalidation of descendants with text styles
      MasonNode.invalidateDescendantTextViews(child, .invalidateText)
      onNodeAttached?()
    }
  }
  
  
  // MARK: - Inline runs
  // CSS inline formatting. In a block container, consecutive inline-level children (text,
  // inline elements, inline-blocks, buttons, images) share one anonymous text container, an
  // anonymous block box, so text wraps across them and the whitespace between them is kept.
  // Other containers (flex, grid) keep one anonymous box per text run: each is an item there.

  internal var textHost: TextContainer? {
    itemizesChildren ? nil : MasonViewKind.textContainer(view)
  }

  internal var isTextHost: Bool {
    !itemizesChildren && MasonViewKind.isTextContainer(view)
  }

  /// Flex and grid text elements itemize their children; text alone stays the element's own text.
  private func shouldItemize(_ author: [MasonNode]) -> Bool {
    guard !isAnonymous, MasonViewKind.isTextContainer(view), style.isValueInitialized else { return false }
    switch style.display {
    case .Flex, .InlineFlex, .Grid, .InlineGrid, .GridLanes, .InlineGridLanes: break
    default:
      let part = style.getInt8(StyleKeys.TABLE_PART)
      if part < StyleKeys.TABLE_PART_TABLE || part > StyleKeys.TABLE_PART_ROW { return false }
    }
    return author.contains { !($0 is MasonTextNode) && !($0.view is MasonBr.FakeView) }
  }

  private func updateItemization(incoming: MasonNode? = nil) {
    guard !isAnonymous, MasonViewKind.isTextContainer(view), !normalizingRuns else { return }
    // Adding text never changes the mode.
    if let incoming, itemizesChildren || incoming is MasonTextNode { return }
    let author = getChildren()
    let itemize = shouldItemize(incoming.map { author + [$0] } ?? author)
    guard itemize != itemizesChildren else { return }
    (view as? MasonText)?.releaseInlineBoxes()
    if itemize {
      itemizesChildren = true
      normalizeInlineRuns(author, force: true)
    } else {
      joinItems(author)
    }
    MasonViewKind.textContainer(view)?.engine.invalidateInlineSegments()
    for child in author { MasonNode.invalidateDescendantTextViews(child, .invalidateText) }
    NodeUtils.invalidateLayout(self)
  }

  private func joinItems(_ author: [MasonNode]) {
    let anonymous = children.filter { isRunContainer($0) }
    for child in children { if let childView = child.view { detachViewQuietly(childView) } }
    itemizesChildren = false
    for anon in anonymous {
      anon.children.removeAll()
      anon.parent = nil
    }
    children = author
    for child in author {
      if let text = child as? MasonTextNode {
        text.attributesStale = true
        text.container = textHost
      }
      child.parent = self
    }
    NodeUtils.syncNode(self, author)
  }

  internal func clearItems() {
    guard itemizesChildren else { return }
    for child in getChildren() { removeChild(child) }
    updateItemization()
  }

  internal var descendantText: String {
    var parts: [String] = []
    func collect(_ node: MasonNode) {
      if node.style.isValueInitialized && node.style.display == .None { return }
      for child in node.getChildren() {
        if let text = child as? MasonTextNode {
          parts.append(text.data)
        } else if MasonViewKind.isElement(child.view) {
          collect(child)
        } else if let label = child.view?.accessibleName {
          parts.append(label)
        }
      }
    }
    collect(self)
    return parts.joined(separator: " ").split(whereSeparator: { $0.isWhitespace }).joined(separator: " ")
  }

  /// Whether this node groups its inline-level children into shared runs.
  internal func establishesInlineRuns() -> Bool {
    guard let view = view, !MasonViewKind.isTextContainer(view) else { return false }
    switch style.display {
    case .Block, .InlineBlock: return true
    default: return false
    }
  }

  private func isOutOfFlow(_ child: MasonNode) -> Bool {
    if child is MasonTextNode || child.view is MasonBr.FakeView { return false }
    let position = child.style.position
    return position == .Absolute || position == .Fixed
  }

  /// Out-of-flow boxes and floats sit in no line, and the text around them stays one text.
  private func leavesLine(_ child: MasonNode) -> Bool {
    if isOutOfFlow(child) { return true }
    return !(child is MasonTextNode || child.view is MasonBr.FakeView) && child.style.float != .None
  }

  internal var isOutOfFlowBox: Bool { style.isValueInitialized && isOutOfFlow(self) }

  /// Whether out-of-flow children are placed in this box.
  internal var holdsOutOfFlow: Bool { style.position != .Static && children.contains { $0.isOutOfFlowBox } }

  /// Whether `child` takes part in an inline run here. `display: none` children stay where
  /// they are (they don't split a run, and don't start one).
  private func joinsInlineRun(_ child: MasonNode, runOpen: Bool) -> Bool {
    if child is MasonTextNode || child.view is MasonBr.FakeView { return true }
    let s = child.style
    if leavesLine(child) { return false }
    switch s.display {
    case .Inline, .InlineBlock, .InlineFlex, .InlineGrid, .InlineGridLanes: return true
    case .None: return runOpen
    default: return false
    }
  }

  private func isRunContainer(_ node: MasonNode) -> Bool {
    node.isAnonymous && MasonViewKind.isTextContainer(node.view)
  }

  /// Takes `view` out of its superview without touching the Mason tree.
  private func detachViewQuietly(_ view: UIView) {
    guard let superview = view.superview else { return }
    if let owner = (superview as? MasonElement)?.node {
      owner.suppressChildOperations { view.removeFromSuperview() }
    } else {
      view.removeFromSuperview()
    }
  }

  private enum RunItem {
    case direct(MasonNode)
    case run([MasonNode], gaps: [Int])
  }

  /// Re-groups this node's children, in `author` order, into runs and direct children.
  internal func normalizeInlineRuns(_ author: [MasonNode]? = nil, force: Bool = false) {
    if normalizingRuns || isTextHost { return }
    let author = author ?? getChildren()
    let inlineRuns = establishesInlineRuns()
    var plan: [RunItem] = []
    plan.reserveCapacity(author.count)
    var run: [MasonNode]? = nil
    var gaps: [Int] = []
    var passed: [MasonNode] = []
    func closeRun() {
      if let open = run {
        plan.append(.run(open, gaps: gaps))
        plan.append(contentsOf: passed.map { .direct($0) })
      }
      run = nil
      gaps = []
      passed = []
    }
    for child in author {
      let joins = inlineRuns ? joinsInlineRun(child, runOpen: run != nil) : child is MasonTextNode
      if joins {
        if run == nil { run = [] }
        while gaps.count < passed.count { gaps.append(run!.count) }
        run!.append(child)
        continue
      }
      let besideLine = inlineRuns && leavesLine(child)
      child.plannedBesideLine = besideLine
      if besideLine && run != nil {
        passed.append(child)
      } else {
        closeRun()
        plan.append(.direct(child))
      }
    }
    closeRun()
    runsEstablished = inlineRuns
    if !force && layoutMatches(plan, inlineRuns) { return }
    normalizingRuns = true
    defer { normalizingRuns = false }
    applyRunPlan(plan, inlineRuns)
  }

  private func runDisplay(_ inlineRuns: Bool) -> Display { inlineRuns ? .Block : .Inline }

  private func layoutMatches(_ plan: [RunItem], _ inlineRuns: Bool) -> Bool {
    if plan.count != children.count { return false }
    for (i, item) in plan.enumerated() {
      let current = children[i]
      switch item {
      case .direct(let node):
        if node !== current { return false }
      case .run(let members, let gaps):
        if gaps != current.runGaps { return false }
        if !isRunContainer(current) || current.style.display != runDisplay(inlineRuns) { return false }
        if members.count != current.children.count { return false }
        for (j, member) in members.enumerated() where member !== current.children[j] { return false }
      }
    }
    return true
  }

  private func applyRunPlan(_ plan: [RunItem], _ inlineRuns: Bool) {
    var spare = children.filter { isRunContainer($0) }
    var next: [MasonNode] = []
    next.reserveCapacity(plan.count)
    for item in plan {
      switch item {
      case .direct(let node):
        next.append(node)
      case .run(let members, let gaps):
        let anon = spare.isEmpty
          ? getOrCreateAnonymousTextContainer(false, checkLast: false)
          : spare.removeFirst()
        fillRun(anon, members, inlineRuns)
        anon.runGaps = gaps
        next.append(anon)
      }
    }
    for anon in spare {
      anon.children.removeAll()
      if let ptr = nativePtr, let anonPtr = anon.nativePtr,
         let ref = mason_node_remove_child(mason.nativePtr, ptr, anonPtr) {
        mason_node_destroy(ref)
      }
      anon.parent = nil
      if let anonView = anon.view { detachViewQuietly(anonView) }
    }
    children = next
    // Direct children, run containers included, belong to this node and are subviews here.
    if let host = view {
      var viewIndex = 0
      for child in next {
        child.parent = self
        guard let childView = child.view else { continue }
        if childView.superview !== host {
          detachViewQuietly(childView)
          suppressChildOperations {
            host.insertSubview(childView, at: min(viewIndex, host.subviews.count))
          }
        }
        viewIndex = (host.subviews.firstIndex(of: childView) ?? viewIndex) + 1
      }
    }
    NodeUtils.syncNode(self, next)
    NodeUtils.invalidateLayout(self)
  }

  private func fillRun(_ anon: MasonNode, _ members: [MasonNode], _ inlineRuns: Bool) {
    anon.parent = self
    guard let container = MasonViewKind.textContainer(anon.view) else { return }
    let display = runDisplay(inlineRuns)
    if anon.style.display != display { anon.style.display = display }
    anon.children = members
    for member in members {
      if let text = member as? MasonTextNode {
        text.attributesStale = true
        text.container = container
      } else {
        member.parent = anon
        // The run draws it inline; it isn't a subview of this node.
        if let memberView = member.view { detachViewQuietly(memberView) }
      }
    }
    NodeUtils.syncNode(anon, members)
    container.engine.invalidateInlineSegments()
  }

  /// The run at the end of the children, looking past out-of-flow boxes and floats.
  private func openRunIndex() -> Int? {
    guard let index = children.lastIndex(where: { $0.isAnonymous || !leavesLine($0) }) else { return nil }
    return isRunContainer(children[index]) ? index : nil
  }

  /// Run container to append an inline-level child to.
  private func runForAppend() -> MasonNode {
    let anon: MasonNode
    if let index = openRunIndex() {
      anon = children[index]
      let passed = children.count - 1 - index - anon.runGaps.count
      if passed > 0 { anon.runGaps += Array(repeating: anon.children.count, count: passed) }
    } else {
      anon = getOrCreateAnonymousTextContainer(true, checkLast: false)
    }
    if anon.style.display != .Block { anon.style.display = .Block }
    return anon
  }

  private func appendToRun(_ child: MasonNode) {
    let anon = runForAppend()
    guard let container = MasonViewKind.textContainer(anon.view) else { return }
    anon.children.append(child)
    if let text = child as? MasonTextNode {
      text.attributesStale = true
      text.container = container
    } else {
      child.parent = anon
      NativeHelpers.nativeNodeAddChild(mason, anon, child)
      if let childView = child.view { detachViewQuietly(childView) }
      MasonNode.invalidateDescendantTextViews(child, .invalidateText)
      onNodeAttached?()
    }
    container.engine.invalidateInlineSegments()
    NodeUtils.invalidateLayout(self)
  }

  /// Links a child that `normalizeInlineRuns` is about to place.
  private func attachForRebuild(_ child: MasonNode) {
    if child is MasonTextNode { return }
    child.parent = self
    MasonNode.invalidateDescendantTextViews(child, .invalidateText)
    onNodeAttached?()
  }

  /// Unlinks a child that `normalizeInlineRuns` will leave out.
  private func detachForRebuild(_ removed: MasonNode) {
    let layoutParent = removed.layoutParent
    if let idx = layoutParent?.children.firstIndex(of: removed) {
      layoutParent?.children.remove(at: idx)
    }
    if let text = removed as? MasonTextNode {
      text.container?.engine.invalidateInlineSegments()
      text.container = nil
      return
    }
    if let removedView = removed.view { detachViewQuietly(removedView) }
    MasonPositioning.subtreeDetached(removed)
    if let parentPtr = layoutParent?.nativePtr, let childPtr = removed.nativePtr,
       let ref = mason_node_remove_child(mason.nativePtr, parentPtr, childPtr) {
      mason_node_destroy(ref)
    }
    removed.parent = nil
  }

  /// Called when this node's display, position or float changes.
  internal func onFlowTypeChanged() {
    if isAnonymous || normalizingRuns { return }
    if let host = layoutParent, host.isTextHost { MasonViewKind.textContainer(host.view)?.engine.invalidateInlineSegments() }
    updateItemization()
    if runsEstablished != establishesInlineRuns() { normalizeInlineRuns() }
    guard let owner = parent, !owner.isTextHost, !owner.normalizingRuns else { return }
    let inRun = layoutParent?.isAnonymous == true
    let shouldJoin = owner.establishesInlineRuns() && owner.joinsInlineRun(self, runOpen: inRun)
    let moved = !shouldJoin && owner.hasAnonymousChild && owner.runsEstablished
      && plannedBesideLine != owner.leavesLine(self)
    if inRun != shouldJoin || moved { owner.normalizeInlineRuns() }
  }

  internal func getOrCreateAnonymousTextContainer(_ append: Bool = true, checkLast: Bool = true) -> MasonNode {
    // Check if last child is an anonymous text container
    if checkLast,
       let lastChild = children.last,
       lastChild.isAnonymous,
       MasonViewKind.isTextContainer(lastChild.view) {
      return lastChild
    }
    
    // Create new anonymous container
    let textView = MasonText(mason: mason, isAnonymous: true)
    textView.style.display = .Inline

    // `view` is weak: only the view hierarchy keeps the anonymous MasonText alive, so attach it
    // even when `append` is false.
    if !isTextHost {
      suppressChildOperations {
        view?.addSubview(textView)
      }
    } else {
      // a text container renders attributed-string runs, not subviews
      textView.node.retainedView = textView
    }

    if(append){
      // Add container to this node
      children.append(textView.node)

      textView.node.parent = self

      // Add to native layout tree
      if let containerPtr = textView.node.nativePtr {
        mason_node_add_child(mason.nativePtr, nativePtr, containerPtr)
      }

    }

    return textView.node
  }
  
  @discardableResult
  func removeChild(_ child: MasonNode) -> MasonNode? {
    guard child.parent === self else { return nil }
    
    if (children.isEmpty) {
      return nil
    }
    if establishesInlineRuns() {
      guard let idx = getChildren().firstIndex(of: child) else { return nil }
      return removeChildAt(index: idx)
    }
    // Elements are removed through their layout parent; building the author
    // list to find the index made each removal O(n).
    if !(child is MasonTextNode) {
      return removeElementChild(child)
    }
    let nodes = getChildren()
    guard let idx = nodes.firstIndex(of: child) else {return nil}
    return removeChildAt(index: idx)
  }
  
  
  
  internal func replaceChildAt(_ child: MasonNode, _ index: Int) {
    updateItemization(incoming: child)
    // Handle invalid indices
    if index <= -1 {
      appendChild(child)
      return
    }
    
    let nodes = getChildren()
    if index >= nodes.count {
      appendChild(child)
      return
    }
    
    let reference = nodes[index]
    if reference === child {
      return
    }

    if establishesInlineRuns() {
      var author = nodes
      detachForRebuild(reference)
      author[index] = child
      attachForRebuild(child)
      normalizeInlineRuns(author)
      return
    }
    
    // Handle TextNode replacement
    if let textChild = child as? MasonTextNode {
      if let referenceText = reference as? MasonTextNode {
        guard
          let container = referenceText.container,
          let idx = container.node.children.firstIndex(where: { $0 === referenceText })
        else { return }
        
        container.node.children[idx] = textChild
        textChild.attributes.removeAll()
        textChild.attributes.merge(container.node.getDefaultAttributes()) { _, new in new }
        textChild.container = container
        referenceText.container = nil
        
        container.engine.invalidateInlineSegments()
        if !style.inBatch {
          (container.node.view as? MasonElement)?.invalidateLayout()
        }
        
      } else {
        let container = getOrCreateAnonymousTextContainer(false, checkLast: false)
        container.children.append(textChild)
        // must be linked before getDefaultAttributes() below (inherits via node.parent)
        container.parent = self

        if let textView = MasonViewKind.textContainer(container.view) {
          textChild.attributes.removeAll()
          textChild.attributes.merge(textView.defaultAttributes) { _, new in new }
          textChild.container = textView
          textView.engine.invalidateInlineSegments()
        }

        guard let idx = children.firstIndex(where: { $0 === reference }) else { return }
        children[idx] = container
        reference.parent = nil
        NodeUtils.syncNode(self, children)
      }
      
      return
    }
    
    // Non-text child handling
    guard let idx: Int = {
      if let i = children.firstIndex(where: { $0 === reference }) {
        return i
      }
      if let refText = reference as? MasonTextNode,
         let containerNode = refText.container?.node,
         containerNode.isAnonymous,
         let i = containerNode.children.firstIndex(where: { $0 === reference }) {
        return i
      }
      return nil
    }() else {
      return
    }
    
    // Text node inside anonymous container (split handling)
    if let referenceText = reference as? MasonTextNode {
      let containerNode = referenceText.layoutParent ?? referenceText.container?.node
      if let containerNode = containerNode, containerNode === self || containerNode.parent === self {
        let idxInContainer = containerNode.children.firstIndex(where: { $0 === referenceText }) ?? -1
        if idxInContainer >= 0 {
          let hasLeft = idxInContainer > 0
          let hasRight = idxInContainer < containerNode.children.count - 1
          let containerIndexInParent = children.firstIndex(where: { $0 === containerNode }) ?? -1
          
          var afterContainer: MasonNode? = nil
          if hasRight {
            afterContainer = getOrCreateAnonymousTextContainer(false, checkLast: false)
            // must be linked before getDefaultAttributes() below (inherits via node.parent)
            afterContainer?.parent = self

            // Move right-side text nodes into afterContainer
            let start = idxInContainer + 1
            let moved = Array(containerNode.children[start...])
            for m in moved {
              if let removeIndex = containerNode.children.firstIndex(where: { $0 === m }) {
                containerNode.children.remove(at: removeIndex)
              }
              m.parent = afterContainer
              afterContainer?.children.append(m)

              if let tv = MasonViewKind.textContainer(afterContainer?.view), let mText = m as? MasonTextNode {
                mText.attributes = tv.defaultAttributes
                mText.container = tv
              }
            }

            // Insert afterContainer into parent’s layout children immediately after original container
            if containerIndexInParent >= 0 {
              let insertAt = containerIndexInParent + 1
              children.insert(afterContainer!, at: insertAt)

              if let viewGroup = view,
                 let refContainerView = referenceText.container?.node.view,
                 let idxChild = viewGroup.subviews.firstIndex(of: refContainerView),
                 idxChild > -1,
                 let afterView = afterContainer?.view {
                suppressChildOperations {
                  viewGroup.insertSubview(afterView, at: idxChild + 1)
                }
              }
              
              if let afterContainer = afterContainer {
                NativeHelpers.nativeNodeAddChild(mason, self, afterContainer)
              }
              
            } else {
              // Fallback: append
              children.append(afterContainer!)

              if let viewGroup = view,
                 let refContainerView = referenceText.container?.node.view,
                 let idxChild = viewGroup.subviews.firstIndex(of: refContainerView),
                 idxChild > -1,
                 let afterView = afterContainer?.view {
                suppressChildOperations {
                  viewGroup.insertSubview(afterView, at: idxChild + 1)
                }
              }
              
              if let afterContainer = afterContainer {
                NativeHelpers.nativeNodeAddChild(mason, self, afterContainer)
              }
            }
          }
          
          // Remove the reference text node from the original container
          if idxInContainer >= 0 && idxInContainer < containerNode.children.count {
            containerNode.children.remove(at: idxInContainer)
          }
          
          referenceText.container?.engine.invalidateInlineSegments()
          referenceText.container?.node.view?.setNeedsDisplay()
          referenceText.parent = nil
          referenceText.container = nil
          
          // Remove empty container if necessary
          if containerNode.children.isEmpty {
            if let pIdx = children.firstIndex(where: { $0 === containerNode }) {
              children.remove(at: pIdx)
              NodeUtils.removeView(self, containerNode.view)
            }
          }
          
          // Insert or replace the element child
          switch (hasLeft, hasRight) {
          case (true, true):
            if let pos = children.firstIndex(where: { $0 === containerNode }) {
              children.insert(child, at: pos + 1)
            } else {
              children.append(child)
            }
            child.parent = self
            NodeUtils.addView(self, child.view)
            
          case (true, false):
            if let pos = children.firstIndex(where: { $0 === containerNode }) {
              children.insert(child, at: pos + 1)
            } else {
              children.append(child)
            }
            child.parent = self
            NodeUtils.addView(self, child.view)
            
          case (false, true):
            let pos = (containerIndexInParent >= 0)
            ? containerIndexInParent
            : children.firstIndex(where: { $0 === containerNode }) ?? -1
            if pos >= 0 && pos < children.count {
              children[pos] = child
            } else {
              children.append(child)
            }
            child.parent = self
            NodeUtils.addView(self, child.view)
            
          default:
            let pos = (containerIndexInParent >= 0)
            ? containerIndexInParent
            : children.firstIndex(where: { $0 === containerNode }) ?? -1
            if pos >= 0 && pos < children.count {
              children[pos] = child
            } else {
              children.append(child)
            }
            child.parent = self
            NodeUtils.addView(self, child.view)
          }
          
          
          // Single pass invalidation of descendants with text styles
          MasonNode.invalidateDescendantTextViews(child, .invalidateText)
          
          NodeUtils.syncNode(self, children)
          if !style.inBatch {
            (view as? MasonElement)?.invalidateLayout()
          }
          return
        }
      }
    }
    
    // Default non-text replacement
    children[idx] = child
    child.parent = self
    reference.parent = nil
    NodeUtils.removeView(self, reference.view)
    NodeUtils.addView(self, child.view)

    // Swapping a non-text child changes the parent's composed text —
    // rebuild the inline segment cache when the parent renders text.
    if let tc = textHost {
      tc.engine.invalidateInlineSegments()
    }

    // Single pass invalidation of descendants with text styles
    MasonNode.invalidateDescendantTextViews(child, .invalidateText)
    
    
    NodeUtils.syncNode(self, children)
    
    if !style.inBatch {
      if MasonViewKind.isTextContainer(child.view) {
        (child.view as? MasonText)?.invalidate()
      }
      (view as? MasonElement)?.invalidateLayout()
    }
  }
  
  
  internal func addChildAt(_ child: MasonNode, _ index: Int) {
    updateItemization(incoming: child)
    if index <= -1 {
      appendChild(child)
      return
    }

    // if index is past end, fallback to append behavior
    if index >= authorChildCount() {
      appendChild(child)
      return
    }

    let authorChildren = getChildren()
    if establishesInlineRuns() {
      var author = authorChildren
      author.insert(child, at: index)
      attachForRebuild(child)
      normalizeInlineRuns(author)
      return
    }
    let reference = authorChildren[index]
    
    // Inserting a TextNode
    if let textChild = child as? MasonTextNode {
      // A text container hosts its runs directly, as appendChild does. An
      // anonymous wrapper here would be a separate inline box, and its
      // trailing space would collapse as block-end whitespace ("a <b>" lost it).
      if let tv = textHost {
        let pos = children.firstIndex(of: reference) ?? max(0, min(index, children.count))
        children.insert(textChild, at: pos)
        textChild.attributesStale = true
        textChild.container = tv
        tv.engine.invalidateInlineSegments()
        NodeUtils.invalidateLayout(self)
        return
      }
      if let referenceText = reference as? MasonTextNode {
        // `containerNode` may be `self` (a <p> hosting its runs) or an anonymous wrapper.
        if let containerNode = referenceText.layoutParent ?? referenceText.container?.node, containerNode === self || containerNode.parent === self {
          if let idxInContainer = containerNode.children.firstIndex(of: referenceText) {
            containerNode.children.insert(textChild, at: idxInContainer)
            textChild.parent = containerNode

            if let tv = MasonViewKind.textContainer(containerNode.view) {
              textChild.attributes.removeAll()
              textChild.attributes.merge(tv.defaultAttributes) { _, new in new }
              textChild.container = tv
              tv.engine.invalidateInlineSegments()
            }
            
            if !style.inBatch {
              (containerNode as? MasonElement)?.invalidateLayout()
            }
            return
          }
        }
      }
      
      // Create an anonymous text container (append=false: we position it
      // ourselves below — appending here would leave a duplicate entry).
      let container = getOrCreateAnonymousTextContainer(false, checkLast: false)
      container.children.removeAll()
      container.children.append(textChild)
      textChild.parent = container
      // must be linked before getDefaultAttributes() below (inherits via node.parent)
      container.parent = self

      if let tv = MasonViewKind.textContainer(container.view) {
        textChild.attributes.removeAll()
        textChild.attributes.merge(tv.defaultAttributes) { _, new in new }
        textChild.container = tv
        tv.engine.invalidateInlineSegments()
      }

      let refPos = children.firstIndex(of: reference) ?? 0
      children.insert(container, at: refPos)
      NodeUtils.addView(self, container.view)
      NodeUtils.syncNode(self, children)
      
      if !style.inBatch {
        (view as? MasonElement)?.invalidateLayout()
      }
      return
    }
    
    // Inserting a non-TextNode
    if let referenceText = reference as? MasonTextNode {
      if let containerNode = referenceText.layoutParent ?? referenceText.container?.node, containerNode === self || containerNode.parent === self, let idxInContainer = containerNode.children.firstIndex(of: referenceText) {
        
        let containerIndexInParent = children.firstIndex(of: containerNode) ?? -1
        
        if containerIndexInParent < 0 {
          let insertIndex = children.firstIndex(of: reference) ?? index
          let pos = max(0, min(children.count, insertIndex))
          children.insert(child, at: pos)
          child.parent = self
          NodeUtils.addView(self, child.view)
          NodeUtils.syncNode(self, children)
          if !style.inBatch { (view as? MasonElement)?.invalidateLayout() }
          return
        }
        
        if idxInContainer == 0 {
          children.insert(child, at: containerIndexInParent)
          child.parent = self
          if let childView = child.view, let host = view {
            detachViewQuietly(childView)
            let at = containerNode.view.flatMap { host.subviews.firstIndex(of: $0) } ?? host.subviews.count
            suppressChildOperations { host.insertSubview(childView, at: at) }
          }
          MasonNode.invalidateDescendantTextViews(child, .invalidateText)
          NodeUtils.syncNode(self, children)
          if !style.inBatch { (view as? MasonElement)?.invalidateLayout() }
          return
        }

        // Split container
        let leftSlice = Array(containerNode.children[..<idxInContainer])
        let rightSlice = Array(containerNode.children[idxInContainer...])
        
        containerNode.children.removeAll()
        for n in leftSlice {
          containerNode.children.append(n)
          n.parent = containerNode
        }
        
        if let tv = MasonViewKind.textContainer(containerNode.view) {
          for tn in containerNode.children {
            if let tnText = tn as? MasonTextNode {
              tnText.attributes.removeAll()
              tnText.attributes.merge(tv.defaultAttributes) { _, new in new }
              tnText.container = tv
            }
          }
          tv.engine.invalidateInlineSegments()
        }
        (containerNode.view as? MasonElement)?.invalidateLayout()
        
        // after container
        var afterContainer: MasonNode? = nil
        if !rightSlice.isEmpty {
          // append=false: the split logic inserts the container at the right
          // position itself — appending here would leave a duplicate entry.
          afterContainer = getOrCreateAnonymousTextContainer(false, checkLast: false)
          // must be linked before getDefaultAttributes() below (inherits via node.parent)
          afterContainer?.parent = self
          afterContainer?.children.removeAll()
          for n in rightSlice {
            afterContainer?.children.append(n)
            n.parent = afterContainer
            if let tv = MasonViewKind.textContainer(afterContainer?.view), let tnText = n as? MasonTextNode {
              tnText.attributes.removeAll()
              tnText.attributes.merge(tv.defaultAttributes) { _, new in new }
              tnText.container = tv
            }
          }
          if let tv = afterContainer?.view as? MasonText {
            tv.engine.invalidateInlineSegments()
            tv.invalidateLayout()
          }
        }
        
        if !leftSlice.isEmpty {
          let insertPos = containerIndexInParent + 1
          children.insert(child, at: insertPos)
          child.parent = self
          if let after = afterContainer {
            children.insert(after, at: insertPos + 1)
            after.parent = self
            NodeUtils.addView(self, after.view)
          }
        } else {
          let replacePos = containerIndexInParent
          children.remove(at: replacePos)
          children.insert(child, at: replacePos)
          child.parent = self
          if let after = afterContainer {
            children.insert(after, at: replacePos + 1)
            after.parent = self
            NativeHelpers.nativeNodeAddChild(mason, self, after)
            NodeUtils.addView(self, after.view)
          } else {
            NodeUtils.removeView(self, containerNode.view)
          }
        }
        
        
     //   NodeUtils.syncNode(self, children)
        NodeUtils.addView(self, child.view)
        // Single pass invalidation of descendants with text styles
        MasonNode.invalidateDescendantTextViews(child, .invalidateText)
        
        
        NodeUtils.syncNode(self, children)
        
        
        
        (containerNode.view as? MasonElement)?.invalidateLayout()
        (afterContainer?.view as? MasonElement)?.invalidateLayout()
        (child.view as? MasonElement)?.invalidateLayout()
        
        
        
        if !style.inBatch { (view as? MasonElement)?.invalidateLayout() }
        return
      }
    }
    
    // Default: simple insert at index
    let insertIndex = children.firstIndex(of: reference) ?? index
    let pos = max(0, min(children.count, insertIndex))
    children.insert(child, at: pos)
    child.parent = self

    if child.nativePtr != nil {
      NativeHelpers.nativeNodeAddChild(mason, self, child)
    }
    // Attach the platform view as well (matches appendChild); NodeUtils.addView
    // is a no-op for nil views and TextContainer parents.
    NodeUtils.addView(self, child.view)

    // A non-text child (e.g. a Br) changes the parent's composed text —
    // rebuild the inline segment cache when the parent renders text.
    if let tc = textHost {
      tc.engine.invalidateInlineSegments()
    }

    // Single pass invalidation of descendants with text styles
    MasonNode.invalidateDescendantTextViews(child, StateKeys.invalidateText)

    NodeUtils.syncNode(self, children)
    if !style.inBatch { (view as? MasonElement)?.invalidateLayout() }
  }
  
  
  internal func removeChildAt(index: Int) -> MasonNode? {
    if (index < 0) {
      return nil
    }
    let children = getChildren()
    if (index >= children.count) {
      return nil
    }
    if establishesInlineRuns() {
      var author = children
      let removed = author.remove(at: index)
      detachForRebuild(removed)
      normalizeInlineRuns(author)
      return removed
    }
    let reference = children[index]
    if !(reference is MasonTextNode) {
      return removeElementChild(reference)
    }
    // Removing the text drops its link to the box.
    let box = reference.layoutParent
    guard let idx = box?.children.firstIndex(of: reference) else {return nil}
    guard let removed = box?.children.remove(at: idx) else {return nil}
    if let removed = removed as? MasonTextNode {
      removed.container?.engine.invalidateInlineSegments()
      removed.container = nil
      if let box, box !== self, box.children.isEmpty {
        NodeUtils.removeView(self, box.view)
        self.children.removeAll { $0 === box }
        box.parent = nil
        NodeUtils.syncNode(self, self.children)
      }
    }
    return removed
  }

  private func removeElementChild(_ reference: MasonNode) -> MasonNode? {
    guard let idx =
            reference.layoutParent?.children.firstIndex(of: reference) else {return nil}
    let layoutParent = reference.layoutParent
    guard let removed = layoutParent?.children.remove(at: idx) else {return nil}
    NodeUtils.removeView(self, removed.view)
    // Detach from the Rust layout tree as well (matches Android); without
    // this the layout engine keeps measuring the removed child.
    if let ptr = layoutParent?.nativePtr, let childPtr = removed.nativePtr {
      if let ref = mason_node_remove_child(mason.nativePtr, ptr, childPtr) {
        mason_node_destroy(ref)
      }
    }
    removed.parent = nil
    // Removing a non-text child (e.g. a Br) changes the parent's composed
    // text, so rebuild the inline segment cache when the parent renders text.
    if let tc = textHost {
      tc.engine.invalidateInlineSegments()
    }
    NodeUtils.invalidateLayout(self)
    return removed
  }
  
 public func removeAllChildren() {
    for child in children {
      // Recursively clean up the entire subtree so grandchild nodes
      // are detached on the Rust side before we release Swift references.
      child.removeAllChildren()

      child.parent = nil

      guard let childPtr = child.nativePtr else {
        child.view?.removeFromSuperview()
        continue
      }

      mason_node_set_apple_node(mason.nativePtr, childPtr, nil)

      // Clear measure function context on the Rust side.
      child.measureFunc = nil
      mason_node_remove_context(mason.nativePtr, childPtr)

      // Remove view from superview AFTER Rust-side refs are cleared.
      // removeFromSuperview can trigger layoutSubviews → compute_layout,
      // so we need Rust state to be consistent first.
      child.view?.removeFromSuperview()
    }

    // Detach children on the Rust side BEFORE releasing Swift references,
    // so that NodeRef::drop (triggered by deallocation) sees has_parent=false
    // and can properly clean up tree nodes and release style handles.
    mason_node_remove_children(mason.nativePtr, nativePtr)

    children.removeAll()

    markDirty()
  }
  
  
  func removeMeasureFunction(){
    mason_node_remove_context(mason.nativePtr, nativePtr)
    self.measureFunc = nil
  }
  
  func setMeasureFunction(_ measureFunc: @escaping MeasureFunc) {
    self.measureFunc = measureFunc
    mason_node_set_context(mason.nativePtr, nativePtr, Unmanaged.passUnretained(self).toOpaque(), measure)
  }
  
  
  func setDefaultMeasureFunction(){
    self.setMeasureFunction { [weak self] knownDimensions, availableSpace in
      guard let self = self else { return .zero }
      return MasonNode.measureFunction(self, knownDimensions, availableSpace)
    }
  }
  
  enum MeasureMode {
    case Min
    case Max
    case Definite
  }
  
  static func measureFunction(_ node: MasonNode, _ knownDimensions: CGSize?,_ availableSpace: CGSize) -> CGSize {

    var width = CGFloat.greatestFiniteMagnitude
    var height = CGFloat.greatestFiniteMagnitude


    if knownDimensions?.width.isZero == true {
      width = 0
    } else if availableSpace.width == -1 {
      // MinContent: constrain to zero to get minimum intrinsic width
      width = 0
    } else if availableSpace.width > 0 {
      width = availableSpace.width
    }
    // else MaxContent (-2) or NaN: leave as greatestFiniteMagnitude

    if knownDimensions?.height.isZero == true {
      height = 0
    } else if availableSpace.height == -1 {
      // MinContent: constrain to zero to get minimum intrinsic height
      height = 0
    } else if availableSpace.height > 0 {
      height = availableSpace.height
    }
    // else MaxContent (-2) or NaN: leave as greatestFiniteMagnitude

    if let known = knownDimensions {
      if !known.width.isNaN && !known.height.isNaN {
        node.cachedWidth = known.width
        node.cachedHeight = known.height
        return known
      }
    }

    let constraintSize = CGSize(width: width, height: height)
    var result = node.view?.masonSizeThatFits(constraintSize)

    if let size = result {
      result?.width = size.width * CGFloat(NSCMason.scale)
      result?.height = size.height * CGFloat(NSCMason.scale)
    }
    
    
    node.cachedWidth = result?.width ?? 0
    node.cachedHeight = result?.height ?? 0

    return result ?? .zero
  }


}

/// `font-feature-settings` as OpenType tag/value pairs (`"liga" 0, "tnum", "ss01" on`); empty for
/// `normal` or an invalid list.
func parseFontFeatureSettings(_ value: String) -> [(tag: String, value: Int)] {
  let v = value.trimmingCharacters(in: .whitespacesAndNewlines)
  if v.isEmpty || v.lowercased() == "normal" { return [] }
  var out: [(tag: String, value: Int)] = []
  for part in v.split(separator: ",") {
    let tokens = part.split(whereSeparator: { $0 == " " || $0 == "\t" || $0 == "\n" }).map(String.init)
    guard let first = tokens.first, tokens.count <= 2 else { return [] }
    var tag = first
    if let q = tag.first, q == "\"" || q == "'" {
      guard tag.count >= 2, tag.last == q else { return [] }
      tag = String(tag.dropFirst().dropLast())
    }
    guard tag.unicodeScalars.count == 4, tag.unicodeScalars.allSatisfy({ $0.value >= 0x20 && $0.value <= 0x7E }) else { return [] }
    var setting = 1
    if tokens.count == 2 {
      switch tokens[1].lowercased() {
      case "on": setting = 1
      case "off": setting = 0
      default:
        guard let n = Int(tokens[1]), n >= 0 else { return [] }
        setting = n
      }
    }
    out.append((tag, setting))
  }
  return out
}

/// `font-stretch` as a percentage of normal width. A variable font's `wdth` axis takes it
/// directly; otherwise the family's face with the nearest width trait is used, if it has one.
func applyingFontStretch(_ font: CTFont, percent: CGFloat) -> CTFont {
  let wdth = 0x7764_7468 // 'wdth'
  if let axes = CTFontCopyVariationAxes(font) as? [[CFString: Any]],
     let axis = axes.first(where: { ($0[kCTFontVariationAxisIdentifierKey] as? NSNumber)?.intValue == wdth }) {
    let lo = (axis[kCTFontVariationAxisMinimumValueKey] as? NSNumber)?.doubleValue ?? 100
    let hi = (axis[kCTFontVariationAxisMaximumValueKey] as? NSNumber)?.doubleValue ?? 100
    var variation = (CTFontCopyVariation(font) as? [NSNumber: NSNumber]) ?? [:]
    variation[NSNumber(value: wdth)] = NSNumber(value: min(max(Double(percent), lo), hi))
    let desc = CTFontDescriptorCreateWithAttributes([kCTFontVariationAttribute: variation] as CFDictionary)
    return CTFontCreateCopyWithAttributes(font, 0, nil, desc)
  }
  // Width traits run from -1 (50%) through 0 (100%) to 1 (200%).
  let trait = percent < 100 ? (percent - 100) / 50 : (percent - 100) / 100
  var traits = (CTFontCopyTraits(font) as? [CFString: Any]) ?? [:]
  traits[kCTFontWidthTrait] = max(-1, min(1, trait))
  let family = CTFontCopyFamilyName(font)
  let desc = CTFontDescriptorCreateWithAttributes([kCTFontFamilyNameAttribute: family, kCTFontTraitsAttribute: traits] as CFDictionary)
  let mandatory: Set<String> = [kCTFontFamilyNameAttribute as String]
  guard let match = CTFontDescriptorCreateMatchingFontDescriptor(desc, mandatory as CFSet) else { return font }
  return CTFontCreateWithFontDescriptor(match, CTFontGetSize(font), nil)
}

private extension UIView {
  var accessibleName: String? {
#if canImport(UIKit)
    return accessibilityLabel
#else
    return accessibilityLabel()
#endif
  }
}
