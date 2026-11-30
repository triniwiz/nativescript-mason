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
}
