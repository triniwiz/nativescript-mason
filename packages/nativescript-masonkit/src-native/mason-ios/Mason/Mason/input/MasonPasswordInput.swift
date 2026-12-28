//
//  MasonPasswordInput.swift
//  Mason
//
//  Created by Osei Fortune on 08/01/2026.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif


#if canImport(UIKit)
class MasonPasswordInput: UITextField, UITextFieldDelegate {
  internal let events = TextInputEvents()
  internal var owner: MasonElement? {
    get { events.owner }
    set { events.owner = newValue }
  }
  
  override init(frame: CGRect) {
    super.init(frame: frame)
    commonInit()
  }
  
  required init?(coder: NSCoder) {
    super.init(coder: coder)
    commonInit()
  }
  
  
  private func commonInit() {
    delegate = self
    isSecureTextEntry = true
    textContentType = .password
    autocapitalizationType = .none
    autocorrectionType = .no
    addTarget(self, action: #selector(editingChanged), for: .editingChanged)
  }
  
  
  var maxLength = -1

  /// The text can be selected but not edited.
  var readOnly = false {
    didSet {
      inputView = readOnly ? UIView() : nil
      reloadInputViews()
    }
  }

  override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
    if readOnly, action == #selector(paste(_:)) || action == #selector(cut(_:)) || action == #selector(delete(_:)) { return false }
    return super.canPerformAction(action, withSender: sender)
  }

  @objc func editingChanged() {
    events.changed(text ?? "")
  }

  func textFieldShouldReturn(_ textField: UITextField) -> Bool {
    events.enter(text ?? "")
    return false
  }
  
  func textFieldDidBeginEditing(_ textField: UITextField) {
    events.began(text ?? "")
    if let selection {
      select(from: selection.location, to: selection.location + selection.length)
      self.selection = nil
    }
    MasonFocus.shared.fieldBegan(owner)
  }

  func textFieldDidEndEditing(_ textField: UITextField) {
    events.commit(text ?? "")
    MasonFocus.shared.resigned(self)
  }

  override var text: String? {
    didSet {
      selection = nil
      events.reset(text ?? "")
    }
  }

  // MARK: - Selection

  // UITextField has a selection only while it has the focus.
  private var selection: NSRange?

  override func resignFirstResponder() -> Bool {
    let current = focusedSelection
    let resigned = super.resignFirstResponder()
    if resigned, let current { selection = current }
    return resigned
  }

  private var focusedSelection: NSRange? {
    guard isFirstResponder, let range = selectedTextRange else { return nil }
    let start = offset(from: beginningOfDocument, to: range.start)
    return NSRange(location: start, length: offset(from: range.start, to: range.end))
  }

  private var currentSelection: NSRange {
    focusedSelection ?? selection ?? NSRange(location: (text ?? "").utf16.count, length: 0)
  }

  var selectionStart: Int { currentSelection.location }
  var selectionEnd: Int { currentSelection.location + currentSelection.length }

  func select(from start: Int, to end: Int) {
    guard isFirstResponder else {
      selection = NSRange(location: start, length: end - start)
      return
    }
    guard let from = position(from: beginningOfDocument, offset: start), let to = position(from: from, offset: end - start) else { return }
    selectedTextRange = textRange(from: from, to: to)
  }

  override func paste(_ sender: Any?) {
    if readOnly { return }
    if canPerformAction(#selector(paste(_:)), withSender: sender) { events.willUseClipboard("insertFromPaste") }
    super.paste(sender)
  }

  override func cut(_ sender: Any?) {
    if readOnly { return }
    if canPerformAction(#selector(cut(_:)), withSender: sender) { events.willUseClipboard("deleteByCut") }
    super.cut(sender)
  }

  func textField(_ textField: UITextField, shouldChangeCharactersIn range: NSRange, replacementString string: String) -> Bool {
    if readOnly { return false }
    let fitting = fittingText(string, replacing: range, of: textField.text ?? "", maxLength: maxLength)
    if fitting == string || textField.markedTextRange != nil {
      return allowsEdit(textField, range, string)
    }
    if !fitting.isEmpty, allowsEdit(textField, range, fitting),
       let start = textField.position(from: textField.beginningOfDocument, offset: range.location),
       let end = textField.position(from: start, offset: range.length),
       let place = textField.textRange(from: start, to: end) {
      textField.replace(place, withText: fitting)
      editingChanged()
    } else {
      events.dropClipboard()
    }
    return false
  }

  private func allowsEdit(_ textField: UITextField, _ range: NSRange, _ string: String) -> Bool {
    events.shouldChange(range, string, selected: currentSelection, undoManager: textField.undoManager)
  }
}
#endif
