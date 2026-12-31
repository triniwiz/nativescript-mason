//
//  MasonBatchExecutor.swift
//  Mason
//
//  Executes `MASON_BATCH_PROTOCOL v1` binary command buffers directly on iOS & macOS,
//  eliminating per-property JS-to-ObjC bridge crossings.
//

import Foundation
#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `MASON_BATCH_PROTOCOL v1` executor for iOS and macOS.
///
/// Decodes 4-byte-aligned little-endian command buffers + UTF-8 string blobs and applies
/// all 15 opcodes directly against `NSCMason`, writing style bytes into `mason.styleSlotBytes(slot)`
/// and committing via `MasonStyle.setStateFromHalves`.
@objc(MasonBatchExecutor)
@objcMembers
public class MasonBatchExecutor: NSObject {
  public static let magic: UInt32 = 0x4D42_4154 // "MBAT"
  public static let protocolVersion: UInt32 = 1

  private static let headerLen = 8
  private static let recordHeaderLen = 8

  private static let opCreateNode: UInt8 = 0x01
  private static let opDestroyNode: UInt8 = 0x02
  private static let opInsertChild: UInt8 = 0x03
  private static let opRemoveChild: UInt8 = 0x04
  private static let opWriteStyleBytes: UInt8 = 0x05
  private static let opCommitStyle: UInt8 = 0x06
  private static let opApplyCssDecls: UInt8 = 0x07
  private static let opSetText: UInt8 = 0x08
  private static let opSetImageSrc: UInt8 = 0x09
  private static let opSetScrollOptions: UInt8 = 0x0A
  private static let opSetInputProp: UInt8 = 0x0B
  private static let opSetEventMask: UInt8 = 0x0C
  private static let opLayoutRoot: UInt8 = 0x0D
  private static let opSetPseudoState: UInt8 = 0x0E
  private static let opSetAria: UInt8 = 0x0F

  private static let eventMaskGroups: [(UInt32, [String])] = [
    (1 << 0, ["click"]),
    (1 << 1, ["pointerdown", "pointermove", "pointerup", "pointercancel"]),
    (1 << 2, ["pointerenter", "pointerleave"]),
    (1 << 3, ["input", "change"]),
    (1 << 4, ["focus", "blur"]),
    (1 << 5, ["scroll", "scrollend"]),
    (1 << 6, ["layout"]),
    (1 << 7, ["keydown", "keyup"]),
  ]

  public let mason: NSCMason

  /// Dispatched whenever an event fires on a node whose `OP_SET_EVENT_MASK` enabled it.
  public var onEvent: ((_ nodeId: UInt32, _ eventType: String, _ event: MasonEvent) -> Void)?

  private var nodes: [UInt32: MasonNode] = [:]
  private var elements: [UInt32: MasonElement] = [:]
  private var views: [UInt32: UIView] = [:]
  private var eventMasks: [UInt32: UInt32] = [:]
  private var eventListenerIds: [UInt32: [(String, UUID)]] = [:]

  public init(mason: NSCMason = NSCMason.shared) {
    self.mason = mason
    super.init()
  }

  public func view(forNodeId nodeId: UInt32) -> UIView? {
    return views[nodeId]
  }

  public func node(forNodeId nodeId: UInt32) -> MasonNode? {
    return nodes[nodeId]
  }

  public func registerForeignView(_ view: UIView, forNodeId nodeId: UInt32) {
    let node = mason.nodeForView(view)
    nodes[nodeId] = node
    views[nodeId] = view
    if let el = view as? MasonElement {
      elements[nodeId] = el
    }
  }

  public func getRect(forNodeId nodeId: UInt32) -> CGRect {
    guard let node = nodes[nodeId] else { return .zero }
    let layout = node.computedLayout
    let scale = CGFloat(NSCMason.scale)
    let inv = scale > 0 ? 1.0 / scale : 1.0
    return CGRect(
      x: CGFloat(layout.x) * inv,
      y: CGFloat(layout.y) * inv,
      width: CGFloat(layout.width) * inv,
      height: CGFloat(layout.height) * inv
    )
  }

  /// Writes `[x, y, width, height]` (in points) into `out` and returns `true` if `nodeId` exists.
  public func getRectValues(forNodeId nodeId: UInt32, out: UnsafeMutablePointer<Float>) -> Bool {
    guard let node = nodes[nodeId] else { return false }
    let layout = node.computedLayout
    let scale = NSCMason.scale
    let inv: Float = scale > 0 ? 1.0 / scale : 1.0
    out[0] = layout.x * inv
    out[1] = layout.y * inv
    out[2] = layout.width * inv
    out[3] = layout.height * inv
    return true
  }

  public func clear() {
    for (nodeId, pairs) in eventListenerIds {
      if let node = nodes[nodeId] {
        for (name, id) in pairs {
          mason.removeEventListener(node, name, id: id)
        }
      }
    }
    eventListenerIds.removeAll()
    eventMasks.removeAll()
    elements.removeAll()
    views.removeAll()
    nodes.removeAll()
  }

  /// Executes a `MASON_BATCH_PROTOCOL v1` batch from `Data` buffers.
  /// Returns the number of commands executed (>= 0), or a negative error code on invalid input.
  @discardableResult
  public func execute(commands: Data, strings: Data) -> Int32 {
    return commands.withUnsafeBytes { cmdBuf in
      strings.withUnsafeBytes { strBuf in
        return execute(
          commandsPtr: cmdBuf.baseAddress,
          commandsLength: cmdBuf.count,
          stringsPtr: strBuf.baseAddress,
          stringsLength: strBuf.count
        )
      }
    }
  }

  /// Executes a `MASON_BATCH_PROTOCOL v1` batch directly from raw pointers (zero copy).
  /// Returns the number of commands executed (>= 0), or a negative error code on invalid input.
  @discardableResult
  public func execute(
    commandsPtr: UnsafeRawPointer?,
    commandsLength: Int,
    stringsPtr: UnsafeRawPointer?,
    stringsLength: Int
  ) -> Int32 {
    guard commandsLength >= Self.headerLen,
          (commandsLength & 3) == 0,
          stringsLength >= 0,
          let cmdBase = commandsPtr
    else { return -1 }
    if stringsLength > 0 && stringsPtr == nil { return -1 }

    let magic = readU32(cmdBase, 0)
    guard magic == Self.magic else { return -1 }
    let version = readU16(cmdBase, 4)
    guard UInt32(version) == Self.protocolVersion else { return -1 }

    var pos = Self.headerLen
    var count: Int32 = 0

    while pos < commandsLength {
      guard pos + Self.recordHeaderLen <= commandsLength else { return -2 }
      let opcode = cmdBase.load(fromByteOffset: pos, as: UInt8.self)
      let extra = readU16(cmdBase, pos + 2)
      let nodeId = readU32(cmdBase, pos + 4)

      switch opcode {
      case Self.opCreateNode:
        guard pos + 12 <= commandsLength else { return -2 }
        let kind = cmdBase.load(fromByteOffset: pos + 8, as: UInt8.self)
        let subkind = cmdBase.load(fromByteOffset: pos + 9, as: UInt8.self)
        let nodeFlags = readU16(cmdBase, pos + 10)
        pos += 12
        opCreateNode(nodeId: nodeId, kind: kind, subkind: subkind, nodeFlags: nodeFlags)

      case Self.opDestroyNode:
        pos += 8
        opDestroyNode(nodeId: nodeId)

      case Self.opInsertChild:
        guard pos + 16 <= commandsLength else { return -2 }
        let childId = readU32(cmdBase, pos + 8)
        let index = readI32(cmdBase, pos + 12)
        pos += 16
        opInsertChild(parentId: nodeId, childId: childId, index: index)

      case Self.opRemoveChild:
        guard pos + 12 <= commandsLength else { return -2 }
        let childId = readU32(cmdBase, pos + 8)
        pos += 12
        opRemoveChild(parentId: nodeId, childId: childId)

      case Self.opWriteStyleBytes:
        guard pos + 12 <= commandsLength else { return -2 }
        let styleOffset = Int(readU16(cmdBase, pos + 8))
        let byteLen = Int(readU16(cmdBase, pos + 10))
        let padded = (byteLen + 3) & ~3
        guard pos + 12 + padded <= commandsLength else { return -2 }
        let styleEnd = styleOffset + byteLen
        let overlapsRefCount = byteLen > 0 && styleOffset < StyleKeys.REF_COUNT + 4 && styleEnd > StyleKeys.REF_COUNT
        guard styleEnd <= StyleKeys.STYLE_BUFFER_SIZE && !overlapsRefCount else { return -3 }
        let payloadPtr = cmdBase.advanced(by: pos + 12)
        pos += 12 + padded
        opWriteStyleBytes(nodeId: nodeId, styleOffset: styleOffset, bytes: payloadPtr, byteLen: byteLen)

      case Self.opCommitStyle:
        guard pos + 24 <= commandsLength else { return -2 }
        let lowLo = readU32(cmdBase, pos + 8)
        let lowHi = readU32(cmdBase, pos + 12)
        let highLo = readU32(cmdBase, pos + 16)
        let highHi = readU32(cmdBase, pos + 20)
        pos += 24
        opCommitStyle(nodeId: nodeId, lowLo: lowLo, lowHi: lowHi, highLo: highLo, highHi: highHi)

      case Self.opApplyCssDecls:
        guard pos + 16 <= commandsLength else { return -2 }
        let strOffset = readU32(cmdBase, pos + 8)
        let strLen = readU32(cmdBase, pos + 12)
        pos += 16
        guard let decls = resolveString(stringsPtr, stringsLength, offset: strOffset, length: strLen) else { return -4 }
        opApplyCssDecls(nodeId: nodeId, decls: decls)

      case Self.opSetText:
        guard pos + 16 <= commandsLength else { return -2 }
        let strOffset = readU32(cmdBase, pos + 8)
        let strLen = readU32(cmdBase, pos + 12)
        pos += 16
        guard let text = resolveString(stringsPtr, stringsLength, offset: strOffset, length: strLen) else { return -4 }
        opSetText(nodeId: nodeId, text: text)

      case Self.opSetImageSrc:
        guard pos + 16 <= commandsLength else { return -2 }
        let strOffset = readU32(cmdBase, pos + 8)
        let strLen = readU32(cmdBase, pos + 12)
        pos += 16
        guard let src = resolveString(stringsPtr, stringsLength, offset: strOffset, length: strLen) else { return -4 }
        opSetImageSrc(nodeId: nodeId, src: src)

      case Self.opSetScrollOptions:
        guard pos + 20 <= commandsLength else { return -2 }
        let scrollFlags = readU32(cmdBase, pos + 8)
        let scrollX = readF32(cmdBase, pos + 12)
        let scrollY = readF32(cmdBase, pos + 16)
        pos += 20
        opSetScrollOptions(
          nodeId: nodeId,
          applyScrollTo: (extra & 1) != 0,
          scrollFlags: scrollFlags,
          scrollX: scrollX,
          scrollY: scrollY
        )

      case Self.opSetInputProp:
        guard pos + 20 <= commandsLength else { return -2 }
        let propId = readU16(cmdBase, pos + 8)
        let intVal = readU16(cmdBase, pos + 10)
        let strOffset = readU32(cmdBase, pos + 12)
        let strLen = readU32(cmdBase, pos + 16)
        pos += 20
        guard let strVal = resolveString(stringsPtr, stringsLength, offset: strOffset, length: strLen) else { return -4 }
        opSetInputProp(nodeId: nodeId, propId: propId, intVal: intVal, strVal: strVal)

      case Self.opSetEventMask:
        guard pos + 12 <= commandsLength else { return -2 }
        let eventMask = readU32(cmdBase, pos + 8)
        pos += 12
        opSetEventMask(nodeId: nodeId, eventMask: eventMask)

      case Self.opLayoutRoot:
        guard pos + 20 <= commandsLength else { return -2 }
        let availWidth = readF32(cmdBase, pos + 8)
        let availHeight = readF32(cmdBase, pos + 12)
        let dpiScale = readF32(cmdBase, pos + 16)
        pos += 20
        opLayoutRoot(nodeId: nodeId, availWidth: availWidth, availHeight: availHeight, dpiScale: dpiScale)

      case Self.opSetPseudoState:
        guard pos + 12 <= commandsLength else { return -2 }
        let pseudoMask = readU16(cmdBase, pos + 8)
        pos += 12
        opSetPseudoState(nodeId: nodeId, pseudoMask: pseudoMask)

      case Self.opSetAria:
        guard pos + 20 <= commandsLength else { return -2 }
        let propId = readU16(cmdBase, pos + 8)
        let strOffset = readU32(cmdBase, pos + 12)
        let strLen = readU32(cmdBase, pos + 16)
        pos += 20
        guard let value = resolveString(stringsPtr, stringsLength, offset: strOffset, length: strLen) else { return -4 }
        opSetAria(nodeId: nodeId, propId: propId, value: value)

      default:
        return -5
      }

      count &+= 1
    }

    return count
  }

  // MARK: - Little-Endian Readers

  @inline(__always)
  private func readU16(_ base: UnsafeRawPointer, _ offset: Int) -> UInt16 {
    return UInt16(littleEndian: base.loadUnaligned(fromByteOffset: offset, as: UInt16.self))
  }

  @inline(__always)
  private func readU32(_ base: UnsafeRawPointer, _ offset: Int) -> UInt32 {
    return UInt32(littleEndian: base.loadUnaligned(fromByteOffset: offset, as: UInt32.self))
  }

  @inline(__always)
  private func readI32(_ base: UnsafeRawPointer, _ offset: Int) -> Int32 {
    return Int32(littleEndian: base.loadUnaligned(fromByteOffset: offset, as: Int32.self))
  }

  @inline(__always)
  private func readF32(_ base: UnsafeRawPointer, _ offset: Int) -> Float {
    return Float(bitPattern: readU32(base, offset))
  }

  private func resolveString(
    _ stringsPtr: UnsafeRawPointer?,
    _ stringsLength: Int,
    offset: UInt32,
    length: UInt32
  ) -> String? {
    guard stringsLength >= 0,
          let off = Int(exactly: offset),
          let len = Int(exactly: length),
          off >= 0, len >= 0,
          off <= stringsLength,
          len <= stringsLength - off
    else { return nil }
    if len == 0 { return "" }
    guard let ptr = stringsPtr else { return nil }
    let bytes = UnsafeBufferPointer(
      start: ptr.advanced(by: off).assumingMemoryBound(to: UInt8.self),
      count: len
    )
    return String(bytes: bytes, encoding: .utf8)
  }

  // MARK: - Opcode Handlers

  private func registerElement(_ el: MasonElement, forNodeId nodeId: UInt32) {
    elements[nodeId] = el
    nodes[nodeId] = el.node
    views[nodeId] = el.uiView
  }

  private func opCreateNode(nodeId: UInt32, kind: UInt8, subkind: UInt8, nodeFlags: UInt16) {
    switch kind {
    case 0: // View
      registerElement(mason.createView(), forNodeId: nodeId)
    case 1: // Text
      let isAnonymous = (nodeFlags & 1) != 0
      let text: MasonText
      if isAnonymous {
        text = MasonText(mason: mason, isAnonymous: true)
      } else if subkind != 0, let textType = MasonTextType(rawValue: Int32(subkind)) {
        text = mason.createTextView(type: textType)
      } else {
        text = mason.createTextView()
      }
      registerElement(text, forNodeId: nodeId)
    case 2: // TextNode
      let textNode = mason.createTextNode("")
      nodes[nodeId] = textNode
    case 3: // Image
      registerElement(mason.createImageView(), forNodeId: nodeId)
    case 4: // Scroll
      registerElement(mason.createScrollView(), forNodeId: nodeId)
    case 5: // Button
      registerElement(mason.createButton(), forNodeId: nodeId)
    case 6: // Input
      let inputType = MasonInputType(rawValue: Int8(bitPattern: subkind)) ?? .Text
      registerElement(mason.createInput(inputType), forNodeId: nodeId)
    case 7: // TextArea
      registerElement(mason.createTextArea(), forNodeId: nodeId)
    case 8: // List
      registerElement(mason.createListView(isOrdered: subkind != 0), forNodeId: nodeId)
    case 9: // Li
      registerElement(mason.createListItem(), forNodeId: nodeId)
    case 10: // Br
      registerElement(mason.createBr(), forNodeId: nodeId)
    case 11: // Foreign (registered via registerForeignView)
      break
    default:
      registerElement(mason.createView(), forNodeId: nodeId)
    }
  }

  private func opDestroyNode(nodeId: UInt32) {
    if let pairs = eventListenerIds.removeValue(forKey: nodeId), let node = nodes[nodeId] {
      for (name, id) in pairs {
        mason.removeEventListener(node, name, id: id)
      }
    }
    eventMasks.removeValue(forKey: nodeId)
    if let node = nodes.removeValue(forKey: nodeId) {
      node.parent?.removeChild(node)
    }
    if let view = views.removeValue(forKey: nodeId) {
      view.removeFromSuperview()
    }
    elements.removeValue(forKey: nodeId)
  }

  private func opInsertChild(parentId: UInt32, childId: UInt32, index: Int32) {
    guard let parent = nodes[parentId], let child = nodes[childId] else { return }
    if index < 0 {
      parent.appendChild(child)
    } else {
      parent.addChildAt(child, Int(index))
    }
  }

  private func opRemoveChild(parentId: UInt32, childId: UInt32) {
    guard let parent = nodes[parentId], let child = nodes[childId] else { return }
    parent.removeChild(child)
  }

  private func opWriteStyleBytes(
    nodeId: UInt32,
    styleOffset: Int,
    bytes: UnsafeRawPointer,
    byteLen: Int
  ) {
    guard byteLen > 0, let node = nodes[nodeId] else { return }
    let slot = node.style.prepareSlot()
    guard slot >= 0 else { return }
    let dst = mason.styleSlotBytes(slot).advanced(by: styleOffset)
    memcpy(dst, bytes, byteLen)
  }

  private func opCommitStyle(
    nodeId: UInt32,
    lowLo: UInt32,
    lowHi: UInt32,
    highLo: UInt32,
    highHi: UInt32
  ) {
    guard let node = nodes[nodeId] else { return }
    let low = UInt64(lowLo) | (UInt64(lowHi) << 32)
    let high = UInt64(highLo) | (UInt64(highHi) << 32)
    let state = StateKeys(low: low, high: high)
    let style = node.style
    if state.contains(.borderRadius) {
      CSSBorderRenderer.syncBorderRadiusFromBuffer(style)
    }
    if state.contains(.outline) {
      style.outlineChanged()
    }
    let borderMask = StateKeys.border.union(.borderStyle).union(.borderColor).union(.borderRadius)
    if (low & borderMask.low) != 0 || (high & borderMask.high) != 0 {
      style.mBorderRender.invalidateCache()
      (node.view as? MasonUIView)?.invalidateDrawFlags()
    }
    style.setStateFromHalves(low, high)
  }

  private func opApplyCssDecls(nodeId: UInt32, decls: String) {
    guard let node = nodes[nodeId] else { return }
    let style = node.style
    let rest = style.applyDeclarations(decls)
    for (prop, value) in rest {
      switch prop.lowercased() {
      case "font-family": style.fontFamily = value
      case "background": style.background = value
      case "background-image": style.backgroundImage = value
      case "filter": style.filter = value
      case "transform": style.transform = value
      case "box-shadow": style.boxShadow = value
      case "text-shadow": style.textShadow = value
      case "grid-template-columns": style.gridTemplateColumns = value
      case "grid-template-rows": style.gridTemplateRows = value
      case "grid-template-areas": style.gridTemplateAreas = value
      case "grid-auto-rows": style.gridAutoRows = value
      case "grid-auto-columns": style.gridAutoColumns = value
      case "grid-area": style.gridArea = value
      case "grid-column": style.gridColumn = value
      case "grid-row": style.gridRow = value
      default: break
      }
    }
  }

  private func opSetText(nodeId: UInt32, text: String) {
    if let textNode = nodes[nodeId] as? MasonTextNode {
      textNode.data = text
    } else if let textView = elements[nodeId] as? MasonText {
      textView.textContent = text
    } else if let button = elements[nodeId] as? Button {
      button.textContent = text
    } else if let input = elements[nodeId] as? MasonInput {
      input.value = text
    } else if let textArea = elements[nodeId] as? MasonTextArea {
      textArea.value = text
    }
  }

  private func opSetImageSrc(nodeId: UInt32, src: String) {
    if let img = elements[nodeId] as? Img {
      img.src = src
    }
  }

  private func opSetScrollOptions(
    nodeId: UInt32,
    applyScrollTo: Bool,
    scrollFlags: UInt32,
    scrollX: Float,
    scrollY: Float
  ) {
    guard let scroll = elements[nodeId] as? Scroll else { return }
    let enableX = (scrollFlags & 1) != 0
    let enableY = (scrollFlags & 2) != 0
    let showIndicator = (scrollFlags & 4) != 0
    scroll.isScrollEnabled = enableX || enableY
    scroll.showsHorizontalScrollIndicator = showIndicator && enableX
    scroll.showsVerticalScrollIndicator = showIndicator && enableY
    if applyScrollTo {
      scroll.setContentOffset(CGPoint(x: CGFloat(scrollX), y: CGFloat(scrollY)), animated: false)
    }
  }

  private func opSetInputProp(nodeId: UInt32, propId: UInt16, intVal: UInt16, strVal: String) {
    let maxLen = intVal == 0xFFFF ? -1 : Int(intVal)
    if let input = elements[nodeId] as? MasonInput {
      switch propId {
      case 1: input.value = strVal
      case 2: input.placeholder = strVal
      case 3: input.disabled = (intVal != 0)
      case 4: input.readOnly = (intVal != 0)
      case 5: input.type = (intVal != 0) ? .Password : .Text
      case 6: break
      case 7: input.maxLength = maxLen
      case 8: input.checked = (intVal != 0)
      case 9: setViewFocus(input, focused: intVal != 0)
      default: break
      }
    } else if let textArea = elements[nodeId] as? MasonTextArea {
      switch propId {
      case 1: textArea.value = strVal
      case 2: textArea.placeholder = strVal
      case 3: textArea.disabled = (intVal != 0)
      case 4: textArea.readOnly = (intVal != 0)
      case 7: textArea.maxLength = maxLen
      case 9: setViewFocus(textArea, focused: intVal != 0)
      default: break
      }
    } else if propId == 9, let view = views[nodeId] {
      setViewFocus(view, focused: intVal != 0)
    }
  }

  private func setViewFocus(_ view: UIView, focused: Bool) {
#if canImport(UIKit)
    if focused {
      _ = view.becomeFirstResponder()
    } else {
      _ = view.resignFirstResponder()
    }
#else
    if focused {
      view.window?.makeFirstResponder(view)
    } else if view.window?.firstResponder === view {
      view.window?.makeFirstResponder(nil)
    }
#endif
  }

  private func opSetEventMask(nodeId: UInt32, eventMask: UInt32) {
    guard let node = nodes[nodeId] else { return }
    if eventMasks[nodeId] == eventMask { return }

    if let old = eventListenerIds.removeValue(forKey: nodeId) {
      for (name, id) in old {
        mason.removeEventListener(node, name, id: id)
      }
    }
    eventMasks[nodeId] = eventMask
    guard eventMask != 0 else { return }

    let target = elements[nodeId] as? MasonEventTarget
    var installed: [(String, UUID)] = []
    for (bit, names) in Self.eventMaskGroups where (eventMask & bit) != 0 {
      for name in names {
        let handler: (MasonEvent) -> Void = { [weak self] event in
          self?.onEvent?(nodeId, name, event)
        }
        let id: UUID
        if let target {
          id = target.addEventListener(name, handler)
        } else {
          id = mason.addEventListener(node, name, handler)
        }
        installed.append((name, id))
      }
    }
    eventListenerIds[nodeId] = installed
  }

  private func opLayoutRoot(
    nodeId: UInt32,
    availWidth: Float,
    availHeight: Float,
    dpiScale: Float
  ) {
    if dpiScale > 0 && dpiScale.isFinite {
      mason.setDeviceScale(dpiScale)
    }
    guard let element = elements[nodeId] else { return }
    // Protocol encodes -1 as unconstrained; mason-core uses -2 for MaxContent.
    let w: Float = (availWidth < 0 || !availWidth.isFinite) ? -2 : availWidth
    let h: Float = (availHeight < 0 || !availHeight.isFinite) ? -2 : availHeight
    element.computeWithSize(w, h)
  }

  private func opSetPseudoState(nodeId: UInt32, pseudoMask: UInt16) {
    guard let node = nodes[nodeId], let nativePtr = node.nativePtr else { return }
    var len: Int = 0
    guard let ptr = mason_node_get_state_buffer_mut(mason.nativePtr, nativePtr, &len), len >= 5 else {
      return
    }
    let orig = UInt16(ptr[3]) | (UInt16(ptr[4]) << 8)
    guard orig != pseudoMask else { return }
    ptr[3] = UInt8(pseudoMask & 0xFF)
    ptr[4] = UInt8((pseudoMask >> 8) & 0xFF)
    mason_node_mark_dirty(mason.nativePtr, nativePtr)
    if node.style.usesOutline { node.style.outlineChanged() }
    if node.style.hasPseudoMask { node.style.maskChanged() }
    if node.style.hasPseudoBorderImage { node.style.borderImageChanged() }
    node.view?.setNeedsDisplay()
  }

  private func opSetAria(nodeId: UInt32, propId: UInt16, value: String) {
    guard let view = views[nodeId] else { return }
#if canImport(UIKit)
    let roleTraits: UIAccessibilityTraits = [.button, .link, .header, .image, .staticText]
    switch propId {
    case 1: // aria-label
      view.isAccessibilityElement = !value.isEmpty
      view.accessibilityLabel = value.isEmpty ? nil : value
    case 2: // role (preserve orthogonal traits like .notEnabled / .selected)
      let lowered = value.lowercased()
      switch lowered {
      case "button":
        view.accessibilityTraits.subtract(roleTraits)
        view.accessibilityTraits.insert(.button)
      case "link":
        view.accessibilityTraits.subtract(roleTraits)
        view.accessibilityTraits.insert(.link)
      case "heading", "header":
        view.accessibilityTraits.subtract(roleTraits)
        view.accessibilityTraits.insert(.header)
      case "img", "image":
        view.accessibilityTraits.subtract(roleTraits)
        view.accessibilityTraits.insert(.image)
      case "text", "statictext":
        view.accessibilityTraits.subtract(roleTraits)
        view.accessibilityTraits.insert(.staticText)
      case "none", "presentation":
        view.accessibilityTraits.subtract(roleTraits)
      default: break
      }
    case 3: // aria-checked (distinct from aria-selected)
      view.accessibilityValue = value.isEmpty ? nil : value
    case 4: // aria-disabled
      if value == "true" || value == "1" {
        view.accessibilityTraits.insert(.notEnabled)
      } else {
        view.accessibilityTraits.remove(.notEnabled)
      }
    case 5: // aria-expanded
      break
    case 6: // aria-hidden
      view.accessibilityElementsHidden = (value == "true" || value == "1")
    case 7: // aria-selected
      if value == "true" || value == "1" {
        view.accessibilityTraits.insert(.selected)
      } else {
        view.accessibilityTraits.remove(.selected)
      }
    case 8: // aria-live
      break
    case 9, 10: // aria-valuemin / aria-valuemax
      break
    case 11, 12: // aria-valuenow / aria-valuetext
      view.accessibilityValue = value.isEmpty ? nil : value
    default:
      break
    }
#else
    switch propId {
    case 1: // aria-label
      view.setAccessibilityLabel(value.isEmpty ? nil : value)
    case 2: // role
      switch value.lowercased() {
      case "button": view.setAccessibilityRole(.button)
      case "link": view.setAccessibilityRole(.link)
      case "heading", "header": view.setAccessibilityRole(.staticText)
      case "img", "image": view.setAccessibilityRole(.image)
      case "text", "statictext": view.setAccessibilityRole(.staticText)
      default: break
      }
    case 3: // aria-checked
      view.setAccessibilityValue(value.isEmpty ? nil : value)
    case 4: // aria-disabled
      view.setAccessibilityEnabled(!(value == "true" || value == "1"))
    case 5: // aria-expanded
      view.setAccessibilityExpanded(value == "true" || value == "1")
    case 6: // aria-hidden
      view.setAccessibilityElement(!(value == "true" || value == "1"))
    case 7: // aria-selected
      view.setAccessibilitySelected(value == "true" || value == "1")
    case 8: // aria-live
      break
    case 9, 10: // aria-valuemin / aria-valuemax
      break
    case 11, 12: // aria-valuenow / aria-valuetext
      view.setAccessibilityValue(value.isEmpty ? nil : value)
    default:
      break
    }
#endif
  }
}
