import XCTest
@testable import Mason

/// CSS `outline` on native views.
final class OutlineTests: XCTestCase {
  private let mason = NSCMason.shared
  private var root: MasonUIView!

  override func setUp() {
    super.setUp()
    root = box(100, 100)
  }

  private func box(_ width: Float, _ height: Float) -> MasonUIView {
    let view = mason.createView()
    view.style.size = MasonSize(.Points(width * NSCMason.scale), .Points(height * NSCMason.scale))
    return view
  }

  private func set(_ view: MasonUIView, _ property: UInt8, _ value: String) {
    XCTAssertTrue(view.style.applyStyle(property, value), value)
  }

  /// "r", "g" or "b" where that channel is full, "." where nothing is drawn, "?" otherwise.
  private func render() -> (Int, Int) -> String {
    root.computeWithSize(100 * NSCMason.scale, 100 * NSCMason.scale)
    root.layoutIfNeeded()
    let format = UIGraphicsImageRendererFormat()
    format.scale = 1
    format.preferredRange = .standard
    let image = UIGraphicsImageRenderer(bounds: root.bounds, format: format).image { root.layer.render(in: $0.cgContext) }
    let data = image.cgImage!.dataProvider!.data!, row = image.cgImage!.bytesPerRow
    let bytes = CFDataGetBytePtr(data)!
    return { x, y in
      let p = y * row + x * 4
      let (b, g, r, a) = (bytes[p], bytes[p + 1], bytes[p + 2], bytes[p + 3])
      if a == 0 { return "." }
      return r > 240 && g < 20 ? "r" : g > 100 && r < 20 && b < 20 ? "g" : b > 240 && r < 20 ? "b" : "?"
    }
  }

  func testDrawsAroundAClippedBoxWithoutTakingSpace() {
    let item = box(20, 20)
    set(item, StyleWrite.Property.MARGIN, "20px")
    item.style.overflow = MasonPoint(.Hidden, .Hidden)
    set(item, StyleWrite.Property.OUTLINE, "4px solid red")
    let next = box(20, 20)
    root.addView(item)
    root.addView(next)
    var at = render()
    XCTAssertEqual(next.frame.minY, 60)
    XCTAssertEqual([at(30, 18), at(18, 30), at(30, 41), at(41, 30)], ["r", "r", "r", "r"])
    XCTAssertEqual([at(30, 14), at(30, 22), at(45, 30)], [".", ".", "."])

    set(item, StyleWrite.Property.OUTLINE_OFFSET, "3px")
    at = render()
    XCTAssertEqual([at(30, 18), at(30, 15)], [".", "r"])
    set(item, StyleWrite.Property.OUTLINE_OFFSET, "-6px")
    at = render()
    XCTAssertEqual([at(30, 18), at(30, 24)], [".", "r"])
    set(item, StyleWrite.Property.OUTLINE_STYLE, "none")
    XCTAssertEqual(render()(30, 24), ".")
  }

  func testPaintsOverTheNextSiblingButUnderAPositionedOne() {
    let item = box(100, 20)
    set(item, StyleWrite.Property.OUTLINE, "4px solid red")
    let next = box(100, 20)
    next.style.backgroundColor = 0xff00_00ff
    let over = box(20, 100)
    over.style.position = .Absolute
    set(over, StyleWrite.Property.INSET, "0 auto auto 0")
    over.style.backgroundColor = 0xff00_8000
    [item, next, over].forEach { root.addView($0) }
    let at = render()
    XCTAssertEqual([at(50, 22), at(50, 30), at(10, 22)], ["r", "b", "g"])
  }

  func testFollowsAPseudoClassAndLeavesWithTheView() {
    let item = box(20, 20)
    set(item, StyleWrite.Property.MARGIN, "20px")
    root.addView(item)
    XCTAssertTrue(item.node.applyPseudoStyle(PseudoState.active.rawValue, Int(StyleWrite.Property.OUTLINE), "4px solid red"))
    MasonNode.markPseudoSet(buf: item.node.preparePseudoBufferRaw(PseudoState.active.rawValue), key: .outline)
    XCTAssertEqual(render()(30, 18), ".")
    item.node.setPseudo(.active, true)
    XCTAssertEqual(render()(30, 18), "r")
    item.removeFromSuperview()
    XCTAssertFalse(root.layer.sublayers?.contains { $0 is MasonOutlineLayer } ?? false)
  }

  func testDoubleAndTwoToneStyles() {
    let item = box(20, 20)
    set(item, StyleWrite.Property.MARGIN, "20px")
    set(item, StyleWrite.Property.OUTLINE, "9px double red")
    root.addView(item)
    var at = render()
    XCTAssertEqual([at(30, 12), at(30, 15), at(30, 18)], ["r", ".", "r"])
    set(item, StyleWrite.Property.OUTLINE_STYLE, "inset")
    at = render()
    XCTAssertEqual([at(30, 15), at(30, 45)], ["?", "r"])
  }
}
