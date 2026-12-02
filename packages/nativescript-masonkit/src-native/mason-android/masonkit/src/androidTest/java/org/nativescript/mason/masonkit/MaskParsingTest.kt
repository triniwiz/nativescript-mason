package org.nativescript.mason.masonkit

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** `mask-*` longhands parsed by mason-core and decoded into [MaskLayer]s. */
@RunWith(AndroidJUnit4::class)
class MaskParsingTest {

  // Bootstrap writes some icons unencoded, quotes, commas and all.
  private val rawChevron =
    "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><path d='M12 16c-.3 0-.5-.1-.7-.3l-6-6c-.4-.4-.4-1 0-1.4s1-.4 1.4 0l5.3 5.3 5.3-5.3c.4-.4 1-.4 1.4 0s.4 1 0 1.4l-6 6c-.2.2-.4.3-.7.3'/></svg>"

  // Bootstrap 5.3's `.btn-close` icon, percent-encoded as it ships.
  private val btnClose =
    "%3csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16' fill='%23000'%3e%3cpath d='M.293.293a1 1 0 0 1 1.414 0L8 6.586 14.293.293a1 1 0 1 1 1.414 1.414L9.414 8l6.293 6.293a1 1 0 0 1-1.414 1.414L8 9.414l-6.293 6.293a1 1 0 0 1-1.414-1.414L6.586 8 .293 1.707a1 1 0 0 1 0-1.414z'/%3e%3c/svg%3e"

  // MARK: layer lists

  @Test
  fun noneAndEmptyMeanNoMask() {
    assertTrue(parseMaskLayers("").isEmpty())
    assertTrue(parseMaskLayers("none").isEmpty())
    assertTrue(parseMaskLayers("none, NONE").isEmpty())
  }

  @Test
  fun noneNextToAnImageIsATransparentLayer() {
    val layers = parseMaskLayers("url(a.png), none, url(b.png)")
    assertEquals(3, layers.size)
    assertEquals("a.png", layers[0].source?.image)
    assertNull(layers[1].source)
    assertEquals("b.png", layers[2].source?.image)
  }

  @Test
  fun unsupportedImageInvalidatesTheList() {
    assertTrue(parseMaskLayers("url(a.png), element(#x)").isEmpty())
    assertTrue(parseMaskLayers("bogus").isEmpty())
  }

  @Test
  fun initialValues() {
    val layer = parseMaskLayers("url(a.png)").single()
    assertEquals(MaskClip.BORDER_BOX, layer.clip)
    assertEquals(MaskMode.MATCH_SOURCE, layer.mode)
    assertEquals(MaskComposite.ADD, layer.composite)
    val source = layer.source!!
    // Unlike background-origin, mask-origin starts at the border box.
    assertEquals(BackgroundOrigin.BORDER_BOX, source.origin)
    assertEquals(BackgroundRepeat.REPEAT, source.repeat)
    assertNull(source.size)
    assertNull(source.position)
  }

  @Test
  fun longhandListsRepeatCyclically() {
    val layers = parseMaskLayers(
      image = "url(a.png), url(b.png), url(c.png)",
      size = "contain, cover",
      repeat = "no-repeat",
      mode = "alpha, luminance",
      composite = "subtract, intersect, exclude, add",
      clip = "content-box, no-clip",
    )
    assertEquals(listOf("contain", "cover", "contain"), layers.map { it.source?.size?.keyword })
    assertTrue(layers.all { it.source?.repeat == BackgroundRepeat.NO_REPEAT })
    assertEquals(listOf(MaskMode.ALPHA, MaskMode.LUMINANCE, MaskMode.ALPHA), layers.map { it.mode })
    assertEquals(
      listOf(MaskComposite.SUBTRACT, MaskComposite.INTERSECT, MaskComposite.EXCLUDE),
      layers.map { it.composite }
    )
    assertEquals(listOf(MaskClip.CONTENT_BOX, MaskClip.NO_CLIP, MaskClip.CONTENT_BOX), layers.map { it.clip })
  }

  @Test
  fun positionKeywordsAndPercentages() {
    val layers = parseMaskLayers("url(a.png), url(b.png)", position = "center, right 25%")
    val center = layers[0].source!!.position!!
    assertEquals(0.5f, center.x.fraction, 0f)
    assertEquals(0.5f, center.y.fraction, 0f)
    val other = layers[1].source!!.position!!
    assertEquals(1f, other.x.fraction, 0f)
    assertEquals(0.25f, other.y.fraction, 0f)
  }

  @Test
  fun keywordFallbacks() {
    fun clip(v: String) = parseMaskLayers("url(a.png)", clip = v).single().clip
    fun origin(v: String) = parseMaskLayers("url(a.png)", origin = v).single().source!!.origin
    for (box in listOf("fill-box", "stroke-box", "view-box", "margin-box")) assertEquals(MaskClip.BORDER_BOX, clip(box))
    assertEquals(MaskClip.PADDING_BOX, clip(" Padding-Box "))
    assertEquals(MaskClip.NO_CLIP, clip("no-clip"))
    assertEquals(BackgroundOrigin.BORDER_BOX, origin("view-box"))
    assertEquals(BackgroundOrigin.CONTENT_BOX, origin("content-box"))
    assertEquals(BackgroundOrigin.BORDER_BOX, origin("no-clip"))
    assertEquals(MaskMode.LUMINANCE, parseMaskLayers("url(a.png)", mode = "luminance").single().mode)
    assertEquals(MaskMode.MATCH_SOURCE, parseMaskLayers("url(a.png)", mode = "lum").single().mode)
    assertEquals(MaskComposite.EXCLUDE, parseMaskLayers("url(a.png)", composite = "exclude").single().composite)
    assertEquals(MaskComposite.ADD, parseMaskLayers("url(a.png)", composite = "xor").single().composite)
  }

  @Test
  fun invalidKeywordsKeepTheInitialValue() {
    val layer = parseMaskLayers("url(a.png)", clip = "nope", mode = "nope", composite = "nope", repeat = "nope").single()
    assertEquals(MaskClip.BORDER_BOX, layer.clip)
    assertEquals(MaskMode.MATCH_SOURCE, layer.mode)
    assertEquals(MaskComposite.ADD, layer.composite)
    assertEquals(BackgroundRepeat.REPEAT, layer.source?.repeat)
  }

  @Test
  fun repeatKeywords() {
    fun repeat(v: String) = parseMaskLayers("url(a.png)", repeat = v).single().source!!.repeat
    assertEquals(BackgroundRepeat.REPEAT, repeat("repeat"))
    assertEquals(BackgroundRepeat.NO_REPEAT, repeat("no-repeat"))
    assertEquals(BackgroundRepeat.REPEAT_X, repeat("repeat-x"))
    assertEquals(BackgroundRepeat.REPEAT_Y, repeat("repeat-y"))
    assertEquals(BackgroundRepeat.REPEAT_X, repeat("repeat no-repeat"))
    assertEquals(BackgroundRepeat(RepeatStyle.NO_REPEAT, RepeatStyle.ROUND), repeat("no-repeat round"))
    assertEquals(BackgroundRepeat(RepeatStyle.SPACE, RepeatStyle.SPACE), repeat("space"))
    assertEquals(BackgroundRepeat(RepeatStyle.ROUND, RepeatStyle.SPACE), repeat("round space"))
    assertEquals(BackgroundRepeat.REPEAT, repeat("repeat-x repeat"))
  }

  // MARK: URLs

  @Test
  fun quotedCommasAndParenthesesStayInTheUrl() {
    val layers = parseMaskLayers("url(\"data:image/svg+xml,<svg a='1,2)'/>\"), linear-gradient(rgba(0, 0, 0, 1), red)")
    assertEquals(2, layers.size)
    assertEquals("data:image/svg+xml,<svg a='1,2)'/>", layers[0].source?.image)
    assertNotNull(layers[1].source?.gradient)
  }

  private fun extractCssUrl(token: String): String? = parseImageSource(token)?.image

  @Test
  fun urlForms() {
    assertEquals("a.png", extractCssUrl("url(a.png)"))
    assertEquals("a.png", extractCssUrl("url( a.png )"))
    assertEquals("a b.png", extractCssUrl("url('a b.png')"))
    assertEquals("say \"hi\"", extractCssUrl("url(\"say \\\"hi\\\"\")"))
    assertEquals("<svg>", extractCssUrl("url(\"\\3c svg>\")"))
    assertEquals("x)y", extractCssUrl("URL(\"x)y\")"))
    // End of input closes an open string and function, as in CSS syntax.
    assertEquals("open", extractCssUrl("url(\"open"))
    assertNull(extractCssUrl("image(a.png)"))
  }

  @Test
  fun rawSvgDataUrl() {
    val layer = parseMaskLayers("url(\"data:image/svg+xml,$rawChevron\")").single()
    val url = layer.source!!.image!!
    assertEquals("data:image/svg+xml,$rawChevron", url)
    val doc = decodeSvgDataUrl(url)
    assertNotNull(doc)
    assertEquals(24f, doc!!.viewBox!![2], 0f)
    assertEquals(1, doc.shapes.size)
    assertFalse(doc.shapes[0].commands.isEmpty())
  }

  @Test
  fun rawSvgDataUrlWithPercentAndHash() {
    // Unencoded text may carry a bare `%` or `#`: neither is an escape.
    val svg = "<svg xmlns='http://www.w3.org/2000/svg' id='a100%' viewBox='0 0 10 10'><rect width='10' height='10' fill='#000'/></svg>"
    val doc = decodeSvgDataUrl(extractCssUrl("url(\"data:image/svg+xml;charset=utf-8,$svg\")")!!)
    assertNotNull(doc)
    assertEquals(1, doc!!.shapes.size)
  }

  @Test
  fun percentEncodedSvgDataUrl() {
    val layers = parseMaskLayers(
      "url(\"data:image/svg+xml,$btnClose\")",
      position = "center", size = "contain", repeat = "no-repeat"
    )
    val source = layers.single().source!!
    assertEquals("contain", source.size?.keyword)
    assertEquals(BackgroundRepeat.NO_REPEAT, source.repeat)
    val doc = decodeSvgDataUrl(source.image!!)
    assertNotNull(doc)
    assertEquals(16f, doc!!.viewBox!![2], 0f)
    assertEquals(1, doc.shapes.size)
  }
}
