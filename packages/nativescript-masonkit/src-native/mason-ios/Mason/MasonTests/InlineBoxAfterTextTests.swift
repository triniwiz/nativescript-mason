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

  func testOutOfFlowSpanInFlattenedLinkCoversItsPositionedAncestor() {
    let card = mason.createView(), title = mason.createTextView(type: .P)
    let link = mason.createTextView(type: .A), cover = mason.createTextView(type: .Span)
    kept += [card, title, link, cover]
    let scale = NSCMason.scale
    card.style.display = .Block
    card.style.position = .Relative
    card.style.size = MasonSize(.Points(200 * scale), .Points(100 * scale))
    title.style.margin = MasonRect(.Points(20 * scale), .Points(0), .Points(0), .Points(30 * scale))
    cover.style.position = .Absolute
    cover.style.inset = MasonRect(.Points(0), .Points(0), .Points(0), .Points(0))
    card.addView(title)
    title.append(text: "Read ")
    title.addView(link)
    link.addView(cover)
    link.append(text: "more")
    card.computeWithSize(400 * scale, 400 * scale)
    title.layoutIfNeeded()
    XCTAssertTrue(cover.superview === title)
    XCTAssertEqual(drawnString(title), "Read more")
    XCTAssertEqual(cover.convert(cover.bounds, to: card), CGRect(x: 0, y: 0, width: 200, height: 100))
  }

  func testFloatSitsBesideItsLineAndTheTextWraps() {
    let div = mason.createView(), heading = mason.createView(), pin = mason.createView()
    kept += [div, heading, pin]
    div.style.display = .Block
    div.style.size = MasonSize(.Points(300), .Auto)
    heading.style.display = .Block
    heading.style.size = MasonSize(.Points(300), .Points(30))
    pin.style.display = .Block
    pin.style.float = .Right
    pin.style.size = MasonSize(.Points(80), .Points(12))
    let node = div.node
    node.appendChild(heading.node)
    node.appendChild(MasonTextNode(mason: mason, data: "one "))
    node.appendChild(pin.node)
    node.appendChild(MasonTextNode(mason: mason, data: "two"))
    XCTAssertEqual(node.children.count, 3)
    div.computeWithSize(300, 1000)
    let line = node.children[1]
    XCTAssertEqual(pin.node.computedLayout.x, 220)
    XCTAssertEqual(pin.node.computedLayout.y, 30)
    XCTAssertEqual(line.computedLayout.y, 30)
    let floats = MasonViewKind.textContainer(line.view)!.engine.floatExclusionRects()
    let scale = CGFloat(NSCMason.scale)
    XCTAssertEqual(floats, [CGRect(x: 220 / scale, y: 0, width: 80 / scale, height: 12 / scale)])

    pin.style.float = .None
    XCTAssertEqual(node.children.count, 4)
    pin.style.float = .Left
    XCTAssertEqual(node.children.count, 3)
  }

  func testOutOfFlowChildStaysInTheLine() {
    let div = mason.createView(), pin = mason.createView(), end = mason.createTextView(type: .B)
    kept += [div, pin, end]
    div.style.display = .Block
    pin.style.display = .Block
    pin.style.position = .Absolute
    end.append(text: "end")
    let node = div.node
    node.appendChild(MasonTextNode(mason: mason, data: "one "))
    node.appendChild(pin.node)
    node.appendChild(MasonTextNode(mason: mason, data: "two "))
    node.appendChild(end.node)
    func order() -> [String] {
      node.getChildren().map { ($0 as? MasonTextNode)?.data ?? ($0 === pin.node ? "pin" : "end") }
    }
    XCTAssertEqual(node.children.count, 2)
    XCTAssertTrue(node.children[1] === pin.node)
    XCTAssertEqual(order(), ["one ", "pin", "two ", "end"])

    node.addChildAt(MasonTextNode(mason: mason, data: "zero "), 0)
    XCTAssertEqual(order(), ["zero ", "one ", "pin", "two ", "end"])
    XCTAssertEqual(node.children.count, 2)

    pin.style.position = .Relative
    XCTAssertEqual(node.children.count, 3)
    pin.style.position = .Absolute
    XCTAssertEqual(node.children.count, 2)
    XCTAssertEqual(order(), ["zero ", "one ", "pin", "two ", "end"])

    node.removeChild(pin.node)
    XCTAssertEqual(node.children.count, 1)
    XCTAssertEqual(order(), ["zero ", "one ", "two ", "end"])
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

  /// A line of controls shares one text baseline; a check box sits on it.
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
    XCTAssertEqual(CGFloat(check.node.inlineBaseline), 3 * scale, accuracy: 0.5, "the drawn box, not the view around it")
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

  func test_a_space_between_two_boxes_stays_one_space() {
    let p = paragraph { p in
      p.mason_addChildAt(node: mason.createTextNode(" "), 0)
      p.addView(button(), at: 1)
      p.mason_addChildAt(node: mason.createTextNode(" "), 2)
      p.addView(button(), at: 3)
    }
    XCTAssertEqual(p.engine.buildAttributedString().string, "\u{FFFC} \u{FFFC}")
  }

  /// The lowest inked row of `root` in the given columns.
  private func inkBottom(_ columns: CGRect, in root: UIView) -> CGFloat {
    let width = Int(ceil(root.bounds.width)), height = Int(ceil(root.bounds.height)), density = 4
    var pixels = [UInt8](repeating: 0, count: width * height * density * density * 4)
    let context = CGContext(data: &pixels, width: width * density, height: height * density, bitsPerComponent: 8,
                            bytesPerRow: width * density * 4, space: CGColorSpaceCreateDeviceRGB(),
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.translateBy(x: 0, y: CGFloat(height * density))
    context.scaleBy(x: CGFloat(density), y: -CGFloat(density))
    root.layer.render(in: context)
    let from = Int(columns.minX) * density, to = min(Int(columns.maxX), width) * density
    for y in stride(from: height * density - 1, through: 0, by: -1) {
      for x in from..<to where pixels[(y * width * density + x) * 4 + 3] > 128 { return CGFloat(y) / CGFloat(density) }
    }
    return -1
  }

  /// Text in an inline-block sits on the line's baseline, and the line grows no taller for it.
  func testInlineBlockTextSharesTheLinesBaseline() {
    let scale = CGFloat(NSCMason.scale)
    let plain = mason.createView(), line = mason.createView(), root = mason.createView()
    let box = mason.createView(), span = mason.createTextView(type: .Span)
    kept.append(contentsOf: [plain, line, root, box, span])
    plain.append(text: "HHH")
    for view in [box, span] as [any MasonElement] { view.style.display = .InlineBlock }
    box.append(text: "HHH")
    span.append(text: "HHH")
    line.append(text: "HHH ")
    line.addView(box)
    line.addView(span)
    root.addView(plain)
    root.addView(line)
    root.computeWithSize(900, -1)
    root.frame = CGRect(x: 0, y: 0, width: 300, height: CGFloat(root.layout().height) / scale)
    root.layoutIfNeeded()
    [plain, line, box, span].forEach { ($0 as UIView).layoutIfNeeded() }

    XCTAssertEqual(span.layout().height, plain.layout().height, accuracy: 0.5)
    XCTAssertEqual(line.layout().height, plain.layout().height, accuracy: 1)
    let text = inkBottom(CGRect(x: 0, y: 0, width: 20, height: 0), in: root)
    XCTAssertGreaterThan(text, 20)
    XCTAssertEqual(inkBottom(box.convert(box.bounds, to: root), in: root), text, accuracy: 0.5)
    XCTAssertEqual(inkBottom(span.convert(span.bounds, to: root), in: root), text, accuracy: 0.5)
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

  func testAFixedLineHeightIsKeptWhateverTheFont() {
    let mason = NSCMason.shared
    for lineHeight in [18, 19, 20, 21, 22, 30] as [Float] {
      let root = mason.createView()
      let p = mason.createTextView(type: .P)
      p.append(text: "c20")
      p.style.setLineHeight(lineHeight, false)
      root.addView(p)
      root.computeWithSize(400 * NSCMason.scale, 800 * NSCMason.scale)
      XCTAssertEqual(p.node.computedLayout.height / NSCMason.scale, lineHeight, accuracy: 0.5)
    }
  }

  func testMarginsOfInlineTextMakeRoomInTheLine() {
    func end(_ style: (MasonText) -> Void) -> CGFloat {
      let p = paragraph { p in
        p.style.whiteSpace = .NoWrap
        p.append(text: "One ")
        let span = mason.createTextView(type: .Span)
        kept.append(span)
        span.append(text: "two")
        p.addView(span)
        style(span)
        p.append(text: " three")
      }
      // Where the last run is drawn: CoreText can count a run in a line's width and drop it.
      let line = CTLineCreateWithAttributedString(p.engine.buildAttributedString())
      let last = (CTLineGetGlyphRuns(line) as! [CTRun]).last!
      var position = CGPoint.zero
      CTRunGetPositions(last, CFRange(location: 0, length: 1), &position)
      return position.x + CTRunGetTypographicBounds(last, CFRange(location: 0, length: 0), nil, nil, nil)
    }
    let px = Float(10 * NSCMason.scale)
    let plain = end { _ in }
    let spaced = paragraph { p in
      let span = mason.createTextView(type: .Span)
      kept.append(span)
      span.append(text: "two")
      span.style.margin = MasonRect(.Zero, .Points(px), .Zero, .Points(px))
      p.addView(span)
    }
    XCTAssertEqual(TextEngine.plainText(spaced.engine.buildAttributedString()), "two")
    XCTAssertEqual(end { $0.style.marginLeft = .Points(px) }, plain + 10, accuracy: 1)
    XCTAssertEqual(end { $0.style.marginRight = .Points(px) }, plain + 10, accuracy: 1)
    XCTAssertEqual(end { $0.style.margin = MasonRect(.Points(px), .Points(px), .Points(px), .Points(px)) }, plain + 20, accuracy: 1)
    XCTAssertEqual(end { $0.style.setLogicalMargin(blockStart: 0, inlineEnd: px, blockEnd: 0, inlineStart: px) }, plain + 20, accuracy: 1)
    XCTAssertEqual(end { $0.style.marginLeft = .Points(-px) }, plain - 10, accuracy: 1)
    XCTAssertEqual(end { $0.style.display = .InlineBlock; $0.style.marginLeft = .Points(px) }, plain + 10, accuracy: 1)
  }

  func testMarginsOfAnInlineBoxSurroundIt() throws {
    let scale = Float(NSCMason.scale)
    let (boxes, height) = try boxFrames(width: 300, lineHeight: false) { p in
      let node = block(20, 60, in: p, at: 0)
      node.style.margin = MasonRect(.Points(5 * scale), .Points(7 * scale), .Points(9 * scale), .Points(11 * scale))
      return [node]
    }
    XCTAssertEqual(boxes[0].minX, 11, accuracy: 0.5)
    XCTAssertEqual(boxes[0].minY, 5, accuracy: 0.5)
    XCTAssertEqual(boxes[0].width, 20, accuracy: 0.5)
    XCTAssertEqual(height, 74, accuracy: 1)
  }

  func testALoneLineStartsAtTheTopOfATallerBox() throws {
    let scale = Float(NSCMason.scale)
    func baseline(_ height: Float, _ style: (MasonText) -> Void) throws -> CGFloat {
      let p = paragraph(lineHeight: true) { p in
        p.append(text: "Line")
        p.style.size = MasonSize(.Auto, .Points(height * scale))
        style(p)
      }
      _ = inkedPixels(p)
      let origin = try XCTUnwrap(p.engine.drawnLines.first).1
      return p.bounds.height - origin.y
    }
    let alone = try baseline(24) { _ in }
    XCTAssertEqual(try baseline(64) { _ in }, alone, accuracy: 0.5)
    XCTAssertEqual(try baseline(64) { $0.style.display = .Flex; $0.style.alignItems = .Center }, alone + 20, accuracy: 0.5)
    XCTAssertEqual(try baseline(64) { $0.style.display = .Flex; $0.style.alignItems = .End }, alone + 40, accuracy: 0.5)
    XCTAssertEqual(try baseline(64) { $0.style.whiteSpace = .NoWrap }, alone, accuracy: 0.5)
  }
}
