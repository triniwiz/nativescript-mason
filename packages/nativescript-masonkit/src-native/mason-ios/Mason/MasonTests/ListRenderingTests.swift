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
    list.list.layoutIfNeeded()

    // Rows sit inside the list's UA start padding (40).
    XCTAssertEqual(list.list.frame.minX, 40, accuracy: 0.5)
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
    list.list.layoutIfNeeded()

    XCTAssertEqual(div.frame.width, 350, accuracy: 1)
    XCTAssertGreaterThan(div.frame.height, 10)
  }
}
