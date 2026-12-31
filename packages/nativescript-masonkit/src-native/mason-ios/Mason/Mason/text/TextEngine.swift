//
//  MasonTextEngine.swift
//  Mason
//
//  Created by Osei Fortune on 02/12/2025.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

enum DrawState: BitwiseCopyable {
  case idle
  case pending
  case drawing
}


// MARK: - Run Delegate Callbacks
// Remove RunDelegateData class entirely and use node directly

private func runDelegateDealloc(_ refCon: UnsafeMutableRawPointer) {
  Unmanaged<MasonNode>.fromOpaque(refCon).release()
}

// Vertical text runs its lines down the page, so a box's height runs along the line.
private func boxIsInVerticalText(_ node: MasonNode) -> Bool {
  let mode = node.style.resolvedWritingMode
  return mode == 1 || mode == 2
}

/// A box's border-box size in points: laid out, else measured before its first layout. A text
/// box's measure is its content size, without its padding.
internal func inlineBoxSize(_ node: MasonNode) -> CGSize {
  let scale = CGFloat(NSCMason.scale)
  // During a layout pass the last layout is out of date for a box sized again in it.
  if node.mason.inCompute, node.reportedSize != .zero {
    return CGSize(width: node.reportedSize.width / scale, height: node.reportedSize.height / scale)
  }
  let layout = node.computedLayout
  let laidOut = !layout.width.isNaN && !layout.height.isNaN && (layout.width > 0 || layout.height > 0)
  let reported = node.reportedSize
  let fallback = reported != .zero ? reported : CGSize(width: node.cachedWidth, height: node.cachedHeight)
  let width = laidOut ? CGFloat(layout.width) : fallback.width
  let height = laidOut ? CGFloat(layout.height) : fallback.height
  return CGSize(width: width / scale, height: height / scale)
}

internal func inlineBoxBaseline(_ node: MasonNode, height: CGFloat) -> CGFloat {
  guard height > 0, !boxIsInVerticalText(node), node.style.verticalAlign.align == .Baseline else { return 0 }
  let fromBottom = CGFloat(node.inlineBaseline) / CGFloat(NSCMason.scale)
  return fromBottom.isFinite ? min(max(fromBottom, 0), height) : 0
}

private func runDelegateGetAscent(_ refCon: UnsafeMutableRawPointer) -> CGFloat {
  let node = Unmanaged<MasonNode>.fromOpaque(refCon).takeUnretainedValue()
  let size = inlineBoxSize(node)
  let extent = boxIsInVerticalText(node) ? size.width : size.height
  return extent - inlineBoxBaseline(node, height: extent) + inlineMargins(node).above
}

private func runDelegateGetDescent(_ refCon: UnsafeMutableRawPointer) -> CGFloat {
  let node = Unmanaged<MasonNode>.fromOpaque(refCon).takeUnretainedValue()
  let size = inlineBoxSize(node)
  return inlineBoxBaseline(node, height: boxIsInVerticalText(node) ? size.width : size.height) + inlineMargins(node).below
}

private func runDelegateGetWidth(_ refCon: UnsafeMutableRawPointer) -> CGFloat {
  let node = Unmanaged<MasonNode>.fromOpaque(refCon).takeUnretainedValue()
  let size = inlineBoxSize(node)
  let margins = inlineMargins(node)
  return max(0, (boxIsInVerticalText(node) ? size.height : size.width) + margins.start + margins.end)
}

/// An inline element's margins in points: along the line, then above and below its box. An
/// inline text element's own above and below don't take part in the line, as on the web.
internal func inlineMargins(_ node: MasonNode) -> (start: CGFloat, end: CGFloat, above: CGFloat, below: CGFloat) {
  let style = node.style
  guard style.isValueInitialized else { return (0, 0, 0, 0) }
  let width = node.layoutParent?.computedLayout.width ?? 0
  var px: (Float, Float, Float, Float) = (0, 0, 0, 0)
  withUnsafeMutableBytes(of: &px) {
    mason_node_inline_margins(node.mason.nativePtr, node.nativePtr, width.isFinite ? width : 0, $0.baseAddress!.assumingMemoryBound(to: Float.self))
  }
  let scale = CGFloat(NSCMason.scale)
  let top = CGFloat(px.0) / scale, right = CGFloat(px.1) / scale, bottom = CGFloat(px.2) / scale, left = CGFloat(px.3) / scale
  let isText = style.display == .Inline && node.view is TextContainer && !(node.view is Button)
  if boxIsInVerticalText(node) { return (top, bottom, isText ? 0 : right, isText ? 0 : left) }
  return (left, right, isText ? 0 : top, isText ? 0 : bottom)
}

/// The space a flattened element's margin takes at one of its ends.
private final class InlineSpace: NSObject {
  let width: CGFloat
  init(_ width: CGFloat) { self.width = width }

  func delegate() -> CTRunDelegate? {
    var callbacks = CTRunDelegateCallbacks(
      version: kCTRunDelegateCurrentVersion,
      dealloc: { Unmanaged<InlineSpace>.fromOpaque($0).release() },
      getAscent: { _ in 0 },
      getDescent: { _ in 0 },
      getWidth: { Unmanaged<InlineSpace>.fromOpaque($0).takeUnretainedValue().width }
    )
    return CTRunDelegateCreate(&callbacks, Unmanaged.passRetained(self).toOpaque())
  }
}


@objc(MasonTextContainer)
public protocol TextContainer: NSObjectProtocol {
  var engine: TextEngine { get }
  var node: MasonNode { get }
  func onStyleChange(_ low: UInt64, _ high: UInt64)
}

extension TextContainer {
  var defaultAttributes: [NSAttributedString.Key: Any] {
    return node.getDefaultAttributes()
  }
  
  public func onStyleChange(_ low: UInt64, _ high: UInt64) {
    engine.onStyleChange(low, high)
  }
  
  internal func onStyleChange(_ state: StateKeys) {
    engine.onStyleChange(state.low, state.high)
  }
}

internal protocol SingleLineTextBaselineProviding: AnyObject {
  /// Returns the baseline position in the view's normal top-origin coordinate space.
  func singleLineTextBaselineY(ascent: CGFloat, descent: CGFloat, in drawBounds: CGRect) -> CGFloat
}


@objc(MasonTextEngine)
public class TextEngine: NSObject {
  
  internal var drawState: DrawState = .idle
  
  unowned(unsafe) let container: TextContainer
  
  var node: MasonNode {
    return container.node
  }
  
  var style: MasonStyle {
    return container.node.style
  }
  
  init(container: TextContainer) {
    self.container = container
  }
  
  /// Marks the range a flattened element produced, so a tap on it can find it.
  static let inlineNodeKey = NSAttributedString.Key("MasonInlineNode")
  private static let marginStartKey = NSAttributedString.Key("MasonMarginStart")
  private static let marginEndKey = NSAttributedString.Key("MasonMarginEnd")
  private static let marginSpacerKey = NSAttributedString.Key("MasonMarginSpacer")
  /// Stands for a flattened element's margin: a zero-width non-joiner has no ink and breaks
  /// lines like a letter, so `margin-left` stays with the word after it.
  private static let marginSpacer = "\u{200C}"

  /// The string of `text` without the characters that stand for boxes and margins.
  static func plainText(_ text: NSAttributedString) -> String {
    var spacers: [NSRange] = []
    text.enumerateAttribute(marginSpacerKey, in: NSRange(location: 0, length: text.length)) { value, range, _ in
      if value != nil { spacers.append(range) }
    }
    let result = NSMutableString(string: text.string)
    for range in spacers.reversed() { result.deleteCharacters(in: range) }
    return result.replacingOccurrences(of: "\u{FFFC}", with: "")
  }

  /// Marks a flattened element's text with its margins; the outermost text makes room for them.
  private static func markMargins(_ piece: NSMutableAttributedString, _ node: MasonNode) {
    let margins = inlineMargins(node)
    for (key, width, at) in [(marginStartKey, margins.start, 0), (marginEndKey, margins.end, piece.length - 1)] where width != 0 {
      let inner = (piece.attribute(key, at: at, effectiveRange: nil) as? InlineSpace)?.width ?? 0
      piece.addAttribute(key, value: InlineSpace(inner + width), range: NSRange(location: at, length: 1))
    }
  }

  private static func insertingMargins(_ text: NSAttributedString) -> NSAttributedString {
    var spaces: [(at: Int, source: Int, space: InlineSpace)] = []
    let whole = NSRange(location: 0, length: text.length)
    text.enumerateAttribute(marginStartKey, in: whole) { value, range, _ in
      if let space = value as? InlineSpace { spaces.append((range.location, range.location, space)) }
    }
    text.enumerateAttribute(marginEndKey, in: whole) { value, range, _ in
      if let space = value as? InlineSpace { spaces.append((NSMaxRange(range), NSMaxRange(range) - 1, space)) }
    }
    if spaces.isEmpty { return text }
    let result = NSMutableAttributedString(attributedString: text)
    // An element's end comes before the start of the one after it.
    let ordered = spaces.enumerated().sorted { ($0.element.at, $1.offset) < ($1.element.at, $0.offset) }
    for (_, entry) in ordered.reversed() {
      var attrs: [NSAttributedString.Key: Any] = [:]
      for key in [NSAttributedString.Key.font, .paragraphStyle] {
        attrs[key] = text.attribute(key, at: entry.source, effectiveRange: nil)
      }
      attrs[kCTRunDelegateAttributeName as NSAttributedString.Key] = entry.space.delegate()
      attrs[marginSpacerKey] = true
      result.insert(NSAttributedString(string: marginSpacer, attributes: attrs), at: entry.at)
    }
    return result
  }

  /// The current text keeps some glyphs upright (vertical text-orientation).
  internal private(set) var hasUprightGlyphs = false

  // Hit regions from the last draw, in CoreText coordinates; drawnTransform maps them to the view.
  // A line cut short by line-clamp has its own string, from `start` in the text.
  typealias DrawnLine = (line: CTLine, origin: CGPoint, start: Int)
  internal private(set) var drawnLines: [DrawnLine] = []
  private var drawnBoxes: [(rect: CGRect, node: InlineNodeRef)] = []
  internal private(set) var drawnTransform = CGAffineTransform.identity

  /// The outlines of the glyphs from the last draw, in the view's coordinates; what
  /// `background-clip: text` paints through. Inline boxes are left out.
  internal func glyphOutlinePath() -> CGPath {
    let path = CGMutablePath()
    for (line, origin, _) in drawnLines {
      for case let run as CTRun in CTLineGetGlyphRuns(line) as NSArray {
        let attrs = CTRunGetAttributes(run) as NSDictionary as? [NSAttributedString.Key: Any] ?? [:]
        if attrs[Constants.VIEW_PLACEHOLDER_KEY] != nil { continue }
        guard let fontValue = attrs[.font], CFGetTypeID(fontValue as CFTypeRef) == CTFontGetTypeID() else { continue }
        let font = fontValue as! CTFont
        let count = CTRunGetGlyphCount(run)
        guard count > 0 else { continue }
        var glyphs = [CGGlyph](repeating: 0, count: count)
        var positions = [CGPoint](repeating: .zero, count: count)
        CTRunGetGlyphs(run, CFRangeMake(0, count), &glyphs)
        CTRunGetPositions(run, CFRangeMake(0, count), &positions)
        let matrix = CTRunGetTextMatrix(run)
        for i in 0..<count {
          guard let glyph = CTFontCreatePathForGlyph(font, glyphs[i], nil) else { continue }
          let place = matrix
            .concatenating(CGAffineTransform(translationX: origin.x + positions[i].x, y: origin.y + positions[i].y))
            .concatenating(drawnTransform)
          path.addPath(glyph, transform: place)
        }
      }
    }
    return path
  }

  /// The inline element under a point in the view: an inline box, else the innermost flattened
  /// element whose text is under the point. Nil over plain text or empty space.
  internal func inlineNode(at point: CGPoint) -> MasonNode? {
    let p = point.applying(drawnTransform.inverted())
    for box in drawnBoxes where box.rect.contains(p) {
      return box.node.node
    }
    for (line, origin, _) in drawnLines {
      var ascent: CGFloat = 0
      var descent: CGFloat = 0
      let width = CGFloat(CTLineGetTypographicBounds(line, &ascent, &descent, nil))
      guard p.y >= origin.y - descent, p.y <= origin.y + ascent,
            p.x >= origin.x, p.x <= origin.x + width else { continue }
      for run in CTLineGetGlyphRuns(line) as? [CTRun] ?? [] {
        var position = CGPoint.zero
        CTRunGetPositions(run, CFRange(location: 0, length: 1), &position)
        let runWidth = CGFloat(CTRunGetTypographicBounds(run, CFRange(location: 0, length: 0), nil, nil, nil))
        let x = origin.x + position.x
        if p.x >= x && p.x < x + runWidth {
          let attrs = CTRunGetAttributes(run) as NSDictionary
          return (attrs[TextEngine.inlineNodeKey] as? InlineNodeRef)?.node
        }
      }
      return nil
    }
    return nil
  }

  private var accessibilityElementsCache: [Any]??

  /// Accessibility elements for the last draw: text pieces, links and inline boxes in reading
  /// order. Nil when nothing in the text is interactive, so the view reads as plain text.
  internal func inlineAccessibilityElements(in view: MasonText) -> [Any]? {
    if let cached = accessibilityElementsCache { return cached }
    var elements: [Any] = []
    var interactive = false
    // The pieces of a heading each read as part of the heading.
    let heading = view.type.isHeading
    let plainTraits: UIAccessibilityTraits = heading ? .header : .staticText

    func add(_ node: MasonNode?, _ label: String, _ traits: UIAccessibilityTraits, _ rect: CGRect) {
      let frame = rect.applying(drawnTransform)
      if let last = elements.last as? InlineAccessibilityElement, last.node === node, last.traits == traits, node != nil || traits == plainTraits {
        last.label += label
        last.frameInContainer = last.frameInContainer.union(frame)
        return
      }
      let element = InlineAccessibilityElement(container: view)
      element.node = node
      element.label = label
      element.traits = traits
      element.frameInContainer = frame
      elements.append(element)
    }

    for (line, origin, _) in drawnLines {
      var ascent: CGFloat = 0
      var descent: CGFloat = 0
      CTLineGetTypographicBounds(line, &ascent, &descent, nil)
      for run in CTLineGetGlyphRuns(line) as? [CTRun] ?? [] {
        let attrs = CTRunGetAttributes(run) as NSDictionary
        let range = CTRunGetStringRange(run)
        if let helper = attrs[Constants.VIEW_PLACEHOLDER_KEY] as? ViewHelper {
          // An inline box is a real subview and reaches accessibility itself, in reading order.
          if let boxView = helper.view, boxView.superview === view {
            interactive = true
            elements.append(boxView)
          }
          continue
        }
        if attrs[NSAttributedString.Key("BrSpan")] != nil { continue }
        var position = CGPoint.zero
        CTRunGetPositions(run, CFRange(location: 0, length: 1), &position)
        let width = CGFloat(CTRunGetTypographicBounds(run, CFRange(location: 0, length: 0), nil, nil, nil))
        let rect = CGRect(x: origin.x + position.x, y: origin.y - descent, width: width, height: ascent + descent)
        var label = ""
        if let string = cachedAttributedString?.string as NSString?, range.location >= 0, range.location + range.length <= string.length {
          label = string.substring(with: NSRange(location: range.location, length: range.length))
        }
        if let child = (attrs[TextEngine.inlineNodeKey] as? InlineNodeRef)?.node,
           (child.view as? MasonText)?.type == .A || child.mason.hasListener(child, "click") {
          interactive = true
          let traits: UIAccessibilityTraits = (child.view as? MasonText)?.type == .A ? .link : .button
          add(child, label, heading ? traits.union(.header) : traits, rect)
        } else {
          add(nil, label, plainTraits, rect)
        }
      }
    }
    let result: [Any]? = interactive ? elements : nil
    accessibilityElementsCache = .some(result)
    return result
  }

  internal func handlePressDown() {
  }

  internal func handlePressUp() {
  }

  internal func handlePressCancel() {
  }
  
  /// Text content - sets or gets the concatenated text from all text nodes
  public var textContent: String {
    get {
      var result = ""
      for child in node.getChildren() {
        if let textNode = child as? MasonTextNode {
          result += textNode.data
        }
      }
      return result
    }
    set {
      // Remove all existing children
      let hadNonTextChild = node.children.contains { !($0 is MasonTextNode) }
      node.clearItems()
      node.children.removeAll()
      
      // Create a single text node with the new text; its attributes are built
      // on first use, after the style syncs that usually follow.
      let textNode = MasonTextNode(mason: node.mason, data: newValue)
      textNode.attributesInitialized = true
      textNode.attributesStale = true
      textNode.container = container
      
      // Add to children
      node.children.append(textNode)
      textNode.parent = node
      
      // Clear layout tree (text nodes don't have nativePtr)
      if let ptr = node.nativePtr {
        mason_node_remove_children(node.mason.nativePtr, ptr)
      }
      
      if hadNonTextChild {
        invalidateInlineSegments()
        (node.view as? MasonElement)?.requestLayout()
      } else {
        invalidate()
      }
    }
  }
  
  // Update attributes on all direct TextNode children when styles change
  internal func updateStyleOnTextNodes() {
    for child in node.children {
      if let child = (child as? MasonTextNode), child.container?.engine == self {
        // Only update TextNodes that belong to this TextView
        child.attributesStale = true
      }
    }
  }


  func onStyleChange(low: UInt64, high: UInt64) {
    let state = StateKeys(low: low, high: high)

    var layout = false

    if state.contains(.fontSize) {
      layout = true
    }

    // Layout-affecting flags: require invalidateInlineSegments (full recompute).
    let textLayoutChanged = state.contains(.fontSize)
      || state.contains(.fontWeight)
      || state.contains(.fontStyle)
      || state.contains(.fontFamily)
      || state.contains(.fontVariantNumeric)
      || state.contains(.textWrap)
      || state.contains(.whiteSpace)
      || state.contains(.textTransform)
      || state.contains(.letterSpacing)
      || state.contains(.textJustify)
      || state.contains(.lineHeight)
      || state.contains(.textAlign)
      || state.contains(.textOverflow)
      || state.contains(.verticalAlign)
      || state.contains(.wordSpacing)
      || state.contains(.direction)
      || state.contains(.writingMode)
      || state.contains(.textOrientation)
      || state.contains(.textCombineUpright)
      || state.contains(.textSpacingTrim)
      || state.contains(.unicodeBidi)
      || state.contains(.hyphens)
      || state.contains(.fontStretch)
      || state.contains(.listStylePosition)
      || state.contains(.listStyleType)
      || state.contains(.textIndent)
      || state.contains(.lineClamp)

    // Visual-only flags: span rebuild + redraw, no layout recompute needed.
    let textVisualChanged = !textLayoutChanged && (
      state.contains(.color)
      || state.contains(.decorationLine)
      || state.contains(.decorationColor)
      || state.contains(.decorationStyle)
      || state.contains(.decorationThinkness)
      || state.contains(.backgroundColor)
      || state.contains(.textShadow)
    )

    if textLayoutChanged {
      updateStyleOnTextNodes()
      invalidateInlineSegments()
      if layout {
        if node.isAnonymous {
          node.layoutParent?.markDirty()
        }
        (node.view as? MasonElement)?.invalidateLayout()
      } else {
        // Layout-affecting text metric edits must never take the fixed-box paint-only fast path.
        (node.view as? MasonElement)?.requestLayout()
      }
    } else if textVisualChanged {
      // Visual-only change: rebuild spans and redraw without triggering a
      // full layout recompute that would shift sibling views.
      updateStyleOnTextNodes()
      invalidateForRepaint()
    }
  }


  public func onStyleChange(_ low: UInt64, _ high: UInt64) {
    onStyleChange(low: low, high: high)
  }
  
  

  private static let whitespaceRegex = try! NSRegularExpression(pattern: "\\s+")
  private static let horizontalWsRegex: NSRegularExpression? = try? NSRegularExpression(pattern: "[ \\t]+", options: [])

  private static func splitByWhitespace(
    _ attr: NSAttributedString
    ) -> [NSAttributedString] {

    let regex = whitespaceRegex
    let text = attr.string as NSString
    let fullRange = NSRange(location: 0, length: text.length)

    var result: [NSAttributedString] = []
    var lastLocation = 0

    for match in regex.matches(in: attr.string, range: fullRange) {
        let r = match.range
        if r.location > lastLocation {
            let subrange = NSRange(
                location: lastLocation,
                length: r.location - lastLocation
            )
            result.append(attr.attributedSubstring(from: subrange))
        }
        lastLocation = r.location + r.length
    }

    if lastLocation < text.length {
        let subrange = NSRange(
            location: lastLocation,
            length: text.length - lastLocation
        )
        result.append(attr.attributedSubstring(from: subrange))
    }

    return result
  }
  
  fileprivate static func desiredWidth(_ text: NSAttributedString) -> CGFloat {
    let string = text.string as NSString
    guard string.rangeOfCharacter(from: .newlines).location != NSNotFound else {
      return ceil(CTLineGetTypographicBounds(CTLineCreateWithAttributedString(text), nil, nil, nil))
    }
    var widest: Double = 0
    string.enumerateSubstrings(in: NSRange(location: 0, length: string.length), options: [.byParagraphs, .substringNotRequired]) { _, range, _, _ in
      guard range.length > 0 else { return }
      let line = CTLineCreateWithAttributedString(text.attributedSubstring(from: range))
      widest = max(widest, CTLineGetTypographicBounds(line, nil, nil, nil))
    }
    return ceil(widest)
  }

  /// The pieces of `string` between line-break opportunities, each with its trailing white space:
  /// UAX #14 (ICU) line-break units from CFStringTokenizer, which is where CoreText breaks lines.
  /// So text breaks between ideographs, kana and Hangul syllables, after `/` and around an em
  /// dash, as well as at spaces and U+200B.
  internal static func lineBreakPieces(_ string: String) -> [NSRange] {
    let cf = string as CFString
    let length = CFStringGetLength(cf)
    guard length > 0 else { return [] }
    guard let tokenizer = CFStringTokenizerCreate(kCFAllocatorDefault, cf, CFRange(location: 0, length: length),
                                                  kCFStringTokenizerUnitLineBreak, CFLocaleCopyCurrent()) else {
      return [NSRange(location: 0, length: length)]
    }
    var starts = Set<Int>([0])
    while CFStringTokenizerAdvanceToNextToken(tokenizer) != [] {
      let range = CFStringTokenizerGetCurrentTokenRange(tokenizer)
      if range.location != kCFNotFound, range.location < length { starts.insert(range.location) }
    }
    let sorted = starts.sorted()
    return sorted.enumerated().map { i, start in
      NSRange(location: start, length: (i + 1 < sorted.count ? sorted[i + 1] : length) - start)
    }
  }

  /// White space after the last word of a line hangs: it doesn't widen min-content.
  private static func hangs(_ unit: unichar) -> Bool {
    unit == 0x200B || (UnicodeScalar(unit).map { CharacterSet.whitespacesAndNewlines.contains($0) } ?? false)
  }

  /// `firstLineIndent` (text-indent) widens the first word, which starts the first line.
  internal static func minContentWidth(for text: NSAttributedString, firstLineIndent: CGFloat = 0) -> CGFloat {
    let nsText = text.string as NSString
    let length = nsText.length
    let pieces = lineBreakPieces(text.string)
    if pieces.count <= 1 { return max(0, desiredWidth(text) + firstLineIndent) }

    // One line for the whole string: a word's width is the caret distance across
    // it. Mixed-direction text has no such distance, so it measures word by word.
    let line = CTLineCreateWithAttributedString(text)
    let runs = CTLineGetGlyphRuns(line) as NSArray
    let hasRTL = runs.contains { CTRunGetStatus($0 as! CTRun).contains(.rightToLeft) }

    var maxWidth: CGFloat = 0
    var firstWord = true
    func word(_ start: Int, _ end: Int) {
      guard end > start else { return }
      var width: CGFloat
      if hasRTL {
        width = desiredWidth(text.attributedSubstring(from: NSRange(location: start, length: end - start)))
      } else {
        width = ceil(abs(CTLineGetOffsetForStringIndex(line, end, nil) - CTLineGetOffsetForStringIndex(line, start, nil)))
      }
      if firstWord {
        firstWord = false
        width += firstLineIndent
      }
      maxWidth = max(maxWidth, width)
    }
    for piece in pieces {
      var end = piece.location + piece.length
      while end > piece.location, hangs(nsText.character(at: end - 1)) { end -= 1 }
      word(piece.location, end)
    }

    if maxWidth == 0, text.length > 0 {
      return max(0, desiredWidth(text) + firstLineIndent)
    }
    return maxWidth
  }

  // Intrinsic widths of the current content, valid for one invalidate version.
  private var intrinsicVersion: UInt64 = .max
  private var intrinsicMin: CGFloat = -1
  private var intrinsicMax: CGFloat = -1

  private func syncIntrinsicVersion() {
    if intrinsicVersion != segmentsInvalidateVersion {
      intrinsicVersion = segmentsInvalidateVersion
      intrinsicMin = -1
      intrinsicMax = -1
    }
  }

  // `indent` is the intrinsic text-indent, fixed for a version (a percentage is 0 here).
  fileprivate func minContent(_ text: NSAttributedString, indent: CGFloat) -> CGFloat {
    syncIntrinsicVersion()
    if intrinsicMin < 0 { intrinsicMin = TextEngine.minContentWidth(for: TextEngine.breakableAtSoftHyphens(text), firstLineIndent: indent) }
    return intrinsicMin
  }

  fileprivate func maxContent(_ text: NSAttributedString, indent: CGFloat) -> CGFloat {
    syncIntrinsicVersion()
    if intrinsicMax < 0 { intrinsicMax = TextEngine.desiredWidth(text) }
    return max(0, intrinsicMax + indent)
  }

  // text-indent and line-clamp, resolved once per invalidate version.
  private var paramsVersion: UInt64 = .max
  private var indentValue: Float = 0
  private var indentIsPercent = false
  private var clampLines = 0

  private func syncTextParams() {
    guard paramsVersion != segmentsInvalidateVersion else { return }
    paramsVersion = segmentsInvalidateVersion
    let style = self.style
    // A button's label takes neither from its parent, as with the web's UA `text-indent: 0`.
    if container is Button {
      let ownIndent = style.getUInt8(StyleKeys.TEXT_INDENT_STATE) != StyleState.INHERIT
      indentValue = ownIndent ? style.getFloat(StyleKeys.TEXT_INDENT) : 0
      indentIsPercent = ownIndent && style.getUInt8(StyleKeys.TEXT_INDENT_TYPE) == 1
      clampLines = style.getUInt8(StyleKeys.LINE_CLAMP_STATE) != StyleState.INHERIT ? Int(max(0, style.getInt32(StyleKeys.LINE_CLAMP))) : 0
      return
    }
    let indent = style.resolvedTextIndent
    indentValue = indent.value
    indentIsPercent = indent.isPercent
    clampLines = Int(style.resolvedLineClamp)
  }

  /// line-clamp: the most lines drawn and measured, 0 for no limit.
  internal var lineClamp: Int {
    syncTextParams()
    return clampLines
  }

  /// The first line's text-indent in points; a percentage resolves against `basis`, 0 if indefinite.
  internal func textIndent(basis: CGFloat) -> CGFloat {
    syncTextParams()
    if indentValue == 0 { return 0 }
    if indentIsPercent {
      guard basis.isFinite, basis > 0, basis < 1_000_000 else { return 0 }
      return basis * CGFloat(indentValue) / 100
    }
    return CGFloat(indentValue) / CGFloat(NSCMason.scale)
  }

  /// The margin boxes of floats beside this text, in its content box (points, y down). Vertical
  /// text gets them in its sideways frame: x along the lines, y across them from the block-start side.
  internal func floatExclusionRects() -> [CGRect] {
    let raw = NativeHelpers.nativeNodeGetFloatExclusions(node.mason, node)
    let scale = CGFloat(NSCMason.scale)
    var rects: [CGRect] = []
    var i = 0
    while i + 4 < raw.count {
      rects.append(CGRect(x: CGFloat(raw[i]) / scale, y: CGFloat(raw[i + 1]) / scale,
                          width: CGFloat(raw[i + 2]) / scale, height: CGFloat(raw[i + 3]) / scale))
      i += 5
    }
    return rects
  }

  /// The rect lines wrap in. A negative indent hangs the first line past the start edge,
  /// so the rect grows by it there and the other lines take it back as head indent.
  internal func wrapRect(width: CGFloat, height: CGFloat, indent: CGFloat) -> CGRect {
    // Upright glyphs are runs of their own, and CoreText misses a line they exactly fill.
    let width = hasUprightGlyphs && width.isFinite ? width + 1 / 64 : width
    guard indent < 0 else { return CGRect(x: 0, y: 0, width: width, height: height) }
    let hang = -indent
    return CGRect(x: style.isRightToLeft ? 0 : -hang, y: 0, width: width + hang, height: height)
  }

  /// `text` with its first line indented by `indent` points; see wrapRect for a negative one.
  private static func indenting(_ text: NSAttributedString, _ indent: CGFloat) -> NSAttributedString {
    let out = NSMutableAttributedString(attributedString: text)
    let length = out.length
    let newline = (text.string as NSString).range(of: "\n").location
    let firstEnd = newline == NSNotFound ? length : newline + 1
    func adjust(_ range: NSRange, first: CGFloat, head: CGFloat) {
      guard range.length > 0 else { return }
      out.enumerateAttribute(.paragraphStyle, in: range) { value, sub, _ in
        let style = ((value as? NSParagraphStyle)?.mutableCopy() as? NSMutableParagraphStyle) ?? NSMutableParagraphStyle()
        style.firstLineHeadIndent += first
        style.headIndent += head
        out.addAttribute(.paragraphStyle, value: style, range: sub)
      }
    }
    let hang = max(0, -indent)
    adjust(NSRange(location: 0, length: firstEnd), first: max(0, indent), head: hang)
    if hang > 0 {
      adjust(NSRange(location: firstEnd, length: length - firstEnd), first: hang, head: hang)
    }
    return out
  }

  internal static func inlineChildBaselineFromBottom(
    height: CGFloat,
    verticalAlign: MasonVerticalAlignValue,
    parentFont: FontMetrics,
    scale: CGFloat
  ) -> CGFloat {
    let fontAscent = CGFloat(parentFont.ascent) / scale
    let fontDescent = CGFloat(parentFont.descent) / scale
    let xHeight = CGFloat(parentFont.x_height) / scale
    let lineHeight = CGFloat(parentFont.ascent + parentFont.descent + parentFont.leading) / scale

    switch verticalAlign.align {
    case .Baseline:
      return 0
    case .TextTop:
      return max(fontDescent, height - fontAscent)
    case .TextBottom:
      return fontDescent
    case .Middle:
      return (height / 2) - (xHeight / 2)
    case .Top:
      return 0
    case .Bottom:
      return height
    case .Sub:
      return fontDescent
    case .Super:
      return -(fontAscent * 0.5)
    case .Length:
      return -CGFloat(verticalAlign.offset) / scale
    case .Percent:
      return -(lineHeight * CGFloat(verticalAlign.offset) / 100)
    }
  }
  
  // MARK: - Measurement

  /// Text types measured as inline runs; the rest are block text.
  static func isInlineTextType(_ type: MasonTextType) -> Bool {
    switch type {
    case .None, .Span, .Code, .B, .Strong, .Em, .I: return true
    default: return false
    }
  }
  
  static func measure(_ engine: TextEngine, _ isInLine: Bool, isBlock: Bool = false, _ known: CGSize?, _ available: CGSize) -> CGSize {
    if available.width == TextEngine.baselineQuery, let known {
      return CGSize(width: engine.baselineFromTop(of: known, first: available.height == TextEngine.firstBaseline), height: TextEngine.baselineQuery)
    }
    if let known = known, (!isInLine || isBlock), !known.width.isNaN, known.width >= 0, !known.height.isNaN, known.height >= 0 {
      return known
    }
    let text = engine.buildAttributedString(forMeasurement: true)
    // Text measurement is a pure function of the string, its attributes and the
    // constraints, so a text another view already measured is answered from the
    // shared cache. Inline views and floats depend on other nodes: never cached.
    guard let key = TextLayoutCache.key(for: engine, text: text, isInLine: isInLine, isBlock: isBlock, known: known, available: available) else {
      return measureUncached(engine, isInLine, isBlock: isBlock, known, available)
    }
    let defaultFont = engine.node.getDefaultAttributes()[.font] as AnyObject?
    if let hit = TextLayoutCache.shared.lookup(key, text: text, font: defaultFont) {
      engine.applyCachedLayout(hit)
      return hit.size
    }
    engine.lastBuiltSegments = nil
    let size = measureUncached(engine, isInLine, isBlock: isBlock, known, available)
    if let segments = engine.lastBuiltSegments {
      TextLayoutCache.shared.store(key, TextLayoutCache.Entry(text: text, font: defaultFont, size: size, segments: segments, constraint: engine.lastSegmentsConstraintSize))
    }
    return size
  }

  static func measureUncached(_ engine: TextEngine, _ isInLine: Bool, isBlock: Bool = false, _ known: CGSize?, _ available: CGSize) -> CGSize {
    // Build attributed string with measurement flag
    let text = engine.buildAttributedString(forMeasurement: true)
    
    if let known = known {
      if (!isInLine || isBlock) && (!known.width.isNaN && known.width >= 0) && (!known.height.isNaN && known.height >= 0) {
        return known
      }
    }
    
    var maxWidth = CGFloat.greatestFiniteMagnitude
    var maxHeight = CGFloat.greatestFiniteMagnitude
    
    let allowWrap = engine.canWrap
    
    
    if allowWrap, available.width.isFinite && available.width > 0 {
      if !available.width.isNaN && available.width > 0 {
        maxWidth = available.width / CGFloat(NSCMason.scale)
      }
    }
    
    if let known = known {
      if(isBlock && known.height.isFinite && known.height > 0){
        maxHeight = known.height / CGFloat(NSCMason.scale)
      }
    }
    
    let scale = CGFloat(NSCMason.scale)
    // A percentage text-indent resolves against the line's width; it is 0 for intrinsic sizes.
    let indent = engine.textIndent(basis: available.width.isFinite && available.width > 0 ? available.width / scale : 0)

    if(maxWidth == CGFloat.greatestFiniteMagnitude){
      if(available.width == -1){
        maxWidth = allowWrap ? engine.minContent(text, indent: indent) : engine.maxContent(text, indent: indent)
      }
      
      if (available.width == -2){
        maxWidth = engine.maxContent(text, indent: indent)
      }
    }
    
    // Reuse cached CTFramesetter when the attributed string hasn't changed.
    // Creating a framesetter is expensive: it triggers glyph lookup, font
    // fallback resolution, bidi analysis, and line-breaking table setup.
    let framesetter = engine.framesetter(for: text, width: maxWidth, indent: indent)

    var constraintSize = CGSize(width: maxWidth, height: maxHeight)
    // Avoid passing infinite height to CoreText framesetter — use a large finite fallback.
    // Never the available height: a frame shorter than one line lays out zero lines.
    if !constraintSize.height.isFinite || constraintSize.height > 1_000_000 {
      constraintSize.height = 10000.0
    }

    let floatRects = engine.floatExclusionRects()

    // Lay out in a tall path either way; the height comes from the frame's lines.
    let pathHeight = constraintSize.height

    // Build exclusion path (outer rect ± float cutouts). CoreText's y runs up from the bottom.
    let outerRect = engine.wrapRect(width: constraintSize.width, height: pathHeight, indent: indent)
    let bezier = UIBezierPath(rect: outerRect)
    bezier.usesEvenOddFillRule = true
    // Even-odd: any part of a hole outside the outer rect would be filled instead, so clip it.
    for r in floatRects {
      let hole = CGRect(x: r.minX, y: pathHeight - r.maxY, width: r.width, height: r.height).intersection(outerRect)
      if !hole.isNull && !hole.isEmpty { bezier.append(UIBezierPath(rect: hole)) }
    }
    let path = bezier.cgPath

    let frame = CTFramesetterCreateFrame(framesetter, CFRangeMake(0, text.length), path, nil)

    // Derive size from the frame's line origins (CoreText's Y-up coordinate
    // space measures lineOrigin.y from the frame's bottom):
    //   height = (firstLineOrigin.y + firstAscent) - (lastLineOrigin.y - lastDescent)
    // line-clamp: only the first lines count, the last of them measured as it is drawn.
    var size: CGSize
    let lines = CTFrameGetLines(frame) as? [CTLine] ?? []
    let clamp = engine.lineClamp
    let shown = clamp > 0 ? min(lines.count, clamp) : lines.count
    if shown == 0 {
      size = .zero
    } else {
      let count = shown
      var lineOrigins = [CGPoint](repeating: .zero, count: count)
      CTFrameGetLineOrigins(frame, CFRangeMake(0, count), &lineOrigins)

      var firstAscent: CGFloat = 0
      CTLineGetTypographicBounds(lines[0], &firstAscent, nil, nil)
      var lastDescent: CGFloat = 0
      CTLineGetTypographicBounds(lines[count - 1], nil, &lastDescent, nil)
      // Beside floats the lines are drawn where CoreText puts them, below any space it leaves
      // above the first line, so count from the frame's top.
      let top = floatRects.isEmpty ? lineOrigins[0].y + firstAscent : outerRect.maxY
      var measuredHeight = top - (lineOrigins[count - 1].y - lastDescent)
      // With a fixed line-height n lines are n line boxes, as in CSS: CoreText can report the
      // glyphs' height instead. Tighter than the glyphs, the ink overflows (see inkOverflow).
      if floatRects.isEmpty,
        let paragraph = text.attribute(.paragraphStyle, at: 0, effectiveRange: nil) as? NSParagraphStyle,
        paragraph.maximumLineHeight > 0, paragraph.minimumLineHeight == paragraph.maximumLineHeight
      {
        let boxes = lineOrigins[0].y - lineOrigins[count - 1].y + paragraph.maximumLineHeight
        measuredHeight = engine.lineOverflow() > 0 ? boxes : max(measuredHeight, boxes)
      }
      // Lines that hold boxes taller than a fixed line-height grow to fit them.
      if floatRects.isEmpty, let grown = engine.grownBoxLines(Array(lines.prefix(count)), lineOrigins, text) {
        measuredHeight = grown.y[0] + grown.above[0] - (grown.y[count - 1] - grown.below[count - 1])
      }

      // The indent moves the first line along; it is not part of the CTLine's width.
      var measuredWidth: CGFloat = 0
      for i in 0..<count {
        let lw = CGFloat(CTLineGetTypographicBounds(lines[i], nil, nil, nil)) + (i == 0 ? indent : 0)
        if lw > measuredWidth { measuredWidth = lw }
      }
      size = CGSize(width: measuredWidth, height: max(measuredHeight, 0))
    }

    if text.length > 0 && size.width <= 0 {
      let line = CTLineCreateWithAttributedString(text)
      var ascent: CGFloat = 0
      var descent: CGFloat = 0
      let lineWidth = CGFloat(CTLineGetTypographicBounds(line, &ascent, &descent, nil))
      if lineWidth > 0 { size.width = max(0, lineWidth + indent) }
    }
    
    
    // IMPORTANT: Collect and push segments to Rust BEFORE returning size
    engine.collectAndCacheSegments(from: lines, shown, constraintSize)
    
    
    // Clamp to the available constraint but preserve the intrinsic width
    // so that flex cross-axis alignment (e.g. align-items: center) can
    // shrink the element to its content size instead of stretching it.
    if !isInLine && maxWidth < CGFloat.greatestFiniteMagnitude && maxWidth != .greatestFiniteMagnitude {
      size.width = (min(size.width, maxWidth) * scale).rounded(.up)
    } else {
      size.width = (size.width * scale).rounded(.up)
    }
    
    
    // CoreText single-line bounds are tight (~1.0× font size); CSS `line-height:
    // normal` is the font's ascent+descent+leading. Floor to it so the descenders
    // fit; block text also keeps its ~1.2× web/Android box. Multi-line already exceeds it.
    let lineHeightIsNormal = engine.node.style.resolvedLineHeight <= 0
    if lineHeightIsNormal && size.height > 0,
       let fv = engine.node.getDefaultAttributes()[.font],
       CFGetTypeID(fv as CFTypeRef) == CTFontGetTypeID() {
      let font = fv as! CTFont
      let natural = CTFontGetAscent(font) + CTFontGetDescent(font) + CTFontGetLeading(font)
      let normalLineHeight = isInLine && !engine.node.isAnonymous ? natural : max(natural, CTFontGetSize(font) * 1.2)
      if normalLineHeight > size.height { size.height = normalLineHeight }
    }

    // A line-height tighter than the font's natural line box keeps its CSS height; the glyph
    // ink that overflows it is drawn outside the box (see inkOverflow).

    // Not rounded here: layout snaps edges to device pixels, and a whole-pixel line height
    // per text adds up down a column of fractional font sizes.
    size.height = size.height * scale

    // A `known` dimension of exactly 0 is often a transient probe, not an
    // authoritative constraint; only treat a positive value as authoritative,
    // matching Android's TextEngine.kt (`knownWidth/knownHeight > 0`).
    if let known = known {
      if !known.width.isNaN && known.width > 0 {
        size.width = known.width
      }

      if !known.height.isNaN && known.height > 0 {
        size.height = known.height
      }
    }
    
    engine.node.cachedWidth = size.width
    engine.node.cachedHeight = size.height
    
    return size
  }
  
  
  private var isBuilding = false
  internal var cachedAttributedString: NSAttributedString?
  /// The cached text before vertical text's upright glyphs are marked; see buildAttributedString.
  private var cachedPlainAttributedString: NSAttributedString?

  // Cached CTFramesetter — expensive to create (glyph shaping, font fallback, bidi
  // analysis). Valid while the attributed string hasn't changed. Keyed by
  // segmentsInvalidateVersion so it is automatically stale after any invalidation.
  private var cachedFramesetter: CTFramesetter?
  private var framesetterStringVersion: UInt64 = UInt64.max
  // CoreText reads the run delegates when it typesets, so a framesetter made before its inline
  // boxes were laid out keeps their old metrics: it is also keyed by their sizes and baselines.
  private var framesetterBoxMetrics: [CGFloat] = []
  private var inlineBoxNodes: (version: UInt64, nodes: [MasonNode])?

  // The text's soft hyphens, first-line indent and inter-character justification resolved for one
  // width (0 when neither applies).
  private var fitted: (version: UInt64, width: CGFloat, indent: CGFloat, justify: CGFloat, trim: CGFloat, framesetter: CTFramesetter)?
  // Whether the text has a mark text-spacing-trim may trim at a soft line break.
  private var lineEdgeTrims: (version: UInt64, any: Bool)?

  /// How `text-align: justify` spreads a line's slack: nil when not justified.
  private var justification: Justification? {
    guard style.resolvedTextAlign == .Justify else { return nil }
    switch style.resolvedTextJustify {
    case .None: return nil
    case .InterCharacter, .Distribute: return .characters
    default: return .words
    }
  }

  enum Justification { case words, characters }

  /// The framesetter for `text` wrapped at `width`, with soft hyphens broken and drawn as on the
  /// web, and the first line indented by `indent` (lay it out in `wrapRect`).
  /// A framesetter for `text`. CoreText spaces the lines of CJK fonts by their own height past
  /// a paragraph's maximum line height unless its maximum line spacing is 0, which only a
  /// CTParagraphStyle can say; a fixed line box gets one, so lines are a line-height apart.
  static func framesetter(_ text: NSAttributedString) -> CTFramesetter {
    CTFramesetterCreateWithAttributedString(fixedLineSpacing(text))
  }

  /// How far text with a line-height of its own, more than its line's, reaches from the baseline.
  private static func tallExtents(_ run: CTRun) -> (above: CGFloat, below: CGFloat)? {
    let attrs = CTRunGetAttributes(run) as NSDictionary
    guard let height = attrs[Constants.LINE_BOX_KEY] as? CGFloat, let value = attrs[kCTFontAttributeName] else { return nil }
    let font = value as! CTFont
    let ascent = CTFontGetAscent(font), descent = CTFontGetDescent(font)
    let half = (height - ascent - descent) / 2
    return (ascent + half, descent + half)
  }

  /// CSS grows a line to hold an inline box taller than its line-height; CoreText keeps a fixed
  /// line box one line-height from the next and lets the box overlap it. Each line's baseline
  /// (`origins` are CoreText's), how far its line box reaches above and below it, and how far a
  /// line of text reaches above; nil when no box sticks out of a fixed line box.
  func grownBoxLines(_ lines: [CTLine], _ origins: [CGPoint], _ text: NSAttributedString)
    -> (y: [CGFloat], above: [CGFloat], below: [CGFloat], textAbove: CGFloat)?
  {
    guard lines.count > 1, origins.count >= lines.count, text.length > 0,
      let style = text.attribute(.paragraphStyle, at: 0, effectiveRange: nil) as? NSParagraphStyle,
      style.maximumLineHeight > 0, style.minimumLineHeight == style.maximumLineHeight
    else { return nil }
    let lineHeight = style.maximumLineHeight
    var boxes: [(above: CGFloat, below: CGFloat)?] = []
    for line in lines {
      var box: (above: CGFloat, below: CGFloat)?
      for run in CTLineGetGlyphRuns(line) as? [CTRun] ?? [] {
        var ascent: CGFloat = 0
        var descent: CGFloat = 0
        if let tall = Self.tallExtents(run) {
          (ascent, descent) = tall
        } else {
          guard (CTRunGetAttributes(run) as NSDictionary)[Constants.VIEW_PLACEHOLDER_KEY] != nil else { continue }
          CTRunGetTypographicBounds(run, CFRange(location: 0, length: 0), &ascent, &descent, nil)
        }
        box = (max(box?.above ?? 0, ascent), max(box?.below ?? 0, descent))
      }
      boxes.append(box)
    }
    // Lines without boxes sit one line-height apart; they give the grid and the text's extents.
    let plain = boxes.firstIndex(where: { $0 == nil })
    let defaults = node.getDefaultAttributes()
    var textAbove: CGFloat = 0
    var textBelow: CGFloat = 0
    if let plain {
      CTLineGetTypographicBounds(lines[plain], &textAbove, &textBelow, nil)
    } else if let font = defaults[.font], CFGetTypeID(font as CFTypeRef) == CTFontGetTypeID() {
      textBelow = min(CTFontGetDescent(font as! CTFont), lineHeight)
      textAbove = lineHeight - textBelow
    } else {
      return nil
    }
    // Text and boxes are drawn this much above the line's own baseline.
    let raise = (defaults[.baselineOffset] as? CGFloat) ?? 0
    let roomAbove = textAbove - raise, roomBelow = textBelow + raise
    guard boxes.contains(where: { $0.map { $0.above > roomAbove + 0.5 || $0.below > roomBelow + 0.5 } ?? false })
    else { return nil }
    let first = plain.map { origins[$0].y + CGFloat($0) * lineHeight } ?? origins[0].y
    var y: [CGFloat] = []
    var above: [CGFloat] = []
    var below: [CGFloat] = []
    var moved: CGFloat = 0
    for i in lines.indices {
      let up = max(0, (boxes[i]?.above ?? 0) - roomAbove)
      let down = max(0, (boxes[i]?.below ?? 0) - roomBelow)
      y.append(first - CGFloat(i) * lineHeight - moved - up)
      above.append(textAbove + up)
      below.append(textBelow + down)
      moved += up + down
    }
    return (y, above, below, textAbove)
  }

  private static func fixedLineSpacing(_ text: NSAttributedString) -> NSAttributedString {
    var result: NSMutableAttributedString?
    text.enumerateAttribute(.paragraphStyle, in: NSRange(location: 0, length: text.length)) { value, range, _ in
      guard let style = value as? NSParagraphStyle, style.maximumLineHeight > 0,
        style.minimumLineHeight == style.maximumLineHeight
      else { return }
      let out = result ?? NSMutableAttributedString(attributedString: text)
      result = out
      out.addAttribute(.paragraphStyle, value: coreTextStyle(style), range: range)
    }
    return result ?? text
  }

  private static let coreTextFloatSpecs: [CTParagraphStyleSpecifier] = [
    .firstLineHeadIndent, .headIndent, .tailIndent, .minimumLineHeight, .maximumLineHeight,
    .minimumLineSpacing, .maximumLineSpacing, .paragraphSpacingBefore, .paragraphSpacing,
    .lineHeightMultiple, .defaultTabInterval,
  ]

  /// `style` as a CTParagraphStyle whose maximum line spacing is its own line spacing.
  private static func coreTextStyle(_ style: NSParagraphStyle) -> CTParagraphStyle {
#if canImport(UIKit)
    var alignment = CTTextAlignment(style.alignment)
#else
    var alignment = CTTextAlignment(rawValue: UInt8(style.alignment.rawValue)) ?? .natural
#endif
    var lineBreak = CTLineBreakMode(rawValue: UInt8(style.lineBreakMode.rawValue)) ?? .byWordWrapping
    var direction = CTWritingDirection(rawValue: Int8(style.baseWritingDirection.rawValue)) ?? .natural
    var floats: [CGFloat] = [
      style.firstLineHeadIndent, style.headIndent, style.tailIndent, style.minimumLineHeight, style.maximumLineHeight,
      style.lineSpacing, style.lineSpacing, style.paragraphSpacingBefore, style.paragraphSpacing,
      style.lineHeightMultiple, style.defaultTabInterval,
    ]
    return floats.withUnsafeMutableBufferPointer { values in
      withUnsafeMutableBytes(of: &alignment) { a in
        withUnsafeMutableBytes(of: &lineBreak) { b in
          withUnsafeMutableBytes(of: &direction) { d in
            var settings = [
              CTParagraphStyleSetting(spec: .alignment, valueSize: a.count, value: a.baseAddress!),
              CTParagraphStyleSetting(spec: .lineBreakMode, valueSize: b.count, value: b.baseAddress!),
              CTParagraphStyleSetting(spec: .baseWritingDirection, valueSize: d.count, value: d.baseAddress!),
            ]
            for (i, spec) in coreTextFloatSpecs.enumerated() {
              settings.append(CTParagraphStyleSetting(spec: spec, valueSize: MemoryLayout<CGFloat>.size, value: values.baseAddress! + i))
            }
            return CTParagraphStyleCreate(settings, settings.count)
          }
        }
      }
    }
  }

  private func currentInlineBoxMetrics(_ text: NSAttributedString) -> [CGFloat] {
    if inlineBoxNodes?.version != segmentsInvalidateVersion {
      var nodes: [MasonNode] = []
      text.enumerateAttribute(Constants.VIEW_PLACEHOLDER_KEY, in: NSRange(location: 0, length: text.length), options: .longestEffectiveRangeNotRequired) { value, _, _ in
        if let helper = value as? ViewHelper { nodes.append(helper.node) }
      }
      inlineBoxNodes = (segmentsInvalidateVersion, nodes)
    }
    guard let nodes = inlineBoxNodes?.nodes, !nodes.isEmpty else { return [] }
    var metrics: [CGFloat] = []
    metrics.reserveCapacity(nodes.count * 7)
    for node in nodes {
      let size = inlineBoxSize(node)
      metrics.append(size.width)
      metrics.append(size.height)
      metrics.append(inlineBoxBaseline(node, height: boxIsInVerticalText(node) ? size.width : size.height))
      let margins = inlineMargins(node)
      metrics.append(contentsOf: [margins.start, margins.end, margins.above, margins.below])
    }
    return metrics
  }

  internal func framesetter(for text: NSAttributedString, width: CGFloat, indent: CGFloat = 0) -> CTFramesetter {
    let base: CTFramesetter
    let boxMetrics = currentInlineBoxMetrics(text)
    if let cached = cachedFramesetter, framesetterStringVersion == segmentsInvalidateVersion, framesetterBoxMetrics == boxMetrics {
      base = cached
    } else {
      base = TextEngine.framesetter(text)
      cachedFramesetter = base
      framesetterStringVersion = segmentsInvalidateVersion
      framesetterBoxMetrics = boxMetrics
      fitted = nil
    }
    let finiteWidth = width.isFinite && width > 0 && width < 1_000_000
    let hyphenWidth: CGFloat = finiteWidth
      && (text.string as NSString).range(of: "\u{00AD}").location != NSNotFound ? width : 0
    let justify = finiteWidth && hyphenWidth == 0 ? justification : nil
    let justifyWidth: CGFloat = justify == nil ? 0 : width
    if finiteWidth && lineEdgeTrims?.version != segmentsInvalidateVersion {
      lineEdgeTrims = (segmentsInvalidateVersion, TextEngine.trimsAtLineEdges(text))
    }
    let trimWidth: CGFloat = finiteWidth && lineEdgeTrims?.any == true ? width : 0
    if hyphenWidth == 0 && indent == 0 && justifyWidth == 0 && trimWidth == 0 { return base }
    if let fitted = fitted, fitted.version == segmentsInvalidateVersion, fitted.width == hyphenWidth, fitted.indent == indent,
       fitted.justify == justifyWidth, fitted.trim == trimWidth {
      return fitted.framesetter
    }
    var source = indent == 0 ? text : TextEngine.indenting(text, indent)
    if trimWidth > 0 {
      source = TextEngine.trimmingLineEdges(source, in: wrapRect(width: trimWidth, height: 1_000_000, indent: indent))
    }
    if let justify = justify { source = TextEngine.justifying(source, justifyWidth + max(0, -indent), justify) }
    // Nothing trimmed and nothing else fitted: the text's own framesetter.
    let framesetter = hyphenWidth > 0
      ? TextEngine.fitSoftHyphens(source, hyphenWidth + max(0, -indent))
      : source === text ? base : TextEngine.framesetter(source)
    fitted = (segmentsInvalidateVersion, hyphenWidth, indent, justifyWidth, trimWidth, framesetter)
    return framesetter
  }

  private static func lineEnds(_ framesetter: CTFramesetter, _ path: CGPath) -> [Int] {
    let frame = CTFramesetterCreateFrame(framesetter, CFRange(location: 0, length: 0), path, nil)
    return (CTFrameGetLines(frame) as? [CTLine] ?? []).map {
      let range = CTLineGetStringRange($0)
      return range.location + range.length
    }
  }

  /// word-spacing: each space gets its extra advance as kerning, on top of any letter-spacing.
  /// The key is consumed, so a container flattening this text doesn't add it again.
  static func applyWordSpacing(_ text: NSMutableAttributedString) {
    guard text.length > 0 else { return }
    let chars = text.string as NSString
    var spaced: [NSRange] = []
    text.enumerateAttribute(Constants.WORD_SPACING_KEY, in: NSRange(location: 0, length: text.length)) { value, range, _ in
      guard let extra = value as? CGFloat else { return }
      spaced.append(range)
      for i in range.location..<(range.location + range.length) {
        let c = chars.character(at: i)
        guard c == 0x20 || c == 0xA0 else { continue }
        let kern = (text.attribute(.kern, at: i, effectiveRange: nil) as? CGFloat) ?? 0
        text.addAttribute(.kern, value: kern + extra, range: NSRange(location: i, length: 1))
      }
    }
    for range in spaced { text.removeAttribute(Constants.WORD_SPACING_KEY, range: range) }
  }

  /// text-align: justify: each wrapped line but the last spreads its slack as kerning.
  static func justifying(_ text: NSAttributedString, _ width: CGFloat, _ mode: Justification) -> NSAttributedString {
    let path = CGPath(rect: CGRect(x: 0, y: 0, width: width, height: 1_000_000), transform: nil)
    let frame = CTFramesetterCreateFrame(TextEngine.framesetter(text), CFRange(location: 0, length: 0), path, nil)
    guard let lines = CTFrameGetLines(frame) as? [CTLine], !lines.isEmpty else { return text }
    var origins = [CGPoint](repeating: .zero, count: lines.count)
    CTFrameGetLineOrigins(frame, CFRange(location: 0, length: 0), &origins)
    let out = NSMutableAttributedString(attributedString: text)
    let chars = text.string as NSString
    for (index, line) in lines.enumerated() {
      let range = CTLineGetStringRange(line)
      let end = range.location + range.length
      guard range.length > 0, end < chars.length, chars.character(at: end - 1) != 0x0A else { continue }
      var last = end
      while last > range.location, isBreakSpace(chars.character(at: last - 1)) { last -= 1 }
      // Where the slack goes: after each character but the last, or on each inner space.
      var gaps: [NSRange] = []
      var i = range.location
      while i < last {
        let cluster = chars.rangeOfComposedCharacterSequence(at: i)
        let next = cluster.location + cluster.length
        if next < last {
          let c = chars.character(at: cluster.location)
          if mode == .characters || c == 0x20 || c == 0xA0 { gaps.append(cluster) }
        }
        i = next
      }
      guard !gaps.isEmpty else { continue }
      let used = CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil)) - CGFloat(CTLineGetTrailingWhitespaceWidth(line))
      // A hair under the slack so the line still fits.
      let paragraph = out.attribute(.paragraphStyle, at: range.location, effectiveRange: nil) as? NSParagraphStyle
      var start = origins[index].x
      if paragraph?.baseWritingDirection == .rightToLeft {
        let first = range.location == 0 || chars.character(at: range.location - 1) == 0x0A
        start = first ? paragraph?.firstLineHeadIndent ?? 0 : paragraph?.headIndent ?? 0
      }
      let extra = (width - start - used - 0.01) / CGFloat(gaps.count)
      guard extra > 0 else { continue }
      for cluster in gaps {
        let at = NSRange(location: cluster.location + cluster.length - 1, length: 1)
        let kern = (out.attribute(.kern, at: at.location, effectiveRange: nil) as? CGFloat) ?? 0
        out.addAttribute(.kern, value: kern + extra, range: at)
      }
    }
    return out
  }

  private static func isBreakSpace(_ c: unichar) -> Bool {
    return c == 0x20 || c == 0x0A || c == 0x09 || c == 0x200B
  }

  // CoreText draws nothing at a soft hyphen and doesn't pick its breaks greedily, so every
  // soft hyphen becomes a word joiner (same length). Then, line by line, the word that didn't
  // fit breaks at its last soft hyphen whose piece fits with a hyphen, as browsers do.
  private static func fitSoftHyphens(_ text: NSAttributedString, _ width: CGFloat) -> CTFramesetter {
    let fitted = NSMutableAttributedString(attributedString: text)
    let chars = fitted.mutableString
    var softHyphens: [Int] = []
    for i in 0..<chars.length where chars.character(at: i) == 0x00AD {
      softHyphens.append(i)
      chars.replaceCharacters(in: NSRange(location: i, length: 1), with: "\u{2060}")
    }
    let path = CGPath(rect: CGRect(x: 0, y: 0, width: width, height: 1_000_000), transform: nil)
    var framesetter = TextEngine.framesetter(fitted.copy() as! NSAttributedString)
    var ends = lineEnds(framesetter, path)
    var line = 0
    while line < ends.count - 1 {
      let start = line == 0 ? 0 : ends[line - 1]
      let end = ends[line]
      var wordStart = end
      while wordStart > start, !isBreakSpace(chars.character(at: wordStart - 1)) { wordStart -= 1 }
      var wordEnd = end
      while wordEnd < chars.length, !isBreakSpace(chars.character(at: wordEnd)) { wordEnd += 1 }
      for point in softHyphens.reversed() where point >= wordStart && point < wordEnd {
        let at = NSRange(location: point, length: 1)
        chars.replaceCharacters(in: at, with: "\u{2010}")
        let trial = TextEngine.framesetter(fitted.copy() as! NSAttributedString)
        let trialEnds = lineEnds(trial, path)
        if line < trialEnds.count, trialEnds[line] == point + 1 {
          framesetter = trial
          ends = trialEnds
          break
        }
        chars.replaceCharacters(in: at, with: "\u{2060}")
      }
      line += 1
    }
    return framesetter
  }

  /// `hyphens: none`: a word joiner in place of each soft hyphen keeps offsets and forbids the break.
  private static func joinSoftHyphens(_ text: NSMutableAttributedString) {
    let chars = text.mutableString
    var found = chars.range(of: "\u{00AD}")
    while found.location != NSNotFound {
      chars.replaceCharacters(in: found, with: "\u{2060}")
      let next = found.location + 1
      found = chars.range(of: "\u{00AD}", options: [], range: NSRange(location: next, length: chars.length - next))
    }
  }

  /// `hyphens: auto`: soft hyphens where the system dictionary for the current locale breaks words.
  private static func insertHyphenationPoints(_ text: NSMutableAttributedString) {
    let locale = Locale.current as CFLocale
    guard CFStringIsHyphenationAvailableForLocale(locale), text.length > 0 else { return }
    let string = text.string as NSString
    var points: [Int] = []
    string.enumerateSubstrings(in: NSRange(location: 0, length: string.length), options: [.byWords, .substringNotRequired]) { _, word, _, _ in
      guard word.length >= 5 else { return }
      let range = CFRange(location: word.location, length: word.length)
      var before = word.location + word.length
      while true {
        let point = CFStringGetHyphenationLocationBeforeIndex(string as CFString, before, range, 0, locale, nil)
        if point == kCFNotFound || point <= word.location { break }
        if string.character(at: point - 1) != 0x00AD && string.character(at: point) != 0x00AD {
          points.append(point)
        }
        before = point
      }
    }
    for point in points.sorted(by: >) {
      let attrs = text.attributes(at: point - 1, effectiveRange: nil)
      text.insert(NSAttributedString(string: "\u{00AD}", attributes: attrs), at: point)
    }
  }

  /// Soft hyphens are break points for min-content, each piece carrying its hyphen.
  private static func breakableAtSoftHyphens(_ text: NSAttributedString) -> NSAttributedString {
    let string = text.string as NSString
    guard string.range(of: "\u{00AD}").location != NSNotFound else { return text }
    let out = NSMutableAttributedString(attributedString: text)
    let chars = out.mutableString
    var found = chars.range(of: "\u{00AD}")
    while found.location != NSNotFound {
      chars.replaceCharacters(in: found, with: "\u{2010}\u{200B}")
      let next = found.location + 2
      found = chars.range(of: "\u{00AD}", options: [], range: NSRange(location: next, length: chars.length - next))
    }
    return out
  }

  // monotonically increasing version for invalidation; cachedAttributedString is valid when
  // attributedStringVersion == segmentsInvalidateVersion
  private var segmentsInvalidateVersion: UInt64 = 0
  private var attributedStringVersion: UInt64 = 0
  // The inside list marker in the last built text.
  internal var insideMarker = ""

  // Last (version, constraintSize) collectAndCacheSegments() sent for. The
  // CTFrame itself is rebuilt every call, so it can't signal "unchanged"
  // the way Android's cached StaticLayout instance does — this pair is the
  // narrowest substitute.
  private var lastSegmentsVersion: UInt64 = UInt64.max
  fileprivate var lastSegmentsConstraintSize = CGSize(width: -1, height: -1)
  // Text-only segments the last collectAndCacheSegments built, for the layout cache.
  fileprivate var lastBuiltSegments: [CMasonSegment]?

  /// Adopt a cached measurement: push its segments to Rust as a fresh measure would.
  fileprivate func applyCachedLayout(_ entry: TextLayoutCache.Entry) {
    if !(lastSegmentsVersion == segmentsInvalidateVersion && lastSegmentsConstraintSize == entry.constraint), let ptr = node.nativePtr {
      if entry.segments.isEmpty {
        mason_node_clear_segments(node.mason.nativePtr, ptr)
      } else {
        var segments = entry.segments
        mason_node_set_segments(node.mason.nativePtr, ptr, &segments, UInt(segments.count))
      }
    }
    attributedStringVersion = segmentsInvalidateVersion
    lastSegmentsVersion = segmentsInvalidateVersion
    lastSegmentsConstraintSize = entry.constraint
    node.cachedWidth = entry.size.width
    node.cachedHeight = entry.size.height
  }

  private func currentFontMetrics() -> FontMetrics {
    let metrics = style.fontMetrics
    if metrics.ascent > 0 || metrics.descent > 0 {
      return metrics
    }

    if let fontValue = node.getDefaultAttributes()[.font],
       CFGetTypeID(fontValue as CFTypeRef) == CTFontGetTypeID() {
      let font = fontValue as! CTFont
      let scale = NSCMason.scale

      return FontMetrics(
        ascent: Float(CTFontGetAscent(font)) * scale,
        descent: Float(CTFontGetDescent(font)) * scale,
        x_height: Float(CTFontGetXHeight(font)) * scale,
        leading: Float(CTFontGetLeading(font)) * scale,
        cap_height: Float(CTFontGetCapHeight(font)) * scale
      )
    }

    return metrics
  }
  
  
  
  
  /// True when this text box has explicit fixed `Points` width and height (not `auto` or `%`),
  /// has already been laid out, contains only plain text runs (no inline-box children), and is
  /// not flattened inside a parent text container.
  private var canRepaintWithoutRelayout: Bool {
    guard node.isLayoutValid,
          !node.isAnonymous,
          node.layoutParent?.isTextHost != true,
          let view = node.view,
          view.bounds.width > 0, view.bounds.height > 0,
          style.isValueInitialized
    else { return false }
    let wt = style.getInt8(StyleKeys.WIDTH_TYPE)
    let ht = style.getInt8(StyleKeys.HEIGHT_TYPE)
    // Strictly 1 = Points (percent/calc can depend on auto-sized ancestors).
    guard wt == 1 && ht == 1 else { return false }
    // Disallow fast path whenever any non-TextNode (inline-box or nested element) child exists.
    return node.children.allSatisfy { $0 is MasonTextNode }
  }

  /// Drops cached attributed strings / framesetter and queues a redraw without
  /// dirtying the Taffy layout tree or scheduling a root layout pass.
  func invalidateForRepaint() {
    invalidateInlineSegments(false)
    if let parentContainer = node.layoutParent?.textHost {
      parentContainer.engine.invalidateForRepaint()
    }
    if let text = node.view as? MasonText {
      text.textLayer.setNeedsDisplay()
      text.setNeedsDisplay()
    } else {
      node.view?.setNeedsDisplay()
    }
  }

  /// Mark segments as needing rebuild.
  /// Propagates upward to any parent TextContainer so flattened ancestors also
  /// discard their cached attributed strings and don't return stale content.
  func invalidateInlineSegments(_ markDirty: Bool = true) {
    segmentsInvalidateVersion &+= 1
    cachedAttributedString = nil
    cachedPlainAttributedString = nil
    cachedFramesetter = nil  // framesetter derives from the attributed string
    if markDirty {
      node.markDirty()
    }
    // A flattened parent's attributed string embeds this content: invalidate it too.
    if let parentContainer = node.layoutParent?.textHost {
      parentContainer.engine.invalidateInlineSegments(markDirty)
    }
  }
  
  func invalidate() {
    if canRepaintWithoutRelayout {
      invalidateForRepaint()
      return
    }
    invalidateInlineSegments()
    (node.view as? MasonElement)?.requestLayout()
  }
  
  
  
  /// Decide whether to flatten a nested text container or treat it as inline-block
  internal func shouldFlattenTextContainer(_ container: TextContainer) -> Bool {
    if node.itemizesChildren || container.node.itemizesChildren { return false }
    let style = container.node.style

    // If style is not initialized, flatten by default
    guard style.isValueInitialized else {
      return true
    }

    // An inline-block (a button, say) is an atomic box, never merged into the text.
    if style.display == .InlineBlock { return false }
    // A filter or a blend mode needs the element's own painted box to work on.
    if !style.resolvedFilterString.isEmpty || container.node.blendMode != 0 { return false }
    if container.node.isOutOfFlowBox || container.node.holdsOutOfFlow { return false }
    
    // A background image/gradient needs a real box; a plain color is painted per
    // run when flattened, like an inline box's background on the web (and Android).
    let hasBackgroundImage: Bool = {
      // Parsed layers: the shorthand's text is never empty, it serializes the initial values.
      if !container.node.style.mBackground.layers.isEmpty { return true }
#if canImport(UIKit)
      let viewBackground = container.node.view?.backgroundColor
#else
      let viewBackground = (container.node.view as? MasonViewBase)?.backgroundColor
#endif
      if let alpha = viewBackground?.cgColor.alpha, alpha > 0 { return true }
      return false
    }()
    let hasBackground = hasBackgroundImage || container.node.style.backgroundColor != 0

    let border = style.mBorderRender
    // Check configured per-side widths (shorthand parsing sets these)
    let hasBorder = border.top.width.value > 0.0 || border.right.width.value > 0.0 || border.bottom.width.value > 0.0 || border.left.width.value > 0.0

    let padding = style.padding
    let hasPadding = padding.top.value > 0.0 || padding.right.value > 0.0 || padding.bottom.value > 0.0 || padding.left.value > 0.0

    let size = style.size
    let hasExplicitSize = size.width != .Auto || size.height != .Auto

    // Special-case Blockquote: allow flattening when it's safe to render as an inline left-bar
    if let tv = container as? MasonText, tv.type == .Blockquote {
      // If only the LEFT border is present and there is no background/padding/explicit size,
      // it's safe to flatten and draw a left-bar inline (matches web shorthand like "0 0 0 3px").
      let hasBorderOtherThanLeft = border.top.width.value > 0.0 || border.right.width.value > 0.0 || border.bottom.width.value > 0.0
      let leftOnlyBorder = border.left.width.value > 0.0 && !hasBorderOtherThanLeft

      if leftOnlyBorder && !(hasBackground || hasPadding || hasExplicitSize) {
        return true
      }

      // If any other view-like properties that affect layout or clipping are present, do NOT flatten
      if hasBackground || hasPadding || hasExplicitSize || style.mBorderRender.hasRadii() {
        return false
      }

      // If there are borders on any side other than left, avoid flattening (we'd lose those borders)
      if hasBorderOtherThanLeft {
        return false
      }

      // Otherwise flatten (left-border will be drawn inline by the text layer)
      return true
    }

    // For general containers: if it has any view properties, treat as inline-block
    if hasBackgroundImage || hasBorder || hasPadding || hasExplicitSize {
      return false
    }

    // Only has text properties: flatten it
    return true
  }
  
  
  /// Create placeholder attributed string for inline child
  private func createPlaceholder(for child: MasonNode) -> NSAttributedString {
    // If this child is floated, we do not insert an inline placeholder
    // — floated elements are positioned as native views and excluded via
    // CoreText exclusion paths, so they should not participate as inline
    // attachments in the attributed string.
    if child.style.float != .None {
      return NSAttributedString(string: "")
    }

    guard let childView = child.view else {
      return NSAttributedString(string: "")
    }
    
    let helper = ViewHelper(view: childView, mason: node.mason)
    let delegate = createRunDelegate(node: child)
    
    let placeholder = NSMutableAttributedString(string: "\u{FFFC}") // Object replacement character
    placeholder.addAttribute(kCTRunDelegateAttributeName as NSAttributedString.Key,
                             value: delegate,
                             range: NSRange(location: 0, length: 1))
    placeholder.addAttribute(Constants.VIEW_PLACEHOLDER_KEY,
                             value: helper,
                             range: NSRange(location: 0, length: 1))
    
    // IMPORTANT: Add a unique attribute to force separate runs
    // Without this, CoreText may merge adjacent placeholders into one run
    placeholder.addAttribute(NSAttributedString.Key("ViewID"),
                             value: ObjectIdentifier(child).hashValue,
                             range: NSRange(location: 0, length: 1))

    // CoreText reads a paragraph's alignment from its first character, so a box that starts
    // a line has to carry the text's paragraph style or a centred line comes out left-aligned.
    if let paragraphStyle = node.getDefaultAttributes()[.paragraphStyle] {
      placeholder.addAttribute(.paragraphStyle, value: paragraphStyle, range: NSRange(location: 0, length: 1))
    }

    return placeholder
  }
  
  
  /// Create CTRunDelegate for inline child
  /// The node is retained and passed as refCon - callbacks will read current layout values
  private func createRunDelegate(node: MasonNode) -> CTRunDelegate {
    // Retain the node and pass it as refCon
    // The callbacks will read the node's computedLayout directly
    let refCon = Unmanaged.passRetained(node).toOpaque()
    
    var callbacks = CTRunDelegateCallbacks(
      version: kCTRunDelegateCurrentVersion,
      dealloc: runDelegateDealloc,
      getAscent: runDelegateGetAscent,
      getDescent: runDelegateGetDescent,
      getWidth: runDelegateGetWidth
    )
    
    return CTRunDelegateCreate(&callbacks, refCon)!
  }
  
  
  
  // MARK: - Drawing
  /// The CSS weight of the face a run drew with; a semibold face has no bold trait.
  internal func faceWeight(_ font: CTFont) -> Int {
    let trait = (CTFontCopyTraits(font) as? [CFString: Any])?[kCTFontWeightTrait] as? NSNumber
    return cssWeight(trait: CGFloat(trait?.doubleValue ?? 0))
  }

  internal  func fakeBoldStroke(for weight: CGFloat, fontSize: CGFloat) -> CGFloat {
    switch weight {
    case ..<500: return 0
    case 500..<600: return fontSize * 0.03
    case 600..<700: return fontSize * 0.06
    case 700..<800: return fontSize * 0.1
    case 800..<900: return fontSize * 0.125
    default: return fontSize * 0.15
    }
  }

  internal static func coreTextSingleLineBaselineY(fromTop baselineY: CGFloat, in bounds: CGRect) -> CGFloat {
    return bounds.height - baselineY
  }

  /// Baseline (top-origin) that vertically centres a single line in `drawBounds`.
  /// We centre the visible cap-height block (cap-top → baseline) rather than the
  /// full ascent+descent box: the ascent's internal leading and the (usually
  /// empty) descent make full-box centring read as slightly high. This matches how
  /// Android's text lands. `capHeight <= 0` falls back to centring the glyph box.
  ///
  /// `baselineOffset` is the value getDefaultAttributes() puts on the run for loose
  /// line-heights — CoreText raises the glyphs by it at draw time, so we add it
  /// back to the baseline to cancel it out. Without this, fonts whose natural line
  /// box is much smaller than the CSS line-height render visibly high. A guard
  /// keeps the ascenders from clipping above the content top in short boxes.
  internal func singleLineBaselineFromTop(ascent: CGFloat, descent: CGFloat, capHeight: CGFloat, baselineOffset: CGFloat, in drawBounds: CGRect) -> CGFloat {
    let centred: CGFloat
    if capHeight > 0 {
      centred = drawBounds.midY + capHeight / 2
    } else {
      let extra = max(0, drawBounds.height - (ascent + descent))
      centred = drawBounds.minY + extra / 2 + ascent
    }
    // Keep the whole line box inside: ascent below the top, descent above the bottom.
    let ascenderGuard = drawBounds.minY + ascent
    let descenderGuard = drawBounds.maxY - descent
    return max(min(centred, descenderGuard), ascenderGuard) + baselineOffset
  }

  private func singleLineBaselineY(_ ctLine: CTLine, ascent: CGFloat, descent: CGFloat, in drawBounds: CGRect, bounds: CGRect) -> CGFloat {
    let topBaselineY: CGFloat
    let tall = (CTLineGetGlyphRuns(ctLine) as? [CTRun] ?? []).compactMap(Self.tallExtents).reduce(nil) { (all: (above: CGFloat, below: CGFloat)?, run) in
      (max(all?.above ?? 0, run.above), max(all?.below ?? 0, run.below))
    }
    if let provider = container as? SingleLineTextBaselineProviding {
      topBaselineY = provider.singleLineTextBaselineY(ascent: ascent, descent: descent, in: drawBounds)
    } else {
      let attrs = node.getDefaultAttributes()
      let baselineOffset = (attrs[NSAttributedString.Key.baselineOffset] as? CGFloat) ?? 0
      let capHeight: CGFloat = {
        if let fv = attrs[NSAttributedString.Key.font], CFGetTypeID(fv as CFTypeRef) == CTFontGetTypeID() { return CTFontGetCapHeight(fv as! CTFont) }
        return 0
      }()
      let fixed = (attrs[.paragraphStyle] as? NSParagraphStyle)?.maximumLineHeight ?? 0
      let line = verticalWritingMode != 0 ? drawBounds : lineRect(in: drawBounds, height: fixed > 0 ? fixed : ascent + descent)
      if let tall {
        let fixedLine = lineRect(in: drawBounds, height: tall.above + tall.below)
        topBaselineY = singleLineBaselineFromTop(ascent: tall.above, descent: tall.below, capHeight: 0, baselineOffset: baselineOffset, in: fixedLine)
      } else {
        topBaselineY = singleLineBaselineFromTop(ascent: ascent, descent: descent, capHeight: capHeight, baselineOffset: baselineOffset, in: line)
      }
    }

    return Self.coreTextSingleLineBaselineY(fromTop: topBaselineY, in: bounds)
  }

  /// `rect` with room on every side for the text shadows and the glyphs taller than their line.
  private func withInk(_ box: CGRect) -> CGRect {
    let taller = tallerInk()
    let spill = lineSpill(buildAttributedString(forMeasurement: false))
    let rect = taller > 0 || spill > 0 ? box.insetBy(dx: -taller - spill, dy: -taller) : box
    let shadows = style.resolvedTextShadows
    if shadows.isEmpty { return rect }
    let out = TextShadow.outsets(shadows)
    let room = max(out.left, out.right, out.top, out.bottom)
    return rect.insetBy(dx: -room, dy: -room)
  }

  /// What ends a line that doesn't fit: text-overflow of the element, or for loose text of its block.
  private var overflowToken: String? {
    var owner = style
    if node.isAnonymous {
      guard let block = node.layoutParent?.style, block.overflowX != .Visible else { return nil }
      switch block.display {
      case .Flex, .InlineFlex, .Grid, .InlineGrid, .GridLanes, .InlineGridLanes: return nil
      default: owner = block
      }
    }
    switch owner.textOverflow {
    case .Ellipse(let value): return value ?? "\u{2026}"
    case .Custom(let value): return value
    case .Clip: return nil
    }
  }

  /// How far unwrapped lines reach past the box, 0 when they are cut there.
  private func lineSpill(_ text: NSAttributedString) -> CGFloat {
    guard !canWrap, verticalWritingMode == 0, text.length > 0, let bounds = node.view?.bounds,
      style.overflowX == .Visible, overflowToken == nil
    else { return 0 }
    let insets = textFrameInsets()
    let room = bounds.width - (insets.map { $0.left + $0.right } ?? 0)
    let spill = maxContent(text, indent: textIndent(basis: room)) - room
    return spill > 0.5 ? min(ceil(spill), 2048) : 0
  }

  internal func drawSingleLine(text: NSAttributedString, in context: CGContext, bounds: CGRect) {
    var drawBounds = bounds
    let insets = textFrameInsets()
    if let insets {
      drawBounds = drawBounds.inset(by: insets)
      context.saveGState()
      context.clip(to: withInk(bounds))
    }

    let line = CTLineCreateWithAttributedString(text)

    var ascent: CGFloat = 0
    var descent: CGFloat = 0
    var leading: CGFloat = 0
    let _ = CGFloat(CTLineGetTypographicBounds(line, &ascent, &descent, &leading))

    let baselineY = singleLineBaselineY(line, ascent: ascent, descent: descent, in: drawBounds, bounds: bounds)
    let lineWidth = CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil))
    // A CTLine has no paragraph indent: text-indent narrows the line from its start side.
    let indent = textIndent(basis: drawBounds.width)
    let room = drawBounds.width - indent
    var drawLine: CTLine = line
    if let token = overflowToken {
      let tokenLine = CTLineCreateWithAttributedString(NSAttributedString(
        string: token,
        attributes: text.length > 0 ? text.attributes(at: 0, effectiveRange: nil) : [:]
      ))
      if let truncated = CTLineCreateTruncatedLine(line, Double(room), .end, tokenLine) {
        drawLine = truncated
      }
    }

    let rightToLeft = style.isRightToLeft
    var factor = containerAlignmentFactor
    if factor == 0 {
      switch style.resolvedTextAlign {
      case .Center: factor = 0.5
      case .Right: factor = 1
      case .Left: factor = 0
      case .End: factor = style.startsAtLeft ? 1 : 0
      case .Auto, .Start, .Justify: factor = rightToLeft ? 1 : 0
      }
    }
    // A line that doesn't fit sticks out at its end side.
    let truncates = lineWidth > room
    let free = room - (truncates ? CGFloat(CTLineGetTypographicBounds(drawLine, nil, nil, nil)) : lineWidth)
    let shift = truncates ? (rightToLeft ? free : 0) : factor * free
    let originX = drawBounds.origin.x + (rightToLeft ? 0 : indent) + shift
    let baselineOrigin = CGPoint(x: originX, y: baselineY)

    drawInlineBackgrounds(for: drawLine, at: baselineOrigin, in: context)
    drawnLines.append((drawLine, baselineOrigin, 0))
    drawSelection(in: context)

    // Draw text shadows if any
    let textShadows = style.resolvedTextShadows
    if !textShadows.isEmpty {
      for shadow in textShadows {
        context.saveGState()
        context.setShadow(offset: shadow.cgOffset, blur: shadow.blurRadius, color: shadow.color.cgColor)
        context.textPosition = baselineOrigin
        let runs = CTLineGetGlyphRuns(drawLine) as? [CTRun] ?? []
        for run in runs {
          let attrs = CTRunGetAttributes(run) as NSDictionary
          if attrs[Constants.VIEW_PLACEHOLDER_KEY] != nil { continue }
          // Skip BR spans - they cause line breaks but shouldn't render a visible glyph
          if attrs[NSAttributedString.Key("BrSpan")] != nil { continue }
          if attrs[Constants.UPRIGHT_GLYPH_KEY] != nil {
            drawUprightRun(run, attributes: attrs, at: baselineOrigin, in: context)
            continue
          }
          withGlyphShift(attrs, context) { CTRunDraw(run, context, CFRange(location: 0, length: 0)) }
        }
        context.restoreGState()
      }
    }

    // Draw runs, skipping placeholders (main text, no shadow)
    let runs = CTLineGetGlyphRuns(drawLine) as? [CTRun] ?? []
    context.textPosition = baselineOrigin
    for run in runs {
      let attrs = CTRunGetAttributes(run) as NSDictionary
      if attrs[Constants.VIEW_PLACEHOLDER_KEY] != nil { continue }
      // Skip BR spans - they cause line breaks but shouldn't render a visible glyph
      if attrs[NSAttributedString.Key("BrSpan")] != nil { continue }
      if attrs[Constants.UPRIGHT_GLYPH_KEY] != nil {
        drawUprightRun(run, attributes: attrs, at: baselineOrigin, in: context)
        continue
      }
      withGlyphShift(attrs, context) {
        if let ctFont = attrs[NSAttributedString.Key.font], CFGetTypeID(ctFont as CFTypeRef) == CTFontGetTypeID() {
          let font = ctFont as! CTFont
          let symbolicTraits = CTFontGetSymbolicTraits(font)
          let isBold = symbolicTraits.contains(.traitBold)
          let weight = attrs[NSAttributedString.Key(Constants.FONT_WEIGHT)] as? CGFloat
            ?? (CTFontCopyTraits(font) as? [CFString: Any])?[kCTFontWeightTrait as CFString] as? CGFloat ?? 0
          // Fake-bold only when a bold weight is requested but no real bold face
          // exists. `weight` is the CSS weight (100–900), so threshold is 600.
          if !isBold && weight >= 600 && faceWeight(font) < 600 {
            drawRunWithFakeBold(run, in: context, at: baselineOrigin)
          } else {
            CTRunDraw(run, context, CFRange(location: 0, length: 0))
          }
        } else {
          CTRunDraw(run, context, CFRange(location: 0, length: 0))
        }
      }
    }

    // Draw text decorations (underline, strikethrough) — CTRunDraw doesn't render these
    drawTextDecorations(for: drawLine, at: baselineOrigin, in: context)

    // Draw inline attachments
    drawInlineAttachments(
      for: drawLine,
      origin: baselineOrigin,
      frameBounds: drawBounds,
      clipRect: drawBounds,
      in: context,
      bounds: bounds
    )

    if insets != nil {
      context.restoreGState()
    }
  }
  
  
  /// Runs `draw` with the context moved along the line by the run's glyph shift (text-spacing-trim).
  @inline(__always) func withGlyphShift(_ attributes: NSDictionary, _ context: CGContext, _ draw: () -> Void) {
    guard let shift = attributes[Constants.GLYPH_SHIFT_KEY] as? CGFloat else { return draw() }
    context.translateBy(x: shift, y: 0)
    draw()
    context.translateBy(x: -shift, y: 0)
  }

  func drawRunWithFakeBold(_ run: CTRun, in context: CGContext, at lineOrigin: CGPoint, boldAmount: CGFloat = 1.0) {
    let glyphCount = CTRunGetGlyphCount(run)
    guard glyphCount > 0 else { return }
    
    var positions = [CGPoint](repeating: .zero, count: glyphCount)
    CTRunGetPositions(run, CFRange(location: 0, length: 0), &positions)
    
    // Draw multiple offsets to simulate bold
    let offsets: [CGPoint] = [
      .zero,
      CGPoint(x: boldAmount, y: 0),
      CGPoint(x: 0, y: boldAmount),
      CGPoint(x: boldAmount, y: boldAmount)
    ]
    
    for offset in offsets {
      context.textPosition = CGPoint(
        x: lineOrigin.x + offset.x,
        y: lineOrigin.y + offset.y
      )
      CTRunDraw(run, context, CFRange(location: 0, length: 0))
    }
  }
  
  
  /// white-space and text-wrap are inherited, so a block inside `<pre>` doesn't wrap either.
  internal var canWrap: Bool {
    guard node.style.isValueInitialized else { return true }
    let ws = node.style.resolvedWhiteSpace
    return !((ws == .Pre || ws == .NoWrap) || node.style.resolvedTextWrap == .NoWrap)
  }

  /// Widest line, in points, when wrapped at `width`; trailing whitespace hangs.
  internal func widestWrappedLine(at width: CGFloat) -> CGFloat {
    let text = buildAttributedString(forMeasurement: true)
    guard text.length > 0, width > 0 else { return 0 }
    let indent = textIndent(basis: width)
    let setter = framesetter(for: text, width: width, indent: indent)
    let path = CGPath(rect: wrapRect(width: width, height: 1_000_000, indent: indent), transform: nil)
    let frame = CTFramesetterCreateFrame(setter, CFRange(location: 0, length: 0), path, nil)
    let lines = CTFrameGetLines(frame) as? [CTLine] ?? []
    let clamp = lineClamp
    var widest: CGFloat = 0
    for (i, line) in lines.prefix(clamp > 0 ? clamp : lines.count).enumerated() {
      let w = CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil)) - CGFloat(CTLineGetTrailingWhitespaceWidth(line)) + (i == 0 ? indent : 0)
      widest = max(widest, w)
    }
    return widest
  }

  /// Tags a flattened span's text with its background; inner spans keep their own.
  static func withInlineBackground(_ text: NSAttributedString, _ argb: UInt32) -> NSAttributedString {
    guard argb != 0, text.length > 0 else { return text }
    let out = NSMutableAttributedString(attributedString: text)
    let color = UIColor.colorFromARGB(argb).cgColor
    out.enumerateAttribute(Constants.INLINE_BACKGROUND_KEY, in: NSRange(location: 0, length: out.length)) { value, range, _ in
      if value == nil { out.addAttribute(Constants.INLINE_BACKGROUND_KEY, value: color, range: range) }
    }
    return out
  }

  /// Paints each run's inline background over the font's ascent+descent, as the
  /// web paints an inline box's content area. Drawn before shadows and glyphs.
  private func drawInlineBackgrounds(for line: CTLine, at lineOrigin: CGPoint, in context: CGContext) {
    let runs = CTLineGetGlyphRuns(line) as NSArray
    for case let item as AnyObject in runs {
      let run = item as! CTRun
      let attrs = CTRunGetAttributes(run) as NSDictionary
      guard let value = attrs[Constants.INLINE_BACKGROUND_KEY], CFGetTypeID(value as CFTypeRef) == CGColor.typeID else { continue }
      if attrs[Constants.VIEW_PLACEHOLDER_KEY] != nil || attrs[NSAttributedString.Key("BrSpan")] != nil { continue }
      var runAscent: CGFloat = 0
      var runDescent: CGFloat = 0
      let width = CGFloat(CTRunGetTypographicBounds(run, CFRange(location: 0, length: 0), &runAscent, &runDescent, nil))
      guard width > 0 else { continue }
      var ascent = runAscent
      var descent = runDescent
      if let f = attrs[NSAttributedString.Key.font], CFGetTypeID(f as CFTypeRef) == CTFontGetTypeID() {
        ascent = CTFontGetAscent(f as! CTFont)
        descent = CTFontGetDescent(f as! CTFont)
      }
      var runPosition = CGPoint.zero
      CTRunGetPositions(run, CFRange(location: 0, length: 1), &runPosition)
      context.setFillColor(value as! CGColor)
      context.fill(CGRect(x: lineOrigin.x + runPosition.x, y: lineOrigin.y - descent, width: width, height: ascent + descent))
    }
  }

  /// Draws `text-decoration` for a CTLine from each run's DECORATION_KEY.
  /// CTRunDraw renders none of them, and CTLineDraw can't skip placeholder runs.
  private func drawTextDecorations(for line: CTLine, at lineOrigin: CGPoint, in context: CGContext) {
    let runs = CTLineGetGlyphRuns(line) as NSArray
    // Trailing whitespace at a soft wrap is not decorated.
    let visibleRight = lineOrigin.x + CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil)) - CGFloat(CTLineGetTrailingWhitespaceWidth(line))
    for case let item as AnyObject in runs {
      let run = item as! CTRun
      let attrs = CTRunGetAttributes(run) as NSDictionary
      guard let decoration = attrs[Constants.DECORATION_KEY] as? MasonTextDecoration else { continue }
      if attrs[Constants.VIEW_PLACEHOLDER_KEY] != nil { continue }
      if attrs[NSAttributedString.Key("BrSpan")] != nil { continue }

      var ascent: CGFloat = 0
      var descent: CGFloat = 0
      let width = CGFloat(CTRunGetTypographicBounds(run, CFRange(location: 0, length: 0), &ascent, &descent, nil))
      guard width > 0 else { continue }
      var runPosition = CGPoint.zero
      CTRunGetPositions(run, CFRange(location: 0, length: 1), &runPosition)
      let x0 = lineOrigin.x + runPosition.x
      let x1 = min(x0 + width, max(x0, visibleRight))

      var font: CTFont? = nil
      if let f = attrs[NSAttributedString.Key.font], CFGetTypeID(f as CFTypeRef) == CTFontGetTypeID() {
        font = (f as! CTFont)
      }
      let fontThickness = font.map { max(CTFontGetUnderlineThickness($0), 0.5) } ?? 1
      let thickness = decoration.thickness > 0 ? decoration.thickness : fontThickness
      // y-up CoreText space: the underline position is negative, below the baseline.
      let underlineY = lineOrigin.y + (font.map { CTFontGetUnderlinePosition($0) } ?? -descent * 0.3)
      let strikeY = lineOrigin.y + (font.map { CTFontGetXHeight($0) } ?? ascent * 0.5) / 2
      let overlineY = lineOrigin.y + ascent - thickness / 2

      let fallback = (attrs[NSAttributedString.Key.foregroundColor] as? UIColor) ?? .black
      let kind = decoration.line
      if kind.isSpellingError {
        strokeDecoration(context, x0, x1, underlineY, thickness, .red, .Wavy)
      } else if kind.isGrammarError {
        strokeDecoration(context, x0, x1, underlineY, thickness, UIColor(red: 0, green: 128 / 255, blue: 0, alpha: 1), .Wavy)
      } else {
        let color = decoration.color ?? fallback
        if kind.hasUnderline { strokeDecoration(context, x0, x1, underlineY, thickness, color, decoration.style) }
        if kind.hasOverline { strokeDecoration(context, x0, x1, overlineY, thickness, color, decoration.style) }
        if kind.hasLineThrough { strokeDecoration(context, x0, x1, strikeY, thickness, color, decoration.style) }
      }
    }
  }

  private func strokeDecoration(_ context: CGContext, _ x0: CGFloat, _ x1: CGFloat, _ y: CGFloat, _ thickness: CGFloat, _ color: UIColor, _ style: DecorationStyle) {
    context.saveGState()
    defer { context.restoreGState() }
    context.setStrokeColor(color.cgColor)
    context.setLineWidth(thickness)
    context.setLineCap(.butt)
    switch style {
    case .Solid:
      context.move(to: CGPoint(x: x0, y: y))
      context.addLine(to: CGPoint(x: x1, y: y))
    case .Double:
      for dy in [-thickness, thickness] {
        context.move(to: CGPoint(x: x0, y: y + dy))
        context.addLine(to: CGPoint(x: x1, y: y + dy))
      }
    case .Dotted:
      context.setLineCap(.round)
      context.setLineDash(phase: 0, lengths: [0.01, thickness * 2])
      context.move(to: CGPoint(x: x0, y: y))
      context.addLine(to: CGPoint(x: x1, y: y))
    case .Dashed:
      context.setLineDash(phase: 0, lengths: [thickness * 3, thickness * 2])
      context.move(to: CGPoint(x: x0, y: y))
      context.addLine(to: CGPoint(x: x1, y: y))
    case .Wavy:
      let amplitude = max(1, thickness)
      let half = max(2, thickness * 2)
      context.move(to: CGPoint(x: x0, y: y))
      var x = x0
      var up = true
      while x < x1 {
        let next = min(x + half, x1)
        let ctrlY = up ? y + amplitude * 2 : y - amplitude * 2
        context.addQuadCurve(to: CGPoint(x: next, y: y), control: CGPoint(x: (x + next) / 2, y: ctrlY))
        x = next
        up = !up
      }
    }
    context.strokePath()
  }
  
  
  private struct LineLayout {
    let lines: CFArray
    var origins: [CGPoint]
    let count: Int
    let clampedLast: CTLine?
    let drawBounds: CGRect
    let layoutBounds: CGRect
    let path: CGPath
    let textBaseY: CGFloat
    let grownExtents: (above: [CGFloat], below: [CGFloat])?

    func line(_ i: Int) -> CTLine {
      if i == count - 1, let last = clampedLast { return last }
      return unsafeBitCast(CFArrayGetValueAtIndex(lines, i), to: CTLine.self)
    }

    /// Where the line's own string starts in the text.
    func start(_ i: Int) -> Int {
      guard i == count - 1, clampedLast != nil else { return 0 }
      return CTLineGetStringRange(unsafeBitCast(CFArrayGetValueAtIndex(lines, i), to: CTLine.self)).location
    }
  }

  private func drawsSingleLine(_ text: NSAttributedString) -> Bool {
    return !canWrap && !TextEngine.hasLineBreak(text)
  }

  private static func justifyFactor(_ value: JustifyContent, reversed: Bool) -> CGFloat {
    switch value {
    case .Center, .SpaceAround, .SpaceEvenly: return 0.5
    case .End: return 1
    case .FlexEnd: return reversed ? 0 : 1
    case .Normal, .FlexStart, .SpaceBetween, .Stretch: return reversed ? 1 : 0
    case .Start: return 0
    }
  }

  private static func alignFactor(_ value: AlignItems) -> CGFloat {
    switch value {
    case .Center: return 0.5
    case .End, .FlexEnd: return 1
    default: return 0
    }
  }

  private var containerAlignmentFactor: CGFloat {
    guard style.isValueInitialized, verticalWritingMode == 0 else { return 0 }
    switch style.display {
    case .Flex, .InlineFlex:
      switch style.flexDirection {
      case .Row: return Self.justifyFactor(style.justifyContent, reversed: false)
      case .RowReverse: return Self.justifyFactor(style.justifyContent, reversed: true)
      default: return Self.alignFactor(style.alignItems)
      }
    case .Grid, .InlineGrid, .GridLanes, .InlineGridLanes:
      switch style.justifyItems {
      case .Center: return 0.5
      case .End, .FlexEnd: return 1
      default: return Self.justifyFactor(style.justifyContent, reversed: false)
      }
    default:
      return 0
    }
  }

  /// How far down the free height the element's own flex or grid alignment puts its text.
  private var verticalAlignmentFactor: CGFloat {
    guard style.isValueInitialized, verticalWritingMode == 0 else { return 0 }
    switch style.display {
    case .Flex, .InlineFlex:
      switch style.flexDirection {
      case .Column: return Self.justifyFactor(style.justifyContent, reversed: false)
      case .ColumnReverse: return Self.justifyFactor(style.justifyContent, reversed: true)
      default: return Self.alignFactor(style.alignItems)
      }
    case .Grid, .InlineGrid, .GridLanes, .InlineGridLanes: return Self.alignFactor(style.alignItems)
    default: return 0
    }
  }

  /// Where a line `height` tall goes in `bounds`: at the top, as on the web, unless the
  /// element's own alignment moves it. A button centres its label.
  private func lineRect(in bounds: CGRect, height: CGFloat) -> CGRect {
    let free = bounds.height - height
    if free <= 0 || container is Button { return bounds }
    return CGRect(x: bounds.minX, y: bounds.minY + verticalAlignmentFactor * free, width: bounds.width, height: height)
  }

  /// mason-core's `BASELINE_QUERY`: an available width asking for the last baseline.
  static let baselineQuery: CGFloat = -4
  /// The available height of one for the first baseline instead.
  static let firstBaseline: CGFloat = -5

  /// The first or last line's baseline from the top of a content box `size` big in pixels, where it is drawn.
  private func baselineFromTop(of size: CGSize, first: Bool) -> CGFloat {
    let scale = CGFloat(NSCMason.scale)
    let insets = textFrameInsets() ?? .zero
    let height = size.height / scale + insets.top + insets.bottom
    let width = size.width / scale + insets.left + insets.right
    guard let fromBottom = baselineFromBottom(width: width, height: height, first: first) else { return .nan }
    return (height - fromBottom - insets.top) * scale
  }

  /// How far the glyphs are lifted above the line's baseline to centre them in the line box.
  private var glyphRaise: CGFloat { (node.getDefaultAttributes()[.baselineOffset] as? CGFloat) ?? 0 }

  private func baselineFromBottom(width: CGFloat, height: CGFloat, first: Bool) -> CGFloat? {
    let text = buildAttributedString(forMeasurement: false)
    guard text.length > 0 else { return nil }
    let bounds = CGRect(x: 0, y: 0, width: width, height: height)
    if drawsSingleLine(text) {
      var drawBounds = bounds
      if let insets = textFrameInsets() { drawBounds = drawBounds.inset(by: insets) }
      var ascent: CGFloat = 0
      var descent: CGFloat = 0
      let line = CTLineCreateWithAttributedString(text)
      _ = CTLineGetTypographicBounds(line, &ascent, &descent, nil)
      return singleLineBaselineY(line, ascent: ascent, descent: descent, in: drawBounds, bounds: bounds) + glyphRaise
    }
    guard let layout = layOutLines(text, bounds: bounds) else { return nil }
    return layout.origins[first ? 0 : layout.count - 1].y + layout.textBaseY + glyphRaise
  }

  private func layOutLines(_ text: NSAttributedString, bounds: CGRect) -> LineLayout? {
    guard text.length > 0 else { return nil }

    var drawBounds = bounds

    guard drawBounds.width > 0 else { return nil }
    if let insets = textFrameInsets() {
      drawBounds = drawBounds.inset(by: insets)
      guard drawBounds.width > 0, drawBounds.height > 0 else { return nil }
    }

    // Reuses the framesetter measure() already cached for this string.
    let indent = textIndent(basis: drawBounds.width)
    let width = canWrap ? drawBounds.width : max(drawBounds.width, maxContent(text, indent: max(indent, 0)))
    let framesetter = self.framesetter(for: text, width: width, indent: indent)

    let suggestedSize = CTFramesetterSuggestFrameSizeWithConstraints(
      framesetter,
      CFRange(location: 0, length: text.length),
      nil,
      wrapRect(width: width, height: .greatestFiniteMagnitude, indent: indent).size,
      nil
    )

    // Lines beside floats need more height than the no-float suggestion; measure gave the view
    // that height, so lay out in all of it.
    let floatRects = floatExclusionRects()
    // Top-align text (matching CSS block-level behavior): no vertical offset
    let layoutBounds = CGRect(
      x: drawBounds.origin.x,
      y: drawBounds.origin.y,
      width: width,
      height: floatRects.isEmpty ? suggestedSize.height : max(suggestedSize.height, drawBounds.height)
    )

    // Build exclusion path in layout-local coordinates (origin at zero).
    // We'll flip Y so CoreText's frame-coordinate space matches the engine's top-based Y.
    let localOuter = wrapRect(width: layoutBounds.width, height: layoutBounds.height, indent: indent)
    let bezier = UIBezierPath(rect: localOuter)
    bezier.usesEvenOddFillRule = true
    // Floats beside the text, flipped into CoreText's bottom-up frame space.
    let exclusions = floatRects.map {
      CGRect(x: $0.minX, y: localOuter.height - $0.maxY, width: $0.width, height: $0.height)
    }
    // Even-odd fills any part of a hole outside the outer rect, so each is clipped to it.
    func appendHoles(_ path: UIBezierPath, inside outer: CGRect) {
      for exclusion in exclusions {
        let hole = exclusion.intersection(outer)
        if !hole.isNull && !hole.isEmpty { path.append(UIBezierPath(rect: hole)) }
      }
    }
    appendHoles(bezier, inside: localOuter)
    let path = bezier.cgPath

    var frame = CTFramesetterCreateFrame(framesetter, CFRange(location: 0, length: text.length), path, nil)

    // CoreText's suggested size can be shorter than the frame it then needs: a line clamped by
    // line-height (maximumLineHeight) that holds a taller inline box fits the suggestion but
    // not the frame, which then drops it and nothing is drawn. Lay out in the height the view
    // was given instead, growing the path downward so the lines keep their top-anchored places.
    var originShift: CGFloat = 0
    if !floatRects.isEmpty {
      // Measure's height ends at the last line's descent, and CoreText drops a line whose leading
      // runs past the frame, so let the frame run on below; the draw is clipped to the view.
      originShift = 10000
      let tallerRect = CGRect(x: localOuter.minX, y: -originShift, width: localOuter.width, height: localOuter.height + originShift)
      let taller = UIBezierPath(rect: tallerRect)
      taller.usesEvenOddFillRule = true
      appendHoles(taller, inside: tallerRect)
      frame = CTFramesetterCreateFrame(framesetter, CFRange(location: 0, length: text.length), taller.cgPath, nil)
    } else if CTFrameGetVisibleStringRange(frame).length < text.length {
      // The view was sized for every line (measure lays out in a tall frame), so lay out in one
      // as tall: lines it drops here would not be drawn.
      originShift = 10000
      let tallerRect = CGRect(x: localOuter.minX, y: -originShift, width: localOuter.width, height: localOuter.height + originShift)
      let taller = UIBezierPath(rect: tallerRect)
      taller.usesEvenOddFillRule = true
      appendHoles(taller, inside: tallerRect)
      frame = CTFramesetterCreateFrame(framesetter, CFRange(location: 0, length: text.length), taller.cgPath, nil)
    }

    let linesCF = CTFrameGetLines(frame)
    var linesCount = CFArrayGetCount(linesCF)
    guard linesCount > 0 else { return nil }

    var origins = Array(repeating: CGPoint.zero, count: linesCount)
    CTFrameGetLineOrigins(frame, CFRangeMake(0, 0), &origins)
    // Origins count from the path's bottom edge; put them back on the original path's.
    // Across, they count from its left edge, which a hanging indent moves.
    if originShift > 0 || localOuter.minX != 0 {
      for i in origins.indices {
        origins[i].y -= originShift
        origins[i].x += localOuter.minX
      }
    }

    // Unwrapped lines were laid out as wide as the longest; put each where the box has it.
    if width > drawBounds.width {
      let lines = CTFrameGetLines(frame) as? [CTLine] ?? []
      for (i, line) in lines.enumerated() {
        let free = drawBounds.width - TextEngine.visibleWidth(line) - (i == 0 ? max(indent, 0) : 0)
        let factor = flushFactor(text, line)
        let place = free < 0 ? (style.isRightToLeft ? free : 0) : factor * free
        origins[i].x += place - factor * (free + width - drawBounds.width)
      }
    }

    // Lines that hold boxes taller than a fixed line-height grow to fit them.
    var grownExtents: (above: [CGFloat], below: [CGFloat])?
    var textAbove: CGFloat = 0
    if floatRects.isEmpty, lineClamp == 0,
      let grown = grownBoxLines(CTFrameGetLines(frame) as? [CTLine] ?? [], origins, text)
    {
      for i in origins.indices { origins[i].y = grown.y[i] }
      grownExtents = (grown.above, grown.below)
      textAbove = grown.textAbove
    }

    // line-clamp: the first lines only, sitting as in a frame just that tall, the last one
    // ending in an ellipsis.
    var clampedLast: CTLine? = nil
    let clamp = lineClamp
    if clamp > 0 && linesCount > clamp {
      let cut = unsafeBitCast(CFArrayGetValueAtIndex(linesCF, clamp - 1), to: CTLine.self)
      var cutDescent: CGFloat = 0
      var endDescent: CGFloat = 0
      CTLineGetTypographicBounds(cut, nil, &cutDescent, nil)
      CTLineGetTypographicBounds(unsafeBitCast(CFArrayGetValueAtIndex(linesCF, linesCount - 1), to: CTLine.self), nil, &endDescent, nil)
      let drop = (origins[clamp - 1].y - cutDescent) - (origins[linesCount - 1].y - endDescent)
      for i in 0..<clamp { origins[i].y -= drop }
      let ellipsized = clampedLine(text, from: cut, width: drawBounds.width - (clamp == 1 ? indent : 0))
      origins[clamp - 1].x += flushFactor(text, cut) * (TextEngine.visibleWidth(cut) - TextEngine.visibleWidth(ellipsized))
      clampedLast = ellipsized
      linesCount = clamp
    }

    let factor = containerAlignmentFactor
    if factor > 0 {
      var left = CGFloat.greatestFiniteMagnitude
      var right = -CGFloat.greatestFiniteMagnitude
      for i in 0..<linesCount {
        let line = i == linesCount - 1 ? (clampedLast ?? unsafeBitCast(CFArrayGetValueAtIndex(linesCF, i), to: CTLine.self))
          : unsafeBitCast(CFArrayGetValueAtIndex(linesCF, i), to: CTLine.self)
        left = min(left, origins[i].x)
        right = max(right, origins[i].x + TextEngine.visibleWidth(line))
      }
      let free = drawBounds.width - (right - left)
      if free > 0 {
        let shift = factor * free - left
        for i in 0..<linesCount { origins[i].x += shift }
      }
    }

    // Re-anchor the vertical baseline using the font's true metrics, not
    // CoreText's frame positioning (driven by the possibly-clamped line-height).
    // A single line centers in the content box; a tight multi-line block pins
    // its first baseline to the full font ascent so ascenders/descenders fit.
    var textBaseY = layoutBounds.origin.y
    if text.length > 0,
       let fontValue = node.getDefaultAttributes()[.font],
       CFGetTypeID(fontValue as CFTypeRef) == CTFontGetTypeID() {
      let font = fontValue as! CTFont
      let fontAscent = CTFontGetAscent(font)
      let naturalLineHeight = fontAscent + CTFontGetDescent(font)
      let paragraph = text.attribute(.paragraphStyle, at: 0, effectiveRange: nil) as? NSParagraphStyle
      let maxLineHeight = paragraph?.maximumLineHeight ?? 0
      // A fixed line box puts the first line exactly as a single line in a box that tall;
      // the rest follow at the fixed pitch. CoreText's own first-line position sits higher.
      let fixedLineBox = linesCount > 1 && maxLineHeight >= naturalLineHeight
      if linesCount == 1 || fixedLineBox {
        // Boxes don't carry it, and the text may start with one.
        let baselineOffset = (node.getDefaultAttributes()[.baselineOffset] as? CGFloat) ?? 0
        // An inline box taller than the font raises the line's ascent; keep the box inside.
        // Measure the boxes' own runs: the line's ascent also grows with a line-height
        // taller than the font (minimumLineHeight), and plain text must stay centred then.
        let line0 = unsafeBitCast(CFArrayGetValueAtIndex(linesCF, 0), to: CTLine.self)
        // A box on the baseline also reaches below it by its own baseline.
        var lineAscent: CGFloat = 0
        var lineDescent: CGFloat = 0
        for run in CTLineGetGlyphRuns(line0) as! [CTRun] {
          let runAttributes = CTRunGetAttributes(run) as NSDictionary
          var runAscent: CGFloat = 0
          var runDescent: CGFloat = 0
          if let tall = Self.tallExtents(run) {
            (runAscent, runDescent) = tall
          } else {
            guard runAttributes[kCTRunDelegateAttributeName as String] != nil else { continue }
            CTRunGetTypographicBounds(run, CFRangeMake(0, 0), &runAscent, &runDescent, nil)
          }
          lineAscent = max(lineAscent, runAscent)
          lineDescent = max(lineDescent, runDescent)
        }
        let fontDescent = naturalLineHeight - fontAscent
        // Grown lines already make room for their boxes.
        let boxRaised = grownExtents == nil && (lineAscent > fontAscent + 0.5 || lineDescent > fontDescent + 0.5)
        var lineBounds = drawBounds
        if fixedLineBox {
          lineBounds.size.height = maxLineHeight
        } else {
          let needed = boxRaised ? max(lineAscent, fontAscent) + max(lineDescent, fontDescent) : naturalLineHeight
          lineBounds = lineRect(in: drawBounds, height: max(maxLineHeight, needed))
        }
        let baselineFromTop = singleLineBaselineFromTop(ascent: boxRaised ? max(lineAscent, fontAscent) : fontAscent, descent: boxRaised ? max(lineDescent, fontDescent) : fontDescent, capHeight: boxRaised ? 0 : CTFontGetCapHeight(font), baselineOffset: baselineOffset, in: lineBounds)
        textBaseY = bounds.height - origins[0].y - baselineFromTop
      } else if maxLineHeight > 0 && maxLineHeight < naturalLineHeight {
        textBaseY = bounds.height - drawBounds.origin.y - fontAscent - origins[0].y
      }
      if linesCount > 1, let above = grownExtents?.above[0], above > textAbove + 0.5 {
        textBaseY = bounds.height - drawBounds.origin.y - above - origins[0].y
      }
      if linesCount > 1, maxLineHeight > 0 {
        let free = drawBounds.height - (origins[0].y - origins[linesCount - 1].y + maxLineHeight)
        if free > 0 { textBaseY -= verticalAlignmentFactor * free }
      }
    }

    return LineLayout(lines: linesCF, origins: origins, count: linesCount, clampedLast: clampedLast,
                      drawBounds: drawBounds, layoutBounds: layoutBounds, path: path, textBaseY: textBaseY,
                      grownExtents: grownExtents)
  }

  internal func drawMultiLine(text: NSAttributedString, in context: CGContext, bounds: CGRect) {
    guard let layout = layOutLines(text, bounds: bounds) else { return }
    let drawBounds = layout.drawBounds
    let layoutBounds = layout.layoutBounds
    let linesCount = layout.count
    let textBaseY = layout.textBaseY
    var origins = layout.origins
    let grownExtents = layout.grownExtents
    func lineAt(_ i: Int) -> CTLine { layout.line(i) }

    #if DEBUG_EXCLUSION_PATH
    do {
      context.saveGState()
      context.translateBy(x: layoutBounds.origin.x, y: layoutBounds.origin.y)
      context.setAlpha(0.35)
      context.setFillColor(UIColor.systemPurple.withAlphaComponent(0.2).cgColor)
      context.setStrokeColor(UIColor.red.cgColor)
      context.setLineWidth(1.5)
      context.addPath(layout.path)
      context.drawPath(using: .eoFillStroke)
      context.restoreGState()
    }
    #endif

    context.saveGState()
    context.clip(to: withInk(bounds))

    // vertical-lr: glyphs still turn clockwise but lines stack from the left, so mirror
    // each line's block position within the content box (CoreText y-up).
    if verticalWritingMode == 2 {
      let blockLow = bounds.height - drawBounds.maxY
      let blockHigh = bounds.height - drawBounds.minY
      for i in 0..<linesCount {
        let line = lineAt(i)
        var ascent: CGFloat = 0
        var descent: CGFloat = 0
        CTLineGetTypographicBounds(line, &ascent, &descent, nil)
        if let grown = grownExtents {
          ascent = grown.above[i]
          descent = grown.below[i]
        }
        let y = origins[i].y + textBaseY
        origins[i].y = blockLow + blockHigh - y - ascent + descent - textBaseY
      }
    }

    for i in 0..<linesCount {
      let line = lineAt(i)
      let lineOrigin = CGPoint(x: layoutBounds.origin.x + origins[i].x, y: origins[i].y + textBaseY)
      drawInlineBackgrounds(for: line, at: lineOrigin, in: context)
      drawnLines.append((line, lineOrigin, layout.start(i)))
    }
    drawSelection(in: context)

    // Draw text shadows if any
    let textShadows = style.resolvedTextShadows
    if !textShadows.isEmpty {
      for shadow in textShadows {
        for i in 0..<linesCount {
          let line = lineAt(i)
          let lineOrigin = origins[i]
          // The frame was laid out with `paragraphStyle.alignment` already set
          // (getDefaultAttributes), so CoreText has already centered/right-aligned
          // this line's origin within the frame's full column width - adding a
          // second manual offset here double-applies the alignment.
          let textPos = CGPoint(x: layoutBounds.origin.x + lineOrigin.x, y: lineOrigin.y + textBaseY)
          context.saveGState()
          context.setShadow(offset: shadow.cgOffset, blur: shadow.blurRadius, color: shadow.color.cgColor)
          
          context.textPosition = textPos
          let runsCF = CTLineGetGlyphRuns(line)
          let runCount = CFArrayGetCount(runsCF)
          for j in 0..<runCount {
            let run = unsafeBitCast(CFArrayGetValueAtIndex(runsCF, j), to: CTRun.self)
            let attributes = CTRunGetAttributes(run) as NSDictionary
            if attributes[Constants.VIEW_PLACEHOLDER_KEY] != nil { continue }
            // Skip BR spans - they cause line breaks but shouldn't render a visible glyph
            if attributes[NSAttributedString.Key("BrSpan")] != nil { continue }
            if attributes[Constants.UPRIGHT_GLYPH_KEY] != nil {
              drawUprightRun(run, attributes: attributes, at: textPos, in: context)
              continue
            }
            withGlyphShift(attributes, context) { CTRunDraw(run, context, CFRange(location: 0, length: 0)) }
          }
          context.restoreGState()
        }
      }
    }

    // Draw main text (no shadow)
    for i in 0..<linesCount {
      let line = lineAt(i)
      let lineOrigin = origins[i]
      // Same double-alignment pitfall as the shadow pass above - `lineOrigin.x`
      // already reflects the paragraph style's alignment.
      context.textPosition = CGPoint(x: layoutBounds.origin.x + lineOrigin.x, y: lineOrigin.y + textBaseY)
      let runsCF = CTLineGetGlyphRuns(line)
      let runCount = CFArrayGetCount(runsCF)
      for j in 0..<runCount {
        let run = unsafeBitCast(CFArrayGetValueAtIndex(runsCF, j), to: CTRun.self)
        let attributes = CTRunGetAttributes(run) as NSDictionary
        if attributes[Constants.VIEW_PLACEHOLDER_KEY] != nil { continue }
        // Skip BR spans - they cause line breaks but shouldn't render a visible glyph
        if attributes[NSAttributedString.Key("BrSpan")] != nil { continue }
        if attributes[Constants.UPRIGHT_GLYPH_KEY] != nil {
          drawUprightRun(run, attributes: attributes, at: context.textPosition, in: context)
          continue
        }
        withGlyphShift(attributes, context) {
          if let ctFont = attributes[NSAttributedString.Key.font], CFGetTypeID(ctFont as CFTypeRef) == CTFontGetTypeID() {
            let font = ctFont as! CTFont
            let symbolicTraits = CTFontGetSymbolicTraits(font)
            let isBold = symbolicTraits.contains(.traitBold)
            // The font's traits are only read when the run carries no weight.
            let weight = attributes[NSAttributedString.Key(Constants.FONT_WEIGHT)] as? CGFloat
              ?? (CTFontCopyTraits(font) as? [CFString: Any])?[kCTFontWeightTrait as CFString] as? CGFloat ?? 0
            // Fake-bold only when a bold weight is requested but no real bold face
            // exists. `weight` is the CSS weight (100–900), so threshold is 600.
            if !isBold && weight >= 600 && faceWeight(font) < 600 {
              drawRunWithFakeBold(run, in: context, at: CGPoint(x: layoutBounds.origin.x + lineOrigin.x, y: lineOrigin.y + textBaseY))
            } else {
              CTRunDraw(run, context, CFRange(location: 0, length: 0))
            }
          } else {
            CTRunDraw(run, context, CFRange(location: 0, length: 0))
          }
        }
      }

      // Draw text decorations (underline, strikethrough) for this line
      drawTextDecorations(for: line, at: CGPoint(x: layoutBounds.origin.x + lineOrigin.x, y: lineOrigin.y + textBaseY), in: context)
    }

    context.restoreGState()

    guard text.containsAttachments else { return }

    for i in 0..<linesCount {
      let line = lineAt(i)
      // Where the line's text was drawn, padding offset included.
      let lineOrigin = CGPoint(x: layoutBounds.origin.x + origins[i].x, y: origins[i].y + textBaseY)
      drawInlineAttachments(for: line, origin: lineOrigin, frameBounds: layoutBounds, clipRect: drawBounds, in: context, bounds: bounds)
    }
  }
  
  
  private static func visibleWidth(_ line: CTLine) -> CGFloat {
    return CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil)) - CGFloat(CTLineGetTrailingWhitespaceWidth(line))
  }

  /// How far into its free space alignment puts `line`: 0 at the left, 0.5 centred, 1 right.
  private func flushFactor(_ text: NSAttributedString, _ line: CTLine) -> CGFloat {
    let start = CTLineGetStringRange(line).location
    let paragraph = start < text.length ? text.attribute(.paragraphStyle, at: start, effectiveRange: nil) as? NSParagraphStyle : nil
    switch paragraph?.alignment ?? .natural {
    case .center: return 0.5
    case .right: return 1
    case .left: return 0
    default: return style.isRightToLeft ? 1 : 0
    }
  }

  /// The last line line-clamp shows: `line`'s own text and an ellipsis, cut back to fit
  /// `width` when they don't.
  private func clampedLine(_ text: NSAttributedString, from line: CTLine, width: CGFloat) -> CTLine {
    let range = CTLineGetStringRange(line)
    let string = text.string as NSString
    var end = min(range.location + range.length, text.length)
    while end > range.location {
      let c = string.character(at: end - 1)
      guard c == 0x20 || c == 0x0A || c == 0x09 || c == 0x200B else { break }
      end -= 1
    }
    let content = NSMutableAttributedString(attributedString: text.attributedSubstring(from: NSRange(location: range.location, length: end - range.location)))
    var attrs = content.length > 0 ? content.attributes(at: content.length - 1, effectiveRange: nil) : node.getDefaultAttributes()
    for key in [kCTRunDelegateAttributeName as NSAttributedString.Key, Constants.VIEW_PLACEHOLDER_KEY, NSAttributedString.Key("ViewID"), NSAttributedString.Key("BrSpan"), .attachment, TextEngine.marginEndKey] {
      attrs.removeValue(forKey: key)
    }
    let ellipsis = NSAttributedString(string: "\u{2026}", attributes: attrs)
    content.append(ellipsis)
    let full = CTLineCreateWithAttributedString(content)
    return CTLineCreateTruncatedLine(full, Double(max(width, 0)), .end, CTLineCreateWithAttributedString(ellipsis)) ?? full
  }

  private func drawInlineAttachments(
      for line: CTLine,
      origin: CGPoint,
      frameBounds: CGRect,
      clipRect: CGRect,
      in context: CGContext,
      bounds: CGRect
    ) {
      let runs = CTLineGetGlyphRuns(line) as? [CTRun] ?? []
      let glyphRaise = self.glyphRaise
      
      for run in runs {
        let attrs = CTRunGetAttributes(run) as NSDictionary
        
        guard let helper = attrs[Constants.VIEW_PLACEHOLDER_KEY] as? ViewHelper else {
          continue
        }
        
        var ascent: CGFloat = 0
        var descent: CGFloat = 0
        let _ = CGFloat(CTRunGetTypographicBounds(run, CFRange(location: 0, length: 0), &ascent, &descent, nil))
        
        var runPosition = CGPoint.zero
        CTRunGetPositions(run, CFRange(location: 0, length: 1), &runPosition)
        
        // Along the line, then across it: vertical text runs its lines down the page.
        let vertical = verticalWritingMode != 0
        let size = inlineBoxSize(helper.node)
        let childWidth = vertical ? size.height : size.width
        let childHeight = vertical ? size.width : size.height
        
        // Context is already in CoreText coordinates (flipped in drawText/drawMultiLine)
        // So use CoreText coordinates directly
        let margins = inlineMargins(helper.node)
        let ctX = origin.x + runPosition.x + margins.start
        // Baseline minus descent = bottom of the box. The text's glyphs are raised to centre
        // them in their line box (getDefaultAttributes), so the box is too.
        let ctY = origin.y + glyphRaise - descent + margins.below
        
        let drawRect = CGRect(x: ctX, y: ctY, width: childWidth, height: childHeight)
        
        // The box is a real subview; record where the text left room for it.
        guard helper.view != nil else { continue }
        drawnBoxes.append((drawRect, InlineNodeRef(helper.node)))
      }
    }

  /// Where the last draw put the text and boxes of `node` and the elements in it, one rect a line.
  internal func inlineRects(of node: MasonNode) -> [CGRect] {
    var rects: [CGRect] = []
    for (line, origin, _) in drawnLines {
      var ascent: CGFloat = 0
      var descent: CGFloat = 0
      _ = CTLineGetTypographicBounds(line, &ascent, &descent, nil)
      var rect = CGRect.null
      for run in CTLineGetGlyphRuns(line) as? [CTRun] ?? [] {
        let attrs = CTRunGetAttributes(run) as NSDictionary
        guard TextEngine.isInside((attrs[TextEngine.inlineNodeKey] as? InlineNodeRef)?.node, node) else { continue }
        var position = CGPoint.zero
        CTRunGetPositions(run, CFRange(location: 0, length: 1), &position)
        let width = CGFloat(CTRunGetTypographicBounds(run, CFRange(location: 0, length: 0), nil, nil, nil))
        rect = rect.union(CGRect(x: origin.x + position.x, y: origin.y - descent, width: width, height: ascent + descent))
      }
      if !rect.isNull { rects.append(rect.applying(drawnTransform)) }
    }
    return rects
  }

  /// Where the last draw left room for [node]'s box, in the view's coordinates.
  internal func drawnBoxFrame(for node: MasonNode) -> CGRect? {
    guard let box = drawnBoxes.first(where: { $0.node.node === node }) else { return nil }
    return box.rect.applying(drawnTransform)
  }

  /// The views of the inline boxes in the current text.
  internal func inlineBoxViews() -> [UIView] {
    let text = buildAttributedString(forMeasurement: false)
    // A fixed box already in its host stays there.
    var views = outOfFlow.compactMap { $0.fixedOriginalSuperview == nil ? $0.view : nil }
    text.enumerateAttribute(Constants.VIEW_PLACEHOLDER_KEY, in: NSRange(location: 0, length: text.length)) { value, _, _ in
      if let view = (value as? ViewHelper)?.view { views.append(view) }
    }
    return views
  }
  
  
  /// writing-mode: 1 for vertical-rl, 2 for vertical-lr, 0 for horizontal text.
  internal var verticalWritingMode: UInt8 {
    let mode = style.resolvedWritingMode
    return mode == 1 || mode == 2 ? mode : 0
  }

  /// Border and padding in the text's own frame, nil when there are none. Vertical text is drawn
  /// turned clockwise, so its line-start side is the physical top and its first-line side the
  /// physical right.
  private func textFrameInsets() -> UIEdgeInsets? {
    let layout = node.computedLayout
    let border = layout.border
    let padding = layout.padding
    if border.isEmpty() && padding.isEmpty() { return nil }
    let scale = NSCMason.scale
    let top = CGFloat((border.top + padding.top) / scale)
    let left = CGFloat((border.left + padding.left) / scale)
    let bottom = CGFloat((border.bottom + padding.bottom) / scale)
    let right = CGFloat((border.right + padding.right) / scale)
    if verticalWritingMode != 0 {
      return UIEdgeInsets(top: right, left: top, bottom: left, right: bottom)
    }
    return UIEdgeInsets(top: top, left: left, bottom: bottom, right: right)
  }

  /// How far the glyph ink of wrapping text overflows its box when its line-height is tighter
  /// than the font's ascent plus descent: the first line's ascent and the last line's descent
  /// stick out by half of it each, as CSS's negative half-leading puts them.
  func inkOverflow() -> (lines: CGSize, total: CGSize) {
    let overflow = lineOverflow() / 2
    let lines = verticalWritingMode != 0 ? CGSize(width: overflow, height: 0) : CGSize(width: 0, height: overflow)
    var size = lines
    let taller = tallerInk()
    if verticalWritingMode != 0 { size.width += taller } else { size.height += taller }
    size.width += lineSpill(buildAttributedString(forMeasurement: false))
    let shadows = style.resolvedTextShadows
    if !shadows.isEmpty {
      let out = TextShadow.outsets(shadows)
      size.width += max(out.left, out.right)
      size.height += max(out.top, out.bottom)
    }
    return (lines, size)
  }

  /// How much taller than the element's own font a font inside its fixed lines is.
  private func tallerInk() -> CGFloat {
    let text = buildAttributedString(forMeasurement: false)
    guard text.length > 0, let value = node.getDefaultAttributes()[.font], CFGetTypeID(value as CFTypeRef) == CTFontGetTypeID() else { return 0 }
    let own = value as! CTFont
    let height = CTFontGetAscent(own) + CTFontGetDescent(own)
    var tallest = height
    text.enumerateAttribute(.font, in: NSRange(location: 0, length: text.length)) { value, range, _ in
      guard let value, CFGetTypeID(value as CFTypeRef) == CTFontGetTypeID(),
        range.length < text.length, text.attribute(Constants.LINE_BOX_KEY, at: range.location, effectiveRange: nil) == nil
      else { return }
      let font = value as! CTFont
      tallest = max(tallest, CTFontGetAscent(font) + CTFontGetDescent(font))
    }
    return tallest - height
  }

  func lineOverflow() -> CGFloat {
    let text = buildAttributedString(forMeasurement: false)
    guard text.length > 0, !drawsSingleLine(text),
      let paragraph = text.attribute(.paragraphStyle, at: 0, effectiveRange: nil) as? NSParagraphStyle,
      paragraph.maximumLineHeight > 0,
      let fv = node.getDefaultAttributes()[.font], CFGetTypeID(fv as CFTypeRef) == CTFontGetTypeID()
    else { return 0 }
    let font = fv as! CTFont
    return max(0, CTFontGetAscent(font) + CTFontGetDescent(font) - paragraph.maximumLineHeight)
  }

  /// Flattened into a parent text container, whose layer draws this text.
  internal var isDrawnByParent: Bool {
    guard let parentNode = node.layoutParent, let parentContainer = MasonViewKind.textContainer(parentNode.view) else { return false }
    return parentContainer.engine.shouldFlattenTextContainer(container)
  }

  /// The selection's highlight, between the inline backgrounds and the glyphs.
  private func drawSelection(in context: CGContext) {
    guard let host = container as? MasonText, host.selectedRange.length > 0 else { return }
    context.saveGState()
    context.setFillColor(host.selectionColor.cgColor)
    for part in MasonTextSelection.parts(host) {
      for rect in drawnLines.indices.flatMap({ lineRects($0, part) }) {
        // On whole pixels, so lines meet without a seam.
        let box = context.convertToDeviceSpace(rect)
        let left = box.minX.rounded(), top = box.minY.rounded()
        context.fill(context.convertToUserSpace(CGRect(x: left, y: top, width: box.maxX.rounded() - left, height: box.maxY.rounded() - top)))
      }
    }
    context.restoreGState()
  }

  func drawText(context: CGContext, rect: CGRect){
    if isDrawnByParent {
      drawnLines.removeAll()
      drawState = .idle
      return
    }
    drawState = .drawing
    // Build attributed string for drawing (uses cache if valid)
    let text = buildAttributedString(forMeasurement: false)
    drawnLines.removeAll(keepingCapacity: true)
    drawnBoxes.removeAll(keepingCapacity: true)
    accessibilityElementsCache = nil
    context.saveGState()
    context.textMatrix = .identity
    // A rect away from the origin (the ink layer's, larger than the box) draws from its corner.
    let origin = CGAffineTransform(translationX: rect.minX, y: rect.minY)
    context.translateBy(x: rect.minX, y: rect.minY)
    var rect = CGRect(origin: .zero, size: rect.size)
    if verticalWritingMode != 0 {
      // Lines run down the box and stack from the right, glyphs turned clockwise:
      // CoreText's (x, y) lands at (y, x). vertical-lr mirrors its lines in drawMultiLine.
      let turn = CGAffineTransform(a: 0, b: 1, c: 1, d: 0, tx: 0, ty: 0)
      drawnTransform = turn.concatenating(origin)
      context.concatenate(turn)
      rect = CGRect(x: 0, y: 0, width: rect.height, height: rect.width)
    } else {
      drawnTransform = CGAffineTransform(a: 1, b: 0, c: 0, d: -1, tx: 0, ty: rect.height).concatenating(origin)
      context.translateBy(x: 0, y: rect.height)
      context.scaleBy(x: 1.0, y: -1.0)
    }

    if drawsSingleLine(text) {
      drawSingleLine(text: text, in: context, bounds: rect)
      context.restoreGState()
      drawState = .idle
      return
    }
    // Multi-line text (or has explicit line breaks)
    drawMultiLine(text: text, in: context, bounds: rect)
    context.restoreGState()
    drawState = .idle
  }
  
  
  /// Collapses each run of spaces and tabs to one space, which keeps the attributes of the
  /// run's first character, so inner ranges (bold, links, inline boxes) survive.
  static func collapsingWhitespace(_ text: NSAttributedString) -> NSMutableAttributedString {
    let result = NSMutableAttributedString(attributedString: text)
    // Only a tab or two spaces in a row change anything; most text has neither.
    var prevSpace = false
    var collapsible = false
    for unit in text.string.utf16 {
      if unit == 0x09 || (unit == 0x20 && prevSpace) {
        collapsible = true
        break
      }
      prevSpace = unit == 0x20
    }
    guard collapsible, let rx = horizontalWsRegex else { return result }
    let matches = rx.matches(in: text.string, options: [], range: NSRange(location: 0, length: result.length))
    let ns = text.string as NSString
    for match in matches.reversed() where !(match.range.length == 1 && ns.character(at: match.range.location) == 0x20) {
      result.replaceCharacters(in: match.range, with: " ")
    }
    return result
  }

  /// White space HTML may collapse: spaces, tabs and line breaks. A no-break space (U+00A0) and the
  /// other Unicode spaces are content, so they are never trimmed or merged.
  static let collapsibleWhitespace = CharacterSet(charactersIn: " \t\n\r\u{000C}")

  /// Whether this element's text starts / ends with collapsible white space, looking through
  /// flattened inline children; nil when there is no text at that edge.
  ///
  /// A flattened element's own build trims its edges as if it were a whole block, so
  /// `<span>a</span><span> b</span>` would read "ab". The parent puts one space back at an edge
  /// that had one, and its separator logic then keeps exactly one at the boundary, as browsers do.
  private func edgeWhitespace(atStart: Bool) -> Bool? {
    for child in (atStart ? node.children : node.children.reversed()) {
      if child.view is MasonBr.FakeView { return false }
      if let textNode = child as? MasonTextNode {
        let text = textNode.attributed().string
        guard let scalar = atStart ? text.unicodeScalars.first : text.unicodeScalars.last else { continue }
        return TextEngine.collapsibleWhitespace.contains(scalar)
      }
      if child.style.isValueInitialized && child.style.display == .None { continue }
      if child.isOutOfFlowBox { continue }
      if let textView = MasonViewKind.textContainer(child.view), shouldFlattenTextContainer(textView) {
        if let edge = textView.engine.edgeWhitespace(atStart: atStart) { return edge }
        continue
      }
      // An inline box or other placeholder.
      return false
    }
    return nil
  }

  /// Whether the text has an explicit line break (from <br>); NSString's search
  /// avoids walking the whole string as Swift Characters.
  static func hasLineBreak(_ text: NSAttributedString) -> Bool {
    return (text.string as NSString).range(of: "\n").location != NSNotFound
  }

  /// Out-of-flow boxes met in the built text, flattened elements' included: subviews over it.
  private(set) var outOfFlow: [MasonNode] = []

  /// `nested` builds a flattened child's piece for its parent's text, without the upright
  /// glyphs of vertical text: the parent marks the whole text once.
  internal func buildAttributedString(forMeasurement: Bool = false, nested: Bool = false) -> NSAttributedString {
    if node.itemizesChildren { return NSAttributedString() }
    // Return cached version if valid
    if let cached = cachedAttributedString, attributedStringVersion == segmentsInvalidateVersion {
      return nested ? (cachedPlainAttributedString ?? cached) : cached
    }
    
    if isBuilding {
        // Never return empty — return last known good value
        return (nested ? cachedPlainAttributedString : nil) ?? cachedAttributedString ?? NSMutableAttributedString()
    }
    
    isBuilding = true
    defer { isBuilding = false }
    
    // build `composed` from child fragments using HTML-like whitespace collapsing
    // Text nodes already folded collapsible line breaks into spaces; a "\n" left is a <br> or pre-line.
    let wsSet = TextEngine.collapsibleWhitespace
    // pre, pre-wrap and break-spaces keep every space; only their wrapping differs. white-space
    // inherits, so a span with no value of its own follows its <p>.
    let whiteSpace = node.style.resolvedWhiteSpace
    let preservesSpaces = whiteSpace == .Pre || whiteSpace == .PreWrap || whiteSpace == .BreakSpaces

    let composed = NSMutableAttributedString()
    var prevEndedWithWhitespace = false
    var lifted: [MasonNode] = []

    for (_, child) in node.children.enumerated() {
      var fragment: NSAttributedString?
      if child.view is MasonBr.FakeView {
        // Use newline character for line break
        let brString = NSMutableAttributedString(string: "\n")
        
        let attrs = node.getDefaultAttributes()
        
        brString.addAttribute(NSAttributedString.Key("BrSpan"), value: true, range: NSRange(location: 0, length: 1))
        brString.addAttributes(attrs, range: NSRange(location: 0, length: 1))
        
        fragment = brString
        
        // Since a line break ends any previous whitespace sequence
        prevEndedWithWhitespace = true
        
      }else if let textNode = child as? MasonTextNode {
        fragment = textNode.attributed()
      } else if child.style.isValueInitialized && child.style.display == .None {
        fragment = nil
      } else if child.isOutOfFlowBox {
        lifted.append(child)
        continue
      } else if let textView = MasonViewKind.textContainer(child.view) {
        if shouldFlattenTextContainer(textView) {
          let piece = NSMutableAttributedString(attributedString: TextEngine.withInlineBackground(textView.engine.buildAttributedString(forMeasurement: forMeasurement, nested: true), textView.node.style.resolvedBackgroundColor))
          if piece.length > 0 {
            TextEngine.markMargins(piece, child)
            let text = piece.string as NSString
            if textView.engine.edgeWhitespace(atStart: true) == true,
               let first = UnicodeScalar(text.character(at: 0)), !wsSet.contains(first) {
              piece.insert(NSAttributedString(string: " ", attributes: piece.attributes(at: 0, effectiveRange: nil)), at: 0)
            }
            let last = piece.length - 1
            if textView.engine.edgeWhitespace(atStart: false) == true,
               let end = UnicodeScalar((piece.string as NSString).character(at: last)), !wsSet.contains(end) {
              piece.append(NSAttributedString(string: " ", attributes: piece.attributes(at: last, effectiveRange: nil)))
            }
          }
          lifted += textView.engine.outOfFlow
          // Nested elements marked their own ranges first, so the innermost wins.
          let ref = InlineNodeRef(child)
          piece.enumerateAttribute(TextEngine.inlineNodeKey, in: NSRange(location: 0, length: piece.length)) { value, range, _ in
            if value == nil { piece.addAttribute(TextEngine.inlineNodeKey, value: ref, range: range) }
          }
          fragment = piece
        } else {
          fragment = createPlaceholder(for: child)
        }
      } else if (child.view != nil && child.nativePtr != nil) {
        fragment = createPlaceholder(for: child)
      }
      
      if let frag = fragment, frag.length > 0 {
          if frag.attribute(NSAttributedString.Key("BrSpan"), at: 0, effectiveRange: nil) != nil {
              composed.append(frag)
              prevEndedWithWhitespace = true
              continue
          }
      }

      guard let frag = fragment, frag.length > 0 else {
        // append empty frag (or skip) but update flags if needed
        if let frag = fragment {
          composed.append(frag)
          // update whitespace flag if the fragment contains text
          if frag.length > 0 {
            let first = (frag.string as NSString).substring(with: NSRange(location: 0, length: 1))
            prevEndedWithWhitespace = wsSet.contains(first.unicodeScalars.first!)
          } else {
            prevEndedWithWhitespace = false
          }
        }
        continue
      }

      // If white-space preserves spaces, keep the fragment exactly
      if preservesSpaces {
        // append directly (no collapsing)
        composed.append(frag)
        let lastChar = (frag.string as NSString).substring(with: NSRange(location: frag.length - 1, length: 1))
        prevEndedWithWhitespace = wsSet.contains(lastChar.unicodeScalars.first!)
        continue
      }

      // Non-pre handling: collapse whitespace inside fragment to single spaces
      // But preserve attachments/placeholders intact
      let hasAttachment = (frag.attribute(Constants.VIEW_PLACEHOLDER_KEY, at: 0, effectiveRange: nil) != nil)
        || (frag.attribute(.attachment, at: 0, effectiveRange: nil) != nil)

      if hasAttachment {
        // White space before a box is one space, and none at the start of a line.
        if prevEndedWithWhitespace {
          let lastIndex = composed.length - 1
          let last = lastIndex >= 0 ? composed.attributes(at: lastIndex, effectiveRange: nil) : [:]
          let needsSpace = lastIndex >= 0 && last[NSAttributedString.Key("BrSpan")] == nil
            && !(UnicodeScalar((composed.string as NSString).character(at: lastIndex)).map { wsSet.contains($0) } ?? false)
          if needsSpace {
            // The space keeps the attributes of the text before it, as a space between
            // two runs of text does; bare, it has no font, colour or paragraph style.
            var sepAttrs = last
            if sepAttrs[.font] == nil { sepAttrs[.font] = node.getDefaultAttributes()[.font] }
            if sepAttrs[.paragraphStyle] == nil { sepAttrs[.paragraphStyle] = node.getDefaultAttributes()[.paragraphStyle] }
            composed.append(NSAttributedString(string: " ", attributes: sepAttrs))
          }
        }
        composed.append(frag)
        prevEndedWithWhitespace = false
        continue
      }

      // For normal text fragment: collapse internal whitespace, keeping the
      // attributes of a flattened element's inner ranges.
      let raw = frag.string
      let collapsedFrag = TextEngine.collapsingWhitespace(frag)
      let collapsed = collapsedFrag.string

      if collapsed.isEmpty {
        // nothing to append but mark prevEndedWithWhitespace if original had whitespace
        prevEndedWithWhitespace = raw.unicodeScalars.allSatisfy { wsSet.contains($0) }
        continue
      }

      // Determine starts/ends with space for collapsed fragment
      let startsWithSpace = collapsed.first?.unicodeScalars.first.map { wsSet.contains($0) } ?? false
      let endsWithSpace = collapsed.last?.unicodeScalars.first.map { wsSet.contains($0) } ?? false

      // prepare fragment attributes for the collapsed text
      let attrs = frag.attributes(at: 0, effectiveRange: nil)
      // strip leading/trailing single spaces from collapsed when appending (we'll handle separator)
      let middle = collapsedFrag
      if startsWithSpace && middle.length > 0 { middle.deleteCharacters(in: NSRange(location: 0, length: 1)) }
      if endsWithSpace && middle.length > 0 { middle.deleteCharacters(in: NSRange(location: middle.length - 1, length: 1)) }

      // Insert separator if needed: if composed not empty and (prevEndedWithWhitespace || startsWithSpace)
      if composed.length > 0 && (prevEndedWithWhitespace || startsWithSpace) {
        // ensure one space between pieces (avoid double-space)
        let lastIndex = composed.length - 1
        var lastIsSpace = false
        if lastIndex >= 0 {
          let lastChar = (composed.string as NSString).substring(with: NSRange(location: lastIndex, length: 1))
          lastIsSpace = wsSet.contains(lastChar.unicodeScalars.first!)
        }
        if !lastIsSpace {
          // The space keeps the attributes of the text it came from, so a span's
          // background or decoration doesn't extend over the preceding space.
          var sepAttrs = attrs
          if prevEndedWithWhitespace && !startsWithSpace && lastIndex >= 0 {
            let prev = composed.attributes(at: lastIndex, effectiveRange: nil)
            if prev[Constants.VIEW_PLACEHOLDER_KEY] == nil && prev[.attachment] == nil && prev[NSAttributedString.Key("BrSpan")] == nil {
              sepAttrs = prev
            }
          }
          if sepAttrs[.font] == nil { sepAttrs[.font] = node.getDefaultAttributes()[.font] }
          if sepAttrs[.paragraphStyle] == nil { sepAttrs[.paragraphStyle] = node.getDefaultAttributes()[.paragraphStyle] }
          composed.append(NSAttributedString(string: " ", attributes: sepAttrs))
        }
      }

      // append the trimmed/collapsed middle text with its own attributes
      if middle.length > 0 {
        composed.append(middle)
      }

      // update prevEndedWithWhitespace to endsWithSpace
      prevEndedWithWhitespace = endsWithSpace
    }

    outOfFlow = lifted

    // After all fragments, trim single trailing space (HTML collapses trailing block-end whitespace)
    if composed.length > 0 && !preservesSpaces {
      let lastIndex = composed.length - 1
      let lastChar = (composed.string as NSString).substring(with: NSRange(location: lastIndex, length: 1))
      if wsSet.contains(lastChar.unicodeScalars.first!) {
        // only remove if last char is not an attachment
        let isAttachment = (composed.attribute(Constants.VIEW_PLACEHOLDER_KEY, at: lastIndex, effectiveRange: nil) != nil)
          || (composed.attribute(.attachment, at: lastIndex, effectiveRange: nil) != nil)
        if !isAttachment {
          composed.deleteCharacters(in: NSRange(location: lastIndex, length: 1))
        }
      }
    }

    // `none` never breaks at a soft hyphen; `auto` adds the dictionary's break points.
    switch style.resolvedHyphens {
    case 1: TextEngine.joinSoftHyphens(composed)
    case 2: TextEngine.insertHyphenationPoints(composed)
    default: break
    }

    // An inside list marker leads the item's text, so wrapped lines run under it.
    insideMarker = (node.view as? MasonText).map { MasonUIView.insideMarker(for: $0) } ?? ""
    if !insideMarker.isEmpty {
      var attrs = node.getDefaultAttributes()
      for key: NSAttributedString.Key in [.backgroundColor, .underlineStyle, .strikethroughStyle, Constants.DECORATION_KEY] {
        attrs.removeValue(forKey: key)
      }
      composed.insert(NSAttributedString(string: insideMarker, attributes: attrs), at: 0)
    }

    TextEngine.applyWordSpacing(composed)

    // CoreText takes a paragraph's style from its first run, which may come from an inline element.
    if composed.length > 0, !isDrawnByParent,
      let own = node.getDefaultAttributes()[.paragraphStyle] as? NSParagraphStyle, own.maximumLineHeight > 0
    {
      let whole = NSRange(location: 0, length: composed.length)
      composed.enumerateAttribute(Constants.LINE_BOX_KEY, in: whole) { value, range, _ in
        guard let height = value as? CGFloat else { return }
        composed.addAttribute(.paragraphStyle, value: own, range: range)
        if height <= own.maximumLineHeight + 0.5 { composed.removeAttribute(Constants.LINE_BOX_KEY, range: range) }
      }
    }

    // The paragraph's line box raises its glyphs to centre them (getDefaultAttributes). Runs
    // merged in from inline elements sit on the same lines, so they get the same raise.
    let raise = glyphRaise
    if composed.length > 0 {
      let whole = NSRange(location: 0, length: composed.length)
      composed.enumerateAttributes(in: whole) { attrs, range, _ in
        if (attrs[.baselineOffset] as? CGFloat ?? 0) != raise && attrs[Constants.VIEW_PLACEHOLDER_KEY] == nil {
          composed.addAttribute(.baselineOffset, value: raise, range: range)
        }
      }
    }

    // Wrap with Unicode bidi control characters when unicode-bidi requires
    // character-level overrides beyond what paragraph direction provides.
    let bidi = Int(style.resolvedUnicodeBidi)
    let isRTL = style.isRightToLeft
    
    let result: NSAttributedString
    switch bidi {
    case 1: // embed: LRE (U+202A) or RLE (U+202B) + PDF (U+202C)
      let wrapped = NSMutableAttributedString()
      wrapped.append(NSAttributedString(string: isRTL ? "\u{202B}" : "\u{202A}"))
      wrapped.append(composed)
      wrapped.append(NSAttributedString(string: "\u{202C}"))
      result = wrapped
    case 2: // bidi-override: LRO (U+202D) or RLO (U+202E) + PDF (U+202C)
      let wrapped = NSMutableAttributedString()
      wrapped.append(NSAttributedString(string: isRTL ? "\u{202E}" : "\u{202D}"))
      wrapped.append(composed)
      wrapped.append(NSAttributedString(string: "\u{202C}"))
      result = wrapped
    case 3: // isolate: LRI (U+2066) or RLI (U+2067) + PDI (U+2069)
      let wrapped = NSMutableAttributedString()
      wrapped.append(NSAttributedString(string: isRTL ? "\u{2067}" : "\u{2066}"))
      wrapped.append(composed)
      wrapped.append(NSAttributedString(string: "\u{2069}"))
      result = wrapped
    case 4: // isolate-override: LRI/RLI + LRO/RLO + content + PDF + PDI
      let wrapped = NSMutableAttributedString()
      wrapped.append(NSAttributedString(string: isRTL ? "\u{2067}" : "\u{2066}"))
      wrapped.append(NSAttributedString(string: isRTL ? "\u{202E}" : "\u{202D}"))
      wrapped.append(composed)
      wrapped.append(NSAttributedString(string: "\u{202C}"))
      wrapped.append(NSAttributedString(string: "\u{2069}"))
      result = wrapped
    case 5: // plaintext: FSI (U+2068) + PDI (U+2069)
      let wrapped = NSMutableAttributedString()
      wrapped.append(NSAttributedString(string: "\u{2068}"))
      wrapped.append(composed)
      wrapped.append(NSAttributedString(string: "\u{2069}"))
      result = wrapped
    default: // normal (0)
      result = composed
    }

    // Cache the result
    let spaced = TextEngine.insertingMargins(result)
    let trimmed = TextEngine.applySpacingTrim(spaced, vertical: verticalWritingMode != 0)
    let oriented = verticalWritingMode != 0
      ? TextEngine.applyUprightGlyphs(trimmed, orientation: style.resolvedTextOrientation) : trimmed
    hasUprightGlyphs = oriented !== spaced
    cachedPlainAttributedString = result
    cachedAttributedString = oriented
    attributedStringVersion = segmentsInvalidateVersion
    return nested ? result : oriented
  }
  
  
  
  
  /// Collect inline segments and push to Rust
  /// This is called during measure to provide segments before Rust's inline layout runs
  /// `lines` are the frame's lines, of which the first `shown` are laid out (line-clamp).
  private func collectAndCacheSegments(from lines: [CTLine], _ shown: Int, _ constraints: CGSize) {
    // Nothing relevant changed since the segments already sent for this
    // exact (content, constraint) pair — skip the frame/line walk + FFI push.
    if lastSegmentsVersion == segmentsInvalidateVersion && lastSegmentsConstraintSize == constraints {
      return
    }

    guard shown > 0 else {
      lastBuiltSegments = []
      // Empty text - send empty segments
      if let ptr = node.nativePtr {
        mason_node_clear_segments(node.mason.nativePtr, ptr)
      }
      attributedStringVersion = segmentsInvalidateVersion
      lastSegmentsVersion = segmentsInvalidateVersion
      lastSegmentsConstraintSize = constraints
      return
    }
    
    var segments: [CMasonSegment] = []
    let scale = CGFloat(NSCMason.scale)
    // A fixed line-height is the text's line box, not its font's ascent and descent: send what
    // a line without boxes reaches, so Mason stacks the lines as CoreText does.
    var lineBox: (ascent: CGFloat, descent: CGFloat)?
    let raise = glyphRaise
    if let text = cachedAttributedString, text.length > 0,
      let paragraph = text.attribute(.paragraphStyle, at: 0, effectiveRange: nil) as? NSParagraphStyle,
      paragraph.maximumLineHeight > 0, paragraph.minimumLineHeight == paragraph.maximumLineHeight
    {
      var hasTall = false
      let plain = lines.prefix(shown).first(where: { line in
        !(CTLineGetGlyphRuns(line) as? [CTRun] ?? []).contains {
          let attrs = CTRunGetAttributes($0) as NSDictionary
          if attrs[Constants.LINE_BOX_KEY] != nil { hasTall = true }
          return attrs[Constants.VIEW_PLACEHOLDER_KEY] != nil || attrs[Constants.LINE_BOX_KEY] != nil
        }
      })
      if let plain {
        var ascent: CGFloat = 0
        var descent: CGFloat = 0
        CTLineGetTypographicBounds(plain, &ascent, &descent, nil)
        lineBox = (ascent + max(0, paragraph.maximumLineHeight - ascent - descent), descent)
      } else if hasTall, let value = node.getDefaultAttributes()[.font], CFGetTypeID(value as CFTypeRef) == CTFontGetTypeID() {
        let descent = min(CTFontGetDescent(value as! CTFont), paragraph.maximumLineHeight)
        lineBox = (paragraph.maximumLineHeight - descent, descent)
      }
    }

    for line in lines.prefix(shown) {
      let runs = CTLineGetGlyphRuns(line) as? [CTRun] ?? []
      
      for (_, run) in runs.enumerated() {
        var ascent: CGFloat = 0
        var descent: CGFloat = 0
        let width = CGFloat(CTRunGetTypographicBounds(run, CFRange(location: 0, length: 0), &ascent, &descent, nil))
        
        
        let attrs = CTRunGetAttributes(run) as NSDictionary
        if let lineBox, attrs[Constants.VIEW_PLACEHOLDER_KEY] == nil {
          (ascent, descent) = Self.tallExtents(run).map { ($0.above + raise, $0.below - raise) } ?? lineBox
        }
        
        // Check if this is an inline child placeholder
        if let helper = attrs[Constants.VIEW_PLACEHOLDER_KEY] as? ViewHelper {
          if let childPtr = helper.node.nativePtr {
            let childHeight = max(inlineBoxSize(helper.node).height, ascent + descent)
            let baselineFromBottom = helper.node.style.verticalAlign.align == .Baseline
              ? descent
              : Self.inlineChildBaselineFromBottom(
                height: childHeight,
                verticalAlign: helper.node.style.verticalAlign,
                parentFont: currentFontMetrics(),
                scale: scale
              )
            var segment = CMasonSegment()
            segment.tag = InlineChild
            segment.inline_child = CMasonInlineChildSegment(node: childPtr, descent: Float(baselineFromBottom * scale))
            segments.append(segment)
          }
        } else {
          // Text segment or explicit <br> span
          var segment = CMasonSegment()
          if attrs[NSAttributedString.Key("BrSpan")] != nil {
            // Explicit line break
            segment.tag = LineBreak
          } else {
            segment.tag = Text
            segment.text = CMasonInlineTextSegment(width: Float(width * scale), ascent: Float(ascent * scale).rounded(.up), descent: Float(descent * scale).rounded(.up), flags: UInt8(bitPattern: style.resolvedWhiteSpace.rawValue))
          }

          segments.append(segment)
        }
      }

      // // After processing all runs in this CTLine, insert an explicit LineBreak segment
      // // so Rust receives the same line breaks produced by CoreText.
      // var brSegment = CMasonSegment()
      // brSegment.tag = LineBreak
      // segments.append(brSegment)
    }
    
  
    
    lastBuiltSegments = segments.contains { $0.tag == InlineChild } ? nil : segments
    if let ptr = node.nativePtr {
      if(segments.isEmpty){
        mason_node_clear_segments(node.mason.nativePtr, ptr)
      }else {
        mason_node_set_segments(node.mason.nativePtr, ptr, &segments, UInt(segments.count))
      }
    }
    
    // segments are up-to-date now — align attributedStringVersion so cache checks succeed
    attributedStringVersion = segmentsInvalidateVersion
    lastSegmentsVersion = segmentsInvalidateVersion
    lastSegmentsConstraintSize = constraints
  }
}

/// Measured sizes and inline segments shared by every text view, keyed by the
/// attributed string and the constraints. Main thread only, like measure.
final class TextLayoutCache {
  static let shared = TextLayoutCache()
  private static let capacity = 2048

  struct Key: Hashable {
    let textHash: Int
    let fontHash: Int
    let knownW: Float, knownH: Float, availW: Float, availH: Float
    let flags: UInt8
    let whiteSpace: Int8
    // Not in the attributed string: text-indent (at the available width) and line-clamp.
    let indent: Float
    let lineClamp: Int32
  }

  struct Entry {
    let text: NSAttributedString
    var font: AnyObject? = nil
    let size: CGSize
    let segments: [CMasonSegment]
    let constraint: CGSize
  }

  private var entries: [Key: Entry] = [:]

  static func key(for engine: TextEngine, text: NSAttributedString, isInLine: Bool, isBlock: Bool, known: CGSize?, available: CGSize) -> Key? {
    if text.length == 0 || text.containsAttachments { return nil }
    let node = engine.node
    // Floats beside the text reshape its lines.
    if !NativeHelpers.nativeNodeGetFloatRectsWithNodes(node.mason, node.parent ?? node).isEmpty { return nil }
    let style = node.style
    var flags: UInt8 = isInLine ? 1 : 0
    if isBlock { flags |= 2 }
    if style.isValueInitialized {
      flags |= 4
      if style.resolvedTextWrap == .NoWrap { flags |= 8 }
    }
    let font = node.getDefaultAttributes()[.font].map { CFHash($0 as CFTypeRef) } ?? 0
    return Key(
      textHash: text.hash ^ text.length,
      fontHash: Int(bitPattern: UInt(font)),
      knownW: Float(known?.width ?? -.infinity), knownH: Float(known?.height ?? -.infinity),
      availW: Float(available.width), availH: Float(available.height),
      flags: flags,
      whiteSpace: style.isValueInitialized ? style.resolvedWhiteSpace.rawValue : -1,
      indent: Float(engine.textIndent(basis: available.width.isFinite && available.width > 0 ? available.width / CGFloat(NSCMason.scale) : 0)),
      lineClamp: Int32(engine.lineClamp)
    )
  }

  func lookup(_ key: Key, text: NSAttributedString, font: AnyObject?) -> Entry? {
    guard let entry = entries[key], entry.text.isEqual(to: text) else { return nil }
    switch (entry.font, font) {
    case (nil, nil): return entry
    case let (a?, b?): return CFEqual(a as CFTypeRef, b as CFTypeRef) ? entry : nil
    default: return nil
    }
  }

  func store(_ key: Key, _ entry: Entry) {
    if entries.count >= TextLayoutCache.capacity { entries.removeAll(keepingCapacity: true) }
    entries[key] = entry
  }
}


/// An accessibility element for a piece of a text view: plain text, a link or an inline box.
#if canImport(UIKit)
final class InlineAccessibilityElement: UIAccessibilityElement {
  weak var node: MasonNode?

  init(container: MasonText) {
    super.init(accessibilityContainer: container)
  }

  var label: String {
    get { accessibilityLabel ?? "" }
    set { accessibilityLabel = newValue }
  }

  var traits: UIAccessibilityTraits {
    get { accessibilityTraits }
    set { accessibilityTraits = newValue }
  }

  var frameInContainer: CGRect {
    get { accessibilityFrameInContainerSpace }
    set { accessibilityFrameInContainerSpace = newValue }
  }

  override func accessibilityActivate() -> Bool {
    guard let node = node, let text = accessibilityContainer as? MasonText else { return false }
    let frame = accessibilityFrameInContainerSpace
    text.dispatchInlineClick(node, at: CGPoint(x: frame.midX, y: frame.midY))
    return true
  }
}
#else
final class InlineAccessibilityElement: NSAccessibilityElement {
  weak var node: MasonNode?
  private weak var container: MasonText?

  init(container: MasonText) {
    self.container = container
    super.init()
    setAccessibilityParent(container)
  }

  var label: String {
    get { accessibilityLabel() ?? "" }
    set { setAccessibilityLabel(newValue) }
  }

  var traits: UIAccessibilityTraits = .staticText {
    didSet { setAccessibilityRole(traits.role) }
  }

  var frameInContainer: CGRect {
    get { accessibilityFrameInParentSpace() }
    set { setAccessibilityFrameInParentSpace(newValue) }
  }

  override func accessibilityPerformPress() -> Bool {
    guard let node = node, let text = container else { return false }
    let frame = frameInContainer
    text.dispatchInlineClick(node, at: CGPoint(x: frame.midX, y: frame.midY))
    return true
  }
}
#endif

/// A weak reference to the element that produced a range of flattened text. Equal when it
/// names the same node, so rebuilt strings still match layout caches.
final class InlineNodeRef: NSObject {
  weak var node: MasonNode?

  init(_ node: MasonNode) {
    self.node = node
  }

  override func isEqual(_ object: Any?) -> Bool {
    guard let other = object as? InlineNodeRef else { return false }
    return other.node === node
  }

  override var hash: Int {
    node.map { ObjectIdentifier($0).hashValue } ?? 0
  }
}
