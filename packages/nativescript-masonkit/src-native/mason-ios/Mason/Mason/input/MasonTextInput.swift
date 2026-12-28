//
//  MasonTextInput.swift
//  Mason
//
//  Created by Osei Fortune on 07/01/2026.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif


#if canImport(UIKit)
/// A line of the field's text that also paints its CSS text-shadow. UITextView takes one shadow
/// per character (`NSShadow`), so the layers are painted here the way `TextEngine` paints them.
final class MasonShadowedTextLayoutFragment: NSTextLayoutFragment {
  var shadows: [TextShadow] = []

  override var renderingSurfaceBounds: CGRect {
    let outsets = TextShadow.outsets(shadows)
    return super.renderingSurfaceBounds.inset(by: UIEdgeInsets(top: -outsets.top, left: -outsets.left, bottom: -outsets.bottom, right: -outsets.right))
  }

  override func draw(at point: CGPoint, in context: CGContext) {
    TextShadow.paint(shadows, in: context) { super.draw(at: point, in: context) }
    super.draw(at: point, in: context)
  }
}

/// The placeholder, painting the field's text-shadow like the value does.
final class MasonShadowedLabel: UILabel {
  var textShadows: [TextShadow] = [] {
    didSet { setNeedsDisplay() }
  }

  /// Room the frame leaves around the text for the shadows.
  var shadowOutsets: UIEdgeInsets { TextShadow.outsets(textShadows) }

  override func drawText(in rect: CGRect) {
    let inner = rect.inset(by: shadowOutsets)
    if let context = UIGraphicsGetCurrentContext() {
      TextShadow.paint(textShadows, in: context) { super.drawText(in: inner) }
    }
    super.drawText(in: inner)
  }
}

@objcMembers
@objc(MasonTextInput)
public class MasonTextInput: UITextView, UITextViewDelegate {
  internal let events = TextInputEvents()
  internal var owner: MasonElement? {
    get { events.owner }
    set { events.owner = newValue }
  }
  
  override init(frame: CGRect, textContainer: NSTextContainer?) {
    super.init(frame: frame, textContainer: textContainer)
    commonInit()
  }
  
  required init?(coder: NSCoder) {
    super.init(coder: coder)
    commonInit()
  }
  
  internal let placeholderLabel = MasonShadowedLabel()

  /// CSS text-shadow, painted under the value and the placeholder.
  internal var textShadows: [TextShadow] = [] {
    didSet {
      if textShadows.isEmpty && oldValue.isEmpty { return }
      placeholderLabel.textShadows = textShadows
      applyEditorBehavior()
      // Lines are laid out again so each one is made with (or without) the shadows. Before
      // iOS 16 the view has no TextKit 2 lines to swap, and only the placeholder shows them.
      if #available(iOS 16.0, *), let manager = textLayoutManager {
        manager.invalidateLayout(for: manager.documentRange)
      }
      setNeedsLayout()
    }
  }

  /// Makes the lines: shadowed ones while the field has a text-shadow. It sits in front of
  /// UIKit's own layout manager delegate and hands it everything else (link attributes).
  private final class FragmentFactory: NSObject, NSTextLayoutManagerDelegate {
    weak var owner: MasonTextInput?
    weak var base: NSTextLayoutManagerDelegate?

    override func responds(to aSelector: Selector!) -> Bool {
      super.responds(to: aSelector) || (base?.responds(to: aSelector) ?? false)
    }

    override func forwardingTarget(for aSelector: Selector!) -> Any? {
      if let base, base.responds(to: aSelector) { return base }
      return super.forwardingTarget(for: aSelector)
    }

    func textLayoutManager(_ textLayoutManager: NSTextLayoutManager, textLayoutFragmentFor location: NSTextLocation, in textElement: NSTextElement) -> NSTextLayoutFragment {
      let range = textElement.elementRange
      guard let shadows = owner?.textShadows, !shadows.isEmpty else {
        if let made = base?.textLayoutManager?(textLayoutManager, textLayoutFragmentFor: location, in: textElement) {
          return made
        }
        return NSTextLayoutFragment(textElement: textElement, range: range)
      }
      let fragment = MasonShadowedTextLayoutFragment(textElement: textElement, range: range)
      fragment.shadows = shadows
      return fragment
    }
  }

  // NSTextLayoutManager holds its delegate weakly.
  private let fragmentFactory = FragmentFactory()
  
  public var placeholder: String? {
    didSet { syncPlaceholderText() }
  }

  /// The CSS direction of the value and the placeholder.
  internal var writingDirection: NSWritingDirection = .natural {
    didSet {
      if writingDirection == oldValue { return }
      applyWritingDirection()
      syncPlaceholderText()
      setNeedsLayout()
    }
  }

  // A label takes no base direction, but follows a leading mark.
  private func syncPlaceholderText() {
    let mark = writingDirection == .rightToLeft ? "\u{200F}" : writingDirection == .leftToRight ? "\u{200E}" : ""
    placeholderLabel.text = placeholder.map { $0.isEmpty ? $0 : mark + $0 }
    placeholderLabel.accessibilityLabel = placeholder
  }

  private func applyWritingDirection() {
    let current = typingAttributes[.paragraphStyle] as? NSParagraphStyle ?? .default
    guard current.baseWritingDirection != writingDirection || textStorage.length > 0,
      let paragraph = current.mutableCopy() as? NSMutableParagraphStyle
    else { return }
    paragraph.baseWritingDirection = writingDirection
    paragraph.alignment = textAlignment
    typingAttributes[.paragraphStyle] = paragraph
    textStorage.addAttribute(.paragraphStyle, value: paragraph, range: NSRange(location: 0, length: textStorage.length))
  }
  
  public override var text: String! {
    didSet {
      if writingDirection != .natural { applyWritingDirection() }
      events.reset(text ?? "")
      updatePlaceholder()
      setNeedsLayout()
    }
  }
  
  public override var attributedText: NSAttributedString! {
    didSet { updatePlaceholder() }
  }
  
  public override var font: UIFont? {
    didSet { placeholderLabel.font = font ?? UIFont.systemFont(ofSize: UIFont.systemFontSize) }
  }
  
  public override var textAlignment: NSTextAlignment {
    didSet {
      if writingDirection != .natural { applyWritingDirection() }
      placeholderLabel.textAlignment = textAlignment
    }
  }
  
  internal var defaultTextContainerInset: UIEdgeInsets = .zero
  
  internal var singleLineBehavior: Bool = true {
    didSet {
      applyEditorBehavior()
      setNeedsLayout()
    }
  }
  
  private func commonInit() {
    delegate = self
    fragmentFactory.owner = self
    if #available(iOS 16.0, *), let manager = textLayoutManager {
      fragmentFactory.base = manager.delegate
      manager.delegate = fragmentFactory
    }
    // The element paints the box; text starts at its content edge, as on the web.
    backgroundColor = .clear
    textContainer.lineFragmentPadding = 0
    placeholderLabel.textColor = .placeholderText
    placeholderLabel.backgroundColor = .clear
    
    placeholderLabel.translatesAutoresizingMaskIntoConstraints = true
    placeholderLabel.isUserInteractionEnabled = false
    placeholderLabel.font = font ?? UIFont.systemFont(ofSize: UIFont.systemFontSize)
    
    addSubview(placeholderLabel)
    
    // The element's padding insets the field, so the view adds none of its own.
    defaultTextContainerInset = .zero
    
    NotificationCenter.default.addObserver(
      self,
      selector: #selector(textDidChangeNotification),
      name: UITextView.textDidChangeNotification,
      object: self
    )
    applyEditorBehavior()
    updatePlaceholder()
  }
  
  internal func applyEditorBehavior() {
    isScrollEnabled = !singleLineBehavior
    // A single line never scrolls, so its shadows may reach into the element's padding, which
    // browsers clip at. A scrolling editor keeps its content clipped.
    clipsToBounds = !singleLineBehavior || textShadows.isEmpty || overflows
    textContainer.maximumNumberOfLines = singleLineBehavior ? 1 : 0
    textContainer.lineBreakMode = singleLineBehavior ? .byClipping : .byWordWrapping
    placeholderLabel.numberOfLines = singleLineBehavior ? 1 : 0
    placeholderLabel.lineBreakMode = singleLineBehavior ? .byTruncatingTail : .byWordWrapping
  }
  
  internal func setBaseTextContainerInset(_ inset: UIEdgeInsets) {
    defaultTextContainerInset = inset
    if !singleLineBehavior {
      textContainerInset = inset
    }
    setNeedsLayout()
  }
  
  public override func layoutSubviews() {
    super.layoutSubviews()
    
    let f = font ?? placeholderLabel.font ?? UIFont.systemFont(ofSize: UIFont.systemFontSize)
    if singleLineBehavior {
      let verticalInset = max(0, (bounds.height - f.lineHeight) / 2)
      textContainerInset = UIEdgeInsets(
        top: verticalInset,
        left: defaultTextContainerInset.left,
        bottom: verticalInset,
        right: defaultTextContainerInset.right
      )
    } else {
      textContainerInset = defaultTextContainerInset
    }
    
    let left = textContainerInset.left + textContainer.lineFragmentPadding
    let right = textContainerInset.right + textContainer.lineFragmentPadding
    let maxWidth = max(0, bounds.width - left - right)
    let placeholderY = textContainerInset.top
    let phHeight = singleLineBehavior
      ? f.lineHeight
      : max(
        f.lineHeight,
        placeholderLabel.sizeThatFits(
          CGSize(width: maxWidth, height: CGFloat.greatestFiniteMagnitude)
        ).height
      )
    let outsets = placeholderLabel.shadowOutsets
    placeholderLabel.frame = CGRect(x: left - outsets.left, y: placeholderY - outsets.top,
                                    width: maxWidth + outsets.left + outsets.right, height: phHeight + outsets.top + outsets.bottom)
    
    if singleLineBehavior { fitLine() }
  }

  // Whether the one line is longer than the field.
  private var overflows = false

  /// Makes room for all of a single line, and shows the caret's part of it or its start.
  private func fitLine() {
    let room = max(0, bounds.width - textContainerInset.left - textContainerInset.right)
    let line = textStorage.length > 0 ? ceil(textStorage.size().width) + 2 : 0
    let wide = line > room
    if wide != overflows {
      overflows = wide
      textContainer.widthTracksTextView = !wide
      applyEditorBehavior()
    }
    let width = max(room, line)
    if wide || textContainer.size.width != width {
      let size = CGSize(width: width, height: .greatestFiniteMagnitude)
      if textContainer.size != size { textContainer.size = size }
    }
    var x: CGFloat = 0
    if wide {
      let end = width - room
      x = min(contentOffset.x, end)
      if isFirstResponder, let caret = selectedTextRange?.end {
        let at = caretRect(for: caret).offsetBy(dx: -textContainerInset.left, dy: 0)
        if at.minX.isFinite {
          x = min(max(x, at.maxX - room), at.minX)
        }
      } else {
        x = writingDirection == .rightToLeft ? end : 0
      }
      x = min(max(x, 0), end)
    }
    if contentOffset != CGPoint(x: x, y: 0) { contentOffset = CGPoint(x: x, y: 0) }
  }

  public func textViewDidChangeSelection(_ textView: UITextView) {
    if singleLineBehavior && overflows { setNeedsLayout() }
  }
  
  @objc private func textDidChangeNotification() {
    updatePlaceholder()
    if singleLineBehavior { setNeedsLayout() }
  }
  
  private func updatePlaceholder() {
    let currentText = (text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
    let hasText = !currentText.isEmpty || (attributedText?.length ?? 0) > 0
    placeholderLabel.isHidden = hasText
  }
  
  deinit {
    NotificationCenter.default.removeObserver(self)
  }
  
  public func textViewDidChange(_ textView: UITextView) {
    noticeComposition()
    events.changed(text ?? "")
    if markedTextRange == nil { events.endComposition() }
  }

  // MARK: - Composition

  // `compositionstart` comes before the text changes, which only this sees.
  public override func setMarkedText(_ markedText: String?, selectedRange: NSRange) {
    let replaced = markedTextRange ?? selectedTextRange
    events.compose(markedText ?? "", replacing: replaced.flatMap { text(in: $0) } ?? "")
    super.setMarkedText(markedText, selectedRange: selectedRange)
  }

  public override func insertText(_ text: String) {
    events.commitComposition(text)
    super.insertText(text)
  }

  public override func replace(_ range: UITextRange, withText text: String) {
    if range == markedTextRange { events.commitComposition(text) }
    super.replace(range, withText: text)
  }

  /// A composition that didn't come through `setMarkedText`.
  private func noticeComposition() {
    guard !events.isComposing, let marked = markedTextRange, let text = text(in: marked), !text.isEmpty else { return }
    // The caret stays in front of an inline prediction.
    if let caret = selectedTextRange, caret.isEmpty, compare(caret.start, to: marked.start) == .orderedSame { return }
    events.compose(text, replacing: "")
  }

  // MARK: - Focus

  public func textViewDidBeginEditing(_ textView: UITextView) {
    events.began(text ?? "")
    MasonFocus.shared.fieldBegan(owner)
  }
  
  public func textViewDidEndEditing(_ textView: UITextView) {
    events.endComposition()
    events.commit(text ?? "")
    MasonFocus.shared.resigned(self)
    if singleLineBehavior { setNeedsLayout() }
  }

  /// The most UTF-16 units a user can enter; -1 for no limit.
  public var maxLength: Int = -1

  /// The text can be selected and copied but not edited.
  public var readOnly: Bool = false {
    didSet { applyEditable() }
  }

  internal var isInert: Bool { false }

  internal func applyEditable() {
    isEditable = !isInert && !readOnly
    isSelectable = !isInert
  }

  // UIKit reports editing only, and a read-only field takes the focus as well.
  public override func becomeFirstResponder() -> Bool {
    let became = super.becomeFirstResponder()
    if became, !isEditable { MasonFocus.shared.fieldBegan(owner) }
    return became
  }

  public override func resignFirstResponder() -> Bool {
    let held = isFirstResponder && !isEditable
    let resigned = super.resignFirstResponder()
    if resigned, held { MasonFocus.shared.resigned(self) }
    return resigned
  }

  public override func paste(_ sender: Any?) {
    if canPerformAction(#selector(paste(_:)), withSender: sender) { events.willUseClipboard("insertFromPaste") }
    super.paste(sender)
  }

  public override func cut(_ sender: Any?) {
    if canPerformAction(#selector(cut(_:)), withSender: sender) { events.willUseClipboard("deleteByCut") }
    super.cut(sender)
  }

  public func textView(_ textView: UITextView, shouldChangeTextIn range: NSRange, replacementText text: String) -> Bool {
    if text == "\t", !events.isPasting {
      MasonFocus.shared.typedTab(in: self)
      return false
    }
    if singleLineBehavior && text == "\n" {
      events.enter(textView.text ?? "")
      return false
    }
    
    let fitting = fittingText(text, replacing: range, of: textView.text ?? "", maxLength: maxLength)
    if fitting == text || textView.markedTextRange != nil { return allowsEdit(textView, range, text) }
    if !fitting.isEmpty, allowsEdit(textView, range, fitting),
       let start = textView.position(from: textView.beginningOfDocument, offset: range.location),
       let end = textView.position(from: start, offset: range.length),
       let place = textView.textRange(from: start, to: end) {
      textView.replace(place, withText: fitting)
    } else {
      events.dropClipboard()
    }
    return false
  }

  private func allowsEdit(_ textView: UITextView, _ range: NSRange, _ text: String) -> Bool {
    events.shouldChange(range, text, selected: textView.selectedRange, undoManager: textView.undoManager)
  }

  // MARK: - Selection

  /// Where the selection starts and ends, in UTF-16 units.
  public var selectionStart: Int { selectedRange.location }
  public var selectionEnd: Int { selectedRange.location + selectedRange.length }

  @objc(selectFrom:to:)
  public func select(from start: Int, to end: Int) {
    selectedRange = NSRange(location: start, length: end - start)
  }

  // MARK: - Caret customization
  /// Width of the caret. Default is 1.0. Set to a smaller value to reduce thickness.
  var caretWidth: CGFloat = 1.0
  /// Optional explicit caret height. If nil, the caret height is derived from the font's capHeight.
  var caretHeight: CGFloat? = nil
  
  public override func caretRect(for position: UITextPosition) -> CGRect {
    var rect = super.caretRect(for: position)
    // shrink width
    rect.size.width = max(0.5, caretWidth)
    if !singleLineBehavior {
      return rect
    }
    
    // derive a sensible caret height from font metrics (prefer capHeight)
    let lineHeight = font?.lineHeight ?? placeholderLabel.font.lineHeight
    let cap = font?.capHeight ?? (lineHeight * 0.7)
    let desiredHeight = caretHeight ?? max(1.0, cap + 2.0)
    
    // clamp to line height
    let finalHeight = min(desiredHeight, lineHeight)
    
    // vertically center the caret relative to the visible single-line area
    let verticalInset = textContainerInset.top
    rect.size.height = finalHeight
    rect.origin.y = verticalInset + (lineHeight - finalHeight) / 2
    
    return rect
  }
}
#endif
