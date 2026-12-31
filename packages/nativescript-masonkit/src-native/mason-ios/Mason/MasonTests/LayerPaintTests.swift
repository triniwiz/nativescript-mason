//
//  LayerPaintTests.swift
//  MasonTests
//
//  Boxes painted through CALayer properties and sublayers match what draw(_:) paints.
//

import UIKit
import XCTest
@testable import Mason

final class LayerPaintTests: XCTestCase {

  private struct Bitmap {
    let width: Int
    let height: Int
    let pixels: [UInt8]

    func rgba(_ x: Int, _ y: Int) -> (r: Int, g: Int, b: Int, a: Int) {
      let i = (y * width + x) * 4
      return (Int(pixels[i]), Int(pixels[i + 1]), Int(pixels[i + 2]), Int(pixels[i + 3]))
    }
  }

  private let scale: CGFloat = 2

  private func bitmap(_ size: CGSize, _ draw: (CGContext) -> Void) throws -> Bitmap {
    let width = Int(size.width * scale)
    let height = Int(size.height * scale)
    var pixels = [UInt8](repeating: 0, count: width * height * 4)
    let ok = pixels.withUnsafeMutableBytes { raw -> Bool in
      guard let ctx = CGContext(data: raw.baseAddress, width: width, height: height, bitsPerComponent: 8,
                                bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
      ctx.translateBy(x: 0, y: CGFloat(height))
      ctx.scaleBy(x: scale, y: -scale)
      draw(ctx)
      return true
    }
    XCTAssertTrue(ok)
    return Bitmap(width: width, height: height, pixels: pixels)
  }

  private func cpu(_ view: MasonUIView) throws -> Bitmap {
    try bitmap(view.bounds.size) { ctx in
      UIGraphicsPushContext(ctx)
      view.draw(view.bounds)
      UIGraphicsPopContext()
    }
  }

  private func layered(_ view: MasonUIView) throws -> Bitmap {
    XCTAssertTrue(view.applyLayerPaintIfEligible(), "expected the layer paint path")
    return try bitmap(view.bounds.size) { ctx in view.layer.render(in: ctx) }
  }

  /// Pixels differing by more than `tolerance` on any channel.
  private func differing(_ a: Bitmap, _ b: Bitmap, tolerance: Int = 6) -> Int {
    var count = 0
    for y in 0..<a.height {
      for x in 0..<a.width {
        let p = a.rgba(x, y)
        let q = b.rgba(x, y)
        if abs(p.r - q.r) > tolerance || abs(p.g - q.g) > tolerance || abs(p.b - q.b) > tolerance || abs(p.a - q.a) > tolerance {
          count += 1
        }
      }
    }
    return count
  }

  private func view(_ width: CGFloat, _ height: CGFloat, _ configure: (MasonStyle) -> Void) -> MasonUIView {
    let v = MasonUIView(mason: NSCMason.shared)
    v.frame = CGRect(x: 0, y: 0, width: width, height: height)
    configure(v.style)
    return v
  }

  private func assertMatches(_ v: MasonUIView, edgePixels: Int, file: StaticString = #filePath, line: UInt = #line) throws {
    let expected = try cpu(v)
    let actual = try layered(v)
    let diff = differing(expected, actual)
    XCTAssertLessThanOrEqual(diff, edgePixels, "\(diff) of \(expected.width * expected.height) pixels differ", file: file, line: line)
  }

  /// The gradient value Core Animation paints at (x, y): bands perpendicular to start->end in unit space.
  private func layerT(_ g: CAGradientLayer, _ x: CGFloat, _ y: CGFloat) -> CGFloat {
    let u = CGPoint(x: x / g.bounds.width, y: y / g.bounds.height)
    let v = CGPoint(x: g.endPoint.x - g.startPoint.x, y: g.endPoint.y - g.startPoint.y)
    return ((u.x - g.startPoint.x) * v.x + (u.y - g.startPoint.y) * v.y) / (v.x * v.x + v.y * v.y)
  }

  /// CSS: the gradient line runs through the centre, |w sin a| + |h cos a| long.
  private func cssT(_ degrees: CGFloat, _ w: CGFloat, _ h: CGFloat, _ x: CGFloat, _ y: CGFloat) -> CGFloat {
    let a = degrees * .pi / 180
    let length = abs(w * sin(a)) + abs(h * cos(a))
    return ((x - w / 2) * sin(a) - (y - h / 2) * cos(a)) / length + 0.5
  }

  private func gradientLayer(_ v: MasonUIView) throws -> CAGradientLayer {
    XCTAssertTrue(v.applyLayerPaintIfEligible(), "expected the layer paint path")
    let g = try XCTUnwrap(v._gradientLayer)
    XCTAssertTrue(g.superlayer === v.layer)
    XCTAssertEqual(g.frame, v.bounds)
    return g
  }

  private func assertFollows(_ g: CAGradientLayer, degrees: CGFloat, file: StaticString = #filePath, line: UInt = #line) {
    let w = g.bounds.width
    let h = g.bounds.height
    for (fx, fy) in [(0.0, 0.0), (1.0, 1.0), (0.5, 0.5), (0.1, 0.9), (0.8, 0.2), (1.0, 0.0)] {
      let x = w * fx
      let y = h * fy
      XCTAssertEqual(layerT(g, x, y), cssT(degrees, w, h, x, y), accuracy: 1e-6, "at \(fx), \(fy)", file: file, line: line)
    }
  }

  /// draw(_:) uses the same gradient line.
  func testGradientLinePoints() {
    let (start, end) = linearGradientPoints(grad("linear-gradient(135deg, red, blue)"), width: 300, height: 90)
    let half = (300 + 90) * sin(CGFloat.pi / 4) / 2
    XCTAssertEqual(start.x, 150 - half * sin(CGFloat.pi / 4), accuracy: 1e-6)
    XCTAssertEqual(start.y, 45 - half * sin(CGFloat.pi / 4), accuracy: 1e-6)
    XCTAssertEqual(end.x, 150 + half * sin(CGFloat.pi / 4), accuracy: 1e-6)
    XCTAssertEqual(end.y, 45 + half * sin(CGFloat.pi / 4), accuracy: 1e-6)
    let (top, bottom) = linearGradientPoints(grad("linear-gradient(red, blue)"), width: 300, height: 90)
    XCTAssertEqual(top, CGPoint(x: 150, y: 0))
    XCTAssertEqual(bottom, CGPoint(x: 150, y: 90))
  }

  func testAngledGradient() throws {
    let g = try gradientLayer(view(300, 90) { $0.background = "linear-gradient(135deg, #e11d48, #16a34a)" })
    XCTAssertEqual(g.colors?.count, 2)
    XCTAssertEqual(g.locations?.map { $0.doubleValue }, [0, 1])
    assertFollows(g, degrees: 135)
  }

  func testGradientAngleUnits() throws {
    assertFollows(try gradientLayer(view(200, 80) { $0.background = "linear-gradient(0.3turn, red, blue)" }), degrees: 108)
    assertFollows(try gradientLayer(view(200, 80) { $0.background = "linear-gradient(-45deg, red, blue)" }), degrees: -45)
    assertFollows(try gradientLayer(view(200, 80) { $0.background = "linear-gradient(to left, red, blue)" }), degrees: 270)
  }

  /// A corner keyword aims the 50% line through the two other corners.
  func testCornerKeywordGradient() throws {
    let w: CGFloat = 200
    let h: CGFloat = 120
    let g = try gradientLayer(view(w, h) {
      $0.background = "linear-gradient(to bottom right, #2563eb, #f59e0b)"
      $0.borderRadius = "12px"
    })
    XCTAssertEqual(layerT(g, 0, 0), 0, accuracy: 1e-6)
    XCTAssertEqual(layerT(g, w, h), 1, accuracy: 1e-6)
    XCTAssertEqual(layerT(g, w, 0), 0.5, accuracy: 1e-6)
    XCTAssertEqual(layerT(g, 0, h), 0.5, accuracy: 1e-6)
    XCTAssertTrue(g.masksToBounds)
    XCTAssertEqual(g.cornerRadius, g.superlayer?.cornerRadius)
  }

  func testGradientStopPositions() throws {
    let g = try gradientLayer(view(160, 60) { $0.background = "linear-gradient(90deg, #ff0000 0%, #00ff00 30%, #0000ff 100%)" })
    let locations = try XCTUnwrap(g.locations).map { $0.doubleValue }
    XCTAssertEqual(locations.count, 3)
    for (actual, expected) in zip(locations, [0, 0.3, 1]) { XCTAssertEqual(actual, expected, accuracy: 1e-6) }
  }

  func testGradientOnSomeCorners() throws {
    let v = view(220, 100) {
      $0.background = "linear-gradient(30deg, #7c3aed, #10b981)"
      $0.borderRadius = "16px 0 16px 0"
    }
    let g = try gradientLayer(v)
    XCTAssertEqual(g.maskedCorners, [.layerMinXMinYCorner, .layerMaxXMaxYCorner])
    XCTAssertEqual(v.layer.maskedCorners, g.maskedCorners)
    XCTAssertGreaterThan(g.cornerRadius, 0)
    assertFollows(g, degrees: 30)
  }

  func testRadiusOnSomeCornersWithBorder() throws {
    let v = view(240, 110) {
      $0.backgroundColor = 0xFFFFFFFF
      $0.borderRadius = "16px 0 16px 0"
      $0.border = "2px solid #2563eb"
    }
    try assertMatches(v, edgePixels: 1500)
  }

  func testSidesWithDifferentWidthsAndColors() throws {
    let v = view(240, 110) {
      $0.backgroundColor = 0xFFFFFFFF
      $0.border = "1px solid #d0d4e0"
      $0.borderTop = "4px solid #dc2626"
    }
    try assertMatches(v, edgePixels: 20)
  }

  func testBottomBorderOnly() throws {
    let v = view(300, 44) {
      $0.backgroundColor = 0xFFFFFFFF
      $0.borderBottom = "1px solid #d0d4e0"
    }
    try assertMatches(v, edgePixels: 0)
  }

  func testUniformBorderAndRadius() throws {
    let v = view(120, 80) {
      $0.backgroundColor = 0xFFF5F6FA
      $0.borderRadius = "12px"
      $0.border = "1px solid #d0d4e0"
    }
    try assertMatches(v, edgePixels: 300)
  }

  func testUnitlessShadowLengthsAreCSSPixels() throws {
    let bare = view(100, 50) { $0.boxShadow = "6 10 4 6 rgba(0, 0, 0, 0.5)" }
    let px = view(100, 50) { $0.boxShadow = "6px 10px 4px 6px rgba(0, 0, 0, 0.5)" }
    let a = try XCTUnwrap(bare.style.boxShadows.first)
    let b = try XCTUnwrap(px.style.boxShadows.first)
    XCTAssertEqual([a.offsetX, a.offsetY, a.blurRadius, a.spreadRadius], [6, 10, 4, 6])
    XCTAssertEqual([a.offsetX, a.offsetY, a.blurRadius, a.spreadRadius], [b.offsetX, b.offsetY, b.blurRadius, b.spreadRadius])
  }

  /// Alpha of the shadow layer at (x, y) in its own points.
  private func shadowAlpha(_ shadow: CALayer, _ x: CGFloat, _ y: CGFloat) throws -> Int {
    let bmp = try bitmap(shadow.bounds.size) { ctx in shadow.render(in: ctx) }
    return bmp.rgba(Int(x * scale), Int(y * scale)).a
  }

  // CSS paints no outset shadow under the box; a see-through box gets it from an image, not a mask.
  func testSeeThroughBoxShadowIsAClearedImage() throws {
    let host = UIView(frame: CGRect(x: 0, y: 0, width: 500, height: 400))
    let v = view(240, 110) {
      $0.backgroundColor = 0xFFFFFFFF
      $0.borderRadius = "16px"
      $0.boxShadow = "0 8px 24px rgba(0, 0, 0, 0.5)"
    }
    v.frame.origin = CGPoint(x: 130, y: 145)
    host.addSubview(v)
    v.style.updateShadowLayer(for: CGRect(origin: .zero, size: v.bounds.size))
    let shadow = v.style.mShadowLayer
    let e = (shadow.bounds.width - 240) / 2
    XCTAssertNil(shadow.mask)
    XCTAssertNil(shadow.contents)

    v.style.backgroundColor = 0x59FFFFFF
    v.style.refreshShadowMode(v.layer)
    XCTAssertNil(shadow.mask)
    let image = try XCTUnwrap(shadow.contents) as! CGImage
    XCTAssertLessThan(CGFloat(image.width), shadow.bounds.width * CGFloat(NSCMason.scale), "nine-slice keeps the image small")
    XCTAssertEqual(try shadowAlpha(shadow, e + 120, e + 55), 0, "nothing under the box")
    XCTAssertEqual(try shadowAlpha(shadow, e + 30, e + 20), 0, "nothing under the box")
    let imageBelow = try shadowAlpha(shadow, e + 120, e + 110 + 10)
    XCTAssertGreaterThan(imageBelow, 0)
    // 2pt past the shadow's edge, with a Gaussian of sigma = blur / 2: 0.5 * Phi(-2 / 12).
    let expected = 255 * 0.5 * 0.5 * erfc((2.0 / 12.0) / 2.0.squareRoot())
    XCTAssertEqual(Double(imageBelow), expected, accuracy: 6, "CSS blur")

    v.style.backgroundColor = 0xFFFFFFFF
    v.style.refreshShadowMode(v.layer)
    XCTAssertNil(shadow.contents)
    v.layer.opacity = 0.5
    XCTAssertNotNil(shadow.contents, "a half-transparent box shows what is under it")
  }

  func testCasesThatNeedDrawStayOnIt() {
    let rounded = view(200, 100) {
      $0.borderRadius = "8px"
      $0.border = "1px solid #d0d4e0"
      $0.borderTop = "4px solid #dc2626"
    }
    XCTAssertFalse(rounded.applyLayerPaintIfEligible(), "per-side borders with a radius")
    let elliptical = view(200, 100) {
      $0.backgroundColor = 0xFFFFFFFF
      $0.borderRadius = "20px / 10px"
    }
    XCTAssertFalse(elliptical.applyLayerPaintIfEligible(), "elliptical corners")
    let repeating = view(200, 100) { $0.background = "repeating-linear-gradient(90deg, red 0%, blue 20%)" }
    XCTAssertFalse(repeating.applyLayerPaintIfEligible(), "repeating gradient")
    let dashed = view(200, 100) { $0.borderBottom = "2px dashed #d0d4e0" }
    XCTAssertFalse(dashed.applyLayerPaintIfEligible(), "dashed side")
    let behind = view(200, 100) { $0.background = "linear-gradient(red, blue)" }
    let child = UIView()
    child.layer.zPosition = -1
    behind.addSubview(child)
    XCTAssertFalse(behind.applyLayerPaintIfEligible(), "negative z-index child under the gradient layer")
  }

  // MARK: - backdrop-filter

  /// A semi-transparent box with `backdrop-filter: blur(8px)` over a red scene.
  private func backdropBox(_ configure: (MasonStyle) -> Void = { _ in }) -> (host: UIView, box: MasonUIView) {
    let host = UIView(frame: CGRect(x: 0, y: 0, width: 120, height: 120))
    host.backgroundColor = .red
    let v = view(100, 100) {
      $0.backgroundColor = 0xE61A1430 // rgba(26, 20, 48, .9)
      configure($0)
    }
    v.frame.origin = CGPoint(x: 10, y: 10)
    host.addSubview(v)
    return (host, v)
  }

  /// The pixel at the centre of a layer's image contents.
  private func centre(_ contents: Any?) throws -> (r: Int, g: Int, b: Int, a: Int) {
    let image = try XCTUnwrap(contents) as! CGImage
    let size = CGSize(width: image.width, height: image.height)
    let b = try bitmap(size) { ctx in ctx.draw(image, in: CGRect(origin: .zero, size: size)) }
    return b.rgba(b.width / 2, b.height / 2)
  }

  private func display(_ v: MasonUIView) {
    v.layer.setNeedsDisplay()
    v.layer.displayIfNeeded()
  }

  /// CSS paints the backdrop under the box's background: the dark fill, not the red scene, shows.
  private func assertBackgroundOverBackdrop(_ host: UIView, _ v: MasonUIView, file: StaticString = #filePath, line: UInt = #line) throws {
    let image = try bitmap(host.bounds.size) { ctx in host.layer.render(in: ctx) }
    let p = image.rgba(image.width / 2, image.height / 2)
    // 0.9 * (26, 20, 48) + 0.1 * red.
    XCTAssertEqual(p.r, 49, accuracy: 8, "\(p)", file: file, line: line)
    XCTAssertEqual(p.g, 18, accuracy: 8, "\(p)", file: file, line: line)
    XCTAssertEqual(p.b, 43, accuracy: 8, "\(p)", file: file, line: line)

    let sublayers = try XCTUnwrap(v.layer.sublayers, file: file, line: line)
    let backdrop = try XCTUnwrap(sublayers.first { $0.name == CSSFilters.backdropLayerName }, file: file, line: line)
    XCTAssertNotNil(backdrop.contents, "the backdrop rendered", file: file, line: line)
    XCTAssertNil(v.layer.backgroundColor, "a layer's own background draws under its sublayers", file: file, line: line)
    XCTAssertNil(v.layer.contents, "a layer's own contents draw under its sublayers", file: file, line: line)
    let paint = try XCTUnwrap(v._backdropPaintLayer, file: file, line: line)
    let paintIndex = try XCTUnwrap(sublayers.firstIndex(of: paint), file: file, line: line)
    XCTAssertGreaterThan(paintIndex, try XCTUnwrap(sublayers.firstIndex(of: backdrop)), file: file, line: line)
    XCTAssertEqual(paint.frame, v.layer.bounds, file: file, line: line)
  }

  func testBackdropFilterStaysUnderLayerPaintedBackground() throws {
    let (host, v) = backdropBox()
    v.style.backdropFilter = "blur(8px)"
    display(v)
    XCTAssertTrue(v.applyLayerPaintIfEligible(), "expected the layer paint path")
    display(v)
    try assertBackgroundOverBackdrop(host, v)
  }

  func testBackdropFilterStaysUnderDrawnBackground() throws {
    let (host, v) = backdropBox { $0.borderRadius = "20px / 10px" }
    XCTAssertFalse(v.applyLayerPaintIfEligible(), "expected the draw(_:) path")
    display(v)
    XCTAssertNotNil(v.layer.contents)
    // Added after the box painted, then repainted.
    v.style.backdropFilter = "blur(8px)"
    try assertBackgroundOverBackdrop(host, v)
    display(v)
    try assertBackgroundOverBackdrop(host, v)

    v.style.backdropFilter = ""
    XCTAssertNil(v._backdropPaintLayer?.superlayer)
    XCTAssertNotNil(v.layer.contents, "the box paints on its own layer again")
  }

  func testBackdropOfABoxThatStillNeedsLayoutLeavesTheBoxOut() throws {
    let (host, v) = backdropBox()
    XCTAssertTrue(v.superview === host)
    XCTAssertTrue(v.layer.needsLayout(), "the snapshot runs the pending layout")
    v.style.backdropFilter = "blur(8px)"
    let backdrop = try XCTUnwrap(v.layer.sublayers?.first { $0.name == CSSFilters.backdropLayerName })
    let p = try centre(backdrop.contents)
    XCTAssertEqual(p.r, 255, accuracy: 8, "only the red scene is behind the box: \(p)")
    XCTAssertEqual(p.g, 0, accuracy: 8, "\(p)")
    XCTAssertEqual(p.b, 0, accuracy: 8, "\(p)")
    XCTAssertFalse(v.layer.isHidden)
  }

  func testRemovingBackdropFilterRestoresLayerPaintedBackground() throws {
    let (_, v) = backdropBox()
    v.style.backdropFilter = "blur(8px)"
    display(v)
    XCTAssertNil(v.layer.backgroundColor)
    v.style.backdropFilter = ""
    XCTAssertNil(v._backdropPaintLayer?.superlayer)
    XCTAssertNotNil(v.layer.backgroundColor, "the box paints on its own layer again")
  }

  // MARK: - Gradient geometry

  private func grad(_ css: String) -> Gradient {
    BackgroundBufferReader.parseImage(css)!.gradient!
  }

  private func stops(_ css: String, lineLength: CGFloat = 0) -> [CGFloat] {
    resolveGradientStops(grad(css), lineLength: lineLength, currentColor: 0).locations
  }

  func testLengthStopsArePlacedOnTheGradientLine() {
    let locations = stops("linear-gradient(red 0 20px, blue 20px 40px)", lineLength: 100)
    XCTAssertEqual(locations.map { ($0 * 1e4).rounded() / 1e4 }, [0, 0.2, 0.2, 0.4])
    XCTAssertEqual(stops("linear-gradient(red 20px, blue)"), [0, 1], "no line, no length")
  }

  func testAStopBeforeAnEarlierOneMovesUpToIt() {
    XCTAssertEqual(stops("linear-gradient(red 50%, blue 20%, green)"), [0.5, 0.5, 1])
  }

  func testColorHintMovesTheMidpoint() {
    let resolved = resolveGradientStops(grad("linear-gradient(rgb(255, 0, 0), 25%, rgb(0, 0, 255))"), lineLength: 100, currentColor: 0)
    let i = try! XCTUnwrap(resolved.locations.firstIndex { abs($0 - 0.25) < 1e-6 })
    let mid = UIColor(cgColor: resolved.colors[i])
    var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
    mid.getRed(&r, green: &g, blue: &b, alpha: &a)
    XCTAssertEqual(r, 0.5, accuracy: 0.02)
    XCTAssertEqual(b, 0.5, accuracy: 0.02)
  }

  func testCurrentColorStops() {
    let resolved = resolveGradientStops(grad("linear-gradient(currentColor, blue)"), lineLength: 100, currentColor: 0xFF00FF00)
    XCTAssertEqual(resolved.colors.first?.components?.prefix(3).map { Double($0) }, [0, 1, 0])
  }

  func testRadialShapeAndSize() {
    func shape(_ prelude: String?) -> RadialGradientShape {
      let css = prelude.map { "radial-gradient(\($0), red, blue)" } ?? "radial-gradient(red, blue)"
      return resolveRadialGradientShape(grad(css), width: 200, height: 100)
    }
    let corner = shape(nil)
    XCTAssertEqual(corner.rx, 100 * sqrt(2), accuracy: 1e-6, "farthest-corner ellipse by default")
    XCTAssertEqual(corner.ry, 50 * sqrt(2), accuracy: 1e-6)
    XCTAssertEqual(shape("circle").rx, hypot(100, 50), accuracy: 1e-6)
    XCTAssertEqual(shape("circle").ry, hypot(100, 50), accuracy: 1e-6)
    XCTAssertEqual(shape("closest-side"), RadialGradientShape(center: CGPoint(x: 100, y: 50), rx: 100, ry: 50))
    XCTAssertEqual(shape("circle closest-side").rx, 50)
    XCTAssertEqual(shape("circle farthest-side at 10% 50%").rx, 180, accuracy: 1e-6)
    XCTAssertEqual(shape("circle 30px").rx, 30, accuracy: 1e-6)
    XCTAssertEqual(shape("30px at top left").ry, 30, accuracy: 1e-6, "one length is a circle")
    let explicit = shape("ellipse 40px 20% at 0 0")
    XCTAssertEqual(explicit.rx, 40, accuracy: 1e-6)
    XCTAssertEqual(explicit.ry, 20, accuracy: 1e-6)
    XCTAssertEqual(explicit.center, .zero)
  }

  func testRadialPreludeIsNotAStop() {
    for css in ["radial-gradient(circle 50px at 10px 20px, red, blue)",
                "radial-gradient(40px 20%, red, blue)",
                "radial-gradient(ellipse closest-side, red, blue)"] {
      XCTAssertEqual(grad(css).stops.count, 2, css)
    }
  }

  private func color(_ b: Bitmap, _ x: CGFloat, _ y: CGFloat) -> String {
    let p = b.rgba(Int(x * scale), Int(y * scale))
    return p.r > 200 && p.b < 60 ? "red" : p.b > 200 && p.r < 60 ? "blue" : "\(p)"
  }

  func testRepeatingPxStripes() throws {
    let v = view(100, 10) { $0.background = "repeating-linear-gradient(to right, red 0 10px, blue 10px 20px)" }
    let b = try cpu(v)
    for (x, expected) in [(5.0, "red"), (15.0, "blue"), (25.0, "red"), (55.0, "blue"), (85.0, "red"), (95.0, "blue")] {
      XCTAssertEqual(color(b, x, 5), expected, "at x \(x)")
    }
  }

  func testEllipseRadial() throws {
    let v = view(200, 100) { $0.background = "radial-gradient(closest-side, red 0 90%, blue 90%)" }
    let b = try cpu(v)
    XCTAssertEqual(color(b, 185, 50), "red", "inside the ellipse on the long axis")
    XCTAssertEqual(color(b, 100, 7), "red", "inside on the short axis")
    XCTAssertEqual(color(b, 100, 2), "blue")
    XCTAssertEqual(color(b, 195, 50), "blue")
    XCTAssertEqual(color(b, 170, 20), "blue", "outside near the corner")
  }

  func testRepeatingRadialReachesTheCorners() throws {
    let v = view(100, 100) { $0.background = "repeating-radial-gradient(circle 10px, red 0 5px, blue 5px 10px)" }
    let b = try cpu(v)
    // Past the 10px ending shape the bands keep repeating out to the corners.
    XCTAssertEqual(color(b, 50 + 2, 50), "red")
    XCTAssertEqual(color(b, 50 + 7, 50), "blue")
    XCTAssertEqual(color(b, 50 + 42, 50), "red")
    XCTAssertEqual(color(b, 4, 4), "red", "about 64.7px out")
  }

  func testRadialStopsPastTheEndingShapeKeepGoing() throws {
    let v = view(100, 100) { $0.background = "radial-gradient(circle 10px, red 0 20px, blue 20px)" }
    let b = try cpu(v)
    XCTAssertEqual(color(b, 50 + 15, 50), "red")
    XCTAssertEqual(color(b, 50 + 25, 50), "blue")
  }


  private func blurredBox(_ configure: (MasonStyle) -> Void = { _ in }) -> (window: UIWindow, box: MasonUIView) {
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 200, height: 200))
    window.backgroundColor = .blue
    let v = view(100, 100) {
      $0.backgroundColor = 0xFFFF0000
      configure($0)
    }
    v.frame.origin = CGPoint(x: 50, y: 50)
    window.addSubview(v)
    window.isHidden = false
    v.style.filter = "blur(8px)"
    display(v)
    return (window, v)
  }

  func testBlurShowsInsteadOfTheElement() throws {
    let (window, v) = blurredBox()
    XCTAssertTrue(v.layer.mask is CSSFilters.ReplacedElementMask)
    let image = try bitmap(window.bounds.size) { ctx in window.layer.render(in: ctx) }
    let scale = image.width / 200
    let edge = image.rgba(52 * scale, 100 * scale)
    XCTAssertGreaterThan(edge.b, 60, "what is behind shows through the blurred edge: \(edge)")
    XCTAssertGreaterThan(edge.r, 60, "\(edge)")
    XCTAssertTrue(window.hitTest(CGPoint(x: 100, y: 100), with: nil) === v, "it can still be touched")
  }

  func testRemovingBlurBringsTheElementAndItsMaskBack() throws {
    let (_, v) = blurredBox()
    v.style.filter = ""
    XCTAssertNil(v.layer.mask)

    let clip = CAShapeLayer()
    clip.path = UIBezierPath(rect: v.bounds).cgPath
    v.layer.mask = clip
    v.style.filter = "blur(8px)"
    XCTAssertTrue(v.layer.mask is CSSFilters.ReplacedElementMask)
    v.style.filter = "grayscale(1)"
    XCTAssertTrue(v.layer.mask === clip)
  }

  func testBlurDrawsAgainOnlyWhenTheElementChanged() throws {
    let (window, v) = blurredBox()
    let label = UILabel(frame: CGRect(x: 10, y: 10, width: 50, height: 20))
    v.addSubview(label)
    let other = UILabel(frame: CGRect(x: 0, y: 0, width: 40, height: 20))
    window.addSubview(other)
    CATransaction.flush()
    let filter = v.style.mFilter
    func settle() {
      filter.refresh()
      filter.remember()
      LayerRedraws.clear()
    }
    settle()
    XCTAssertFalse(filter.needsRefresh)

    other.text = "elsewhere"
    other.frame.origin.x = 20
    XCTAssertFalse(filter.needsRefresh, "a change outside the element")

    label.text = "inside"
    XCTAssertTrue(filter.needsRefresh, "a redraw inside the element")
    settle()
    label.frame.origin.x = 30
    XCTAssertTrue(filter.needsRefresh, "a move inside the element")
  }

  func testLayerSnapshotSeesWhatIsSetOnLayers() {
    let root = CALayer(), child = CAShapeLayer(), gradient = CAGradientLayer()
    root.addSublayer(child)
    root.addSublayer(gradient)
    var last = LayerSnapshot(root)
    XCTAssertEqual(LayerSnapshot(root), last)
    func assertSeen(_ what: String, _ change: () -> Void) {
      change()
      let now = LayerSnapshot(root)
      XCTAssertNotEqual(now, last, what)
      XCTAssertEqual(LayerSnapshot(root), now, "\(what), once")
      last = now
    }
    assertSeen("frame") { child.frame = CGRect(x: 1, y: 2, width: 3, height: 4) }
    assertSeen("colour") { child.backgroundColor = UIColor.red.cgColor }
    assertSeen("path") { child.path = CGPath(rect: .zero, transform: nil) }
    assertSeen("gradient") { gradient.colors = [UIColor.red.cgColor, UIColor.blue.cgColor] }
    assertSeen("transform") { child.transform = CATransform3DMakeScale(2, 2, 1) }
    assertSeen("scroll") { root.bounds.origin.y = 10 }
    assertSeen("mask") { child.mask = CALayer() }
    assertSeen("order") { root.insertSublayer(gradient, at: 0) }
    assertSeen("removed") { gradient.removeFromSuperlayer() }
  }

  func testWideBackdropBlurCapturesFewerPixels() throws {
    XCTAssertEqual(CSSFilters.backdropCaptureScale(blur: 0), CGFloat(NSCMason.scale))
    XCTAssertEqual(CSSFilters.backdropCaptureScale(blur: 4), 1)
    XCTAssertEqual(CSSFilters.backdropCaptureScale(blur: 10), 0.5)
    XCTAssertEqual(CSSFilters.backdropCaptureScale(blur: 100), 0.25)

    let (host, v) = backdropBox()
    v.frame = CGRect(x: 0, y: 0, width: 101, height: 99)
    host.backgroundColor = .red
    v.style.backdropFilter = "blur(20px)"
    let layer = try XCTUnwrap(v.layer.sublayers?.first { $0.name == CSSFilters.backdropLayerName })
    let contents = try XCTUnwrap(layer.contents)
    let image = contents as! CGImage
    XCTAssertEqual(image.width, 26)
    XCTAssertEqual(image.height, 25)
    let pixels = try bitmap(CGSize(width: 101, height: 99)) { ctx in layer.render(in: ctx) }
    let corner = pixels.rgba(pixels.width - 1, pixels.height / 2)
    XCTAssertEqual(corner.a, 255, accuracy: 2, "the last column is whole")
    XCTAssertEqual(corner.r, 255, accuracy: 2)
  }

  func testBackdropCaptureShowsSmallCopiesOfLargeImagesOnlyWhileDrawing() throws {
    let (host, v) = backdropBox()
    let large = try XCTUnwrap(UIGraphicsImageRenderer(size: CGSize(width: 600, height: 600)).image { ctx in
      UIColor.green.setFill()
      ctx.fill(CGRect(x: 0, y: 0, width: 600, height: 600))
      UIColor.blue.setFill()
      ctx.fill(CGRect(x: 0, y: 0, width: 600, height: 300))
    }.cgImage)
    let picture = CALayer(), cropped = CALayer(), stretched = CALayer()
    let layers = [picture, cropped, stretched]
    for layer in layers {
      layer.frame = host.bounds
      layer.contents = large
      host.layer.insertSublayer(layer, below: v.layer)
    }
    cropped.contentsRect = CGRect(x: 0, y: 0, width: 1, height: 0.5)
    stretched.contentsCenter = CGRect(x: 0.4, y: 0.4, width: 0.2, height: 0.2)
    func colours(_ layer: CALayer) throws -> [Int] {
      let size = CGSize(width: 120, height: 120)
      let b = try bitmap(size) { ctx in layer.render(in: ctx) }
      return [10, 40, 110].flatMap { y -> [Int] in let p = b.rgba(120, y * 2); return [p.r, p.g, p.b, p.a] }
    }
    let before = try layers.map(colours)
    let restore = CSSFilters.substituteImages(in: host.layer, rect: host.bounds, scale: 0.25)
    XCTAssertEqual(restore.count, 3)
    for (layer, expected) in zip(layers, before) {
      XCTAssertEqual((layer.contents as! CGImage).width, 30)
      for (now, was) in zip(try colours(layer), expected) { XCTAssertEqual(now, was, accuracy: 4) }
    }
    restore.forEach { $0() }

    v.style.backdropFilter = "blur(20px)"
    for layer in layers { XCTAssertTrue(layer.contents as! CGImage === large) }
    XCTAssertEqual(cropped.contentsRect.height, 0.5)
    XCTAssertEqual(stretched.contentsCenter.width, 0.2)
  }

  private final class DrawnView: UIView {
    var colour = UIColor.red { didSet { setNeedsDisplay() } }
    override func draw(_ rect: CGRect) {
      colour.setFill()
      UIRectFill(bounds)
    }
  }

  func testBackdropCaptureOfDrawnLayers() throws {
    let host = UIView(frame: CGRect(x: 0, y: 0, width: 200, height: 200))
    let drawn = DrawnView(frame: CGRect(x: 0, y: 0, width: 200, height: 100))
    let away = DrawnView(frame: CGRect(x: 0, y: 300, width: 200, height: 100))
    for v in [drawn, away] {
      v.layer.contentsScale = 3
      host.addSubview(v)
      v.layer.displayIfNeeded()
    }
    LayerRedraws.start()
    func middle() throws -> (r: Int, g: Int, b: Int, a: Int) {
      let b = try bitmap(CGSize(width: 200, height: 100)) { ctx in drawn.layer.render(in: ctx) }
      return b.rgba(200, 100)
    }
    let contents = try XCTUnwrap(drawn.layer.contents) as AnyObject
    let restore = CSSFilters.substituteImages(in: host.layer, rect: host.bounds, scale: 0.25)
    XCTAssertTrue(away.layer.isHidden)
    XCTAssertFalse(drawn.layer.contents as AnyObject === contents)
    let small = try middle()
    XCTAssertEqual(small.r, 255, accuracy: 4)
    XCTAssertEqual(small.a, 255, accuracy: 4)
    XCTAssertEqual(small.b, 0, accuracy: 4)
    restore.forEach { $0() }
    XCTAssertFalse(away.layer.isHidden)
    XCTAssertTrue(drawn.layer.contents as AnyObject === contents)

    drawn.colour = .blue
    drawn.layer.displayIfNeeded()
    let again = CSSFilters.substituteImages(in: host.layer, rect: host.bounds, scale: 0.25)
    XCTAssertGreaterThan(try middle().b, 250, "the copy follows a redraw")
    again.forEach { $0() }
    XCTAssertGreaterThan(try middle().b, 250)
  }

  func testBackdropFollowsPseudoStates() {
    let (_, v) = backdropBox()
    func filters() -> Int { v.style.mBackdropFilter.filters.count }
    v.node.setPseudoString(PseudoState.hover.rawValue, "backdrop-filter", "blur(20px)")
    XCTAssertEqual(filters(), 0)
    v.node.setPseudo(.hover, true, autoDirty: false)
    XCTAssertEqual(filters(), 1)
    v.node.setPseudo(.hover, false, autoDirty: false)
    XCTAssertEqual(filters(), 0)
    XCTAssertNil(CSSFilters.BackdropPaint.layer(of: v.layer))

    v.style.backdropFilter = "blur(8px)"
    v.node.setPseudoString(PseudoState.hover.rawValue, "backdrop-filter", "none")
    XCTAssertEqual(filters(), 1)
    v.node.setPseudo(.hover, true, autoDirty: false)
    XCTAssertEqual(filters(), 0)
  }

  #if canImport(UIKit)

  func testSystemBackdropStaysBehindAndLeavesTouchesAlone() throws {
    let (host, v) = backdropBox()
    let child = UIView(frame: CGRect(x: 0, y: 0, width: 20, height: 20))
    v.addSubview(child)
    v.style.backdropFilter = "blur(20px)"
    v.style.backdrop = "system"
    let backdrop = try XCTUnwrap(v.subviews.first as? SystemBackdropView)
    XCTAssertEqual(backdrop.frame, v.bounds)
    let paint = try XCTUnwrap(v._backdropPaintLayer)
    let sublayers = try XCTUnwrap(v.layer.sublayers)
    XCTAssertGreaterThan(try XCTUnwrap(sublayers.firstIndex(of: paint)), try XCTUnwrap(sublayers.firstIndex(of: backdrop.layer)))
    XCTAssertTrue(host.hitTest(CGPoint(x: 60, y: 60), with: nil) === v)

    v.insertSubview(UIView(), at: 0)
    v.style.updateBackdropFrames(for: v.bounds)
    XCTAssertTrue(v.subviews.first === backdrop)
  }

  func testSystemBackdropFollowsPseudoStates() {
    let (_, v) = backdropBox { $0.backdropFilter = "blur(20px)" }
    func system() -> UIView? { v.subviews.first { $0 is SystemBackdropView } }
    v.node.setPseudoString(PseudoState.hover.rawValue, "-mason-backdrop", "system")
    XCTAssertNil(system())
    v.node.setPseudo(.hover, true, autoDirty: false)
    let first = system()
    XCTAssertNotNil(first)
    v.node.setPseudo(.active, true, autoDirty: false)
    XCTAssertTrue(system() === first, "a state that doesn't change it leaves it alone")
    v.node.setPseudo(.hover, false, autoDirty: false)
    XCTAssertNil(system())
  }

  func testBackdropSwitchesBetweenSystemAndCss() {
    let (_, v) = backdropBox { $0.backdropFilter = "blur(20px)" }
    func hasSystem() -> Bool { v.subviews.contains { $0 is SystemBackdropView } }
    func hasCss() -> Bool { v.layer.sublayers?.contains { $0.name == CSSFilters.backdropLayerName && !($0.delegate is UIView) } == true }
    XCTAssertFalse(hasSystem())
    XCTAssertTrue(hasCss())
    v.style.backdrop = "system-dark"
    XCTAssertTrue(hasSystem())
    XCTAssertFalse(hasCss())
    XCTAssertEqual(v.subviews.first?.overrideUserInterfaceStyle, .dark)
    v.style.backdrop = "css"
    XCTAssertFalse(hasSystem())
    XCTAssertTrue(hasCss())
    v.style.backdrop = "system"
    v.style.backdropFilter = "grayscale(1)"
    XCTAssertFalse(hasSystem(), "the system only blurs")
    v.style.backdropFilter = "blur(20px)"
    XCTAssertTrue(hasSystem())
    v.style.backdropFilter = ""
    XCTAssertFalse(hasSystem())
    XCTAssertNil(CSSFilters.BackdropPaint.layer(of: v.layer))
  }
  #endif

  // MARK: - backdrop-filter on other element views

  /// An element view with a rgba(26, 20, 48, .9) background and `backdrop-filter: blur(8px)` over
  /// a red scene: its own paint stays above the backdrop, before and after a repaint, and goes back
  /// onto its layer when the backdrop is removed.
  private func assertPaintsOverBackdrop(_ v: UIView, _ style: MasonStyle, file: StaticString = #filePath, line: UInt = #line) throws {
    let host = UIView(frame: CGRect(x: 0, y: 0, width: 120, height: 120))
    host.backgroundColor = .red
    v.frame = CGRect(x: 10, y: 10, width: 100, height: 100)
    style.backgroundColor = 0xE61A1430
    host.addSubview(v)
    // Laid out first, so the paint checked below is at its final size.
    host.layoutIfNeeded()
    XCTAssertEqual(v.bounds.size, CGSize(width: 100, height: 100), file: file, line: line)
    v.layer.setNeedsDisplay()
    v.layer.displayIfNeeded()
    XCTAssertNotNil(v.layer.contents, "the view paints its background", file: file, line: line)

    func check(_ when: String) throws {
      let image = try bitmap(host.bounds.size) { ctx in host.layer.render(in: ctx) }
      let p = image.rgba(image.width / 2, image.height / 2)
      // 0.9 * (26, 20, 48) + 0.1 * red.
      XCTAssertEqual(p.r, 49, accuracy: 8, "\(when): \(p)", file: file, line: line)
      XCTAssertEqual(p.g, 18, accuracy: 8, "\(when): \(p)", file: file, line: line)
      XCTAssertEqual(p.b, 43, accuracy: 8, "\(when): \(p)", file: file, line: line)
      let sublayers = try XCTUnwrap(v.layer.sublayers, file: file, line: line)
      let backdrop = try XCTUnwrap(sublayers.firstIndex { $0.name == CSSFilters.backdropLayerName }, file: file, line: line)
      let paint = try XCTUnwrap(CSSFilters.BackdropPaint.layer(of: v.layer), when, file: file, line: line)
      XCTAssertGreaterThan(try XCTUnwrap(sublayers.firstIndex(of: paint), file: file, line: line), backdrop, file: file, line: line)
      XCTAssertNil(v.layer.contents, "\(when): own contents draw under the backdrop", file: file, line: line)
    }

    style.backdropFilter = "blur(8px)"
    try check("backdrop added")
    v.layer.setNeedsDisplay()
    v.layer.displayIfNeeded()
    try check("repainted")

    style.backdropFilter = ""
    XCTAssertNil(CSSFilters.BackdropPaint.layer(of: v.layer), file: file, line: line)
    XCTAssertNotNil(v.layer.contents, "the view paints on its own layer again", file: file, line: line)
  }

  func testBackdropFilterStaysUnderTextBackground() throws {
    let text = MasonText(mason: NSCMason.shared, type: .Span)
    try assertPaintsOverBackdrop(text, text.style)
  }

  func testBackdropFilterStaysUnderButtonBackground() throws {
    let button = NSCMason.shared.createButton()
    try assertPaintsOverBackdrop(button, button.style)
  }

  func testBackdropPaintFollowsWhatAViewSetsOnItsLayer() throws {
    let host = UIView(frame: CGRect(x: 0, y: 0, width: 120, height: 120))
    let v = view(100, 100) { _ in }
    host.addSubview(v)
    v.style.backdropFilter = "blur(8px)"
    // Set straight on the layer, as UIKit views and their subclasses do.
    v.layer.backgroundColor = UIColor.blue.cgColor
    XCTAssertNil(v.layer.backgroundColor)
    XCTAssertEqual(CSSFilters.BackdropPaint.layer(of: v.layer)?.backgroundColor, UIColor.blue.cgColor)
    let image = try XCTUnwrap(UIImage(systemName: "star")?.cgImage)
    v.layer.contents = image
    XCTAssertNil(v.layer.contents)
    XCTAssertTrue((CSSFilters.BackdropPaint.layer(of: v.layer)?.contents as! CGImage?) === image)
  }


  func testShadowParsing() {
    let view = MasonUIView(mason: NSCMason.shared)
    view.style.color = 0xff00ff00
    let box = ShadowParser.parseBoxShadow(style: view.style, value: "red 2px 3px 4px 5px inset, 1px 1px")
    XCTAssertEqual(box.count, 2)
    XCTAssertTrue(box[0].inset)
    XCTAssertEqual([box[0].offsetX, box[0].offsetY, box[0].blurRadius, box[0].spreadRadius], [2, 3, 4, 5])
    XCTAssertEqual(box[0].color, UIColor.colorFromARGB(0xffff0000))
    XCTAssertEqual(box[1].color, UIColor.colorFromARGB(0xff00ff00), "the colour defaults to currentColor")
    XCTAssertTrue(ShadowParser.parseBoxShadow(style: view.style, value: "1px 1px red blue").isEmpty)
    XCTAssertTrue(ShadowParser.parseTextShadow(style: view.style, value: "inset 1px 1px").isEmpty)
  }

  func testTransformRegionFromCore() {
    let view = MasonUIView(mason: NSCMason.shared)
    defer { withExtendedLifetime(view) {} }
    let style = view.style
    style.fontSize = 10
    style.transform = "translate(50%, 2em) scale(150%)"
    XCTAssertEqual(style.getUInt8(StyleKeys.TRANSFORM_COUNT), 2)
    XCTAssertEqual(style.getUInt8(StyleKeys.TRANSFORM_FLAGS), StyleKeys.TRANSFORM_FLAG_HAS_PERCENT)
    let op0 = StyleKeys.TRANSFORM_OP_0, op1 = StyleKeys.TRANSFORM_OP_0 + StyleKeys.TRANSFORM_OP_SIZE
    XCTAssertEqual(style.getUInt8(op0 + 1), StyleKeys.TRANSFORM_OP_A_PERCENT)
    XCTAssertEqual(style.getFloat(op0 + 4), 50)
    XCTAssertEqual(style.getFloat(op0 + 8), 20, "em uses the element's font size")
    XCTAssertEqual(style.getFloat(op1 + 4), 1.5, "a scale percentage is a fraction")
    style.transform = "rotateX(45deg)"
    XCTAssertEqual(style.getUInt8(StyleKeys.TRANSFORM_COUNT), 0)
    XCTAssertEqual(style.getUInt8(StyleKeys.TRANSFORM_FLAGS), StyleKeys.TRANSFORM_FLAG_HAS_MATRIX | StyleKeys.TRANSFORM_FLAG_IS_3D)
    style.transform = "bogus(1)"
    XCTAssertEqual(style.getUInt8(StyleKeys.TRANSFORM_FLAGS), 0)
  }

  func testAChangedGradientRepaints() throws {
    let v = view(100, 40) { $0.background = "linear-gradient(red, blue)" }
    v.layer.displayIfNeeded()
    let layer = try gradientLayer(v)
    let before = try XCTUnwrap(layer.colors as? [CGColor])
    v.style.background = "linear-gradient(lime, white)"
    XCTAssertTrue(v.layer.needsDisplay())
    v.layer.displayIfNeeded()
    XCTAssertNotEqual(try XCTUnwrap(layer.colors as? [CGColor]), before)
  }
}
