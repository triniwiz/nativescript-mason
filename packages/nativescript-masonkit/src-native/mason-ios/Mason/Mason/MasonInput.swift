//
//  MasonInput.swift
//  Mason
//
//  Created by Osei Fortune on 03/01/2026.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif
import CoreText

// MARK: - Helpers
#if canImport(UIKit)
typealias MasonInputButton = UIButton

/// A colour well that opens Mason's own picker, which says when it closes.
final class MasonColorWell: UIColorWell, UIColorPickerViewControllerDelegate {
  internal weak var owner: MasonElement?
  private var committed = MasonCommittedText()

  override init(frame: CGRect) {
    super.init(frame: frame)
    supportsAlpha = false
    addTarget(self, action: #selector(open), for: .touchUpInside)
  }

  required init?(coder: NSCoder) { fatalError("init(coder:) not implemented") }

  override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
    super.hitTest(point, with: event) == nil ? nil : self
  }

  private var value: String { selectedColor?.toCSS().lowercased() ?? "#000000" }

  @objc func open() {
    guard isEnabled, let controller = parentViewController else { return }
    committed.began(value)
    let picker = UIColorPickerViewController()
    picker.supportsAlpha = false
    picker.selectedColor = selectedColor ?? .black
    picker.delegate = self
    picker.modalPresentationStyle = .popover
    picker.popoverPresentationController?.sourceView = self
    picker.popoverPresentationController?.sourceRect = bounds
    controller.present(picker, animated: true)
  }

  func colorPickerViewController(_ viewController: UIColorPickerViewController, didSelect color: UIColor, continuously: Bool) {
    let before = value
    selectedColor = color
    if value != before { raise("input") }
  }

  func colorPickerViewControllerDidFinish(_ viewController: UIColorPickerViewController) {
    if committed.commit(value) { raise("change") }
  }

  private func raise(_ type: String) {
    guard let owner else { return }
    let event = MasonInputEvent(
      type: type,
      data: value,
      inputType: "insertReplacementText"
    ).apply {
      $0.bubbles = true
      $0.cancelable = false
    }
    event.target = owner
    owner.node.mason.dispatch(event, owner.node)
  }
}

internal extension UITextField {
  private struct AssociatedKeys { static var maxDigits: UInt8 = 0 }
  
  var maxDigits: Int {
    get { objc_getAssociatedObject(self, &AssociatedKeys.maxDigits) as? Int ?? 1 }
    set { objc_setAssociatedObject(self, &AssociatedKeys.maxDigits, newValue, .OBJC_ASSOCIATION_RETAIN_NONATOMIC) }
  }
  
  func configure(maxDigits: Int, hint: String, width: CGFloat) {
    self.maxDigits = maxDigits
    self.keyboardType = .numberPad
    self.textAlignment = .center
    self.font = .systemFont(ofSize: 14)
    self.textColor = .placeholderText
    self.text = hint
    self.borderStyle = .none
    self.widthAnchor.constraint(equalToConstant: width).isActive = true
  }
}
#endif

internal extension String {
  func paddingLeft(toLength: Int, withPad: String) -> String {
    if self.count < toLength {
      return String(repeating: withPad, count: toLength - self.count) + self
    }
    return self
  }
}


#if canImport(UIKit)
internal extension UIView {
  var parentViewController: UIViewController? {
    var responder: UIResponder? = self
    while let r = responder {
      if let vc = r as? UIViewController { return vc }
      responder = r.next
    }
    return nil
  }
}
#endif


@objcMembers
@objc(MasonInput)
public class MasonInput: MasonViewBase,MasonEventTarget, MasonElement, StyleChangeListener{
  func onStyleChange(_ low: UInt64, _ high: UInt64) {
    let state = StateKeys(low: low, high: high)
    let color = state.contains(.color)
    let caretColorChanged = state.contains(.caretColor)
    let size = state.contains(.fontSize)
    let font = state.contains(.fontWeight) || state.contains(.fontStyle) || state.contains(.fontFamily)
    switch self.type {
    case .Text, .Email, .Password, .Tel, .Url, .Number, .Search, .Time, .DatetimeLocal, .Month, .Week:
      if color || caretColorChanged || size || font || state.contains(.textAlign) || state.contains(.direction) || state.contains(.textShadow) {
        syncTextStyle()
      }
    case .Checkbox, .Date, .Radio, .Range, .Color, .File, .Hidden:
      break
    case .Button, .Submit, .Reset, .Select:
      if color || size || font || state.contains(.textAlign) || state.contains(.direction) { syncTextStyle() }
    }
  }
  
  
  required init?(coder: NSCoder) {
    node = NSCMason.shared.createNode()
    mason = NSCMason.shared
    super.init(coder: coder)
  }
  public let node: MasonNode
  
  public let mason: NSCMason
  
  internal lazy var dateInput: MasonDateInput  = {
    let date = MasonDateInput()
    date.owner = self
    return date
  }()
  
  
  internal lazy var textInput: MasonTextInput  = {
    let field = MasonTextInput()
    field.owner = self
    
    if(style.font.uiFont == nil){
      style.font.loadSync(nil)
    }
    if let font = style.font.uiFont {
      field.font = font
    }
    
#if canImport(UIKit)
    field.autocorrectionType = .no
#endif
    return field
  }()
  
  internal lazy var passwordInput: MasonPasswordInput = {
    let input = MasonPasswordInput()
    input.owner = self
    if(style.font.uiFont == nil){
      style.font.loadSync(nil)
    }
    if let font = style.font.uiFont {
      input.font = font
    }
    return input
  }()
  
  
  internal lazy var buttonInput: MasonInputButton  = {
    let btn = MasonInputButton()
#if canImport(UIKit)
    let recognizer = MasonGestureRecognizer(targetView: btn)
    recognizer.owner = self
    btn.addGestureRecognizer(recognizer)
#else
    btn.owner = self
#endif
    return btn
  }()
  
  
  internal lazy var submitInput: MasonInputButton  = {
    let btn = MasonInputButton()
#if canImport(UIKit)
    let recognizer = MasonGestureRecognizer(targetView: btn)
    recognizer.owner = self
    recognizer.isSubmit = true
    btn.addGestureRecognizer(recognizer)
#else
    btn.owner = self
#endif
    return btn
  }()
  
  
  internal lazy var checkboxInput: MasonCheckboxInput  = {
    let cb = MasonCheckboxInput()
    cb.owner = self
    cb.onUserToggle = { [weak self] checked in self?.checkedState = checked }
    return cb
  }()
  
  internal lazy var radioInput: MasonRadioInput  = {
    let rb = MasonRadioInput()
    rb.owner = self
    rb.onUserToggle = { [weak self] checked in self?.checkedState = checked }
    return rb
  }()
  
  internal lazy var rangeInput: MasonRangeInput  = {
    let range = MasonRangeInput()
    range.owner = self
#if canImport(UIKit)
    range.contentVerticalAlignment = .center
    range.maximumValueImage = nil
    range.minimumValueImage = nil
    range.setMinimumTrackImage(rangeTrackImage(fillColor: UIColor.systemGreen), for: .normal)
    range.setMinimumTrackImage(rangeTrackImage(fillColor: .systemGreen.darker()), for: .highlighted)
    
    range.setMaximumTrackImage(rangeTrackImage(fillColor: .systemGray5), for: .normal)
    range.setMaximumTrackImage(rangeTrackImage(fillColor: .systemGray5.darker()), for: .highlighted)
    
    range.setThumbImage(rangeThumbImage(innerColor: .systemGray.darker()), for: .normal)
    range.setThumbImage(rangeThumbImage(innerColor: .systemGreen.darker()), for: .highlighted)
#endif
    
    return range
  }()
  
  internal lazy var colorInput: MasonColorWell = {
    let well = MasonColorWell()
    well.selectedColor = .black
    well.owner = self
    return well
  }()

  internal lazy var selectInput: MasonSelectInput = {
    let select = MasonSelectInput()
    select.owner = self
    return select
  }()

  /// The lines of a `<select>`; see `SelectLine.parse`.
  public var options: String {
    get { selectInput.options }
    set {
      guard newValue != selectInput.options else { return }
      selectInput.options = newValue
      invalidateLayout()
    }
  }

  /// The chosen option of a `<select>`, counted without group titles; -1 for none.
  public var selectedIndex: Int {
    get { selectInput.selectedIndex }
    set { selectInput.selectedIndex = newValue }
  }

  /// The most UTF-16 units a user can enter; -1 for no limit.
  public var maxLength: Int = -1 {
    didSet { applyLimits() }
  }

  /// The text can be selected and copied but not edited.
  public var readOnly: Bool = false {
    didSet { applyLimits() }
  }

  private var dateLimits = ("", "")
  private var rangeScale = RangeScale()

  /// `min`, `max` and `step` as written.
  public func setBounds(_ min: String, max: String, step: String) {
    rangeScale = RangeScale(min: min, max: max, step: step)
    dateLimits = (min, max)
    applyLimits()
  }

  private func applyLimits() {
    switch type {
    case .Text, .Email, .Url, .Tel, .Number, .Search, .Time, .DatetimeLocal, .Month, .Week:
      textInput.maxLength = maxLength
      if textInput.readOnly != readOnly { textInput.readOnly = readOnly }
    case .Password:
      passwordInput.maxLength = maxLength
      if passwordInput.readOnly != readOnly { passwordInput.readOnly = readOnly }
    case .Range:
      rangeInput.scale = rangeScale
    case .Date:
      dateInput.readOnly = readOnly
      dateInput.setLimits(min: dateLimits.0, max: dateLimits.1)
    default:
      break
    }
  }

  /// Does what a tap on the control does: toggles it, or opens its picker or menu.
  public func activateControl() {
    guard !disabled else { return }
    switch type {
    case .Checkbox: checkboxInput.toggleFromUser()
    case .Radio: radioInput.selectFromUser()
    case .Color: colorInput.open()
    case .File: fileInput.open()
    case .Date: dateInput.showDatePicker()
    case .Select: selectInput.open()
    default: break
    }
  }
  
  public var multiple: Bool = false {
    didSet {
      if(initializing){
        return
      }
      if type == .File {
        fileInput.labelText = "No file\(multiple ? "s" : "") selected"
      }
    }
  }
  
  internal lazy var fileInput: MasonFileInput = {
    let control = MasonFileInput()
    control.owner = self
    control.configure(attributes: node.getDefaultAttributes())
    control.onContentSizeChanged = { [weak self] in
      self?.invalidateLayout()
    }
    return control
  }()
  
  public var accept: String = "*/*"

  /// `disabled`: the control takes no touches or focus, and native controls draw disabled.
  public var disabled: Bool = false {
    didSet {
      if oldValue != disabled { applyDisabled() }
    }
  }

  private func applyDisabled() {
    isUserInteractionEnabled = !disabled && type != .Hidden
    node.isDisabledControl = disabled
    let showsText = Self.uaKind(type) != .bare
    for subview in subviews {
      (subview as? UIControl)?.isEnabled = !disabled
      subview.alpha = disabled && !showsText ? 0.4 : 1
    }
    syncTextStyle()
#if canImport(UIKit)
    if disabled {
      endEditing(true)
      accessibilityTraits.insert(.notEnabled)
    } else {
      accessibilityTraits.remove(.notEnabled)
    }
#else
    if disabled { endEditing(true) }
    setAccessibilityEnabled(!disabled && type != .Hidden)
#endif
  }
  
  
  public var uiView: UIView {
    self
  }
  
  public var style: MasonStyle {
    return node.style
  }
  
  private var initializing = true

  // The checked state outlives widget swaps on `type` changes; the widgets mirror it.
  private var checkedState = false {
    didSet {
      if oldValue != checkedState {
        onCheckedChange?(checkedState)
      }
    }
  }

  /// Called whenever the checked state changes, from a tap or from code.
  public var onCheckedChange: ((Bool) -> Void)?

  /// CSS `appearance`. Under `.None` a checkbox or radio draws as its CSS box while the undrawn
  /// native control still handles taps. Not `appearance`: that's UIAppearance's class method.
  public var cssAppearance: MasonInputAppearance = .Auto {
    didSet {
      if oldValue != cssAppearance {
        applyAppearance()
      }
    }
  }

  internal var drawsNativeControl: Bool {
    return cssAppearance == .Auto || !MasonInput.isCheckable(type)
  }

  private func applyAppearance() {
    switch type {
    case .Checkbox:
      checkboxInput.drawsControl = drawsNativeControl
    case .Radio:
      radioInput.drawsControl = drawsNativeControl
    case .Select:
      selectInput.drawsChevron = cssAppearance == .Auto
      invalidateLayout()
    default:
      break
    }
    setNeedsDisplay()
  }
  // A checkbox or radio value is the string it submits, "on" unless set, never its checked state.
  private var checkableValue = "on"
  private var hiddenValue = ""
  private var displayBeforeHidden: Display?
  private var enforcingHiddenDisplay = false

  /// A native `display` write while hidden is kept for when the type changes back.
  internal func interceptDisplayWhileHidden(_ value: Display) -> Bool {
    guard type == .Hidden && !enforcingHiddenDisplay else { return false }
    displayBeforeHidden = value
    return true
  }

  internal func enforceHiddenDisplay() {
    guard type == .Hidden && !enforcingHiddenDisplay else { return }
    let current = node.style.display
    displayBeforeHidden = current
    if current != .None {
      enforcingHiddenDisplay = true
      node.style.display = .None
      enforcingHiddenDisplay = false
    }
  }

  /// Setting `checked` from code fires no events, as on the web.
  public var checked: Bool {
    get { checkedState }
    set {
      checkedState = newValue
      applyChecked()
    }
  }

  private func applyChecked() {
    switch type {
    case .Checkbox:
      checkboxInput.isChecked = checkedState
    case .Radio:
      radioInput.isSelectedRadio = checkedState
    default:
      break
    }
  }

  private static func isCheckable(_ type: MasonInputType) -> Bool {
    return type == .Checkbox || type == .Radio
  }

  // As on the web, the value survives a type change and a checkbox or radio keeps its own:
  // captured in `willSet` from the old widget, re-applied in `didSet` after the rebuild.
  private var pendingTypeSwitchValue: String?
  public var type: MasonInputType = .Text {
    willSet {
      if !initializing && !MasonInput.isCheckable(type) && !MasonInput.isCheckable(newValue) {
        pendingTypeSwitchValue = self.value
      }
    }
    didSet {
      if(initializing){
        return
      }
      configureInput(type, previous: oldValue)
      applyChecked()
      applyAppearance()
      invalidateLayout()
      if let previousValue = pendingTypeSwitchValue {
        self.value = previousValue
        pendingTypeSwitchValue = nil
      }
    }
  }
  
  /// Where the text's selection starts and ends, in UTF-16 units; 0 for a type without a text field.
  public var selectionStart: Int {
    type == .Password ? passwordInput.selectionStart : isTextField ? textInput.selectionStart : 0
  }

  public var selectionEnd: Int {
    type == .Password ? passwordInput.selectionEnd : isTextField ? textInput.selectionEnd : 0
  }

  @objc(selectFrom:to:)
  public func select(from start: Int, to end: Int) {
    if type == .Password {
      passwordInput.select(from: start, to: end)
    } else if isTextField {
      textInput.select(from: start, to: end)
    }
  }

  private var isTextField: Bool {
    switch type {
    case .Text, .Email, .Url, .Tel, .Number, .Search, .Time, .DatetimeLocal, .Month, .Week: return true
    default: return false
    }
  }

  public var size: Int32 = 20 {
    didSet {
      invalidateLayout()
    }
  }
  public var value: String {
    set {
      switch type {
      case .Text, .Email, .Url, .Tel, .Number, .Search, .Time, .DatetimeLocal, .Month, .Week:
        textInput.text = newValue
      case .Password:
        passwordInput.text = newValue
      case .Button, .Submit, .Reset:
        let attributes = node.getDefaultAttributes()
        let title = NSAttributedString(string: newValue, attributes: attributes)
        if(type == MasonInputType.Submit){
          submitInput.setAttributedTitle(title, for: .normal)
        }else {
          buttonInput.setAttributedTitle(title, for: .normal)
        }
      case .Checkbox:
        checkableValue = newValue
      case .Date:
        dateInput.value = newValue
      case .Radio:
        checkableValue = newValue
      case .Range:
        rangeInput.cssValue = newValue
      case .Color:
        if let color = UIColor(css: newValue) {
          colorInput.selectedColor = color
        }
      case .File:
        fileInput.labelText = newValue
      case .Hidden:
        hiddenValue = newValue
      case .Select:
        break
      }
    }
    get {
      switch type {
      case .Text, .Email, .Url, .Tel, .Number, .Search, .Time, .DatetimeLocal, .Month, .Week:
        return textInput.text ?? ""
      case .Password:
        return passwordInput.text ?? ""
      case .Button, .Reset:
        return buttonInput.currentAttributedTitle?.string ?? ""
      case .Submit:
        return submitInput.currentAttributedTitle?.string ?? ""
      case .Checkbox:
        return checkableValue
      case .Date:
        return dateInput.value
      case .Radio:
        return checkableValue
      case .Range:
        return rangeInput.cssValue
      case .Color:
        // As on the web: lowercase #rrggbb, no alpha.
        return colorInput.selectedColor?.toCSS().lowercased() ?? "#000000"
      case .File:
        return fileInput.labelText
      case .Hidden:
        return hiddenValue
      case .Select:
        return selectInput.selectedLabel
      }
    }
  }
  
  
  
  public var valueAsNumber: Double {
    get {
      switch type {
      case .Range:
        return rangeInput.number
      case .Text, .Email, .Url, .Tel, .Number, .Search, .Time, .DatetimeLocal, .Month, .Week:
        if let txt = textInput.text, let d = Double(txt) { return d }
        return Double.nan
      case .Password:
        if let txt = passwordInput.text, let d = Double(txt) { return d }
        return Double.nan
      case .Date:
        if let d = valueAsDate { return d.timeIntervalSince1970 }
        return Double.nan
      default:
        return Double.nan
      }
    }
    set {
      if newValue.isNaN {
        value = ""
        return
      }
      
      switch type {
      case .Range:
        value = String(newValue)
      case .Text, .Email, .Url, .Tel, .Number, .Search, .Time, .DatetimeLocal, .Month, .Week, .Password:
        value = String(newValue)
      case .Date:
        let date = Date(timeIntervalSince1970: newValue)
        valueAsDate = date
      default:
        value = String(newValue)
      }
    }
  }
  
  public var valueAsDate: Date? {
    get {
      let iso = ISO8601DateFormatter()
      let simple = DateFormatter()
      simple.calendar = Calendar(identifier: .gregorian)
      simple.locale = Locale(identifier: "en_US_POSIX")
      simple.timeZone = TimeZone(secondsFromGMT: 0)
      simple.dateFormat = "yyyy-MM-dd"
      
      switch type {
      case .Date:
        let s = dateInput.value
        if let d = simple.date(from: s) { return d }
        return nil
      case .Text, .Email, .Url, .Tel:
        if let d = iso.date(from: value) { return d }
        if let d = simple.date(from: value) { return d }
        return nil
      case .Password:
        if let txt = passwordInput.text {
          if let d = iso.date(from: txt) { return d }
          if let d = simple.date(from: txt) { return d }
        }
        return nil
      default:
        return nil
      }
    }
    set {
      guard let d = newValue else {
        value = ""
        return
      }
      
      let simple = DateFormatter()
      simple.calendar = Calendar(identifier: .gregorian)
      simple.locale = Locale(identifier: "en_US_POSIX")
      simple.timeZone = TimeZone(secondsFromGMT: 0)
      simple.dateFormat = "yyyy-MM-dd"
      
      switch type {
      case .Date:
        dateInput.value = simple.string(from: d)
        value = dateInput.value
      case .Text, .Email, .Url, .Tel, .Search, .Time, .DatetimeLocal, .Month, .Week, .Password:
        value = simple.string(from: d)
      default:
        value = simple.string(from: d)
      }
    }
  }
  
  public var placeholder: String = "" {
    didSet {
      switch type {
      case .Text, .Email, .Number, .Tel, .Url, .Search, .Time, .DatetimeLocal, .Month, .Week:
        textInput.placeholder = placeholder
      case .Password:
        syncTextStyle()
      case .Button, .Reset:
        break
      case .Checkbox:
        break
      case .Date:
        break
      case .Radio:
        break
      case .Range:
        break
      case .Color:
        break
      case .File:
        break
      case .Submit:
        break
      case .Hidden, .Select:
        break
      }
    }
  }
  
  public override func draw(_ rect: CGRect) {
    if type == .Hidden {
      return
    }

    guard let context = UIGraphicsGetCurrentContext() else {
      return
    }

    let hasBackground = style.mBackground.color != nil || !style.mBackground.layers.isEmpty
    let hasBoxShadow = !style.boxShadows.isEmpty

    style.mBorderRender.resolve(for: bounds)
    let borderWidths = style.mBorderRender.cachedWidths
    let hasRadii = style.mBorderRender.hasRadii()

    // Outset shadows are handled by MasonShadowLayer

    // Block 1: Background with border-radius clip
    if hasBackground {
      let innerRect = bounds.inset(by: UIEdgeInsets(
        top: borderWidths.top,
        left: borderWidths.left,
        bottom: borderWidths.bottom,
        right: borderWidths.right
      ))

      context.saveGState()
      if hasRadii {
        let innerRadius = style.mBorderRender.radius.insetByBorderWidths(borderWidths)
        let innerPath = style.mBorderRender.getClipPath(rect: innerRect, radius: innerRadius)
        context.addPath(innerPath.cgPath)
        context.clip()
      }
      style.mBackground.draw(on: self, in: context, rect: innerRect)
      context.restoreGState()
    }

    // Inset box shadows (render on top of background)
    if hasBoxShadow {
      style.mBoxShadowRenderer.drawInsetShadows(in: context, rect: bounds, borderRenderer: style.mBorderRender)
    }

    switch(self.type){
    case .Radio, .Checkbox:
      // Under `appearance: none` the CSS box stands in for the native control.
      if !drawsNativeControl {
        style.mBorderRender.draw(in: context, rect: bounds)
      }
      break
    case .Range,.Color:
      break
    default:
      style.mBorderRender.draw(in: context, rect: bounds)
      break
    }

    style.applyResolvedFilter(in: context, rect: bounds, view: self)
  }

  private func measureText(_ text: String) -> CGSize {
    let attributes = node.getDefaultAttributes()
    let attString = NSAttributedString(string: text, attributes: attributes)
    let framesetter = CTFramesetterCreateWithAttributedString(attString)
    return CTFramesetterSuggestFrameSizeWithConstraints(framesetter, CFRange(location: 0,length: attString.length), nil, .init(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude), nil)
  }
  
  /// Where the text sits in a content box `height` device pixels tall, which centers it. Controls
  /// without text have no baseline and sit on their bottom edge.
  private func baseline(inHeight height: CGFloat) -> CGFloat? {
    switch type {
    case .Checkbox, .Radio:
      // The drawn box ends above the view's edge.
      return drawsNativeControl ? height - 3 * CGFloat(NSCMason.scale) : nil
    case .Range, .Color, .Hidden: return nil
    default:
      let font = style.textFont
      let scale = CGFloat(NSCMason.scale)
      return (height - font.lineHeight * scale) / 2 + font.ascender * scale
    }
  }

  init(mason doc: NSCMason, type: MasonInputType = .Text) {
    node = doc.createNode()
    mason = doc
    super.init(frame: .zero)
    contentMode = .redraw
    setup(mason, type)
    node.view = self
    node.measureFunc = { [weak self] known, available in
      guard let self = self else { return .zero }
      if self.type == .Hidden { return .zero }
      if available.width == TextEngine.baselineQuery, let known, let baseline = self.baseline(inHeight: known.height) {
        return CGSize(width: baseline, height: TextEngine.baselineQuery)
      }
      var size = CGSize(width: 300, height: 150)
      let ch = self.measureText("0")
      let scale = CGFloat(NSCMason.scale)
      switch self.type {
      case .Text, .Email, .Password, .Url, .Tel, .Number, .Search, .Time, .DatetimeLocal, .Month, .Week:
        size.width = max(CGFloat(self.size) * (ch.width * scale) , 150)
        size.height = ch.height * scale
      case .Button, .Submit, .Reset:
        let value = self.measureText(self.value)
        size.width = ceil(value.width * scale)
        size.height = (value.height > 0 ? value : ch).height * scale
        break
      case .Color:
        size.width = 32 * scale
        size.height = 32 * scale
        break
      case .Checkbox, .Radio:
        size.width =  24 * scale
        size.height = 24 * scale
        break
      case .Date:
        let intrinsic = self.dateInput.intrinsicContentSize
        size.width = intrinsic.width * scale
        size.height = intrinsic.height * scale
        break
      case .Range:
        size.width = 160 * scale
        size.height = 20 * scale
        break
      case .File:
        let intrinsic = self.fileInput.intrinsicContentSize
        size.width = intrinsic.width * scale
        size.height = intrinsic.height * scale
        break
      case .Select:
        let content = self.selectInput.contentSize
        size.width = ceil(content.width * scale)
        size.height = ceil(content.height * scale)
        break
      case .Hidden:
        return .zero
      }
      if let known = known {
        if(!known.width.isNaN && known.width.isFinite){
          size.width = known.width
        }

        if(!known.height.isNaN && known.height.isFinite){
          size.height = known.height
        }
      }
      return size
    }
    node.setMeasureFunction(node.measureFunc!)
    //self.delegate = self
    style.setStyleChangeListener(listener: self)
    isOpaque = false
  }
  
  
  /// Core's placeholder-color; nil keeps the system placeholder color.
  public var placeholderColor: UIColor? {
    didSet { syncTextStyle() }
  }

  // The text fields take the element's font, color and alignment, and the placeholder follows them.
  internal func syncTextStyle() {
    let attrs = node.getDefaultAttributes()
    var font: UIFont? = nil
    if let value = attrs[.font], CFGetTypeID(value as CFTypeRef) == CTFontGetTypeID() {
      font = unsafeBitCast(value as CFTypeRef, to: UIFont.self)
    }
    let alignment = style.controlTextAlignment
    let direction = style.writingDirection
    let color = UIColor.colorFromARGB(style.resolvedColor)
    let caret = UIColor.colorFromARGB(style.resolvedCaretColor)
    let placeholderColor = self.placeholderColor ?? .placeholderText
    switch type {
    case .Password:
      if let font = font { passwordInput.font = font }
      passwordInput.textColor = color
      passwordInput.tintColor = caret
      passwordInput.textAlignment = alignment
      let paragraph = NSMutableParagraphStyle()
      paragraph.alignment = alignment
      paragraph.baseWritingDirection = direction
      var placeholderAttrs: [NSAttributedString.Key: Any] = [.foregroundColor: placeholderColor, .paragraphStyle: paragraph]
      if let font = font { placeholderAttrs[.font] = font }
#if canImport(UIKit)
      // A UITextField takes a single shadow per character: the first, top-most CSS layer.
      let shadow = style.resolvedTextShadows.first?.nsShadow
      var textAttrs = passwordInput.defaultTextAttributes
      textAttrs[.shadow] = shadow
      passwordInput.defaultTextAttributes = textAttrs
      placeholderAttrs[.shadow] = shadow
#endif
      passwordInput.attributedPlaceholder = NSAttributedString(string: placeholder, attributes: placeholderAttrs)
    case .Text, .Email, .Url, .Tel, .Number, .Search, .Time, .DatetimeLocal, .Month, .Week:
      if let font = font { textInput.font = font }
      textInput.textColor = color
      textInput.tintColor = caret
      textInput.textAlignment = alignment
      textInput.writingDirection = direction
      textInput.placeholderLabel.textColor = placeholderColor
#if canImport(UIKit)
      textInput.textShadows = style.resolvedTextShadows
#endif
    case .Button, .Submit, .Reset:
      value = value
    case .Select:
      selectInput.textAttributes = attrs
      selectInput.textColor = color
    default:
      break
    }
  }

  // The padding and the border belong to the control.
  internal func controlTakes(_ hit: UIView?) -> UIView? {
    hit === self ? subviews.last { !$0.isHidden } ?? hit : hit
  }

#if !canImport(UIKit)
  public override func hitTest(_ point: NSPoint) -> NSView? {
    controlTakes(super.hitTest(point))
  }
#endif

  public override func layoutSubviews() {
    super.layoutSubviews()
    style.updateShadowLayer(for: bounds)
    autoComputeIfRoot()
    // The native control sits inside the padding and the border, as CSS lays out content.
    let layout = node.computedLayout
    let scale = CGFloat(NSCMason.scale)
    func side(_ value: Float) -> CGFloat { value.isFinite ? max(0, CGFloat(value) / scale) : 0 }
    let insets = UIEdgeInsets(
      top: side(layout.paddingTop) + side(layout.borderTop),
      left: side(layout.paddingLeft) + side(layout.borderLeft),
      bottom: side(layout.paddingBottom) + side(layout.borderBottom),
      right: side(layout.paddingRight) + side(layout.borderRight)
    )
    let inputSize = bounds.inset(by: insets)
    switch type {
    case .Text, .Email, .Url, .Tel, .Number, .Search, .Time, .DatetimeLocal, .Month, .Week:
      textInput.frame = inputSize
      break
    case .Password:
      passwordInput.frame = inputSize
      break
    case .Button, .Reset:
      buttonInput.frame = inputSize
      break
    case .Checkbox:
      checkboxInput.frame = bounds
      break
    case .Radio:
      radioInput.frame = bounds
      break
    case .Range:
      rangeInput.frame = inputSize
      break
    case .Color:
      colorInput.frame = inputSize
      break
    case .File:
      fileInput.frame = inputSize
      break
    case .Date:
      dateInput.frame = inputSize
      break
    case .Submit:
      submitInput.frame = inputSize
      break
    case .Select:
      selectInput.frame = bounds
      selectInput.insets = insets
      break
    case .Hidden:
      break
    default:
      break
    }
  }
  
  private enum UaKind { case field, button, bare }

  private static func uaKind(_ type: MasonInputType) -> UaKind {
    switch type {
    case .Text, .Email, .Password, .Tel, .Url, .Number, .Search, .Time, .DatetimeLocal, .Month, .Week, .Select: return .field
    case .Button, .Submit, .Reset: return .button
    default: return .bare
    }
  }

  // The UA defaults act like a user-agent stylesheet: they change only with the kind of
  // control, so switching text to password keeps the author's padding and border.
  private func applyUaStyle(_ kind: UaKind) {
    let scale = NSCMason.scale
    node.isButton = kind == .button
    configure { style in
      switch kind {
      case .field:
        style.border = "1 solid #767676"
        style.borderRadius = "4"
        style.background = ""
        style.padding = MasonRect(.Points(scale), .Points(scale * 2), .Points(scale), .Points(scale * 2))
        style.textAlign = TextAlign.Start
      case .button:
        style.border = "1 solid #767676"
        style.borderRadius = "4"
        style.background = "#efefef"
        style.padding = MasonRect(.Points(scale), .Points(scale * 6), .Points(scale), .Points(scale * 6))
        style.textAlign = TextAlign.Center
      case .bare:
        style.border = ""
        style.borderRadius = ""
        style.background = ""
        style.padding = MasonRect(uniform: .Zero)
        style.textAlign = TextAlign.Auto
      }
    }
  }

  private func configureInput(_ type: MasonInputType, previous: MasonInputType?){
    if(!initializing){
      for subview in subviews {
        subview.removeFromSuperview()
      }
    }
    if previous == .Hidden && type != .Hidden {
      node.style.display = displayBeforeHidden ?? .InlineBlock
      displayBeforeHidden = nil
      isUserInteractionEnabled = !disabled
#if canImport(UIKit)
      accessibilityElementsHidden = false
#else
      setAccessibilityEnabled(!disabled)
#endif
    }
    let kind = MasonInput.uaKind(type)
    if previous.map({ MasonInput.uaKind($0) != kind }) ?? (kind != .bare) {
      applyUaStyle(kind)
    }
    switch type {
    case .Text, .Email, .Password, .Tel, .Url, .Number, .Search, .Time, .DatetimeLocal, .Month, .Week:
      textInput.tintColor = UIColor.colorFromARGB(style.resolvedCaretColor)
#if canImport(UIKit)
      textInput.returnKeyType = .default
      textInput.autocapitalizationType = .sentences
      switch(type){
      case .Search:
        textInput.keyboardType = .webSearch
        textInput.returnKeyType = .search
        break
      case .Tel:
        textInput.keyboardType = .phonePad
      case .Url:
        textInput.keyboardType = .URL
        textInput.autocapitalizationType = .none
      case .Email:
        textInput.keyboardType = .emailAddress
        textInput.autocapitalizationType = .none
        break
      case .Number:
        textInput.keyboardType = .decimalPad
        break
      case .Time, .DatetimeLocal, .Month, .Week:
        textInput.keyboardType = .numbersAndPunctuation
        break
      case .Password:
        // For password use a real secure `UITextField` instead of `UITextView`.
        passwordInput.isSecureTextEntry = true
        passwordInput.textContentType = .password
        passwordInput.autocapitalizationType = .none
        passwordInput.autocorrectionType = .no
        break
      default:
        textInput.keyboardType = .default
        break
      }
#endif
      if type == .Password {
        addSubview(passwordInput)
      } else {
        addSubview(textInput)
      }
      syncTextStyle()
    case .Date:
      addSubview(dateInput)
      break
    case .Button, .Submit, .Reset:
      if(type == MasonInputType.Submit){
        addSubview(submitInput)
      }else {
        addSubview(buttonInput)
      }
      break
    case .Checkbox:
      addSubview(checkboxInput)
      break
    case .Radio:
      addSubview(radioInput)
      break
    case .Range:
      addSubview(rangeInput)
      break
    case .Color:
      addSubview(colorInput)
      break
    case .File:
      addSubview(fileInput)
      break
    case .Select:
      addSubview(selectInput)
      syncTextStyle()
      break
    case .Hidden:
      if previous != .Hidden {
        displayBeforeHidden = previous == nil ? .InlineBlock : node.style.display
      }
      enforcingHiddenDisplay = true
      node.style.display = .None
      enforcingHiddenDisplay = false
      isHidden = true
      isUserInteractionEnabled = false
      endEditing(true)
#if canImport(UIKit)
      accessibilityElementsHidden = true
#else
      setAccessibilityEnabled(false)
#endif
    default:
      break
    }
    applyLimits()
    if disabled { applyDisabled() }
  }
  
  private func setup(_ mason: NSCMason, _ type: MasonInputType){
    node.style.prepareMut()
    node.style.setUInt8(StyleKeys.ITEM_IS_REPLACED, 1)
    node.style.display = Display.InlineBlock
    self.type = type
    configureInput(type, previous: nil)
    initializing = false
  }
}
