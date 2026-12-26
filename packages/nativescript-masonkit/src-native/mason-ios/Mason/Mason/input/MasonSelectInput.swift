//
//  MasonSelectInput.swift
//  Mason
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

private let chevronSize = CGSize(width: 9, height: 4.5)
private let chevronRoom: CGFloat = 18

/// The control of a `<select>`: shows the chosen option and opens the menu.
final class MasonSelectInput: UIControl {
  internal weak var owner: MasonElement?

  private let label = UILabel()
  private let chevron = CAShapeLayer()
  private var lines: [SelectLine] = []
  private var widest: CGFloat?

  /// See `SelectLine.parse`.
  var options = "" {
    didSet {
      guard oldValue != options else { return }
      lines = SelectLine.parse(options)
      widest = nil
      showSelected()
    }
  }

  /// The chosen option, counted without group titles; -1 for none.
  var selectedIndex = -1 {
    didSet { showSelected() }
  }

  var drawsChevron = true {
    didSet {
      chevron.isHidden = !drawsChevron
      relayout()
    }
  }

  /// Room the padding and border take; a press there opens the menu too.
  var insets = UIEdgeInsets.zero {
    didSet { if oldValue != insets { relayout() } }
  }

  var textAttributes: [NSAttributedString.Key: Any] = [:] {
    didSet {
      widest = nil
      showSelected()
    }
  }

  var textColor = UIColor.black {
    didSet {
      chevron.strokeColor = textColor.cgColor
      showSelected()
    }
  }

  override init(frame: CGRect) {
    super.init(frame: frame)
    chevron.fillColor = nil
    chevron.strokeColor = textColor.cgColor
    chevron.lineWidth = 1.5
    chevron.lineCap = .round
    chevron.lineJoin = .round
    addSubview(label)
#if canImport(UIKit)
    layer.addSublayer(chevron)
    showsMenuAsPrimaryAction = true
    isContextMenuInteractionEnabled = true
    isAccessibilityElement = true
    accessibilityTraits = .button
#else
    label.isEditable = false
    label.isSelectable = false
    label.isBordered = false
    label.drawsBackground = false
    label.cell?.usesSingleLineMode = true
    wantsLayer = true
    layer?.addSublayer(chevron)
    setAccessibilityElement(true)
    setAccessibilityRole(.popUpButton)
#endif
  }

  convenience init() {
    self.init(frame: .zero)
  }

  required init?(coder: NSCoder) { fatalError("init(coder:) not implemented") }

  private func relayout() {
#if canImport(UIKit)
    setNeedsLayout()
#else
    needsLayout = true
#endif
  }

  /// The label of the chosen option, empty for none.
  var selectedLabel: String {
    guard let line = line(of: selectedIndex) else { return "" }
    return lines[line].label
  }

  private func line(of index: Int) -> Int? {
    guard index >= 0 else { return nil }
    var left = index
    for (at, line) in lines.enumerated() where !line.isTitle {
      if left == 0 { return at }
      left -= 1
    }
    return nil
  }

  private func showSelected() {
    let text = selectedLabel
    var attributes = textAttributes
    attributes[.foregroundColor] = textColor
    let shown = NSMutableParagraphStyle()
    if let style = attributes[.paragraphStyle] as? NSParagraphStyle { shown.setParagraphStyle(style) }
    shown.lineBreakMode = .byTruncatingTail
    attributes[.paragraphStyle] = shown
    let string = NSAttributedString(string: text, attributes: attributes)
#if canImport(UIKit)
    label.attributedText = string
    accessibilityValue = text
#else
    label.attributedStringValue = string
    setAccessibilityValue(text)
#endif
  }

  /// The size that fits the widest option, without the insets.
  var contentSize: CGSize {
    let width = widest ?? lines.reduce(0) { max($0, ($1.label as NSString).size(withAttributes: textAttributes).width) }
    widest = width
    return CGSize(width: ceil(width) + (drawsChevron ? chevronRoom : 0), height: ("0" as NSString).size(withAttributes: textAttributes).height)
  }

  override func layoutSubviews() {
    super.layoutSubviews()
    let content = bounds.inset(by: insets)
    let room = drawsChevron ? min(chevronRoom, content.width) : 0
#if canImport(UIKit)
    let rtl = effectiveUserInterfaceLayoutDirection == .rightToLeft
    label.frame = CGRect(x: content.minX + (rtl ? room : 0), y: content.minY, width: content.width - room, height: content.height)
    let flipped = false
#else
    let rtl = userInterfaceLayoutDirection == .rightToLeft
    let height = min(label.fittingSize.height, content.height)
    label.frame = CGRect(x: content.minX + (rtl ? room : 0), y: content.midY - height / 2, width: content.width - room, height: height)
    let flipped = !isFlipped
#endif
    let x = rtl ? content.minX : content.maxX - chevronSize.width
    let top = content.midY - chevronSize.height / 2
    let edge = flipped ? top + chevronSize.height : top
    let tip = flipped ? top : top + chevronSize.height
    let path = CGMutablePath()
    path.move(to: CGPoint(x: x, y: edge))
    path.addLine(to: CGPoint(x: x + chevronSize.width / 2, y: tip))
    path.addLine(to: CGPoint(x: x + chevronSize.width, y: edge))
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    chevron.path = path
    CATransaction.commit()
  }

  /// What the menu does for a press on an option.
  func pick(_ index: Int) {
    guard let line = line(of: index), !lines[line].isDisabled, index != selectedIndex else { return }
    selectedIndex = index
    guard let owner else { return }
    for type in ["input", "change"] {
      let event = MasonInputEvent(
        type: type,
        data: lines[line].label,
        inputType: "insertReplacementText",
        options: MasonEventOptions(isComposing: true)
      ).apply {
        $0.bubbles = true
        $0.cancelable = false
      }
      event.target = owner
      owner.node.mason.dispatch(event, owner.node)
    }
  }

#if canImport(UIKit)
  func makeMenu() -> UIMenu {
    var children: [UIMenuElement] = []
    var group: [UIMenuElement] = []
    var title: String?
    var index = 0
    func closeGroup() {
      if let title { children.append(UIMenu(title: title, options: .displayInline, children: group)) }
      title = nil
      group = []
    }
    for line in lines {
      if line.isTitle {
        closeGroup()
        title = line.label
        continue
      }
      if !line.isGrouped { closeGroup() }
      let at = index
      index += 1
      let action = UIAction(
        title: line.label,
        attributes: line.isDisabled ? .disabled : [],
        state: at == selectedIndex ? .on : .off
      ) { [weak self] _ in self?.pick(at) }
      if title != nil { group.append(action) } else { children.append(action) }
    }
    closeGroup()
    return UIMenu(children: children)
  }

  override func contextMenuInteraction(_ interaction: UIContextMenuInteraction, configurationForMenuAtLocation location: CGPoint) -> UIContextMenuConfiguration? {
    guard isEnabled, !lines.isEmpty else { return nil }
    let configuration = UIContextMenuConfiguration(actionProvider: { [weak self] _ in self?.makeMenu() })
    if #available(iOS 16.0, *) { configuration.preferredMenuElementOrder = .fixed }
    return configuration
  }

  /// Opens the menu; iOS has no way to before 17.4.
  func open() {
    guard isEnabled else { return }
    if #available(iOS 17.4, visionOS 1.1, *) { performPrimaryAction() }
  }
#else
  func makeMenu() -> NSMenu {
    let menu = NSMenu()
    menu.autoenablesItems = false
    var index = 0
    for line in lines {
      if line.isTitle {
        menu.addItem(.sectionHeader(title: line.label))
        continue
      }
      let item = NSMenuItem(title: line.label, action: #selector(picked(_:)), keyEquivalent: "")
      item.target = self
      item.tag = index
      item.isEnabled = !line.isDisabled
      item.indentationLevel = line.isGrouped ? 1 : 0
      item.state = index == selectedIndex ? .on : .off
      menu.addItem(item)
      index += 1
    }
    return menu
  }

  @objc private func picked(_ item: NSMenuItem) { pick(item.tag) }

  /// Opens the menu with the chosen option over the control.
  func open() {
    guard isEnabled, !lines.isEmpty else { return }
    let menu = makeMenu()
    menu.minimumWidth = bounds.width
    menu.popUp(positioning: line(of: selectedIndex).map { menu.items[$0] }, at: CGPoint(x: 0, y: isFlipped ? 0 : bounds.height), in: self)
  }

  override func hitTest(_ point: NSPoint) -> NSView? {
    super.hitTest(point) == nil ? nil : self
  }

  override func mouseDown(with event: NSEvent) {
    open()
    MasonGestureRecognizer.finishTrackedClick(self, down: event)
  }
#endif
}
