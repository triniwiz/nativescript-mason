//
//  MasonPasswordInput.swift
//  Mason
//
//  Created by Osei Fortune on 08/01/2026.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif


#if canImport(UIKit)
class MasonPasswordInput: UITextField, UITextFieldDelegate {
  internal var owner: MasonElement? = nil
  
  override init(frame: CGRect) {
    super.init(frame: frame)
    commonInit()
  }
  
  required init?(coder: NSCoder) {
    super.init(coder: coder)
    commonInit()
  }
  
  
  private func commonInit() {
    delegate = self
    isSecureTextEntry = true
    textContentType = .password
    autocapitalizationType = .none
    autocorrectionType = .no
    addTarget(self, action: #selector(editingChanged), for: .editingChanged)
  }
  
  
  private var lastInputType: String? = nil
  
  
  var maxLength = -1

  /// The text can be selected but not edited.
  var readOnly = false {
    didSet {
      inputView = readOnly ? UIView() : nil
      reloadInputViews()
    }
  }

  override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
    if readOnly, action == #selector(paste(_:)) || action == #selector(cut(_:)) || action == #selector(delete(_:)) { return false }
    return super.canPerformAction(action, withSender: sender)
  }

  @objc func editingChanged() {
    guard let owner = owner else { return }
    
    let event = MasonInputEvent(
      type: "input",
      data: text,
      inputType: lastInputType ?? "insertText",
      options: MasonEventOptions(
        isComposing: true
      )
    ).apply{ event in
      event.bubbles = true
      event.cancelable = false
    }
    event.target = owner
    owner.node.mason.dispatch(event, owner.node)
    
    lastInputType = nil
  }
  

  
  func textFieldShouldReturn(_ textField: UITextField) -> Bool {
    if let owner = owner {
      MasonKeyboardEvent.dispatchEnter(owner)
      raiseChange()
    }
    return false
  }
  
  func textFieldDidBeginEditing(_ textField: UITextField) {
    committed.began(text ?? "")
    MasonFocus.shared.fieldBegan(owner)
  }

  func textFieldDidEndEditing(_ textField: UITextField) {
    raiseChange()
    MasonFocus.shared.resigned(self)
  }

  private var committed = MasonCommittedText()

  private func raiseChange() {
    guard let owner = owner, committed.commit(text ?? "") else { return }
    let event = MasonEvent(
      type: "change",
      options: MasonEventOptions(
        isComposing: true
      )
    ).apply{ event in
      event.bubbles = true
      event.cancelable = false
    }
    event.target = owner
    owner.node.mason.dispatch(event, owner.node)
  }
  
  private var didPaste = false
  override func paste(_ sender: Any?) {
    if readOnly { return }
    didPaste = true
    
    guard let owner = owner else {
      super.paste(sender)
      return
    }
    
    let event = MasonInputEvent(
      type: "beforeinput",
      data: nil,
      inputType: "insertFromPaste",
      options: MasonEventOptions(
        isComposing: true,
      )
    ).apply{ event in
      event.bubbles = true
      event.cancelable = true
    }
    
    event.target = owner
    
    owner.node.mason.dispatch(event,owner.node)
    
    if(!event.defaultPrevented){
      super.paste(sender)
    }
  }
  
  private var didCut = false
  override func cut(_ sender: Any?) {
    if readOnly { return }
    didCut = true
    guard let owner = owner else {
      super.cut(sender)
      return
    }
    
    let event = MasonInputEvent(
      type: "beforeinput",
      data: nil,
      inputType: "deleteByCut",
      options: MasonEventOptions(
        isComposing: true,
      )
    ).apply{ event in
      event.bubbles = true
      event.cancelable = true
    }
    
    event.target = owner
    
    owner.node.mason.dispatch(event,owner.node)
    
    if(!event.defaultPrevented){
      super.cut(sender)
    }
  }
  
  func textField(_ textField: UITextField, shouldChangeCharactersIn range: NSRange, replacementString string: String) -> Bool {
    if readOnly { return false }
    let fitting = fittingText(string, replacing: range, of: textField.text ?? "", maxLength: maxLength)
    if fitting == string || textField.markedTextRange != nil {
      return allowsEdit(textField, range, string)
    }
    if !fitting.isEmpty, allowsEdit(textField, range, fitting),
       let start = textField.position(from: textField.beginningOfDocument, offset: range.location),
       let end = textField.position(from: start, offset: range.length),
       let place = textField.textRange(from: start, to: end) {
      textField.replace(place, withText: fitting)
      editingChanged()
    } else {
      didPaste = false
    }
    return false
  }

  private func allowsEdit(_ textField: UITextField, _ range: NSRange, _ string: String) -> Bool {
    let isRedoingOrUndoing = textField.undoManager?.isRedoing ?? false || textField.undoManager?.isUndoing ?? false
    
    if (didCut) {
      didCut = false
      // skip insert emit
      if (!isRedoingOrUndoing) {
        return true
      }
    }
    
    if (didPaste) {
      didPaste = false
      // skip insert emit
      if (!isRedoingOrUndoing) {
        return true
      }
    }
    
    guard let owner = owner else { return true }
    var type = mapTextInputType(current: textField.text ?? "", range: range, replacement: string)
    
    if let undoManager = textField.undoManager {
      if (undoManager.isUndoing) {
        type = "historyUndo"
      }
      
      if (undoManager.isRedoing) {
        type = "historyRedo"
      }
    }
    
    lastInputType = type
    
    let event = MasonInputEvent(
      type: "beforeinput",
      data: nil,
      inputType: type,
      options: MasonEventOptions(
        isComposing: true,
      )
    ).apply{ event in
      event.bubbles = true
      event.cancelable = true
    }
    
    event.target = owner
    
    owner.node.mason.dispatch(event, owner.node)
    
    return !event.defaultPrevented
  }
}
#endif
