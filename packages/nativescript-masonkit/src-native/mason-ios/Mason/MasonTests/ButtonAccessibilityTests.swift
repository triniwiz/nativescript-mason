//
//  ButtonAccessibilityTests.swift
//  MasonTests
//

import XCTest
import UIKit
@testable import Mason

final class ButtonAccessibilityTests: XCTestCase {
  func testButtonIsAnAccessibleButtonNamedByItsText() {
    let button = Button(mason: NSCMason.shared)
    button.textContent = "Sign in"

    XCTAssertTrue(button.isAccessibilityElement)
    XCTAssertTrue(button.accessibilityTraits.contains(.button))
    XCTAssertEqual(button.accessibilityLabel, "Sign in")

    button.accessibilityLabel = "Log in"
    XCTAssertEqual(button.accessibilityLabel, "Log in")
  }

  func testABoxMadeOneElementIsNamedByItsContent() {
    let mason = NSCMason.shared
    let box = MasonUIView(mason: mason)
    box.append(text: "Save ")
    let inner = MasonUIView(mason: mason)
    inner.append(text: "draft")
    box.append(inner)

    XCTAssertNil(box.accessibilityLabel)
    box.isAccessibilityElement = true
    XCTAssertEqual(box.accessibilityLabel, "Save draft")
    box.accessibilityLabel = "Keep"
    XCTAssertEqual(box.accessibilityLabel, "Keep")
  }
}
