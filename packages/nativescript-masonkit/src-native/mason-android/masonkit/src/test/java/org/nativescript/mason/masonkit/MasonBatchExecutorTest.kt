package org.nativescript.mason.masonkit

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.ByteOrder

class MasonBatchExecutorTest {

  private class RecordingSink : MasonBatchExecutor.BatchSink {
    val log = ArrayList<String>()
    var lastStyleBytes: ByteArray = ByteArray(0)

    override fun onCreateNode(nodeId: Int, kind: Int, subkind: Int, nodeFlags: Int) {
      log.add("create:$nodeId:$kind:$subkind:$nodeFlags")
    }
    override fun onDestroyNode(nodeId: Int) {
      log.add("destroy:$nodeId")
    }
    override fun onInsertChild(parentId: Int, childId: Int, index: Int) {
      log.add("insert:$parentId:$childId:$index")
    }
    override fun onRemoveChild(parentId: Int, childId: Int) {
      log.add("remove:$parentId:$childId")
    }
    override fun onWriteStyleBytes(nodeId: Int, styleOffset: Int, src: ByteBuffer, srcOffset: Int, byteLen: Int) {
      lastStyleBytes = ByteArray(byteLen) { i -> src.get(srcOffset + i) }
      log.add("styleBytes:$nodeId:$styleOffset:$byteLen")
    }
    override fun onCommitStyle(nodeId: Int, lowLo: Int, lowHi: Int, highLo: Int, highHi: Int) {
      log.add("commit:$nodeId:$lowLo:$lowHi:$highLo:$highHi")
    }
    override fun onApplyCssDecls(nodeId: Int, css: String) {
      log.add("css:$nodeId:$css")
    }
    override fun onSetText(nodeId: Int, text: String) {
      log.add("text:$nodeId:$text")
    }
    override fun onSetImageSrc(nodeId: Int, src: String) {
      log.add("img:$nodeId:$src")
    }
    override fun onSetScrollOptions(nodeId: Int, scrollFlags: Int, scrollX: Float, scrollY: Float, applyScrollTo: Boolean) {
      log.add("scroll:$nodeId:$scrollFlags:$scrollX:$scrollY:$applyScrollTo")
    }
    override fun onSetInputProp(nodeId: Int, propId: Int, intVal: Int, strVal: String) {
      log.add("input:$nodeId:$propId:$intVal:$strVal")
    }
    override fun onSetEventMask(nodeId: Int, eventMask: Int) {
      log.add("events:$nodeId:$eventMask")
    }
    override fun onLayoutRoot(nodeId: Int, availWidth: Float, availHeight: Float, dpiScale: Float) {
      log.add("layout:$nodeId:$availWidth:$availHeight:$dpiScale")
    }
    override fun onSetPseudoState(nodeId: Int, pseudoMask: Int) {
      log.add("pseudo:$nodeId:$pseudoMask")
    }
    override fun onSetAria(nodeId: Int, propId: Int, value: String) {
      log.add("aria:$nodeId:$propId:$value")
    }
  }

  @Test
  fun decodesAllFifteenOpcodesHeapAndDirect() {
    for (direct in listOf(false, true)) {
      val writer = BatchTestBuilder()
      writer.createNode(1, MasonBatchExecutor.KIND_VIEW, 0, 0)
      writer.createNode(2, MasonBatchExecutor.KIND_TEXT, 2, MasonBatchExecutor.NODE_FLAG_ANONYMOUS)
      writer.insertChild(1, 2, -1)
      writer.writeStyleBytes(1, 106, byteArrayOf(1, 2, 3, 4, 5)) // 5B -> padded to 8B
      writer.commitStyle(1, 0x11, 0x22, 0x33, 0x44)
      writer.applyCssDecls(1, "display:flex;padding:8px")
      writer.setText(2, "Hello 世界 🚀")
      writer.setImageSrc(3, "~/assets/logo.png")
      writer.setScrollOptions(4, MasonBatchExecutor.SCROLL_FLAG_Y or MasonBatchExecutor.SCROLL_FLAG_SHOW_INDICATOR, 10f, 25.5f, true)
      writer.setInputProp(5, MasonBatchExecutor.INPUT_PROP_PLACEHOLDER, 0, "Enter name")
      writer.setEventMask(1, MasonBatchExecutor.EVENT_TAP or MasonBatchExecutor.EVENT_SCROLL)
      writer.layoutRoot(1, 360f, -1f, 3f)
      writer.setPseudoState(2, PseudoState.HOVER.mask or PseudoState.FOCUS.mask)
      writer.setAria(1, MasonBatchExecutor.ARIA_LABEL, "Main card")
      writer.removeChild(1, 2)
      writer.destroyNode(2)

      val (cmdBuf, strBuf) = writer.build(direct = direct)
      val executor = MasonBatchExecutor()
      val sink = RecordingSink()
      val count = executor.decodeBatch(cmdBuf, cmdBuf.limit(), strBuf, strBuf.limit(), sink)

      assertEquals("direct=$direct", 16, count)
      assertEquals(16, sink.log.size)
      assertEquals("create:1:0:0:0", sink.log[0])
      assertEquals("create:2:1:2:1", sink.log[1])
      assertEquals("insert:1:2:-1", sink.log[2])
      assertEquals("styleBytes:1:106:5", sink.log[3])
      assertArrayEquals(byteArrayOf(1, 2, 3, 4, 5), sink.lastStyleBytes)
      assertEquals("commit:1:${0x11}:${0x22}:${0x33}:${0x44}", sink.log[4])
      assertEquals("css:1:display:flex;padding:8px", sink.log[5])
      assertEquals("text:2:Hello 世界 🚀", sink.log[6])
      assertEquals("img:3:~/assets/logo.png", sink.log[7])
      assertEquals("scroll:4:6:10.0:25.5:true", sink.log[8])
      assertEquals("input:5:2:0:Enter name", sink.log[9])
      assertEquals("events:1:${MasonBatchExecutor.EVENT_TAP or MasonBatchExecutor.EVENT_SCROLL}", sink.log[10])
      assertEquals("layout:1:360.0:-1.0:3.0", sink.log[11])
      assertEquals("pseudo:2:${PseudoState.HOVER.mask or PseudoState.FOCUS.mask}", sink.log[12])
      assertEquals("aria:1:1:Main card", sink.log[13])
      assertEquals("remove:1:2", sink.log[14])
      assertEquals("destroy:2", sink.log[15])
      // Caller buffer positions remain untouched.
      assertEquals(0, cmdBuf.position())
      assertEquals(0, strBuf.position())
    }
  }

  @Test
  fun handlesBigEndianByteBufferWithoutMutatingOrder() {
    val writer = BatchTestBuilder()
    writer.createNode(7, MasonBatchExecutor.KIND_BUTTON)
    val (leBuf, strBuf) = writer.build()
    val beBuf = leBuf.duplicate().order(ByteOrder.BIG_ENDIAN)

    val sink = RecordingSink()
    val count = MasonBatchExecutor().decodeBatch(beBuf, beBuf.limit(), strBuf, strBuf.limit(), sink)
    assertEquals(1, count)
    assertEquals("create:7:5:0:0", sink.log[0])
    assertEquals(ByteOrder.BIG_ENDIAN, beBuf.order())
  }

  @Test
  fun emptyValidBatchReturnsZero() {
    val (cmdBuf, strBuf) = BatchTestBuilder().build()
    val sink = RecordingSink()
    assertEquals(0, MasonBatchExecutor().decodeBatch(cmdBuf, cmdBuf.limit(), strBuf, strBuf.limit(), sink))
    assertTrue(sink.log.isEmpty())
  }

  @Test
  fun rejectsInvalidHeaderVersionAlignmentTruncationOpcodeAndBounds() {
    val executor = MasonBatchExecutor()
    val sink = RecordingSink()

    // Too small
    val tiny = ByteBuffer.wrap(ByteArray(4))
    assertEquals(MasonBatchExecutor.ERR_INVALID_HEADER, executor.decodeBatch(tiny, 4, null, 0, sink))

    // Bad magic
    val badMagic = BatchTestBuilder().apply { resetWithHeader(0x12345678, MasonBatchExecutor.VERSION) }.build().first
    assertEquals(MasonBatchExecutor.ERR_INVALID_HEADER, executor.decodeBatch(badMagic, badMagic.limit(), null, 0, sink))

    // Bad version
    val badVer = BatchTestBuilder().apply { resetWithHeader(MasonBatchExecutor.MAGIC, 99) }.build().first
    assertEquals(MasonBatchExecutor.ERR_UNSUPPORTED_VERSION, executor.decodeBatch(badVer, badVer.limit(), null, 0, sink))

    // Unaligned length
    val unaligned = BatchTestBuilder().apply { appendRawByte(1) }.build().first
    assertEquals(MasonBatchExecutor.ERR_UNALIGNED, executor.decodeBatch(unaligned, unaligned.limit(), null, 0, sink))

    // Truncated record payload (OP_CREATE_NODE missing 4B payload -> only 8B record header)
    val truncated = BatchTestBuilder().apply {
      recordHeader(MasonBatchExecutor.OP_CREATE_NODE, 1)
    }.build().first
    assertEquals(MasonBatchExecutor.ERR_TRUNCATED, executor.decodeBatch(truncated, truncated.limit(), null, 0, sink))

    // Unknown opcode
    val unknown = BatchTestBuilder().apply {
      recordHeader(0x7F, 1)
    }.build().first
    assertEquals(MasonBatchExecutor.ERR_UNKNOWN_OPCODE, executor.decodeBatch(unknown, unknown.limit(), null, 0, sink))

    // Out-of-bounds string slice
    val badStr = BatchTestBuilder().apply { setText(1, "hello") }.build().first
    assertEquals(MasonBatchExecutor.ERR_INVALID_STRING, executor.decodeBatch(badStr, badStr.limit(), null, 0, sink))

    // Out-of-bounds string offset even when len == 0
    val badZeroLenOffset = BatchTestBuilder().apply { setTextRaw(1, 9999, 0) }.build().first
    assertEquals(
      MasonBatchExecutor.ERR_INVALID_STRING,
      executor.decodeBatch(badZeroLenOffset, badZeroLenOffset.limit(), ByteBuffer.allocate(0), 0, sink)
    )

    // Invalid UTF-8 bytes rejected strictly
    val invalidUtf8Writer = BatchTestBuilder().apply {
      val (off, len) = internRaw(byteArrayOf(0xFF.toByte(), 0xFE.toByte(), 0x80.toByte()))
      setTextRaw(1, off, len)
    }
    val (badUtf8Cmd, badUtf8Str) = invalidUtf8Writer.build()
    assertEquals(
      MasonBatchExecutor.ERR_INVALID_STRING,
      executor.decodeBatch(badUtf8Cmd, badUtf8Cmd.limit(), badUtf8Str, badUtf8Str.limit(), sink)
    )

    // Out-of-bounds style offset (> 920B)
    val badStyle = BatchTestBuilder().apply { writeStyleBytes(1, StyleKeys.STYLE_BUFFER_SIZE - 2, byteArrayOf(1, 2, 3, 4)) }.build().first
    assertEquals(MasonBatchExecutor.ERR_STYLE_BOUNDS, executor.decodeBatch(badStyle, badStyle.limit(), null, 0, sink))

    // REF_COUNT (320..324) overlap rejected (exact, leading overlap, trailing overlap)
    for ((off, len) in listOf(StyleKeys.REF_COUNT to 4, StyleKeys.REF_COUNT - 2 to 4, StyleKeys.REF_COUNT + 2 to 4)) {
      val refWrite = BatchTestBuilder().apply { writeStyleBytes(1, off, ByteArray(len)) }.build().first
      assertEquals(
        "offset=$off len=$len must be rejected",
        MasonBatchExecutor.ERR_STYLE_BOUNDS,
        executor.decodeBatch(refWrite, refWrite.limit(), null, 0, sink)
      )
    }

    // Out-of-range nodeId (>= MAX_NODE_ID or negative)
    val hugeNode = BatchTestBuilder().apply { createNode(0x4000_0000, MasonBatchExecutor.KIND_VIEW) }.build().first
    assertEquals(MasonBatchExecutor.ERR_INVALID_NODE_ID, executor.decodeBatch(hugeNode, hugeNode.limit(), null, 0, sink))

    val negativeNode = BatchTestBuilder().apply { createNode(-1, MasonBatchExecutor.KIND_VIEW) }.build().first
    assertEquals(MasonBatchExecutor.ERR_INVALID_NODE_ID, executor.decodeBatch(negativeNode, negativeNode.limit(), null, 0, sink))

    val badChildId = BatchTestBuilder().apply { insertChild(1, MasonBatchExecutor.MAX_NODE_ID, -1) }.build().first
    assertEquals(MasonBatchExecutor.ERR_INVALID_NODE_ID, executor.decodeBatch(badChildId, badChildId.limit(), null, 0, sink))
  }

  @Test
  fun denseNodeTableAutoGrowsRejectsOverflowAndClearsCleanly() {
    val executor = MasonBatchExecutor(initialCapacity = 16)
    assertEquals(16, executor.tableCapacity())
    assertNull(executor.getView(0))
    assertNull(executor.getView(-1))
    assertNull(executor.getView(500))

    val v0 = android.view.View(null)
    val v200 = android.view.View(null)
    executor.registerForeignView(0, v0)
    executor.registerForeignView(200, v200)

    // Regression: 0x40000000 previously infinite-looped in ensureCapacity; must be rejected safely.
    executor.registerForeignView(0x4000_0000, v0)
    executor.registerForeignView(MasonBatchExecutor.MAX_NODE_ID, v0)
    assertNull(executor.getView(0x4000_0000))
    assertNull(executor.getView(MasonBatchExecutor.MAX_NODE_ID))

    assertTrue(executor.tableCapacity() > 200)
    assertTrue(executor.tableCapacity() <= MasonBatchExecutor.MAX_NODE_ID)
    assertEquals(2, executor.activeNodeCount())
    assertSame(v0, executor.getView(0))
    assertSame(v200, executor.getView(200))
    assertEquals(0, executor.currentEventMask(200))

    val rect = FloatArray(4)
    assertTrue(executor.getRect(200, rect))
    assertFalse(executor.getRect(199, rect))
    assertFalse(executor.getRect(200, FloatArray(3)))

    executor.clear()
    assertEquals(0, executor.activeNodeCount())
    assertNull(executor.getView(0))
    assertNull(executor.getView(200))
  }
}
