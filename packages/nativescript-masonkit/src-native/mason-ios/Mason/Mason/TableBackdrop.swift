//
//  TableBackdrop.swift
//  Mason
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

extension MasonStyle {
  /// A row, a row group or a column of a table.
  var isTableTrack: Bool {
    let part = getInt8(StyleKeys.TABLE_PART)
    return part > StyleKeys.TABLE_PART_TABLE && part != StyleKeys.TABLE_PART_CELL && part != StyleKeys.TABLE_PART_CAPTION
  }

  /// Where a row, a row group or a column paints its background when its table has space between
  /// the cells, which also leaves its border out. `nil` when it paints all of its box.
  func tableBackdrop() -> [CGRect]? {
    guard isTableTrack, let mason = node.mason.nativePtr, let ptr = node.nativePtr else { return nil }
    var values = [Float](repeating: 0, count: 64)
    var count = Int(mason_node_table_backdrop(mason, ptr, &values, UInt(values.count / 4)))
    if count < 0 { return nil }
    if count * 4 > values.count {
      values = [Float](repeating: 0, count: count * 4)
      count = min(count, Int(mason_node_table_backdrop(mason, ptr, &values, UInt(count))))
    }
    let scale = CGFloat(NSCMason.scale)
    return (0..<max(count, 0)).map { i in
      let at = values[(i * 4)..<(i * 4 + 4)].map { CGFloat($0) / scale }
      return CGRect(x: at[0], y: at[1], width: at[2], height: at[3])
    }
  }

  /// Draws the background behind the cells; false when the box draws as any other.
  func drawTableBackdrop(on view: UIView, in context: CGContext) -> Bool {
    guard let cells = tableBackdrop() else { return false }
    context.saveGState()
    context.clip(to: cells)
    if !cells.isEmpty { mBackground.draw(on: view, in: context, rect: view.bounds) }
    context.restoreGState()
    return true
  }
}
