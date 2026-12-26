//
//  Transforms3dTests.swift
//  MasonTests
//
//  Boxes in 3D: where they are, and which is on top. The results are Chrome's.
//

import XCTest
import UIKit
@testable import Mason

final class Transforms3dTests: XCTestCase {
  private let mason = NSCMason.shared
  private var window: UIWindow!
  private var scene: MasonUIView!
  private let face = "position: absolute; left: 0; top: 0; width: 100px; height: 100px"
  private let colors: [UIColor] = [.red, .green, .blue, .yellow, .magenta, .cyan]

  private func box(_ css: String, _ transform: String = "", _ color: UIColor? = nil, _ children: [UIView] = []) -> MasonUIView {
    let view = MasonUIView(mason: mason)
    XCTAssertEqual(view.style.applyDeclarations(css).count, 0, css)
    if !transform.isEmpty { view.style.transform = transform }
    view.backgroundColor = color
    children.forEach { view.addView($0) }
    return view
  }

  private func show(_ css: String, _ children: [UIView]) {
    scene = box("position: relative; width: 300px; height: 300px; \(css)", "", .white, children)
    window = UIWindow(frame: CGRect(x: 0, y: 0, width: 400, height: 800))
    window.addSubview(scene)
    window.isHidden = false
    settle()
  }

  // 2D transforms reach the view a turn late.
  private func settle() {
    scene.computeWithSize(300 * NSCMason.scale, 300 * NSCMason.scale)
    let done = expectation(description: "turn")
    DispatchQueue.main.async { done.fulfill() }
    wait(for: [done], timeout: 5)
  }

  private func assertRect(_ expected: String, _ view: UIView, line: UInt = #line) {
    let rect = MasonGeometry.clientRects(view).first ?? .zero
    XCTAssertEqual(view.mason_readClientRects(), 1, line: line)
    let read = view.mason_geometryBuffer.bytes.assumingMemoryBound(to: Double.self)
    XCTAssertEqual([rect.minX, rect.minY, rect.width, rect.height], (0..<4).map { CGFloat(read[$0]) }, line: line)
    let origin = scene.convert(CGPoint.zero, to: nil)
    let actual = [rect.minX - origin.x, rect.minY - origin.y, rect.width, rect.height]
    let matches = zip(expected.split(separator: " ").map { Double($0)! }, actual).allSatisfy { abs($0 - $1) < 0.4 }
    XCTAssertTrue(matches, "\(actual) is not \(expected)", line: line)
  }

  /// `expected`: what is at each point of a row, `.` for the scene.
  private func assertRow(_ expected: String, _ y: CGFloat, _ from: CGFloat, _ step: CGFloat, _ boxes: [UIView], line: UInt = #line) {
    let points = expected.indices.enumerated().map { CGPoint(x: from + CGFloat($0.offset) * step, y: y) }
    func row(_ of: [Int?]) -> String { of.map { $0.map(String.init) ?? "." }.joined() }
    XCTAssertEqual(row(points.map { p in boxes.firstIndex { $0 === scene.hitTest(p, with: nil) } }), expected, line: line)
  }

  private func faces() -> [MasonUIView] {
    [
      "translateZ(50px)", "rotateY(90deg) translateZ(50px)", "rotateY(180deg) translateZ(50px)",
      "rotateY(-90deg) translateZ(50px)", "rotateX(90deg) translateZ(50px)", "rotateX(-90deg) translateZ(50px)",
    ].enumerated().map { box(face, $0.element, colors[$0.offset]) }
  }

  private func cube(_ turn: String, _ faces: [UIView]) -> MasonUIView {
    box("position: absolute; left: 100px; top: 100px; width: 100px; height: 100px; transform-style: preserve-3d", turn, nil, faces)
  }

  func testACubeShowsItsNearestFaces() {
    let faces = faces()
    let cube = cube("rotateX(-20deg) rotateY(-30deg)", faces)
    show("perspective: 400px", [cube])
    assertRect("75.29 105.46 97.68 124.27", faces[0])
    assertRect("170.74 96.77 47.54 132.96", faces[1])
    assertRect("75.29 87.06 142.99 33.29", faces[4])
    assertRow(".........", 70, 70, 20, faces)
    assertRow(".0000011.", 150, 70, 20, faces)
    assertRow(".0000011.", 170, 70, 20, faces)
    cube.style.transform = "rotateX(30deg) rotateY(150deg)"
    settle()
    assertRect("73.93 65.32 99.25 122.72", faces[2])
    assertRow(".2222233.", 130, 70, 20, faces)
    assertRow(".5555553.", 190, 70, 20, faces)
  }

  func testAHiddenBackIsNotHit() {
    let front = box("\(face); backface-visibility: hidden", "", .red)
    let back = box("\(face); backface-visibility: hidden", "rotateY(180deg)", .blue)
    let card = cube("rotateY(20deg)", [front, back])
    show("perspective: 400px", [card])
    assertRow(".000.", 150, 80, 35, [front, back])
    let whereShown = MasonGeometry.clientRects(front)
    let whereHidden = MasonGeometry.clientRects(back)
    XCTAssertEqual(whereShown[0].minX, whereHidden[0].minX, accuracy: 0.1)
    card.style.transform = "rotateY(160deg)"
    settle()
    assertRow(".111.", 150, 80, 35, [front, back])
  }

  func testPerspectiveComesFromTheParentOrTheTransform() {
    let box = box("position: absolute; left: 100px; top: 100px; width: 100px; height: 100px", "perspective(200px) rotateY(60deg)", .red)
    show("perspective: 400px", [box])
    assertRect("112.98 75.95 55.90 148.10", box)
    assertRow("...00000....", 150, 90, 10, [box])
    box.style.transform = "rotate(90deg)"
    settle()
    assertRect("100 100 100 100", box)
    box.style.transform = "rotate3d(0, 1, 0, 60deg)"
    box.style.transform = "rotate(45deg)"
    box.style.transform = ""
    settle()
    assertRow(".0000000000.", 110, 95, 10, [box])
  }

  func testSkewsComposeInOrder() {
    let box = box("position: absolute; left: 100px; top: 100px; width: 50px; height: 50px", "scale(2, 1) skewX(45deg)", .red)
    show("", [box])
    assertRect("25 100 200 50", box)
  }

  func testAbsoluteBoxesAreHeldByATransformedOne() {
    let inner = box("position: absolute; right: 0; bottom: 0; width: 10px; height: 10px", "", .red)
    show("", [box("width: 100px; height: 100px", "translate(20px, 0)", .blue, [inner])])
    assertRect("110 90 10 10", inner)
  }
}
