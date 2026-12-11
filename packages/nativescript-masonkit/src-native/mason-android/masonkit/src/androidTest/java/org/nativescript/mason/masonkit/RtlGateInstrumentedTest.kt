package org.nativescript.mason.masonkit

import android.text.TextDirectionHeuristics
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertFalse
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The text preparation skips `TextDirectionHeuristics.ANYRTL_LTR` unless some character passes
 * [mayBeStrongRtl]. That's only sound if the platform heuristic never reports RTL for text made of
 * characters the gate lets through, so check every BMP character against this device's ICU data.
 */
@RunWith(AndroidJUnit4::class)
class RtlGateInstrumentedTest {
  @Test
  fun gateNeverHidesTextThePlatformCallsRtl() {
    val heuristic = TextDirectionHeuristics.ANYRTL_LTR
    val one = CharArray(1)
    for (code in 0..0xFFFF) {
      val c = code.toChar()
      if (c.mayBeStrongRtl()) continue
      one[0] = c
      assertFalse("U+%04X is RTL to the platform but skipped by the gate".format(code), heuristic.isRtl(one, 0, 1))
    }
  }

  @Test
  fun gateKeepsLatinTextWithAnEmDashOffThePlatformScan() {
    val text = "Benchmark Row #0 — NativeScript"
    assertFalse(text.any { it.mayBeStrongRtl() })
    assertFalse(TextDirectionHeuristics.ANYRTL_LTR.isRtl(text, 0, text.length))
  }
}
