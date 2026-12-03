import XCTest
@testable import Mason

/// An inline element with only text styles is part of its parent's text: it shares the line's
/// baseline. Only a box-like style (a background image, padding, a border, a size) makes it an
/// atomic inline box.
final class NestedSpanFlattenTests: XCTestCase {

  private let mason = NSCMason.shared
  private var kept: [UIView] = []

  private func span(_ text: String, _ build: (MasonText) -> Void = { _ in }) -> MasonText {
    let span = mason.createTextView(type: .Span)
    kept.append(span)
    span.append(text: text)
    build(span)
    return span
  }

  /// `<div><span>Verified since: <span style="font-weight:bold">Hxgy</span> Hxgy</span></div>`
  private func layout(_ inner: MasonText) -> MasonText {
    let root = mason.createView()
    kept.append(root)
    let outer = span("Verified since: ")
    outer.append(inner)
    outer.append(text: " Hxgy")
    root.append(outer)
    root.compute(400, -1)
    return outer
  }

  func test_unstyled_span_reports_no_background_image() {
    let inner = span("Hxgy")
    XCTAssertTrue(inner.style.mBackground.layers.isEmpty)
  }

  func test_bold_nested_span_is_flattened_into_the_parent_text() {
    let inner = span("Hxgy") { $0.style.fontWeight = "bold" }
    let outer = layout(inner)
    XCTAssertTrue(outer.engine.shouldFlattenTextContainer(inner))
    let drawn = outer.engine.buildAttributedString()
    XCTAssertFalse(drawn.string.contains("\u{FFFC}"), "got \(drawn.string.debugDescription)")
    XCTAssertTrue(drawn.string.contains("Verified since: Hxgy Hxgy"), "got \(drawn.string.debugDescription)")
  }

  func test_flattened_span_keeps_its_own_font() {
    let inner = span("Hxgy") { $0.style.fontWeight = "bold" }
    let outer = layout(inner)
    let drawn = outer.engine.buildAttributedString()
    let start = (drawn.string as NSString).range(of: "Hxgy").location
    let font = drawn.attribute(.font, at: start, effectiveRange: nil) as! CTFont
    XCTAssertTrue(CTFontGetSymbolicTraits(font).contains(.traitBold))
  }

  func test_background_color_still_flattens() {
    let inner = span("Hxgy") { $0.style.backgroundColor = 0xFFFFEE00 }
    let outer = layout(inner)
    XCTAssertTrue(outer.engine.shouldFlattenTextContainer(inner))
  }

  func test_background_image_makes_an_inline_box() {
    let inner = span("Hxgy") { $0.style.backgroundImage = "linear-gradient(red, blue)" }
    let outer = layout(inner)
    XCTAssertFalse(inner.style.mBackground.layers.isEmpty)
    XCTAssertFalse(outer.engine.shouldFlattenTextContainer(inner))
    XCTAssertTrue(outer.engine.buildAttributedString().string.contains("\u{FFFC}"))
  }
}
