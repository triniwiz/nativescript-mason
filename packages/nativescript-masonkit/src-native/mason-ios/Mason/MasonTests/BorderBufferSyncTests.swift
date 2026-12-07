//
//  BorderBufferSyncTests.swift
//  MasonTests
//
//  Border radii written straight into the style buffer (from JS) reach the
//  renderer when the sync carries the border-radius bit.
//

import XCTest
@testable import Mason

final class BorderBufferSyncTests: XCTestCase {

  private func sync(_ view: MasonUIView, _ state: StateKeys) {
    view.syncStyle(String(state.low), String(state.high))
  }

  private func writeCorner(_ style: MasonStyle, xType: Int, xValue: Int, yType: Int, yValue: Int, type: Int8, value: Float) {
    style.setInt8(xType, type)
    style.setFloat(xValue, value)
    style.setInt8(yType, type)
    style.setFloat(yValue, value)
  }

  func testRadiiWrittenToTheBufferReachTheRenderer() {
    let view = MasonUIView(mason: NSCMason.shared)
    let style = view.style
    style.prepareMut()
    writeCorner(style, xType: StyleKeys.BORDER_RADIUS_TOP_LEFT_X_TYPE, xValue: StyleKeys.BORDER_RADIUS_TOP_LEFT_X_VALUE,
                yType: StyleKeys.BORDER_RADIUS_TOP_LEFT_Y_TYPE, yValue: StyleKeys.BORDER_RADIUS_TOP_LEFT_Y_VALUE, type: 0, value: 12)
    writeCorner(style, xType: StyleKeys.BORDER_RADIUS_TOP_RIGHT_X_TYPE, xValue: StyleKeys.BORDER_RADIUS_TOP_RIGHT_X_VALUE,
                yType: StyleKeys.BORDER_RADIUS_TOP_RIGHT_Y_TYPE, yValue: StyleKeys.BORDER_RADIUS_TOP_RIGHT_Y_VALUE, type: 1, value: 0.5)
    sync(view, .borderRadius)

    let radius = style.mBorderRender.radius
    XCTAssertEqual(radius.topLeft.horizontal, .Points(12))
    XCTAssertEqual(radius.topLeft.vertical, .Points(12))
    XCTAssertEqual(radius.topRight.horizontal, .Percent(0.5))
    XCTAssertEqual(radius.bottomRight, .zero)
    XCTAssertEqual(radius.bottomLeft, .zero)
    XCTAssertTrue(style.mBorderRender.hasRadii())
  }

  func testARadiusWriteKeepsTheCornerShape() {
    let view = MasonUIView(mason: NSCMason.shared)
    let style = view.style
    style.cornerShapeTopLeft = "scoop"
    style.prepareMut()
    writeCorner(style, xType: StyleKeys.BORDER_RADIUS_TOP_LEFT_X_TYPE, xValue: StyleKeys.BORDER_RADIUS_TOP_LEFT_X_VALUE,
                yType: StyleKeys.BORDER_RADIUS_TOP_LEFT_Y_TYPE, yValue: StyleKeys.BORDER_RADIUS_TOP_LEFT_Y_VALUE, type: 0, value: 10)
    sync(view, .borderRadius)

    XCTAssertEqual(style.mBorderRender.radius.topLeft.horizontal, .Points(10))
    XCTAssertEqual(style.mBorderRender.radius.topLeft.exponent, -1)
  }

  func testZeroRadiiLeaveNoRadii() {
    let view = MasonUIView(mason: NSCMason.shared)
    let style = view.style
    style.borderRadius = "8"
    XCTAssertTrue(style.mBorderRender.hasRadii())
    style.prepareMut()
    for (xType, xValue, yType, yValue) in [
      (StyleKeys.BORDER_RADIUS_TOP_LEFT_X_TYPE, StyleKeys.BORDER_RADIUS_TOP_LEFT_X_VALUE, StyleKeys.BORDER_RADIUS_TOP_LEFT_Y_TYPE, StyleKeys.BORDER_RADIUS_TOP_LEFT_Y_VALUE),
      (StyleKeys.BORDER_RADIUS_TOP_RIGHT_X_TYPE, StyleKeys.BORDER_RADIUS_TOP_RIGHT_X_VALUE, StyleKeys.BORDER_RADIUS_TOP_RIGHT_Y_TYPE, StyleKeys.BORDER_RADIUS_TOP_RIGHT_Y_VALUE),
      (StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_X_TYPE, StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_X_VALUE, StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_Y_TYPE, StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_Y_VALUE),
      (StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_X_TYPE, StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_X_VALUE, StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_Y_TYPE, StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_Y_VALUE),
    ] {
      writeCorner(style, xType: xType, xValue: xValue, yType: yType, yValue: yValue, type: 0, value: 0)
    }
    sync(view, .borderRadius)
    XCTAssertFalse(style.mBorderRender.hasRadii())
  }

  // white-space is bit 63, so a low half carrying it is negative as a signed
  // 64-bit value; the sync must still reach the text, not be dropped.
  private func textRestyledAfterSync(_ sync: (MasonText, StateKeys) -> Void) -> Bool {
    let textView = MasonText(mason: NSCMason.shared)
    textView.engine.textContent = "hello world"
    guard let tn = textView.node.children.first as? MasonTextNode else { return false }
    _ = tn.attributed()
    XCTAssertFalse(tn.attributesStale)
    sync(textView, StateKeys.whiteSpace.union(.color))
    return tn.attributesStale
  }

  func testPartsSyncCarriesBit63() {
    XCTAssertTrue(textRestyledAfterSync { view, state in
      view.syncStyleParts(Int32(truncatingIfNeeded: state.low), Int32(truncatingIfNeeded: state.low >> 32),
                          Int32(truncatingIfNeeded: state.high), Int32(truncatingIfNeeded: state.high >> 32))
    })
  }

  func testStringSyncAcceptsANegativeLowHalf() {
    XCTAssertTrue(textRestyledAfterSync { view, state in
      view.syncStyle(String(Int64(bitPattern: state.low)), String(Int64(bitPattern: state.high)))
    })
  }

  // Box shorthands parsed by mason-core straight into the buffer.

  func testShorthandSidesFollowTheShorthandOrder() {
    let view = MasonUIView(mason: NSCMason.shared)
    let style = view.style
    let scale = NSCMason.scale
    style.paddingCss = "1px 10% 3px"
    XCTAssertEqual(style.padding.top, .Points(1 * scale))
    XCTAssertEqual(style.padding.right, .Percent(0.1))
    XCTAssertEqual(style.padding.bottom, .Points(3 * scale))
    XCTAssertEqual(style.padding.left, .Percent(0.1))
    style.marginCss = "auto 4px"
    XCTAssertEqual(style.margin.top, .Auto)
    XCTAssertEqual(style.margin.left, .Points(4 * scale))
    style.marginCss = "1px red"
    XCTAssertEqual(style.margin.left, .Points(4 * scale), "an invalid value is ignored whole")
    withExtendedLifetime(view) {}
  }

  func testBorderShorthandFillsLeftOutParts() {
    let view = MasonUIView(mason: NSCMason.shared)
    let style = view.style
    let scale = NSCMason.scale
    style.border = "2px dashed red"
    XCTAssertEqual(style.mBorderTop.width, .Points(2 * scale))
    XCTAssertEqual(style.mBorderLeft.style, .dashed())
    XCTAssertEqual(style.mBorderBottom.argb, 0xFFFF0000)
    XCTAssertEqual(style.border, "2px dashed red")
    style.borderLeft = "thick"
    XCTAssertEqual(style.mBorderLeft.width, .Points(5 * scale))
    XCTAssertEqual(style.mBorderLeft.style, .solid)
    XCTAssertEqual(style.mBorderLeft.argb, 0xFF000000)
    XCTAssertEqual(style.mBorderRight.style, .dashed())
    withExtendedLifetime(view) {}
  }

  func testRadiusShorthandKeepsCornerShape() {
    let view = MasonUIView(mason: NSCMason.shared)
    let style = view.style
    let scale = NSCMason.scale
    style.cornerShape = "squircle bevel"
    style.borderRadius = "4px 50% / 2px"
    XCTAssertEqual(style.mBorderRender.radius.topLeft.horizontal, .Points(4 * scale))
    XCTAssertEqual(style.mBorderRender.radius.topLeft.vertical, .Points(2 * scale))
    XCTAssertEqual(style.mBorderRender.radius.topRight.horizontal, .Percent(0.5))
    XCTAssertEqual(style.cornerShapeTopLeft, "squircle")
    XCTAssertEqual(style.cornerShapeTopRight, "bevel")
    style.cornerShapeBottomRight = "superellipse(3)"
    XCTAssertEqual(style.cornerShapeBottomRight, "superellipse(3)")
    withExtendedLifetime(view) {}
  }

  func testTextDecorationShorthandAndLonghands() {
    let view = MasonUIView(mason: NSCMason.shared)
    let style = view.style
    style.setTextDecoration("underline line-through wavy red")
    XCTAssertEqual(style.textDecorationLine, "underline line-through")
    XCTAssertEqual(style.decorationStyle, .Wavy)
    XCTAssertEqual(style.decorationColor, 0xFFFF0000)
    style.textDecorationStyle = "dotted"
    style.textDecorationStyle = "squiggly"
    XCTAssertEqual(style.decorationStyle, .Dotted, "an invalid value is ignored")
    style.textDecorationColor = "currentColor"
    XCTAssertEqual(style.textDecorationColor, "currentcolor")
    style.setTextDecoration("dashed")
    XCTAssertEqual(style.textDecorationLine, "none", "omitted parts reset")
    withExtendedLifetime(view) {}
  }

  func testBorderSideLists() {
    let view = MasonUIView(mason: NSCMason.shared)
    let style = view.style
    style.setBorderColor("red green blue")
    XCTAssertEqual(style.mBorderTop.argb, 0xFFFF0000)
    XCTAssertEqual(style.mBorderLeft.argb, 0xFF008000)
    XCTAssertEqual(style.mBorderBottom.argb, 0xFF0000FF)
    style.applyStyle(StyleWrite.Property.BORDER_STYLE, "solid dashed")
    XCTAssertEqual(style.mBorderRight.style, .dashed())
    style.applyStyle(StyleWrite.Property.BORDER_WIDTH, "thin")
    XCTAssertEqual(style.mBorderTop.width, .Points(NSCMason.scale))
    withExtendedLifetime(view) {}
  }

  func testPositionsAndTextValues() {
    let view = MasonUIView(mason: NSCMason.shared)
    let style = view.style
    let scale = NSCMason.scale
    XCTAssertTrue(style.applyCss(Int(StyleWrite.Property.TRANSFORM_ORIGIN), "bottom right"))
    XCTAssertEqual(style.transformOrigin.x, .Percent(1))
    XCTAssertTrue(style.applyCss(Int(StyleWrite.Property.TRANSFORM_ORIGIN), "5px 25% 2px"))
    XCTAssertEqual(style.transformOrigin.x, .Points(5 * scale))
    XCTAssertFalse(style.applyCss(Int(StyleWrite.Property.TRANSFORM_ORIGIN), "left right"))
    XCTAssertTrue(style.applyCss(Int(StyleWrite.Property.TEXT_INDENT), "2px hanging"))
    XCTAssertEqual(style.textIndent, .Points(2 * scale))
    style.fontVariantNumericString = "slashed-zero tabular-nums"
    XCTAssertEqual(style.fontVariantNumericString, "tabular-nums slashed-zero")
    style.fontVariantNumericString = "lining-nums oldstyle-nums"
    XCTAssertEqual(style.fontVariantNumericString, "tabular-nums slashed-zero", "an invalid value is ignored")
    withExtendedLifetime(view) {}
  }

  func testPseudoBufferGetsTheValue() {
    let view = MasonUIView(mason: NSCMason.shared)
    let hover = UInt16(PseudoState.hover.rawValue)
    XCTAssertTrue(view.node.applyPseudoStyle(hover, Int(StyleWrite.Property.TEXT_INDENT), "3px"))
    let pseudo = view.node.preparePseudoBuffer(hover)
    XCTAssertEqual(pseudo.bytes.loadUnaligned(fromByteOffset: StyleKeys.TEXT_INDENT, as: Float.self), 3 * NSCMason.scale)
    XCTAssertEqual(view.style.getFloat(StyleKeys.TEXT_INDENT), 0)
    withExtendedLifetime(view) {}
  }

  func testImgObjectPosition() {
    let img = NSCMason.shared.createImageView()
    UIGraphicsBeginImageContextWithOptions(CGSize(width: 10, height: 10), true, 1)
    img.image = UIGraphicsGetImageFromCurrentImageContext()
    UIGraphicsEndImageContext()
    img.style.objectFit = .None
    img.frame = CGRect(x: 0, y: 0, width: 100, height: 50)
    func origin(_ css: String?) -> CGPoint {
      if let css { img.style.applyCss(Int(StyleWrite.Property.OBJECT_POSITION), css) }
      img.masonLayer.setNeedsLayout()
      img.masonLayer.layoutIfNeeded()
      return img.masonLayer.contentsLayer.frame.origin
    }
    let unit = 10 / img.masonLayer.contentsLayer.contentsScale
    func check(_ css: String?, _ x: CGFloat, _ y: CGFloat, _ message: String = "") {
      let p = origin(css)
      XCTAssertEqual(p.x, x, accuracy: 0.001, message)
      XCTAssertEqual(p.y, y, accuracy: 0.001, message)
    }
    check(nil, (100 - unit) / 2, (50 - unit) / 2, "centred when unset")
    check("right 4px", 100 - unit, 4)
    check("left 50%", 0, (50 - unit) / 2)
  }
}
