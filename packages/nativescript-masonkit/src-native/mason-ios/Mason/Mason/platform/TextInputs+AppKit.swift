#if os(macOS)
import AppKit

public typealias UITextView = MasonTextInput

final class MasonEditorTextView: NSTextView {
  weak var input: MasonTextInput?

  override func paste(_ sender: Any?) {
    input?.events.willUseClipboard("insertFromPaste")
    super.paste(sender)
    input?.events.dropClipboard()
  }

  override func cut(_ sender: Any?) {
    input?.events.willUseClipboard("deleteByCut")
    super.cut(sender)
    input?.events.dropClipboard()
  }

  // `compositionstart` comes before the text changes, which only this sees.
  override func setMarkedText(_ string: Any, selectedRange: NSRange, replacementRange: NSRange) {
    let text = (string as? NSAttributedString)?.string ?? string as? String ?? ""
    let replaced = hasMarkedText() ? markedRange() : self.selectedRange()
    input?.events.compose(text, replacing: (self.string as NSString).substring(with: replaced))
    super.setMarkedText(string, selectedRange: selectedRange, replacementRange: replacementRange)
    if !hasMarkedText() { input?.events.endComposition() }
  }

  override func insertText(_ string: Any, replacementRange: NSRange) {
    input?.events.commitComposition((string as? NSAttributedString)?.string ?? string as? String)
    super.insertText(string, replacementRange: replacementRange)
    if !hasMarkedText() { input?.events.endComposition() }
  }

  override func unmarkText() {
    super.unmarkText()
    input?.events.endComposition()
  }

  override func insertNewline(_ sender: Any?) {
    if let input, input.singleLineBehavior {
      input.events.enter(string)
    } else {
      super.insertNewline(sender)
    }
  }

  override func insertTab(_ sender: Any?) {
    if input?.singleLineBehavior == true {
      window?.selectNextKeyView(sender)
    } else {
      super.insertTab(sender)
    }
  }

  override func becomeFirstResponder() -> Bool {
    let ok = super.becomeFirstResponder()
    if ok, let input {
      input.events.began(string)
      input.events.dispatch("focus")
    }
    return ok
  }

  override func mouseDown(with event: NSEvent) {
    super.mouseDown(with: event)
    MasonGestureRecognizer.finishTrackedClick(self, down: event)
  }
}

private final class PlaceholderLabel: NSTextField {
  override func hitTest(_ point: NSPoint) -> NSView? { nil }
}

@objcMembers
@objc(MasonTextInput)
public class MasonTextInput: MasonViewBase, NSTextViewDelegate {
  internal let events = TextInputEvents()
  internal var owner: MasonElement? {
    get { events.owner }
    set { events.owner = newValue }
  }

  private let scrollView = NSScrollView()
  private let editor: MasonEditorTextView
  internal let placeholderLabel: NSTextField = PlaceholderLabel(labelWithString: "")

  public init(frame: CGRect, textContainer: NSTextContainer?) {
    editor = MasonEditorTextView(frame: CGRect(origin: .zero, size: frame.size))
    super.init(frame: frame)
    commonInit()
  }

  public convenience init() {
    self.init(frame: .zero, textContainer: nil)
  }

  public override convenience init(frame frameRect: NSRect) {
    self.init(frame: frameRect, textContainer: nil)
  }

  required init?(coder: NSCoder) {
    editor = MasonEditorTextView(frame: .zero)
    super.init(coder: coder)
    commonInit()
  }

  private func commonInit() {
    editor.input = self
    editor.delegate = self
    editor.drawsBackground = false
    editor.isRichText = false
    editor.allowsUndo = true
    editor.textContainerInset = .zero
    editor.textContainer?.lineFragmentPadding = 0
    editor.isAutomaticQuoteSubstitutionEnabled = false
    editor.isAutomaticDashSubstitutionEnabled = false
    editor.isAutomaticTextReplacementEnabled = false

    scrollView.drawsBackground = false
    scrollView.borderType = .noBorder
    scrollView.hasVerticalScroller = false
    scrollView.hasHorizontalScroller = false
    scrollView.documentView = editor
    addSubview(scrollView)

    placeholderLabel.textColor = .placeholderTextColor
    placeholderLabel.isEditable = false
    placeholderLabel.isSelectable = false
    placeholderLabel.drawsBackground = false
    placeholderLabel.isBordered = false
    addSubview(placeholderLabel)

    font = UIFont.systemFont(ofSize: UIFont.systemFontSize)
    applyEditorBehavior()
    updatePlaceholder()
  }

  public var text: String! {
    get { editor.string }
    set {
      editor.string = newValue ?? ""
      events.reset(editor.string)
      updatePlaceholder()
    }
  }

  public var placeholder: String? {
    didSet { placeholderLabel.stringValue = placeholder ?? "" }
  }

  public var font: UIFont? {
    get { editor.font }
    set {
      editor.font = newValue
      editor.typingAttributes[.font] = newValue
      placeholderLabel.font = newValue ?? UIFont.systemFont(ofSize: UIFont.systemFontSize)
      needsLayout = true
    }
  }

  public var textColor: UIColor? {
    get { editor.textColor }
    set {
      editor.textColor = newValue
      editor.typingAttributes[.foregroundColor] = newValue
    }
  }

  public var tintColor: UIColor? {
    get { editor.insertionPointColor }
    set { editor.insertionPointColor = newValue ?? .textColor }
  }

  public var textAlignment: NSTextAlignment {
    get { editor.alignment }
    set {
      editor.alignment = newValue
      placeholderLabel.alignment = newValue
    }
  }

  /// The CSS direction of the value and the placeholder.
  internal var writingDirection: NSWritingDirection = .natural {
    didSet {
      if writingDirection == oldValue { return }
      editor.baseWritingDirection = writingDirection
      placeholderLabel.baseWritingDirection = writingDirection
    }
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

  public var isEditable: Bool {
    get { editor.isEditable }
    set { editor.isEditable = newValue }
  }

  public var isSelectable: Bool {
    get { editor.isSelectable }
    set { editor.isSelectable = newValue }
  }

  public var textContainer: NSTextContainer { editor.textContainer! }

  public var textContainerInset: UIEdgeInsets = .zero {
    didSet { needsLayout = true }
  }

  public var isScrollEnabled = false {
    didSet { scrollView.hasVerticalScroller = isScrollEnabled && !singleLineBehavior }
  }

  public var contentOffset: CGPoint {
    get { scrollView.contentView.bounds.origin }
    set { scrollView.contentView.scroll(to: newValue) }
  }

  internal var defaultTextContainerInset: UIEdgeInsets = .zero

  internal var singleLineBehavior = true {
    didSet {
      applyEditorBehavior()
      needsLayout = true
    }
  }

  internal func applyEditorBehavior() {
    guard let container = editor.textContainer else { return }
    let big = CGFloat.greatestFiniteMagnitude
    container.maximumNumberOfLines = singleLineBehavior ? 1 : 0
    container.lineBreakMode = singleLineBehavior ? .byClipping : .byWordWrapping
    container.widthTracksTextView = !singleLineBehavior
    editor.isHorizontallyResizable = singleLineBehavior
    editor.isVerticallyResizable = !singleLineBehavior
    editor.autoresizingMask = singleLineBehavior ? [] : [.width]
    container.containerSize = singleLineBehavior ? CGSize(width: big, height: big) : CGSize(width: scrollView.contentSize.width, height: big)
    placeholderLabel.maximumNumberOfLines = singleLineBehavior ? 1 : 0
    placeholderLabel.lineBreakMode = singleLineBehavior ? .byTruncatingTail : .byWordWrapping
    scrollView.hasVerticalScroller = isScrollEnabled && !singleLineBehavior
  }

  internal func setBaseTextContainerInset(_ inset: UIEdgeInsets) {
    defaultTextContainerInset = inset
    if !singleLineBehavior { textContainerInset = inset }
    needsLayout = true
  }

  private var lineHeight: CGFloat {
    (font ?? UIFont.systemFont(ofSize: UIFont.systemFontSize)).lineHeight
  }

  public override func layoutSubviews() {
    super.layoutSubviews()
    if singleLineBehavior {
      let vertical = max(0, (bounds.height - lineHeight) / 2)
      textContainerInset = UIEdgeInsets(top: vertical, left: defaultTextContainerInset.left, bottom: vertical, right: defaultTextContainerInset.right)
    } else {
      textContainerInset = defaultTextContainerInset
    }
    let inner = bounds.inset(by: textContainerInset)
    scrollView.frame = inner
    if singleLineBehavior {
      editor.minSize = CGSize(width: inner.width, height: inner.height)
      editor.maxSize = CGSize(width: CGFloat.greatestFiniteMagnitude, height: inner.height)
      editor.setFrameSize(CGSize(width: max(inner.width, editor.frame.width), height: inner.height))
    } else {
      editor.minSize = CGSize(width: inner.width, height: inner.height)
      editor.maxSize = CGSize(width: inner.width, height: CGFloat.greatestFiniteMagnitude)
      textContainer.containerSize = CGSize(width: inner.width, height: CGFloat.greatestFiniteMagnitude)
      editor.setFrameSize(CGSize(width: inner.width, height: max(inner.height, editor.frame.height)))
    }
    let phHeight = singleLineBehavior ? lineHeight : max(lineHeight, placeholderLabel.sizeThatFits(CGSize(width: inner.width, height: .greatestFiniteMagnitude)).height)
    placeholderLabel.frame = CGRect(x: inner.minX, y: inner.minY, width: inner.width, height: phHeight)
  }

  public func sizeThatFits(_ size: CGSize) -> CGSize {
    guard let manager = editor.layoutManager else { return size }
    manager.ensureLayout(for: textContainer)
    let used = manager.usedRect(for: textContainer)
    return CGSize(
      width: used.width + textContainerInset.left + textContainerInset.right,
      height: max(used.height, lineHeight) + textContainerInset.top + textContainerInset.bottom
    )
  }

  public override func becomeFirstResponder() -> Bool {
    window?.makeFirstResponder(editor) ?? false
  }

  public override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
    if isEditable || isSelectable { window?.makeFirstResponder(editor) }
  }

  private var isFitting = false

  private func updatePlaceholder() {
    placeholderLabel.isHidden = !editor.string.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
  }

  public func textViewDidChange(_ textView: UITextView) {
    events.changed(textView.text ?? "")
  }

  public func textView(_ textView: UITextView, shouldChangeTextIn range: NSRange, replacementText text: String) -> Bool {
    if isFitting { return true }
    let current = textView.text ?? ""
    let fitting = fittingText(text, replacing: range, of: current, maxLength: maxLength)
    if fitting != text, !editor.hasMarkedText() {
      if fitting.isEmpty { return false }
      if events.shouldChange(range, fitting, selected: editor.selectedRange(), undoManager: editor.undoManager) {
        isFitting = true
        editor.insertText(fitting, replacementRange: range)
        isFitting = false
      }
      return false
    }
    return events.shouldChange(range, text, selected: editor.selectedRange(), undoManager: editor.undoManager)
  }

  public func textDidChange(_ notification: Notification) {
    updatePlaceholder()
    textViewDidChange(self)
  }

  public func textDidEndEditing(_ notification: Notification) {
    events.endComposition()
    events.commit(editor.string)
    events.dispatch("blur")
  }

  /// Where the selection starts and ends, in UTF-16 units.
  public var selectionStart: Int { editor.selectedRange().location }
  public var selectionEnd: Int { NSMaxRange(editor.selectedRange()) }

  @objc(selectFrom:to:)
  public func select(from start: Int, to end: Int) {
    editor.setSelectedRange(NSRange(location: start, length: end - start))
  }

  public func textView(_ textView: NSTextView, shouldChangeTextIn affectedCharRange: NSRange, replacementString: String?) -> Bool {
    self.textView(self, shouldChangeTextIn: affectedCharRange, replacementText: replacementString ?? "")
  }
}

final class MasonPasswordInput: NSSecureTextField, NSTextFieldDelegate {
  private let events = TextInputEvents()
  internal var owner: MasonElement? {
    get { events.owner }
    set { events.owner = newValue }
  }

  override init(frame: CGRect) {
    super.init(frame: frame)
    delegate = self
    isBordered = false
    drawsBackground = false
    focusRingType = .none
    usesSingleLineMode = true
    cell?.isScrollable = true
    let formatter = EditFormatter()
    formatter.shouldChange = { [weak self] current, range, replacement in
      guard let self else { return true }
      return self.events.shouldChange(range, replacement, selected: self.currentEditor()?.selectedRange, undoManager: self.currentEditor()?.undoManager)
    }
    formatter.fitting = { [weak self] current, range, replacement in
      fittingText(replacement, replacing: range, of: current, maxLength: self?.maxLength ?? -1)
    }
    self.formatter = formatter
  }

  convenience init() {
    self.init(frame: .zero)
  }

  required init?(coder: NSCoder) {
    super.init(coder: coder)
    delegate = self
  }

  var text: String? {
    get { stringValue }
    set {
      stringValue = newValue ?? ""
      selection = nil
      events.reset(stringValue)
    }
  }

  var textAlignment: NSTextAlignment {
    get { alignment }
    set { alignment = newValue }
  }

  var tintColor: UIColor?

  var maxLength = -1

  var readOnly = false {
    didSet {
      isEditable = !readOnly
      isSelectable = true
    }
  }

  func control(_ control: NSControl, textView: NSTextView, doCommandBy command: Selector) -> Bool {
    guard command == #selector(NSResponder.insertNewline(_:)) else { return false }
    events.enter(stringValue)
    return true
  }

  var attributedPlaceholder: NSAttributedString? {
    get { placeholderAttributedString }
    set { placeholderAttributedString = newValue }
  }

  override func hitTest(_ point: NSPoint) -> NSView? {
    let hit = super.hitTest(point)
    return hit === currentEditor() ? self : hit
  }

  override func mouseDown(with event: NSEvent) {
    if let editor = currentEditor() {
      editor.mouseDown(with: event)
    } else {
      super.mouseDown(with: event)
    }
    MasonGestureRecognizer.finishTrackedClick(self, down: event)
  }

  override func becomeFirstResponder() -> Bool {
    let ok = super.becomeFirstResponder()
    if ok {
      if let tint = tintColor, let editor = currentEditor() as? NSTextView { editor.insertionPointColor = tint }
      events.began(stringValue)
      events.dispatch("focus")
      if let selection {
        currentEditor()?.selectedRange = selection
        self.selection = nil
      }
    }
    return ok
  }

  func controlTextDidChange(_ obj: Notification) {
    events.changed(stringValue)
  }

  func controlTextDidEndEditing(_ obj: Notification) {
    events.commit(stringValue)
    events.dispatch("blur")
  }

  // A field has a selection only while it's edited.
  private var selection: NSRange?

  private var currentSelection: NSRange {
    currentEditor()?.selectedRange ?? selection ?? NSRange(location: (stringValue as NSString).length, length: 0)
  }

  var selectionStart: Int { currentSelection.location }
  var selectionEnd: Int { NSMaxRange(currentSelection) }

  func select(from start: Int, to end: Int) {
    let range = NSRange(location: start, length: end - start)
    if let editor = currentEditor() { editor.selectedRange = range } else { selection = range }
  }

}

private final class EditFormatter: Formatter {
  var shouldChange: ((String, NSRange, String) -> Bool)?
  var fitting: ((String, NSRange, String) -> String)?

  override func string(for obj: Any?) -> String? { obj as? String }

  override func getObjectValue(_ obj: AutoreleasingUnsafeMutablePointer<AnyObject?>?, for string: String, errorDescription error: AutoreleasingUnsafeMutablePointer<NSString?>?) -> Bool {
    obj?.pointee = string as NSString
    return true
  }

  override func isPartialStringValid(_ partialStringPtr: AutoreleasingUnsafeMutablePointer<NSString>, proposedSelectedRange proposedSelRangePtr: NSRangePointer?, originalString origString: String, originalSelectedRange origSelRange: NSRange, errorDescription error: AutoreleasingUnsafeMutablePointer<NSString?>?) -> Bool {
    let old = origString as NSString
    let new = partialStringPtr.pointee
    var prefix = 0
    while prefix < old.length, prefix < new.length, old.character(at: prefix) == new.character(at: prefix) { prefix += 1 }
    var suffix = 0
    while suffix < old.length - prefix, suffix < new.length - prefix,
          old.character(at: old.length - 1 - suffix) == new.character(at: new.length - 1 - suffix) { suffix += 1 }
    let range = NSRange(location: prefix, length: old.length - prefix - suffix)
    let replacement = new.substring(with: NSRange(location: prefix, length: new.length - prefix - suffix))
    let fitted = fitting?(origString, range, replacement) ?? replacement
    if fitted != replacement {
      if !fitted.isEmpty, shouldChange?(origString, range, fitted) ?? true {
        partialStringPtr.pointee = old.replacingCharacters(in: range, with: fitted) as NSString
        proposedSelRangePtr?.pointee = NSRange(location: range.location + (fitted as NSString).length, length: 0)
      }
      return false
    }
    return shouldChange?(origString, range, replacement) ?? true
  }
}
#endif
