//
//  PositioningTests.swift
//  MasonTests
//
//  position: sticky and fixed placement, reparenting and removal.
//

import XCTest
import UIKit
@testable import Mason

final class PositioningTests: XCTestCase {
  private let mason = NSCMason.shared

  private func px(_ points: Float) -> Float { points * NSCMason.scale }

  // MARK: - Sticky

  func testStickyDirectChildOfScrollerStaysPutAtZeroOffset() {
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    let outer = UIView(frame: CGRect(x: 0, y: 120, width: 390, height: 600))
    window.addSubview(outer)

    let scroll = MasonUIView(mason: mason)
    scroll.isScrollContainer = true
    scroll.configure { $0.overflow = MasonPoint(.Visible, .Auto) }
    scroll.frame = CGRect(x: 0, y: 50, width: 390, height: 500)
    scroll.contentSize = CGSize(width: 390, height: 2000)
    outer.addSubview(scroll)

    let sticky = MasonUIView(mason: mason)
    sticky.configure {
      $0.position = .Sticky
      $0.inset = MasonRect(.Zero, .Auto, .Auto, .Auto)
    }
    scroll.addSubview(sticky)

    var frame = CGRect(x: 0, y: 0, width: 390, height: 48)
    MasonPositioning.captureSticky(node: sticky.node, view: sticky, frame: &frame)
    XCTAssertEqual(frame.origin.y, 0, accuracy: 0.5)

    // Held at the top through the whole scrollable area, not just the first viewport.
    scroll.contentOffset = CGPoint(x: 0, y: 1200)
    let registered = NSHashTable<UIView>.weakObjects()
    registered.add(sticky)
    MasonPositioning.recomputeSticky(scrollHost: scroll, descendants: registered)
    XCTAssertEqual(sticky.frame.origin.y, 1200, accuracy: 0.5)
  }
}
