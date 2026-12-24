//
//  KeyboardFocusTests.swift
//  MasonTests
//
//  Keyboard focus, key events and activation through MasonFocus.
//

import XCTest
import UIKit
@testable import Mason

private final class FakeKey: UIKey {
  private let code: UIKeyboardHIDUsage
  private let text: String
  private let flags: UIKeyModifierFlags

  init(_ code: UIKeyboardHIDUsage, _ text: String, _ flags: UIKeyModifierFlags) {
    self.code = code
    self.text = text
    self.flags = flags
    super.init()
  }

  required init?(coder: NSCoder) { fatalError() }
  override var keyCode: UIKeyboardHIDUsage { code }
  override var characters: String { text }
  override var charactersIgnoringModifiers: String { text }
  override var modifierFlags: UIKeyModifierFlags { flags }
}

private final class FakePress: UIPress {
  private let fake: UIKey
  init(_ key: UIKey) {
    fake = key
    super.init()
  }
  override var key: UIKey? { fake }
}

private final class FakeTouch: UITouch {
  private let hit: UIView
  private let kind: UITouch.TouchType
  init(_ hit: UIView, _ kind: UITouch.TouchType) {
    self.hit = hit
    self.kind = kind
    super.init()
  }
  override var view: UIView? { hit }
  override var window: UIWindow? { hit.window }
  override var type: UITouch.TouchType { kind }
  override func location(in view: UIView?) -> CGPoint { CGPoint(x: 1, y: 1) }
}

final class KeyboardFocusTests: XCTestCase {
  private var window: UIWindow!
  private var root: MasonUIView!
  private var log: [String] = []

  override func setUp() {
    super.setUp()
    let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first
    window = scene.map { UIWindow(windowScene: $0) } ?? UIWindow()
    window.frame = CGRect(x: 0, y: 0, width: 300, height: 400)
    root = MasonUIView(mason: NSCMason.shared)
    window.addSubview(root)
    root.frame = window.bounds
    window.makeKeyAndVisible()
  }

  override func tearDown() {
    if let node = MasonFocus.shared.focused { MasonFocus.shared.blur(node) }
    window.isHidden = true
    window = nil
    root = nil
    log = []
    super.tearDown()
  }

  private func box(_ tabIndex: Int? = nil, in parent: MasonUIView? = nil) -> MasonUIView {
    let view = MasonUIView(mason: NSCMason.shared)
    (parent ?? root).addView(view)
    view.frame = CGRect(x: 0, y: 0, width: 50, height: 20)
    if let tabIndex { view.mason_setTabIndex(tabIndex) }
    return view
  }

  private func record(_ name: String, _ view: MasonEventTarget, _ types: String...) {
    for type in types {
      view.addEventListener(type) { [unowned self] event in
        let key = (event as? MasonKeyboardEvent).map { ":\($0.key):\($0.code)" } ?? ""
        self.log.append("\(name).\(type)\(key)")
      }
    }
  }

  private var focused: UIView? { MasonFocus.shared.focused?.view }

  @discardableResult
  private func press(_ code: UIKeyboardHIDUsage, _ text: String = "", _ flags: UIKeyModifierFlags = []) -> Bool {
    let press = FakePress(FakeKey(code, text, flags))
    let field = MasonFocus.shared.focused.flatMap { MasonFocus.field(of: $0) }
    let view = field ?? MasonFocus.shared.host ?? root!
    let rest = MasonFocus.shared.began([press], in: view)
    _ = MasonFocus.shared.ended([press], in: view)
    return rest.isEmpty
  }

  private func turn() {
    let done = expectation(description: "turn")
    DispatchQueue.main.async { DispatchQueue.main.async { done.fulfill() } }
    wait(for: [done], timeout: 2)
  }

  func testTabFollowsDocumentOrderAndSkipsNegative() {
    let a = box(0)
    let inner = box(5, in: a)
    _ = box()
    _ = box(-1)
    let button = Button(mason: NSCMason.shared)
    root.addView(button)
    var seen: [UIView?] = []
    for _ in 0..<4 {
      press(.keyboardTab)
      seen.append(focused)
    }
    XCTAssertEqual(seen, [a, inner, button, a])
    press(.keyboardTab, "", .shift)
    XCTAssertTrue(focused === button)
    button.isEnabled = false
    XCTAssertFalse(button.mason_focus())
  }

  func testFocusEventsAndRelatedTarget() {
    let a = box(0), b = box(-1)
    record("a", a, "focus", "blur", "focusout")
    record("b", b, "focus", "focusin")
    record("root", root, "focus", "focusin", "focusout")
    var related: UIView?
    b.addEventListener("focus") { related = ($0 as? MasonFocusEvent)?.relatedTarget as? UIView }
    XCTAssertTrue(a.mason_focus())
    XCTAssertTrue(a.isFirstResponder)
    log = []
    XCTAssertTrue(b.mason_focus())
    XCTAssertTrue(related === a)
    XCTAssertEqual(log, ["a.blur", "a.focusout", "root.focusout", "b.focus", "b.focusin", "root.focusin"])
    turn()
    XCTAssertTrue(focused === b, "the old view resigning doesn't clear the new focus")
    XCTAssertFalse(box().mason_focus())
  }

  func testKeysBubbleFromTheFocusedElement() {
    let a = box(0)
    record("a", a, "keydown", "keyup")
    record("root", root, "keydown")
    a.mason_focus()
    XCTAssertTrue(press(.keyboardA, "a"))
    press(.keyboardUpArrow, UIKeyCommand.inputUpArrow)
    XCTAssertEqual(log, ["a.keydown:a:KeyA", "root.keydown:a:KeyA", "a.keyup:a:KeyA",
                         "a.keydown:ArrowUp:ArrowUp", "root.keydown:ArrowUp:ArrowUp", "a.keyup:ArrowUp:ArrowUp"])
  }

  func testUnusedKeysAreLeftToUIKit() {
    let a = box(0)
    a.mason_focus()
    XCTAssertFalse(press(.keyboardA, "a"))
    record("a", a, "keydown")
    XCTAssertFalse(press(.keyboardS, "s", .command))
    XCTAssertFalse(press(.keyboardPageDown))
    XCTAssertTrue(press(.keyboardS, "s"))
  }

  func testPreventDefaultStopsTabAndActivation() {
    let button = Button(mason: NSCMason.shared)
    root.addView(button)
    _ = box(0)
    record("button", button, "click")
    button.addEventListener("keydown") { $0.preventDefault() }
    button.mason_focus()
    press(.keyboardTab)
    press(.keyboardReturnOrEnter)
    press(.keyboardSpacebar, " ")
    XCTAssertTrue(focused === button)
    XCTAssertEqual(log, [])
  }

  func testEnterAndSpaceClickButtonsOnly() {
    let button = Button(mason: NSCMason.shared), div = box(0)
    root.addView(button)
    record("button", button, "click")
    record("div", div, "click")
    button.mason_focus()
    press(.keyboardReturnOrEnter)
    press(.keyboardSpacebar, " ")
    div.mason_focus()
    press(.keyboardReturnOrEnter)
    press(.keyboardSpacebar, " ")
    XCTAssertEqual(log, ["button.click", "button.click"])
  }

  func testSpaceTogglesACheckboxAndArrowsMoveASlider() {
    let check = MasonInput(mason: NSCMason.shared, type: .Checkbox)
    let range = MasonInput(mason: NSCMason.shared, type: .Range)
    root.addView(check)
    root.addView(range)
    record("check", check, "change", "click")
    record("range", range, "input")
    range.value = "50"
    check.mason_focus()
    press(.keyboardSpacebar, " ")
    XCTAssertTrue(check.checked)
    press(.keyboardReturnOrEnter)
    range.mason_focus()
    press(.keyboardRightArrow)
    XCTAssertEqual(range.value, "51")
    XCTAssertEqual(log, ["check.change", "check.click", "range.input"])
  }

  // Without an app UIKit gives no text field the keyboard, so its delegate calls are made here.
  func testTextInputs() {
    let text = MasonInput(mason: NSCMason.shared, type: .Text)
    let password = MasonInput(mason: NSCMason.shared, type: .Password)
    for input in [text, password] {
      root.addView(input)
      input.frame = CGRect(x: 0, y: 0, width: 100, height: 30)
      input.layoutIfNeeded()
    }
    record("text", text, "focus", "blur", "keydown")
    record("password", password, "focus", "blur")
    record("text", text, "change")
    text.textInput.textViewDidBeginEditing(text.textInput)
    XCTAssertTrue(focused === text)
    XCTAssertFalse(press(.keyboardA, "a"), "the field types it")
    text.textInput.textViewDidEndEditing(text.textInput)
    password.passwordInput.textFieldDidBeginEditing(password.passwordInput)
    turn()
    XCTAssertTrue(focused === password)
    password.passwordInput.textFieldDidEndEditing(password.passwordInput)
    turn()
    XCTAssertNil(focused)
    XCTAssertEqual(log, ["text.focus", "text.keydown:a:KeyA", "text.blur", "password.focus", "password.blur"])
  }

  func testChangeIsRaisedForEditsOnly() {
    let input = MasonInput(mason: NSCMason.shared, type: .Text)
    root.addView(input)
    let field = input.textInput
    record("text", input, "change")
    field.textViewDidBeginEditing(field)
    field.textViewDidEndEditing(field)
    XCTAssertEqual(log, [])
    field.textViewDidBeginEditing(field)
    field.text = "a"
    _ = field.textView(field, shouldChangeTextIn: NSRange(location: 1, length: 0), replacementText: "\n")
    XCTAssertEqual(log, ["text.change"], "Enter commits the edit")
    field.textViewDidEndEditing(field)
    XCTAssertEqual(log, ["text.change"])
  }

  func testATabThatArrivesAsTextMovesTheFocus() {
    let input = MasonInput(mason: NSCMason.shared, type: .Text)
    root.addView(input)
    input.frame = CGRect(x: 0, y: 0, width: 100, height: 30)
    input.layoutIfNeeded()
    let next = box(0)
    root.computeWithSize(300 * NSCMason.scale, 400 * NSCMason.scale)
    root.layoutIfNeeded()
    if input.window == nil { root.addSubview(input) }
    let field = input.textInput
    field.textViewDidBeginEditing(field)
    XCTAssertFalse(field.textView(field, shouldChangeTextIn: NSRange(location: 0, length: 0), replacementText: "\t"))
    XCTAssertTrue(focused === next)
  }

  func testDateValueIsEmptyUntilComplete() {
    let date = MasonInput(mason: NSCMason.shared, type: .Date)
    XCTAssertEqual(date.value, "")
    date.value = "2026-12-24"
    XCTAssertEqual(date.value, "2026-12-24")
    date.value = ""
    XCTAssertEqual(date.value, "")
  }

  func testAClickMovesTheFocusButATapKeepsTheKeyboardUp() {
    let input = MasonInput(mason: NSCMason.shared, type: .Text)
    root.addView(input)
    let a = box(0)
    input.textInput.textViewDidBeginEditing(input.textInput)
    MasonFocus.shared.pressed(FakeTouch(a, .direct))
    XCTAssertTrue(focused === input)
    MasonFocus.shared.pressed(FakeTouch(a, .indirectPointer))
    XCTAssertTrue(focused === a)
    XCTAssertFalse(a.mason_isFocusVisible())
    MasonFocus.shared.pressed(FakeTouch(root, .direct))
    XCTAssertNil(focused)
  }

  func testDatePartsAreListedOnce() {
    XCTAssertEqual(MasonInput(mason: NSCMason.shared, type: .Date).dateInput.fields.count, 3)
  }

  func testScrollKeys() {
    let page = UIScrollView()
    window.addSubview(page)
    page.frame = window.bounds
    page.contentSize = CGSize(width: 300, height: 2000)
    let a = box(0)
    page.addSubview(a)
    a.mason_focus()
    let top = page.contentOffset.y
    func offset(after code: UIKeyboardHIDUsage, _ flags: UIKeyModifierFlags = []) -> CGFloat {
      UIView.performWithoutAnimation { _ = press(code, "", flags) }
      return page.contentOffset.y - top
    }
    XCTAssertEqual(offset(after: .keyboardDownArrow), 40, accuracy: 1)
    XCTAssertEqual(offset(after: .keyboardSpacebar), 390, accuracy: 1)
    XCTAssertEqual(offset(after: .keyboardSpacebar, .shift), 40, accuracy: 1)
    XCTAssertGreaterThan(offset(after: .keyboardEnd), 1500)
    XCTAssertEqual(offset(after: .keyboardHome), 0, accuracy: 1)
    a.addEventListener("keydown") { $0.preventDefault() }
    XCTAssertEqual(offset(after: .keyboardDownArrow), 0, accuracy: 1)
    page.removeFromSuperview()
  }

  func testInlineLinkIsAStopWithARing() throws {
    let text = MasonText(mason: NSCMason.shared, type: .P)
    let link = MasonText(mason: NSCMason.shared, type: .A)
    text.append(text: "Read ")
    link.append(text: "the docs")
    text.append(link)
    text.append(text: " now")
    root.addView(text)
    link.mason_setTabIndex(0)
    record("link", link, "click")
    root.computeWithSize(300 * Float(NSCMason.scale), 400 * Float(NSCMason.scale))
    UIGraphicsImageRenderer(bounds: text.bounds).image { text.layer.render(in: $0.cgContext) }
    press(.keyboardTab)
    XCTAssertTrue(focused === link)
    XCTAssertTrue(text.isFirstResponder)
    press(.keyboardReturnOrEnter)
    XCTAssertEqual(log, ["link.click"])
    let rects = text.engine.inlineRects(of: link.node)
    XCTAssertEqual(rects.count, 1)
    let rect = try XCTUnwrap(rects.first)
    XCTAssertGreaterThan(rect.minX, 10)
    XCTAssertLessThan(rect.maxX, 200)
    XCTAssertTrue(text.layer.sublayers?.contains { $0 is CAShapeLayer && ($0 as! CAShapeLayer).path?.boundingBox.isEmpty == false } == true)
    XCTAssertTrue(link.mason_isFocusVisible())
    link.mason_setFocusRing(false)
    XCTAssertFalse(text.layer.sublayers?.contains { $0 is CAShapeLayer } == true)
  }

  private func paint(_ view: MasonUIView, _ state: PseudoState, _ color: UInt32) {
    let buffer = view.node.preparePseudoBuffer(state.rawValue)
    buffer.mutableBytes.storeBytes(of: color, toByteOffset: StyleKeys.BACKGROUND_COLOR, as: UInt32.self)
    MasonNode.markPseudoSet(buffer, .backgroundColor)
  }

  func testFocusStyles() {
    let outer = box(), a = box(0, in: outer), b = box(0, in: outer)
    paint(outer, .focusWithin, 0xFF0000FF)
    paint(a, .focus, 0xFFFF0000)
    press(.keyboardTab)
    XCTAssertTrue(focused === a)
    XCTAssertEqual(a.style.resolvedBackgroundColor, 0xFFFF0000)
    XCTAssertEqual(outer.style.resolvedBackgroundColor, 0xFF0000FF)
    XCTAssertTrue(a.node.hasPseudo(.focusVisible))
    b.mason_focus()
    XCTAssertFalse(a.node.hasPseudo(.focus))
    XCTAssertFalse(a.node.hasPseudo(.focusVisible))
    XCTAssertTrue(outer.node.hasPseudo(.focusWithin))
    b.mason_blur()
    XCTAssertFalse(outer.node.hasPseudo(.focusWithin))
  }

  func testRemovingTheFocusedElementClearsTheFocus() {
    let a = box(0)
    a.mason_focus()
    root.removeView(a)
    turn()
    XCTAssertNil(focused)
  }
}
