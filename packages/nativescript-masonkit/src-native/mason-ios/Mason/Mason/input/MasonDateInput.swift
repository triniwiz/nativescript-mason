//
//  MasonDateInput.swift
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
class MasonDateInput: MasonViewBase {
  internal var owner: MasonElement?
  private let locale = Locale.current
  private let order: [String]
  
  internal let yearInput = MasonDateField()
  internal let monthInput = MasonDateField()
  internal let dayInput = MasonDateField()
  
  private(set) var fields: [UITextField] = []
  private let showButton = UIButton(type: .system)
  private let stack = UIStackView()
  
  // Public API to get/set value like web input
  /// `yyyy-mm-dd`, or empty until every part is filled in.
  var value: String {
    get {
      guard currentDate() != nil, let y = yearInput.text, let m = monthInput.text, let d = dayInput.text else { return "" }
      return "\(y.paddingLeft(toLength: 4, withPad: "0"))-\(m.paddingLeft(toLength: 2, withPad: "0"))-\(d.paddingLeft(toLength: 2, withPad: "0"))"
    }
    set {
      let parts = newValue.split(separator: "-")
      if parts.count == 3 {
        setFields(year: String(parts[0]), month: String(parts[1]), day: String(parts[2]))
      } else if newValue.isEmpty {
        for field in fields { showHint(field) }
      }
    }
  }

  var readOnly = false {
    didSet {
      for field in fields { field.isUserInteractionEnabled = !readOnly }
      showButton.isUserInteractionEnabled = !readOnly
    }
  }

  private var firstDate: Date?
  private var lastDate: Date?

  func setLimits(min: String, max: String) {
    firstDate = Self.date(min)
    lastDate = Self.date(max)
  }

  private static func date(_ value: String) -> Date? {
    let parts = value.split(separator: "-").compactMap { Int($0) }
    guard parts.count == 3 else { return nil }
    return Calendar.current.date(from: DateComponents(year: parts[0], month: parts[1], day: parts[2]))
  }

  private func showHint(_ field: UITextField) {
    field.text = field === yearInput ? "yyyy" : field === monthInput ? "mm" : "dd"
    field.textColor = .placeholderText
  }
  
  init() {
    // Determine order from locale (M/D/Y)
    let pattern = DateFormatter.dateFormat(fromTemplate: "yMd", options: 0, locale: locale) ?? "MdY"
    // The pattern repeats a letter per digit in some locales: "dd/MM/y".
    self.order = pattern.uppercased().reduce(into: []) { parts, char in
      let part = String(char)
      if "YMD".contains(char), !parts.contains(part) { parts.append(part) }
    }
    
    super.init(frame: .zero)
    setupFields()
    setupLayout()
    setupAutoFocus()
    setupButton()
  }
  
  required init?(coder: NSCoder) { fatalError("init(coder:) not implemented") }
  
  // MARK: - Field setup
  private func setupFields() {
    yearInput.configure(maxDigits: 4, hint: "yyyy", width: 40)
    monthInput.configure(maxDigits: 2, hint: "mm", width: 26)
    dayInput.configure(maxDigits: 2, hint: "dd", width: 20)
    
    fields = []
    for part in order {
      switch part {
      case "Y": fields.append(yearInput)
      case "M": fields.append(monthInput)
      case "D": fields.append(dayInput)
      default: break
      }
    }
  }
  
  // MARK: - Layout
  private func setupLayout() {
    stack.axis = .horizontal
    stack.spacing = 2
    stack.alignment = .center
    stack.distribution = .fill
    
    for field in fields {
      stack.addArrangedSubview(field)
    }
    stack.addArrangedSubview(showButton)
    
    addSubview(stack)
  }
  
  override func layoutSubviews() {
    super.layoutSubviews()
    stack.frame = bounds
  }
  
  override var intrinsicContentSize: CGSize {
    let stackSize = stack.systemLayoutSizeFitting(UIView.layoutFittingCompressedSize)
    return CGSize(width: stackSize.width, height: max(stackSize.height, 24))
  }
  
  // MARK: - Auto-focus to next field
  private func setupAutoFocus() {
    for (i, field) in fields.enumerated() {
      field.addTarget(self, action: #selector(textChanged(_:)), for: .editingChanged)
      field.addTarget(self, action: #selector(editingBegan(_:)), for: .editingDidBegin)
      field.addTarget(self, action: #selector(editingEnded(_:)), for: .editingDidEnd)
      field.tag = i
    }
  }
  
  private var isUserEditing = false
  private var committed = MasonCommittedText()
  
  @objc private func editingBegan(_ sender: UITextField) {
    if !isUserEditing { committed.began(value) }
    isUserEditing = true
    MasonFocus.shared.fieldBegan(owner)
    // Clear placeholder text when editing begins
    if sender.textColor == .placeholderText {
      sender.text = ""
      sender.textColor = .label
    }
  }
  
  @objc private func editingEnded(_ sender: UITextField) {
    validateAndCorrect(sender)
    if sender.text?.isEmpty != false { showHint(sender) }
    defer { MasonFocus.shared.resigned(sender) }

       guard let owner = owner else { return }
       guard isUserEditing else { return }

       isUserEditing = false
       guard committed.commit(value) else { return }

       let change = MasonInputEvent(
           type: "change",
           data: value,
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
  
  private func validateAndCorrect(_ field: UITextField) {
    guard let text = field.text, !text.isEmpty else { return }
    guard let value = Int(text) else { return }
    
    if field === monthInput {
      // Month: 1-12
      let corrected = max(1, min(12, value))
      field.text = String(format: "%02d", corrected)
    } else if field === dayInput {
      // Day: 1-31 (adjusted for month if possible)
      let maxDay = maxDayForCurrentMonth()
      let corrected = max(1, min(maxDay, value))
      field.text = String(format: "%02d", corrected)
    } else if field === yearInput {
      // Year: ensure 4 digits, reasonable range
      let corrected = max(1, min(9999, value))
      field.text = String(format: "%04d", corrected)
      // Re-validate day in case of leap year change
      validateAndCorrect(dayInput)
    }
  }
  
  private func maxDayForCurrentMonth() -> Int {
    guard let monthText = monthInput.text, let month = Int(monthText), month >= 1, month <= 12 else {
      return 31
    }
    
    let year: Int
    if let yearText = yearInput.text, let y = Int(yearText), y > 0 {
      year = y
    } else {
      year = Calendar.current.component(.year, from: Date())
    }
    
    var components = DateComponents()
    components.year = year
    components.month = month
    components.day = 1
    
    guard let date = Calendar.current.date(from: components),
          let range = Calendar.current.range(of: .day, in: .month, for: date) else {
      return 31
    }
    
    return range.count
  }

  private func currentDate() -> Date? {
    guard let yearText = yearInput.text, let year = Int(yearText),
          let monthText = monthInput.text, let month = Int(monthText),
          let dayText = dayInput.text, let day = Int(dayText) else {
      return nil
    }

    var components = DateComponents()
    components.year = year
    components.month = month
    components.day = day
    return Calendar.current.date(from: components)
  }

  private func setFields(year: String, month: String, day: String) {
    yearInput.text = year
    yearInput.textColor = .label
    monthInput.text = month
    monthInput.textColor = .label
    dayInput.text = day
    dayInput.textColor = .label
  }

  private func setFields(from date: Date) {
    let comps = Calendar.current.dateComponents([.year, .month, .day], from: date)
    setFields(
      year: String(format: "%04d", comps.year ?? 0),
      month: String(format: "%02d", comps.month ?? 0),
      day: String(format: "%02d", comps.day ?? 0)
    )
  }
  
  @objc private func textChanged(_ sender: UITextField) {
    guard let owner = owner else { return }
        guard isUserEditing else { return }

        let before = MasonInputEvent(
            type: "beforeinput",
            data: value,
            inputType: "insertText",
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

        let text = sender.text ?? ""
        let filtered = text.filter { $0.isNumber }
        if filtered != text {
            sender.text = filtered
        }

        let maxLength = sender.maxDigits
        if filtered.count >= maxLength {
            validateAndCorrect(sender)
            if sender.tag + 1 < fields.count {
                fields[sender.tag + 1].becomeFirstResponder()
            }
        }

        let input = MasonInputEvent(
            type: "input",
            data: value,
            inputType: "insertText",
            options: MasonEventOptions(
                isComposing: true
            )
        ).apply{ event in
          event.bubbles = true
          event.cancelable = false
        }
        input.target = owner
        owner.node.mason.dispatch(input, owner.node)
  }
  
  // MARK: - Calendar button
  private func setupButton() {
    let config = UIImage.SymbolConfiguration(pointSize: 14, weight: .regular)
    let calendarImage = UIImage(systemName: "calendar", withConfiguration: config)
    showButton.setImage(calendarImage, for: .normal)
    showButton.tintColor = .placeholderText
    showButton.setContentHuggingPriority(.required, for: .horizontal)
    showButton.setContentCompressionResistancePriority(.required, for: .horizontal)
    showButton.addTarget(self, action: #selector(showDatePicker), for: .touchUpInside)
  }
  
  @objc func showDatePicker() {
    guard !readOnly, let parentVC = self.parentViewController else { return }

    let pickerController = MasonDatePickerController()
    pickerController.initialDate = currentDate() ?? Date()
    pickerController.picker.minimumDate = firstDate
    pickerController.picker.maximumDate = lastDate
    pickerController.preferredContentSize = CGSize(
      width: min(max(parentVC.view.bounds.width - 32, 320), 380),
      height: 430
    )
    pickerController.onDone = { [weak self] date in
      self?.commitPickerDate(date) ?? true
    }
    pickerController.modalPresentationStyle = .popover

    if let popover = pickerController.popoverPresentationController {
      popover.sourceView = showButton
      popover.sourceRect = showButton.bounds
      popover.permittedArrowDirections = [.up, .down]
      popover.delegate = pickerController
    }

    parentVC.present(pickerController, animated: true)
  }

  private func commitPickerDate(_ date: Date) -> Bool {
    guard let owner = owner else { return true }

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
      return false
    }

    setFields(from: date)

    let input = MasonInputEvent(
      type: "input",
      data: value,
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
      data: value,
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

    return true
  }
}

final class MasonDateField: UITextField {
  override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.began(presses, in: self)
    if !rest.isEmpty { super.pressesBegan(rest, with: event) }
  }

  override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesEnded(rest, with: event) }
  }

  override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
    let rest = MasonFocus.shared.ended(presses, in: self)
    if !rest.isEmpty { super.pressesCancelled(rest, with: event) }
  }
}

private final class MasonDatePickerController: UIViewController, UIPopoverPresentationControllerDelegate {
  let picker = UIDatePicker()
  var initialDate = Date()
  var onDone: ((Date) -> Bool)?

  override func viewDidLoad() {
    super.viewDidLoad()

    view.backgroundColor = .systemBackground

    picker.datePickerMode = .date
    picker.date = initialDate
    if #available(iOS 14.0, *) {
      picker.preferredDatePickerStyle = .inline
    }

    let cancelButton = UIButton(type: .system)
    cancelButton.setTitle("Cancel", for: .normal)
    cancelButton.addTarget(self, action: #selector(cancelTapped), for: .touchUpInside)

    let doneButton = UIButton(type: .system)
    doneButton.setTitle("Done", for: .normal)
    doneButton.titleLabel?.font = .boldSystemFont(ofSize: UIFont.buttonFontSize)
    doneButton.addTarget(self, action: #selector(doneTapped), for: .touchUpInside)

    let spacer = UIView()
    spacer.setContentHuggingPriority(.defaultLow, for: .horizontal)

    let toolbar = UIStackView(arrangedSubviews: [cancelButton, spacer, doneButton])
    toolbar.axis = .horizontal
    toolbar.alignment = .center

    let content = UIStackView(arrangedSubviews: [toolbar, picker])
    content.axis = .vertical
    content.spacing = 8
    content.translatesAutoresizingMaskIntoConstraints = false

    view.addSubview(content)
    NSLayoutConstraint.activate([
      content.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 12),
      content.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -12),
      content.topAnchor.constraint(equalTo: view.topAnchor, constant: 12),
      content.bottomAnchor.constraint(equalTo: view.bottomAnchor, constant: -12)
    ])
  }

  @objc private func cancelTapped() {
    dismiss(animated: true)
  }

  @objc private func doneTapped() {
    let shouldDismiss = onDone?(picker.date) ?? true
    if shouldDismiss {
      dismiss(animated: true)
    }
  }

  func adaptivePresentationStyle(for controller: UIPresentationController) -> UIModalPresentationStyle {
    return .none
  }
}
#endif
