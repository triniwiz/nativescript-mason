import XCTest
@testable import Mason

/// Text and an inline box (a Mason element such as a button) in one paragraph, attached the
/// way the framework integrations attach them: text nodes right away, views when they load,
/// by index, which lands on append when the box comes last.
final class InlineBoxAfterTextTests: XCTestCase {

  private let mason = NSCMason.shared

  // MasonNode.view is weak; the app's framework keeps its views alive, so the tests do too.
  private var kept: [UIView] = []

  private func button(tall: Bool = false) -> Button {
    let button = mason.createButton()
    button.mason_append(text: "Btn")
    if tall {
      let scale = NSCMason.scale
      button.style.padding = MasonRect(.Points(8 * scale), .Points(16 * scale), .Points(8 * scale), .Points(16 * scale))
    }
    kept.append(button)
    return button
  }

  /// A <p> in a root view, built by `build`, laid out 400px wide and sized to its layout.
  private func paragraph(lineHeight: Bool = false, _ build: (MasonText) -> Void) -> MasonText {
    let root = mason.createView()
    let p = mason.createTextView(type: .P)
    kept.append(root)
    root.addView(p)
    if lineHeight {
      // Tailwind's text-base: a line box taller than the font, but shorter than a padded button.
      p.style.fontSize = 16
      p.style.setLineHeight(1.5, true)
    }
    build(p)
    root.compute(400, -1)
    let scale = CGFloat(NSCMason.scale)
    let layout = p.layout()
    p.frame = CGRect(x: 0, y: 0, width: CGFloat(layout.width) / scale, height: CGFloat(layout.height) / scale)
    p.layoutIfNeeded()
    return p
  }

  private func drawnString(_ p: MasonText) -> String {
    return p.engine.buildAttributedString().string
  }

  /// Opaque pixels the text layer draws; the inline box's own view isn't drawn here.
  private func inkedPixels(_ p: MasonText) -> Int {
    let width = Int(ceil(p.bounds.width)), height = Int(ceil(p.bounds.height))
    guard width > 0, height > 0,
          let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                  space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    else { return 0 }
    p.layer.setNeedsDisplay()
    p.layer.render(in: context)
    guard let data = context.data?.assumingMemoryBound(to: UInt8.self) else { return 0 }
    var inked = 0
    for i in 0..<(width * height) where data[i * 4 + 3] > 128 { inked += 1 }
    return inked
  }

  /// A line of controls shares one text baseline; those without text sit on their bottom edge.
  func testControlsAlignOnTheirTextBaseline() {
    let root = mason.createView()
    let label = button(tall: true)
    let field = mason.createInput(.Text)
    let check = mason.createInput(.Checkbox)
    kept.append(contentsOf: [root, field, check])
    field.style.fontSize = 24
    [label, field, check].forEach { root.addView($0) }
    root.computeWithSize(1200, -1)

    let scale = CGFloat(NSCMason.scale)
    func baseline(_ view: UIView & MasonElement) -> CGFloat {
      view.convert(CGPoint(x: 0, y: view.bounds.height), to: root).y - CGFloat(view.node.inlineBaseline) / scale
    }
    XCTAssertGreaterThan(field.node.inlineBaseline, 0)
    XCTAssertEqual(check.node.inlineBaseline, 0)
    XCTAssertEqual(baseline(field), baseline(label), accuracy: 1)
    XCTAssertEqual(baseline(check), baseline(label), accuracy: 1)
  }

  func test_text_then_appended_box_keeps_the_text() {
    let p = paragraph { p in
      p.mason_addChildAt(node: mason.createTextNode("Alpha "), 0)
      p.addView(button(), at: 1)
    }
    let drawn = drawnString(p)
    XCTAssertTrue(drawn.contains("Alpha"), "got \(drawn.debugDescription)")
    XCTAssertTrue(drawn.contains("\u{FFFC}"), "got \(drawn.debugDescription)")
  }

  func test_text_box_text_keeps_both_runs() {
    let p = paragraph { p in
      p.mason_addChildAt(node: mason.createTextNode("Alpha "), 0)
      p.mason_addChildAt(node: mason.createTextNode(" omega"), 1)
      p.addView(button(), at: 1)
    }
    let drawn = drawnString(p)
    XCTAssertTrue(drawn.contains("Alpha"), "got \(drawn.debugDescription)")
    XCTAssertTrue(drawn.contains("omega"), "got \(drawn.debugDescription)")
    XCTAssertTrue(drawn.contains("\u{FFFC}"), "got \(drawn.debugDescription)")
  }

  func test_space_before_a_box_keeps_the_text_attributes() {
    let p = paragraph { p in
      p.mason_addChildAt(node: mason.createTextNode("Alpha "), 0)
      p.addView(button(), at: 1)
    }
    let attributed = p.engine.buildAttributedString()
    let space = (attributed.string as NSString).range(of: " ")
    XCTAssertNotEqual(space.location, NSNotFound)
    let attrs = attributed.attributes(at: space.location, effectiveRange: nil)
    XCTAssertNotNil(attrs[.font], "the space has the text's font")
    XCTAssertNotNil(attrs[.foregroundColor], "the space has the text's colour")
    XCTAssertNotNil(attrs[.paragraphStyle], "the space has the paragraph's style")
  }

  func test_a_box_taller_than_the_line_height_still_draws_the_text_before_it() {
    let p = paragraph(lineHeight: true) { p in
      p.mason_addChildAt(node: mason.createTextNode("Alpha "), 0)
      p.addView(button(tall: true), at: 1)
    }
    XCTAssertGreaterThan(inkedPixels(p), 20, "\"Alpha\" is drawn")
  }

  func test_a_box_taller_than_the_line_height_still_draws_the_text_after_it() {
    let p = paragraph(lineHeight: true) { p in
      p.mason_addChildAt(node: mason.createTextNode(" omega"), 0)
      p.addView(button(tall: true), at: 0)
    }
    XCTAssertGreaterThan(inkedPixels(p), 20, "\"omega\" is drawn")
  }

  /// Each box's frame as drawn, for the paragraph `build` makes at `width`.
  private func boxFrames(width: Float, lineHeight: Bool, _ build: (MasonText) -> [MasonNode]) throws -> (boxes: [CGRect], height: CGFloat) {
    let root = mason.createView()
    let p = mason.createTextView(type: .P)
    kept.append(root)
    root.addView(p)
    p.style.fontSize = 16
    if lineHeight { p.style.setLineHeight(1.5, true) }
    let nodes = build(p)
    let scale = CGFloat(NSCMason.scale)
    root.compute(width * Float(scale), -1)
    let layout = p.layout()
    p.frame = CGRect(x: 0, y: 0, width: CGFloat(layout.width) / scale, height: CGFloat(layout.height) / scale)
    _ = inkedPixels(p)
    return (try nodes.map { try XCTUnwrap(p.engine.drawnBoxFrame(for: $0)) }, p.bounds.height)
  }

  private func block(_ width: CGFloat, _ height: CGFloat, in p: MasonText, at index: Int) -> MasonNode {
    let view = mason.createView()
    let scale = Float(NSCMason.scale)
    view.style.display = .InlineBlock
    view.style.size = MasonSize(.Points(Float(width) * scale), .Points(Float(height) * scale))
    kept.append(view)
    p.addView(view, at: index)
    return view.node
  }

  func test_lines_of_boxes_only_dont_overlap() throws {
    for lineHeight in [false, true] {
      let (boxes, height) = try boxFrames(width: 100, lineHeight: lineHeight) { p in
        [block(80, 24, in: p, at: 0), block(80, 60, in: p, at: 1), block(80, 40, in: p, at: 2)]
      }
      XCTAssertGreaterThanOrEqual(boxes[0].minY, -0.5)
      XCTAssertGreaterThanOrEqual(boxes[1].minY, boxes[0].maxY - 0.5)
      XCTAssertGreaterThanOrEqual(boxes[2].minY, boxes[1].maxY - 0.5)
      XCTAssertLessThanOrEqual(boxes[2].maxY, height + 0.5)
      XCTAssertLessThan(height, 24 + 60 + 40 + 30)
    }
  }

  func test_a_tall_box_on_the_first_line_stays_inside() throws {
    for lineHeight in [false, true] {
      let (boxes, height) = try boxFrames(width: 120, lineHeight: lineHeight) { p in
        let box = block(80, 60, in: p, at: 0)
        p.mason_addChildAt(node: mason.createTextNode(" some words that wrap onto more lines"), 1)
        return [box]
      }
      XCTAssertEqual(boxes[0].minY, 0, accuracy: 1)
      XCTAssertGreaterThan(height, 60 + 19)
    }
  }

  func test_a_lone_box_sits_at_the_top_of_its_line() throws {
    for lineHeight in [false, true] {
      let (boxes, _) = try boxFrames(width: 300, lineHeight: lineHeight) { p in [block(80, 60, in: p, at: 0)] }
      XCTAssertEqual(boxes[0].minY, 0, accuracy: 0.5)
    }
  }
}
