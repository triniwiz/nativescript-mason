package org.nativescript.mason.masonkit

import java.io.File
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test

/**
 * A family shipped as one static file per weight (resources/weight-fonts, made by
 * tools/scripts/test-fonts/make-weight-fonts.py): each weight and style resolves to its own
 * file, as several `@font-face` rules would.
 */
class AppFontsWeightTest {

  private val family = "Mason Weight Test"

  @Before
  fun setUp() {
    AppFonts.fontsDirectory = File(javaClass.classLoader!!.getResource("weight-fonts")!!.toURI()).absolutePath
  }

  @After
  fun tearDown() {
    AppFonts.fontsDirectory = null
  }

  private fun face(weight: Int, italic: Boolean = false, name: String = family) =
    AppFonts.resolve(name, weight, italic, null)?.let { File(it).nameWithoutExtension }

  @Test
  fun eachWeightResolvesToItsOwnFile() {
    assertEquals("MasonWeightTest-Regular", face(400))
    assertEquals("MasonWeightTest-Medium", face(500))
    assertEquals("MasonWeightTest-SemiBold", face(600))
    assertEquals("MasonWeightTest-Bold", face(700))
    assertEquals("MasonWeightTest-ExtraBold", face(800))
    assertEquals("MasonWeightTest-Black", face(900))
  }

  @Test
  fun missingWeightsFollowCssFontMatching() {
    // Below 400: the nearest lighter face, else the nearest heavier one.
    assertEquals("MasonWeightTest-Regular", face(100))
    assertEquals("MasonWeightTest-Regular", face(300))
    // 450: up to 500 first.
    assertEquals("MasonWeightTest-Medium", face(450))
    // Above 500: the nearest heavier face first.
    assertEquals("MasonWeightTest-ExtraBold", face(750))
  }

  @Test
  fun italicPicksTheItalicFile() {
    assertEquals("MasonWeightTest-Italic", face(400, italic = true))
    // No bold italic in the family: the italic face, which is then synthesized bold.
    assertEquals("MasonWeightTest-Italic", face(700, italic = true))
  }

  @Test
  fun familyNameIsMatchedLoosely() {
    assertEquals("MasonWeightTest-Bold", face(700, name = "'mason weight test'"))
    assertEquals("MasonWeightTest-Bold", face(700, name = "MasonWeightTest"))
  }

  @Test
  fun defaultResolveIsTheRegularFace() {
    assertEquals("MasonWeightTest-Regular", AppFonts.resolve(family)?.let { File(it).nameWithoutExtension })
  }

  @Test
  fun unknownAndGenericFamiliesDoNotResolve() {
    assertNull(face(400, name = "Not A Font"))
    assertNull(face(400, name = "sans-serif"))
  }
}
