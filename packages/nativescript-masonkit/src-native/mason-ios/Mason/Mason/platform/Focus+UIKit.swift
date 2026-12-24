//
//  Focus+UIKit.swift
//  Mason
//

#if canImport(UIKit)
import GameController
import UIKit

/// DOM FocusEvent: `relatedTarget` is the element the focus came from or goes to.
@objcMembers
@objc(MasonFocusEvent)
public class MasonFocusEvent: MasonEvent {
  public internal(set) var relatedTarget: Any? = nil

  init(type: String) {
    super.init(type: type, bubbles: false, cancelable: false)
  }
}

/// Keyboard focus and key events as on the web, for Mac Catalyst and hardware keyboards.
/// The view the focused element is drawn in is the first responder; with nothing focused the
/// topmost root is, so that keys start there as they do at `<body>`.
final class MasonFocus: NSObject {
  static let shared = MasonFocus()
  static let noTabIndex = Int(Int32.min)

  private(set) weak var focused: MasonNode?
  private(set) var isVisible = false
  /// The only view that may become first responder: UIKit must not pick others by itself.
  private(set) weak var host: UIView?

  // Whether the last input was a key, which is what makes a focus :focus-visible.
  private var byKeyboard = true
  private var hasKeyboard = false
  private var change = 0
  private var settling = false
  private weak var armed: MasonNode?
  private var windows = NSHashTable<UIWindow>.weakObjects()
  private var held: [ObjectIdentifier: Held] = [:]
  private var repeatTimer: Timer?
  private lazy var ring = MasonFocusRing()

  private final class Held {
    weak var view: UIView?
    let passed: Bool
    init(_ view: UIView, passed: Bool) {
      self.view = view
      self.passed = passed
    }
  }

  // MARK: Setup

  private var observing = false

  /// Called when Mason starts: keys only need watching once there is a keyboard.
  func start() {
    guard !observing else { return }
    observing = true
    let center = NotificationCenter.default
    center.addObserver(self, selector: #selector(keyboardConnected), name: .GCKeyboardDidConnect, object: nil)
    center.addObserver(self, selector: #selector(windowShown), name: UIWindow.didBecomeVisibleNotification, object: nil)
    center.addObserver(self, selector: #selector(windowShown), name: UIWindow.didBecomeKeyNotification, object: nil)
#if targetEnvironment(macCatalyst)
    hasKeyboard = true
#else
    hasKeyboard = GCKeyboard.coalesced != nil
#endif
  }

  @objc private func keyboardConnected() {
    hasKeyboard = true
    settle()
  }

  @objc private func windowShown(_ note: Notification) {
    settle()
  }

  private func watchPresses(in window: UIWindow) {
    guard !windows.contains(window) else { return }
    windows.add(window)
    window.addGestureRecognizer(MasonFocusPress())
  }

  /// Gives the keyboard to the topmost root, a turn later, when nothing has it.
  func settle() {
    guard hasKeyboard, !settling else { return }
    settling = true
    DispatchQueue.main.async { [self] in
      settling = false
      let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
      guard let window = scenes.flatMap(\.windows).first(where: \.isKeyWindow) else { return }
      let current = UIResponder.masonFirst as? UIView
      if let current, current !== host || focused != nil, current.window != nil, !(current is UIWindow) { return }
      guard let root = Self.elementUnder(Self.scope(of: window)), root !== current else { return }
      watchPresses(in: window)
      take(root)
    }
  }

  @discardableResult
  private func take(_ view: UIView) -> Bool {
    host = view
    return view.isFirstResponder || view.becomeFirstResponder()
  }

  // MARK: Focus

  static func canFocus(_ node: MasonNode) -> Bool {
    if let control = node.view as? UIControl, !control.isEnabled { return false }
    if let input = node.view as? MasonInput, input.disabled || input.type == .Hidden { return false }
    if let area = node.view as? MasonTextArea, area.disabled { return false }
    return node.tabIndex != noTabIndex || node.detailsRole == MasonDetails.summary
      || node.view is Button || node.view is MasonInput || node.view is MasonTextArea
  }

  private static func isTabbable(_ node: MasonNode) -> Bool {
    canFocus(node) && (node.tabIndex == noTabIndex || node.tabIndex >= 0)
  }

  /// The editable field of a text input.
  static func field(of node: MasonNode) -> UIView? {
    if let area = node.view as? MasonTextArea { return area }
    guard let input = node.view as? MasonInput else { return nil }
    return firstField(in: input)
  }

  private static func firstField(in view: UIView) -> UIView? {
    for child in view.subviews where !child.isHidden {
      if child is UITextField || child is UITextView { return child }
      if let field = firstField(in: child) { return field }
    }
    return nil
  }

  /// The part of a date input Tab goes to next.
  private static func nextField(in node: MasonNode, after view: UIView, backwards: Bool) -> UIView? {
    guard let input = node.view as? MasonInput, input.type == .Date else { return nil }
    let fields = input.dateInput.fields
    guard let index = fields.firstIndex(where: { $0 === view }) else { return nil }
    let next = index + (backwards ? -1 : 1)
    return fields.indices.contains(next) ? fields[next] : nil
  }

  /// The view on screen the element is drawn in: its own, or the text it is inline in.
  static func drawingView(of node: MasonNode) -> UIView? {
    var current: MasonNode? = node
    while let n = current {
      if let view = n.view, view.window != nil { return view }
      current = n.parent
    }
    return nil
  }

  @discardableResult
  func focus(_ node: MasonNode) -> Bool {
    guard Self.canFocus(node), let view = Self.drawingView(of: node), let window = view.window else { return false }
    watchPresses(in: window)
    if let field = Self.field(of: node) {
      guard field.isFirstResponder || field.becomeFirstResponder() else { return false }
    } else {
      guard take(view) else { return false }
    }
    change += 1
    changed(to: node)
    if focused === node { reveal(node, in: view) }
    return focused === node
  }

  func blur(_ node: MasonNode) {
    guard focused === node else { return }
    if let field = Self.field(of: node), field.isFirstResponder { field.resignFirstResponder() } else { drop() }
  }

  private func drop() {
    change += 1
    let view = host
    changed(to: nil)
    host = nil
    view?.resignFirstResponder()
    settle()
  }

  func fieldBegan(_ owner: MasonElement?) {
    change += 1
    changed(to: owner?.node)
  }

  /// Nothing says what gets the focus next, so it's settled a turn later.
  func resigned(_ view: UIView) {
    change += 1
    let now = change
    DispatchQueue.main.async { [self] in
      guard now == change else { return }
      changed(to: nil)
      settle()
    }
  }

  private func changed(to next: MasonNode?) {
    let old = focused
    guard old !== next else { return }
    focused = next
    armed = nil
    isVisible = false
    ring.hide()
    if let old { setStates(of: old, within: next, on: false) }
    if let old {
      raise("blur", old, related: next)
      raise("focusout", old, related: next)
    }
    guard let next, focused === next else { return }
    isVisible = byKeyboard || Self.field(of: next) != nil
    setStates(of: next, within: nil, on: true)
    raise("focus", next, related: old)
    raise("focusin", next, related: old)
    if focused === next { showRing() }
  }

  /// :focus and :focus-visible of `node`, and :focus-within up to an ancestor of `next`.
  private func setStates(of node: MasonNode, within next: MasonNode?, on: Bool) {
    set(.focus, node, on)
    if isVisible || !on { set(.focusVisible, node, on) }
    var kept: [MasonNode] = []
    var current = next
    while let n = current {
      kept.append(n)
      current = n.parent
    }
    current = node
    while let n = current, !kept.contains(where: { $0 === n }) {
      set(.focusWithin, n, on)
      current = n.parent
    }
  }

  private func set(_ state: PseudoState, _ node: MasonNode, _ on: Bool) {
    guard node.hasPseudo(state) != on else { return }
    let styled = node.getPseudoBufferRaw(state.rawValue) != nil
    node.setPseudo(state, on, autoDirty: styled)
    guard styled, let view = node.view else { return }
    let changed = node.getPseudoSetFlags(state.rawValue), text = StateKeys.pseudoText
    let keys = StateKeys(low: changed.low & text.low, high: changed.high & text.high)
    if keys != .none { (view as? StyleChangeListener)?.onStyleChange(keys.low, keys.high) }
    (view as? MasonElement)?.invalidateLayout()
    for view in [view, Self.drawingView(of: node)].compactMap({ $0 }) {
      view.setNeedsDisplay()
      view.layer.setNeedsDisplay()
    }
  }

  private func raise(_ type: String, _ node: MasonNode, related: MasonNode?) {
    let event = MasonFocusEvent(type: type)
    event.target = node.view
    event.relatedTarget = related?.view
    if type == "focus" || type == "blur" {
      node.mason.dispatchAtTarget(event, node)
    } else {
      node.mason.dispatch(event, node)
    }
  }

  private func showRing() {
    guard let node = focused, byKeyboard, let view = Self.drawingView(of: node) else { return ring.hide() }
    // Inline text has no box to outline, so the ring stands in.
    let outline = node.view !== view && node.style.usesOutline ? node.style.resolvedOutline : nil
    let plain = node.drawsFocusRing && node.style.getUInt8(StyleKeys.OUTLINE_STYLE) == 0
    guard outline != nil || plain else { return ring.hide() }
    ring.show(node, in: view, outline)
  }

  func ringChanged(_ node: MasonNode) {
    if focused === node { showRing() }
  }

  private func reveal(_ node: MasonNode, in view: UIView) {
    guard let element = view as? MasonElement else { return }
    MasonWebScroll.scrollIntoView(element, block: 3, inline: 3, smooth: false)
  }

  // MARK: Pointer

  func pressed(_ touch: UITouch) {
    byKeyboard = false
    ring.hide()
    guard let window = touch.window else { return }
    let hit = touch.view
    var cur = hit
    while let view = cur, !(view is MasonElement) {
      if view is UITextField || view is UITextView { return }
      cur = view.superview
    }
    var node = MasonPointerDispatch.target(hitView: hit, point: hit.map { touch.location(in: $0) } ?? .zero)
    while let n = node, !Self.canFocus(n) { node = n.parent }
    if let node {
      // A tap keeps the on-screen keyboard up, as in other apps.
      if touch.type != .indirectPointer, isEditing { return }
      if Self.field(of: node) == nil, focused !== node { focus(node) }
      return
    }
    guard let focused else { return }
    if let field = Self.field(of: focused) {
      if touch.type == .indirectPointer, field.window === window { field.resignFirstResponder() }
    } else {
      drop()
    }
  }

  private var isEditing: Bool {
    let first = UIResponder.masonFirst ?? focused.flatMap { Self.field(of: $0) }
    return first is UITextField || first is UITextView
  }

  // MARK: Keys

  /// Dispatches keydown for each press; returns those UIKit should handle too.
  func began(_ presses: Set<UIPress>, in view: UIView) -> Set<UIPress> {
    presses.filter { press in
      guard let key = press.key, held[ObjectIdentifier(press)] == nil else { return true }
      let node = target(of: view)
      let passes = !keyDown(key, node, in: view, repeats: false)
      held[ObjectIdentifier(press)] = Held(view, passed: passes)
      startRepeating(key, passes ? nil : view)
      return passes
    }
  }

  func ended(_ presses: Set<UIPress>, in view: UIView) -> Set<UIPress> {
    presses.filter { press in
      guard let key = press.key, let entry = held[ObjectIdentifier(press)], entry.view === view else { return true }
      held[ObjectIdentifier(press)] = nil
      repeatTimer?.invalidate()
      let node = target(of: view)
      let event = keyEvent("keyup", key)
      event.target = node.view
      node.mason.dispatch(event, node)
      let space = key.keyCode == .keyboardSpacebar
      if space, let pressed = armed, pressed === node, !event.defaultPrevented { activate(node) }
      if space { armed = nil }
      return entry.passed
    }
  }

  private func target(of view: UIView) -> MasonNode {
    if let focused, Self.drawingView(of: focused) === view || Self.field(of: focused) === view { return focused }
    if let element = view as? MasonElement { return element.node }
    var parent = view.superview
    while let current = parent {
      if let element = current as? MasonElement { return element.node }
      parent = current.superview
    }
    return focused ?? NSCMason.shared.createNode()
  }

  /// True when the key was used up.
  private func keyDown(_ key: UIKey, _ node: MasonNode, in view: UIView, repeats: Bool) -> Bool {
    let chord = !key.modifierFlags.isDisjoint(with: [.command, .control, .alternate])
    if !chord { byKeyboard = true }
    let event = keyEvent("keydown", key)
    event.repeat = repeats
    event.target = node.view
    let field = view is UITextField || view is UITextView
    let listened = node.mason.hasListenerOnPath(node, "keydown") || node.mason.hasListenerOnPath(node, "keyup")
    node.mason.dispatch(event, node)
    if event.defaultPrevented {
      if key.keyCode == .keyboardSpacebar { armed = nil }
      return true
    }
    if key.keyCode == .keyboardTab, !chord { return moveFocus(from: view, backwards: key.modifierFlags.contains(.shift)) }
    if field { return false }
    let modifiers = key.modifierFlags.intersection([.command, .control, .alternate, .shift])
    if modifiers == .command || modifiers == .control, MasonTextSelection.keyDown(key.keyCode, in: view) { return true }
    if !chord, focused === node, actsOn(key.keyCode, node, repeats: repeats) { return true }
    if !chord, scrolls(key, from: view, repeats: repeats) { return true }
    // UIKit cancels a key it has no use for, so the keyup would come too early: a listener's keys
    // stop here, except those that close something or belong to the menus.
    return listened && !key.modifierFlags.contains(.command) && !Self.systemKeys.contains(key.keyCode)
  }

  private static let systemKeys: Set<UIKeyboardHIDUsage> = [
    .keyboardPageUp, .keyboardPageDown, .keyboardHome, .keyboardEnd, .keyboardEscape, .keyboardSpacebar,
  ]

  /// Enter and Space click buttons and summaries, and Enter follows a link. A tabindex alone does neither.
  private func actsOn(_ code: UIKeyboardHIDUsage, _ node: MasonNode, repeats: Bool) -> Bool {
    let input = node.view as? MasonInput
    let checkable = input?.type == .Checkbox || input?.type == .Radio
    let button = node.view is Button || node.detailsRole == MasonDetails.summary || (input != nil && input?.type != .Range && !checkable)
    switch code {
    case .keyboardReturnOrEnter, .keypadEnter:
      guard button || (node.view as? MasonText)?.type == .A else { return false }
      if !repeats { activate(node) }
      return true
    case .keyboardSpacebar:
      guard button || checkable else { return false }
      armed = node
      return true
    case .keyboardUpArrow, .keyboardRightArrow, .keyboardDownArrow, .keyboardLeftArrow:
      guard input?.type == .Range else { return false }
      input?.rangeInput.step(code == .keyboardUpArrow || code == .keyboardRightArrow ? 1 : -1)
      return true
    default:
      return false
    }
  }

  // MARK: Scrolling

  /// Scrolls the nearest view that can move the key's way, else the one that fills the page.
  private func scrolls(_ key: UIKey, from view: UIView, repeats: Bool) -> Bool {
    let up = key.modifierFlags.contains(.shift)
    let move: (_ page: CGSize) -> CGPoint
    var isArrow = false
    switch key.keyCode {
    case .keyboardUpArrow: move = { _ in CGPoint(x: 0, y: -40) }; isArrow = true
    case .keyboardDownArrow: move = { _ in CGPoint(x: 0, y: 40) }; isArrow = true
    case .keyboardLeftArrow: move = { _ in CGPoint(x: -40, y: 0) }; isArrow = true
    case .keyboardRightArrow: move = { _ in CGPoint(x: 40, y: 0) }; isArrow = true
    case .keyboardPageUp: move = { CGPoint(x: 0, y: -$0.height * 0.875) }
    case .keyboardPageDown: move = { CGPoint(x: 0, y: $0.height * 0.875) }
    case .keyboardSpacebar: move = { CGPoint(x: 0, y: $0.height * (up ? -0.875 : 0.875)) }
    case .keyboardHome: move = { _ in CGPoint(x: 0, y: -CGFloat.greatestFiniteMagnitude) }
    case .keyboardEnd: move = { _ in CGPoint(x: 0, y: CGFloat.greatestFiniteMagnitude) }
    default: return false
    }
    var current: UIView? = (view as? MasonList)?.list ?? view
    while let scroller = current {
      if Self.scroll(scroller, by: move(scroller.bounds.size), smooth: !repeats) { return true }
      current = scroller.superview
    }
    if let window = view.window, let page = Self.pageScroller(in: Self.scope(of: window), filling: window.bounds.size),
       Self.scroll(page, by: move(page.bounds.size), smooth: !repeats) { return true }
    // UIKit would move its own focus with an arrow, into a text field.
    return isArrow
  }

  // Where the last key is still scrolling to: the next one goes on from there.
  private static weak var gliding: UIView?
  private static var glide = (to: CGPoint.zero, until: CFTimeInterval(0))

  private static func scroll(_ view: UIView, by move: CGPoint, smooth: Bool) -> Bool {
    let now = CACurrentMediaTime()
    let start = view === gliding && now < glide.until ? glide.to : nil
    func moved(_ current: CGPoint, _ low: CGPoint, _ high: CGPoint) -> CGPoint {
      let offset = start ?? current
      return CGPoint(x: min(max(offset.x + move.x, low.x), max(low.x, high.x)), y: min(max(offset.y + move.y, low.y), max(low.y, high.y)))
    }
    func go(_ to: CGPoint) {
      gliding = view
      glide = (to, now + 0.3)
    }
    if let box = view as? MasonUIView {
      guard box._canScrollH || box._canScrollV else { return false }
      let range = box.webScrollRange
      let to = moved(box.contentOffset, .zero, CGPoint(x: box._canScrollH ? range.x : 0, y: box._canScrollV ? range.y : 0))
      guard to != box.contentOffset else { return false }
      go(to)
      box.webScrollTo(to.x, to.y, smooth: smooth)
      return true
    }
    guard let scroll = view as? UIScrollView, scroll.isScrollEnabled else { return false }
    let inset = scroll.adjustedContentInset, size = scroll.bounds.size
    var to = moved(scroll.contentOffset, CGPoint(x: -inset.left, y: -inset.top),
                   CGPoint(x: scroll.contentSize.width + inset.right - size.width, y: scroll.contentSize.height + inset.bottom - size.height))
    if let allowed = (scroll as? Scroll)?.canScroll {
      if !allowed.0 { to.x = scroll.contentOffset.x }
      if !allowed.1 { to.y = scroll.contentOffset.y }
    }
    guard to != scroll.contentOffset else { return false }
    go(to)
    scroll.setContentOffset(to, animated: smooth && UIView.areAnimationsEnabled)
    return true
  }

  /// A scroller covering at least half of `size`: the page's own.
  private static func pageScroller(in view: UIView, filling size: CGSize) -> UIView? {
    guard !view.isHidden, view.bounds.width * view.bounds.height * 2 >= size.width * size.height else { return nil }
    if view is UIScrollView { return view }
    if let box = view as? MasonUIView, box._canScrollH || box._canScrollV { return view }
    for child in view.subviews.reversed() {
      if let found = pageScroller(in: child, filling: size) { return found }
    }
    return nil
  }

  // MARK: Activation

  private func activate(_ node: MasonNode) {
    if let input = node.view as? MasonInput {
      switch input.type {
      case .Checkbox: input.checkboxInput.toggleFromUser()
      case .Radio: input.radioInput.selectFromUser()
      case .Button, .Submit, .Reset: break
      case .Select, .Color: input.activateControl()
      default:
        Self.firstButton(in: input)?.sendActions(for: .touchUpInside)
        return
      }
    }
    let click = MasonMouseEvent(type: "click")
    click.target = node.view
    node.mason.dispatch(click, node)
  }

  private static func firstButton(in view: UIView) -> UIControl? {
    for child in view.subviews where !child.isHidden {
      if let button = child as? UIButton { return button }
      if let button = firstButton(in: child) { return button }
    }
    return nil
  }

  // UIKit reports a held key once; the DOM repeats its keydown.
  private func startRepeating(_ key: UIKey, _ view: UIView?) {
    repeatTimer?.invalidate()
    guard let view, key.keyCode.rawValue < UIKeyboardHIDUsage.keyboardLeftControl.rawValue else { return }
    let timer = Timer(fire: Date(timeIntervalSinceNow: 0.5), interval: 0.08, repeats: true) { [weak self, weak view] timer in
      guard let self, let view = self.host ?? view, view.window != nil, !self.held.isEmpty else { return timer.invalidate() }
      _ = self.keyDown(key, self.target(of: view), in: view, repeats: true)
    }
    RunLoop.main.add(timer, forMode: .common)
    repeatTimer = timer
  }

  private func keyEvent(_ type: String, _ key: UIKey) -> MasonKeyboardEvent {
    let code = Int(key.keyCode.rawValue)
    let event = MasonKeyboardEvent(type: type, key: MasonKeys.name(of: key))
    event.code = MasonKeys.codes[code] ?? ""
    let flags = key.modifierFlags
    event.ctrlKey = flags.contains(.control)
    event.shiftKey = flags.contains(.shift)
    event.altKey = flags.contains(.alternate)
    event.metaKey = flags.contains(.command)
    return event
  }

  /// Whether a hardware Enter already raised its keydown, so a text input doesn't raise another.
  var enterIsHeld: Bool { held.values.contains { $0.view is UITextField || $0.view is UITextView } }

  // MARK: Tab

  private enum Stop {
    case element(MasonNode)
    case field(UIView)
  }

  /// macOS can hand a text field its keys as text only: such a Tab still moves the focus.
  func typedTab(in view: UIView) {
    let node = target(of: view)
    let event = MasonKeyboardEvent(type: "keydown", key: "Tab")
    event.code = "Tab"
    event.target = node.view
    node.mason.dispatch(event, node)
    if !event.defaultPrevented { _ = moveFocus(from: view, backwards: false) }
  }

  private func moveFocus(from view: UIView, backwards: Bool) -> Bool {
    guard let window = view.window else { return false }
    if let focused, let next = Self.nextField(in: focused, after: view, backwards: backwards), next.becomeFirstResponder() { return true }
    var stops: [(stop: Stop, tabbable: Bool)] = []
    Self.collect(Self.scope(of: window), &stops)
    let current = stops.firstIndex {
      switch $0.stop {
      case .element(let node): return node === focused
      case .field(let field): return focused == nil && field.isFirstResponder
      }
    }
    let count = stops.count
    var index = current ?? (backwards ? 0 : -1)
    for _ in 0..<count {
      index = (index + (backwards ? count - 1 : 1)) % count
      guard stops[index].tabbable else { continue }
      switch stops[index].stop {
      case .element(let node): if focus(node) { return true }
      case .field(let field): if field.becomeFirstResponder() { return true }
      }
    }
    return false
  }

  /// The elements that take focus and the text fields of core views, in document order.
  private static func collect(_ view: UIView, _ out: inout [(stop: Stop, tabbable: Bool)]) {
    if view.isHidden { return }
    if let list = view as? MasonList {
      for cell in list.list?.visibleCells.sorted(by: { ($0.frame.minY, $0.frame.minX) < ($1.frame.minY, $1.frame.minX) }) ?? [] { collect(cell, &out) }
    } else if let element = view as? MasonElement {
      collect(element.node, &out)
    } else if view is UITextField || view is UITextView {
      if view.canBecomeFirstResponder { out.append((.field(view), true)) }
    } else {
      for child in view.subviews { collect(child, &out) }
    }
  }

  private static func collect(_ node: MasonNode, _ out: inout [(stop: Stop, tabbable: Bool)]) {
    if node.view?.isHidden == true || (node.view is MasonElement && node.style.display == .None) { return }
    if canFocus(node) { out.append((.element(node), isTabbable(node))) }
    if node.view is MasonInput || node.view is MasonTextArea { return }
    let closed = node.detailsRole == 1 && !node.detailsOpen
    for child in node.children {
      if closed, child !== MasonDetails.summary(of: node) { continue }
      if let view = child.view, !(view is MasonElement) || view is MasonList { collect(view, &out) } else { collect(child, &out) }
    }
  }

  /// What Tab stays in: a presented page, else the window.
  private static func scope(of window: UIWindow) -> UIView {
    var top = window.rootViewController
    while let presented = top?.presentedViewController, !presented.isBeingDismissed { top = presented }
    return top === window.rootViewController ? window : top?.view ?? window
  }

  /// The topmost Mason root in `view`.
  private static func elementUnder(_ view: UIView) -> UIView? {
    if view.isHidden { return nil }
    if view is MasonElement { return view }
    for child in view.subviews.reversed() {
      if let found = elementUnder(child) { return found }
    }
    return nil
  }
}

/// Moves the focus with a press, without taking part in the gesture itself.
final class MasonFocusPress: UIGestureRecognizer {
  init() {
    super.init(target: nil, action: nil)
    cancelsTouchesInView = false
    delaysTouchesEnded = false
  }

  override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
    if let touch = touches.first { MasonFocus.shared.pressed(touch) }
    state = .failed
  }
}

/// The ring around a focused element: above everything in the nearest ancestor that clips or
/// scrolls, or for an inline element in the text it's drawn in.
final class MasonFocusRing {
  private let layer = CAShapeLayer()
  private weak var host: UIView?
  private var observers: [NSKeyValueObservation] = []
  private var outline: MasonOutline?

  init() {
    layer.fillColor = nil
    layer.zPosition = .greatestFiniteMagnitude
  }

  func show(_ node: MasonNode, in view: UIView, _ outline: MasonOutline? = nil) {
    self.outline = outline
    layer.lineWidth = outline?.width ?? 2
    layer.strokeColor = (outline?.color ?? .tintColor).resolvedColor(with: view.traitCollection).cgColor
    var host = view, between = [view]
    while node.view === view, host === view || !Self.clips(host), let parent = host.superview, host === view || parent is MasonElement {
      host = parent
      between.append(parent)
    }
    self.host = host
    if layer.superlayer !== host.layer { host.layer.addSublayer(layer) }
    place(node, in: view)
    let moved = { [weak self, weak node, weak view] in
      guard let node, let view else { return }
      self?.place(node, in: view)
    }
    observers = between.filter { $0 !== host || host === view }.flatMap {
      [$0.layer.observe(\.bounds) { _, _ in moved() }, $0.layer.observe(\.position) { _, _ in moved() }]
    }
  }

  static func clips(_ view: UIView) -> Bool {
    view.clipsToBounds || view.layer.masksToBounds || view.layer.mask != nil || view is UIScrollView
      || (view as? MasonUIView).map { $0._canScrollH || $0._canScrollV } == true
  }

  /// All of what can be scrolled to in `host`.
  private static func content(of host: UIView) -> CGRect {
    var size = host.bounds.size
    if let scroll = host as? UIScrollView {
      size = CGSize(width: max(size.width, scroll.contentSize.width), height: max(size.height, scroll.contentSize.height))
    } else if let range = (host as? MasonUIView)?.webScrollRange {
      size = CGSize(width: size.width + range.x, height: size.height + range.y)
    }
    return CGRect(origin: .zero, size: size)
  }

  private func place(_ node: MasonNode, in view: UIView) {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    let path = UIBezierPath()
    if node.view !== view, let text = view as? MasonText {
      let by = outline.map { $0.offset + $0.width / 2 }
      for rect in text.engine.inlineRects(of: node) {
        path.append(UIBezierPath(roundedRect: rect.insetBy(dx: -(by ?? 2), dy: -(by ?? 1)), cornerRadius: by == nil ? 3 : 0))
      }
    } else if let host {
      // Outside the box, or inside where the ancestor clips what's outside.
      let box = view.convert(view.bounds, to: host)
      let around = box.insetBy(dx: -2, dy: -2)
      let rect = host !== view && Self.clips(host) ? around.intersection(Self.content(of: host).insetBy(dx: 1, dy: 1)) : around
      path.append(UIBezierPath(roundedRect: rect.isNull ? box : rect, cornerRadius: max(3, view.layer.cornerRadius + 2)))
    }
    layer.path = path.cgPath
    CATransaction.commit()
  }

  func hide() {
    observers = []
    layer.removeFromSuperlayer()
  }
}

/// DOM `KeyboardEvent.key` and `code` names of HID key usages.
enum MasonKeys {
  static func name(of key: UIKey) -> String {
    if let name = names[Int(key.keyCode.rawValue)] { return name }
    let chord = !key.modifierFlags.isDisjoint(with: [.command, .control])
    let text = chord ? key.charactersIgnoringModifiers : key.characters
    return text.isEmpty ? "Unidentified" : text
  }

  static let codes: [Int: String] = {
    var out: [Int: String] = [:]
    for (i, c) in "ABCDEFGHIJKLMNOPQRSTUVWXYZ".enumerated() { out[4 + i] = "Key\(c)" }
    for i in 1...9 {
      out[29 + i] = "Digit\(i)"
      out[88 + i] = "Numpad\(i)"
    }
    for i in 1...12 { out[57 + i] = "F\(i)" }
    for i in 13...24 { out[91 + i] = "F\(i)" }
    let rest = [
      39: "Digit0", 40: "Enter", 41: "Escape", 42: "Backspace", 43: "Tab", 44: "Space", 45: "Minus", 46: "Equal",
      47: "BracketLeft", 48: "BracketRight", 49: "Backslash", 50: "Backslash", 51: "Semicolon", 52: "Quote", 53: "Backquote",
      54: "Comma", 55: "Period", 56: "Slash", 57: "CapsLock", 70: "PrintScreen", 71: "ScrollLock", 72: "Pause", 73: "Insert",
      74: "Home", 75: "PageUp", 76: "Delete", 77: "End", 78: "PageDown", 79: "ArrowRight", 80: "ArrowLeft", 81: "ArrowDown",
      82: "ArrowUp", 83: "NumLock", 84: "NumpadDivide", 85: "NumpadMultiply", 86: "NumpadSubtract", 87: "NumpadAdd",
      88: "NumpadEnter", 98: "Numpad0", 99: "NumpadDecimal", 100: "IntlBackslash", 101: "ContextMenu", 103: "NumpadEqual",
      224: "ControlLeft", 225: "ShiftLeft", 226: "AltLeft", 227: "MetaLeft",
      228: "ControlRight", 229: "ShiftRight", 230: "AltRight", 231: "MetaRight",
    ]
    out.merge(rest) { $1 }
    return out
  }()

  /// The keys that don't type a character.
  private static let names: [Int: String] = {
    var out: [Int: String] = [
      88: "Enter", 224: "Control", 225: "Shift", 226: "Alt", 227: "Meta", 228: "Control", 229: "Shift", 230: "Alt", 231: "Meta",
    ]
    for code in [40, 41, 42, 43, 57] + Array(58...83) + [101] + Array(104...115) { out[code] = codes[code] }
    return out
  }()
}

extension UIResponder {
  private static weak var masonFound: UIResponder?

  static var masonFirst: UIResponder? {
    masonFound = nil
    UIApplication.shared.sendAction(#selector(masonReportFirst), to: nil, from: nil, for: nil)
    return masonFound
  }

  @objc private func masonReportFirst() {
    UIResponder.masonFound = self
  }
}

extension UIView {
  fileprivate var masonNode: MasonNode? { (self as? MasonElement)?.node }

  /// `Int32.min` for an element without a `tabindex`.
  @objc public func mason_setTabIndex(_ index: Int) {
    guard let node = masonNode else { return }
    node.tabIndex = index
    if !MasonFocus.canFocus(node) { MasonFocus.shared.blur(node) }
  }

  /// The user's text size as a factor, for the element and what it holds; 0 takes the parent's.
  @objc public func mason_setTextScale(_ scale: Float) {
    masonNode?.applyTextScale(scale)
  }

  @objc public func mason_focus() -> Bool {
    masonNode.map { MasonFocus.shared.focus($0) } ?? false
  }

  @objc public func mason_blur() {
    if let node = masonNode { MasonFocus.shared.blur(node) }
  }

  @objc public func mason_isFocusVisible() -> Bool {
    MasonFocus.shared.isVisible && masonNode != nil && MasonFocus.shared.focused === masonNode
  }

  @objc public func mason_setFocusRing(_ on: Bool) {
    guard let node = masonNode else { return }
    node.drawsFocusRing = on
    MasonFocus.shared.ringChanged(node)
  }
}

// UIKit sends keys to the first responder and up through its superviews.
extension MasonUIView {
  public override var canBecomeFirstResponder: Bool { MasonFocus.shared.host === self }

  public override func resignFirstResponder() -> Bool {
    let had = isFirstResponder
    let ok = super.resignFirstResponder()
    if ok, had { MasonFocus.shared.resigned(self) }
    return ok
  }

  public override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.began(presses, in: self)
    if !rest.isEmpty { super.pressesBegan(rest, with: event) }
  }

  public override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesEnded(rest, with: event) }
  }

  public override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesCancelled(rest, with: event) }
  }
}

extension Scroll {
  public override var canBecomeFirstResponder: Bool { MasonFocus.shared.host === self }

  public override func resignFirstResponder() -> Bool {
    let had = isFirstResponder
    let ok = super.resignFirstResponder()
    if ok, had { MasonFocus.shared.resigned(self) }
    return ok
  }

  public override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.began(presses, in: self)
    if !rest.isEmpty { super.pressesBegan(rest, with: event) }
  }

  public override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesEnded(rest, with: event) }
  }

  public override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesCancelled(rest, with: event) }
  }
}

extension MasonText {
  public override var canBecomeFirstResponder: Bool { MasonFocus.shared.host === self }

  public override func resignFirstResponder() -> Bool {
    let had = isFirstResponder
    let ok = super.resignFirstResponder()
    if ok, had { MasonFocus.shared.resigned(self) }
    return ok
  }

  public override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.began(presses, in: self)
    if !rest.isEmpty { super.pressesBegan(rest, with: event) }
  }

  public override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesEnded(rest, with: event) }
  }

  public override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesCancelled(rest, with: event) }
  }
}

extension Button {
  public override var canBecomeFirstResponder: Bool { MasonFocus.shared.host === self }

  public override func resignFirstResponder() -> Bool {
    let had = isFirstResponder
    let ok = super.resignFirstResponder()
    if ok, had { MasonFocus.shared.resigned(self) }
    return ok
  }

  public override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.began(presses, in: self)
    if !rest.isEmpty { super.pressesBegan(rest, with: event) }
  }

  public override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesEnded(rest, with: event) }
  }

  public override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesCancelled(rest, with: event) }
  }
}

extension Img {
  public override var canBecomeFirstResponder: Bool { MasonFocus.shared.host === self }

  public override func resignFirstResponder() -> Bool {
    let had = isFirstResponder
    let ok = super.resignFirstResponder()
    if ok, had { MasonFocus.shared.resigned(self) }
    return ok
  }

  public override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.began(presses, in: self)
    if !rest.isEmpty { super.pressesBegan(rest, with: event) }
  }

  public override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesEnded(rest, with: event) }
  }

  public override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesCancelled(rest, with: event) }
  }
}

extension MasonInput {
  public override var canBecomeFirstResponder: Bool { MasonFocus.shared.host === self }

  public override func resignFirstResponder() -> Bool {
    let had = isFirstResponder
    let ok = super.resignFirstResponder()
    if ok, had { MasonFocus.shared.resigned(self) }
    return ok
  }

  public override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.began(presses, in: self)
    if !rest.isEmpty { super.pressesBegan(rest, with: event) }
  }

  public override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesEnded(rest, with: event) }
  }

  public override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesCancelled(rest, with: event) }
  }
}

extension MasonLi {
  public override var canBecomeFirstResponder: Bool { MasonFocus.shared.host === self }

  public override func resignFirstResponder() -> Bool {
    let had = isFirstResponder
    let ok = super.resignFirstResponder()
    if ok, had { MasonFocus.shared.resigned(self) }
    return ok
  }

  public override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.began(presses, in: self)
    if !rest.isEmpty { super.pressesBegan(rest, with: event) }
  }

  public override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesEnded(rest, with: event) }
  }

  public override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesCancelled(rest, with: event) }
  }
}

extension MasonList {
  public override var canBecomeFirstResponder: Bool { MasonFocus.shared.host === self }

  public override func resignFirstResponder() -> Bool {
    let had = isFirstResponder
    let ok = super.resignFirstResponder()
    if ok, had { MasonFocus.shared.resigned(self) }
    return ok
  }

  public override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.began(presses, in: self)
    if !rest.isEmpty { super.pressesBegan(rest, with: event) }
  }

  public override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesEnded(rest, with: event) }
  }

  public override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesCancelled(rest, with: event) }
  }
}

extension MasonTextInput {
  public override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.began(presses, in: self)
    if !rest.isEmpty { super.pressesBegan(rest, with: event) }
  }

  public override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesEnded(rest, with: event) }
  }

  public override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesCancelled(rest, with: event) }
  }
}

extension MasonPasswordInput {
  override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.began(presses, in: self)
    if !rest.isEmpty { super.pressesBegan(rest, with: event) }
  }

  override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesEnded(rest, with: event) }
  }

  override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesCancelled(rest, with: event) }
  }
}
#endif
