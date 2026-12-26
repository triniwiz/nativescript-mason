//
//  TextScaleTests.swift
//  MasonTests
//

import XCTest
@testable import Mason

final class TextScaleTests: XCTestCase {
  private let mason = NSCMason.shared
  private var root: MasonUIView!

  override func setUp() {
    root = mason.createView()
  }

  override func tearDown() {
    root.mason_setTextScale(0)
  }

  private func compute() {
    root.computeWithSize(400 * NSCMason.scale, 800 * NSCMason.scale)
  }

  private func height(_ view: MasonElement) -> CGFloat {
    CGFloat(view.node.computedLayout.height) / CGFloat(NSCMason.scale)
  }

  private func pointSize(_ node: MasonNode) -> CGFloat {
    CTFontGetSize(node.getDefaultAttributes()[.font] as! CTFont)
  }

  func testTextGrowsAndShrinksBack() {
    let p = mason.createTextView(type: .P), span = mason.createTextView(type: .Span)
    p.append(text: "Some ")
    span.append(text: "words")
    p.append(span)
    span.style.fontSize = 10
    root.addView(p)
    root.append(text: "Loose text")
    compute()
    let before = height(p), all = height(root)
    root.mason_setTextScale(2)
    compute()
    XCTAssertEqual(pointSize(p.node), 32)
    XCTAssertEqual(pointSize(span.node), 20)
    XCTAssertEqual(height(p), before * 2, accuracy: 1.5)
    XCTAssertGreaterThan(height(root), all * 1.5)
    XCTAssertEqual(p.style.fontSize, 16, "the CSS size is as it was")
    root.mason_setTextScale(0)
    compute()
    XCTAssertEqual(pointSize(span.node), 10)
    XCTAssertEqual(height(p), before, accuracy: 0.5)
  }

  func testAnElementCanKeepItsOwnScale() {
    let p = mason.createTextView(type: .P), q = mason.createTextView(type: .P)
    root.addView(p)
    root.addView(q)
    q.mason_setTextScale(1)
    root.mason_setTextScale(1.5)
    XCTAssertEqual(pointSize(p.node), 24)
    XCTAssertEqual(pointSize(q.node), 16)
  }

  func testInputsAndUnitlessLineHeight() {
    let input = mason.createInput(.Text), area = mason.createTextArea(), p = mason.createTextView(type: .P)
    p.append(text: "One line")
    p.style.setLineHeight(2, true)
    for view in [input, area, p] as [UIView] { root.addView(view) }
    compute()
    let (i, a, l) = (height(input), height(area), height(p))
    root.mason_setTextScale(2)
    compute()
    XCTAssertGreaterThan(height(input), i * 1.4)
    XCTAssertGreaterThan(height(area), a * 1.4)
    XCTAssertEqual(height(p), l * 2, accuracy: 1)
  }

  func testATextAreaFollowsItsFontSize() {
    let area = mason.createTextArea()
    area.style.fontSize = 24
    XCTAssertEqual(area.font?.pointSize, 24)
  }

  func testALineOfControlsFollowsTheScale() {
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 400, height: 800))
    window.addSubview(root)
    root.frame = window.bounds
    let block = mason.createView(), button = mason.createButton(), input = mason.createInput(.Text), area = mason.createTextArea()
    button.append(text: "Button")
    root.addView(block)
    block.append(text: "Text")
    for view in [button, input, area] as [UIView] { block.addView(view) }
    func pass() -> [CGFloat] {
      compute()
      root.layoutIfNeeded()
      return [height(block), height(button), button.frame.minY, input.frame.minY, area.frame.minY, area.frame.height]
    }
    _ = pass()
    let first = pass()
    root.mason_setTextScale(2)
    _ = pass()
    let large = pass()
    root.mason_setTextScale(0)
    let back = pass()
    XCTAssertGreaterThan(large[0], first[0] * 1.5)
    for (a, b) in zip(first, back) { XCTAssertEqual(a, b, accuracy: 0.5, "\(first) \(large) \(back)") }
  }
}
