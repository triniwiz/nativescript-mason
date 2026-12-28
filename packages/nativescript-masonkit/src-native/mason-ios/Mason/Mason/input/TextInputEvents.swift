//
//  TextInputEvents.swift
//  Mason
//

import Foundation

/// The `inputType` of putting `text` in place of `range`.
internal func mapTextInputType(range: NSRange, replacement text: String, selected: NSRange?) -> String {
  if text.isEmpty { return "deleteContentBackward" }
  if text == "\n" { return "insertLineBreak" }
  // Autocorrection replaces a word that isn't selected.
  if range.length > 0, let selected, selected != range { return "insertReplacementText" }
  return "insertText"
}

/// Raises a text field's events with the DOM's names, data and order.
final class TextInputEvents {
  weak var owner: MasonElement?
  private(set) var isComposing = false

  // The edit `beforeinput` allowed, for the `input` that follows it.
  private var edit: (type: String, data: String?)?
  private var clipboard: String?
  private var composed = ""
  private var last = ""
  private var committed = MasonCommittedText()

  @discardableResult
  func dispatch(_ type: String, cancelable: Bool = false) -> Bool {
    send(MasonEvent(type: type, options: MasonEventOptions(isComposing: isComposing)), cancelable)
  }

  @discardableResult
  private func send(_ event: MasonEvent, _ cancelable: Bool = false) -> Bool {
    guard let owner else { return true }
    event.bubbles = true
    event.cancelable = cancelable
    event.target = owner
    owner.node.mason.dispatch(event, owner.node)
    return !event.defaultPrevented
  }

  @discardableResult
  private func input(_ type: String, _ inputType: String?, _ data: String?, cancelable: Bool = false) -> Bool {
    send(MasonInputEvent(type: type, data: data, inputType: inputType, options: MasonEventOptions(isComposing: isComposing)), cancelable)
  }

  // MARK: - Edits

  /// The next edit is a paste or a cut. UIKit makes it after `paste` returns, so only call this when there will be one.
  func willUseClipboard(_ inputType: String) {
    clipboard = inputType
  }

  var isPasting: Bool { clipboard == "insertFromPaste" }

  func dropClipboard() {
    clipboard = nil
  }

  /// Raises `beforeinput`; false when the edit must not happen.
  func shouldChange(_ range: NSRange, _ text: String, selected: NSRange?, undoManager: UndoManager?) -> Bool {
    var type = mapTextInputType(range: range, replacement: text, selected: selected)
    if undoManager?.isUndoing == true {
      type = "historyUndo"
    } else if undoManager?.isRedoing == true {
      type = "historyRedo"
    } else if let clipboard {
      type = clipboard
    } else if isComposing {
      type = "insertCompositionText"
    }
    clipboard = nil
    return allows(type, text)
  }

  private func allows(_ type: String, _ text: String) -> Bool {
    let data = type.hasPrefix("insert") && type != "insertLineBreak" ? text : nil
    edit = nil
    guard input("beforeinput", type, data, cancelable: true) else { return false }
    edit = (type, data)
    return true
  }

  /// Raises `input` for the edit that made the text `value`.
  func changed(_ value: String) {
    defer {
      edit = nil
      last = value
    }
    // Ending a composition reports a change too, with the same text.
    if edit == nil, value == last { return }
    input("input", edit?.type ?? "insertText", edit?.data)
  }

  /// Code set the text.
  func reset(_ value: String) {
    last = value
    edit = nil
  }

  // MARK: - Composition

  /// The keyboard is about to show `text` as not committed yet, in place of `replaced`.
  func compose(_ text: String, replacing replaced: String) {
    if !isComposing {
      if text.isEmpty { return }
      isComposing = true
      composition("compositionstart", replaced)
    }
    composed = text
    edit = ("insertCompositionText", text)
    composition("compositionupdate", text)
  }

  /// The composition becomes `text`, or what it was.
  func commitComposition(_ text: String?) {
    guard isComposing, let text else { return }
    composed = text
    edit = ("insertCompositionText", text)
  }

  func endComposition() {
    guard isComposing else { return }
    composition("compositionend", composed)
    isComposing = false
    composed = ""
  }

  private func composition(_ type: String, _ data: String) {
    input(type, nil, data)
  }

  // MARK: - Focus

  func began(_ value: String) {
    committed.began(value)
    last = value
  }

  func commit(_ value: String) {
    if committed.commit(value) { dispatch("change") }
  }

  func enter(_ value: String) {
    if let owner { MasonKeyboardEvent.dispatchEnter(owner) }
    commit(value)
  }
}
