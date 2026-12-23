//
//  FlexTextElementTests.swift
//  MasonTests
//

import XCTest
import UIKit
@testable import Mason

/// Buttons, links and other text elements with `display: flex` or `grid`.
final class FlexTextElementTests: XCTestCase {
  private let mason = NSCMason.shared
  private typealias Host = UIView & MasonElement

  private func icon(_ size: Float = 20) -> MasonUIView {
    let view = mason.createView()
    view.configure { $0.size = MasonSize(.Points(size), .Points(size)) }
    return view
  }

  private func style(_ host: Host, _ display: Display = .Flex) {
    host.configure { s in
      s.display = display
      s.alignItems = .Center
      s.justifyContent = .Center
      s.gap = MasonSize(.Points(10), .Points(10))
      s.padding = MasonRect(.Points(0), .Points(0), .Points(0), .Points(0))
      s.border = "0 none"
      s.fontFamily = "Helvetica"
      s.fontSize = 16
      s.size = MasonSize(.Points(300), .Points(100))
    }
  }

  private var hosts: [(String, () -> Host)] {
    [("button", { self.mason.createButton() }),
     ("a", { self.mason.createTextView(type: .A) }),
     ("p", { self.mason.createTextView(type: .P) })]
  }

  private func layout(_ host: Host) {
    host.computeWithSize(300, 100)
  }

  private func label(in host: Host) throws -> MasonText {
    try XCTUnwrap(host.subviews.compactMap { $0 as? MasonText }.first)
  }

  func testAnIconAndLooseTextAreCentredTogetherAsInADiv() throws {
    let div = mason.createView()
    style(div)
    let divIcon = icon()
    div.append(divIcon)
    div.append(text: "Save")
    layout(div)
    let expectedText = try label(in: div).node.computedLayout

    for (name, make) in hosts {
      let host = make()
      style(host)
      let item = icon()
      host.append(item)
      host.append(text: "Save")
      layout(host)

      XCTAssertEqual(item.superview, host, name)
      XCTAssertEqual(item.node.computedLayout.x, divIcon.node.computedLayout.x, accuracy: 1, name)
      XCTAssertEqual(item.node.computedLayout.y, 40, accuracy: 0.5, name)
      let text = try label(in: host).node.computedLayout
      XCTAssertEqual(text.x, expectedText.x, accuracy: 1, name)
      XCTAssertEqual(text.width, expectedText.width, accuracy: 1, name)
      XCTAssertEqual(text.x - item.node.computedLayout.x, 30, accuracy: 0.5, name)
    }
  }

  func testDisplayCanBeSetAfterTheChildren() throws {
    for (name, make) in hosts {
      let host = make()
      let item = icon()
      host.append(item)
      host.append(text: "Save")
      style(host)
      layout(host)
      XCTAssertEqual(item.superview, host, name)
      XCTAssertEqual(try label(in: host).node.computedLayout.x - item.node.computedLayout.x, 30, accuracy: 0.5, name)
      XCTAssertEqual(host.node.getChildren().count, 2, name)

      host.style.display = .InlineBlock
      layout(host)
      XCTAssertFalse(host.node.itemizesChildren, name)
      XCTAssertEqual(host.node.children.count, 2, name)
      XCTAssertTrue(host.node.children[0] === item.node, name)
      XCTAssertTrue(host.node.children[1] is MasonTextNode, name)
      XCTAssertFalse(host.subviews.contains { $0 is MasonText }, name)
    }
  }

  func testGrid() throws {
    for (name, make) in hosts {
      let host = make()
      style(host, .Grid)
      host.configure { $0.gridTemplateColumns = "100px 1fr"; $0.justifyItems = .Start; $0.justifyContent = .Start }
      let item = icon()
      host.append(item)
      host.append(text: "Save")
      layout(host)
      XCTAssertEqual(item.node.computedLayout.x, 0, accuracy: 0.5, name)
      XCTAssertGreaterThanOrEqual(try label(in: host).node.computedLayout.x, 100, name)
    }
  }

  func testTextOnlyStaysOneTextItem() {
    for (name, make) in hosts {
      let host = make()
      style(host)
      host.append(text: "Save")
      layout(host)
      XCTAssertFalse(host.node.itemizesChildren, name)
      XCTAssertTrue(host.subviews.allSatisfy { !($0 is MasonText) }, name)
    }
  }

  func testInsertRemoveAndReplaceContent() throws {
    for (name, make) in hosts {
      let host = make()
      style(host)
      host.append(text: "Save")
      let first = icon()
      host.node.addChildAt(first.node, 0)
      let last = icon()
      host.append(last)
      layout(host)
      let text = try label(in: host).node.computedLayout
      XCTAssertLessThan(first.node.computedLayout.x, text.x, name)
      XCTAssertGreaterThan(last.node.computedLayout.x, text.x, name)

      host.node.removeChild(first.node)
      layout(host)
      XCTAssertNil(first.superview, name)
      XCTAssertEqual(host.node.getChildren().count, 2, name)

      (host as? MasonText)?.textContent = "Saved"
      (host as? Button)?.textContent = "Saved"
      layout(host)
      XCTAssertNil(last.superview, name)
      XCTAssertFalse(host.node.itemizesChildren, name)
      XCTAssertEqual(host.node.children.count, 1, name)
      XCTAssertEqual((host as? MasonText)?.textContent ?? (host as? Button)?.textContent, "Saved", name)
      XCTAssertFalse(host.subviews.contains { $0 is MasonText }, name)
    }
  }

  func testLooseTextAroundAnElement() throws {
    for (name, make) in hosts + [("div", { self.mason.createView() })] {
      let host = make()
      style(host)
      host.append(text: "A")
      let item = icon()
      host.node.addChildAt(item.node, 0)
      let before = MasonTextNode(mason: mason, data: "B")
      host.node.addChildAt(before, 0)
      layout(host)
      XCTAssertEqual(host.subviews.filter { $0 is MasonText }.count, 2, name)
      XCTAssertEqual(host.node.children.count, 3, name)

      host.node.removeChild(before)
      layout(host)
      XCTAssertEqual(host.subviews.filter { $0 is MasonText }.count, 1, name)
      XCTAssertEqual(host.node.children.count, 2, name)
      let text = try label(in: host).node.computedLayout
      XCTAssertGreaterThan(text.width, 0, name)
      XCTAssertEqual(text.x - item.node.computedLayout.x, 30, accuracy: 0.5, name)
    }
  }

  func testAccessibleNameCoversTheItems() {
    let button = mason.createButton()
    style(button)
    button.append(icon())
    let span = mason.createTextView(type: .Span)
    span.append(text: "Save")
    button.append(span)
    button.append(text: "draft")
    XCTAssertEqual(button.accessibilityLabel, "Save draft")
    XCTAssertTrue(button.isAccessibilityElement)

    let link = mason.createTextView(type: .A)
    style(link)
    link.append(icon())
    link.append(text: "Docs")
    XCTAssertEqual(link.accessibilityLabel, "Docs")
    XCTAssertTrue(link.isAccessibilityElement)
    XCTAssertTrue(link.accessibilityTraits.contains(.link))
  }

  func testLooseTextTakesTheButtonsColor() throws {
    let button = mason.createButton()
    style(button)
    button.append(icon())
    button.append(text: "Save")
    button.configure { $0.color = 0xFFFF0000 }
    layout(button)
    XCTAssertEqual(try label(in: button).style.resolvedColor, 0xFFFF0000)
  }
}
