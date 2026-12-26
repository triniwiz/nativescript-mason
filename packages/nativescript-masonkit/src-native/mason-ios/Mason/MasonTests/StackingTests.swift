//
//  StackingTests.swift
//  MasonTests
//
//  z-index, stacking contexts and what is on top at a point.
//

import XCTest
import UIKit
@testable import Mason

final class StackingTests: XCTestCase {
  private let mason = NSCMason.shared
  private var window: UIWindow!

  private func box(_ css: String, _ children: [UIView] = []) -> MasonUIView {
    let view = MasonUIView(mason: mason)
    XCTAssertEqual(view.style.applyDeclarations(css).count, 0, css)
    children.forEach { view.addView($0) }
    return view
  }

  private func show(_ children: [UIView]) -> MasonUIView {
    let root = box("position: relative; width: 300px; height: 300px", children)
    window = UIWindow(frame: CGRect(x: 0, y: 0, width: 400, height: 800))
    window.addSubview(root)
    layout(root)
    return root
  }

  private func layout(_ root: MasonUIView) {
    root.computeWithSize(300 * NSCMason.scale, 300 * NSCMason.scale)
  }

  private func top(_ root: UIView, _ x: CGFloat, _ y: CGFloat) -> UIView? {
    let point = CGPoint(x: x, y: y)
    let hit = root.hitTest(point, with: nil)
    XCTAssertTrue(hit === MasonElementHelpers.elementFromPoint(root, x: x, y: y), "touches and elementFromPoint disagree")
    return hit
  }

  func testPositionedBoxesAreOverLaterPlainOnes() {
    let over = box("position: relative; height: 40px")
    let plain = box("height: 40px; margin-top: -40px")
    let later = box("position: relative; height: 40px; margin-top: -40px")
    let root = show([over, plain])
    XCTAssertTrue(top(root, 10, 10) === over)
    root.addView(later)
    layout(root)
    XCTAssertTrue(top(root, 10, 10) === later)
  }

  func testZIndexNeedsAPositionOrAFlexParent() {
    let first = box("z-index: 5; height: 40px")
    let second = box("height: 40px; margin-top: -40px")
    let root = show([first, second])
    XCTAssertTrue(top(root, 10, 10) === second)
    _ = root.style.applyDeclarations("display: flex; flex-direction: column")
    layout(root)
    XCTAssertTrue(top(root, 10, 10) === first)
  }

  private func menu(_ parentCss: String, _ z: String = "z-index: 10") -> (MasonUIView, MasonUIView, MasonUIView, MasonUIView) {
    let menu = box("position: absolute; top: 30px; left: 5px; width: 100px; height: 60px; \(z)")
    let bar = box("height: 40px; \(parentCss)", [menu])
    let content = box("position: relative; height: 100px")
    return (show([box("height: 10px"), bar, content]), menu, bar, content)
  }

  func testAMenuIsOverWhatFollowsItsParent() {
    let (root, menu, bar, content) = menu("position: relative")
    XCTAssertTrue(top(root, 20, 70) === menu)
    XCTAssertEqual(menu.convert(menu.bounds, to: root), CGRect(x: 5, y: 40, width: 100, height: 60))
    XCTAssertTrue(menu.node.parent === bar.node)

    // It follows its parent.
    _ = bar.style.applyDeclarations("margin-top: 20px")
    layout(root)
    XCTAssertEqual(menu.convert(menu.bounds, to: root), CGRect(x: 5, y: 60, width: 100, height: 60))

    // Closing and opening it again.
    _ = menu.style.applyDeclarations("display: none")
    layout(root)
    XCTAssertTrue(top(root, 20, 90) === content)
    _ = menu.style.applyDeclarations("display: block")
    layout(root)
    XCTAssertTrue(top(root, 20, 90) === menu)

    // Without a z-index it goes back.
    _ = menu.style.applyDeclarations("z-index: auto")
    layout(root)
    XCTAssertTrue(menu.superview === bar)
    XCTAssertEqual(menu.convert(menu.bounds, to: root), CGRect(x: 5, y: 60, width: 100, height: 60))
    XCTAssertTrue(top(root, 20, 90) === content)
  }

  func testAContextKeepsItsBoxes() {
    for css in ["position: relative; z-index: 0", "isolation: isolate", "opacity: 0.9", "transform: rotate(1deg)"] {
      let bar = "position: relative; \(css)"
      let menu = box("position: absolute; top: 30px; left: 5px; width: 100px; height: 60px; z-index: 10")
      let parent = MasonUIView(mason: mason)
      for (name, value) in parent.style.applyDeclarations("height: 40px; \(bar)") {
        if name == "opacity" { parent.alpha = CGFloat(Double(value)!) }
        if name == "transform" { parent.style.transform = value }
      }
      parent.addView(menu)
      let content = box("position: relative; height: 100px")
      let root = show([parent, content])
      XCTAssertTrue(menu.superview === parent, css)
      XCTAssertTrue(top(root, 20, 60) === content, css)
    }
  }

  func testANegativeZIndexIsBehindItsParent() {
    let glow = box("position: absolute; inset: -4px; z-index: -1")
    let card = box("position: relative; height: 40px", [glow])
    card.style.background = "white"
    let root = show([card])
    XCTAssertTrue(top(root, 20, 20) === card)
    XCTAssertTrue(glow.superview === root)
    _ = card.style.applyDeclarations("isolation: isolate")
    layout(root)
    XCTAssertTrue(glow.superview === card)
    XCTAssertEqual(glow.frame, CGRect(x: -4, y: -4, width: 308, height: 48))
  }

  func testTheElementAtLooseTextIsItsParent() {
    let card = box("height: 40px")
    card.append(text: "text")
    let root = show([card])
    XCTAssertTrue(MasonElementHelpers.elementFromPoint(root, x: 5, y: 5) === card)
  }

  func testRemovingTheParentTakesTheMenuAlong() {
    let (root, menu, bar, content) = menu("position: relative")
    root.removeView(bar)
    layout(root)
    XCTAssertTrue(top(root, 20, 50) === content)
    XCTAssertFalse(menu.isDescendant(of: root))
    root.addView(bar)
    layout(root)
    XCTAssertTrue(menu.isDescendant(of: root))
  }

  func testABlendedBoxIsPaintedInItsContext() {
    let blended = box("height: 60px; mix-blend-mode: multiply")
    let bar = box("height: 40px", [blended])
    let root = show([bar])
    XCTAssertEqual(blended.layer.compositingFilter as? String, "multiplyBlendMode")
    XCTAssertTrue(blended.superview === root)

    _ = bar.style.applyDeclarations("isolation: isolate")
    layout(root)
    XCTAssertTrue(blended.superview === bar)
    _ = blended.style.applyDeclarations("mix-blend-mode: normal")
    layout(root)
    XCTAssertNil(blended.layer.compositingFilter)
  }

  func testBoxesOverABlendedOneStayOverIt() {
    let blended = box("height: 60px; mix-blend-mode: multiply")
    let over = box("position: relative; height: 40px")
    let root = show([box("height: 40px", [blended]), over])
    XCTAssertTrue(top(root, 10, 50) === over)
    XCTAssertTrue(top(root, 10, 10) === blended)
  }

  func testLiftedBoxesOfOneOrderKeepTheirsInTheDocument() {
    let first = box("position: absolute; top: 0; width: 80px; height: 60px; z-index: 1")
    let second = box("position: absolute; top: -40px; width: 80px; height: 60px; z-index: 1")
    let root = show([box("position: relative; height: 40px", [first]), box("position: relative; height: 40px", [second])])
    XCTAssertTrue(top(root, 10, 10) === second)
  }

  func testAShadowFollowsOpacityTransformAndAnimations() throws {
    let card = box("height: 40px")
    card.style.boxShadow = "0 2px 6px black"
    let root = show([card])
    let shadow = try XCTUnwrap(root.layer.sublayers?.first { $0 is MasonShadowLayer })
    card.alpha = 0.4
    XCTAssertEqual(shadow.opacity, 0.4)
    card.transform = CGAffineTransform(scaleX: 2, y: 2)
    XCTAssertTrue(CATransform3DEqualToTransform(shadow.transform, card.layer.transform))
    let fade = CABasicAnimation(keyPath: "opacity")
    fade.fromValue = 0
    fade.duration = 10
    card.layer.add(fade, forKey: "fade")
    XCTAssertNotNil(shadow.animation(forKey: "fade"))
    card.layer.removeAnimation(forKey: "fade")
    XCTAssertNil(shadow.animation(forKey: "fade"))
  }
}
