//
//  ListRenderingTests.swift
//  MasonTests
//
//  Rows of the data-bound list laid out in a real window.
//

import XCTest
import UIKit
@testable import Mason

final class ListRenderingTests: XCTestCase {
  private let mason = NSCMason.shared

  func testStaticItemWithTextFillsTheRow() {
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    let list = mason.createListView()
    list.frame = window.bounds
    window.addSubview(list)
    window.isHidden = false

    let li = mason.createListItem()
    let text = mason.createTextView()
    text.textContent = "One"
    li.mason_addChildAt(element: text, 0)
    list.insertStaticView(li, at: 0)
    list.layoutIfNeeded()
    list.list?.layoutIfNeeded()

    // Rows sit inside the list's UA start padding (40).
    XCTAssertEqual(list.list?.frame.minX ?? -1, 40, accuracy: 0.5)
    XCTAssertEqual(li.frame.width, 350, accuracy: 1)
    XCTAssertGreaterThan(li.frame.height, 10)
    // The text is drawn by the item's run container, which sits after the marker.
    let run = li.subviews.first { $0 is MasonText }
    XCTAssertNotNil(run)
    XCTAssertGreaterThan(run?.frame.width ?? 0, 20)
    XCTAssertLessThanOrEqual((run?.frame.maxX ?? 0) + CGFloat(li.markerWidth), 350.5)
  }

  func testStaticNonItemChildFillsTheRow() {
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    let list = mason.createListView()
    list.frame = window.bounds
    window.addSubview(list)
    window.isHidden = false

    let div = MasonUIView(mason: mason)
    let text = mason.createTextView()
    text.textContent = "Plain div"
    div.mason_addChildAt(element: text, 0)
    list.insertStaticView(div, at: 0)
    list.layoutIfNeeded()
    list.list?.layoutIfNeeded()

    XCTAssertEqual(div.frame.width, 350, accuracy: 1)
    XCTAssertGreaterThan(div.frame.height, 10)
  }

  func testCollectionViewIsMadeInTheWindow() {
    let list = mason.createListView()
    list.insertStaticView(MasonUIView(mason: mason), at: 0)
    XCTAssertNil(list.list, "a scroll view made before launch ends never gets its touch dispatcher")

    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    list.frame = window.bounds
    window.addSubview(list)
    window.isHidden = false
    list.layoutIfNeeded()

    let collection = try! XCTUnwrap(list.list)
    collection.layoutIfNeeded()
    // The cell class registered at init time serves the static row.
    XCTAssertEqual(collection.numberOfItems(inSection: 0), 1)
    XCTAssertEqual(collection.visibleCells.count, 1)
  }

  func testRowLaidOutAgainReportsItsNewSize() {
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    let list = mason.createListView()
    list.frame = window.bounds
    window.addSubview(list)
    window.isHidden = false
    list.layoutIfNeeded()
    let collection = try! XCTUnwrap(list.list)

    let scale = NSCMason.scale
    let row = MasonUIView(mason: mason)
    row.style.size = MasonSize(.Auto, .Points(50 * scale))
    let cell = MasonList.MasonListCell.initWithEmptyBackground()
    cell.setView(row)
    collection.addSubview(cell)
    cell.index = IndexPath(item: 0, section: 0)

    XCTAssertTrue(list.layoutCell(cell, at: 0))
    let attrs = UICollectionViewLayoutAttributes(forCellWith: IndexPath(item: 0, section: 0))
    XCTAssertEqual(cell.preferredLayoutAttributesFitting(attrs).size.height, 50, accuracy: 0.5)

    // The same row bound again with taller content.
    row.style.size = MasonSize(.Auto, .Points(80 * scale))
    XCTAssertTrue(list.layoutCell(cell, at: 0))
    XCTAssertEqual(cell.preferredLayoutAttributesFitting(attrs).size.height, 80, accuracy: 0.5)
    XCTAssertEqual(list.sizeCache[0]?.height ?? 0, 80, accuracy: 0.5)
  }
}
