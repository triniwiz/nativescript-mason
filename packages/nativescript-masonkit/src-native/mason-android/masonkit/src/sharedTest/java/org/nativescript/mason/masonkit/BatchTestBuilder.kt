package org.nativescript.mason.masonkit

import android.content.Context
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * Shared `MASON_BATCH_PROTOCOL v1` encoder used by both JVM unit tests and Android instrumented tests.
 */
internal class BatchTestBuilder {
  private val cmd = ByteArrayOutputStream()
  private val str = ByteArrayOutputStream()

  init {
    writeHeader(MasonBatchExecutor.MAGIC, MasonBatchExecutor.VERSION, 0)
  }

  fun resetWithHeader(magic: Int, version: Int, reserved: Int = 0) {
    cmd.reset()
    writeHeader(magic, version, reserved)
  }

  private fun writeHeader(magic: Int, version: Int, reserved: Int) {
    putInt(magic)
    putShort(version)
    putShort(reserved)
  }

  private fun putByte(v: Int) = cmd.write(v and 0xFF)
  private fun putShort(v: Int) {
    cmd.write(v and 0xFF)
    cmd.write((v ushr 8) and 0xFF)
  }

  private fun putInt(v: Int) {
    cmd.write(v and 0xFF)
    cmd.write((v ushr 8) and 0xFF)
    cmd.write((v ushr 16) and 0xFF)
    cmd.write((v ushr 24) and 0xFF)
  }

  private fun putFloat(v: Float) = putInt(java.lang.Float.floatToRawIntBits(v))

  fun intern(s: String): Pair<Int, Int> = internRaw(s.toByteArray(Charsets.UTF_8))

  fun internRaw(bytes: ByteArray): Pair<Int, Int> {
    val off = str.size()
    str.write(bytes)
    return off to bytes.size
  }

  fun recordHeader(opcode: Int, nodeId: Int, flags: Int = 0, extra: Int = 0) {
    putByte(opcode)
    putByte(flags)
    putShort(extra)
    putInt(nodeId)
  }

  fun createNode(nodeId: Int, kind: Int, subkind: Int = 0, nodeFlags: Int = 0) {
    recordHeader(MasonBatchExecutor.OP_CREATE_NODE, nodeId)
    putByte(kind)
    putByte(subkind)
    putShort(nodeFlags)
  }

  fun destroyNode(nodeId: Int) {
    recordHeader(MasonBatchExecutor.OP_DESTROY_NODE, nodeId)
  }

  fun insertChild(parentId: Int, childId: Int, index: Int = -1) {
    recordHeader(MasonBatchExecutor.OP_INSERT_CHILD, parentId)
    putInt(childId)
    putInt(index)
  }

  fun removeChild(parentId: Int, childId: Int) {
    recordHeader(MasonBatchExecutor.OP_REMOVE_CHILD, parentId)
    putInt(childId)
  }

  fun writeStyleBytes(nodeId: Int, styleOffset: Int, bytes: ByteArray) {
    recordHeader(MasonBatchExecutor.OP_WRITE_STYLE_BYTES, nodeId)
    putShort(styleOffset)
    putShort(bytes.size)
    cmd.write(bytes)
    val pad = ((bytes.size + 3) and 3.inv()) - bytes.size
    repeat(pad) { putByte(0) }
  }

  fun commitStyle(nodeId: Int, lowLo: Int, lowHi: Int, highLo: Int, highHi: Int) {
    recordHeader(MasonBatchExecutor.OP_COMMIT_STYLE, nodeId)
    putInt(lowLo)
    putInt(lowHi)
    putInt(highLo)
    putInt(highHi)
  }

  fun applyCssDecls(nodeId: Int, css: String) {
    val (off, len) = intern(css)
    recordHeader(MasonBatchExecutor.OP_APPLY_CSS_DECLS, nodeId)
    putInt(off)
    putInt(len)
  }

  fun setText(nodeId: Int, text: String) {
    val (off, len) = intern(text)
    recordHeader(MasonBatchExecutor.OP_SET_TEXT, nodeId)
    putInt(off)
    putInt(len)
  }

  fun setTextRaw(nodeId: Int, strOffset: Int, strLen: Int) {
    recordHeader(MasonBatchExecutor.OP_SET_TEXT, nodeId)
    putInt(strOffset)
    putInt(strLen)
  }

  fun setImageSrc(nodeId: Int, src: String) {
    val (off, len) = intern(src)
    recordHeader(MasonBatchExecutor.OP_SET_IMAGE_SRC, nodeId)
    putInt(off)
    putInt(len)
  }

  fun setScrollOptions(nodeId: Int, flags: Int, x: Float, y: Float, applyScrollTo: Boolean) {
    recordHeader(
      MasonBatchExecutor.OP_SET_SCROLL_OPTIONS,
      nodeId,
      extra = if (applyScrollTo) MasonBatchExecutor.SCROLL_EXTRA_APPLY_SCROLL_TO else 0
    )
    putInt(flags)
    putFloat(x)
    putFloat(y)
  }

  fun setInputProp(nodeId: Int, propId: Int, intVal: Int = 0, strVal: String? = null) {
    val (off, len) = if (strVal != null) intern(strVal) else (0 to 0)
    recordHeader(MasonBatchExecutor.OP_SET_INPUT_PROP, nodeId)
    putShort(propId)
    putShort(intVal)
    putInt(off)
    putInt(len)
  }

  fun setEventMask(nodeId: Int, mask: Int) {
    recordHeader(MasonBatchExecutor.OP_SET_EVENT_MASK, nodeId)
    putInt(mask)
  }

  fun layoutRoot(nodeId: Int, availWidth: Float, availHeight: Float, dpiScale: Float = 1f) {
    recordHeader(MasonBatchExecutor.OP_LAYOUT_ROOT, nodeId)
    putFloat(availWidth)
    putFloat(availHeight)
    putFloat(dpiScale)
  }

  fun setPseudoState(nodeId: Int, mask: Int) {
    recordHeader(MasonBatchExecutor.OP_SET_PSEUDO_STATE, nodeId)
    putShort(mask)
    putShort(0)
  }

  fun setAria(nodeId: Int, propId: Int, value: String) {
    val (off, len) = intern(value)
    recordHeader(MasonBatchExecutor.OP_SET_ARIA, nodeId)
    putShort(propId)
    putShort(0)
    putInt(off)
    putInt(len)
  }

  fun appendRawByte(b: Int) = putByte(b)

  fun build(direct: Boolean = false): Pair<ByteBuffer, ByteBuffer> {
    val cb = cmd.toByteArray()
    val sb = str.toByteArray()
    val cmdBuf = if (direct) {
      ByteBuffer.allocateDirect(cb.size).order(ByteOrder.LITTLE_ENDIAN).put(cb).apply { flip() }
    } else {
      ByteBuffer.wrap(cb).order(ByteOrder.LITTLE_ENDIAN)
    }
    val strBuf = if (direct) {
      ByteBuffer.allocateDirect(sb.size).order(ByteOrder.LITTLE_ENDIAN).put(sb).apply { flip() }
    } else {
      ByteBuffer.wrap(sb)
    }
    return cmdBuf to strBuf
  }

  fun executeOn(executor: MasonBatchExecutor, ctx: Context, mason: Mason): Int {
    val (cmdBuf, strBuf) = build(direct = false)
    val strArg = if (strBuf.limit() == 0) null else strBuf
    return executor.execute(ctx, mason, cmdBuf, cmdBuf.limit(), strArg, strBuf.limit())
  }
}
