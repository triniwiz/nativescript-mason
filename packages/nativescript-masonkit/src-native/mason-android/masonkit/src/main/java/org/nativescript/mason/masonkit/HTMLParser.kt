package org.nativescript.mason.masonkit

import android.content.Context
import android.os.Build
import android.view.ViewGroup
import org.nativescript.fontmanager.FontStyle
import org.nativescript.fontmanager.FontWeight
import org.nativescript.mason.masonkit.enums.AlignContent
import org.nativescript.mason.masonkit.enums.AlignItems
import org.nativescript.mason.masonkit.enums.AlignSelf
import org.nativescript.mason.masonkit.enums.BoxSizing
import org.nativescript.mason.masonkit.enums.Clear
import org.nativescript.mason.masonkit.enums.Direction
import org.nativescript.mason.masonkit.enums.Display
import org.nativescript.mason.masonkit.enums.FlexDirection
import org.nativescript.mason.masonkit.enums.FlexWrap
import org.nativescript.mason.masonkit.enums.GridAutoFlow
import org.nativescript.mason.masonkit.enums.JustifyContent
import org.nativescript.mason.masonkit.enums.JustifyItems
import org.nativescript.mason.masonkit.enums.JustifySelf
import org.nativescript.mason.masonkit.enums.ListStylePosition
import org.nativescript.mason.masonkit.enums.ListStyleType
import org.nativescript.mason.masonkit.enums.ObjectFit
import org.nativescript.mason.masonkit.enums.Overflow
import org.nativescript.mason.masonkit.enums.Position
import org.nativescript.mason.masonkit.enums.TextAlign
import org.nativescript.mason.masonkit.enums.TextType

class HTMLParser(private val mason: Mason, internal var context: Context) {

  // region Public API

  fun parse(html: String): List<Node> {
    val tokens = tokenize(html)
    return buildTree(tokens)
  }

  fun parseInto(html: String, element: Element) {
    val children = parse(html)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      (element.view as? ViewGroup)?.suppressLayout(true)
    }
    // `innerHTML =` replaces content rather than appending to it.
    element.node.removeChildren()
    for (child in children) {
      element.append(child)
    }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      (element.view as? ViewGroup)?.suppressLayout(false)
    }
  }

  // endregion

  // region Tokenizer

  private sealed class Token {
    data class OpenTag(
      val name: String,
      val attributes: Map<String, String>,
      val selfClosing: Boolean
    ) : Token()

    data class CloseTag(val name: String) : Token()
    data class Text(val content: String) : Token()
  }

  companion object {
    private val TABLE_GROUPS = setOf("thead", "tbody", "tfoot")
    private val TABLE_PARENTS = TABLE_GROUPS + setOf("table", "tr", "colgroup")
    private val ENDED_BY_CELL = setOf("td", "th", "caption", "colgroup")
    private val ENDED_BY_GROUP = TABLE_GROUPS + setOf("tr", "caption", "colgroup")

    /** What each part of a table ends when it starts, up to the table it is in. */
    private val CLOSES_IN_TABLE = mapOf(
      "td" to ENDED_BY_CELL,
      "th" to ENDED_BY_CELL,
      "tr" to setOf("tr", "caption", "colgroup"),
      "thead" to ENDED_BY_GROUP,
      "tbody" to ENDED_BY_GROUP,
      "tfoot" to ENDED_BY_GROUP,
      "colgroup" to TABLE_GROUPS + setOf("caption", "colgroup"),
    )

    private val TABLE_STYLES = mapOf(
      "table" to "display:table;border-spacing:2px",
      "caption" to "display:table-caption;text-align:center",
      "thead" to "display:table-header-group",
      "tbody" to "display:table-row-group",
      "tfoot" to "display:table-footer-group",
      "tr" to "display:table-row",
      "td" to "display:table-cell;padding:1px",
      "th" to "display:table-cell;padding:1px;text-align:center;font-weight:bold",
      "col" to "display:table-column",
      "colgroup" to "display:table-column-group",
    )

    // Single shared splitter reused for every space-delimited shorthand
    // (gap, inset, flex, grid-auto-flow, text-decoration, …).
    private val WHITESPACE = Regex("\\s+")

    /**
     * Elements whose content is raw text rather than markup. Their body has to be
     * consumed verbatim up to the matching close tag.
     */
    private val RAW_TEXT_ELEMENTS = setOf("style", "script", "textarea", "title")

    /** Document metadata and scripts: no box, and their text never renders. */
    private val DROPPED_ELEMENTS = setOf("style", "script", "title", "head", "meta", "link", "base")

    private val VIEWPORT_UNIT = Regex("[0-9.][dsl]?(vw|vh|vmin|vmax)\\b", RegexOption.IGNORE_CASE)

    // Inline declarations that used vw/vh/vmin/vmax, applied again when the window resizes.
    private val viewportStyles = java.util.WeakHashMap<Element, String>()

    /** True when CSS text holds a vw/vh/vmin/vmax length. */
    @JvmStatic
    fun hasViewportUnit(value: String): Boolean =
      value.contains('v', ignoreCase = true) && VIEWPORT_UNIT.containsMatchIn(value)

    /** Resolves parsed inline viewport units again against the current window. */
    internal fun refreshViewportStyles(mason: Mason) {
      if (viewportStyles.isEmpty()) return
      for ((element, block) in held(viewportStyles.entries)) {
        element.configure { style -> applyDeclarations(block, style) }
      }
    }

    /** mason-core applies the buffer properties; the rest go through the style's own setters. */
    internal fun applyDeclarations(block: String, style: Style) {
      for ((property, value) in style.applyDeclarations(block)) applyStyleProperty(property, value, style)
    }

    /** The declarations mason-core leaves for the platform: non-buffer values with their own parsers. */
    private fun applyStyleProperty(property: String, value: String, style: Style) {
      when (property) {
        "background-color" -> style.setBackgroundColor(value)
        "font-family" -> style.fontFamily = value

        // region Grid

        "grid-template-columns" -> style.gridTemplateColumns = value
        "grid-template-rows" -> style.gridTemplateRows = value
        "grid-template-areas" -> style.gridTemplateAreas = value
        "grid-auto-rows" -> style.gridAutoRows = value
        "grid-auto-columns" -> style.gridAutoColumns = value
        "grid-auto-flow" -> when (value) {
          "row" -> style.gridAutoFlow = GridAutoFlow.Row
          "column" -> style.gridAutoFlow = GridAutoFlow.Column
          "row dense", "dense row", "dense" -> style.gridAutoFlow = GridAutoFlow.RowDense
          "column dense", "dense column" -> style.gridAutoFlow = GridAutoFlow.ColumnDense
        }
        "grid-column" -> style.gridColumn = value
        "grid-row" -> style.gridRow = value
        "grid-area" -> style.gridArea = value
        "grid-column-start" -> style.gridColumnStart = value
        "grid-column-end" -> style.gridColumnEnd = value
        "grid-row-start" -> style.gridRowStart = value
        "grid-row-end" -> style.gridRowEnd = value

        // endregion

        // region Visual (pass-through CSS string parsers)

        "box-shadow" -> style.boxShadow = value
        "text-shadow" -> style.textShadow = value
        "filter" -> style.filter = value
        "backdrop-filter" -> style.backdropFilter = value
        "transform" -> style.transform = value
        "background" -> style.background = value
        "background-image" -> style.backgroundImage = value
        "background-repeat" -> style.backgroundRepeat = value
        "background-position" -> style.backgroundPosition = value
        "background-size" -> style.backgroundSize = value
        "background-clip" -> style.backgroundClip = value
        "background-origin" -> style.backgroundOrigin = value
        "background-attachment" -> style.backgroundAttachment = value
        "background-blend-mode" -> style.backgroundBlendMode = value
        "background-position-x" -> style.backgroundPositionX = value
        "background-position-y" -> style.backgroundPositionY = value
        "mask-image" -> style.maskImage = value
        "mask-size" -> style.maskSize = value
        "mask-position" -> style.maskPosition = value
        "mask-repeat" -> style.maskRepeat = value
        "mask-origin" -> style.maskOrigin = value
        "mask-clip" -> style.maskClip = value
        "mask-mode" -> style.maskMode = value
        "mask-composite" -> style.maskComposite = value
        "mask-border-source" -> style.maskBorderSource = value
        "mask-border-slice" -> style.maskBorderSlice = value
        "mask-border-width" -> style.maskBorderWidth = value
        "mask-border-outset" -> style.maskBorderOutset = value
        "mask-border-repeat" -> style.maskBorderRepeat = value
        "mask-border-mode" -> style.maskBorderMode = value
        // No JS here to split the shorthand, so the native splitter does it.
        "mask-border", "-webkit-mask-box-image" -> splitBorderImageShorthand(value, mask = true)?.let {
          style.maskBorderSource = it[0]
          style.maskBorderSlice = it[1]
          style.maskBorderWidth = it[2]
          style.maskBorderOutset = it[3]
          style.maskBorderRepeat = it[4]
          style.maskBorderMode = it[5]
        }
        "clip-path" -> style.clipPath = value
        "border-image" -> style.borderImage = value
      }
    }

    /** Elements whose text keeps its whitespace. */
    private val PREFORMATTED_ELEMENTS = setOf("pre", "textarea")

    private val VOID_ELEMENTS = setOf(
      "br",
      "hr",
      "img",
      "input",
      "meta",
      "link",
      "area",
      "base",
      "col",
      "embed",
      "source",
      "track",
      "wbr"
    )
  }

  private fun tokenize(html: String): List<Token> {
    val tokens = mutableListOf<Token>()
    val chars = html.toCharArray()
    val len = chars.size
    var i = 0

    while (i < len) {
      if (chars[i] == '<') {
        // Check for comment <!-- ... -->
        if (i + 3 < len && chars[i + 1] == '!' && chars[i + 2] == '-' && chars[i + 3] == '-') {
          val endIdx = findCommentEnd(chars, i + 4)
          if (endIdx != null) {
            i = endIdx
            continue
          }
        }

        // `<!doctype html>`, `<?xml ...?>` and `<![CDATA[...]]>` are not tags;
        // skip them here rather than parsing them as a generic tag.
        if (i + 1 < len && (chars[i + 1] == '!' || chars[i + 1] == '?')) {
          var j = i + 2
          while (j < len && chars[j] != '>') j++
          i = if (j < len) j + 1 else len
          continue
        }

        val tagStart = i
        i++

        // Skip whitespace after <
        while (i < len && chars[i].isWhitespace()) i++

        val isClosing = i < len && chars[i] == '/'
        if (isClosing) i++

        // Parse tag name
        val nameStart = i
        while (i < len && chars[i] != '>' && chars[i] != '/' && !chars[i].isWhitespace()) {
          i++
        }
        val tagName = String(chars, nameStart, i - nameStart).lowercase()

        if (tagName.isEmpty()) {
          tokens.add(Token.Text(chars[tagStart].toString()))
          i = tagStart + 1
          continue
        }

        if (isClosing) {
          while (i < len && chars[i] != '>') i++
          if (i < len) i++
          tokens.add(Token.CloseTag(tagName))
          continue
        }

        // Parse attributes
        val attributes = mutableMapOf<String, String>()
        while (i < len && chars[i] != '>' && chars[i] != '/') {
          while (i < len && chars[i].isWhitespace()) i++
          if (i >= len || chars[i] == '>' || chars[i] == '/') break

          // Attribute name
          val attrNameStart = i
          while (i < len && chars[i] != '=' && chars[i] != '>' && chars[i] != '/' && !chars[i].isWhitespace()) {
            i++
          }
          val attrName = String(chars, attrNameStart, i - attrNameStart).lowercase()
          if (attrName.isEmpty()) break

          while (i < len && chars[i].isWhitespace()) i++

          var attrValue = ""
          if (i < len && chars[i] == '=') {
            i++
            while (i < len && chars[i].isWhitespace()) i++

            if (i < len && (chars[i] == '"' || chars[i] == '\'')) {
              val quote = chars[i]
              i++
              val valStart = i
              while (i < len && chars[i] != quote) i++
              attrValue = String(chars, valStart, i - valStart)
              if (i < len) i++
            } else {
              val valStart = i
              while (i < len && !chars[i].isWhitespace() && chars[i] != '>' && chars[i] != '/') {
                i++
              }
              attrValue = String(chars, valStart, i - valStart)
            }
          }

          attributes[attrName] = attrValue
        }

        var selfClosing = false
        if (i < len && chars[i] == '/') {
          selfClosing = true
          i++
        }
        if (i < len && chars[i] == '>') i++

        // <style>, <script>, <textarea> and <title> hold raw text, not markup:
        // their body must be consumed verbatim instead of tokenized as tags.
        if (!selfClosing && tagName in RAW_TEXT_ELEMENTS) {
          tokens.add(Token.OpenTag(tagName, attributes, false))
          val closing = "</$tagName"
          val bodyStart = i
          var j = i
          var found = -1
          while (j <= len - closing.length) {
            if (String(chars, j, closing.length).lowercase() == closing) {
              found = j
              break
            }
            j++
          }
          val bodyEnd = if (found >= 0) found else len
          if (bodyEnd > bodyStart) {
            tokens.add(Token.Text(String(chars, bodyStart, bodyEnd - bodyStart)))
          }
          i = bodyEnd
          if (found >= 0) {
            while (i < len && chars[i] != '>') i++
            if (i < len) i++
            tokens.add(Token.CloseTag(tagName))
          }
          continue
        }

        if (tagName in VOID_ELEMENTS) {
          selfClosing = true
        }

        tokens.add(Token.OpenTag(tagName, attributes, selfClosing))
      } else {
        // Text content
        val textStart = i
        while (i < len && chars[i] != '<') i++
        val text = decodeEntities(String(chars, textStart, i - textStart))
        if (text.isNotEmpty()) {
          tokens.add(Token.Text(text))
        }
      }
    }

    return tokens
  }

  private fun findCommentEnd(chars: CharArray, start: Int): Int? {
    var i = start
    val len = chars.size
    while (i + 2 < len) {
      if (chars[i] == '-' && chars[i + 1] == '-' && chars[i + 2] == '>') {
        return i + 3
      }
      i++
    }
    return null
  }

  // endregion

  // region Tree Builder

  private fun buildTree(tokens: List<Token>): List<Node> {
    val roots = mutableListOf<Node>()
    val stack = mutableListOf<Pair<String, Node>>()
    // Open dropped elements (`<style>`, `<script>`, ...): everything inside is skipped.
    var dropped = 0
    var lastToken: Token? = null

    var next = 0
    for ((index, token) in tokens.withIndex()) {
      if (index < next) continue
      val previous = lastToken
      lastToken = token
      if (dropped > 0) {
        if (token is Token.CloseTag && token.name in DROPPED_ELEMENTS) dropped--
        else if (token is Token.OpenTag && token.name in DROPPED_ELEMENTS && !token.selfClosing) dropped++
        continue
      }
      when (token) {
        is Token.OpenTag -> {
          if (token.name in DROPPED_ELEMENTS) {
            // `<head>` only wraps other metadata; its children are handled one by one.
            if (!token.selfClosing && token.name in RAW_TEXT_ELEMENTS) dropped++
            continue
          }
          CLOSES_IN_TABLE[token.name]?.let { ended ->
            val table = stack.indexOfLast { it.first == "table" }
            if (table >= 0) {
              val open = (table until stack.size).firstOrNull { stack[it].first in ended }
              if (open != null) stack.subList(open, stack.size).clear()
            }
          }
          val node = createElement(token.name, token.attributes)

          val parent = stack.lastOrNull()
          if (parent != null) {
            parent.second.appendChild(node)
          } else {
            roots.add(node)
          }

          if (!token.selfClosing && (token.name == "select" || token.name == "textarea")) {
            var end = index + 1
            while (end < tokens.size && (tokens[end] as? Token.CloseTag)?.name != token.name) end++
            fillControl(node.view, tokens.subList(index + 1, end))
            next = end + 1
          } else if (!token.selfClosing) {
            stack.add(token.name to node)
          }
        }

        is Token.CloseTag -> {
          // A stray end tag is ignored, as in browsers.
          if (stack.none { it.first == token.name }) continue
          while (stack.isNotEmpty()) {
            if (stack.last().first == token.name) {
              stack.removeAt(stack.lastIndex)
              break
            }
            stack.removeAt(stack.lastIndex)
          }
        }

        is Token.Text -> {
          val preformatted = stack.lastOrNull()?.first in RAW_TEXT_ELEMENTS ||
            stack.any { it.first in PREFORMATTED_ELEMENTS }
          // Outside `<pre>` and raw-text elements, HTML collapses whitespace runs
          // to a single space. Whitespace-only text stays a space inside an inline
          // flow (`<b>b</b> <i>c</i>`); flex and grid containers ignore it.
          val parent = stack.lastOrNull()
          var text = if (preformatted) token.content else collapseWhitespace(token.content)
          // A newline right after `<pre>` is not content.
          if (previous is Token.OpenTag && previous.name == "pre") {
            text = text.removePrefix("\r\n").removePrefix("\n")
          }
          if (text.isEmpty() && token.content.isNotEmpty() && parent != null && parent.first !in TABLE_PARENTS &&
            parent.second.style.display.let { it == Display.Block || it == Display.Inline || it == Display.InlineBlock }
          ) {
            text = " "
          }
          if (text.isEmpty()) continue

          if (parent != null) {
            val textNode = TextNode(mason, text)
            parent.second.appendChild(textNode)
          } else {
            // Top-level text — wrap in a text container
            val textView = mason.createTextView(context, TextType.Span)
            val textNode = TextNode(mason, text)
            textView.node.appendChild(textNode)
            roots.add(textView.node)
          }
        }
      }
    }

    return roots
  }

  /** Gives a `<textarea>` its text or a `<select>` its options. */
  private fun fillControl(view: Any?, tokens: List<Token>) {
    if (view is TextArea) {
      view.value = decodeEntities(tokens.filterIsInstance<Token.Text>().joinToString("") { it.content }).removePrefix("\n")
      return
    }
    val select = view as? Input ?: return
    val lines = mutableListOf<Pair<String, StringBuilder>>()
    var inOption = false
    var grouped = false
    var groupDisabled = false
    var index = -1
    var chosen = -1
    var first = -1
    for (token in tokens) {
      when (token) {
        is Token.OpenTag -> when (token.name) {
          "optgroup" -> {
            inOption = false
            grouped = true
            groupDisabled = "disabled" in token.attributes
            lines.add("g" to StringBuilder(token.attributes["label"] ?: ""))
          }
          "option" -> {
            index++
            val disabled = groupDisabled || "disabled" in token.attributes
            val label = token.attributes["label"] ?: ""
            lines.add((if (grouped) "i" else "") + (if (disabled) "d" else "") to StringBuilder(label))
            if ("selected" in token.attributes) chosen = index
            if (first < 0 && !disabled) first = index
            // A label is shown instead of the text.
            inOption = label.isEmpty()
          }
        }
        is Token.CloseTag -> when (token.name) {
          "optgroup" -> {
            inOption = false
            grouped = false
            groupDisabled = false
          }
          "option" -> inOption = false
        }
        is Token.Text -> if (inOption) lines.last().second.append(token.content)
      }
    }
    select.options = lines.joinToString("\u001E") { (flags, label) -> "$flags\u001F${collapseWhitespace(label.toString()).trim()}" }
    select.selectedIndex = if (chosen >= 0) chosen else first
  }

  // endregion

  // region Element Factory

  /**
   * The browser UA default for `<ul>`/`<ol>`: `margin: 1em 0` and a
   * `padding-inline-start: 40px` gutter, which is what reserves the space
   * `ListMarkers` draws each bullet into. Mirrors `applyListUaDefaults` in
   * web.ts so markup and JSX produce the same box.
   */
  /**
   * Collapse whitespace the way HTML does outside a `white-space: pre` context:
   * every run of whitespace becomes one space, and a run that is *only*
   * whitespace becomes empty. Leading and trailing spaces around markup are kept as
   * a single space, because `a <b>b</b>` needs the gap.
   */
  private fun collapseWhitespace(text: String): String {
    if (text.isEmpty()) return text
    if (text.isBlank()) return ""
    val collapsed = StringBuilder(text.length)
    var inWhitespace = false
    for (ch in text) {
      if (ch.isWhitespace()) {
        inWhitespace = true
      } else {
        if (inWhitespace && collapsed.isNotEmpty()) collapsed.append(' ')
        else if (inWhitespace && collapsed.isEmpty()) collapsed.append(' ')
        inWhitespace = false
        collapsed.append(ch)
      }
    }
    if (inWhitespace) collapsed.append(' ')
    return collapsed.toString()
  }

  private fun applyListUaDefaults(view: org.nativescript.mason.masonkit.View, ordered: Boolean) {
    val scale = Mason.shared.scale
    view.node.style.also { style ->
      val vertical = LengthPercentageAuto.Points(16f * scale)
      val margin = style.margin
      style.margin = Rect(top = vertical, right = margin.right, bottom = vertical, left = margin.left)
      val padding = style.padding
      style.padding = Rect(
        top = padding.top,
        right = padding.right,
        bottom = padding.bottom,
        left = LengthPercentage.Points(40f * scale),
      )
      style.listStyleType = if (ordered) ListStyleType.Decimal else ListStyleType.Disc
    }
  }

  /** The browser UA styles of the parts of a table, as in web.ts, and the columns and rows they span. */
  private fun applyTableUaDefaults(style: Style, name: String, attributes: Map<String, String>) {
    applyDeclarations(TABLE_STYLES.getValue(name), style)
    val isCell = name == "td" || name == "th"
    when {
      name == "table" -> style.centerCells()
      isCell -> {
        val toEnd = attributes["rowspan"]?.trim()?.toIntOrNull() == 0
        style.setCellSpan(spanOf(attributes["colspan"]), if (toEnd) 255 else spanOf(attributes["rowspan"]))
      }
      name == "col" || name == "colgroup" -> style.setCellSpan(spanOf(attributes["span"]), 1)
    }
  }

  private fun spanOf(value: String?): Int = (value?.trim()?.toIntOrNull() ?: 1).coerceIn(1, 254)

  private fun createElement(name: String, attributes: Map<String, String>): Node {
    val element: Element = when (name) {
      // Container / block-level elements
      "div", "section", "header", "footer", "article", "main", "nav", "aside",
      "figure", "figcaption", "address", "details", "summary", "hgroup",
      "dl", "dt", "dd", "form", "fieldset", "picture", "hr" ->
        mason.createView(context)

      // Text elements
      "p" -> mason.createTextView(context, TextType.P)
      // Inline / phrasing text elements share an inline (span) box so they flow
      // within the surrounding line instead of breaking it.
      "span", "small", "mark", "sub", "sup", "u", "s", "strike", "del", "ins",
      "abbr", "cite", "q", "dfn", "kbd", "samp", "var", "time", "output",
      "data", "bdi", "bdo", "big", "tt", "label", "ruby", "wbr" ->
        mason.createTextView(context, TextType.Span)
      "code" -> mason.createTextView(context, TextType.Code)
      "pre" -> mason.createTextView(context, TextType.Pre)
      "h1" -> mason.createTextView(context, TextType.H1)
      "h2" -> mason.createTextView(context, TextType.H2)
      "h3" -> mason.createTextView(context, TextType.H3)
      "h4" -> mason.createTextView(context, TextType.H4)
      "h5" -> mason.createTextView(context, TextType.H5)
      "h6" -> mason.createTextView(context, TextType.H6)
      "b" -> mason.createTextView(context, TextType.B)
      "strong" -> mason.createTextView(context, TextType.Strong)
      "em" -> mason.createTextView(context, TextType.Em)
      "i" -> mason.createTextView(context, TextType.I)
      "a" -> mason.createTextView(context, TextType.A)
      "blockquote" -> mason.createTextView(context, TextType.Blockquote)

      // List elements. Plain containers whose `<li>` children are TextType.Li
      // text views — the only arrangement `ListMarkers` can draw a bullet for.
      // `createListView`/`createListItem` build the data-bound RecyclerView
      // widget instead, which draws nothing for static markup.
      "ul" -> mason.createView(context).also { applyListUaDefaults(it, ordered = false) }
      "ol" -> mason.createView(context).also { applyListUaDefaults(it, ordered = true) }
      "li" -> mason.createTextView(context, TextType.Li)

      "table", "caption", "thead", "tbody", "tfoot", "tr", "td", "th", "col", "colgroup" ->
        mason.createView(context).also { applyTableUaDefaults(it.node.style, name, attributes) }

      // Self-closing / special elements
      "br" -> mason.createBr(context)

      "img" -> {
        val img = mason.createImageView(context)
        attributes["src"]?.let { img.src = it }
        applyAttributes(attributes, img)
        return img.node
      }

      // Scroll
      "scroll" -> mason.createScrollView(context)

      // Input
      "input" -> {
        val inputType = mapInputType(attributes["type"])
        mason.createInput(context, inputType)
      }

      "select" -> mason.createInput(context, Input.Type.Select)

      // Multi-line text input
      "textarea" -> mason.createTextArea(context)

      // Button
      "button" -> mason.createButton(context)

      // Unknown tags become generic views
      else -> mason.createView(context)
    }

    when (name) {
      "details" -> {
        Details.setRole(element, Details.DETAILS)
        // A boolean attribute: present means open.
        if (attributes.containsKey("open")) Details.setOpen(element, true)
      }
      "summary" -> Details.setRole(element, Details.SUMMARY)
    }

    applyAttributes(attributes, element)
    return element.node
  }

  // endregion

  // region Attribute Application

  private fun applyAttributes(attributes: Map<String, String>, element: Element) {
    for ((key, value) in attributes) {
      when (key) {
        "style" -> applyInlineStyle(value, element)
        "src" -> {
          if (element is Img) {
            element.src = value
          }
        }
        // `class` and `id` are recorded but do NOT drive the CSS cascade: these
        // are native views with mason nodes, not NativeScript ViewBase instances,
        // so NativeScript's selector engine never sees them. Kept so an app can
        // find and style a parsed subtree itself.
        "class" -> element.node.htmlAttributes["class"] = value
        "id" -> element.node.htmlAttributes["id"] = value
        "href" -> element.node.htmlAttributes["href"] = value
        "alt", "title" -> element.node.htmlAttributes[key] = value
        "width" -> parseDimension(value)?.let { d ->
          element.configure { style ->
            val current = style.size
            style.size = Size(d, current.height)
          }
        }
        "height" -> parseDimension(value)?.let { d ->
          element.configure { style ->
            val current = style.size
            style.size = Size(current.width, d)
          }
        }
        "checked" -> (element as? Input)?.checked = true
        "readonly" -> {
          (element as? Input)?.readOnly = true
          (element as? TextArea)?.readOnly = true
        }
        "maxlength" -> value.toIntOrNull()?.takeIf { it >= 0 }?.let {
          (element as? Input)?.maxLength = it
          (element as? TextArea)?.maxLength = it
        }
        "name" -> {
          when (element) {
            is Input -> element.name = value
            is TextArea -> element.name = value
            else -> {}
          }
        }
        "placeholder" -> {
          when (element) {
            is Input -> element.placeholder = value
            is TextArea -> element.placeholder = value
            else -> {}
          }
        }
        "disabled" -> {
          // A boolean attribute is true whenever present, whatever its value.
          element.view.isEnabled = false
        }
      }
    }
    if (element is Input) {
      if (listOf("min", "max", "step").any { it in attributes }) {
        element.setBounds(attributes["min"] ?: "", attributes["max"] ?: "", attributes["step"] ?: "")
      }
      // The limits decide which values a range takes.
      attributes["value"]?.let { element.value = it }
    }
  }

  // endregion

  // region Inline Style Parsing

  /** Split on [separator], ignoring occurrences inside quotes or parentheses. */
  private fun splitTopLevel(input: String, separator: Char): List<String> {
    val out = mutableListOf<String>()
    val current = StringBuilder()
    var depth = 0
    var quote: Char? = null
    for (ch in input) {
      when {
        quote != null -> {
          if (ch == quote) quote = null
          current.append(ch)
        }
        ch == '"' || ch == '\'' -> {
          quote = ch
          current.append(ch)
        }
        ch == '(' -> {
          depth++
          current.append(ch)
        }
        ch == ')' -> {
          if (depth > 0) depth--
          current.append(ch)
        }
        ch == separator && depth == 0 -> {
          out.add(current.toString())
          current.setLength(0)
        }
        else -> current.append(ch)
      }
    }
    out.add(current.toString())
    return out
  }

  /** Index of the first [target] outside quotes and parentheses, or -1. */
  private fun indexOfTopLevel(input: String, target: Char): Int {
    var depth = 0
    var quote: Char? = null
    for ((index, ch) in input.withIndex()) {
      when {
        quote != null -> if (ch == quote) quote = null
        ch == '"' || ch == '\'' -> quote = ch
        ch == '(' -> depth++
        ch == ')' -> if (depth > 0) depth--
        ch == target && depth == 0 -> return index
      }
    }
    return -1
  }

  private fun applyInlineStyle(styleString: String, element: Element) {
    element.configure { style -> applyDeclarations(styleString, style) }
    if (hasViewportUnit(styleString)) viewportStyles[element] = styleString
  }

  // endregion

  // region Value Parsers

  // Length and color parsing delegate to the canonical package-level parsers
  // (Border.kt / Background.kt). That keeps device-scale and percentage handling
  // consistent with every other code path (margins, borders, backgrounds) and
  // reuses the shared length/color regexes instead of duplicating them here.

  private fun parseDimension(value: String): Dimension? {
    return when (val lpa = parseLengthPercentageAuto(value)) {
      LengthPercentageAuto.Auto -> Dimension.Auto
      is LengthPercentageAuto.Points -> Dimension.Points(lpa.points)
      is LengthPercentageAuto.Percent -> Dimension.Percent(lpa.percentage)
      LengthPercentageAuto.Zero -> Dimension.Points(0f)
      null -> null
    }
  }

  /** First whitespace-delimited token (e.g. the line keyword of a `text-decoration` shorthand). */
  private fun firstToken(value: String): String =
    value.split(WHITESPACE).firstOrNull { it.isNotEmpty() } ?: value

  /** Parses the `inset` shorthand (1–4 values, CSS order top / right / bottom / left). */
  // endregion

  // region Input Type Mapping

  private fun mapInputType(type: String?): Input.Type {
    return when (type?.lowercase()) {
      "text" -> Input.Type.Text
      "password" -> Input.Type.Password
      "email" -> Input.Type.Email
      "number" -> Input.Type.Number
      "tel", "telephone" -> Input.Type.Tel
      "url" -> Input.Type.Url
      "search" -> Input.Type.Search
      "date" -> Input.Type.Date
      "time" -> Input.Type.Time
      "datetime-local" -> Input.Type.DatetimeLocal
      "month" -> Input.Type.Month
      "week" -> Input.Type.Week
      "color" -> Input.Type.Color
      "checkbox" -> Input.Type.Checkbox
      "radio" -> Input.Type.Radio
      "range" -> Input.Type.Range
      "file" -> Input.Type.File
      "submit" -> Input.Type.Submit
      "reset" -> Input.Type.Reset
      "button" -> Input.Type.Button
      "hidden" -> Input.Type.Hidden
      else -> Input.Type.Text
    }
  }

  // endregion

  // region HTML Entity Decoding

  private fun decodeEntities(text: String): String {
    var result = text
    result = result.replace("&amp;", "&")
    result = result.replace("&lt;", "<")
    result = result.replace("&gt;", ">")
    result = result.replace("&quot;", "\"")
    result = result.replace("&#39;", "'")
    result = result.replace("&apos;", "'")
    result = result.replace("&nbsp;", "\u00A0")
    result = decodeNumericEntities(result)
    return result
  }

  private fun decodeNumericEntities(text: String): String {
    val sb = StringBuilder()
    val chars = text.toCharArray()
    val len = chars.size
    var i = 0

    while (i < len) {
      if (chars[i] == '&' && i + 2 < len && chars[i + 1] == '#') {
        var j = i + 2
        val isHex = j < len && (chars[j] == 'x' || chars[j] == 'X')
        if (isHex) j++

        val numStart = j
        while (j < len && chars[j] != ';') j++

        if (j < len && j > numStart) {
          val numStr = String(chars, numStart, j - numStart)
          val codePoint = if (isHex) {
            numStr.toIntOrNull(16)
          } else {
            numStr.toIntOrNull()
          }

          if (codePoint != null && Character.isValidCodePoint(codePoint)) {
            sb.appendCodePoint(codePoint)
            i = j + 1
            continue
          }
        }
      }
      sb.append(chars[i])
      i++
    }

    return sb.toString()
  }

  // endregion
}
