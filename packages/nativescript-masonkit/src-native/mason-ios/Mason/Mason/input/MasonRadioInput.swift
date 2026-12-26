//
//  MasonRadioInput.swift
//  Mason
//
//  Created by Osei Fortune on 08/01/2026.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

class MasonRadioInput: MasonControlBase {
  
  internal var owner: MasonElement?
  /// Reports a tap, so the owner's checked state follows the user.
  internal var onUserToggle: ((Bool) -> Void)?

  var isSelectedRadio: Bool = false {
    didSet {
      setNeedsDisplay()
      sendActions(for: .valueChanged)
    }
  }

  /// False under `appearance: none`: nothing is drawn, the owner's CSS box shows through
  /// and taps still toggle.
  var drawsControl: Bool = true {
    didSet {
      if oldValue != drawsControl {
        setNeedsDisplay()
      }
    }
  }

  override init(frame: CGRect) {
    super.init(frame: frame)
    isOpaque = false
  }

  required init?(coder: NSCoder) {
    super.init(coder: coder)
  }

  override func draw(_ rect: CGRect) {
    guard drawsControl, let ctx = UIGraphicsGetCurrentContext() else { return }

    let diameter: CGFloat = 17
    let circleRect = CGRect(x: 4, y: 3, width: diameter, height: diameter)

    // Outer circle
    if isSelectedRadio {
      ctx.setStrokeColor(UIColor.systemGreen.cgColor)
    }else {
      ctx.setStrokeColor(UIColor.label.cgColor)
    }

    ctx.setLineWidth(1)
    ctx.strokeEllipse(in: circleRect)

    if isSelectedRadio {
      let innerDiameter: CGFloat = 12
      let innerRect = CGRect(
        x: circleRect.midX - innerDiameter / 2,
        y: circleRect.midY - innerDiameter / 2,
        width: innerDiameter,
        height: innerDiameter
      )

      ctx.setFillColor(UIColor.systemGreen.cgColor)
      ctx.fillEllipse(in: innerRect)
    }
  }
  
  private func dispatchInputAndChange() {
      guard let owner = owner else { return }

      let input = MasonInputEvent(
          type: "input",
          data: nil,
          inputType: "insertReplacementText",
          options: MasonEventOptions(
              isComposing: true
          )
      ).apply{ event in
        event.bubbles = true
        event.cancelable = false
      }
      input.target = owner
      owner.node.mason.dispatch(input, owner.node)

      let change = MasonInputEvent(
          type: "change",
          data: nil,
          inputType: "insertReplacementText",
          options: MasonEventOptions(
              isComposing: true
          )
      ).apply{ event in
        event.bubbles = true
        event.cancelable = false
      }
      change.target = owner
      owner.node.mason.dispatch(change, owner.node)
  }
  
  private func setSelected(_ selected: Bool) {
      isSelectedRadio = selected
  }
  
  func setSelectedFromUser(_ selected: Bool) {
      guard selected else { return } // radios can't be deselected by user
      isSelectedRadio = true
      onUserToggle?(true)
      dispatchInputAndChange()
  }


  override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
    selectFromUser()
  }

  func selectFromUser() {
    guard let owner = owner else {
           setSelected(true)
           return
       }

       // If already selected → do nothing (web behavior)
       if isSelectedRadio {
           return
       }

       let before = MasonInputEvent(
           type: "beforeinput",
           data: nil,
           inputType: "insertReplacementText",
           options: MasonEventOptions(
               isComposing: true
           )
       ).apply{ event in
         event.bubbles = true
         event.cancelable = true
       }
       before.target = owner
       owner.node.mason.dispatch(before, owner.node)

       if before.defaultPrevented {
           return
       }

      // todo
       // IMPORTANT: unselect other radios in the same group
       // owner.node.mason.unselectOtherRadios(inGroupOf: owner)

       setSelectedFromUser(true)
  }
}
