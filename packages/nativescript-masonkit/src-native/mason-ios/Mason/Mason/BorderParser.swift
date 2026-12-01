//
//  BorderParser.swift
//  Mason
//
//  Created by Osei Fortune on 25/11/2025.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

// MARK: - Parsing


private let cssNames = [
  "none",
  "hidden",
  "dotted",
  "dashed",
  "solid",
  "double",
  "groove",
  "ridge",
  "inset",
  "outset"
]

// `px` is a CSS pixel (the same size as a dip), matching the web; `dppx` is the
// escape hatch for a literal device pixel.
private let lengthUnits: Set<String> = ["dppx", "px", "%", "dip", "rem", "em", "vmin", "vmax", "vw", "vh", "pt"]

/// Splits a trimmed length token into its number and unit without a regex.
/// Grammar: `-?(\d*\.\d+|\d+\.\d*|\d+)([eE][+-]?\d+)?<unit>?;?`. An `e` only
/// starts an exponent when digits follow, so `2em` stays 2 + `em`.
private func scanLengthToken(_ value: String) -> (number: Double?, unit: String?)? {
  var v = value
  return v.withUTF8 { b -> (number: Double?, unit: String?)? in
    let n = b.count
    var i = 0
    if i < n && b[i] == UInt8(ascii: "-") { i += 1 }
    var digits = 0
    while i < n && b[i] >= 48 && b[i] <= 57 { i += 1; digits += 1 }
    if i < n && b[i] == UInt8(ascii: ".") {
      i += 1
      while i < n && b[i] >= 48 && b[i] <= 57 { i += 1; digits += 1 }
    }
    if digits == 0 { return nil }
    if i < n && (b[i] == UInt8(ascii: "e") || b[i] == UInt8(ascii: "E")) {
      var j = i + 1
      if j < n && (b[j] == UInt8(ascii: "+") || b[j] == UInt8(ascii: "-")) { j += 1 }
      let expStart = j
      while j < n && b[j] >= 48 && b[j] <= 57 { j += 1 }
      if j > expStart { i = j }
    }
    let numberEnd = i
    var end = n
    if end > numberEnd && b[end - 1] == UInt8(ascii: ";") { end -= 1 }
    var unit: String? = nil
    if end > numberEnd {
      let u = String(decoding: UnsafeBufferPointer(rebasing: b[numberEnd..<end]), as: UTF8.self)
      guard lengthUnits.contains(u) else { return nil }
      unit = u
    }
    let number = Double(String(decoding: UnsafeBufferPointer(rebasing: b[0..<numberEnd]), as: UTF8.self))
    return (number, unit)
  }
}

/// 1pt = 1/72in and 1 CSS px = 1/96in, so a point is 96/72 CSS px.
private let pxPerPt: Float = 96.0 / 72.0

/// CSS px for one length token, before the density multiply. `em` resolves
/// against `emBasis` (the element's own font size) when given, else the root
/// font size — matching `tokenToDevicePx` in style.ts.
func cssPxForUnit(_ num: Float, _ unit: String?, _ emBasis: Float?) -> Float {
  switch unit {
  case "rem": return num * NSCMason.rootFontSize
  case "em": return num * ((emBasis ?? 0) > 0 ? emBasis! : NSCMason.rootFontSize)
  case "pt": return num * pxPerPt
  // viewportSize walks the scenes' windows, so only viewport units read it.
  case "vw": return (num / 100) * Float(NSCMason.viewportSize.width)
  case "vh": return (num / 100) * Float(NSCMason.viewportSize.height)
  case "vmin":
    let viewport = NSCMason.viewportSize
    return (num / 100) * Float(min(viewport.width, viewport.height))
  case "vmax":
    let viewport = NSCMason.viewportSize
    return (num / 100) * Float(max(viewport.width, viewport.height))
  default: return num
  }
}

// Swift port of parseLengthPercentage
func parseLengthPercentage(_ value: String, scale: Float = NSCMason.scale) -> MasonLengthPercentage? {
  let v = value.trimmingCharacters(in: .whitespacesAndNewlines)
  guard let (parsed, unit) = scanLengthToken(v) else {
    return nil
  }
  // Clamp values that exceed a practical maximum (e.g. Float.MAX_VALUE from
  // calc(infinity*1px) evaluated by NS's CSS parser) to avoid overflow.
  let rawNum = Float(parsed ?? 0)
  let num = max(-9999, min(9999, rawNum))

  switch unit {
  case "dppx": return .Points(num)
  case "%": return .Percent(rawNum / 100)  // percentages don't overflow so use rawNum
  default:
    guard parsed != nil else { return nil }
    return .Points(cssPxForUnit(num, unit, nil) * scale)
  }
}


func parseLengthPercentageAuto(_ value: String, scale: Float = NSCMason.scale) -> MasonLengthPercentageAuto? {
  let v = value.trimmingCharacters(in: .whitespacesAndNewlines)
  // "auto" has no numeric part, so scanLengthToken (which needs a digit)
  // can never accept it; check it separately.
  if v == "auto" { return .Auto }
  guard let (parsed, unit) = scanLengthToken(v) else {
    return nil
  }
  let num = Float(parsed ?? 0)

  switch unit {
  case "dppx": return .Points(num)
  case "%": return .Percent(num / 100)
  default:
    guard parsed != nil else { return nil }
    return .Points(cssPxForUnit(num, unit, nil) * scale)
  }
}


func parseLength(_ style: MasonStyle, _ value: String, scale: Float = NSCMason.scale, resolve: Bool = false) -> Float? {
  let v = value.trimmingCharacters(in: .whitespacesAndNewlines)
  guard let (parsed, unit) = scanLengthToken(v) else {
    return nil
  }
  let num = Float(parsed ?? 0)
  
  
  switch unit {
  case "dppx": return num
  case "%": return 0
  case "px", "dip":
    if resolve {
      return num
    }
    return num * scale
  default:
    guard parsed != nil else { return nil }
    // This one has a style in hand, so `em` can use the element's own font size.
    let px = cssPxForUnit(num, unit, style.resolvedFontSize)
    return resolve ? px : px * scale
  }
}

// Split regex
private let splitRegex = try! NSRegularExpression(pattern: "\\s+", options: [])

/// Split on top-level whitespace but preserve parentheses groups (e.g. "rgba(0, 1, 2)").
func splitTopLevelWhitespace(_ input: String) -> [String] {
  var result: [String] = []
  var current = ""
  var depth = 0
  for ch in input {
    if ch == "(" { depth += 1; current.append(ch); continue }
    if ch == ")" { depth = max(0, depth - 1); current.append(ch); continue }

    if ch.isWhitespace && depth == 0 {
      let trimmed = current.trimmingCharacters(in: .whitespacesAndNewlines)
      if !trimmed.isEmpty { result.append(trimmed) }
      current = ""
    } else {
      current.append(ch)
    }
  }
  let finalTrim = current.trimmingCharacters(in: .whitespacesAndNewlines)
  if !finalTrim.isEmpty { result.append(finalTrim) }
  return result
}


// MARK: - Parsing


extension CSSBorderRenderer {
  
  /// Rebuilds the radius struct from the style buffer, for radii written from JS.
  static func syncBorderRadiusFromBuffer(_ style: MasonStyle) {
    func length(_ value: Int, _ type: Int) -> MasonLengthPercentage {
      let v = style.getFloat(value)
      let t = Int(style.getInt8(type))
      if v == 0 { return .Zero }
      return MasonLengthPercentage.fromValueType(v, t) ?? .Zero
    }
    func corner(_ xType: Int, _ xValue: Int, _ yType: Int, _ yValue: Int, _ exp: Int) -> CornerRadius {
      let e = style.getFloat(exp)
      return CornerRadius(horizontal: length(xValue, xType), vertical: length(yValue, yType), exponent: e.isNaN ? 1 : CGFloat(e))
    }
    let render = style.mBorderRender
    render.radius.topLeft = corner(StyleKeys.BORDER_RADIUS_TOP_LEFT_X_TYPE, StyleKeys.BORDER_RADIUS_TOP_LEFT_X_VALUE,
                                   StyleKeys.BORDER_RADIUS_TOP_LEFT_Y_TYPE, StyleKeys.BORDER_RADIUS_TOP_LEFT_Y_VALUE,
                                   StyleKeys.BORDER_RADIUS_TOP_LEFT_EXPONENT)
    render.radius.topRight = corner(StyleKeys.BORDER_RADIUS_TOP_RIGHT_X_TYPE, StyleKeys.BORDER_RADIUS_TOP_RIGHT_X_VALUE,
                                    StyleKeys.BORDER_RADIUS_TOP_RIGHT_Y_TYPE, StyleKeys.BORDER_RADIUS_TOP_RIGHT_Y_VALUE,
                                    StyleKeys.BORDER_RADIUS_TOP_RIGHT_EXPONENT)
    render.radius.bottomRight = corner(StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_X_TYPE, StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_X_VALUE,
                                       StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_Y_TYPE, StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_Y_VALUE,
                                       StyleKeys.BORDER_RADIUS_BOTTOM_RIGHT_EXPONENT)
    render.radius.bottomLeft = corner(StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_X_TYPE, StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_X_VALUE,
                                      StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_Y_TYPE, StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_Y_VALUE,
                                      StyleKeys.BORDER_RADIUS_BOTTOM_LEFT_EXPONENT)
    render.invalidateCache()
  }

  // corner-shape stores the CSS superellipse parameter K per corner: round 1, squircle 2, bevel 0,
  // scoop -1, notch -infinity, square infinity, or superellipse(K).

  static func exponentToCornerShapeToken(_ exponent: Float) -> String {
    switch exponent {
    case 1.0: return "round"
    case 2.0: return "squircle"
    case 0.0: return "bevel"
    case -1.0: return "scoop"
    case -.infinity: return "notch"
    case .infinity: return "square"
    default:
      return exponent == exponent.rounded() && abs(exponent) < 1e6 ? "superellipse(\(Int(exponent)))" : "superellipse(\(exponent))"
    }
  }

}
