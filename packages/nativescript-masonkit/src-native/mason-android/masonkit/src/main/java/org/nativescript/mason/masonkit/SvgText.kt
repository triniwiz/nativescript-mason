package org.nativescript.mason.masonkit

import android.graphics.Paint
import android.graphics.Path
import android.graphics.PathIterator
import android.graphics.Rect
import android.graphics.Typeface
import android.os.Build
import androidx.annotation.RequiresApi

/*
 * Glyph outlines for SVG `<text>` (SvgParser.kt lays the runs out). Keep in step with SvgText.swift.
 */

/** The font a run of SVG text asks for. */
data class SvgFont(val families: List<String>, val size: Float, val weight: Int, val italic: Boolean)

/** One shaped run: outlines with the pen at (0, 0) on the alphabetic baseline, y down. */
class SvgTextRun(
  val commands: List<SvgPathCommand>,
  val advance: Float,
  val ascent: Float,
  /** Positive, below the baseline. */
  val descent: Float,
  val xHeight: Float,
)

fun interface SvgTextShaping {
  fun shape(text: String, font: SvgFont, letterSpacing: Float, wordSpacing: Float): SvgTextRun
}

/** [svgTextShaper] for mason-core's SVG parser, which calls it while laying out `<text>`. */
internal object SvgCoreShaper {
  /** Returns advance, ascent, descent and x-height, then the outline as css::path tags and coordinates. */
  @JvmStatic
  fun shape(text: String, families: String, size: Float, weight: Int, italic: Boolean, letterSpacing: Float, wordSpacing: Float): FloatArray {
    val font = SvgFont(families.split('\u001F'), size, weight, italic)
    val shaper = svgTextShaper
    if (shaper === AndroidSvgShaper) return shaper.shapePacked(text, font, letterSpacing, wordSpacing)
    val run = shaper.shape(text, font, letterSpacing, wordSpacing)
    var count = 4
    for (c in run.commands) count += when (c) {
      is SvgPathCommand.MoveTo, is SvgPathCommand.LineTo -> 3
      is SvgPathCommand.CubicTo -> 7
      is SvgPathCommand.QuadTo -> 5
      SvgPathCommand.Close -> 1
    }
    val out = FloatArray(count)
    out[0] = run.advance
    out[1] = run.ascent
    out[2] = run.descent
    out[3] = run.xHeight
    var at = 4
    for (c in run.commands) when (c) {
      is SvgPathCommand.MoveTo -> { out[at] = 0f; out[at + 1] = c.x; out[at + 2] = c.y; at += 3 }
      is SvgPathCommand.LineTo -> { out[at] = 1f; out[at + 1] = c.x; out[at + 2] = c.y; at += 3 }
      is SvgPathCommand.CubicTo -> {
        out[at] = 2f; out[at + 1] = c.x1; out[at + 2] = c.y1; out[at + 3] = c.x2; out[at + 4] = c.y2; out[at + 5] = c.x; out[at + 6] = c.y
        at += 7
      }
      is SvgPathCommand.QuadTo -> { out[at] = 3f; out[at + 1] = c.x1; out[at + 2] = c.y1; out[at + 3] = c.x; out[at + 4] = c.y; at += 5 }
      SvgPathCommand.Close -> { out[at] = 4f; at += 1 }
    }
    return out
  }
}

/** Swapped in tests for a font-independent shaper. */
internal var svgTextShaper: SvgTextShaping = AndroidSvgShaper

/** Outlines are taken at this size and scaled, so tiny viewBox units keep their shape. */
private const val SHAPE_SIZE = 100f
/** Largest distance, in [SHAPE_SIZE] units, between a curve and its polyline below API 34. */
private const val APPROXIMATE_ERROR = 0.1f
private val EMPTY_RUN = SvgTextRun(emptyList(), 0f, 0f, 0f, 0f)
private val EMPTY_PACKED = FloatArray(4)
private val SANS_FAMILIES = setOf("sans-serif", "system-ui", "-apple-system", "ui-sans-serif", "ui-rounded")
private val SERIF_FAMILIES = setOf("serif", "ui-serif")
private val MONO_FAMILIES = setOf("monospace", "ui-monospace")
private val FALLBACK_FAMILY = listOf("serif")

internal object AndroidSvgShaper : SvgTextShaping {
  private val typefaces = HashMap<SvgFont, Typeface>()
  private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
  private val xBounds = Rect()

  private fun family(name: String): Typeface? = when (val lower = name.lowercase()) {
    in SANS_FAMILIES -> Typeface.SANS_SERIF
    in SERIF_FAMILIES -> Typeface.SERIF
    in MONO_FAMILIES -> Typeface.MONOSPACE
    "cursive" -> Typeface.create("cursive", Typeface.NORMAL)
    "fantasy" -> Typeface.create("casual", Typeface.NORMAL)
    else -> AppFonts.typeface(name) ?: Typeface.create(lower, Typeface.NORMAL).takeIf { it != Typeface.DEFAULT }
  }

  private fun typeface(font: SvgFont): Typeface {
    val key = font.copy(size = SHAPE_SIZE)
    typefaces[key]?.let { return it }
    val base = (font.families + FALLBACK_FAMILY).firstNotNullOfOrNull { family(it) } ?: Typeface.SERIF
    // Missing bold or italic faces are synthesized, as browsers do.
    val styled = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
      Typeface.create(base, font.weight.coerceIn(1, 1000), font.italic)
    } else {
      val style = (if (font.weight >= 600) Typeface.BOLD else 0) or (if (font.italic) Typeface.ITALIC else 0)
      Typeface.create(base, style)
    }
    typefaces[key] = styled
    return styled
  }

  // Sets the paint up for `font` at SHAPE_SIZE and returns the run's outline at that size.
  private fun outline(text: String, font: SvgFont, letterSpacing: Float, wordSpacing: Float): Path {
    val k = font.size / SHAPE_SIZE
    paint.reset()
    paint.isAntiAlias = true
    paint.typeface = typeface(font)
    paint.textSize = SHAPE_SIZE
    paint.letterSpacing = letterSpacing / font.size
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) paint.wordSpacing = wordSpacing / k
    val path = Path()
    paint.getTextPath(text, 0, text.length, 0f, 0f, path)
    return path
  }

  override fun shape(text: String, font: SvgFont, letterSpacing: Float, wordSpacing: Float): SvgTextRun {
    if (font.size <= 0f || text.isEmpty()) return EMPTY_RUN
    return try {
      synchronized(this) {
        val k = font.size / SHAPE_SIZE
        val commands = pathCommands(outline(text, font, letterSpacing, wordSpacing), k)
        val metrics = paint.fontMetrics
        paint.getTextBounds("x", 0, 1, xBounds)
        SvgTextRun(commands, paint.measureText(text) * k, -metrics.ascent * k, metrics.descent * k, -xBounds.top * k)
      }
    } catch (_: Throwable) {
      EMPTY_RUN
    }
  }

  /** [shape] packed for mason-core: advance, ascent, descent and x-height, then css::path floats. */
  fun shapePacked(text: String, font: SvgFont, letterSpacing: Float, wordSpacing: Float): FloatArray {
    if (font.size <= 0f || text.isEmpty()) return EMPTY_PACKED
    return try {
      synchronized(this) {
        val k = font.size / SHAPE_SIZE
        val path = outline(text, font, letterSpacing, wordSpacing)
        val out = PackedFloats()
        repeat(4) { out.add(0f) }
        when {
          Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE -> iteratePacked(path, k, out)
          Build.VERSION.SDK_INT >= Build.VERSION_CODES.O -> approximatePacked(path, k, out)
        }
        val metrics = paint.fontMetrics
        paint.getTextBounds("x", 0, 1, xBounds)
        out.values[0] = paint.measureText(text) * k
        out.values[1] = -metrics.ascent * k
        out.values[2] = metrics.descent * k
        out.values[3] = -xBounds.top * k
        out.values.copyOf(out.size)
      }
    } catch (_: Throwable) {
      EMPTY_PACKED
    }
  }

  @RequiresApi(Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
  private fun iteratePacked(path: Path, k: Float, out: PackedFloats) {
    val it = path.pathIterator
    val p = FloatArray(8)
    while (it.hasNext()) {
      when (it.next(p, 0)) {
        PathIterator.VERB_MOVE -> out.add(0f, p[0] * k, p[1] * k)
        PathIterator.VERB_LINE -> out.add(1f, p[2] * k, p[3] * k)
        // Glyphs have no conics; treat one as its control polygon's quadratic.
        PathIterator.VERB_QUAD, PathIterator.VERB_CONIC -> out.add(3f, p[2] * k, p[3] * k, p[4] * k, p[5] * k)
        PathIterator.VERB_CUBIC -> out.add(2f, p[2] * k, p[3] * k, p[4] * k, p[5] * k, p[6] * k, p[7] * k)
        PathIterator.VERB_CLOSE -> out.add(4f)
      }
    }
  }

  private fun approximatePacked(path: Path, k: Float, out: PackedFloats) {
    val pts = path.approximate(APPROXIMATE_ERROR)
    var last = Float.NaN
    var started = false
    var i = 0
    while (i + 2 < pts.size) {
      val fraction = pts[i]
      val x = pts[i + 1] * k
      val y = pts[i + 2] * k
      if (!started || fraction == last) {
        if (started) out.add(4f)
        out.add(0f, x, y)
        started = true
      } else {
        out.add(1f, x, y)
      }
      last = fraction
      i += 3
    }
    if (started) out.add(4f)
  }

  private fun pathCommands(path: Path, k: Float): List<SvgPathCommand> = when {
    Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE -> iterate(path, k)
    Build.VERSION.SDK_INT >= Build.VERSION_CODES.O -> approximate(path, k)
    else -> emptyList()
  }

  @RequiresApi(Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
  private fun iterate(path: Path, k: Float): List<SvgPathCommand> {
    val out = ArrayList<SvgPathCommand>()
    val it = path.pathIterator
    val p = FloatArray(8)
    while (it.hasNext()) {
      when (it.next(p, 0)) {
        PathIterator.VERB_MOVE -> out.add(SvgPathCommand.MoveTo(p[0] * k, p[1] * k))
        PathIterator.VERB_LINE -> out.add(SvgPathCommand.LineTo(p[2] * k, p[3] * k))
        // Glyphs have no conics; treat one as its control polygon's quadratic.
        PathIterator.VERB_QUAD, PathIterator.VERB_CONIC -> out.add(SvgPathCommand.QuadTo(p[2] * k, p[3] * k, p[4] * k, p[5] * k))
        PathIterator.VERB_CUBIC -> out.add(SvgPathCommand.CubicTo(p[2] * k, p[3] * k, p[4] * k, p[5] * k, p[6] * k, p[7] * k))
        PathIterator.VERB_CLOSE -> out.add(SvgPathCommand.Close)
        PathIterator.VERB_DONE -> break
      }
    }
    return out
  }

  /** Each contour as a closed polyline; a repeated fraction marks a jump to the next one. */
  @RequiresApi(Build.VERSION_CODES.O)
  private fun approximate(path: Path, k: Float): List<SvgPathCommand> {
    val out = ArrayList<SvgPathCommand>()
    val pts = path.approximate(APPROXIMATE_ERROR)
    var last = Float.NaN
    var i = 0
    while (i + 2 < pts.size) {
      val fraction = pts[i]
      val x = pts[i + 1] * k
      val y = pts[i + 2] * k
      if (out.isEmpty() || fraction == last) {
        if (out.isNotEmpty()) out.add(SvgPathCommand.Close)
        out.add(SvgPathCommand.MoveTo(x, y))
      } else {
        out.add(SvgPathCommand.LineTo(x, y))
      }
      last = fraction
      i += 3
    }
    if (out.isNotEmpty()) out.add(SvgPathCommand.Close)
    return out
  }
}

/** A growable float array, for outlines written without per-command objects. */
private class PackedFloats {
  var values = FloatArray(256)
  var size = 0

  private fun ensure(extra: Int) {
    if (size + extra > values.size) values = values.copyOf(maxOf(values.size * 2, size + extra))
  }

  fun add(a: Float) {
    ensure(1)
    values[size++] = a
  }

  fun add(a: Float, b: Float, c: Float) {
    ensure(3)
    values[size] = a; values[size + 1] = b; values[size + 2] = c
    size += 3
  }

  fun add(a: Float, b: Float, c: Float, d: Float, e: Float) {
    ensure(5)
    values[size] = a; values[size + 1] = b; values[size + 2] = c; values[size + 3] = d; values[size + 4] = e
    size += 5
  }

  fun add(a: Float, b: Float, c: Float, d: Float, e: Float, f: Float, g: Float) {
    ensure(7)
    values[size] = a; values[size + 1] = b; values[size + 2] = c; values[size + 3] = d
    values[size + 4] = e; values[size + 5] = f; values[size + 6] = g
    size += 7
  }
}
