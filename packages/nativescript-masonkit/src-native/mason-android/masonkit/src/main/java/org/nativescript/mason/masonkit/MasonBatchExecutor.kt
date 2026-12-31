package org.nativescript.mason.masonkit

import android.content.Context
import android.view.View
import android.view.ViewGroup
import androidx.core.view.ViewCompat
import org.nativescript.mason.masonkit.enums.TextType
import java.nio.ByteBuffer

/**
 * Callback invoked for native events enabled on a node via [MasonBatchExecutor.OP_SET_EVENT_MASK].
 */
fun interface BatchEventListener {
  fun onEvent(nodeId: Int, eventType: String, payload: String?)
}

/**
 * Native Android executor for `MASON_BATCH_PROTOCOL v1` (`0x4D424154`, "MBAT").
 *
 * Implements [BatchSink] directly (zero per-batch sink allocation), maintains a bounded dense
 * `Array<Any?>` node table keyed by integer `nodeId`, and executes all 15 protocol opcodes in
 * a single JNI/JVM boundary crossing.
 */
class MasonBatchExecutor(initialCapacity: Int = 64) : BatchSink {

  /** Compatibility alias for callers referencing `MasonBatchExecutor.BatchSink`. */
  interface BatchSink : org.nativescript.mason.masonkit.BatchSink

  private val decoder = BatchDecoder()
  private var entries: Array<Any?> = arrayOfNulls(initialCapacity.coerceIn(16, MAX_NODE_ID))
  private val events = BatchEventBinder(entries.size)
  private var activeCount: Int = 0
  private var maxNodeId: Int = -1
  private var eventListener: BatchEventListener? = null
  private var activeContext: Context? = null
  private var activeMason: Mason? = null

  /**
   * Executes a `MASON_BATCH_PROTOCOL v1` command buffer against this executor's node table.
   * Returns the number of commands executed (`>= 0`) or a negative `ERR_*` status code on protocol error.
   */
  fun execute(
    context: Context,
    mason: Mason,
    cmd: ByteBuffer,
    cmdLen: Int,
    strings: ByteBuffer?,
    strLen: Int
  ): Int {
    val prevContext = activeContext
    val prevMason = activeMason
    activeContext = context
    activeMason = mason
    return try {
      decoder.decode(cmd, cmdLen, strings, strLen, this)
    } finally {
      activeContext = prevContext
      activeMason = prevMason
    }
  }

  internal fun decodeBatch(
    cmd: ByteBuffer,
    cmdLen: Int,
    strings: ByteBuffer?,
    strLen: Int,
    sink: org.nativescript.mason.masonkit.BatchSink
  ): Int = decoder.decode(cmd, cmdLen, strings, strLen, sink)

  override fun onCreateNode(nodeId: Int, kind: Int, subkind: Int, nodeFlags: Int) {
    val context = activeContext ?: return
    val mason = activeMason ?: return
    if (nodeId < 0 || nodeId >= MAX_NODE_ID) return
    val isAnonymous = (nodeFlags and NODE_FLAG_ANONYMOUS) != 0
    if (kind == KIND_FOREIGN) {
      (getEntry(nodeId) as? View)?.let { mason.nodeForView(it) }
      return
    }
    events.detach(nodeId)
    val created: Any = when (kind) {
      KIND_VIEW -> mason.createView(context)
      KIND_TEXT -> mason.createTextView(context, TextType.entries.getOrElse(subkind) { TextType.None }, isAnonymous)
      KIND_TEXT_NODE -> TextNode(mason)
      KIND_IMAGE -> mason.createImageView(context)
      KIND_SCROLL -> mason.createScrollView(context)
      KIND_BUTTON -> mason.createButton(context)
      KIND_INPUT -> mason.createInput(context, Input.Type.entries.getOrElse(subkind) { Input.Type.Text })
      KIND_TEXT_AREA -> mason.createTextArea(context)
      KIND_LIST -> mason.createListView(context, isOrdered = subkind != 0)
      KIND_LI -> mason.createListItem(context)
      KIND_BR -> mason.createBr(context)
      else -> mason.createView(context)
    }
    putEntry(nodeId, created)
  }

  override fun onDestroyNode(nodeId: Int) {
    val mason = activeMason ?: return
    if (nodeId !in entries.indices) return
    val obj = entries[nodeId] ?: return
    events.detach(nodeId)
    val node = extractNode(obj, mason, createIfMissing = false)
    if (node != null) {
      node.parent?.removeChild(node)
    } else if (obj is View) {
      (obj.parent as? ViewGroup)?.removeView(obj)
    }
    entries[nodeId] = null
    events.clearMask(nodeId)
    activeCount = (activeCount - 1).coerceAtLeast(0)
  }

  override fun onInsertChild(parentId: Int, childId: Int, index: Int) {
    val mason = activeMason ?: return
    val parentNode = extractNode(getEntry(parentId), mason, createIfMissing = true) ?: return
    val childNode = extractNode(getEntry(childId), mason, createIfMissing = true) ?: return
    if (index < 0) parentNode.appendChild(childNode) else parentNode.addChildAt(childNode, index)
  }

  override fun onRemoveChild(parentId: Int, childId: Int) {
    val mason = activeMason ?: return
    val parentNode = extractNode(getEntry(parentId), mason, createIfMissing = false) ?: return
    val childNode = extractNode(getEntry(childId), mason, createIfMissing = false) ?: return
    parentNode.removeChild(childNode)
  }

  override fun onWriteStyleBytes(nodeId: Int, styleOffset: Int, src: ByteBuffer, srcOffset: Int, byteLen: Int) {
    val mason = activeMason ?: return
    if (byteLen == 0) return
    val dst = extractStyle(getEntry(nodeId), mason)?.writableValue ?: return
    var i = 0
    while (i + 4 <= byteLen) {
      dst.putInt(styleOffset + i, src.getInt(srcOffset + i))
      i += 4
    }
    while (i < byteLen) {
      dst.put(styleOffset + i, src.get(srcOffset + i))
      i++
    }
  }

  override fun onCommitStyle(nodeId: Int, lowLo: Int, lowHi: Int, highLo: Int, highHi: Int) {
    val mason = activeMason ?: return
    val obj = getEntry(nodeId) ?: return
    val low = (lowHi.toLong() shl 32) or (lowLo.toLong() and 0xFFFFFFFFL)
    val high = (highHi.toLong() shl 32) or (highLo.toLong() and 0xFFFFFFFFL)
    when (obj) {
      is Element -> obj.syncStyle(low, high)
      is View -> mason.syncStyleParts(obj, lowLo, lowHi, highLo, highHi)
      is Node -> obj.style.setStateFromHalves(low, high)
    }
  }

  override fun onApplyCssDecls(nodeId: Int, css: String) {
    val mason = activeMason ?: return
    if (css.isEmpty()) return
    extractStyle(getEntry(nodeId), mason)?.configure { s -> HTMLParser.applyDeclarations(css, s) }
  }

  override fun onSetText(nodeId: Int, text: String) {
    when (val obj = getEntry(nodeId)) {
      is TextNode -> obj.data = text
      is TextContainer -> obj.engine.textContent = text
      is TextArea -> obj.value = text
      is Input -> obj.value = text
      is android.widget.TextView -> obj.text = text
    }
  }

  override fun onSetImageSrc(nodeId: Int, src: String) {
    (getEntry(nodeId) as? Img)?.src = src
  }

  override fun onSetScrollOptions(
    nodeId: Int,
    scrollFlags: Int,
    scrollX: Float,
    scrollY: Float,
    applyScrollTo: Boolean
  ) {
    val scroll = getEntry(nodeId) as? TwoDScrollView ?: return
    val enableX = (scrollFlags and SCROLL_FLAG_X) != 0
    val enableY = (scrollFlags and SCROLL_FLAG_Y) != 0
    val showIndicator = (scrollFlags and SCROLL_FLAG_SHOW_INDICATOR) != 0
    scroll.enableScrollX = enableX
    scroll.enableScrollY = enableY
    scroll.isHorizontalScrollBarEnabled = showIndicator && enableX
    scroll.isVerticalScrollBarEnabled = showIndicator && enableY
    if (applyScrollTo) scroll.scrollTo(scrollX.toInt(), scrollY.toInt())
  }

  override fun onSetInputProp(nodeId: Int, propId: Int, intVal: Int, strVal: String) {
    val mason = activeMason ?: return
    val obj = getEntry(nodeId) ?: return
    val boolVal = intVal != 0
    when (propId) {
      INPUT_PROP_VALUE -> when (obj) {
        is Input -> obj.value = strVal
        is TextArea -> obj.value = strVal
        is android.widget.TextView -> obj.text = strVal
      }
      INPUT_PROP_PLACEHOLDER -> when (obj) {
        is Input -> obj.placeholder = strVal
        is TextArea -> obj.placeholder = strVal
        is android.widget.TextView -> obj.hint = strVal
      }
      INPUT_PROP_DISABLED -> {
        (obj as? View)?.isEnabled = !boolVal
        extractNode(obj, mason, createIfMissing = false)?.setPseudo(PseudoState.DISABLED, boolVal)
      }
      INPUT_PROP_READONLY -> when (obj) {
        is Input -> obj.readOnly = boolVal
        is TextArea -> obj.readOnly = boolVal
      }
      INPUT_PROP_SECURE -> if (obj is Input) {
        if (boolVal) obj.type = Input.Type.Password
        else if (obj.type == Input.Type.Password) obj.type = Input.Type.Text
      }
      INPUT_PROP_MULTILINE -> when (obj) {
        is Input -> obj.textInput.isSingleLine = !boolVal
        is TextArea -> obj.isSingleLine = !boolVal
      }
      INPUT_PROP_MAX_LENGTH -> {
        val maxLen = if (intVal == 0xFFFF) -1 else intVal
        if (obj is Input) obj.maxLength = maxLen else if (obj is TextArea) obj.maxLength = maxLen
      }
      INPUT_PROP_CHECKED -> if (obj is Input) obj.checked = boolVal
      INPUT_PROP_FOCUS -> (obj as? View)?.let { if (boolVal) it.requestFocus() else it.clearFocus() }
    }
  }

  override fun onSetEventMask(nodeId: Int, eventMask: Int) {
    val mason = activeMason ?: return
    val obj = getEntry(nodeId) ?: return
    if (!ensureCapacity(nodeId)) return
    val node = extractNode(obj, mason, createIfMissing = true)
    events.updateMask(nodeId, eventMask, obj, mason, node) { eventListener }
  }

  override fun onLayoutRoot(nodeId: Int, availWidth: Float, availHeight: Float, dpiScale: Float) {
    val mason = activeMason ?: return
    if (dpiScale > 0f && dpiScale.isFinite() && dpiScale != mason.scale) {
      mason.setDeviceScale(dpiScale)
    }
    val element = getEntry(nodeId) as? Element ?: return
    val w = if (availWidth < 0f || !availWidth.isFinite()) AvailableSpace.MaxContent.value else availWidth
    val h = if (availHeight < 0f || !availHeight.isFinite()) AvailableSpace.MaxContent.value else availHeight
    val tree = element.computeAndLayout(w, h)
    element.applyLayoutFlat(element.node, tree)
  }

  override fun onSetPseudoState(nodeId: Int, pseudoMask: Int) {
    val mason = activeMason ?: return
    extractNode(getEntry(nodeId), mason, createIfMissing = false)?.setPseudoMask(pseudoMask)
  }

  override fun onSetAria(nodeId: Int, propId: Int, value: String) {
    val mason = activeMason ?: return
    val obj = getEntry(nodeId) ?: return
    val view = obj as? View
    val node = extractNode(obj, mason, createIfMissing = false)
    val truthy = value.equals("true", ignoreCase = true) || value == "1"
    when (propId) {
      ARIA_LABEL -> view?.contentDescription = value
      ARIA_ROLE -> {
        node?.htmlAttributes?.put("role", value)
        view?.let { ViewCompat.setAccessibilityHeading(it, value.equals("heading", ignoreCase = true)) }
      }
      ARIA_DISABLED -> {
        view?.isEnabled = !truthy
        node?.htmlAttributes?.put("aria-disabled", value)
      }
      ARIA_HIDDEN -> view?.importantForAccessibility =
        if (truthy) View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS else View.IMPORTANT_FOR_ACCESSIBILITY_AUTO
      ARIA_SELECTED -> view?.isSelected = truthy
      ARIA_LIVE -> view?.accessibilityLiveRegion = when (value.lowercase()) {
        "assertive" -> View.ACCESSIBILITY_LIVE_REGION_ASSERTIVE
        "polite" -> View.ACCESSIBILITY_LIVE_REGION_POLITE
        else -> View.ACCESSIBILITY_LIVE_REGION_NONE
      }
      ARIA_VALUE_TEXT -> {
        node?.htmlAttributes?.put("aria-valuetext", value)
        view?.let { ViewCompat.setStateDescription(it, value) }
      }
      else -> node?.htmlAttributes?.put(ARIA_ATTR_NAMES[propId] ?: "aria-$propId", value)
    }
  }

  /** Returns the Android [View] registered under [nodeId], or null for missing / non-View entries. */
  fun getView(nodeId: Int): View? = getEntry(nodeId) as? View

  /** Returns the Mason [Node] associated with [nodeId], if present. */
  fun getNode(nodeId: Int): Node? = when (val obj = getEntry(nodeId)) {
    is Element -> obj.node
    is Node -> obj
    else -> null
  }

  /** Registers an externally created Android [View] (foreign view) at [nodeId]. */
  fun registerForeignView(nodeId: Int, view: View) {
    if (nodeId < 0 || nodeId >= MAX_NODE_ID) return
    events.detach(nodeId)
    putEntry(nodeId, view)
  }

  /**
   * Copies `[x, y, width, height]` for [nodeId] into [out] (length >= 4).
   * Returns true if the node exists and [out] was populated.
   */
  fun getRect(nodeId: Int, out: FloatArray): Boolean {
    if (out.size < 4) return false
    val obj = getEntry(nodeId) ?: return false
    val node = when (obj) {
      is Element -> obj.node
      is Node -> obj
      else -> null
    }
    if (node != null && node.layoutTreeRef.nodeCount > 0) {
      out[0] = node.computedX; out[1] = node.computedY
      out[2] = node.computedWidth; out[3] = node.computedHeight
      return true
    }
    val view = obj as? View ?: return false
    out[0] = view.left.toFloat(); out[1] = view.top.toFloat()
    out[2] = view.width.toFloat(); out[3] = view.height.toFloat()
    return true
  }

  /** Sets or clears the unified listener for events gated by [OP_SET_EVENT_MASK]. */
  fun setEventListener(cb: BatchEventListener?) {
    eventListener = cb
  }

  /** Detaches all registered event listeners and empties the dense node table. */
  fun clear() {
    val limit = minOf(maxNodeId + 1, entries.size)
    events.clearUpTo(limit)
    for (id in 0 until limit) entries[id] = null
    activeCount = 0
    maxNodeId = -1
  }

  internal fun activeNodeCount(): Int = activeCount
  internal fun tableCapacity(): Int = entries.size
  internal fun currentEventMask(nodeId: Int): Int = events.currentMask(nodeId)

  private fun ensureCapacity(nodeId: Int): Boolean {
    if (nodeId < 0 || nodeId >= MAX_NODE_ID) return false
    if (nodeId < entries.size) return true
    var nextSize = entries.size.toLong() * 2L
    while (nextSize <= nodeId.toLong()) nextSize *= 2L
    val capped = nextSize.coerceAtMost(MAX_NODE_ID.toLong()).toInt()
    entries = entries.copyOf(capped)
    events.resize(capped)
    return true
  }

  private fun putEntry(nodeId: Int, entry: Any) {
    if (!ensureCapacity(nodeId)) return
    if (entries[nodeId] == null) activeCount++
    entries[nodeId] = entry
    if (nodeId > maxNodeId) maxNodeId = nodeId
  }

  private fun getEntry(nodeId: Int): Any? =
    if (nodeId in entries.indices) entries[nodeId] else null

  private fun extractNode(obj: Any?, mason: Mason, createIfMissing: Boolean): Node? = when (obj) {
    is Element -> obj.node
    is Node -> obj
    is View -> if (createIfMissing) mason.nodeForView(obj) else mason.foreignNode(obj)
    else -> null
  }

  private fun extractStyle(obj: Any?, mason: Mason): Style? = when (obj) {
    is Element -> obj.style
    is Node -> obj.style
    is View -> mason.nodeForView(obj).style
    else -> null
  }

  companion object {
    const val MAGIC: Int = 0x4D424154 // "MBAT"
    const val VERSION: Int = 1
    const val HEADER_SIZE: Int = 8
    const val RECORD_HEADER_SIZE: Int = 8
    const val MAX_NODE_ID: Int = 65_536

    // Opcodes (MASON_BATCH_PROTOCOL v1)
    const val OP_CREATE_NODE: Int = 0x01
    const val OP_DESTROY_NODE: Int = 0x02
    const val OP_INSERT_CHILD: Int = 0x03
    const val OP_REMOVE_CHILD: Int = 0x04
    const val OP_WRITE_STYLE_BYTES: Int = 0x05
    const val OP_COMMIT_STYLE: Int = 0x06
    const val OP_APPLY_CSS_DECLS: Int = 0x07
    const val OP_SET_TEXT: Int = 0x08
    const val OP_SET_IMAGE_SRC: Int = 0x09
    const val OP_SET_SCROLL_OPTIONS: Int = 0x0A
    const val OP_SET_INPUT_PROP: Int = 0x0B
    const val OP_SET_EVENT_MASK: Int = 0x0C
    const val OP_LAYOUT_ROOT: Int = 0x0D
    const val OP_SET_PSEUDO_STATE: Int = 0x0E
    const val OP_SET_ARIA: Int = 0x0F

    // Node kinds
    const val KIND_VIEW: Int = 0
    const val KIND_TEXT: Int = 1
    const val KIND_TEXT_NODE: Int = 2
    const val KIND_IMAGE: Int = 3
    const val KIND_SCROLL: Int = 4
    const val KIND_BUTTON: Int = 5
    const val KIND_INPUT: Int = 6
    const val KIND_TEXT_AREA: Int = 7
    const val KIND_LIST: Int = 8
    const val KIND_LI: Int = 9
    const val KIND_BR: Int = 10
    const val KIND_FOREIGN: Int = 11

    // Node flags & scroll flags
    const val NODE_FLAG_ANONYMOUS: Int = 1 shl 0
    const val SCROLL_FLAG_X: Int = 1 shl 0
    const val SCROLL_FLAG_Y: Int = 1 shl 1
    const val SCROLL_FLAG_SHOW_INDICATOR: Int = 1 shl 2
    const val SCROLL_EXTRA_APPLY_SCROLL_TO: Int = 1 shl 0

    // Input prop IDs
    const val INPUT_PROP_VALUE: Int = 1
    const val INPUT_PROP_PLACEHOLDER: Int = 2
    const val INPUT_PROP_DISABLED: Int = 3
    const val INPUT_PROP_READONLY: Int = 4
    const val INPUT_PROP_SECURE: Int = 5
    const val INPUT_PROP_MULTILINE: Int = 6
    const val INPUT_PROP_MAX_LENGTH: Int = 7
    const val INPUT_PROP_CHECKED: Int = 8
    const val INPUT_PROP_FOCUS: Int = 9

    // Event mask bits
    const val EVENT_TAP: Int = 1 shl 0
    const val EVENT_POINTER: Int = 1 shl 1
    const val EVENT_HOVER: Int = 1 shl 2
    const val EVENT_INPUT: Int = 1 shl 3
    const val EVENT_FOCUS: Int = 1 shl 4
    const val EVENT_SCROLL: Int = 1 shl 5
    const val EVENT_LAYOUT: Int = 1 shl 6
    const val EVENT_KEY: Int = 1 shl 7

    // ARIA prop IDs (shared MasonBatchAriaProp v1)
    const val ARIA_LABEL: Int = 1
    const val ARIA_ROLE: Int = 2
    const val ARIA_CHECKED: Int = 3
    const val ARIA_DISABLED: Int = 4
    const val ARIA_EXPANDED: Int = 5
    const val ARIA_HIDDEN: Int = 6
    const val ARIA_SELECTED: Int = 7
    const val ARIA_LIVE: Int = 8
    const val ARIA_VALUE_MIN: Int = 9
    const val ARIA_VALUE_MAX: Int = 10
    const val ARIA_VALUE_NOW: Int = 11
    const val ARIA_VALUE_TEXT: Int = 12

    // Error status codes
    const val ERR_INVALID_HEADER: Int = -1
    const val ERR_UNSUPPORTED_VERSION: Int = -2
    const val ERR_UNALIGNED: Int = -3
    const val ERR_TRUNCATED: Int = -4
    const val ERR_UNKNOWN_OPCODE: Int = -5
    const val ERR_INVALID_STRING: Int = -6
    const val ERR_INVALID_STYLE_RANGE: Int = -7
    const val ERR_STYLE_BOUNDS: Int = ERR_INVALID_STYLE_RANGE
    const val ERR_INVALID_NODE_ID: Int = -8

    private val ARIA_ATTR_NAMES = mapOf(
      ARIA_CHECKED to "aria-checked",
      ARIA_EXPANDED to "aria-expanded",
      ARIA_VALUE_MIN to "aria-valuemin",
      ARIA_VALUE_MAX to "aria-valuemax",
      ARIA_VALUE_NOW to "aria-valuenow"
    )

    @JvmStatic
    val shared: MasonBatchExecutor = MasonBatchExecutor()

    @JvmStatic
    fun exec(context: Context, mason: Mason, cmd: ByteBuffer, cmdLen: Int, strings: ByteBuffer?, strLen: Int): Int =
      shared.execute(context, mason, cmd, cmdLen, strings, strLen)
  }
}
