//
//  FormControlsTests.swift
//  MasonTests
//
//  Mirrors `FormControlsInstrumentedTest.kt`; keep the two in step.
//

import XCTest
import UIKit
@testable import Mason

private let fruit = "\u{1F}Apple\u{1E}g\u{1F}Citrus\u{1E}i\u{1F}Lemon\u{1E}id\u{1F}Lime\u{1E}\u{1F}Pear"

final class FormControlsTests: XCTestCase {
  private var log: [String] = []

  override func setUp() {
    log = []
  }

  private func input(_ type: MasonInputType) -> MasonInput {
    MasonInput(mason: NSCMason.shared, type: type)
  }

  private func listen(_ target: MasonEventTarget, _ types: String...) {
    for type in types { _ = target.addEventListener(type) { [weak self] in self?.log.append($0.type) } }
  }

  /// Types as the keyboard does.
  private func type(_ text: String, into field: MasonTextInput, replacing: NSRange? = nil) {
    let range = replacing ?? NSRange(location: (field.text as NSString).length, length: 0)
    if field.textView(field, shouldChangeTextIn: range, replacementText: text) {
      field.text = (field.text as NSString).replacingCharacters(in: range, with: text)
    }
  }

  func testSelectReportsThePickedOptionOnce() {
    let select = input(.Select)
    select.options = fruit
    XCTAssertEqual(select.selectedIndex, -1)
    XCTAssertEqual(select.value, "")
    select.selectedIndex = 1
    XCTAssertEqual(select.value, "Lemon")
    listen(select, "input", "change")
    select.selectedIndex = 0
    XCTAssertEqual(log, [])
    select.selectInput.pick(3)
    XCTAssertEqual(select.selectedIndex, 3)
    XCTAssertEqual(select.value, "Pear")
    XCTAssertEqual(log, ["input", "change"])
    select.selectInput.pick(3)
    select.selectInput.pick(2)
    XCTAssertEqual(select.selectedIndex, 3)
    XCTAssertEqual(log.count, 2)
  }

  func testSelectMenuHasGroupsAndDisabledOptions() throws {
    let select = input(.Select)
    select.options = fruit
    select.selectedIndex = 1
    let menu = select.selectInput.makeMenu()
    XCTAssertEqual(menu.children.map(\.title), ["Apple", "Citrus", "Pear"])
    let group = try XCTUnwrap(menu.children[1] as? UIMenu)
    let items = group.children.compactMap { $0 as? UIAction }
    XCTAssertEqual(items.map(\.title), ["Lemon", "Lime"])
    XCTAssertEqual(items.map(\.state), [.on, .off])
    XCTAssertTrue(items[1].attributes.contains(.disabled))
    XCTAssertFalse(items[0].attributes.contains(.disabled))
  }

  func testSelectIsAsWideAsItsWidestOption() {
    let select = input(.Select)
    select.options = "\u{1F}a"
    let narrow = select.selectInput.contentSize.width
    select.options = "\u{1F}a\u{1E}\u{1F}a much wider option"
    XCTAssertGreaterThan(select.selectInput.contentSize.width, narrow + 50)
    let drawn = select.selectInput.contentSize.width
    select.cssAppearance = .None
    XCTAssertLessThan(select.selectInput.contentSize.width, drawn)
  }

  func testRangeKeepsToItsLimitsAndSteps() {
    let range = input(.Range)
    XCTAssertEqual(range.value, "50")
    range.setBounds("10", max: "20", step: "4")
    range.value = "15.5"
    XCTAssertEqual(range.value, "14")
    range.value = "99"
    XCTAssertEqual(range.value, "18")
    range.setBounds("0", max: "1", step: "0.1")
    range.value = "0.3"
    XCTAssertEqual(range.value, "0.3")
    range.rangeInput.step(1)
    XCTAssertEqual(range.value, "0.4")
    range.setBounds("-1", max: "1", step: "any")
    range.value = "0.25"
    XCTAssertEqual(range.value, "0.25")
    range.value = "nope"
    XCTAssertEqual(range.value, "0")
    XCTAssertEqual(range.valueAsNumber, 0)
  }

  func testLimitsSetBeforeTheTypeStillApply() {
    let field = input(.Text)
    field.setBounds("0", max: "10", step: "")
    field.maxLength = 2
    field.readOnly = true
    field.type = .Password
    XCTAssertEqual(field.passwordInput.maxLength, 2)
    XCTAssertTrue(field.passwordInput.readOnly)
    field.type = .Range
    field.value = "40"
    XCTAssertEqual(field.value, "10")
  }

  func testMaxLengthCutsWhatIsTyped() {
    let field = input(.Text)
    let area = MasonTextArea(mason: NSCMason.shared)
    field.maxLength = 4
    area.maxLength = 4
    listen(field, "beforeinput")
    for text in [field.textInput, area] {
      type("abc", into: text)
      type("defg", into: text)
      XCTAssertEqual(text.text, "abcd")
      type("x", into: text)
      XCTAssertEqual(text.text, "abcd")
      type("xy", into: text, replacing: NSRange(location: 1, length: 1))
      XCTAssertEqual(text.text, "axcd")
      type("", into: text, replacing: NSRange(location: 1, length: 3))
      XCTAssertEqual(text.text, "a")
      // Two units each, and never cut in half.
      type("😀😀", into: text)
      XCTAssertEqual(text.text, "a😀")
    }
    XCTAssertEqual(log.count, 5)
    field.value = "longer than that"
    XCTAssertEqual(field.value, "longer than that")
  }

  func testMaxLengthAppliesToPasswords() {
    let field = input(.Password)
    field.maxLength = 3
    let password = field.passwordInput
    XCTAssertTrue(password.textField(password, shouldChangeCharactersIn: NSRange(location: 0, length: 0), replacementString: "ab"))
    password.text = "ab"
    XCTAssertFalse(password.textField(password, shouldChangeCharactersIn: NSRange(location: 2, length: 0), replacementString: "cde"))
    XCTAssertEqual(password.text, "abc")
  }

  func testAReadOnlyFieldTakesNoEdits() {
    let field = input(.Text)
    let area = MasonTextArea(mason: NSCMason.shared)
    field.readOnly = true
    area.readOnly = true
    for text in [field.textInput, area] {
      XCTAssertFalse(text.isEditable)
      XCTAssertTrue(text.isSelectable)
    }
    area.disabled = true
    area.readOnly = false
    XCTAssertFalse(area.isEditable, "still disabled")
    area.disabled = false
    XCTAssertTrue(area.isEditable)
    field.value = "code"
    field.type = .Password
    XCTAssertEqual(field.value, "code")
    let password = field.passwordInput
    XCTAssertFalse(password.textField(password, shouldChangeCharactersIn: NSRange(location: 0, length: 0), replacementString: "x"))
    field.readOnly = false
    XCTAssertTrue(password.textField(password, shouldChangeCharactersIn: NSRange(location: 0, length: 0), replacementString: "x"))
  }

  func testActivatingTogglesACheckboxAndOnlyChecksARadio() {
    let box = input(.Checkbox)
    listen(box, "change")
    box.activateControl()
    XCTAssertTrue(box.checked)
    box.activateControl()
    XCTAssertFalse(box.checked)
    XCTAssertEqual(log.count, 2)
    let radio = input(.Radio)
    radio.activateControl()
    radio.activateControl()
    XCTAssertTrue(radio.checked)
    box.disabled = true
    box.activateControl()
    XCTAssertFalse(box.checked)
  }

  func testAColorReportsInputWhileOpenAndChangeWhenClosed() {
    let color = input(.Color)
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 200, height: 200))
    window.rootViewController = UIViewController()
    window.rootViewController?.view.addSubview(color)
    window.isHidden = false
    listen(color, "input", "change")
    let picker = UIColorPickerViewController()
    color.activateControl()
    color.colorInput.colorPickerViewController(picker, didSelect: UIColor(css: "#336699")!, continuously: true)
    XCTAssertEqual(color.value, "#336699")
    XCTAssertEqual(log, ["input"])
    color.colorInput.colorPickerViewControllerDidFinish(picker)
    color.colorInput.colorPickerViewControllerDidFinish(picker)
    XCTAssertEqual(log, ["input", "change"])
  }

  func testAReadOnlyFieldTakesTheFocus() {
    let field = input(.Text)
    field.value = "kept"
    field.readOnly = true
    field.frame = CGRect(x: 0, y: 0, width: 200, height: 40)
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 200, height: 200))
    window.rootViewController = UIViewController()
    window.rootViewController?.view.addSubview(field)
    window.makeKeyAndVisible()
    listen(field, "focus")
    XCTAssertTrue(field.textInput.becomeFirstResponder())
    XCTAssertEqual(log, ["focus"])
    field.textInput.resignFirstResponder()
  }

  func testMarkupGivesControlsTheirAttributes() throws {
    let root = NSCMason.shared.createView()
    root.innerHTML = """
      <input type="range" value="300" max="400" step="50">
      <input type="checkbox" checked>
      <input maxlength="3" readonly value="abcd">
      <textarea>
      two &amp; lines
      </textarea>
      <select><option> One <option value="2" selected>Two</option>
        <optgroup label="More" disabled><option label="Three">3</option></optgroup></select>
      <p>after</p>
      """
    var inputs: [MasonInput] = []
    var areas: [MasonTextArea] = []
    func visit(_ node: MasonNode) {
      if let input = node.view as? MasonInput { inputs.append(input) }
      if let area = node.view as? MasonTextArea { areas.append(area) }
      node.getChildren().forEach(visit)
    }
    visit(root.node)
    XCTAssertEqual(inputs.map(\.type), [.Range, .Checkbox, .Text, .Select])
    guard inputs.count == 4 else { return }
    XCTAssertEqual(inputs[0].value, "300")
    XCTAssertTrue(inputs[1].checked)
    XCTAssertEqual(inputs[2].value, "abcd")
    XCTAssertEqual(inputs[2].maxLength, 3)
    XCTAssertTrue(inputs[2].readOnly)
    XCTAssertEqual(areas.first?.value.trimmingCharacters(in: .whitespacesAndNewlines), "two & lines")
    XCTAssertEqual(inputs[3].options, "\u{1F}One\u{1E}\u{1F}Two\u{1E}g\u{1F}More\u{1E}id\u{1F}Three")
    XCTAssertEqual(inputs[3].selectedIndex, 1)
  }

  func testADisabledControlFadesItsTextUnlessCssColorsIt() {
    let faded = UInt32(0x66000000)
    let field = input(.Text)
    let area = MasonTextArea(mason: NSCMason.shared)
    let button = NSCMason.shared.createButton()
    field.disabled = true
    area.disabled = true
    button.isEnabled = false
    for style in [field.style, area.style, button.style] { XCTAssertEqual(style.resolvedColor, faded) }
    field.style.color = 0xFF112233
    XCTAssertEqual(field.style.resolvedColor, 0xFF112233)
    area.disabled = false
    button.isEnabled = true
    for style in [area.style, button.style] { XCTAssertEqual(style.resolvedColor, 0xFF000000) }
    let range = input(.Range)
    range.disabled = true
    XCTAssertEqual(range.rangeInput.alpha, 0.4, accuracy: 0.01)
    range.type = .Text
    XCTAssertEqual(range.textInput.alpha, 1)
  }

  func testAButtonInputFitsItsLabel() {
    let root = NSCMason.shared.createView()
    let submit = input(.Submit)
    submit.value = "A label longer than the old limit"
    root.addView(submit)
    root.computeWithSize(2000, -1)
    let label = NSAttributedString(string: submit.value, attributes: submit.node.getDefaultAttributes()).size().width
    XCTAssertGreaterThanOrEqual(submit.frame.width, label + 12)
  }

  func testAButtonKeepsItsOwnTextColor() {
    let root = NSCMason.shared.createView()
    root.style.color = 0xFFFFFFFF
    let button = NSCMason.shared.createButton()
    let label = NSCMason.shared.createTextView(type: .Span)
    let submit = input(.Submit)
    let field = input(.Text)
    button.addView(label)
    for view in [button, submit, field] as [UIView] { root.addView(view) }
    for style in [button.style, label.style, submit.style] { XCTAssertEqual(style.resolvedColor, 0xFF000000) }
    XCTAssertEqual(field.style.resolvedColor, 0xFFFFFFFF)
    field.style.setUInt32(StyleKeys.FONT_COLOR, 0xFF112233)
    field.style.setUInt8(StyleKeys.FONT_COLOR_STATE, StyleState.INHERITED)
    field.disabled = true
    XCTAssertEqual(field.style.resolvedColor, 0x66112233)
    button.style.color = 0xFF00FF00
    XCTAssertEqual(label.style.resolvedColor, 0xFF00FF00)
  }

  func testATouchOnThePaddingReachesTheControl() {
    let root = NSCMason.shared.createView()
    let field = input(.Text)
    let scale = NSCMason.scale
    field.style.padding = MasonRect(.Points(20 * scale), .Points(20 * scale), .Points(20 * scale), .Points(20 * scale))
    root.addView(field)
    root.computeWithSize(2000, -1)
    field.layoutIfNeeded()
    XCTAssertGreaterThan(field.textInput.frame.minX, 10)
    XCTAssertTrue(field.hitTest(CGPoint(x: 3, y: 3), with: nil) === field.textInput)
    XCTAssertNil(field.hitTest(CGPoint(x: -3, y: 3), with: nil))
  }
}
