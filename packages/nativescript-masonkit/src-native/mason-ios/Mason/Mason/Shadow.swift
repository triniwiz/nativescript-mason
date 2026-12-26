//
//  Shadow.swift
//  Mason
//
//  Created by Osei Fortune on 21/12/2025.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif


struct TextShadow {
  let offsetX: CGFloat
  let offsetY: CGFloat
  let blurRadius: CGFloat
  let color: UIColor

  /// The offset Core Graphics takes: its y axis is the screen's, up in AppKit and down in UIKit.
  var cgOffset: CGSize {
#if canImport(UIKit)
    return CGSize(width: offsetX, height: offsetY)
#else
    return CGSize(width: offsetX, height: -offsetY)
#endif
  }

  /// How far `shadows` reach past the glyphs on each side, blur included.
  static func outsets(_ shadows: [TextShadow]) -> UIEdgeInsets {
    var out = UIEdgeInsets.zero
    for s in shadows {
      let blur = ceil(s.blurRadius * 2)
      out.left = max(out.left, blur - s.offsetX)
      out.right = max(out.right, blur + s.offsetX)
      out.top = max(out.top, blur - s.offsetY)
      out.bottom = max(out.bottom, blur + s.offsetY)
    }
    return out
  }

  /// Paints `draw` once per shadow, last shadow first so the first ends up on top as in CSS,
  /// the same way `TextEngine` paints text-shadow. The caller paints the text itself afterwards.
  static func paint(_ shadows: [TextShadow], in context: CGContext, _ draw: () -> Void) {
    for s in shadows.reversed() {
      context.saveGState()
      context.setShadow(offset: s.cgOffset, blur: s.blurRadius, color: s.color.cgColor)
      draw()
      context.restoreGState()
    }
  }

#if canImport(UIKit)
  /// One shadow as a text attribute, for text views that take a single shadow.
  var nsShadow: NSShadow {
    let shadow = NSShadow()
    shadow.shadowOffset = CGSize(width: offsetX, height: offsetY)
    shadow.shadowBlurRadius = blurRadius
    shadow.shadowColor = color
    return shadow
  }
#endif
}

struct BoxShadow: Hashable {
  let offsetX: CGFloat
  let offsetY: CGFloat
  let blurRadius: CGFloat
  let spreadRadius: CGFloat
  let color: UIColor
  let inset: Bool
  
  func hash(into hasher: inout Hasher) {
    hasher.combine(offsetX)
    hasher.combine(offsetY)
    hasher.combine(blurRadius)
    hasher.combine(spreadRadius)
    hasher.combine(inset)
    // Hash color by its RGBA components
    var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
    color.getRGBA(&r, &g, &b, &a)
    hasher.combine(r)
    hasher.combine(g)
    hasher.combine(b)
    hasher.combine(a)
  }
  
  static func == (lhs: BoxShadow, rhs: BoxShadow) -> Bool {
    var lr: CGFloat = 0, lg: CGFloat = 0, lb: CGFloat = 0, la: CGFloat = 0
    var rr: CGFloat = 0, rg: CGFloat = 0, rb: CGFloat = 0, ra: CGFloat = 0
    lhs.color.getRGBA(&lr, &lg, &lb, &la)
    rhs.color.getRGBA(&rr, &rg, &rb, &ra)
    return lhs.offsetX == rhs.offsetX &&
           lhs.offsetY == rhs.offsetY &&
           lhs.blurRadius == rhs.blurRadius &&
           lhs.spreadRadius == rhs.spreadRadius &&
           lhs.inset == rhs.inset &&
           lr == rr && lg == rg && lb == rb && la == ra
  }
}

enum ShadowParser {
  private static let unitNames = ["px", "%", "em", "rem", "vw", "vh", "vmin", "vmax", "dppx"]

  /// Shadows in points; `text` parses `text-shadow`. An invalid value is no shadows.
  private static func decode<T>(style: MasonStyle, value: String, text: Bool,
                                _ make: (_ length: (Int, Int) -> CGFloat, _ inset: Bool, _ color: UIColor) -> T) -> [T] {
    if value.isEmpty { return [] }
    return BackgroundBufferReader.read(mason_css_parse_shadows(value, text)) { raw -> [T] in
      typealias S = ShadowBuffer.Shadow
      guard raw.count >= ShadowBuffer.Header.STRIDE else { return [] }
      func u8(_ at: Int) -> UInt8 { raw.load(fromByteOffset: at, as: UInt8.self) }
      func u32(_ at: Int) -> UInt32 { UInt32(littleEndian: raw.loadUnaligned(fromByteOffset: at, as: UInt32.self)) }
      let em = style.resolvedFontSize
      let current = UIColor.colorFromARGB(style.resolvedColor)
      return (0..<Int(u32(ShadowBuffer.Header.COUNT))).map { i in
        let r = ShadowBuffer.Header.STRIDE + i * S.STRIDE
        let length = { (unitAt: Int, valueAt: Int) -> CGFloat in
          let unit = u8(r + unitAt)
          let v = Float(bitPattern: u32(r + valueAt))
          if unit == BackgroundBuffer.Unit.DPPX { return CGFloat(v / NSCMason.scale) }
          let name = Int(unit) < unitNames.count ? unitNames[Int(unit)] : nil
          return CGFloat(cssPxForUnit(v, name, em))
        }
        let flags = u8(r + S.FLAGS)
        let color = flags & ShadowBuffer.Flag.CURRENT_COLOR != 0 ? current : UIColor.colorFromARGB(u32(r + S.ARGB))
        return make(length, flags & ShadowBuffer.Flag.INSET != 0, color)
      }
    } ?? []
  }

  static func parseTextShadow(style: MasonStyle, value: String) -> [TextShadow] {
    decode(style: style, value: value, text: true) { length, _, color in
      typealias S = ShadowBuffer.Shadow
      return TextShadow(offsetX: length(S.X_UNIT, S.X), offsetY: length(S.Y_UNIT, S.Y),
                        blurRadius: length(S.BLUR_UNIT, S.BLUR), color: color)
    }
  }

  /// CSS `box-shadow`: `inset? <x> <y> <blur>? <spread>? <color>?`, comma separated.
  static func parseBoxShadow(style: MasonStyle, value: String) -> [BoxShadow] {
    decode(style: style, value: value, text: false) { length, inset, color in
      typealias S = ShadowBuffer.Shadow
      return BoxShadow(offsetX: length(S.X_UNIT, S.X), offsetY: length(S.Y_UNIT, S.Y), blurRadius: length(S.BLUR_UNIT, S.BLUR),
                       spreadRadius: length(S.SPREAD_UNIT, S.SPREAD), color: color, inset: inset)
    }
  }
}
