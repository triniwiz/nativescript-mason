//
//  DirectionTests.swift
//  MasonTests
//
//  Mirrors `DirectionInstrumentedTest.kt`; keep the two in step.
//

import XCTest
import UIKit
@testable import Mason

final class DirectionTests: XCTestCase {
  private var window: UIWindow!

  private func show(_ html: String) -> MasonUIView {
    let root = NSCMason.shared.createView()
    root.innerHTML = html
    window = UIWindow(frame: CGRect(x: 0, y: 0, width: 300, height: 800))
    window.backgroundColor = .white
    window.addSubview(root)
    window.isHidden = false
    root.computeWithSize(300 * NSCMason.scale, 300 * NSCMason.scale)
    root.layoutIfNeeded()
    return root
  }

  /// The first and last column of dark pixels across the lines `y`, in points.
  private func ink(_ root: MasonUIView, _ y: ClosedRange<Int>) -> (left: CGFloat, right: CGFloat)? {
    let width = 300
    let height = y.count
    var pixels = [UInt8](repeating: 255, count: width * height * 4)
    let context = CGContext(data: &pixels, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.translateBy(x: 0, y: CGFloat(height + y.lowerBound))
    context.scaleBy(x: 1, y: -1)
    root.layer.render(in: context)
    var columns: [Int] = []
    for x in 0..<width where (0..<height).contains(where: { pixels[($0 * width + x) * 4] < 128 }) { columns.append(x) }
    guard let first = columns.first, let last = columns.last else { return nil }
    return (CGFloat(first), CGFloat(last))
  }

  func testLooseTextStartsAtTheInheritedSide() throws {
    let root = show("""
      <div style="direction: rtl"><div style="height: 20px">text</div><div style="height: 20px; text-align: end">text</div>
      <div style="height: 20px; direction: ltr">text</div></div>
      """)
    XCTAssertGreaterThan(try XCTUnwrap(ink(root, 0...19)).right, 295)
    XCTAssertLessThan(try XCTUnwrap(ink(root, 20...39)).left, 5)
    XCTAssertLessThan(try XCTUnwrap(ink(root, 40...59)).left, 5)
  }

  func testUnwrappedTextStartsAtTheRightAndSticksOutLeft() throws {
    let text = "a long line that does not fit in it"
    let root = show("""
      <div style="padding-left: 100px"><p style="margin: 0; height: 20px; width: 100px; white-space: nowrap; direction: rtl">\(text)</p>
      <p style="margin: 0; height: 20px; width: 100px; white-space: nowrap; overflow: hidden; direction: rtl">\(text)</p>
      <p style="margin: 0; height: 20px; width: 100px; white-space: nowrap">\(text)</p></div>
      """)
    let out = try XCTUnwrap(ink(root, 0...19))
    XCTAssertLessThan(out.left, 60)
    XCTAssertEqual(out.right, 198, accuracy: 3)
    let cut = try XCTUnwrap(ink(root, 20...39))
    XCTAssertEqual(cut.left, 100, accuracy: 3)
    XCTAssertEqual(cut.right, 198, accuracy: 3)
    XCTAssertGreaterThan(try XCTUnwrap(ink(root, 40...59)).right, 240)
  }

  func testLooseTextEndsInItsBlocksEllipsis() throws {
    let root = show("""
      <div style="height: 20px; width: 100px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">WWWWWWWWWWWWWWWWWWWWWW</div>
      <div style="height: 20px; width: 100px; white-space: nowrap; overflow: hidden">WWWWWWWWWWWWWWWWWWWWWW</div>
      """)
    // The dots sit on the baseline, so the top of the last columns is empty.
    XCTAssertLessThan(try XCTUnwrap(ink(root, 5...11)).right, 90)
    XCTAssertGreaterThan(try XCTUnwrap(ink(root, 25...31)).right, 95)
  }

  func testJustifiedLinesFillTheirBox() throws {
    let root = show("""
      <p style="margin: 0; width: 200px; line-height: 20px; direction: rtl; text-align: justify">justified text goes over more than one line and ends short</p>
      """)
    let first = try XCTUnwrap(ink(root, 0...19))
    XCTAssertLessThan(first.left, 4)
    XCTAssertGreaterThan(first.right, 195)
  }

  func testMarkersSitOnTheRight() throws {
    let root = show("""
      <div style="direction: rtl"><ul style="margin: 0; padding: 0 40px 0 0"><li style="height: 20px; color: transparent"> </li><li style="height: 20px">item</li></ul></div>
      """)
    let marker = try XCTUnwrap(ink(root, 20...39))
    XCTAssertGreaterThan(marker.right, 262)
    XCTAssertLessThan(marker.right, 285)
  }

  func testFieldsFollowTheInheritedDirection() throws {
    let root = NSCMason.shared.createView()
    let input = NSCMason.shared.createInput(.Text)
    let area = NSCMason.shared.createTextArea()
    root.append(input)
    root.append(area)
    XCTAssertEqual(input.textInput.textAlignment, .left)
    root.style.direction = .RTL
    XCTAssertEqual(input.textInput.textAlignment, .right)
    XCTAssertEqual(input.textInput.writingDirection, .rightToLeft)
    XCTAssertEqual(area.textAlignment, .right)
    XCTAssertEqual(area.writingDirection, .rightToLeft)
    area.text = "abc."
    let paragraph = area.textStorage.attribute(.paragraphStyle, at: 0, effectiveRange: nil) as? NSParagraphStyle
    XCTAssertEqual(paragraph?.baseWritingDirection, .rightToLeft)
  }

  func testAScrollerStartsAtItsRight() throws {
    let root = show("""
      <div style="direction: rtl; width: 200px; height: 40px; overflow: auto"><div style="width: 500px; height: 20px"></div></div>
      """)
    let content = try XCTUnwrap(root.node.getChildren().first?.getChildren().first?.view)
    XCTAssertEqual(content.convert(content.bounds, to: root).maxX, 200, accuracy: 0.5)
  }
}
