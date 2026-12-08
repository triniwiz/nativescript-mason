//
//  MasonLayout.swift
//  Mason
//
//  Created by Osei Fortune on 28/11/2022.
//

import Foundation
import simd

// MARK: - Internal Flat Layout Tree (Swift-only)

public final class MasonLayoutTree {
  // Node order
  var order: [Int] = []
  
  // Geometry: x, y, width, height
  var frames: [SIMD4<Float>] = []
  
  // Borders, Margins, Paddings: top, right, bottom, left
  var borders: [SIMD4<Float>] = []
  var margins: [SIMD4<Float>] = []
  var paddings: [SIMD4<Float>] = []
  
  // Content & Scrollbar sizes: width, height
  var contentSizes: [SIMD2<Float>] = []
  var scrollbarSizes: [SIMD2<Float>] = []
  
  // Children indices
  var childStart: [Int] = []
  var childCount: [Int] = []
  var childIndices: [Int] = []
  
  public var nodeCount: Int { frames.count }
  
  public init() {}
  
  // MARK: - Parsing from [Float] array
  
  public func fromFloatArray(_ args: [Float]) {
    reset()
    var arrayIndex = 0

    // DFS stack: (nodeIndex, remainingChildren)
    var stack: [(Int, Int)] = []

    while arrayIndex < args.count {
      let nodeOrder = Int(args[arrayIndex]); arrayIndex += 1
      let x = args[arrayIndex]; arrayIndex += 1
      let y = args[arrayIndex]; arrayIndex += 1
      let width = args[arrayIndex]; arrayIndex += 1
      let height = args[arrayIndex]; arrayIndex += 1

      frames.append(SIMD4<Float>(x, y, width, height))

      borders.append(SIMD4<Float>(args[arrayIndex], args[arrayIndex + 1], args[arrayIndex + 2], args[arrayIndex + 3]))
      arrayIndex += 4
      margins.append(SIMD4<Float>(args[arrayIndex], args[arrayIndex + 1], args[arrayIndex + 2], args[arrayIndex + 3]))
      arrayIndex += 4
      paddings.append(SIMD4<Float>(args[arrayIndex], args[arrayIndex + 1], args[arrayIndex + 2], args[arrayIndex + 3]))
      arrayIndex += 4

      contentSizes.append(SIMD2<Float>(args[arrayIndex], args[arrayIndex + 1]))
      arrayIndex += 2
      scrollbarSizes.append(SIMD2<Float>(args[arrayIndex], args[arrayIndex + 1]))
      arrayIndex += 2

      let childrenCountNode = Int(args[arrayIndex]); arrayIndex += 1
      let nodeIndex = order.count

      order.append(nodeOrder)
      childStart.append(childIndices.count)
      childCount.append(childrenCountNode)

      // Reserve slots for this node's children (filled as we encounter them)
      for _ in 0..<childrenCountNode {
        childIndices.append(0)
      }

      // Register this node as the next child of the parent on the stack
      if let last = stack.last {
        let parentIndex = last.0
        let parentStart = childStart[parentIndex]
        let parentTotal = childCount[parentIndex]
        let parentRemaining = last.1
        let slot = parentStart + (parentTotal - parentRemaining)
        childIndices[slot] = nodeIndex
      }

      // Pop completed parents
      if !stack.isEmpty {
        stack[stack.count - 1].1 -= 1
        while let last = stack.last, last.1 == 0 {
          stack.removeLast()
        }
      }

      // Push this node if it has children
      if childrenCountNode > 0 {
        stack.append((nodeIndex, childrenCountNode))
      }
    }
  }

  // MARK: - Parsing from UnsafePointer<Float>
  
  public func fromFloatPointer(_ ptr: UnsafePointer<Float>, count: Int) {
    reset()
    var array = ptr
    let end = ptr.advanced(by: count)

    // DFS stack: (nodeIndex, remainingChildren)
    var stack: [(Int, Int)] = []

    while array < end {
      let nodeOrder = Int(array.pointee.rounded(.towardZero)); array = array.advanced(by: 1)
      let x = array.pointee; array = array.advanced(by: 1)
      let y = array.pointee; array = array.advanced(by: 1)
      let width = array.pointee; array = array.advanced(by: 1)
      let height = array.pointee; array = array.advanced(by: 1)

      frames.append(SIMD4<Float>(x, y, width, height))

      borders.append(SIMD4<Float>(array.pointee, array.advanced(by: 1).pointee, array.advanced(by: 2).pointee, array.advanced(by: 3).pointee))
      array = array.advanced(by: 4)

      margins.append(SIMD4<Float>(array.pointee, array.advanced(by: 1).pointee, array.advanced(by: 2).pointee, array.advanced(by: 3).pointee))
      array = array.advanced(by: 4)

      paddings.append(SIMD4<Float>(array.pointee, array.advanced(by: 1).pointee, array.advanced(by: 2).pointee, array.advanced(by: 3).pointee))
      array = array.advanced(by: 4)

      contentSizes.append(SIMD2<Float>(array.pointee, array.advanced(by: 1).pointee))
      array = array.advanced(by: 2)

      scrollbarSizes.append(SIMD2<Float>(array.pointee, array.advanced(by: 1).pointee))
      array = array.advanced(by: 2)

      let childrenCountNode = Int(array.pointee.rounded(.towardZero)); array = array.advanced(by: 1)
      let nodeIndex = order.count

      order.append(nodeOrder)
      childStart.append(childIndices.count)
      childCount.append(childrenCountNode)

      // Reserve slots for this node's children (filled as we encounter them)
      for _ in 0..<childrenCountNode {
        childIndices.append(0)
      }

      // Register this node as the next child of the parent on the stack
      if let last = stack.last {
        let parentIndex = last.0
        let parentStart = childStart[parentIndex]
        let parentTotal = childCount[parentIndex]
        let parentRemaining = last.1
        let slot = parentStart + (parentTotal - parentRemaining)
        childIndices[slot] = nodeIndex
      }

      // Pop completed parents
      if !stack.isEmpty {
        stack[stack.count - 1].1 -= 1
        while let last = stack.last, last.1 == 0 {
          stack.removeLast()
        }
      }

      // Push this node if it has children
      if childrenCountNode > 0 {
        stack.append((nodeIndex, childrenCountNode))
      }
    }
  }
  
  // Reset all arrays
  private func reset() {
    order.removeAll(keepingCapacity: true)
    frames.removeAll(keepingCapacity: true)
    borders.removeAll(keepingCapacity: true)
    margins.removeAll(keepingCapacity: true)
    paddings.removeAll(keepingCapacity: true)
    contentSizes.removeAll(keepingCapacity: true)
    scrollbarSizes.removeAll(keepingCapacity: true)
    childStart.removeAll(keepingCapacity: true)
    childCount.removeAll(keepingCapacity: true)
    childIndices.removeAll(keepingCapacity: true)
  }
}

// MARK: - Swift Node View

public struct MasonNodeView {
  let tree: MasonLayoutTree
  let index: Int
  
  public var x: Float { tree.frames[index].x }
  public var y: Float { tree.frames[index].y }
  public var width: Float { tree.frames[index].z }
  public var height: Float { tree.frames[index].w }
  
  public var borderTop: Float { tree.borders[index].x }
  public var borderRight: Float { tree.borders[index].y }
  public var borderBottom: Float { tree.borders[index].z }
  public var borderLeft: Float { tree.borders[index].w }
  
  public var marginTop: Float { tree.margins[index].x }
  public var marginRight: Float { tree.margins[index].y }
  public var marginBottom: Float { tree.margins[index].z }
  public var marginLeft: Float { tree.margins[index].w }
  
  public var paddingTop: Float { tree.paddings[index].x }
  public var paddingRight: Float { tree.paddings[index].y }
  public var paddingBottom: Float { tree.paddings[index].z }
  public var paddingLeft: Float { tree.paddings[index].w }
  
  public var contentWidth: Float { tree.contentSizes[index].x }
  public var contentHeight: Float { tree.contentSizes[index].y }
  
  public var scrollbarWidth: Float { tree.scrollbarSizes[index].x }
  public var scrollbarHeight: Float { tree.scrollbarSizes[index].y }
  
  public var hasChildren: Bool { tree.childCount[index] > 0 }
  
  public var children: [MasonNodeView] {
    let start = tree.childStart[index]
    let count = tree.childCount[index]
    return (0..<count).map { MasonNodeView(tree: tree, index: tree.childIndices[start + $0]) }
  }
}

// MARK: - Inline Node Layout Box (zero heap allocation per node)

internal struct MasonLayoutBox: Equatable {
  var order: Int = 0
  var frame: SIMD4<Float> = .zero       // x, y, width, height
  var border: SIMD4<Float> = .zero      // top, right, bottom, left
  var margin: SIMD4<Float> = .zero      // top, right, bottom, left
  var padding: SIMD4<Float> = .zero     // top, right, bottom, left
  var contentSize: SIMD2<Float> = .zero // width, height
  var scrollbarSize: SIMD2<Float> = .zero
  var childCount: Int = 0

  init() {}

  init(record: CMasonLayoutRecord) {
    self.order = Int(record.order)
    self.frame = SIMD4<Float>(record.x, record.y, record.width, record.height)
    self.border = SIMD4<Float>(record.border_top, record.border_right, record.border_bottom, record.border_left)
    self.margin = SIMD4<Float>(record.margin_top, record.margin_right, record.margin_bottom, record.margin_left)
    self.padding = SIMD4<Float>(record.padding_top, record.padding_right, record.padding_bottom, record.padding_left)
    self.contentSize = SIMD2<Float>(record.content_width, record.content_height)
    self.scrollbarSize = SIMD2<Float>(record.scrollbar_width, record.scrollbar_height)
    self.childCount = Int(record.child_count)
  }

  init(tree: MasonLayoutTree, index: Int) {
    guard index >= 0, index < tree.frames.count else { return }
    self.order = index < tree.order.count ? tree.order[index] : 0
    self.frame = tree.frames[index]
    self.border = index < tree.borders.count ? tree.borders[index] : .zero
    self.margin = index < tree.margins.count ? tree.margins[index] : .zero
    self.padding = index < tree.paddings.count ? tree.paddings[index] : .zero
    self.contentSize = index < tree.contentSizes.count ? tree.contentSizes[index] : .zero
    self.scrollbarSize = index < tree.scrollbarSizes.count ? tree.scrollbarSizes[index] : .zero
    self.childCount = index < tree.childCount.count ? tree.childCount[index] : 0
  }

  var x: Float { frame.x }
  var y: Float { frame.y }
  var width: Float { frame.z }
  var height: Float { frame.w }

  var borderTop: Float { border.x }
  var borderRight: Float { border.y }
  var borderBottom: Float { border.z }
  var borderLeft: Float { border.w }

  var marginTop: Float { margin.x }
  var marginRight: Float { margin.y }
  var marginBottom: Float { margin.z }
  var marginLeft: Float { margin.w }

  var paddingTop: Float { padding.x }
  var paddingRight: Float { padding.y }
  var paddingBottom: Float { padding.z }
  var paddingLeft: Float { padding.w }

  var contentWidth: Float { contentSize.x }
  var contentHeight: Float { contentSize.y }

  var scrollbarWidth: Float { scrollbarSize.x }
  var scrollbarHeight: Float { scrollbarSize.y }

  var sizeIsEmpty: Bool { frame.z == 0 && frame.w == 0 }
  var paddingIsEmpty: Bool { all(padding .== SIMD4<Float>(repeating: 0)) }
  var marginIsEmpty: Bool { all(margin .== SIMD4<Float>(repeating: 0)) }
  var borderIsEmpty: Bool { all(border .== SIMD4<Float>(repeating: 0)) }

  func sameBox(as other: MasonLayoutBox) -> Bool {
    return frame == other.frame && border == other.border
      && padding == other.padding && contentSize == other.contentSize
  }
}

// MARK: - Obj-C Friendly Helper Classes

@objc(MasonRectHelper)
@objcMembers
public class MasonRectHelper: NSObject {
  private let values: SIMD4<Float>

  init(tree: MasonLayoutTree, index: Int, array: [SIMD4<Float>]) {
    self.values = array[index]
  }

  init(values: SIMD4<Float>) {
    self.values = values
  }

  public var top: Float { values.x }
  public var right: Float { values.y }
  public var bottom: Float { values.z }
  public var left: Float { values.w }

  public func isEmpty() -> Bool {
    return all(values .== SIMD4<Float>(repeating: 0))
  }
}

@objc(MasonSizeHelper)
@objcMembers
public class MasonSizeHelper: NSObject {
  private let values: SIMD2<Float>

  init(tree: MasonLayoutTree, index: Int, array: [SIMD2<Float>]) {
    self.values = array[index]
  }

  init(values: SIMD2<Float>) {
    self.values = values
  }

  public var width: Float { values.x }
  public var height: Float { values.y }
}

// MARK: - Obj-C Friendly MasonLayout Wrapper

@objc(MasonLayout)
@objcMembers
public class MasonLayout: NSObject {
  let tree: MasonLayoutTree
  let index: Int
  private let inlineBox: MasonLayoutBox?
  private weak var ownerNode: MasonNode?

  /// Empty SIMD-zero fallback
  private static let zeroFrame = SIMD4<Float>(repeating: 0)
  private static let zeroRect = SIMD4<Float>(repeating: 0)
  private static let zeroSize = SIMD2<Float>(repeating: 0)

  private static let emptyTree: MasonLayoutTree = {
    let tree = MasonLayoutTree()
    tree.frames = [zeroFrame]
    tree.borders = [zeroRect]
    tree.margins = [zeroRect]
    tree.paddings = [zeroRect]
    tree.contentSizes = [zeroSize]
    tree.scrollbarSizes = [zeroSize]
    tree.childCount = [0]
    tree.childStart = [0]
    tree.childIndices = []
    return tree
  }()

  public init(tree: MasonLayoutTree, index: Int) {
    self.tree = tree
    self.index = index
    self.inlineBox = nil
    self.ownerNode = nil
  }

  internal init(box: MasonLayoutBox, ownerNode: MasonNode?) {
    self.tree = MasonLayout.emptyTree
    self.index = 0
    self.inlineBox = box
    self.ownerNode = ownerNode
  }

  public static let empty: MasonLayout = MasonLayout(tree: emptyTree, index: 0)

  internal var isInlineBacked: Bool { inlineBox != nil }

  internal func toLayoutBox() -> MasonLayoutBox {
    if let box = inlineBox { return box }
    return MasonLayoutBox(tree: tree, index: index)
  }

  // MARK: - Geometry
  public var x: Float { inlineBox?.x ?? tree.frames[index].x }
  public var y: Float { inlineBox?.y ?? tree.frames[index].y }
  public var width: Float { inlineBox?.width ?? tree.frames[index].z }
  public var height: Float { inlineBox?.height ?? tree.frames[index].w }

  public var borderTop: Float { inlineBox?.borderTop ?? tree.borders[index].x }
  public var borderRight: Float { inlineBox?.borderRight ?? tree.borders[index].y }
  public var borderBottom: Float { inlineBox?.borderBottom ?? tree.borders[index].z }
  public var borderLeft: Float { inlineBox?.borderLeft ?? tree.borders[index].w }

  public var marginTop: Float { inlineBox?.marginTop ?? tree.margins[index].x }
  public var marginRight: Float { inlineBox?.marginRight ?? tree.margins[index].y }
  public var marginBottom: Float { inlineBox?.marginBottom ?? tree.margins[index].z }
  public var marginLeft: Float { inlineBox?.marginLeft ?? tree.margins[index].w }

  public var paddingTop: Float { inlineBox?.paddingTop ?? tree.paddings[index].x }
  public var paddingRight: Float { inlineBox?.paddingRight ?? tree.paddings[index].y }
  public var paddingBottom: Float { inlineBox?.paddingBottom ?? tree.paddings[index].z }
  public var paddingLeft: Float { inlineBox?.paddingLeft ?? tree.paddings[index].w }

  public var contentWidth: Float { inlineBox?.contentWidth ?? tree.contentSizes[index].x }
  public var contentHeight: Float { inlineBox?.contentHeight ?? tree.contentSizes[index].y }

  public var scrollbarWidth: Float { inlineBox?.scrollbarWidth ?? tree.scrollbarSizes[index].x }
  public var scrollbarHeight: Float { inlineBox?.scrollbarHeight ?? tree.scrollbarSizes[index].y }

  public var sizeIsEmpty: Bool {
    if let box = inlineBox { return box.sizeIsEmpty }
    let f = tree.frames[index]
    return f.z == 0 && f.w == 0
  }

  public var paddingIsEmpty: Bool {
    if let box = inlineBox { return box.paddingIsEmpty }
    return all(tree.paddings[index] .== SIMD4<Float>(repeating: 0))
  }

  public var marginIsEmpty: Bool {
    if let box = inlineBox { return box.marginIsEmpty }
    return all(tree.margins[index] .== SIMD4<Float>(repeating: 0))
  }

  public var borderIsEmpty: Bool {
    if let box = inlineBox { return box.borderIsEmpty }
    return all(tree.borders[index] .== SIMD4<Float>(repeating: 0))
  }

  // MARK: - Rect Helpers
  public var border: MasonRectHelper {
    if let box = inlineBox { return MasonRectHelper(values: box.border) }
    return MasonRectHelper(tree: tree, index: index, array: tree.borders)
  }

  public var margin: MasonRectHelper {
    if let box = inlineBox { return MasonRectHelper(values: box.margin) }
    return MasonRectHelper(tree: tree, index: index, array: tree.margins)
  }

  public var padding: MasonRectHelper {
    if let box = inlineBox { return MasonRectHelper(values: box.padding) }
    return MasonRectHelper(tree: tree, index: index, array: tree.paddings)
  }

  // MARK: - Size Helpers
  public var contentSize: MasonSizeHelper {
    if let box = inlineBox { return MasonSizeHelper(values: box.contentSize) }
    return MasonSizeHelper(tree: tree, index: index, array: tree.contentSizes)
  }

  public var scrollbarSize: MasonSizeHelper {
    if let box = inlineBox { return MasonSizeHelper(values: box.scrollbarSize) }
    return MasonSizeHelper(tree: tree, index: index, array: tree.scrollbarSizes)
  }

  // MARK: - Children
  public var hasChildren: Bool {
    if let box = inlineBox { return box.childCount > 0 }
    return tree.childCount[index] > 0
  }

  /// Whether `other` places the box identically: position, size, border, padding, content size.
  internal func sameBox(as other: MasonLayout) -> Bool {
    return toLayoutBox().sameBox(as: other.toLayoutBox())
  }

  public var children: [MasonLayout] {
    if inlineBox != nil {
      guard let owner = ownerNode else { return [] }
      return owner.children.compactMap { $0.nativePtr != nil ? $0.computedLayout : nil }
    }
    let start = tree.childStart[index]
    let count = tree.childCount[index]
    return (0..<count).map { MasonLayout(tree: tree, index: tree.childIndices[start + $0]) }
  }
}
