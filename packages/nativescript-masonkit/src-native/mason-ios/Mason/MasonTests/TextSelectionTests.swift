//
//  TextSelectionTests.swift
//  MasonTests
//
//  Mirrors `TextSelectionInstrumentedTest.kt` and `selection_tests.rs`; keep them in step.
//

import XCTest
import UIKit
@testable import Mason

private final class FakeTouch: UITouch {
  var point: CGPoint
  let hitView: UIView?

  init(_ point: CGPoint, view: UIView?) {
    self.point = point
    hitView = view
    super.init()
  }

  override var view: UIView? { hitView }
  override var type: UITouch.TouchType { .direct }

  override func location(in view: UIView?) -> CGPoint { view?.convert(point, from: nil) ?? point }
}

final class TextSelectionTests: XCTestCase {
  private var window: UIWindow!
  private var root: MasonUIView!
  private var events: [String] = []

  override func setUp() {
    window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 800))
    root = NSCMason.shared.createView()
    root.node.userSelect = MasonUserSelect.text
    events = []
    for type in ["selectstart", "selectionchange"] { root.addEventListener(type) { [unowned self] in events.append($0.type) } }
    // Shown once there is something to select, which is when a window's gestures are set up.
    window.isHidden = false
  }

  override func tearDown() {
    MasonTextSelection.clear()
    window.isHidden = true
    window = nil
  }

  private func text(_ data: String, _ type: MasonTextType = .P, in parent: MasonUIView? = nil) -> MasonText {
    let text = NSCMason.shared.createTextView(type: type)
    text.append(text: data)
    (parent ?? root).append(text)
    return text
  }

  private func show() {
    let scale = Float(NSCMason.scale)
    root.frame = CGRect(x: 20, y: 100, width: 340, height: 600)
    window.addSubview(root)
    root.computeWithSize(340 * scale, 600 * scale)
    window.layoutIfNeeded()
  }

  /// The middle of the character at `at`, in the window.
  private func point(_ text: MasonText, _ at: Int) -> CGPoint {
    text.displayTextIfNeeded()
    let box = text.engine.rects(of: NSRange(location: at, length: 1))[0]
    return text.convert(CGPoint(x: box.midX, y: box.midY), to: nil)
  }

  private func settle(_ time: TimeInterval) { RunLoop.main.run(until: Date(timeIntervalSinceNow: time)) }

  private func touch(_ at: CGPoint, hold: Bool, to end: CGPoint? = nil) {
    let touch = FakeTouch(at, view: window.hitTest(at, with: nil))
    // UIKit only makes a used recognizer ready again after real touches.
    let press = MasonSelectionPress()
    window.addGestureRecognizer(press)
    press.touchesBegan([touch], with: UIEvent())
    if hold, let hit = touch.hitView, let node = MasonPointerDispatch.target(hitView: hit, point: touch.location(in: hit)),
       MasonTextSelection.isSelectable(node) { press.held(hit, node) }
    if let end {
      touch.point = end
      press.touchesMoved([touch], with: UIEvent())
    }
    press.touchesEnded([touch], with: UIEvent())
    press.reset()
    window.removeGestureRecognizer(press)
    settle(0.05)
  }

  private func hold(_ text: MasonText, _ at: Int, to: (MasonText, Int)? = nil) -> String {
    // A held finger near a handle would move it.
    MasonTextSelection.clear()
    touch(point(text, at), hold: true, to: to.map { point($0.0, $0.1) })
    return MasonTextSelection.text
  }

  func testAHeldFingerSelectsAWordAndDraggingMore() {
    let first = text("Hello wide world")
    _ = text("Second paragraph")
    let last = text("Third one")
    show()
    XCTAssertEqual(hold(first, 7), "wide")
    XCTAssertEqual(events, ["selectstart", "selectionchange"])
    XCTAssertEqual(MasonTextSelection.rects.split(separator: " ").count, 4)
    XCTAssertTrue(MasonTextSelection.showsHandles)
    XCTAssertEqual(hold(first, 7, to: (last, 2)), "wide world\nSecond paragraph\nThird")
    XCTAssertEqual(hold(last, 2, to: (first, 1)), "Hello wide world\nSecond paragraph\nThird")
    events = []
    touch(point(last, 7), hold: false)
    XCTAssertEqual(MasonTextSelection.text, "")
    XCTAssertEqual(events, ["selectionchange"])
    XCTAssertFalse(MasonTextSelection.showsHandles)
  }

  func testAHandleMovesItsEndOfTheSelection() throws {
    let first = text("Hello wide world, and more")
    show()
    XCTAssertEqual(hold(first, 7), "wide")
    let caret = try XCTUnwrap(MasonTextSelection.caret(end: true))
    let by = first.engine.rects(of: NSRange(location: 10, length: 7))[0].width
    touch(CGPoint(x: caret.minX, y: caret.maxY + 6), hold: false, to: CGPoint(x: caret.minX + by, y: caret.maxY + 6))
    XCTAssertEqual(MasonTextSelection.text, "wide world,")
    let start = try XCTUnwrap(MasonTextSelection.caret(end: false))
    touch(CGPoint(x: start.minX, y: start.minY - 6), hold: false, to: CGPoint(x: 0, y: start.minY - 6))
    XCTAssertEqual(MasonTextSelection.text, "Hello wide world,")
  }

  func testUserSelectSaysWhatCanBeSelected() {
    let label = text("A label")
    label.node.userSelect = MasonUserSelect.none
    let price = NSCMason.shared.createTextView(type: .Span)
    price.append(text: "two ")
    price.node.userSelect = MasonUserSelect.none
    let first = text("One ")
    first.append(price)
    first.append(text: "three")
    let code = NSCMason.shared.createView()
    code.node.userSelect = MasonUserSelect.all
    root.append(code)
    let line = text("npm install", in: code)
    _ = text("npm start", in: code)
    let last = text("Last")
    show()
    XCTAssertEqual(hold(label, 2), "")
    XCTAssertEqual(hold(line, 1), "npm install\nnpm start")
    XCTAssertEqual(hold(last, 1, to: (line, 4)), "npm install\nnpm start\nLast")
    MasonTextSelection.select(root)
    XCTAssertEqual(MasonTextSelection.text, "One three\nnpm install\nnpm start\nLast")
    MasonTextSelection.select(label)
    XCTAssertEqual(MasonTextSelection.text, "")
  }

  func testTheWordThatEndsAtTheCaretIsTaken() {
    let text = "wide, open" as NSString
    XCTAssertEqual(MasonTextSelection.word(in: text, at: 4), NSRange(location: 0, length: 4))
    XCTAssertEqual(MasonTextSelection.word(in: text, at: 6), NSRange(location: 6, length: 4))
    XCTAssertEqual(MasonTextSelection.word(in: text, at: 10), NSRange(location: 6, length: 4))
  }
}
