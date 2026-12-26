//
//  GeometryTests.swift
//  MasonTests
//
//  Mirrors `GeometryInstrumentedTest.kt`; keep the two in step.
//

import XCTest
import UIKit
@testable import Mason

final class GeometryTests: XCTestCase {
  private var window: UIWindow!
  private let scale = Float(NSCMason.scale)

  override func setUp() {
    window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 800))
    window.isHidden = false
  }

  override func tearDown() {
    window.isHidden = true
    window = nil
  }

  private func box(_ height: Float, in parent: MasonUIView) -> MasonUIView {
    let view = NSCMason.shared.createView()
    view.style.size = MasonSize(.Percent(1), .Points(height * scale))
    parent.addView(view)
    return view
  }

  private func show(_ root: MasonUIView) {
    root.frame = CGRect(x: 0, y: 0, width: 390, height: 700)
    window.addSubview(root)
    root.computeWithSize(390 * scale, 700 * scale)
    window.layoutIfNeeded()
  }

  func testBoxesAreMeasuredInTheWindowAndFromAnAncestor() {
    let root = NSCMason.shared.createView()
    let outer = box(200, in: root)
    outer.style.border = "2 solid black"
    outer.style.overflowY = .Scroll
    let before = box(150, in: outer)
    let item = box(300, in: outer)
    show(root)
    let inner = CGFloat(outer.node.computedLayout.width / scale) - 4
    XCTAssertEqual(MasonGeometry.clientRects(item), [CGRect(x: 2, y: 152, width: inner, height: 300)])
    outer.mason_scrollTo(.nan, 60, false)
    XCTAssertEqual(MasonGeometry.clientRects(item).first?.minY, 92)
    XCTAssertEqual(Array(MasonGeometry.offsetBox(item, from: outer)[0..<4]), [0, 150, inner, 300])
    XCTAssertEqual(Array(MasonGeometry.offsetBox(item, from: nil)[0..<2]), [2, 152])
    XCTAssertEqual(Array(MasonGeometry.offsetBox(outer, from: nil)[4..<8]), [2, 2, 2, 2])
    before.style.size = MasonSize(.Percent(1), .Points(170 * scale))
    XCTAssertEqual(MasonGeometry.offsetBox(item, from: outer)[1], 170)
    item.transform = CGAffineTransform(rotationAngle: .pi / 2)
    XCTAssertEqual(MasonGeometry.clientRects(item).first?.width ?? 0, 300, accuracy: 0.01)
    XCTAssertEqual(MasonGeometry.offsetBox(item, from: outer)[2], inner)
    outer.style.display = .None
    XCTAssertTrue(MasonGeometry.clientRects(item).isEmpty)
  }

  func testABoxWithoutASizeIsHitThroughWhatOverflowsIt() {
    let root = NSCMason.shared.createView()
    let empty = box(0, in: root)
    let under = box(50, in: root)
    let item = box(20, in: empty)
    empty.style.position = .Relative
    empty.style.zIndex = 1
    show(root)
    XCTAssertTrue(root.elementFromPoint(5, 10) === item)
    XCTAssertTrue(root.elementFromPoint(5, 30) === under)
  }

  func testAnInlineElementHasABoxForEachLine() {
    let root = NSCMason.shared.createView()
    let text = NSCMason.shared.createTextView(type: .P)
    text.style.size = MasonSize(.Points(150 * scale), .Auto)
    text.append(text: "Some words ")
    let inside = NSCMason.shared.createTextView(type: .Span)
    inside.append(text: "a part that is long enough to wrap onto more lines")
    text.addView(inside)
    root.addView(text)
    show(root)
    let rects = MasonGeometry.clientRects(inside)
    XCTAssertGreaterThan(rects.count, 1)
    XCTAssertGreaterThan(rects[0].minX, 20)
    XCTAssertEqual(rects[1].minX, 0, accuracy: 0.5)
    XCTAssertGreaterThanOrEqual(rects[1].minY, rects[0].minY + 10)
    let all = MasonGeometry.offsetBox(inside, from: root)
    XCTAssertEqual(all[1] + all[3], rects.map(\.maxY).max()!, accuracy: 0.5)
  }
}
