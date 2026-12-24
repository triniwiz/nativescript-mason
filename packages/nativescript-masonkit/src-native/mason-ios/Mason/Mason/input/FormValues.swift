//
//  FormValues.swift
//  Mason
//

import Foundation

/// The values a range takes, from `min`, `max` and `step` as written; an empty or invalid one
/// has HTML's default.
struct RangeScale {
  let min: Double
  let max: Double
  /// 0 for `step="any"`.
  let step: Double

  init(min: String = "", max: String = "", step: String = "") {
    self.min = Self.number(min) ?? 0
    self.max = Self.number(max) ?? 100
    if let value = Self.number(step), value > 0 {
      self.step = value
    } else {
      self.step = step.trimmingCharacters(in: .whitespaces).lowercased() == "any" ? 0 : 1
    }
  }

  /// How far an arrow key moves it.
  var keyStep: Double { step > 0 ? step : (max - min) / 100 }

  static func number(_ css: String) -> Double? {
    guard let value = Double(css.trimmingCharacters(in: .whitespaces)), value.isFinite else { return nil }
    return value
  }

  func snapped(_ value: Double) -> Double {
    guard max > min else { return min }
    let inside = Swift.min(Swift.max(value, min), max)
    guard step > 0 else { return inside }
    let last = ((max - min) / step + 1e-9).rounded(.down)
    return min + Swift.min(((inside - min) / step + 1e-9).rounded(), last) * step
  }

  /// Anything not a number is the midpoint.
  func value(of css: String) -> Double {
    snapped(Self.number(css) ?? min + (max - min) / 2)
  }

  /// As JavaScript writes it, without the error of adding up steps such as 0.1.
  static func text(_ value: Double) -> String {
    var text = String(format: "%.10f", value)
    while text.hasSuffix("0") { text.removeLast() }
    if text.hasSuffix(".") { text.removeLast() }
    return text == "-0" ? "0" : text
  }
}

/// What of `text` fits when it replaces `range`; `maxlength` counts UTF-16 units, -1 is no limit.
func fittingText(_ text: String, replacing range: NSRange, of current: String, maxLength: Int) -> String {
  let added = text as NSString
  let room = max(0, maxLength - ((current as NSString).length - range.length))
  guard maxLength >= 0, added.length > room else { return text }
  // Never half an emoji.
  let end = added.rangeOfComposedCharacterSequence(at: room).location
  return added.substring(to: end)
}

/// A line of a `<select>`'s menu.
struct SelectLine {
  let label: String
  let isTitle: Bool
  let isGrouped: Bool
  let isDisabled: Bool

  /// Lines split by U+001E, each `flags U+001F label`: `g` titles a group, `i` is in one,
  /// `d` is disabled.
  static func parse(_ options: String) -> [SelectLine] {
    guard !options.isEmpty else { return [] }
    return options.split(separator: "\u{1E}", omittingEmptySubsequences: false).map { line in
      let parts = line.split(separator: "\u{1F}", maxSplits: 1, omittingEmptySubsequences: false)
      let flags = parts.count > 1 ? parts[0] : ""
      return SelectLine(
        label: String(parts[parts.count - 1]),
        isTitle: flags.contains("g"),
        isGrouped: flags.contains("i"),
        isDisabled: flags.contains("d")
      )
    }
  }
}
