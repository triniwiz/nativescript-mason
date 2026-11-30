//
//  OverflowHitTestTests.swift
//  MasonTests
//
//  Hit testing children that overflow a smaller (even 0x0) overflow: visible box.
//

import XCTest
import UIKit
@testable import Mason

final class OverflowHitTestTests: XCTestCase {
  private let mason = NSCMason.shared

  private func px(_ points: Float) -> Float { points * NSCMason.scale }

  /// A 0x0 portal wrapper holding a 300x240 dialog at (45, 200).
  private func portalTree() -> (root: MasonUIView, portal: MasonUIView, dialog: MasonUIView) {
    let root = MasonUIView(mason: mason)
    root.setSize(px(390), px(844))
    let portal = MasonUIView(mason: mason)
    portal.configure {
      $0.position = .Absolute
      $0.overflow = MasonPoint(.Visible, .Visible)
    }
    portal.setSize(0, 0)
    let dialog = MasonUIView(mason: mason)
    dialog.configure {
      $0.position = .Absolute
      $0.inset = MasonRect(.Points(px(200)), .Auto, .Auto, .Points(px(45)))
    }
    dialog.setSize(px(300), px(240))
    portal.addView(dialog)
    root.addView(portal)
    root.computeWithSize(-2, -2)
    return (root, portal, dialog)
  }

  func testElementFromPointReachesChildOfZeroSizedVisibleContainer() {
    let (root, portal, dialog) = portalTree()
    XCTAssertEqual(portal.bounds.width, 0)
    XCTAssertTrue(MasonElementHelpers.elementFromPoint(root, x: 150, y: 300) === dialog)
  }

  func testUIKitHitTestReachesChildOfZeroSizedVisibleContainer() {
    let (root, _, dialog) = portalTree()
    XCTAssertTrue(root.hitTest(CGPoint(x: 150, y: 300), with: nil) === dialog)
    XCTAssertTrue(root.hitTest(CGPoint(x: 10, y: 10), with: nil) === root)
  }

  func testHiddenOverflowContainerStillClipsHits() {
    let (root, portal, _) = portalTree()
    portal.configure { $0.overflow = MasonPoint(.Hidden, .Hidden) }
    root.computeWithSize(-2, -2)
    XCTAssertTrue(root.hitTest(CGPoint(x: 150, y: 300), with: nil) === root)
    XCTAssertTrue(MasonElementHelpers.elementFromPoint(root, x: 150, y: 300) === root)
  }
}
