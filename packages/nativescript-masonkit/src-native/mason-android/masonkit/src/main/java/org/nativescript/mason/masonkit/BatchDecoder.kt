package org.nativescript.mason.masonkit

import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.charset.CharacterCodingException
import java.nio.charset.CharsetDecoder
import java.nio.charset.CodingErrorAction

/**
 * Protocol sink invoked by [BatchDecoder] for each decoded `MASON_BATCH_PROTOCOL v1` record.
 */
interface BatchSink {
  fun onCreateNode(nodeId: Int, kind: Int, subkind: Int, nodeFlags: Int)
  fun onDestroyNode(nodeId: Int)
  fun onInsertChild(parentId: Int, childId: Int, index: Int)
  fun onRemoveChild(parentId: Int, childId: Int)
  fun onWriteStyleBytes(nodeId: Int, styleOffset: Int, src: ByteBuffer, srcOffset: Int, byteLen: Int)
  fun onCommitStyle(nodeId: Int, lowLo: Int, lowHi: Int, highLo: Int, highHi: Int)
  fun onApplyCssDecls(nodeId: Int, css: String)
  fun onSetText(nodeId: Int, text: String)
  fun onSetImageSrc(nodeId: Int, src: String)
  fun onSetScrollOptions(nodeId: Int, scrollFlags: Int, scrollX: Float, scrollY: Float, applyScrollTo: Boolean)
  fun onSetInputProp(nodeId: Int, propId: Int, intVal: Int, strVal: String)
  fun onSetEventMask(nodeId: Int, eventMask: Int)
  fun onLayoutRoot(nodeId: Int, availWidth: Float, availHeight: Float, dpiScale: Float)
  fun onSetPseudoState(nodeId: Int, pseudoMask: Int)
  fun onSetAria(nodeId: Int, propId: Int, value: String)
}

/**
 * Zero-copy decoder and strict validator for `MASON_BATCH_PROTOCOL v1` (`0x4D424154`, "MBAT").
 *
 * Enforces header magic/version, 4-byte alignment, [MAX_NODE_ID] bounds, style buffer bounds
 * (including `StyleKeys.REF_COUNT` COW protection), string slice bounds even when `len == 0`,
 * and strict UTF-8 decoding (rejecting malformed or unmappable sequences).
 */
internal class BatchDecoder {

  private val utf8Decoder: CharsetDecoder = Charsets.UTF_8.newDecoder()
    .onMalformedInput(CodingErrorAction.REPORT)
    .onUnmappableCharacter(CodingErrorAction.REPORT)

  private fun decodeUtf8Slice(strings: ByteBuffer?, strLen: Int, offset: Int, len: Int): String? {
    if (strLen < 0 || offset < 0 || len < 0) return null
    if (strings == null && strLen > 0) return null
    val effectiveLimit = if (strings == null) 0 else minOf(strLen, strings.limit())
    val end = offset.toLong() + len.toLong()
    if (offset.toLong() > effectiveLimit.toLong() || end > effectiveLimit.toLong()) return null
    if (len == 0) return ""
    val slice = strings!!.duplicate()
    slice.position(offset)
    slice.limit(offset + len)
    return try {
      utf8Decoder.reset()
      utf8Decoder.decode(slice).toString()
    } catch (_: CharacterCodingException) {
      null
    }
  }

  private fun isValidNodeId(nodeId: Int): Boolean =
    nodeId >= 0 && nodeId < MasonBatchExecutor.MAX_NODE_ID

  private fun overlapsRefCount(styleOffset: Int, byteLen: Int): Boolean =
    byteLen > 0 &&
      styleOffset < StyleKeys.REF_COUNT + REF_COUNT_BYTES &&
      styleOffset + byteLen > StyleKeys.REF_COUNT

  fun decode(
    cmd: ByteBuffer,
    cmdLen: Int,
    strings: ByteBuffer?,
    strLen: Int,
    sink: BatchSink
  ): Int {
    if (cmdLen < MasonBatchExecutor.HEADER_SIZE || cmdLen > cmd.limit()) {
      return MasonBatchExecutor.ERR_INVALID_HEADER
    }
    if ((cmdLen and 3) != 0) return MasonBatchExecutor.ERR_UNALIGNED

    val buf = if (cmd.order() == ByteOrder.LITTLE_ENDIAN) {
      cmd
    } else {
      cmd.duplicate().order(ByteOrder.LITTLE_ENDIAN)
    }

    val magic = buf.getInt(0)
    if (magic != MasonBatchExecutor.MAGIC) return MasonBatchExecutor.ERR_INVALID_HEADER
    val version = buf.getShort(4).toInt() and 0xFFFF
    if (version != MasonBatchExecutor.VERSION) return MasonBatchExecutor.ERR_UNSUPPORTED_VERSION

    var pos = MasonBatchExecutor.HEADER_SIZE
    var executed = 0

    while (pos < cmdLen) {
      if (pos + MasonBatchExecutor.RECORD_HEADER_SIZE > cmdLen) {
        return MasonBatchExecutor.ERR_TRUNCATED
      }

      val opcode = buf.get(pos).toInt() and 0xFF
      val extra = buf.getShort(pos + 2).toInt() and 0xFFFF
      val nodeId = buf.getInt(pos + 4)
      pos += MasonBatchExecutor.RECORD_HEADER_SIZE

      if (!isValidNodeId(nodeId)) return MasonBatchExecutor.ERR_INVALID_NODE_ID

      when (opcode) {
        MasonBatchExecutor.OP_CREATE_NODE -> {
          if (pos + 4 > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          val kind = buf.get(pos).toInt() and 0xFF
          val subkind = buf.get(pos + 1).toInt() and 0xFF
          val nodeFlags = buf.getShort(pos + 2).toInt() and 0xFFFF
          pos += 4
          sink.onCreateNode(nodeId, kind, subkind, nodeFlags)
        }

        MasonBatchExecutor.OP_DESTROY_NODE -> {
          sink.onDestroyNode(nodeId)
        }

        MasonBatchExecutor.OP_INSERT_CHILD -> {
          if (pos + 8 > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          val childId = buf.getInt(pos)
          val index = buf.getInt(pos + 4)
          pos += 8
          if (!isValidNodeId(childId)) return MasonBatchExecutor.ERR_INVALID_NODE_ID
          sink.onInsertChild(nodeId, childId, index)
        }

        MasonBatchExecutor.OP_REMOVE_CHILD -> {
          if (pos + 4 > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          val childId = buf.getInt(pos)
          pos += 4
          if (!isValidNodeId(childId)) return MasonBatchExecutor.ERR_INVALID_NODE_ID
          sink.onRemoveChild(nodeId, childId)
        }

        MasonBatchExecutor.OP_WRITE_STYLE_BYTES -> {
          if (pos + 4 > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          val styleOffset = buf.getShort(pos).toInt() and 0xFFFF
          val byteLen = buf.getShort(pos + 2).toInt() and 0xFFFF
          pos += 4
          val padded = (byteLen + 3) and 3.inv()
          if (pos + padded > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          if (styleOffset + byteLen > StyleKeys.STYLE_BUFFER_SIZE || overlapsRefCount(styleOffset, byteLen)) {
            return MasonBatchExecutor.ERR_STYLE_BOUNDS
          }
          sink.onWriteStyleBytes(nodeId, styleOffset, buf, pos, byteLen)
          pos += padded
        }

        MasonBatchExecutor.OP_COMMIT_STYLE -> {
          if (pos + 16 > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          val lowLo = buf.getInt(pos)
          val lowHi = buf.getInt(pos + 4)
          val highLo = buf.getInt(pos + 8)
          val highHi = buf.getInt(pos + 12)
          pos += 16
          sink.onCommitStyle(nodeId, lowLo, lowHi, highLo, highHi)
        }

        MasonBatchExecutor.OP_APPLY_CSS_DECLS -> {
          if (pos + 8 > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          val strOffset = buf.getInt(pos)
          val sLen = buf.getInt(pos + 4)
          pos += 8
          val css = decodeUtf8Slice(strings, strLen, strOffset, sLen)
            ?: return MasonBatchExecutor.ERR_INVALID_STRING
          sink.onApplyCssDecls(nodeId, css)
        }

        MasonBatchExecutor.OP_SET_TEXT -> {
          if (pos + 8 > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          val strOffset = buf.getInt(pos)
          val sLen = buf.getInt(pos + 4)
          pos += 8
          val text = decodeUtf8Slice(strings, strLen, strOffset, sLen)
            ?: return MasonBatchExecutor.ERR_INVALID_STRING
          sink.onSetText(nodeId, text)
        }

        MasonBatchExecutor.OP_SET_IMAGE_SRC -> {
          if (pos + 8 > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          val strOffset = buf.getInt(pos)
          val sLen = buf.getInt(pos + 4)
          pos += 8
          val src = decodeUtf8Slice(strings, strLen, strOffset, sLen)
            ?: return MasonBatchExecutor.ERR_INVALID_STRING
          sink.onSetImageSrc(nodeId, src)
        }

        MasonBatchExecutor.OP_SET_SCROLL_OPTIONS -> {
          if (pos + 12 > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          val scrollFlags = buf.getInt(pos)
          val scrollX = buf.getFloat(pos + 4)
          val scrollY = buf.getFloat(pos + 8)
          pos += 12
          sink.onSetScrollOptions(
            nodeId,
            scrollFlags,
            scrollX,
            scrollY,
            (extra and MasonBatchExecutor.SCROLL_EXTRA_APPLY_SCROLL_TO) != 0
          )
        }

        MasonBatchExecutor.OP_SET_INPUT_PROP -> {
          if (pos + 12 > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          val propId = buf.getShort(pos).toInt() and 0xFFFF
          val intVal = buf.getShort(pos + 2).toInt() and 0xFFFF
          val strOffset = buf.getInt(pos + 4)
          val sLen = buf.getInt(pos + 8)
          pos += 12
          val strVal = decodeUtf8Slice(strings, strLen, strOffset, sLen)
            ?: return MasonBatchExecutor.ERR_INVALID_STRING
          sink.onSetInputProp(nodeId, propId, intVal, strVal)
        }

        MasonBatchExecutor.OP_SET_EVENT_MASK -> {
          if (pos + 4 > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          val eventMask = buf.getInt(pos)
          pos += 4
          sink.onSetEventMask(nodeId, eventMask)
        }

        MasonBatchExecutor.OP_LAYOUT_ROOT -> {
          if (pos + 12 > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          val availWidth = buf.getFloat(pos)
          val availHeight = buf.getFloat(pos + 4)
          val dpiScale = buf.getFloat(pos + 8)
          pos += 12
          sink.onLayoutRoot(nodeId, availWidth, availHeight, dpiScale)
        }

        MasonBatchExecutor.OP_SET_PSEUDO_STATE -> {
          if (pos + 4 > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          val pseudoMask = buf.getShort(pos).toInt() and 0xFFFF
          pos += 4
          sink.onSetPseudoState(nodeId, pseudoMask)
        }

        MasonBatchExecutor.OP_SET_ARIA -> {
          if (pos + 12 > cmdLen) return MasonBatchExecutor.ERR_TRUNCATED
          val propId = buf.getShort(pos).toInt() and 0xFFFF
          val strOffset = buf.getInt(pos + 4)
          val sLen = buf.getInt(pos + 8)
          pos += 12
          val value = decodeUtf8Slice(strings, strLen, strOffset, sLen)
            ?: return MasonBatchExecutor.ERR_INVALID_STRING
          sink.onSetAria(nodeId, propId, value)
        }

        else -> return MasonBatchExecutor.ERR_UNKNOWN_OPCODE
      }

      executed++
    }

    return executed
  }

  private companion object {
    const val REF_COUNT_BYTES: Int = 4
  }
}
