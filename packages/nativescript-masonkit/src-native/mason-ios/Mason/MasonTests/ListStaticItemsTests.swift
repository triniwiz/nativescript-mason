//
//  ListStaticItemsTests.swift
//  MasonTests
//
//  Static (non-template) children of the data-bound list: insert, remove, cell reuse.
//

import XCTest
import UIKit
@testable import Mason

final class ListStaticItemsTests: XCTestCase {
  private let mason = NSCMason.shared

  private func order(_ list: MasonList) -> [UIView] {
    list.staticItems.keys.sorted().compactMap { list.staticItems[$0] }
  }

  func testInsertsAnyElementInChildOrder() {
    let list = mason.createListView()
    let a = mason.createListItem()
    let b = MasonUIView(mason: mason)
    let c = mason.createListItem()

    list.insertStaticView(a, at: 0)
    list.insertStaticView(c, at: 1)
    list.insertStaticView(b, at: 1)

    XCTAssertEqual(order(list), [a, b, c])
    XCTAssertEqual(list.count, 3)
  }

  func testAppendsPastTheLastChild() {
    let list = mason.createListView()
    let a = mason.createListItem()
    let b = mason.createListItem()
    list.insertStaticView(a, at: -1)
    list.insertStaticView(b, at: 5)
    XCTAssertEqual(order(list), [a, b])
  }

  func testRemoveClosesTheGap() {
    let list = mason.createListView()
    let items = (0..<3).map { _ in mason.createListItem() }
    for (i, item) in items.enumerated() { list.insertStaticView(item, at: i) }

    list.removeStaticView(items[1])

    XCTAssertEqual(order(list), [items[0], items[2]])
    XCTAssertEqual(Array(list.staticItems.keys).sorted(), [0, 1])
    XCTAssertEqual(list.count, 2)

    list.removeStaticView(items[1])
    XCTAssertEqual(list.count, 2)
  }

  func testListItemDisplayReadsAsItsInnerDisplay() {
    let li = mason.createListItem()
    XCTAssertEqual(li.style.display, .Block)
  }

  func testCellReuseKeepsAStaticItemsChildren() {
    let li = mason.createListItem()
    li.addView(MasonUIView(mason: mason))
    XCTAssertEqual(li.node.children.count, 1)

    let cell = MasonList.MasonListCell.initWithEmptyBackground()
    cell.setView(li)
    cell.holdsStatic = true
    cell.prepareForReuse()

    XCTAssertEqual(li.node.children.count, 1)
    XCTAssertNil(li.superview)
    XCTAssertNil(cell.view)
  }

  func testCellReuseKeepsATemplateRowsChildren() {
    let li = mason.createListItem()
    li.addView(MasonUIView(mason: mason))

    let cell = MasonList.MasonListCell.initWithEmptyBackground()
    cell.setView(li)
    cell.prepareForReuse()

    XCTAssertEqual(li.node.children.count, 1)
    XCTAssertTrue(cell.view === li)
  }

  func testReuseLeavesAStaticItemShownByAnotherCell() {
    let li = mason.createListItem()
    let first = MasonList.MasonListCell.initWithEmptyBackground()
    first.setView(li)
    first.holdsStatic = true
    let second = MasonList.MasonListCell.initWithEmptyBackground()
    second.setView(li)
    second.holdsStatic = true

    first.prepareForReuse()
    XCTAssertTrue(li.superview === second.contentView)
  }
}
