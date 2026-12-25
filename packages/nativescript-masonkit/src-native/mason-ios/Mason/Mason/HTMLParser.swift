//
//  HTMLParser.swift
//  Mason
//
//  Created by Osei Fortune on 16/03/2026.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

@objcMembers
@objc(MasonHTMLParser)
public class HTMLParser: NSObject {

  private let mason: NSCMason

  public init(mason: NSCMason) {
    self.mason = mason
    super.init()
  }

  // MARK: - Public API

  // MasonNode.view is weak: the views made by the last parse live here until something attaches
  // them, or a root's view (nothing else holds it) is gone before it can be added.
  private var created: [UIView] = []

  /// Parses an HTML string and returns a list of root-level MasonElement/MasonNode children.
  public func parse(_ html: String) -> [MasonNode] {
    created.removeAll()
    let tokens = tokenize(html)
    return buildTree(tokens)
  }

  /// Parses HTML and appends resulting children to the given element.
  public func parseInto(_ html: String, element: MasonElement) {
    let children = parse(html)
    defer { created.removeAll() }
    // `innerHTML =` replaces the content, it does not add to it. This used to
    // only append, so assigning twice concatenated instead of replacing.
    element.node.removeAllChildren()
    for child in children {
      element.append(node: child)
    }
  }

  // MARK: - Tokenizer

  private enum Token {
    case openTag(name: String, attributes: [String: String], selfClosing: Bool)
    case closeTag(name: String)
    case text(String)
  }

  private static let voidElements: Set<String> = [
    "br", "hr", "img", "input", "meta", "link", "area", "base", "col", "embed", "source", "track", "wbr"
  ]

  /// Elements whose content is raw text rather than markup, so their body has to
  /// be consumed verbatim up to the matching close tag. Without this a `<style>`
  /// block's CSS was tokenized as tags and its body rendered as visible text.
  private static let rawTextElements: Set<String> = ["style", "script", "textarea", "title"]
  /// Never rendered: these and their content are left out of the tree.
  private static let droppedElements: Set<String> = ["style", "script", "title", "head", "meta", "link", "base"]

  private static let lt = UInt8(ascii: "<"), gt = UInt8(ascii: ">"), slash = UInt8(ascii: "/"), equals = UInt8(ascii: "=")
  private static let bang = UInt8(ascii: "!"), question = UInt8(ascii: "?"), dash = UInt8(ascii: "-")
  private static let doubleQuote = UInt8(ascii: "\""), singleQuote = UInt8(ascii: "'")

  @inline(__always) private static func isSpace(_ b: UInt8) -> Bool {
    return b == 0x20 || b == 0x09 || b == 0x0A || b == 0x0D || b == 0x0C
  }

  /// Every delimiter is ASCII, so the scan runs over UTF-8 bytes and each token is decoded once.
  private func tokenize(_ html: String) -> [Token] {
    var tokens: [Token] = []
    let bytes = Array(html.utf8)
    let len = bytes.count
    var i = 0
    func string(_ start: Int, _ end: Int) -> String { String(decoding: bytes[start..<end], as: UTF8.self) }
    func lowercased(_ start: Int, _ end: Int) -> String {
      var ascii = true
      for k in start..<end where bytes[k] >= 0x80 || (bytes[k] >= 0x41 && bytes[k] <= 0x5A) { ascii = false; break }
      return ascii ? string(start, end) : string(start, end).lowercased()
    }

    while i < len {
      if bytes[i] == Self.lt {
        // Check for comment <!-- ... -->
        if i + 3 < len && bytes[i+1] == Self.bang && bytes[i+2] == Self.dash && bytes[i+3] == Self.dash {
          if let endIdx = findCommentEnd(bytes, from: i + 4) {
            i = endIdx
            continue
          }
        }

        // `<!doctype html>`, `<?xml ...?>` and `<![CDATA[...]]>` are not tags;
        // skip them so they don't parse as a "!doctype" tag.
        if i + 1 < len && (bytes[i+1] == Self.bang || bytes[i+1] == Self.question) {
          var j = i + 2
          while j < len && bytes[j] != Self.gt { j += 1 }
          i = j < len ? j + 1 : len
          continue
        }

        let tagStart = i
        i += 1

        // Skip whitespace after <
        while i < len && Self.isSpace(bytes[i]) { i += 1 }

        let isClosing = i < len && bytes[i] == Self.slash
        if isClosing { i += 1 }

        // Parse tag name
        let nameStart = i
        while i < len && bytes[i] != Self.gt && bytes[i] != Self.slash && !Self.isSpace(bytes[i]) {
          i += 1
        }
        let tagName = lowercased(nameStart, i)

        if tagName.isEmpty {
          // Malformed tag, treat as text
          tokens.append(.text("<"))
          i = tagStart + 1
          continue
        }

        if isClosing {
          // Skip to >
          while i < len && bytes[i] != Self.gt { i += 1 }
          if i < len { i += 1 }
          tokens.append(.closeTag(name: tagName))
          continue
        }

        // Parse attributes
        var attributes: [String: String] = [:]
        while i < len && bytes[i] != Self.gt && bytes[i] != Self.slash {
          // Skip whitespace
          while i < len && Self.isSpace(bytes[i]) { i += 1 }
          if i >= len || bytes[i] == Self.gt || bytes[i] == Self.slash { break }

          // Attribute name
          let attrNameStart = i
          while i < len && bytes[i] != Self.equals && bytes[i] != Self.gt && bytes[i] != Self.slash && !Self.isSpace(bytes[i]) {
            i += 1
          }
          let attrName = lowercased(attrNameStart, i)
          if attrName.isEmpty { break }

          // Skip whitespace
          while i < len && Self.isSpace(bytes[i]) { i += 1 }

          var attrValue = ""
          if i < len && bytes[i] == Self.equals {
            i += 1
            // Skip whitespace
            while i < len && Self.isSpace(bytes[i]) { i += 1 }

            if i < len && (bytes[i] == Self.doubleQuote || bytes[i] == Self.singleQuote) {
              let quote = bytes[i]
              i += 1
              let valStart = i
              while i < len && bytes[i] != quote { i += 1 }
              attrValue = string(valStart, i)
              if i < len { i += 1 } // skip closing quote
            } else {
              // Unquoted value
              let valStart = i
              while i < len && !Self.isSpace(bytes[i]) && bytes[i] != Self.gt && bytes[i] != Self.slash {
                i += 1
              }
              attrValue = string(valStart, i)
            }
          }

          attributes[attrName] = attrValue
        }

        var selfClosing = false
        if i < len && bytes[i] == Self.slash {
          selfClosing = true
          i += 1
        }
        if i < len && bytes[i] == Self.gt { i += 1 }

        if HTMLParser.voidElements.contains(tagName) {
          selfClosing = true
        }

        // A raw-text element's body is text, not markup: consume it verbatim up
        // to the matching close tag.
        if !selfClosing && HTMLParser.rawTextElements.contains(tagName) {
          tokens.append(.openTag(name: tagName, attributes: attributes, selfClosing: false))
          let closing = Array(("</" + tagName).utf8)
          let bodyStart = i
          var j = i
          var found = -1
          while j + closing.count <= len {
            var matches = true
            for k in 0..<closing.count {
              var b = bytes[j + k]
              if b >= 0x41 && b <= 0x5A { b |= 0x20 }
              if b != closing[k] { matches = false; break }
            }
            if matches {
              found = j
              break
            }
            j += 1
          }
          let bodyEnd = found >= 0 ? found : len
          if bodyEnd > bodyStart {
            tokens.append(.text(string(bodyStart, bodyEnd)))
          }
          i = bodyEnd
          if found >= 0 {
            while i < len && bytes[i] != Self.gt { i += 1 }
            if i < len { i += 1 }
            tokens.append(.closeTag(name: tagName))
          }
          continue
        }

        tokens.append(.openTag(name: tagName, attributes: attributes, selfClosing: selfClosing))
      } else {
        // Text content
        let textStart = i
        var entity = false
        while i < len && bytes[i] != Self.lt {
          if bytes[i] == UInt8(ascii: "&") { entity = true }
          i += 1
        }
        let raw = string(textStart, i)
        let text = entity ? decodeEntities(raw) : raw
        if !text.isEmpty {
          tokens.append(.text(text))
        }
      }
    }

    return tokens
  }

  private func findCommentEnd(_ bytes: [UInt8], from start: Int) -> Int? {
    var i = start
    let len = bytes.count
    while i + 2 < len {
      if bytes[i] == Self.dash && bytes[i+1] == Self.dash && bytes[i+2] == Self.gt {
        return i + 3
      }
      i += 1
    }
    return nil
  }

  // MARK: - Tree Builder

  private static let tableGroups: Set<String> = ["thead", "tbody", "tfoot"]
  private static let tableParents: Set<String> = tableGroups.union(["table", "tr", "colgroup"])

  /// What each part of a table ends when it starts, up to the table it is in.
  private static let closesInTable: [String: Set<String>] = {
    let cell: Set<String> = ["td", "th", "caption", "colgroup"]
    let group = tableGroups.union(["tr", "caption", "colgroup"])
    return ["td": cell, "th": cell, "tr": ["tr", "caption", "colgroup"],
            "thead": group, "tbody": group, "tfoot": group,
            "colgroup": tableGroups.union(["caption", "colgroup"])]
  }()

  private static let tableStyles: [String: String] = [
    "table": "display:table;border-spacing:2px",
    "caption": "display:table-caption;text-align:center",
    "thead": "display:table-header-group",
    "tbody": "display:table-row-group",
    "tfoot": "display:table-footer-group",
    "tr": "display:table-row",
    "td": "display:table-cell;padding:1px",
    "th": "display:table-cell;padding:1px;text-align:center;font-weight:bold",
    "col": "display:table-column",
    "colgroup": "display:table-column-group",
  ]

  private func buildTree(_ tokens: [Token]) -> [MasonNode] {
    var roots: [MasonNode] = []
    var stack: [(name: String, node: MasonNode)] = []
    var i = 0

    while i < tokens.count {
      let token = tokens[i]
      i += 1

      switch token {
      case .openTag(let name, let attributes, let selfClosing):
        if Self.droppedElements.contains(name) {
          if !selfClosing && !Self.voidElements.contains(name) { i = Self.indexAfterClose(of: name, in: tokens, from: i) }
          continue
        }
        if let ended = Self.closesInTable[name], let table = stack.lastIndex(where: { $0.name == "table" }),
           let open = stack[table...].firstIndex(where: { ended.contains($0.name) }) {
          stack.removeSubrange(open...)
        }
        let node = createElement(name: name, attributes: attributes)

        if let parent = stack.last {
          parent.node.appendChild(node)
        } else {
          roots.append(node)
        }

        if name == "select" || name == "textarea", !selfClosing {
          let end = Self.indexAfterClose(of: name, in: tokens, from: i)
          fillControl(node.view, with: tokens[i..<end])
          i = end
        } else if !selfClosing {
          stack.append((name: name, node: node))
        }

      case .closeTag(let name):
        // Pop stack back to matching open tag
        while let last = stack.last {
          if last.name == name {
            stack.removeLast()
            break
          }
          // Implicit close of unclosed tags
          stack.removeLast()
        }

      case .text(let text):
        let parentIsRawText = stack.last.map { Self.rawTextElements.contains($0.name) } ?? false
        let inPre = stack.contains { $0.name == "pre" }
        // Outside a raw-text element or <pre>, HTML collapses whitespace runs to one
        // space. Whitespace-only text stays a space inside an inline flow
        // (`<b>b</b> <i>c</i>`); flex and grid containers ignore it.
        var trimmed = parentIsRawText || inPre ? text : Self.collapseWhitespace(text)
        // A newline right after <pre> is not content.
        if inPre, stack.last?.name == "pre", i >= 2, case .openTag("pre", _, _) = tokens[i - 2] {
          if trimmed.hasPrefix("\r\n") { trimmed.removeFirst(2) } else if trimmed.hasPrefix("\n") { trimmed.removeFirst() }
        }
        if trimmed.isEmpty && !text.isEmpty, let parent = stack.last, !Self.tableParents.contains(parent.name),
           [Display.Block, Display.Inline, Display.InlineBlock].contains(parent.node.style.display) {
          trimmed = " "
        }
        if trimmed.isEmpty { continue }

        if let parent = stack.last {
          let textNode = MasonTextNode(mason: mason, data: trimmed)
          parent.node.appendChild(textNode)
        } else {
          // Top-level text — wrap in a text container
          let textView = mason.createTextView(type: .Span)
          created.append(textView)
          let textNode = MasonTextNode(mason: mason, data: trimmed)
          textView.node.appendChild(textNode)
          roots.append(textView.node)
        }
      }
    }

    return roots
  }

  /// Gives a `<textarea>` its text or a `<select>` its options.
  private func fillControl(_ view: UIView?, with tokens: ArraySlice<Token>) {
    if let area = view as? MasonTextArea {
      var text = ""
      for case .text(let part) in tokens { text += part }
      text = decodeEntities(text)
      area.value = text.hasPrefix("\n") ? String(text.dropFirst()) : text
      return
    }
    guard let select = view as? MasonInput else { return }
    var lines: [(flags: String, label: String)] = []
    var inOption = false
    var grouped = false
    var groupDisabled = false
    var index = -1
    var chosen: Int?
    var first: Int?
    for token in tokens {
      switch token {
      case .openTag("optgroup", let attributes, _):
        inOption = false
        grouped = true
        groupDisabled = attributes["disabled"] != nil
        lines.append(("g", attributes["label"] ?? ""))
      case .closeTag("optgroup"):
        inOption = false
        grouped = false
        groupDisabled = false
      case .openTag("option", let attributes, _):
        inOption = true
        index += 1
        let disabled = groupDisabled || attributes["disabled"] != nil
        lines.append(((grouped ? "i" : "") + (disabled ? "d" : ""), attributes["label"] ?? ""))
        if attributes["selected"] != nil { chosen = index }
        if first == nil, !disabled { first = index }
        // A label is shown instead of the text.
        if attributes["label"]?.isEmpty == false { inOption = false }
      case .closeTag("option"):
        inOption = false
      case .text(let text):
        if inOption { lines[lines.count - 1].label += text }
      default:
        break
      }
    }
    select.options = lines.map { line in
      line.flags + "\u{1F}" + Self.collapseWhitespace(line.label).trimmingCharacters(in: .whitespacesAndNewlines)
    }.joined(separator: "\u{1E}")
    select.selectedIndex = chosen ?? first ?? -1
  }

  /// The token index after the close tag matching an open `name` whose content starts at `start`.
  private static func indexAfterClose(of name: String, in tokens: [Token], from start: Int) -> Int {
    var depth = 1
    var j = start
    while j < tokens.count {
      switch tokens[j] {
      case .openTag(let n, _, let selfClosing) where n == name && !selfClosing:
        depth += 1
      case .closeTag(let n) where n == name:
        depth -= 1
        if depth == 0 { return j + 1 }
      default:
        break
      }
      j += 1
    }
    return tokens.count
  }

  // MARK: - Element Factory

  private func createElement(name: String, attributes: [String: String]) -> MasonNode {
    let element: MasonElement

    switch name {
    // Container / block-level elements
    case "div", "section", "header", "footer", "article", "main", "nav", "aside",
         "figure", "figcaption", "address", "details", "summary", "hgroup",
         "dl", "dt", "dd", "form", "fieldset", "picture", "hr":
      element = mason.createView()

    // Text elements
    case "p":
      element = mason.createTextView(type: .P)
    // Inline / phrasing text elements share an inline (span) box so they flow
    // within the surrounding line instead of breaking it.
    case "span", "small", "mark", "sub", "sup", "u", "s", "strike", "del", "ins",
         "abbr", "cite", "q", "dfn", "kbd", "samp", "var", "time", "output",
         "data", "bdi", "bdo", "big", "tt", "label", "ruby", "wbr":
      element = mason.createTextView(type: .Span)
    case "code":
      element = mason.createTextView(type: .Code)
    case "pre":
      element = mason.createTextView(type: .Pre)
    case "h1":
      element = mason.createTextView(type: .H1)
    case "h2":
      element = mason.createTextView(type: .H2)
    case "h3":
      element = mason.createTextView(type: .H3)
    case "h4":
      element = mason.createTextView(type: .H4)
    case "h5":
      element = mason.createTextView(type: .H5)
    case "h6":
      element = mason.createTextView(type: .H6)
    case "b":
      element = mason.createTextView(type: .B)
    case "strong":
      element = mason.createTextView(type: .Strong)
    case "em":
      element = mason.createTextView(type: .Em)
    case "i":
      element = mason.createTextView(type: .I)
    case "a":
      element = mason.createTextView(type: .A)
    case "blockquote":
      element = mason.createTextView(type: .Blockquote)

    // List elements
    // Plain containers whose `<li>` children are `.Li` text views — the only
    // arrangement the marker drawing in MasonUIView can paint a bullet for.
    // createListView/createListItem build the data-bound list widget instead,
    // whose marker system draws nothing for static markup.
    case "ul":
      let ul = mason.createView()
      applyListUaDefaults(ul, ordered: false)
      element = ul
    case "ol":
      let ol = mason.createView()
      applyListUaDefaults(ol, ordered: true)
      element = ol
    case "li":
      element = mason.createTextView(type: .Li)

    case "table", "caption", "thead", "tbody", "tfoot", "tr", "td", "th", "col", "colgroup":
      let part = mason.createView()
      applyTableUaDefaults(part, name: name, attributes: attributes)
      element = part

    // Self-closing / special elements
    case "br":
      element = mason.createBr()
    case "img":
      let img = mason.createImageView()
      if let src = attributes["src"] {
        img.src = src
      }
      applyAttributes(attributes, to: img)
      created.append(img)
      return img.node

    // Scroll
    case "scroll":
      element = mason.createScrollView()

    // Input
    case "input":
      let inputType = mapInputType(attributes["type"])
      element = mason.createInput(inputType)

    case "select":
      element = mason.createInput(.Select)

    // Multi-line text input
    case "textarea":
      element = mason.createTextArea()

    // Button
    case "button":
      element = mason.createButton()

    default:
      // Unknown tags become generic views
      element = mason.createView()
    }

    created.append(element.uiView)

    if name == "details" {
      MasonDetails.setRole(element.node, MasonDetails.details)
      // A boolean attribute: present means open.
      if attributes["open"] != nil { MasonDetails.setOpen(element.node, true) }
    } else if name == "summary" {
      MasonDetails.setRole(element.node, MasonDetails.summary)
    }

    applyAttributes(attributes, to: element)
    return element.node
  }

  // MARK: - Attribute Application

  /// The browser UA default for `<ul>`/`<ol>`: `margin: 1em 0` plus a
  /// `padding-inline-start: 40px` gutter, which is the space each bullet is drawn
  /// into. Mirrors `applyListUaDefaults` in web.ts so markup and JSX agree.
  private func applyListUaDefaults(_ view: MasonUIView, ordered: Bool) {
    let scale = NSCMason.scale
    let style = view.node.style
    // MasonRect's init takes (top, right, bottom, left).
    let vertical = MasonLengthPercentageAuto.Points(16 * scale)
    let margin = style.margin
    style.margin = MasonRect(vertical, margin.right, vertical, margin.left)
    let padding = style.padding
    style.padding = MasonRect(padding.top, padding.right, padding.bottom, MasonLengthPercentage.Points(40 * scale))
    style.listStyleType = ordered ? .Decimal : .Disc
  }

  /// The browser UA styles of the parts of a table, as in web.ts, and the columns and rows they span.
  private func applyTableUaDefaults(_ view: MasonUIView, name: String, attributes: [String: String]) {
    let style = view.node.style
    applyDeclarations(Self.tableStyles[name] ?? "", to: style)
    let isCell = name == "td" || name == "th"
    let columns = Self.span(attributes[isCell ? "colspan" : name.hasPrefix("col") ? "span" : ""])
    let toEnd = isCell && Int(attributes["rowspan"] ?? "") == 0
    let rows = isCell ? (toEnd ? 255 : Self.span(attributes["rowspan"])) : 1
    guard name == "table" || columns > 1 || rows > 1 else { return }
    style.prepareMut()
    if name == "table" {
      style.setUInt8(StyleKeys.TABLE_FLAGS, style.getUInt8(StyleKeys.TABLE_FLAGS) | UInt8(StyleKeys.TABLE_CELLS_MIDDLE))
    } else {
      style.setUInt8(StyleKeys.COL_SPAN, UInt8(columns))
      style.setUInt8(StyleKeys.ROW_SPAN, UInt8(rows))
    }
    style.setOrAppendState(StateKeys.tablePart)
  }

  private static func span(_ value: String?) -> Int {
    return min(max(Int(value ?? "") ?? 1, 1), 254)
  }

  private func applyAttributes(_ attributes: [String: String], to element: MasonElement) {
    for (key, value) in attributes {
      switch key {
      case "style":
        applyInlineStyle(value, to: element)
      case "src":
        if let img = element as? Img {
          img.src = value
        }
      // Recorded, but NOT driving the CSS cascade: a node built here is a native
      // view with a mason node, not a NativeScript ViewBase, so NativeScript's
      // selector engine never sees it. Keeping them lets an app find and style a
      // parsed subtree itself.
      case "class", "id", "href", "alt", "title":
        element.node.htmlAttributes[key] = value
      case "width":
        if let d = parseDimensionAuto(value) { element.node.style.width = d }
      case "height":
        if let d = parseDimensionAuto(value) { element.node.style.height = d }
      case "checked":
        (element as? MasonInput)?.checked = true
      case "readonly":
        (element as? MasonInput)?.readOnly = true
        (element as? MasonTextArea)?.readOnly = true
      case "maxlength":
        guard let length = Int(value), length >= 0 else { continue }
        (element as? MasonInput)?.maxLength = length
        (element as? MasonTextArea)?.maxLength = length
      case "placeholder":
        if let input = element as? MasonInput {
          input.placeholder = value
        } else if let area = element as? MasonTextArea {
          area.placeholder = value
        }
      case "disabled":
        // A boolean attribute is true whenever present, whatever its value.
        if let input = element as? MasonInput {
          input.disabled = true
        } else if let area = element as? MasonTextArea {
          area.disabled = true
        } else {
          (element as? UIControl)?.isEnabled = false
        }
      default:
        break
      }
    }
    if let input = element as? MasonInput {
      if attributes["min"] != nil || attributes["max"] != nil || attributes["step"] != nil {
        input.setBounds(attributes["min"] ?? "", max: attributes["max"] ?? "", step: attributes["step"] ?? "")
      }
      // The limits decide which values a range takes.
      if let value = attributes["value"] { input.value = value }
    }
  }

  // MARK: - Inline Style Parsing

  /// Collapse whitespace the way HTML does outside a `white-space: pre` context:
  /// every run of whitespace becomes one space, and a run that is *only*
  /// whitespace disappears. A single space around markup is kept, because
  /// `a <b>b</b>` needs the gap.
  /// Runs of HTML (ASCII) whitespace become one space; a no-break space is kept.
  static func collapseWhitespace(_ text: String) -> String {
    if text.isEmpty { return text }
    var out: [UInt8] = []
    out.reserveCapacity(text.utf8.count)
    var inWhitespace = false
    var changed = false
    for byte in text.utf8 {
      if isSpace(byte) {
        if inWhitespace || byte != 0x20 { changed = true }
        inWhitespace = true
      } else {
        if inWhitespace { out.append(0x20) }
        inWhitespace = false
        out.append(byte)
      }
    }
    if out.isEmpty { return "" }
    if inWhitespace { out.append(0x20) }
    return changed ? String(decoding: out, as: UTF8.self) : text
  }

  private func applyInlineStyle(_ styleString: String, to element: MasonElement) {
    element.configure { style in applyDeclarations(styleString, to: style) }
    if hasViewportUnit(styleString) {
      Self.viewportStyles.setObject(ViewportDeclarations(styleString), forKey: element.uiView)
      NSCMason.watchViewport()
    }
  }

  /// mason-core applies the buffer properties; the rest go through the style's own setters.
  private func applyDeclarations(_ block: String, to style: MasonStyle) {
    for (property, value) in style.applyDeclarations(block) {
      applyStyleProperty(property, value: value, to: style)
    }
  }

  private final class ViewportDeclarations {
    let block: String
    init(_ block: String) { self.block = block }
  }

  // Inline declarations that used vw/vh/vmin/vmax, applied again when the window resizes.
  private static let viewportStyles = NSMapTable<UIView, ViewportDeclarations>.weakToStrongObjects()

  /// Resolves parsed inline viewport units again against the current window.
  static func refreshViewportStyles() {
    guard viewportStyles.count > 0, let views = viewportStyles.keyEnumerator().allObjects as? [UIView] else { return }
    let parser = HTMLParser(mason: NSCMason.shared)
    for view in views {
      guard let element = view as? MasonElement, let declarations = viewportStyles.object(forKey: view) else { continue }
      element.configure { style in parser.applyDeclarations(declarations.block, to: style) }
    }
  }

  /// The declarations mason-core leaves for the platform: non-buffer values with their own parsers.
  private func applyStyleProperty(_ property: String, value: String, to style: MasonStyle) {
    switch property {
    case "background-color":
      if let c = parseColor(value) {
        style.backgroundColor = c
      }
    case "font-family":
      style.fontFamily = value

    // MARK: Grid

    case "grid-template-columns": style.gridTemplateColumns = value
    case "grid-template-rows": style.gridTemplateRows = value
    case "grid-template-areas": style.gridTemplateAreas = value
    case "grid-auto-rows": style.gridAutoRows = value
    case "grid-auto-columns": style.gridAutoColumns = value
    case "grid-auto-flow":
      switch value {
      case "row": style.gridAutoFlow = .Row
      case "column": style.gridAutoFlow = .Column
      case "row dense", "dense row", "dense": style.gridAutoFlow = .RowDense
      case "column dense", "dense column": style.gridAutoFlow = .ColumnDense
      default: break
      }
    case "grid-column": style.gridColumn = value
    case "grid-row": style.gridRow = value
    case "grid-area": style.gridArea = value
    case "grid-column-start": style.gridColumnStart = value
    case "grid-column-end": style.gridColumnEnd = value
    case "grid-row-start": style.gridRowStart = value
    case "grid-row-end": style.gridRowEnd = value

    // MARK: Visual (pass-through CSS string parsers)

    case "border-image": style.borderImage = value
    case "box-shadow": style.boxShadow = value
    case "text-shadow": style.textShadow = value
    case "filter": style.filter = value
    case "backdrop-filter": style.backdropFilter = value
    case "transform": style.transform = value
    case "background": style.background = value
    case "background-image": style.backgroundImage = value
    case "background-repeat": style.backgroundRepeat = value
    case "background-position": style.backgroundPosition = value
    case "background-position-x": style.backgroundPositionX = value
    case "background-position-y": style.backgroundPositionY = value
    case "background-size": style.backgroundSize = value
    case "background-clip": style.backgroundClip = value
    case "background-origin": style.backgroundOrigin = value
    case "background-attachment": style.backgroundAttachment = value
    case "background-blend-mode": style.backgroundBlendMode = value
    case "mask-image": style.maskImage = value
    case "mask-size": style.maskSize = value
    case "mask-position": style.maskPosition = value
    case "mask-repeat": style.maskRepeat = value
    case "mask-origin": style.maskOrigin = value
    case "mask-clip": style.maskClip = value
    case "mask-mode": style.maskMode = value
    case "mask-composite": style.maskComposite = value
    case "clip-path": style.clipPath = value
    case "mask-border-source": style.maskBorderSource = value
    case "mask-border-slice": style.maskBorderSlice = value
    case "mask-border-width": style.maskBorderWidth = value
    case "mask-border-outset": style.maskBorderOutset = value
    case "mask-border-repeat": style.maskBorderRepeat = value
    case "mask-border-mode": style.maskBorderMode = value
    default:
      break
    }
  }

  // MARK: - Value Parsers

  // Length parsing delegates to the canonical parsers (BorderParser.swift) so that
  // device-scale and percentage handling match every other code path (margins,
  // borders, etc.).

  private func parseDimensionAuto(_ value: String) -> MasonDimension? {
    guard let lpa = parseLengthPercentageAuto(value) else { return nil }
    switch lpa {
    case .Auto: return .Auto
    case .Points(let p): return .Points(p)
    case .Percent(let p): return .Percent(p)
    case .Zero: return .Points(0)
    }
  }

  private func parseColor(_ value: String) -> UInt32? {
    cssColorARGB(value)
  }

  // MARK: - Input Type Mapping

  private func mapInputType(_ type: String?) -> MasonInputType {
    guard let type = type else { return .Text }
    switch type.lowercased() {
    case "text": return .Text
    case "password": return .Password
    case "email": return .Email
    case "number": return .Number
    case "tel", "telephone": return .Tel
    case "url": return .Url
    case "search": return .Search
    case "date": return .Date
    case "time": return .Time
    case "datetime-local": return .DatetimeLocal
    case "month": return .Month
    case "week": return .Week
    case "color": return .Color
    case "checkbox": return .Checkbox
    case "radio": return .Radio
    case "range": return .Range
    case "file": return .File
    case "submit": return .Submit
    case "reset": return .Reset
    case "button": return .Button
    case "hidden": return .Hidden
    default: return .Text
    }
  }

  // MARK: - HTML Entity Decoding

  private func decodeEntities(_ text: String) -> String {
    var result = text
    result = result.replacingOccurrences(of: "&amp;", with: "&")
    result = result.replacingOccurrences(of: "&lt;", with: "<")
    result = result.replacingOccurrences(of: "&gt;", with: ">")
    result = result.replacingOccurrences(of: "&quot;", with: "\"")
    result = result.replacingOccurrences(of: "&#39;", with: "'")
    result = result.replacingOccurrences(of: "&apos;", with: "'")
    result = result.replacingOccurrences(of: "&nbsp;", with: "\u{00A0}")
    // Numeric character references
    result = decodeNumericEntities(result)
    return result
  }

  private func decodeNumericEntities(_ text: String) -> String {
    var result = ""
    let chars = Array(text)
    let len = chars.count
    var i = 0

    while i < len {
      if chars[i] == "&" && i + 2 < len && chars[i+1] == "#" {
        var j = i + 2
        let isHex = j < len && (chars[j] == "x" || chars[j] == "X")
        if isHex { j += 1 }

        let numStart = j
        while j < len && chars[j] != ";" { j += 1 }

        if j < len && j > numStart {
          let numStr = String(chars[numStart..<j])
          let codePoint: UInt32?
          if isHex {
            codePoint = UInt32(numStr, radix: 16)
          } else {
            codePoint = UInt32(numStr)
          }

          if let cp = codePoint, let scalar = Unicode.Scalar(cp) {
            result.append(Character(scalar))
            i = j + 1
            continue
          }
        }
      }
      result.append(chars[i])
      i += 1
    }

    return result
  }
}

/// True when CSS text holds a viewport length (`vw`, `dvh`, `svmin`...): a number, an optional
/// d/s/l, then v and w, h or m. A byte scan; Foundation's string search costs microseconds.
func hasViewportUnit(_ value: String) -> Bool {
  var before: UInt8 = 0, last: UInt8 = 0, current: UInt8 = 0
  for byte in value.utf8 {
    let lower = byte | 0x20
    if current == UInt8(ascii: "v") && (lower == UInt8(ascii: "w") || lower == UInt8(ascii: "h") || lower == UInt8(ascii: "m")) {
      let number = { (c: UInt8) in (c >= UInt8(ascii: "0") && c <= UInt8(ascii: "9")) || c == UInt8(ascii: ".") }
      let prefixed = last == UInt8(ascii: "d") || last == UInt8(ascii: "s") || last == UInt8(ascii: "l")
      if number(last) || (prefixed && number(before)) { return true }
    }
    before = last
    last = current
    current = lower
  }
  return false
}
