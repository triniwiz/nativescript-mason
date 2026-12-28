//
//  InputEventsTests.swift
//  MasonTests
//
//  input/keydown events and keyboard traits of single-line inputs.
//

import XCTest
import UIKit
@testable import Mason

final class InputEventsTests: XCTestCase {
  private let mason = NSCMason.shared

  private func log(_ target: MasonEventTarget) -> () -> [String] {
    var lines: [String] = []
    for type in ["compositionstart", "compositionupdate", "compositionend", "beforeinput", "input"] {
      _ = target.addEventListener(type) { event in
        guard let event = event as? MasonInputEvent else { return }
        lines.append([event.type, event.inputType, event.data ?? "null", event.isComposing ? "composing" : nil].compactMap { $0 }.joined(separator: " "))
      }
    }
    return {
      defer { lines = [] }
      return lines
    }
  }

  /// What the keyboard does.
  private func type(_ text: String, _ field: MasonTextInput) {
    let range = field.markedTextRange.map { NSRange(location: field.offset(from: field.beginningOfDocument, to: $0.start), length: field.offset(from: $0.start, to: $0.end)) }
    guard field.textView(field, shouldChangeTextIn: range ?? field.selectedRange, replacementText: text) else { return }
    if text.isEmpty { field.deleteBackward() } else { field.insertText(text) }
  }

  func testEditsReportWhatWasInserted() {
    let input = MasonInput(mason: mason, type: .Text)
    let field = input.textInput
    let log = log(input)
    type("a", field)
    type("b", field)
    XCTAssertEqual(log(), ["beforeinput insertText a", "input insertText a", "beforeinput insertText b", "input insertText b"])

    input.select(from: 0, to: 2)
    type("c", field)
    XCTAssertEqual(input.value, "c")
    XCTAssertEqual(log(), ["beforeinput insertText c", "input insertText c"])

    field.selectedRange = NSRange(location: 0, length: 1)
    type("", field)
    XCTAssertEqual(log(), ["beforeinput deleteContentBackward null", "input deleteContentBackward null"])

    input.value = "from code"
    XCTAssertEqual(log(), [])
    XCTAssertEqual(input.selectionStart, 9)
  }

  func testAPreventedEditDoesNotHappen() {
    let input = MasonInput(mason: mason, type: .Text)
    var inputs = 0
    _ = input.addEventListener("beforeinput") { $0.preventDefault() }
    _ = input.addEventListener("input") { _ in inputs += 1 }
    type("a", input.textInput)
    XCTAssertEqual(input.value, "")
    XCTAssertEqual(inputs, 0)
  }

  func testPasteAndCutAreNamed() {
    let input = MasonInput(mason: mason, type: .Text)
    let field = input.textInput
    let log = log(input)
    field.events.willUseClipboard("insertFromPaste")
    type("two words", field)
    field.selectedRange = NSRange(location: 0, length: 3)
    field.events.willUseClipboard("deleteByCut")
    type("", field)
    XCTAssertEqual(log(), ["beforeinput insertFromPaste two words", "input insertFromPaste two words", "beforeinput deleteByCut null", "input deleteByCut null"])
  }

  func testAPasteThatDoesNotFitIsForgotten() {
    for kind in [MasonInputType.Text, .Password] {
      let input = MasonInput(mason: mason, type: kind)
      input.maxLength = 2
      input.value = "ab"
      let log = log(input)
      let events = kind == .Password ? input.passwordInput.events : input.textInput.events
      let edit: (NSRange, String) -> Bool = { range, text in
        kind == .Password
          ? input.passwordInput.textField(input.passwordInput, shouldChangeCharactersIn: range, replacementString: text)
          : input.textInput.textView(input.textInput, shouldChangeTextIn: range, replacementText: text)
      }
      events.willUseClipboard("insertFromPaste")
      XCTAssertFalse(edit(NSRange(location: 2, length: 0), "c"))
      XCTAssertEqual(log(), [])
      XCTAssertTrue(edit(NSRange(location: 1, length: 1), ""))
      XCTAssertEqual(log(), ["beforeinput deleteContentBackward null"])
    }
  }

  func testEnterInATextAreaIsALineBreak() {
    let area = MasonTextArea(mason: mason)
    let log = log(area)
    type("\n", area)
    XCTAssertEqual(area.value, "\n")
    XCTAssertEqual(log(), ["beforeinput insertLineBreak null", "input insertLineBreak null"])
  }

  func testCompositionEventsFollowTheKeyboard() {
    for target in [MasonInput(mason: mason, type: .Text), MasonTextArea(mason: mason)] as [MasonEventTarget] {
      let field = (target as? MasonInput)?.textInput ?? (target as! MasonTextArea)
      let log = log(target)
      var before: [String] = []
      _ = target.addEventListener("compositionstart") { _ in before.append(field.text) }
      type("a", field)
      _ = log()

      field.setMarkedText("n", selectedRange: NSRange(location: 1, length: 0))
      XCTAssertEqual(log(), ["compositionstart  composing", "compositionupdate n composing", "input insertCompositionText n composing"])
      XCTAssertEqual(before, ["a"], "the text is still what it was")
      XCTAssertTrue(field.textView(field, shouldChangeTextIn: NSRange(location: 1, length: 1), replacementText: "に"))
      field.setMarkedText("に", selectedRange: NSRange(location: 1, length: 0))
      XCTAssertEqual(log(), ["beforeinput insertCompositionText に composing", "compositionupdate に composing", "input insertCompositionText に composing"])

      // Picking a candidate
      type("二", field)
      XCTAssertEqual(field.text, "a二")
      XCTAssertEqual(log(), ["beforeinput insertCompositionText 二 composing", "input insertCompositionText 二 composing", "compositionend 二 composing"])

      // Keeping what is there
      field.setMarkedText("x", selectedRange: NSRange(location: 1, length: 0))
      _ = log()
      field.unmarkText()
      XCTAssertEqual(log(), ["compositionend x composing"])

      // Giving up
      field.setMarkedText("y", selectedRange: NSRange(location: 1, length: 0))
      _ = log()
      field.setMarkedText("", selectedRange: NSRange(location: 0, length: 0))
      XCTAssertEqual(field.text, "a二x")
      XCTAssertEqual(log(), ["compositionupdate  composing", "input insertCompositionText  composing", "compositionend  composing"])

      type("z", field)
      XCTAssertEqual(log(), ["beforeinput insertText z", "input insertText z"])
    }
  }

  func testSelection() {
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 300, height: 300))
    window.makeKeyAndVisible()
    for type in [MasonInputType.Text, .Password] {
      let input = MasonInput(mason: mason, type: type)
      window.addSubview(input)
      input.value = "h👍llo"
      XCTAssertEqual([input.selectionStart, input.selectionEnd], [6, 6])
      input.select(from: 1, to: 3)
      XCTAssertEqual([input.selectionStart, input.selectionEnd], [1, 3])
      let field: UIView & UITextInput = type == .Password ? input.passwordInput : input.textInput
      XCTAssertTrue(field.becomeFirstResponder())
      XCTAssertEqual([input.selectionStart, input.selectionEnd], [1, 3], "kept when it takes the focus")
      input.select(from: 0, to: 6)
      XCTAssertEqual([input.selectionStart, input.selectionEnd], [0, 6])
      _ = field.resignFirstResponder()
      XCTAssertEqual([input.selectionStart, input.selectionEnd], [0, 6], "and when it loses it")
    }
  }

  func testPasswordEditsReportWhatWasInserted() {
    let input = MasonInput(mason: mason, type: .Password)
    let log = log(input)
    let field = input.passwordInput
    let actions = field.actions(forTarget: field, forControlEvent: .editingChanged) ?? []
    XCTAssertTrue(actions.contains("editingChanged"))

    field.text = "secre"
    XCTAssertTrue(field.textField(field, shouldChangeCharactersIn: NSRange(location: 5, length: 0), replacementString: "t"))
    field.insertText("t")
    field.editingChanged()
    XCTAssertEqual(log(), ["beforeinput insertText t", "input insertText t"])
  }

  func testCheckboxEventsAreNotComposing() {
    let input = MasonInput(mason: mason, type: .Checkbox)
    var composing: [Bool] = []
    for type in ["beforeinput", "input", "change"] { _ = input.addEventListener(type) { composing.append($0.isComposing) } }
    input.activateControl()
    XCTAssertFalse(composing.isEmpty)
    XCTAssertFalse(composing.contains(true))
  }

  func testEmailAndUrlInputsDoNotAutocapitalize() {
    XCTAssertEqual(MasonInput(mason: mason, type: .Email).textInput.autocapitalizationType, .none)
    XCTAssertEqual(MasonInput(mason: mason, type: .Url).textInput.autocapitalizationType, .none)
    XCTAssertEqual(MasonInput(mason: mason, type: .Text).textInput.autocapitalizationType, .sentences)
  }

  func testReturnInSingleLineInputIsKeydownNotNewline() {
    let input = MasonInput(mason: mason, type: .Email)
    var keys: [String] = []
    _ = input.addEventListener("keydown") { event in keys.append((event as? MasonKeyboardEvent)?.key ?? "?") }

    let field = input.textInput
    let inserts = field.textView(field, shouldChangeTextIn: NSRange(location: 0, length: 0), replacementText: "\n")

    XCTAssertFalse(inserts)
    XCTAssertEqual(keys, ["Enter"])
  }

  func testReturnInPasswordInputEmitsKeydown() {
    let input = MasonInput(mason: mason, type: .Password)
    var keys: [String] = []
    _ = input.addEventListener("keydown") { event in keys.append((event as? MasonKeyboardEvent)?.key ?? "?") }

    XCTAssertFalse(input.passwordInput.textFieldShouldReturn(input.passwordInput))
    XCTAssertEqual(keys, ["Enter"])
  }
}
