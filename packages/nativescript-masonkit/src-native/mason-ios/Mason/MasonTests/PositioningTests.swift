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

  /// A sticky direct child of a 500pt scroller (2000pt of content) with `top` set by `configure`.
  private func stickyTop(at offset: CGFloat, _ configure: (MasonStyle) -> Void) -> CGFloat {
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    let scroll = MasonUIView(mason: mason)
    scroll.isScrollContainer = true
    scroll.configure { $0.overflow = MasonPoint(.Visible, .Auto) }
    scroll.frame = CGRect(x: 0, y: 0, width: 390, height: 500)
    scroll.contentSize = CGSize(width: 390, height: 2000)
    window.addSubview(scroll)

    let sticky = MasonUIView(mason: mason)
    sticky.configure {
      $0.position = .Sticky
      $0.inset = MasonRect(.Auto, .Auto, .Auto, .Auto)
    }
    configure(sticky.node.style)
    scroll.addSubview(sticky)

    var frame = CGRect(x: 0, y: 0, width: 390, height: 48)
    MasonPositioning.captureSticky(node: sticky.node, view: sticky, frame: &frame)
    scroll.contentOffset = CGPoint(x: 0, y: offset)
    let registered = NSHashTable<UIView>.weakObjects()
    registered.add(sticky)
    MasonPositioning.recomputeSticky(scrollHost: scroll, descendants: registered)
    return sticky.frame.origin.y
  }

  func testStickyInsetResolvesLengthsPercentagesAndCalc() {
    // Lengths are device pixels in the buffer.
    XCTAssertEqual(stickyTop(at: 1200) { $0.inset = MasonRect(.Points(self.px(10)), .Auto, .Auto, .Auto) }, 1210, accuracy: 0.5)
    // A percentage is a fraction of the containing block, here the 2000pt scroll area.
    XCTAssertEqual(stickyTop(at: 1200) { $0.inset = MasonRect(.Percent(0.1), .Auto, .Auto, .Auto) }, 1400, accuracy: 0.5)
    // calc(10% + 4px): the percentage in the value slot, the length in its CALC_LENGTH.
    XCTAssertEqual(stickyTop(at: 1200) {
      $0.setInt8(StyleKeys.INSET_TOP_TYPE, StyleKeys.CALC_TYPE)
      $0.setFloat(StyleKeys.INSET_TOP_VALUE, 0.1)
      $0.setFloat(StyleKeys.INSET_TOP_CALC_LENGTH, self.px(4))
    }, 1404, accuracy: 0.5)
  }

  func testMathFunctionsMixPercentagesAndLengths() {
    XCTAssertEqual(stickyTop(at: 1200) { $0.applyStyle(StyleWrite.Property.TOP, "min(10%, 30px)") }, 1230, accuracy: 0.5)
    XCTAssertEqual(stickyTop(at: 1200) { $0.applyStyle(StyleWrite.Property.TOP, "max(10%, 30px)") }, 1400, accuracy: 0.5)

    let root = MasonUIView(mason: mason)
    let box = MasonUIView(mason: mason)
    box.style.applyStyle(StyleWrite.Property.WIDTH, "min(100% - 32px, 600px)")
    box.style.applyStyle(StyleWrite.Property.PADDING, "0 clamp(1rem, 5%, 40px)")
    let inner = MasonUIView(mason: mason)
    box.addView(inner)
    root.addView(box)
    for (width, expected, padding) in [(400, 368, 20), (1000, 600, 40), (200, 168, 16)] as [(Float, CGFloat, CGFloat)] {
      root.setSize(px(width), px(100))
      root.computeWithSize(-2, -2)
      XCTAssertEqual(box.frame.width, expected, accuracy: 0.5)
      XCTAssertEqual(inner.frame.minX, padding, accuracy: 0.5)
    }

    let grid = MasonUIView(mason: mason)
    grid.configure { $0.display = .Grid }
    grid.style.gridTemplateColumns = "repeat(auto-fit, minmax(min(100%, 300px), 1fr))"
    let cells = (0..<2).map { _ in MasonUIView(mason: mason) }
    cells.forEach { grid.addView($0) }
    for (width, expected) in [(200, 200), (800, 400)] as [(Float, CGFloat)] {
      grid.setSize(px(width), px(100))
      grid.computeWithSize(-2, -2)
      XCTAssertEqual(cells[0].frame.width, expected, accuracy: 0.5)
    }
  }

  // MARK: - Fixed

  /// container > fixed box at top: 0, in a root under a plain view at y = 116.
  private func fixedTree() -> (window: UIWindow, root: MasonUIView, container: MasonUIView, fixed: MasonUIView) {
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 400, height: 800))
    let holder = UIView(frame: CGRect(x: 0, y: 116, width: 400, height: 600))
    window.addSubview(holder)
    let root = MasonUIView(mason: mason)
    root.setSize(px(400), px(600))
    let container = MasonUIView(mason: mason)
    container.setSize(px(400), px(100))
    let fixed = MasonUIView(mason: mason)
    fixed.configure {
      $0.position = .Fixed
      $0.inset = MasonRect(.Zero, .Auto, .Auto, .Zero)
    }
    fixed.setSize(px(40), px(40))
    container.addView(fixed)
    root.addView(container)
    holder.addSubview(root)
    root.computeWithSize(-2, -2)
    return (window, root, container, fixed)
  }

  func testFixedIsNotOffsetTwiceWhenRootIsTheHost() {
    let (window, root, container, fixed) = fixedTree()
    XCTAssertTrue(fixed.superview === root)
    XCTAssertTrue(fixed.node.parent === container.node)
    XCTAssertEqual(fixed.frame.origin.y, 0, accuracy: 0.5)
    XCTAssertEqual(fixed.convert(CGPoint.zero, to: window).y, 116, accuracy: 0.5)
  }

  func testRemovingContainerTakesFixedBoxOutOfHost() {
    let (_, root, container, fixed) = fixedTree()
    XCTAssertTrue(fixed.superview === root)

    _ = root.node.removeChild(container.node)

    XCTAssertFalse(root.subviews.contains(fixed))
    XCTAssertTrue(fixed.superview === container)
  }

  func testLayingOutDetachedFixedBoxDoesNotReparentIntoItself() {
    let (_, root, container, fixed) = fixedTree()
    _ = container.node.removeChild(fixed.node)
    XCTAssertNil(fixed.superview)

    // Detached, the fixed box is its own root: this used to throw "can't add self as subview".
    fixed.computeWithSize(-2, -2)
    XCTAssertNil(fixed.superview)
    XCTAssertFalse(root.subviews.contains(fixed))
  }
}
