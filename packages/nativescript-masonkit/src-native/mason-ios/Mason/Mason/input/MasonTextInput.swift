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


internal func mapTextInputType(
  current: String,
  range: NSRange,
  replacement: String
) -> String {
  
  if replacement.isEmpty && range.length > 0 {
    return "deleteContentBackward"
  }
  
  if range.length > 0 {
    return "insertReplacementText"
  }
  
  return "insertText"
}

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
  internal var owner: MasonElement? = nil
  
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
  
  private var lastInputType: String? = nil
  
  
  public func textViewDidChange(_ textView: UITextView) {
    guard let owner = owner else { return }
    
    let event = MasonInputEvent(
      type: "input",
      data: textView.text,
      inputType: lastInputType ?? "insertText",
      options: MasonEventOptions(
        isComposing: true
      )
    ).apply{ event in
      event.bubbles = true
      event.cancelable = false
    }
    event.target = owner
    owner.node.mason.dispatch(event, owner.node)
    
    lastInputType = nil
  }
  
  public func textViewDidBeginEditing(_ textView: UITextView) {
    committed.began(text ?? "")
    MasonFocus.shared.fieldBegan(owner)
  }
  
  public func textViewDidEndEditing(_ textView: UITextView) {
    raiseChange()
    MasonFocus.shared.resigned(self)
    if singleLineBehavior { setNeedsLayout() }
  }

  private var committed = MasonCommittedText()

  private func raiseChange() {
    guard let owner = owner, committed.commit(text ?? "") else { return }
    
    let event = MasonEvent(
      type: "change",
      options: MasonEventOptions(
        isComposing: true
      )
    ).apply{ event in
      event.bubbles = true
      event.cancelable = false
    }
    event.target = owner
    owner.node.mason.dispatch(event, owner.node)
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

  private var didPaste = false
  public override func paste(_ sender: Any?) {
    didPaste = true
    
    guard let owner = owner else {
      super.paste(sender)
      return
    }
    
    let event = MasonInputEvent(
      type: "beforeinput",
      data: nil,
      inputType: "insertFromPaste",
      options: MasonEventOptions(
        isComposing: true,
      )
    ).apply{ event in
      event.bubbles = true
      event.cancelable = true
    }
    
    event.target = owner
    
    owner.node.mason.dispatch(event,owner.node)
    
    if(!event.defaultPrevented){
      super.paste(sender)
    }
  }
  
  private var didCut = false
  public override func cut(_ sender: Any?) {
    didCut = true
    guard let owner = owner else {
      super.cut(sender)
      return
    }
    
    let event = MasonInputEvent(
      type: "beforeinput",
      data: nil,
      inputType: "deleteByCut",
      options: MasonEventOptions(
        isComposing: true,
      )
    ).apply{ event in
      event.bubbles = true
      event.cancelable = true
    }
    
    event.target = owner
    
    owner.node.mason.dispatch(event,owner.node)
    
    if(!event.defaultPrevented){
      super.cut(sender)
    }
  }
  
  
  public func textView(_ textView: UITextView, shouldChangeTextIn range: NSRange, replacementText text: String) -> Bool {
    if text == "\t", !didPaste {
      MasonFocus.shared.typedTab(in: self)
      return false
    }
    if singleLineBehavior && text == "\n" {
      if let owner = owner {
        MasonKeyboardEvent.dispatchEnter(owner)
        raiseChange()
      }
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
      didPaste = false
    }
    return false
  }

  private func allowsEdit(_ textView: UITextView, _ range: NSRange, _ text: String) -> Bool {
    let isRedoingOrUndoing = textView.undoManager?.isRedoing ?? false || textView.undoManager?.isUndoing ?? false
    
    if (didCut) {
      didCut = false
      // skip insert emit
      if (!isRedoingOrUndoing) {
        return true
      }
    }
    
    if (didPaste) {
      didPaste = false
      // skip insert emit
      if (!isRedoingOrUndoing) {
        return true
      }
    }
    
    guard let owner = owner else { return true }
    var type = mapTextInputType(current: textView.text ?? "", range: range, replacement: text)
    
    if let undoManager = textView.undoManager {
      if (undoManager.isUndoing) {
        type = "historyUndo"
      }
      
      if (undoManager.isRedoing) {
        type = "historyRedo"
      }
    }
    
    lastInputType = type
    
    let event = MasonInputEvent(
      type: "beforeinput",
      data: nil,
      inputType: type,
      options: MasonEventOptions(
        isComposing: true,
      )
    ).apply{ event in
      event.bubbles = true
      event.cancelable = true
    }
    
    event.target = owner
    
    owner.node.mason.dispatch(event, owner.node)
    
    return !event.defaultPrevented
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
