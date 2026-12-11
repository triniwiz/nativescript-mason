package org.nativescript.mason.masonkit

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith

/** `<details>` hides all but its summary while closed. */
@RunWith(AndroidJUnit4::class)
class DetailsInstrumentedTest {

  @Test
  fun aClosedDetailsLaysOutOnlyItsSummary() {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    val mason = Mason()

    InstrumentationRegistry.getInstrumentation().runOnMainSync {
      val details = mason.createView(context)
      val summary = mason.createView(context)
      summary.style.size = Size(Dimension.Points(50f), Dimension.Points(20f))
      val body = mason.createView(context)
      body.style.size = Size(Dimension.Points(50f), Dimension.Points(30f))
      details.addView(summary)
      details.addView(body)

      Details.setRole(summary, Details.SUMMARY)
      Details.setRole(details, Details.DETAILS)
      details.computeAndLayout(400f, -2f)
      val closed = details.node.computedHeight
      assertTrue("a closed details keeps its summary", closed > 0f)

      Details.setOpen(details, true)
      details.computeAndLayout(400f, -2f)
      // The summary is 20 tall and the body 30.
      assertEquals(closed * 50f / 20f, details.node.computedHeight, 1f)
    }
  }
}
