//
//  TextSelection+UIKit.swift
//  Mason
//

#if canImport(UIKit)
import UIKit

extension MasonTextSelection {
  private static let handles = MasonSelectionHandles()
  private static let menu = MasonSelectionMenu()
  private static let windows = NSHashTable<UIWindow>.weakObjects()

  static var showsHandles: Bool { handles.superview != nil }

  static func watch() {
    NotificationCenter.default.addObserver(forName: UIWindow.didBecomeVisibleNotification, object: nil, queue: .main) { note in
      if let window = note.object as? UIWindow { follow(window) }
    }
    for case let scene as UIWindowScene in UIApplication.shared.connectedScenes { scene.windows.forEach(follow) }
#if targetEnvironment(macCatalyst)
    MasonHover.shared.start()
#endif
  }

  private static func follow(_ window: UIWindow) {
    guard !windows.contains(window) else { return }
    windows.add(window)
    window.addGestureRecognizer(MasonSelectionPress())
  }

  static func placeHandles() {
    if showsHandles { handles.place() }
  }

  static func hideControls() {
    handles.removeFromSuperview()
    menu.hide()
  }

  static func showHandles() {
    guard let window = selected.first?.window else { return }
    if handles.superview !== window { window.addSubview(handles) }
    handles.frame = window.bounds
    handles.place()
    startTicking()
  }

  static func hideMenu() { menu.hide() }

  static func showMenu() {
    if let host = selected.first { menu.show(in: outermost(host)) }
  }

  /// UIKit opens the menu itself for a right click on a page that has one.
  static func shown(_ view: UIView) {
    if #available(iOS 16.0, *), UIDevice.current.userInterfaceIdiom != .phone { menu.attach(to: outermost(view)) }
  }

  static var menuWasShown: Bool { menu.wasShown }

  /// Which handle a point of the window grips, and how far that is from the middle of its line.
  static func grip(_ point: CGPoint) -> (end: Bool, by: CGPoint)? {
    showsHandles ? handles.grip(point) : nil
  }

  /// Where the caret at an end of the selection is, in the window; nil when scrolled out of sight.
  static func caret(end: Bool) -> CGRect? {
    guard let host = end ? selected.last : selected.first, host.window != nil else { return nil }
    let boxes = boxes(in: host)
    guard let box = end ? boxes.last : boxes.first else { return nil }
    let caret = CGRect(x: end ? box.maxX : box.minX, y: box.minY, width: 0, height: box.height)
    var view: UIView = host
    while let parent = view.superview {
      if MasonFocusRing.clips(parent), !parent.convert(parent.bounds, to: host).insetBy(dx: -1, dy: -1).contains(CGPoint(x: caret.minX, y: caret.midY)) { return nil }
      view = parent
    }
    return host.convert(caret, to: nil)
  }

  static func copyToPasteboard() -> Bool {
    let text = text
    if !text.isEmpty { UIPasteboard.general.string = text }
    return !text.isEmpty
  }

  /// Cmd or Ctrl with C or A where no field has the focus.
  static func keyDown(_ code: UIKeyboardHIDUsage, in view: UIView) -> Bool {
    guard used else { return false }
    switch code {
    case .keyboardC: return copyToPasteboard()
    case .keyboardA:
      select(outermost(view))
      return !isEmpty
    default: return false
    }
  }
}

/// Selects text with a held finger or a dragged mouse, and moves the handles.
final class MasonSelectionPress: UIGestureRecognizer {
  private static let hold: TimeInterval = 0.5
  private static let edge: CGFloat = 40

  private var timer: Timer?
  private var tracked: UITouch?
  private var start = CGPoint.zero
  private var grip = CGPoint.zero
  private var loupe: AnyObject?
  private(set) var isMouse = false
  private var isSelecting = false

  init() {
    super.init(target: nil, action: nil)
    delaysTouchesEnded = false
  }

  override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
    guard MasonTextSelection.used, tracked == nil, let touch = touches.first else {
      if state == .possible { state = .failed }
      return
    }
#if targetEnvironment(macCatalyst)
    isMouse = true
#else
    isMouse = touch.type == .indirectPointer
#endif
    tracked = touch
    start = touch.location(in: nil)
    grip = .zero
    if event.buttonMask.contains(.secondary) {
      state = .failed
    } else if isMouse {
      mouseDown(touch, event)
    } else if let hit = touch.view, let held = MasonTextSelection.grip(start) {
      grip = held.by
      MasonTextSelection.resume(in: MasonTextSelection.outermost(MasonTextSelection.selected.first ?? hit), movingEnd: held.end, edge: Self.edge)
      MasonTextSelection.hideMenu()
      startLoupe()
      isSelecting = true
      state = .began
    } else if let hit = touch.view, let target = Self.target(touch) {
      timer = Timer.scheduledTimer(withTimeInterval: Self.hold, repeats: false) { [weak self] _ in self?.held(hit, target) }
    }
  }

  /// The element pressed, when its text can be selected; a native view in it has its own gestures.
  private static func target(_ touch: UITouch) -> MasonNode? {
    guard let hit = touch.view, MasonViewKind.isElement(hit),
          let node = MasonPointerDispatch.target(hitView: hit, point: touch.location(in: hit), anonymous: true),
          MasonTextSelection.isSelectable(node) else { return nil }
    return node
  }

  private static func isInPage(_ view: UIView) -> Bool {
    if MasonViewKind.isElement(MasonTextSelection.outermost(view)) { return true }
    var current = view.next
    while let responder = current {
      if responder is UIViewController { return true }
      current = responder.next
    }
    return false
  }

  private func mouseDown(_ touch: UITouch, _ event: UIEvent) {
    guard let hit = touch.view, let target = Self.target(touch) else {
      MasonTextSelection.clear()
      state = .failed
      return
    }
    let root = MasonTextSelection.outermost(hit)
    if event.modifierFlags.contains(.shift), MasonTextSelection.hasBase {
      MasonTextSelection.resume(in: root, at: start)
      return
    }
    let units: [MasonTextSelection.Unit] = [.char, .word, .block]
    if !MasonTextSelection.begin(in: root, target: target, at: start, units[(max(touch.tapCount, 1) - 1) % 3]) { state = .failed }
  }

  func held(_ hit: UIView, _ target: MasonNode) {
    timer?.invalidate()
    timer = nil
    guard state == .possible, hit.window != nil,
          MasonTextSelection.begin(in: MasonTextSelection.outermost(hit), target: target, at: start, .word, within: 12, edge: Self.edge) else {
      if state == .possible { state = .failed }
      return
    }
    #if !os(visionOS)
    UISelectionFeedbackGenerator().selectionChanged()
    #endif
    MasonTextSelection.showHandles()
    startLoupe()
    isSelecting = true
    state = .began
  }

  override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) {
    guard let tracked, touches.contains(tracked) else { return }
    let at = tracked.location(in: nil)
    if isSelecting {
      state = .changed
    } else {
      guard hypot(at.x - start.x, at.y - start.y) > (isMouse ? 3 : 10) else { return }
      guard isMouse else {
        state = .failed
        return
      }
      isSelecting = true
      state = .began
    }
    MasonTextSelection.extend(to: CGPoint(x: at.x + grip.x, y: at.y + grip.y))
    moveLoupe(at)
  }

  override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) {
    guard let tracked, touches.contains(tracked) else { return }
    if isSelecting {
      if !isMouse { MasonTextSelection.showMenu() }
      state = .ended
      return
    }
    // The menu is in the window too: only a tap on a page counts.
    if !isMouse, MasonTextSelection.hasBase, let hit = tracked.view, Self.isInPage(hit) {
      if MasonTextSelection.contains(start), !MasonTextSelection.menuWasShown {
        MasonTextSelection.showMenu()
      } else {
        MasonTextSelection.clear()
      }
    }
    state = .failed
  }

  override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) {
    state = isSelecting ? .cancelled : .failed
  }

  override func reset() {
    timer?.invalidate()
    timer = nil
    tracked = nil
    isSelecting = false
    MasonTextSelection.endDrag()
    endLoupe()
    super.reset()
  }

  // A tap still ends a selection when something else handles it too.
  override func canBePrevented(by other: UIGestureRecognizer) -> Bool {
    other is UIPanGestureRecognizer || other is UIPinchGestureRecognizer || other is UILongPressGestureRecognizer
  }

  // MARK: Loupe

  private func startLoupe() {
    #if !os(visionOS)
    guard #available(iOS 17.0, *), !isMouse, let window = view else { return }
    loupe = UITextLoupeSession.begin(at: start, fromSelectionWidgetView: nil, in: window)
    #endif
  }

  private func moveLoupe(_ point: CGPoint) {
    #if !os(visionOS)
    guard #available(iOS 17.0, *), let loupe = loupe as? UITextLoupeSession else { return }
    loupe.move(to: point, withCaretRect: .null, trackingCaret: false)
    #endif
  }

  private func endLoupe() {
    #if !os(visionOS)
    if #available(iOS 17.0, *) { (loupe as? UITextLoupeSession)?.invalidate() }
    loupe = nil
    #endif
  }
}

/// The two handles, above everything in the window.
final class MasonSelectionHandles: UIView {
  private static let knob: CGFloat = 5
  private let marks = [CAShapeLayer(), CAShapeLayer()]
  private var carets: [CGRect?] = [nil, nil]

  init() {
    super.init(frame: .zero)
    isUserInteractionEnabled = false
    autoresizingMask = [.flexibleWidth, .flexibleHeight]
    marks.forEach(layer.addSublayer)
  }

  required init?(coder: NSCoder) { nil }

  override var canBecomeFirstResponder: Bool { true }

  func place() {
    let now = [MasonTextSelection.caret(end: false), MasonTextSelection.caret(end: true)]
    guard now != carets || marks[0].fillColor != tintColor.cgColor else { return }
    carets = now
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    for (i, mark) in marks.enumerated() {
      mark.isHidden = now[i] == nil
      mark.fillColor = tintColor.cgColor
      guard let caret = now[i] else { continue }
      let path = CGMutablePath()
      path.addRect(CGRect(x: caret.minX - 1, y: caret.minY, width: 2, height: caret.height))
      let y = i == 0 ? caret.minY - Self.knob : caret.maxY + Self.knob
      path.addEllipse(in: CGRect(x: caret.minX - Self.knob, y: y - Self.knob, width: Self.knob * 2, height: Self.knob * 2))
      mark.path = path
    }
    CATransaction.commit()
  }

  func grip(_ point: CGPoint) -> (end: Bool, by: CGPoint)? {
    let near = (0...1).compactMap { i -> (end: Bool, away: CGFloat, by: CGPoint)? in
      guard let caret = carets[i] else { return nil }
      let around = caret.insetBy(dx: -16, dy: 0)
      let touchable = CGRect(x: around.minX, y: i == 0 ? around.minY - 22 : around.minY, width: around.width, height: around.height + 22)
      guard touchable.contains(point) else { return nil }
      let knob = i == 0 ? caret.minY - Self.knob : caret.maxY + Self.knob
      return (i == 1, hypot(point.x - caret.minX, point.y - knob), CGPoint(x: caret.minX - point.x, y: caret.midY - point.y))
    }
    return near.min { $0.away < $1.away }.map { ($0.end, $0.by) }
  }

  // Before iOS 16 the menu asks the first responder what it can do.
  override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
    action == #selector(copy(_:)) || action == #selector(selectAll(_:))
  }

  override func copy(_ sender: Any?) { MasonSelectionMenu.copySelected() }

  override func selectAll(_ sender: Any?) { MasonSelectionMenu.selectAll() }
}

/// The Copy and Select All menu.
final class MasonSelectionMenu: NSObject {
  private var interactions = NSHashTable<AnyObject>.weakObjects()
  private var isShown = false
  private var hidden: CFTimeInterval = 0

  /// Whether the press going on now put the menu away.
  var wasShown: Bool { isShown || CACurrentMediaTime() - hidden < 0.4 }

  /// UIKit lays the menu out wrong for a window, so it hangs from a view in it.
  @available(iOS 16.0, *)
  @discardableResult
  func attach(to view: UIView) -> UIEditMenuInteraction {
    if let known = view.interactions.lazy.compactMap({ $0 as? UIEditMenuInteraction }).first(where: { $0.delegate === self }) { return known }
    let interaction = UIEditMenuInteraction(delegate: self)
    view.addInteraction(interaction)
    interactions.add(interaction)
    return interaction
  }

  func show(in view: UIView) {
    guard let window = view.window, let box = Self.box(in: window) else { return }
    if #available(iOS 16.0, *) {
      let at = view.convert(CGPoint(x: box.midX, y: box.minY), from: nil)
      let menu = UIEditMenuConfiguration(identifier: nil, sourcePoint: at)
      menu.preferredArrowDirection = .down
      attach(to: view).presentEditMenu(with: menu)
      return
    }
#if !targetEnvironment(macCatalyst)
    if let handles = window.subviews.last(where: { $0 is MasonSelectionHandles }), handles.becomeFirstResponder() {
      UIMenuController.shared.showMenu(from: window, rect: box)
    }
#endif
  }

  func hide() {
    if #available(iOS 16.0, *) {
      if isShown { interactions.allObjects.forEach { ($0 as? UIEditMenuInteraction)?.dismissMenu() } }
      return
    }
#if !targetEnvironment(macCatalyst)
    if UIMenuController.shared.isMenuVisible { UIMenuController.shared.hideMenu() }
#endif
  }

  /// What the menu keeps clear of: the selection and its handles, as far as they are in sight.
  private static func box(in window: UIWindow) -> CGRect? {
    let boxes = MasonTextSelection.selected.flatMap { MasonGeometry.inWindow(MasonTextSelection.boxes(in: $0), of: $0) }
    guard !boxes.isEmpty else { return nil }
    let all = boxes.reduce(CGRect.null) { $0.union($1) }.insetBy(dx: 0, dy: -12)
    let shown = all.intersection(window.bounds.inset(by: window.safeAreaInsets))
    return shown.isEmpty ? CGRect(x: window.bounds.midX, y: window.bounds.midY, width: 1, height: 1) : shown
  }

  static func copySelected() {
    _ = MasonTextSelection.copyToPasteboard()
    if MasonTextSelection.showsHandles { MasonTextSelection.clear() }
  }

  static func selectAll(in view: UIView? = nil) {
    guard let from = view ?? MasonTextSelection.selected.first else { return }
    let touch = MasonTextSelection.showsHandles
    MasonTextSelection.select(MasonTextSelection.outermost(from))
    guard touch else { return }
    MasonTextSelection.showHandles()
    DispatchQueue.main.async { MasonTextSelection.showMenu() }
  }
}

@available(iOS 16.0, *)
extension MasonSelectionMenu: UIEditMenuInteractionDelegate {
  func editMenuInteraction(_ interaction: UIEditMenuInteraction, menuFor configuration: UIEditMenuConfiguration, suggestedActions: [UIMenuElement]) -> UIMenu? {
    var pressed: UIView?
    // A right click brings the menu up wherever it is.
    if !MasonTextSelection.showsHandles {
      guard let view = interaction.view, let hit = view.hitTest(configuration.sourcePoint, with: nil), MasonViewKind.isElement(hit),
            let node = MasonPointerDispatch.target(hitView: hit, point: view.convert(configuration.sourcePoint, to: hit), anonymous: true),
            MasonTextSelection.isSelectable(node) else { return UIMenu(children: []) }
      pressed = hit
    }
    func title(_ key: String) -> String { Bundle(for: UIApplication.self).localizedString(forKey: key, value: key, table: nil) }
    var items: [UIAction] = []
    if !MasonTextSelection.isEmpty { items.append(UIAction(title: title("Copy")) { _ in Self.copySelected() }) }
    items.append(UIAction(title: title("Select All")) { _ in Self.selectAll(in: pressed) })
    return UIMenu(children: items)
  }

  func editMenuInteraction(_ interaction: UIEditMenuInteraction, targetRectFor configuration: UIEditMenuConfiguration) -> CGRect {
    guard MasonTextSelection.showsHandles, let view = interaction.view, let window = view.window, let box = Self.box(in: window) else {
      // UIKit divides by its size.
      return CGRect(origin: configuration.sourcePoint, size: CGSize(width: 1, height: 1))
    }
    return view.convert(box, from: nil)
  }

  func editMenuInteraction(_ interaction: UIEditMenuInteraction, willPresentMenuFor configuration: UIEditMenuConfiguration, animator: UIEditMenuInteractionAnimating) {
    isShown = true
  }

  func editMenuInteraction(_ interaction: UIEditMenuInteraction, willDismissMenuFor configuration: UIEditMenuConfiguration, animator: UIEditMenuInteractionAnimating) {
    isShown = false
    hidden = CACurrentMediaTime()
  }
}
#endif
