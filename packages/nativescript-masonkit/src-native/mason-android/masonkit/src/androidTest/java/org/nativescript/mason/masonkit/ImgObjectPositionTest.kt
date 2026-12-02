package org.nativescript.mason.masonkit

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Matrix
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.mason.masonkit.enums.ObjectFit

/** object-position places the image: lengths from the start, percentages of the free space. */
@RunWith(AndroidJUnit4::class)
class ImgObjectPositionTest {
  private val context = InstrumentationRegistry.getInstrumentation().targetContext

  private fun translation(fit: ObjectFit, position: String?): Pair<Float, Float> {
    val img = Img(context)
    img.setImageBitmap(Bitmap.createBitmap(10, 10, Bitmap.Config.ARGB_8888))
    img.objectFit = fit
    position?.let { img.style.applyStyle(StyleWrite.Property.OBJECT_POSITION, it) }
    img.layout(0, 0, 100, 50)
    img.draw(Canvas(Bitmap.createBitmap(100, 50, Bitmap.Config.ARGB_8888)))
    val v = FloatArray(9)
    img.imageMatrix.getValues(v)
    return v[Matrix.MTRANS_X] to v[Matrix.MTRANS_Y]
  }

  @Test
  fun noneIsCentredByDefault() {
    assertEquals(45f to 20f, translation(ObjectFit.None, null))
  }

  @Test
  fun lengthsAndPercentages() {
    val scale = Mason.shared.scale
    assertEquals(90f to 4f * scale, translation(ObjectFit.None, "right 4px"))
    assertEquals(0f to 10f, translation(ObjectFit.None, "left 25%"))
    // contain scales the image to 50x50, leaving 50px of free width.
    assertEquals(2f * scale to 0f, translation(ObjectFit.Contain, "2px top"))
  }
}
