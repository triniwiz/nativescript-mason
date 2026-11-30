//
//  NodeUtils.swift
//  Mason
//
//  Created by Osei Fortune on 01/11/2025.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

class NodeUtils {
  static func invalidateLayout(_ node: MasonNode){
    node.markDirty()
    let root = node.getRootNode()
    let view = if(root.type == .document){
      MasonViewKind.element(root.document?.documentElement)
    }else {
      MasonViewKind.element(root.view)
    }

    // Coalesced, not immediate: this runs on every appended text node, and a
    // synchronous full-document layout per insertion is what made building an
    // ordinary screen quadratic. See `MasonElement.setNeedsLayoutPass()`.
    view?.setNeedsLayoutPass()
  }
  
  static func addView(_ node: MasonNode, _ view: UIView?){
    guard let view = view else { return }
    guard let parent = node.view else { return }
    if MasonViewKind.textContainer(parent) != nil {
      return
    }
    node.suppressChildOperations {
      parent.addSubview(view)
    }
  }
  
  static func addView(_ node: MasonNode, _ view: UIView?, _ index: Int){
    guard let view = view else { return }
    guard let parent = node.view else { return }
    if MasonViewKind.textContainer(parent) != nil {return}
    node.suppressChildOperations {
      parent.insertSubview(view, at: index)
    }
  }
  
  
  static func removeView(_ node: MasonNode, _ view: UIView?){
    guard let view = view else { return }
    guard let parent = node.view else { return }
    if MasonViewKind.textContainer(parent) != nil {return}
    node.suppressChildOperations {
      // only remove if child belongs to parent
      if(parent == view.superview){
        view.removeFromSuperview()
      } else if let element = MasonViewKind.element(view), element.node.style.position == .Fixed {
        // Fixed views live under their containing block, not their tree parent.
        view.removeFromSuperview()
      }
      if let element = MasonViewKind.element(view) {
        MasonPositioning.subtreeDetached(element.node)
      }
    }
  }
  
  static func syncNode(_ node: MasonNode, _ children: [MasonNode]) {
    // Avoid intermediate array allocations — filter and collect in a single pass
    var nativeChildren = [OpaquePointer?]()
    nativeChildren.reserveCapacity(children.count)
    for child in children {
      if let ptr = child.nativePtr {
        nativeChildren.append(ptr)
      }
    }
    mason_node_set_children(node.mason.nativePtr, node.nativePtr, nativeChildren, UInt(nativeChildren.count))
  }
}
