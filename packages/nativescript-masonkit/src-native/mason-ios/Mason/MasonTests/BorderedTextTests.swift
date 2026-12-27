//
//  BorderedTextTests.swift
//  MasonTests
//
//  Text starts inside its box's border and padding: the same text in a plain box, moved by both.
//

import XCTest
@testable import Mason

final class BorderedTextTests: XCTestCase {

  private let mason = NSCMason.shared
  private var kept: [UIView] = []
  private let scale = CGFloat(NSCMason.scale)

  private static let long = "The quick brown fox jumps over the lazy dog while the cat watches from the window"

  /// The pixels `text` inks in a <p> with a `content` wide content box, from the box's top left.
  private func ink(_ text: String, content: CGFloat = 200, height: CGFloat? = nil, border: UIEdgeInsets = .zero,
                   padding: UIEdgeInsets = .zero, _ configure: (MasonText) -> Void = { _ in }) throws -> CGRect {
    let root = mason.createView()
    let p = mason.createTextView(type: .P)
    kept += [root, p]
    root.addView(p)
    p.style.fontSize = 16
    p.style.boxSizing = .BorderBox
    p.mason_addChildAt(node: mason.createTextNode(text), 0)
    func shorthand(_ insets: UIEdgeInsets) -> String { "\(insets.top)px \(insets.right)px \(insets.bottom)px \(insets.left)px" }
    if border != .zero {
      p.style.border = "1px solid red"
      let px = { (value: CGFloat) in MasonLengthPercentage.Points(Float(value * self.scale)) }
      p.style.borderWidth = MasonRect(px(border.top), px(border.right), px(border.bottom), px(border.left))
    }
    if padding != .zero { XCTAssertTrue(p.style.applyStyle(StyleWrite.Property.PADDING, shorthand(padding))) }
    XCTAssertTrue(p.style.applyStyle(StyleWrite.Property.MARGIN, "0px"))
    let width = content + border.left + border.right + padding.left + padding.right
    p.style.size = MasonSize(.Points(Float(width * scale)), height.map { .Points(Float($0 * scale)) } ?? .Auto)
    configure(p)
    root.computeWithSize(Float(400 * scale), Float(400 * scale))
    root.layoutIfNeeded()
    let layout = p.node.computedLayout
    XCTAssertEqual(CGFloat(layout.border.left), border.left * scale)
    XCTAssertEqual(CGFloat(layout.padding.top), padding.top * scale)

    let format = UIGraphicsImageRendererFormat()
    format.scale = scale
    format.preferredRange = .standard
    let image = UIGraphicsImageRenderer(bounds: p.bounds, format: format).image {
      p.engine.drawText(context: $0.cgContext, rect: p.bounds)
      // Left where it was found: a mark in the corner still lands in the corner.
      $0.cgContext.setFillColor(UIColor.red.cgColor)
      $0.cgContext.fill(CGRect(x: 0, y: 0, width: 1, height: 1))
    }
    let cg = try XCTUnwrap(image.cgImage)
    let data = try XCTUnwrap(cg.dataProvider?.data)
    let bytes = try XCTUnwrap(CFDataGetBytePtr(data))
    let mark = Int(scale)
    XCTAssertGreaterThan(bytes[3], 200, "the context's clip was not restored")
    var box = CGRect.null
    for y in 0..<cg.height {
      for x in 0..<cg.width where !(x < mark && y < mark) && bytes[y * cg.bytesPerRow + x * 4 + 3] > 40 {
        box = box.union(CGRect(x: x, y: y, width: 1, height: 1))
      }
    }
    XCTAssertFalse(box.isNull, "nothing was drawn")
    return box
  }

  private func assertMoved(_ ink: CGRect, from plain: CGRect, x: CGFloat, y: CGFloat, line: UInt = #line) {
    XCTAssertEqual(ink.minX, plain.minX + x * scale, accuracy: 1, line: line)
    XCTAssertEqual(ink.minY, plain.minY + y * scale, accuracy: 1, line: line)
    XCTAssertEqual(ink.width, plain.width, accuracy: 1, line: line)
    XCTAssertEqual(ink.height, plain.height, accuracy: 1, line: line)
  }

  private let even = UIEdgeInsets(top: 3, left: 3, bottom: 3, right: 3)
  private let uneven = UIEdgeInsets(top: 2, left: 8, bottom: 6, right: 4)
  private let padding = UIEdgeInsets(top: 5, left: 10, bottom: 7, right: 12)

  func test_lineAsTallAsItsContentBox_isCentredInABorderedBox() throws {
    let tall: (MasonText) -> Void = { $0.style.setLineHeight(4, true) }
    let plain = try ink("AB", height: 64, tall)
    assertMoved(try ink("AB", height: 70, border: even, tall), from: plain, x: 3, y: 3)
    assertMoved(try ink("AB", height: 82, border: even, padding: padding, tall), from: plain, x: 13, y: 8)
  }

  func test_singleLine_startsInsideUnevenBorders() throws {
    let plain = try ink("AB")
    assertMoved(try ink("AB", border: uneven), from: plain, x: 8, y: 2)
    assertMoved(try ink("AB", border: uneven, padding: padding), from: plain, x: 18, y: 7)
    assertMoved(try ink("AB", padding: padding), from: plain, x: 10, y: 5)
  }

  func test_wrappedLines_startInsideTheBorder() throws {
    let plain = try ink(BorderedTextTests.long)
    XCTAssertGreaterThan(plain.height, 40 * scale)
    assertMoved(try ink(BorderedTextTests.long, border: uneven), from: plain, x: 8, y: 2)
    assertMoved(try ink(BorderedTextTests.long, border: uneven, padding: padding), from: plain, x: 18, y: 7)
  }

  func test_centredText_isCentredBetweenUnevenBorders() throws {
    let centred: (MasonText) -> Void = { $0.style.textAlign = .Center }
    let plain = try ink("AB", centred)
    assertMoved(try ink("AB", border: uneven, centred), from: plain, x: 8, y: 2)
  }
}
