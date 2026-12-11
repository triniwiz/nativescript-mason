package org.nativescript.mason.masonkit

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

class TextPrepareFastPathTest {
  // The Editable loop TextEngine.collapseFlowSpaces runs, on a StringBuilder.
  private fun collapseReference(text: String): String {
    val sb = StringBuilder(text)
    var i = 0
    while (i < sb.length) {
      if (sb[i] == ' ' && (i == 0 || sb[i - 1] == ' ' || sb[i - 1] == '\n')) {
        sb.deleteCharAt(i)
      } else {
        i++
      }
    }
    return sb.toString()
  }

  @Test
  fun collapseKeepsTextWithNothingToDrop() {
    val text = "Benchmark Row #12 — NativeScript"
    assertSame(text, collapseFlowSpaces(text))
    assertSame("", collapseFlowSpaces(""))
    assertSame("a\nb c", collapseFlowSpaces("a\nb c"))
  }

  @Test
  fun collapseDropsLeadingRepeatedAndPostNewlineSpaces() {
    assertEquals("a b", collapseFlowSpaces(" a  b"))
    assertEquals("a\nb", collapseFlowSpaces("a\n  b"))
    assertEquals("", collapseFlowSpaces("   "))
    assertEquals("a ", collapseFlowSpaces("a   "))
  }

  @Test
  fun collapseMatchesTheEditableLoop() {
    val alphabet = charArrayOf(' ', ' ', '\n', 'a', 'b', '\t')
    val random = Random(42)
    repeat(20_000) {
      val text = String(CharArray(random.nextInt(0, 12)) { alphabet[random.nextInt(alphabet.size)] })
      assertEquals("\"$text\"", collapseReference(text), collapseFlowSpaces(text))
    }
  }

  @Test
  fun rtlGateSkipsNonRtlText() {
    for (c in "Latin é ß Ω Ж — … “” 中文 かな 한글 ☃") {
      assertFalse("U+%04X".format(c.code), c.mayBeStrongRtl())
    }
  }

  @Test
  fun rtlGateFlagsEveryStrongRtlCharacter() {
    for (code in 0..0xFFFF) {
      val c = code.toChar()
      when (Character.getDirectionality(c)) {
        Character.DIRECTIONALITY_RIGHT_TO_LEFT, Character.DIRECTIONALITY_RIGHT_TO_LEFT_ARABIC ->
          assertTrue("U+%04X".format(code), c.mayBeStrongRtl())
      }
    }
    assertTrue('א'.mayBeStrongRtl()) // Hebrew alef
    assertTrue('ا'.mayBeStrongRtl()) // Arabic alef
    assertTrue('\u200F'.mayBeStrongRtl()) // RLM
    assertTrue('\uD802'.mayBeStrongRtl()) // high surrogate (supplementary RTL scripts)
  }
}
