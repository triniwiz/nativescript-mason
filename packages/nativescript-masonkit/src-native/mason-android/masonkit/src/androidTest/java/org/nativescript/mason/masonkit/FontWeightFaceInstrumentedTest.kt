package org.nativescript.mason.masonkit

import android.graphics.Paint
import android.graphics.Typeface
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.After
import org.junit.Assert
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.nativescript.fontmanager.FontStyle
import org.nativescript.fontmanager.FontWeight
import org.nativescript.mason.masonkit.enums.TextType

/**
 * A family shipped as one file per weight: the text draws with the file for its weight and style.
 * Each test face gives "a" its own advance (tools/scripts/test-fonts/make-weight-fonts.py), which
 * tells the files apart.
 */
@RunWith(AndroidJUnit4::class)
class FontWeightFaceInstrumentedTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val context = instrumentation.targetContext
  private val family = "Mason Weight Test"
  private lateinit var dir: File

  @Before
  fun setUp() {
    dir = File(context.cacheDir, "weight-fonts").apply { mkdirs() }
    val assets = instrumentation.context.assets
    for (name in assets.list("weight-fonts").orEmpty()) {
      assets.open("weight-fonts/$name").use { input -> File(dir, name).outputStream().use { input.copyTo(it) } }
    }
    AppFonts.fontsDirectory = dir.absolutePath
  }

  @After
  fun tearDown() {
    AppFonts.fontsDirectory = null
    dir.deleteRecursively()
  }

  // "a" advance in font units per 1000: 400 + weight / 2, plus 25 for the italic face.
  private fun advance(weight: Int, italic: Boolean = false) = 400 + weight / 2 + if (italic) 25 else 0

  private fun advanceOf(typeface: Typeface?): Int {
    val paint = Paint().apply { this.typeface = typeface; textSize = 1000f }
    return Math.round(paint.measureText("a"))
  }

  // FontFace loads off the main thread.
  private fun loadedAdvance(style: Style): Int {
    val face = style.resolvedFontFace
    val deadline = System.currentTimeMillis() + 5000
    while (face.font == null && System.currentTimeMillis() < deadline) Thread.sleep(20)
    Assert.assertNotNull("the face loaded", face.font)
    return advanceOf(face.font)
  }

  private fun span(): TextView = Mason().createTextView(context, TextType.Span).apply { append("a") }

  @Test
  fun eachWeightDrawsItsOwnFile() {
    for (weight in listOf(400, 500, 600, 700, 800, 900)) {
      val text = span()
      text.style.fontFamily = family
      text.style.fontWeight = FontWeight.from(weight)
      Assert.assertEquals("font-weight $weight", advance(weight), loadedAdvance(text.style))
    }
  }

  @Test
  fun weightSetBeforeTheFamilyStillPicksItsFile() {
    val text = span()
    text.style.fontWeight = FontWeight.from(700)
    text.style.fontFamily = family
    Assert.assertEquals(advance(700), loadedAdvance(text.style))
  }

  @Test
  fun changingTheWeightSwitchesFile() {
    val text = span()
    text.style.fontFamily = family
    Assert.assertEquals(advance(400), loadedAdvance(text.style))
    text.style.fontWeight = FontWeight.from(900)
    Assert.assertEquals(advance(900), loadedAdvance(text.style))
  }

  @Test
  fun italicDrawsTheItalicFile() {
    val text = span()
    text.style.fontFamily = family
    text.style.fontStyle = FontStyle.Italic
    Assert.assertEquals(advance(400, italic = true), loadedAdvance(text.style))
  }

  @Test
  fun theFallbackTypefaceIsTheWeightsFile() {
    for (weight in listOf(400, 600, 900)) {
      Assert.assertEquals("font-weight $weight", advance(weight), advanceOf(AppFonts.typeface(family, weight, false, null)))
    }
  }

  @Test
  fun aControlDoesNotInheritTheFont() {
    val mason = Mason()
    val heading = TextView(context, mason, TextType.H1)
    heading.style.fontWeight = FontWeight.Bold
    heading.style.fontStyle = FontStyle.Italic
    val button = Button(context, mason)
    val plain = TextView(context, mason, TextType.Span)
    plain.style.fontWeight = FontWeight.Normal
    val bold = TextView(context, mason, TextType.Span)
    listOf(button, plain, bold).forEach { heading.node.appendChild(it.node) }
    Assert.assertEquals(FontWeight.Normal, button.style.resolvedFontWeight)
    Assert.assertEquals(FontStyle.Normal, button.style.resolvedFontStyle)
    Assert.assertEquals(FontWeight.Normal, plain.style.resolvedFontWeight)
    Assert.assertEquals(FontWeight.Bold, bold.style.resolvedFontWeight)
  }
}
