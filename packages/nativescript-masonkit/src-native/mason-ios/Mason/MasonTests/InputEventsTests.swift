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

  func testPasswordInputEmitsInputOnEditingChanged() {
    let input = MasonInput(mason: mason, type: .Password)
    var data: [String?] = []
    _ = input.addEventListener("input") { event in data.append((event as? MasonInputEvent)?.data) }

    let field = input.passwordInput
    let actions = field.actions(forTarget: field, forControlEvent: .editingChanged) ?? []
    XCTAssertTrue(actions.contains("editingChanged"))

    field.text = "secret"
    field.editingChanged()
    XCTAssertEqual(data, ["secret"])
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
