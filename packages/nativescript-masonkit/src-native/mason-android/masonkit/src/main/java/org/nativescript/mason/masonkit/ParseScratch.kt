package org.nativescript.mason.masonkit

import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.charset.StandardCharsets

/**
 * One reusable direct buffer per thread that mason-core parse calls write their result into:
 * no Java array or copy per call. A result must be decoded before the next parse on that thread.
 */
internal object ParseScratch {
  @PublishedApi
  internal const val INITIAL = 4096

  @PublishedApi
  internal val local = ThreadLocal<ByteBuffer>()

  @PublishedApi
  internal fun allocate(size: Int): ByteBuffer =
    ByteBuffer.allocateDirect(size).order(ByteOrder.LITTLE_ENDIAN).also { local.set(it) }

  /**
   * Runs [call], which returns the result length (more than the buffer holds means it didn't fit)
   * or -1, and returns the buffer limited to the result, or null.
   */
  inline fun parse(call: (ByteBuffer) -> Int): ByteBuffer? {
    var buffer = local.get() ?: allocate(INITIAL)
    var length = call(buffer)
    if (length > buffer.capacity()) {
      buffer = allocate(Integer.highestOneBit(length) shl 1)
      length = call(buffer)
    }
    if (length < 0) return null
    buffer.clear()
    buffer.limit(length)
    return buffer
  }
}

/** UTF-8 text at [at] for [length] bytes. */
internal fun ByteBuffer.utf8(at: Int, length: Int): String {
  if (length <= 0) return ""
  // String(ByteArray) has a fast UTF-8 path; Charset.decode allocates a decoder and a CharBuffer.
  val bytes = ByteArray(length)
  for (i in 0 until length) bytes[i] = get(at + i)
  return String(bytes, StandardCharsets.UTF_8)
}
