//
//  HeadingAccessibilityTests.swift
//  MasonTests
//

import XCTest
import UIKit
@testable import Mason

final class HeadingAccessibilityTests: XCTestCase {
  func testHeadingsHaveTheHeaderTrait() {
    for type in [MasonTextType.H1, .H2, .H3, .H4, .H5, .H6] {
      let heading = MasonText(mason: NSCMason.shared, type: type)
      heading.textContent = "Orders"

      XCTAssertTrue(heading.isAccessibilityElement, "\(type)")
      XCTAssertTrue(heading.accessibilityTraits.contains(.header), "\(type)")
      XCTAssertEqual(heading.accessibilityLabel, "Orders", "\(type)")
    }
  }

  func testOtherTextIsNotAHeader() {
    for type in [MasonTextType.None, .P, .Span, .Strong, .A] {
      let text = MasonText(mason: NSCMason.shared, type: type)
      text.textContent = "Orders"

      XCTAssertFalse(text.accessibilityTraits.contains(.header), "\(type)")
    }
  }

  func testALinkInAHeadingIsALinkAndAHeader() throws {
    let mason = NSCMason.shared
    let heading = MasonText(mason: mason, type: .H2)
    heading.append(text: "See ")
    let link = MasonText(mason: mason, type: .A)
    link.append(text: "orders")
    heading.append(link)

    let host = UIView(frame: CGRect(x: 0, y: 0, width: 300, height: 100))
    host.addSubview(heading)
    heading.computeWithSize(300, 100)
    heading.frame = host.bounds
    _ = UIGraphicsImageRenderer(bounds: host.bounds).image { heading.layer.render(in: $0.cgContext) }

    let pieces = try XCTUnwrap(heading.accessibilityElements as? [UIAccessibilityElement])
    XCTAssertEqual(pieces.map { $0.accessibilityLabel }, ["See ", "orders"])
    XCTAssertTrue(pieces.allSatisfy { $0.accessibilityTraits.contains(.header) })
    XCTAssertFalse(pieces[0].accessibilityTraits.contains(.link))
    XCTAssertTrue(pieces[1].accessibilityTraits.contains(.link))
  }
}
