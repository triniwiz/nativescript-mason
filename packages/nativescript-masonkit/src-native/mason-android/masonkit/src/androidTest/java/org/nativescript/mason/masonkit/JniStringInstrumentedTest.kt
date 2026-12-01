package org.nativescript.mason.masonkit

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class JniStringInstrumentedTest {
  private val context = InstrumentationRegistry.getInstrumentation().targetContext

  @Test
  fun gridStringsRoundTripThroughNative() {
    val style = View(context, Mason().apply { setDeviceScale(1f) }).style
    style.gridTemplateColumns = "[a] 100px repeat(2, 1fr)"
    style.gridArea = "1 / 2 / 3 / 4"
    style.updateNativeStyle()
    val columns = style.gridTemplateColumns
    assertTrue(columns, columns.contains("100px") && columns.contains("1fr"))
    assertEquals("1 / 2 / 3 / 4", style.gridArea)
  }

  @Test
  fun nonBmpTextIsConverted() {
    val style = View(context, Mason().apply { setDeviceScale(1f) }).style
    style.gridTemplateColumns = "[x\uD83D\uDE00] 100px"
    style.updateNativeStyle()
    assertTrue(style.gridTemplateColumns, style.gridTemplateColumns.contains("x\uD83D\uDE00"))
  }

  @Test
  fun uaDefaultsForATag() {
    assertTrue(Mason.nativeUaDefaultForTag("h1").isNotEmpty())
  }
}
