//
//  TableTests.swift
//  MasonTests
//
//  Mirrors `TableInstrumentedTest.kt`; keep the two in step.
//

import XCTest
import UIKit
@testable import Mason

final class TableTests: XCTestCase {
  private var window: UIWindow!

  private func show(_ html: String) -> MasonUIView {
    let root = NSCMason.shared.createView()
    root.innerHTML = html
    window = UIWindow(frame: CGRect(x: 0, y: 0, width: 400, height: 800))
    window.addSubview(root)
    root.computeWithSize(300 * NSCMason.scale, 300 * NSCMason.scale)
    return root
  }

  func testMarkupMakesATable() throws {
    let root = show("""
      <table>
        <tr> <th style="width: 50px; height: 24px">a <td style="width: 30px; height: 24px">b <td rowspan="0">c
        <tr> <td colspan="2" style="height: 30px"> </td> </tr>
      </table>
      <p>after</p>
      """)
    let table = try XCTUnwrap(root.node.getChildren().first { $0.view is MasonUIView && !$0.isAnonymous })
    let rows = table.getChildren()
    XCTAssertEqual(rows.count, 2)
    let first = rows[0].getChildren().compactMap(\.view)
    let second = rows[1].getChildren().compactMap(\.view)
    XCTAssertEqual([first.count, second.count], [3, 1])
    guard first.count == 3, second.count == 1 else { return }
    // Sizes include the padding; 2px between the cells and around them.
    XCTAssertEqual(first[0].frame.size, CGSize(width: 50, height: 24))
    XCTAssertEqual(first[1].frame.minX - first[0].frame.maxX, 2, accuracy: 0.01)
    XCTAssertEqual(second[0].frame.width, 82, accuracy: 0.01)
    XCTAssertEqual(first[2].frame.height, 24 + 2 + 30, accuracy: 0.01)
    XCTAssertEqual(try XCTUnwrap(table.view).frame.height, 60, accuracy: 0.01)
  }

  func testARowPaintsBehindItsCellsOnly() throws {
    let root = show("""
      <table><tr style="background-color: red"><td style="width: 20px; height: 20px"></td><td style="width: 20px; height: 20px"></td></tr></table>
      """)
    let row = root.node.getChildren()[0].getChildren()[0]
    XCTAssertEqual(row.style.tableBackdrop(), [CGRect(x: 0, y: 0, width: 20, height: 20), CGRect(x: 22, y: 0, width: 20, height: 20)])
    XCTAssertNil(root.style.tableBackdrop())
  }

  func testARowIsNeverHit() {
    let size = "style=\"width: 20px; height: 20px\""
    let root = show("""
      <table><tr><td rowspan="2" \(size)></td><td \(size)></td></tr><tr style="background-color: red"><td \(size)></td></tr></table>
      """)
    let table = root.node.getChildren()[0]
    let rows = table.getChildren()
    // The second row's box covers the lower half of the spanning cell.
    for (x, expected) in [(12, rows[0].getChildren()[0]), (34, rows[1].getChildren()[0]), (23, table)] {
      XCTAssertTrue(MasonElementHelpers.elementFromPoint(root, x: CGFloat(x), y: 35) === expected.view, "at \(x)")
      XCTAssertTrue(root.hitTest(CGPoint(x: x, y: 35), with: nil) === expected.view, "tapped at \(x)")
    }
  }

  func testMixedTextInAShrunkBoxStaysOnOneLine() {
    let root = show("""
      <div style="display: flex"><div>text <b>bold</b> and <i>more</i></div></div><div style="display: flex"><div>text</div></div>
      """)
    let boxes = root.node.getChildren().compactMap { $0.getChildren()[0].view }
    XCTAssertEqual(boxes[0].frame.height, boxes[1].frame.height, accuracy: 0.5)
  }

  func testCellsAndItemsLineUpOnTheirFirstBaseline() {
    let big = "font-size: 40px"
    let root = show("""
      <div style="display: flex; align-items: baseline"><div>in</div><div style="\(big)">big<br>more</div></div><div style="display: table"><div style="display: table-row"><div style="display: table-cell">in</div><div style="display: table-cell; \(big)">big<br>more</div></div></div>
      """)
    let boxes = root.node.getChildren()
    let flexTop = boxes[0].getChildren()[0].view!.frame.minY
    // The big text's first line leaves about this much above the small one's.
    XCTAssertEqual(flexTop, 24, accuracy: 3)
    let cell = boxes[1].getChildren()[0].getChildren()[0]
    XCTAssertEqual(cell.view!.frame.height, boxes[1].view!.frame.height, accuracy: 0.5)
    XCTAssertEqual(cell.view!.subviews[0].frame.minY, flexTop, accuracy: 1)
  }

  func testALineGrowsForTallerTextOnIt() {
    func height(_ html: String) -> CGFloat {
      show("<div style=\"width: 120px\">\(html)</div>").node.getChildren()[0].view!.frame.height
    }
    let small = height("text")
    let big = height("<span style=\"font-size: 28px\">text</span>")
    XCTAssertGreaterThan(big, small + 10)
    XCTAssertEqual(height("text <span style=\"font-size: 28px\">big</span>"), big, accuracy: 1)
    XCTAssertEqual(height("text <span style=\"font-size: 28px\">big</span><br>more text"), big + small, accuracy: 1.5)
    XCTAssertEqual(height("text <span style=\"line-height: 40px\">tall</span><br>more"), 40 + small, accuracy: 1.5)
  }
}
