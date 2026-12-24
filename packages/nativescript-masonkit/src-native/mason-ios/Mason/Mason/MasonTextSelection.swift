//
//  MasonTextSelection.swift
//  Mason
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// CSS `user-select` values for `MasonNode.userSelect`.
public enum MasonUserSelect {
  public static let auto = 0
  public static let none = 1
  public static let text = 2
  public static let all = 3
}

/// The app's selected text. There is one selection at a time, as in a document.
@objc(MasonTextSelection)
@objcMembers
public final class MasonTextSelection: NSObject {
  enum Unit { case char, word, block }

  struct Mark {
    let host: MasonText
    let at: Int
  }

  typealias Span = (start: Mark, end: Mark)

  private struct Order: Comparable {
    let host: Int
    let at: Int

    static func < (a: Order, b: Order) -> Bool { (a.host, a.at) < (b.host, b.at) }
  }

  static private(set) var used = false
  static private(set) var selected: [MasonText] = []
  /// What the press selected; dragging extends from it.
  static private var base: Span?
  static private var unit = Unit.char
  /// The texts a drag can reach, in document order.
  static private var reach: [MasonText] = []
  static private(set) var dragging = false
  /// Points past a scroll container's edge that a drag scrolls it from, inwards.
  static private var edge: CGFloat = 0
  static private var pointer = CGPoint.zero
  static private var notifying: MasonNode?
  static private var link: CADisplayLink?

  static var isEmpty: Bool { selected.isEmpty }
  static var hasBase: Bool { base != nil }

  static func userSelectChanged(_ node: MasonNode) {
    if !used {
      used = true
      watch()
    }
    if let view = node.view, view.window != nil { shown(view) }
    if selected.contains(where: { segments($0).isEmpty }) { clear() }
  }

  // MARK: What can be selected

  /// `auto` takes the parent's value; nothing is selectable until an ancestor says so.
  private static func usedValue(_ node: MasonNode) -> Int {
    var current: MasonNode? = node
    while let n = current {
      if isControl(n.view) { return MasonUserSelect.none }
      if n.userSelect != MasonUserSelect.auto { return n.userSelect }
      current = above(n)
    }
    return MasonUserSelect.none
  }

  private static func above(_ node: MasonNode) -> MasonNode? {
    if let parent = node.parent ?? node.layoutParent { return parent }
    var view = node.view?.superview
    while let v = view, !MasonViewKind.isElement(v) { view = v.superview }
    return MasonViewKind.element(view)?.node
  }

  private static func isControl(_ view: AnyObject?) -> Bool {
    view is Button || view is MasonInput || view is MasonTextArea
  }

  static func isSelectable(_ node: MasonNode) -> Bool {
    used && usedValue(node) != MasonUserSelect.none
  }

  /// The parts of a paragraph that can be selected; nested elements have a `user-select` of their own.
  private static func segments(_ host: MasonText) -> [NSRange] {
    let text = host.engine.selectableText
    let whole = isSelectable(host.node)
    var out: [NSRange] = []
    text.enumerateAttribute(TextEngine.inlineNodeKey, in: NSRange(location: 0, length: text.length)) { value, range, _ in
      guard (value as? InlineNodeRef)?.node.map(isSelectable) ?? whole else { return }
      if let last = out.last, last.upperBound == range.location {
        out[out.count - 1].length += range.length
      } else {
        out.append(range)
      }
    }
    return out
  }

  /// The selectable texts under a view, in document order.
  private static func collect(_ view: UIView, _ out: inout [MasonText]) {
    if view.isHidden || isControl(view) { return }
    if let text = view as? MasonText, !text.node.itemizesChildren, !text.engine.isDrawnByParent, !segments(text).isEmpty {
      out.append(text)
    }
    for child in view.subviews { collect(child, &out) }
  }

  private static func texts(in view: UIView) -> [MasonText] {
    var out: [MasonText] = []
    collect(view, &out)
    return out
  }

  /// The Mason view a selection from `view` can spread over.
  static func outermost(_ view: UIView) -> UIView {
    var top = view
    var current = view.superview
    while let v = current {
      if MasonViewKind.isElement(v) { top = v }
      current = v.superview
    }
    return top
  }

  // MARK: Positions

  /// The caret position nearest a point of the window, if its text is no further than `limit`.
  private static func locate(_ point: CGPoint, within limit: CGFloat = .infinity) -> Mark? {
    func away(_ at: CGFloat, _ from: CGFloat, _ to: CGFloat) -> CGFloat { max(from - at, at - to, 0) }
    var best: (host: MasonText, dy: CGFloat, dx: CGFloat)?
    for host in reach {
      let box = host.convert(host.bounds, to: nil)
      let dy = away(point.y, box.minY, box.maxY), dx = away(point.x, box.minX, box.maxX)
      if let b = best, (b.dy, b.dx) <= (dy, dx) { continue }
      best = (host, dy, dx)
    }
    guard let (host, dy, dx) = best, max(dy, dx) <= limit else { return nil }
    host.displayTextIfNeeded()
    return Mark(host: host, at: host.engine.offset(at: host.convert(point, from: nil)))
  }

  private static func whole(_ texts: [MasonText]) -> Span? {
    guard let first = texts.first, let last = texts.last else { return nil }
    return (Mark(host: first, at: 0), Mark(host: last, at: last.engine.selectableText.length))
  }

  /// Everything in the outermost `user-select: all` element around a position.
  private static func allAround(_ mark: Mark) -> Span? {
    var found: MasonNode?
    var current: MasonNode? = mark.host.engine.node(at: mark.at) ?? mark.host.node
    while let n = current {
      if n.userSelect == MasonUserSelect.all { found = n } else if n.userSelect != MasonUserSelect.auto { break }
      current = above(n)
    }
    guard let node = found else { return nil }
    if node !== mark.host.node, let range = mark.host.engine.range(of: node) { return span(mark.host, range) }
    return node.view.flatMap { whole(texts(in: $0)) }
  }

  private static func span(_ host: MasonText, _ range: NSRange) -> Span {
    (Mark(host: host, at: range.location), Mark(host: host, at: range.upperBound))
  }

  private static func around(_ mark: Mark, _ unit: Unit) -> Span {
    if let all = allAround(mark) { return all }
    let text = mark.host.engine.selectableText.string as NSString
    switch unit {
    case .char: return (mark, mark)
    case .word: return span(mark.host, word(in: text, at: mark.at))
    case .block: return span(mark.host, NSRange(location: 0, length: text.length))
    }
  }

  /// The word at a caret, or the one that ends there.
  static func word(in text: NSString, at: Int) -> NSRange {
    guard text.length > 0 else { return NSRange(location: 0, length: 0) }
    let words = CFStringTokenizerCreate(nil, text, CFRange(location: 0, length: text.length), kCFStringTokenizerUnitWordBoundary, nil)
    func token(_ index: Int) -> NSRange {
      CFStringTokenizerGoToTokenAtIndex(words, index)
      let range = CFStringTokenizerGetCurrentTokenRange(words)
      return range.location == kCFNotFound ? NSRange(location: index, length: 1) : NSRange(location: range.location, length: range.length)
    }
    func isWord(_ range: NSRange) -> Bool {
      text.rangeOfCharacter(from: .alphanumerics, options: [], range: range).location != NSNotFound
    }
    let here = token(min(at, text.length - 1))
    if here.location == at, at > 0, !isWord(here) {
      let before = token(at - 1)
      if isWord(before) { return before }
    }
    return here
  }

  private static func order(_ mark: Mark) -> Order {
    Order(host: reach.firstIndex { $0 === mark.host } ?? -1, at: mark.at)
  }

  // MARK: Selecting

  private static func set(_ from: Mark, _ to: Mark) {
    guard let first = reach.firstIndex(where: { $0 === from.host }), let last = reach.firstIndex(where: { $0 === to.host }),
          first <= last else { return }
    let old = selected
    var now: [MasonText] = []
    var changed = false
    for i in first...last {
      let host = reach[i]
      let start = i == first ? from.at : 0
      let end = i == last ? to.at : host.engine.selectableText.length
      guard start < end else { continue }
      changed = host.setSelected(NSRange(location: start, length: end - start)) || changed
      now.append(host)
    }
    for host in old where !now.contains(where: { $0 === host }) { changed = host.setSelected(NSRange()) || changed }
    selected = now
    if changed { notify(from.host.node) }
  }

  /// One selectionchange for a turn's changes, where the selection starts.
  private static func notify(_ node: MasonNode) {
    let queued = notifying != nil
    notifying = node
    if queued { return }
    DispatchQueue.main.async {
      guard let node = notifying else { return }
      notifying = nil
      raise("selectionchange", node, cancelable: false)
    }
  }

  @discardableResult
  private static func raise(_ type: String, _ node: MasonNode, cancelable: Bool) -> MasonEvent {
    let event = MasonEvent(type: type, bubbles: true, cancelable: cancelable)
    event.target = node.view
    node.mason.dispatch(event, node)
    return event
  }

  public static func clear() {
    let had = selected
    let from = base?.start.host
    base = nil
    selected = []
    endDrag()
    hideControls()
    for host in had { host.setSelected(NSRange()) }
    if !had.isEmpty, let from { notify(from.node) }
  }

  static func removed(_ host: MasonText) {
    guard used else { return }
    if base?.start.host === host || base?.end.host === host || selected.contains(where: { $0 === host }) { clear() }
  }

  /// Selects everything selectable in an element; nil drops the selection.
  public static func select(_ view: UIView?) {
    clear()
    guard let view else { return }
    MasonViewKind.element(view)?.flushPendingLayout()
    let host = MasonGeometry.host(of: view)
    let all: Span?
    if host === view {
      reach = texts(in: view)
      all = whole(reach)
    } else {
      guard let text = host as? MasonText, let node = MasonViewKind.element(view)?.node else { return }
      reach = [text]
      all = text.engine.range(of: node).map { span(text, $0) }
    }
    guard let all, !segments(all.start.host).isEmpty else { return }
    base = all
    set(all.start, all.end)
  }

  static func parts(_ host: MasonText) -> [NSRange] {
    segments(host).compactMap { NSIntersectionRange($0, host.selectedRange) }.filter { $0.length > 0 }
  }

  public static var text: String {
    selected.map { host in
      let text = host.engine.selectableText.string as NSString
      return parts(host).map { text.substring(with: $0) }.joined().replacingOccurrences(of: "\u{FFFC}", with: "")
    }.joined(separator: "\n")
  }

  static func boxes(in host: MasonText) -> [CGRect] {
    host.displayTextIfNeeded()
    return parts(host).flatMap { host.engine.rects(of: $0) }
  }

  /// x, y, width and height of each box of the selection in the window, space separated.
  public static var rects: String {
    MasonGeometry.join(selected.flatMap { host in
      MasonGeometry.inWindow(boxes(in: host), of: host).flatMap { [$0.minX, $0.minY, $0.width, $0.height] }
    })
  }

  /// Whether a point of the window is on selected text.
  static func contains(_ point: CGPoint) -> Bool {
    selected.contains { host in
      let at = host.convert(point, from: nil)
      return boxes(in: host).contains { $0.contains(at) }
    }
  }

  // MARK: Dragging

  /// Starts a selection at a point of the window, unless a selectstart listener cancels it.
  static func begin(in root: UIView, target: MasonNode, at point: CGPoint, _ by: Unit, within limit: CGFloat = .infinity, edge inset: CGFloat = 0) -> Bool {
    clear()
    reach = texts(in: root)
    guard let mark = locate(point, within: limit) else { return false }
    if raise("selectstart", target, cancelable: true).defaultPrevented { return false }
    let span = around(mark, by)
    unit = by
    base = span
    startDrag(point, edge: inset)
    set(span.start, span.end)
    return true
  }

  /// Goes on from where the selection started.
  static func resume(in root: UIView, at point: CGPoint) {
    reach = texts(in: root)
    startDrag(point, edge: 0)
    extend(to: point)
  }

  /// Goes on from the end of the selection a handle was not picked up at.
  static func resume(in root: UIView, movingEnd: Bool, edge inset: CGFloat) {
    guard let first = selected.first, let last = selected.last else { return }
    let start = Mark(host: first, at: first.selectedRange.location)
    let end = Mark(host: last, at: last.selectedRange.upperBound)
    reach = texts(in: root)
    base = movingEnd ? (start, start) : (end, end)
    unit = .char
    startDrag(nil, edge: inset)
  }

  private static func startDrag(_ point: CGPoint?, edge inset: CGFloat) {
    dragging = true
    edge = inset
    pointer = point ?? CGPoint(x: CGFloat.nan, y: CGFloat.nan)
    startTicking()
  }

  static func extend(to point: CGPoint) {
    pointer = point
    guard dragging, let base, let mark = locate(point) else { return }
    let to = around(mark, unit)
    let start = order(to.start) < order(base.start) ? to.start : base.start
    let end = order(to.end) > order(base.end) ? to.end : base.end
    // A handle never empties the selection.
    if showsHandles, order(start) == order(end) { return }
    set(start, end)
  }

  static func endDrag() {
    dragging = false
    reach = []
  }

  // MARK: Every frame, while dragging or showing handles

  static func startTicking() {
    if link == nil { link = masonDisplayLink(MasonTextSelection.shared, #selector(tick)) }
  }

  private static let shared = MasonTextSelection()

  @objc private func tick() {
    if Self.dragging { Self.scrollAtEdge() }
    Self.placeHandles()
    if !Self.dragging, !Self.showsHandles {
      Self.link?.invalidate()
      Self.link = nil
    }
  }

  private static func scrollAtEdge() {
    guard let host = base?.start.host, !pointer.x.isNaN else { return }
    var view: UIView? = host.superview
    while let current = view {
      if let scroller = current as? MasonUIView, scroller._canScrollH || scroller._canScrollV {
        let at = scroller.convert(pointer, from: nil)
        let box = scroller.bounds
        func past(_ at: CGFloat, _ from: CGFloat, _ to: CGFloat) -> CGFloat {
          let inset = min(edge, (to - from) / 4)
          return min(at - from - inset, 0) + max(at - to + inset, 0)
        }
        let by = CGPoint(x: past(at.x, box.minX, box.maxX) * 0.2, y: past(at.y, box.minY, box.maxY) * 0.2)
        let from = scroller.contentOffset
        let to = scroller._clampScrollOffset(CGPoint(x: from.x + by.x, y: from.y + by.y))
        guard to != from else { return }
        scroller._setScrollOrigin(to)
        extend(to: pointer)
        return
      }
      view = current.superview
    }
  }
}

extension TextEngine {
  internal var selectableText: NSAttributedString { buildAttributedString(forMeasurement: false) }

  /// The innermost element whose text is at a caret position.
  internal func node(at offset: Int) -> MasonNode? {
    let text = selectableText
    guard text.length > 0 else { return nil }
    let here = min(offset, text.length - 1)
    return (text.attribute(TextEngine.inlineNodeKey, at: here, effectiveRange: nil) as? InlineNodeRef)?.node
  }

  /// Where the text of an element drawn in this one is.
  internal func range(of node: MasonNode) -> NSRange? {
    let text = selectableText
    var out: NSRange?
    text.enumerateAttribute(TextEngine.inlineNodeKey, in: NSRange(location: 0, length: text.length)) { value, range, _ in
      guard TextEngine.isInside((value as? InlineNodeRef)?.node, node) else { return }
      out = out.map { NSUnionRange($0, range) } ?? range
    }
    return out
  }

  /// The caret position nearest a point of the view, where the last draw put the text.
  internal func offset(at point: CGPoint) -> Int {
    let p = point.applying(drawnTransform.inverted())
    var best: (line: DrawnLine, away: CGFloat)?
    for line in drawnLines {
      var ascent: CGFloat = 0
      var descent: CGFloat = 0
      _ = CTLineGetTypographicBounds(line.line, &ascent, &descent, nil)
      let away = max(line.origin.y - descent - p.y, p.y - line.origin.y - ascent, 0)
      if away < best?.away ?? .greatestFiniteMagnitude { best = (line, away) }
    }
    guard let line = best?.line else { return 0 }
    let text = selectableText.string as NSString
    let range = CTLineGetStringRange(line.line)
    let start = range.location + line.start
    var end = min(start + range.length, text.length)
    if end > start, let last = UnicodeScalar(text.character(at: end - 1)), CharacterSet.newlines.contains(last) { end -= 1 }
    let index = CTLineGetStringIndexForPosition(line.line, CGPoint(x: p.x - line.origin.x, y: 0))
    if index == kCFNotFound { return p.x < line.origin.x ? start : end }
    return max(start, min(index + line.start, end))
  }

  /// The boxes of a part of the text, one or more for each line, in the view.
  internal func rects(of range: NSRange) -> [CGRect] {
    drawnLines.indices.flatMap { lineRects($0, range) }.map { $0.applying(drawnTransform) }
  }

  /// The boxes of a part of the text on a drawn line, in CoreText's coordinates.
  internal func lineRects(_ index: Int, _ range: NSRange) -> [CGRect] {
    let (line, origin, start) = drawnLines[index]
    var ascent: CGFloat = 0
    var descent: CGFloat = 0
    _ = CTLineGetTypographicBounds(line, &ascent, &descent, nil)
    var out: [CGRect] = []
    for run in CTLineGetGlyphRuns(line) as? [CTRun] ?? [] {
      let at = CTRunGetStringRange(run)
      let from = max(range.location - start, at.location)
      let to = min(range.upperBound - start, at.location + at.length)
      guard from < to else { continue }
      var position = CGPoint.zero
      CTRunGetPositions(run, CFRange(location: 0, length: 1), &position)
      var left = position.x
      var right = left + CGFloat(CTRunGetTypographicBounds(run, CFRange(location: 0, length: 0), nil, nil, nil))
      let rtl = CTRunGetStatus(run).contains(.rightToLeft)
      if from > at.location {
        let x = CTLineGetOffsetForStringIndex(line, from, nil)
        if rtl { right = x } else { left = x }
      }
      if to < at.location + at.length {
        let x = CTLineGetOffsetForStringIndex(line, to, nil)
        if rtl { left = x } else { right = x }
      }
      guard right > left else { continue }
      let rect = CGRect(x: origin.x + left, y: origin.y - descent, width: right - left, height: ascent + descent)
      if let last = out.last, abs(last.maxX - rect.minX) < 0.5 {
        out[out.count - 1] = last.union(rect)
      } else {
        out.append(rect)
      }
    }
    return out
  }

  static func isInside(_ inner: MasonNode?, _ outer: MasonNode) -> Bool {
    var current = inner
    while let n = current {
      if n === outer { return true }
      current = n.parent
    }
    return false
  }
}
