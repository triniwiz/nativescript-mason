//
//  TextSelection+AppKit.swift
//  Mason
//

#if !canImport(UIKit)
import AppKit

extension MasonTextSelection {
  private static var press: CGPoint?
  private static var showsBeam = false

  static var showsHandles: Bool { false }
  static func placeHandles() {}
  static func hideControls() {}
  static func shown(_ view: NSView) { view.window?.acceptsMouseMovedEvents = true }

  static func watch() {
    NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .leftMouseDragged, .leftMouseUp, .rightMouseDown, .mouseMoved, .keyDown]) { event in
      observe(event) ? nil : event
    }
  }

  /// Every event before its view sees it; true when it was used up.
  static func observe(_ event: NSEvent) -> Bool {
    switch event.type {
    case .leftMouseDown: mouseDown(event)
    case .leftMouseDragged:
      let at = event.locationInWindow
      if dragging, let from = press, !isEmpty || hypot(at.x - from.x, at.y - from.y) > 3 { extend(to: at) }
    case .leftMouseUp:
      press = nil
      endDrag()
    case .rightMouseDown: return showMenu(event)
    case .mouseMoved: showBeam(event)
    case .keyDown: return keyDown(event)
    default: break
    }
    return false
  }

  private static func target(_ event: NSEvent) -> (hit: NSView, node: MasonNode)? {
    guard let content = event.window?.contentView else { return nil }
    let at = event.locationInWindow
    guard let hit = content.hitTest(content.superview?.convert(at, from: nil) ?? at), MasonViewKind.isElement(hit),
          let node = MasonPointerDispatch.target(hitView: hit, point: hit.convert(at, from: nil), anonymous: true), isSelectable(node) else { return nil }
    return (hit, node)
  }

  private static func mouseDown(_ event: NSEvent) {
    let at = event.locationInWindow
    guard let (hit, node) = target(event) else { return clear() }
    press = at
    if event.modifierFlags.contains(.shift), hasBase { return resume(in: outermost(hit), at: at) }
    let units: [Unit] = [.char, .word, .block]
    _ = begin(in: outermost(hit), target: node, at: at, units[(max(event.clickCount, 1) - 1) % 3])
  }

  private static func showBeam(_ event: NSEvent) {
    let on = target(event).map { MasonGeometry.host(of: $0.node.view ?? $0.hit) is MasonText } ?? false
    if on { NSCursor.iBeam.set() } else if showsBeam { NSCursor.arrow.set() }
    showsBeam = on
  }

  @objc static func copySelection() {
    let text = text
    guard !text.isEmpty else { return }
    NSPasteboard.general.clearContents()
    NSPasteboard.general.setString(text, forType: .string)
  }

  @objc static func selectAllAround(_ item: NSMenuItem) {
    if let view = item.representedObject as? NSView { select(outermost(view)) }
  }

  private static func showMenu(_ event: NSEvent) -> Bool {
    guard let (hit, _) = target(event) else { return false }
    func item(_ title: String, _ action: Selector) -> NSMenuItem {
      let title = Bundle(for: NSApplication.self).localizedString(forKey: title, value: title, table: "MenuCommands")
      let item = NSMenuItem(title: title, action: action, keyEquivalent: "")
      item.target = MasonTextSelection.self
      item.representedObject = hit
      return item
    }
    let menu = NSMenu()
    if !isEmpty { menu.addItem(item("Copy", #selector(copySelection))) }
    menu.addItem(item("Select All", #selector(selectAllAround)))
    NSMenu.popUpContextMenu(menu, with: event, for: hit)
    return true
  }

  private static func keyDown(_ event: NSEvent) -> Bool {
    guard event.modifierFlags.intersection([.command, .control, .option, .shift]) == .command,
          let window = event.window, !(window.firstResponder is NSText) else { return false }
    switch event.charactersIgnoringModifiers {
    case "c" where !isEmpty: copySelection()
    case "a":
      guard let from = selected.first ?? firstElement(in: window.contentView) else { return false }
      select(outermost(from))
      return !isEmpty
    default: return false
    }
    return true
  }

  private static func firstElement(in view: NSView?) -> NSView? {
    guard let view, !view.isHidden else { return nil }
    if MasonViewKind.isElement(view) { return view }
    return view.subviews.lazy.compactMap(firstElement).first
  }
}
#endif
