import XCTest
import CoreText
@testable import Mason

/// A family shipped as one static file per weight (Fonts/, made by
/// tools/scripts/test-fonts/make-weight-fonts.py). Its faces report weight traits on their own
/// scale (ExtraBold 0.6, Black 0.8), as Inter's do, so they must be matched by weight class.
final class FontWeightFaceTests: XCTestCase {

  private static let family = "Mason Weight Test"

  private let mason = NSCMason.shared
  private var kept: [UIView] = []

  override class func setUp() {
    super.setUp()
    guard let dir = Bundle(for: FontWeightFaceTests.self).url(forResource: "Fonts", withExtension: nil),
          let files = try? FileManager.default.contentsOfDirectory(at: dir, includingPropertiesForKeys: nil) else { return }
    for url in files where url.pathExtension == "ttf" {
      CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
    }
  }

  private func font(weight: String, italic: Bool = false) -> CTFont? {
    let text = mason.createTextView(type: .Span)
    kept.append(text)
    text.style.fontFamily = Self.family
    text.style.fontWeight = weight
    if italic { text.style.fontStyle = .Italic }
    guard let font = text.node.getDefaultAttributes()[.font] else { return nil }
    return (font as! CTFont)
  }

  private func faceName(weight: String, italic: Bool = false) -> String? {
    return font(weight: weight, italic: italic).map { CTFontCopyPostScriptName($0) as String }
  }

  func test_fonts_are_registered() {
    let faces = CTFontDescriptorCreateMatchingFontDescriptors(
      CTFontDescriptorCreateWithAttributes([kCTFontFamilyNameAttribute: Self.family] as CFDictionary), nil) as? [CTFontDescriptor]
    XCTAssertEqual(faces?.count, 7)
  }

  func test_each_weight_draws_its_own_file() {
    let expected = [
      "400": "MasonWeightTest-Regular",
      "500": "MasonWeightTest-Medium",
      "600": "MasonWeightTest-SemiBold",
      "700": "MasonWeightTest-Bold",
      "800": "MasonWeightTest-ExtraBold",
      "900": "MasonWeightTest-Black",
    ]
    for (weight, face) in expected {
      XCTAssertEqual(faceName(weight: weight), face, "font-weight \(weight)")
    }
  }

  func test_missing_weights_follow_css_font_matching() {
    // Below 400 the nearest lighter face, else the nearest heavier one.
    XCTAssertEqual(faceName(weight: "100"), "MasonWeightTest-Regular")
    XCTAssertEqual(faceName(weight: "300"), "MasonWeightTest-Regular")
  }

  func test_italic_picks_the_italic_file() {
    XCTAssertEqual(faceName(weight: "400", italic: true), "MasonWeightTest-Italic")
    // The family has no bold italic: the italic face, synthesized bold.
    XCTAssertEqual(faceName(weight: "700", italic: true), "MasonWeightTest-Italic")
  }

  func test_a_semibold_face_is_not_drawn_with_fake_bold() {
    let text = mason.createTextView(type: .Span)
    kept.append(text)
    guard let semibold = font(weight: "600"), let regular = font(weight: "400") else {
      return XCTFail("no font")
    }
    XCTAssertGreaterThanOrEqual(text.engine.faceWeight(semibold), 600)
    XCTAssertLessThan(text.engine.faceWeight(regular), 600)
  }

  func test_a_control_does_not_inherit_the_font() {
    let heading = mason.createTextView(type: .H1), button = mason.createButton()
    let plain = mason.createTextView(type: .Span), bold = mason.createTextView(type: .Span)
    kept += [heading, button, plain, bold]
    heading.style.fontWeight = "bold"
    heading.style.fontStyle = .Italic
    plain.style.fontWeight = "normal"
    for child in [button.node, plain.node, bold.node] { heading.node.appendChild(child) }
    XCTAssertEqual(button.style.resolvedFontWeight, .normal)
    XCTAssertEqual(button.style.resolvedFontStyle, .Normal)
    XCTAssertEqual(plain.style.resolvedFontWeight, .normal)
    XCTAssertEqual(bold.style.resolvedFontWeight, .bold)
  }

  func test_weight_trait_maps_to_css_weights() {
    XCTAssertEqual(cssWeight(trait: UIFont.Weight.regular.rawValue), 400)
    XCTAssertEqual(cssWeight(trait: UIFont.Weight.medium.rawValue), 500)
    XCTAssertEqual(cssWeight(trait: UIFont.Weight.semibold.rawValue), 600)
    XCTAssertEqual(cssWeight(trait: UIFont.Weight.bold.rawValue), 700)
    XCTAssertEqual(cssWeight(trait: UIFont.Weight.heavy.rawValue), 800)
    XCTAssertEqual(cssWeight(trait: UIFont.Weight.black.rawValue), 900)
  }
}
