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

  private var window: UIWindow!

  private func box(_ css: String, _ children: [UIView] = []) -> MasonUIView {
    let view = MasonUIView(mason: mason)
    XCTAssertEqual(view.style.applyDeclarations(css).count, 0, css)
    children.forEach { view.addView($0) }
    return view
  }

  /// Where `sticky` is seen in a 200pt scroller at each offset.
  private func seen(_ sticky: UIView, in scroller: String = "", _ children: [UIView], at offsets: [CGFloat]) -> [CGFloat] {
    let scroll = box("width: 200px; height: 200px; box-sizing: content-box; overflow: auto; \(scroller)", children)
    window = UIWindow(frame: CGRect(x: 0, y: 0, width: 400, height: 800))
    window.addSubview(scroll)
    scroll.computeWithSize(400 * NSCMason.scale, 800 * NSCMason.scale)
    return offsets.map {
      scroll.contentOffset = CGPoint(x: 0, y: $0)
      return (sticky.convert(sticky.bounds, to: scroll).minY - scroll.bounds.minY).rounded()
    }
  }

  private func direct(_ css: String, in scroller: String = "") -> [CGFloat] {
    let sticky = box("position: sticky; height: 30px; \(css)")
    return seen(sticky, in: scroller, [box("height: 100px"), sticky, box("height: 600px")], at: [0, 50, 150, 400])
  }

  private func inParent(_ css: String, _ parent: String = "") -> [CGFloat] {
    let sticky = box("position: sticky; height: 30px; \(css)")
    let section = box(parent, [box("height: 40px"), sticky, box("height: 150px")])
    return seen(sticky, [box("height: 100px"), section, box("height: 600px")], at: [0, 50, 150, 400])
  }

  // The positions are Chrome's for the same boxes.
  func testStickyIsHeldInTheScrollersContentBox() {
    XCTAssertEqual(direct("top: 0"), [100, 50, 0, 0])
    XCTAssertEqual(direct("top: 0", in: "padding: 10px; border: 5px solid black"), [115, 65, 15, 15])
    XCTAssertEqual(direct("top: 10%", in: "padding: 10px"), [110, 60, 30, 30])
    XCTAssertEqual(direct("top: 100px; bottom: 100px"), [100, 100, 100, 100])
    XCTAssertEqual(direct(""), [100, 50, -50, -300])
  }

  func testStickyStaysInItsParentsContentBox() {
    XCTAssertEqual(inParent("top: 0"), [140, 90, 0, -110])
    XCTAssertEqual(inParent("top: 0", "padding: 20px; border: 3px solid black"), [163, 113, 13, -87])
    XCTAssertEqual(inParent("top: 0; margin: 7px 0 9px", "display: flow-root"), [147, 97, 0, -103])
    XCTAssertEqual(inParent("top: 0", "overflow: hidden"), [140, 90, -10, -260])
  }

  func testMathFunctionsMixPercentagesAndLengths() {
    XCTAssertEqual(direct("top: calc(10% + 4px)"), [100, 50, 24, 24])
    XCTAssertEqual(direct("top: min(10%, 30px)"), [100, 50, 20, 20])
    XCTAssertEqual(direct("top: max(10%, 30px)"), [100, 50, 30, 30])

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

  func testAFixedBoxHidesWithItsContainerAndGoesBackBetweenItsSiblings() {
    let (window, root, container, fixed) = fixedTree()
    container.addView(MasonUIView(mason: mason))
    container.prepend(MasonUIView(mason: mason) as MasonElement)
    let parts = container.node.children.compactMap(\.view)
    root.computeWithSize(-2, -2)
    XCTAssertFalse(fixed.superview === container)
    container.style.display = .None
    root.computeWithSize(-2, -2)
    XCTAssertTrue(fixed.isHidden)
    container.style.display = .Block
    root.computeWithSize(-2, -2)
    XCTAssertFalse(fixed.isHidden)
    fixed.style.position = .Static
    root.computeWithSize(-2, -2)
    XCTAssertEqual(container.subviews, parts)
    _ = window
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
