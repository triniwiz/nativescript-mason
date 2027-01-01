package org.nativescript.mason.masonkit

import android.content.Context
import android.graphics.Typeface
import java.io.File
import java.io.RandomAccessFile
import java.util.concurrent.ConcurrentHashMap
import org.nativescript.fontmanager.FontFace
import org.nativescript.fontmanager.FontStyle

/**
 * Maps a CSS `font-family` to a font file shipped in the app's `fonts` folder.
 *
 * iOS gets this for free: the runtime registers every file in `app/fonts` with
 * CoreText at startup, so a custom family is findable by name. Android has no
 * system-wide registration, so a `FontFace(family)` built with no `source`
 * falls straight through fontmanager's generic-family table and never gets a
 * typeface -- text then measures and draws in the platform default instead.
 */
object AppFonts {
  private val EXTENSIONS = setOf("ttf", "otf", "ttc", "otc")

  // fontmanager resolves these itself; a same-named file must not shadow them.
  private val GENERIC_FAMILIES = setOf(
    "serif", "sans-serif", "monospace", "cursive", "fantasy", "system-ui",
    "ui-serif", "ui-sans-serif", "ui-monospace", "ui-rounded", "emoji", "math"
  )

  /**
   * Where to look. Set by the TS layer to `knownFolders.currentApp()/fonts`,
   * otherwise defaulted from the first Context we are handed.
   */
  @JvmStatic
  var fontsDirectory: String? = null
    set(value) {
      if (field == value) return
      field = value
      synchronized(this) {
        faceIndex = null
        cache.clear()
        typefaces.clear()
      }
    }

  // A font file and the weight and style it declares.
  private class Face(val path: String, val weight: Int, val italic: Boolean)

  // "family|weight|italic" -> absolute path, "" meaning known-missing
  private val cache = ConcurrentHashMap<String, String>()

  private val typefaces = ConcurrentHashMap<String, Typeface>()

  // Family names from each file's `name` table -> that family's files.
  private var faceIndex: Map<String, List<Face>>? = null

  private fun normalize(value: String) = value.trim().trim('"', '\'').lowercase()

  private fun squash(value: String) = normalize(value).filter { it.isLetterOrDigit() }

  /** Absolute path of an app-bundled font file for [family], or null. */
  @JvmStatic
  @JvmOverloads
  fun resolve(family: String, context: Context? = null): String? = resolve(family, 400, false, context)

  /**
   * The app-bundled file for [family] closest to [weight] and [italic].
   *
   * A family can ship one file per weight (Inter-Regular.ttf, Inter-Bold.ttf, ...).
   * Like several `@font-face` rules, the files are matched the CSS way: style first,
   * then weight.
   */
  @JvmStatic
  fun resolve(family: String, weight: Int, italic: Boolean, context: Context?): String? {
    if (family.contains(',')) {
      for (part in family.split(',')) {
        val hit = resolve(part, weight, italic, context)
        if (hit != null) return hit
      }
      return null
    }
    val key = normalize(family)
    if (key.isEmpty() || key in GENERIC_FAMILIES) return null

    val cacheKey = "$key|$weight|$italic"
    cache[cacheKey]?.let { return it.ifEmpty { null } }

    if (fontsDirectory == null && context != null) {
      fontsDirectory = File(context.filesDir, "app/fonts").absolutePath
    }
    val dir = fontsDirectory?.let(::File) ?: return null
    if (!dir.isDirectory) return null

    val faces = facesFor(dir, family.trim().trim('"', '\''), key)
    val hit = matchFace(faces, weight, italic)?.path
    cache[cacheKey] = hit ?: ""
    return hit
  }

  /**
   * A Typeface for [family] read straight from the app's font file.
   *
   * fontmanager's `FontFace.load()` always hops through an executor, so the
   * first measure of a freshly-mounted subtree runs before the face has a
   * Typeface and silently falls back to the platform default -- with the
   * FONT_FAMILY state flag already consumed, nothing re-applies it. Reading
   * the file here is cheap (cached per family) and lets that first measure be
   * correct.
   */
  @JvmStatic
  @JvmOverloads
  fun typeface(family: String, context: Context? = null): Typeface? = typeface(family, 400, false, context)

  @JvmStatic
  fun typeface(family: String, weight: Int, italic: Boolean, context: Context?): Typeface? {
    val path = resolve(family, weight, italic, context) ?: return null
    typefaces[path]?.let { return it }
    return try {
      Typeface.createFromFile(path).also { typefaces[path] = it }
    } catch (e: Exception) {
      null
    }
  }

  /** The family's files: those whose `name` table declares it, plus a filename match. */
  private fun facesFor(dir: File, family: String, key: String): List<Face> {
    val index = synchronized(this) {
      faceIndex ?: buildFaceIndex(dir).also { faceIndex = it }
    }
    val byName = index[key] ?: index[squash(key)] ?: emptyList()
    val byFile = matchByFileName(dir, family, key) ?: return byName
    if (byName.any { it.path == byFile }) return byName
    return byName + (readFace(File(byFile))?.second ?: Face(byFile, 400, false))
  }

  /** CSS font matching: the requested style if the family has it, then the nearest weight. */
  private fun matchFace(faces: List<Face>, weight: Int, italic: Boolean): Face? {
    if (faces.size <= 1) return faces.firstOrNull()
    val styled = faces.filter { it.italic == italic }.ifEmpty { faces }
    return styled.minWithOrNull(compareBy<Face>({ weightRank(it.weight, weight).first }, { weightRank(it.weight, weight).second }))
  }

  // CSS weight matching order for [weight] when [desired] is asked for: lower sorts first.
  private fun weightRank(weight: Int, desired: Int): Pair<Int, Int> = when {
    desired in 400..500 -> when {
      weight in desired..500 -> 0 to weight - desired
      weight < desired -> 1 to desired - weight
      else -> 2 to weight - 500
    }
    desired < 400 -> if (weight <= desired) 0 to desired - weight else 1 to weight - desired
    else -> if (weight >= desired) 0 to weight - desired else 1 to desired - weight
  }

  /**
   * `fonts/<family>.ttf` is the NativeScript convention, but a `@font-face`
   * family is case-insensitive on the web, so fall back to a lenient match.
   */
  private fun matchByFileName(dir: File, family: String, key: String): String? {
    for (ext in EXTENSIONS) {
      val exact = File(dir, "$family.$ext")
      if (exact.isFile) return exact.absolutePath
    }
    val files = dir.listFiles() ?: return null
    val squashed = squash(key)
    var loose: String? = null
    for (file in files) {
      if (!file.isFile || file.extension.lowercase() !in EXTENSIONS) continue
      val base = file.nameWithoutExtension
      if (base.lowercase() == key) return file.absolutePath
      if (loose == null && squash(base) == squashed) loose = file.absolutePath
    }
    return loose
  }

  private fun buildFaceIndex(dir: File): Map<String, List<Face>> {
    val index = mutableMapOf<String, MutableList<Face>>()
    val files = dir.listFiles()?.sortedBy { it.name } ?: return index
    for (file in files) {
      if (!file.isFile || file.extension.lowercase() !in EXTENSIONS) continue
      val (names, face) = readFace(file) ?: continue
      for (name in names) {
        for (k in setOf(normalize(name), squash(name))) {
          val list = index.getOrPut(k) { mutableListOf() }
          if (list.none { it.path == face.path }) list += face
        }
      }
    }
    return index
  }

  /**
   * Family names declared inside the font's own `name` table (IDs 1 and 16),
   * so a family that differs from its filename still resolves -- the same
   * thing CoreText name matching gives iOS for free -- and the weight and
   * style from its OS/2 table.
   */
  private fun readFace(file: File): Pair<List<String>, Face>? = try {
    RandomAccessFile(file, "r").use { raf ->
      val offsets = fontOffsets(raf)
      val names = offsets.flatMap { familyNamesAt(raf, it) }
      // A collection loads its first font.
      val (weight, italic) = offsets.firstOrNull()?.let { weightAndStyleAt(raf, it) } ?: (400 to false)
      names to Face(file.absolutePath, weight, italic)
    }
  } catch (e: Exception) {
    null
  }

  private fun tableOffset(raf: RandomAccessFile, base: Long, name: String): Long {
    raf.seek(base + 4)
    val numTables = raf.readUnsignedShort()
    for (i in 0 until numTables) {
      raf.seek(base + 12 + i * 16L)
      val tag = ByteArray(4).also { raf.readFully(it) }.toString(Charsets.US_ASCII)
      if (tag != name) continue
      raf.skipBytes(4) // checksum
      return raf.readInt().toLong() and 0xFFFFFFFFL
    }
    return -1L
  }

  // OS/2 usWeightClass and fsSelection's ITALIC or OBLIQUE bit.
  private fun weightAndStyleAt(raf: RandomAccessFile, base: Long): Pair<Int, Boolean> {
    val os2 = tableOffset(raf, base, "OS/2")
    if (os2 < 0) return 400 to false
    raf.seek(os2 + 4)
    var weight = raf.readUnsignedShort()
    if (weight in 1..9) weight *= 100
    if (weight !in 1..1000) weight = 400
    raf.seek(os2 + 62)
    val selection = raf.readUnsignedShort()
    return weight to (selection and 0x201 != 0)
  }

  private fun fontOffsets(raf: RandomAccessFile): List<Long> {
    raf.seek(0)
    if (raf.readInt() != 0x74746366) return listOf(0L) // not a 'ttcf' collection
    raf.skipBytes(4) // version
    val count = raf.readInt()
    if (count <= 0 || count > 1024) return emptyList()
    return (0 until count).map { raf.readInt().toLong() and 0xFFFFFFFFL }
  }

  private fun familyNamesAt(raf: RandomAccessFile, base: Long): List<String> {
    val nameOffset = tableOffset(raf, base, "name")
    if (nameOffset < 0) return emptyList()

    raf.seek(nameOffset + 2) // skip format
    val count = raf.readUnsignedShort()
    val storage = nameOffset + raf.readUnsignedShort()

    val names = mutableListOf<String>()
    for (i in 0 until count) {
      raf.seek(nameOffset + 6 + i * 12L)
      val platformId = raf.readUnsignedShort()
      raf.skipBytes(4) // encoding + language
      val nameId = raf.readUnsignedShort()
      if (nameId != 1 && nameId != 16) continue
      val length = raf.readUnsignedShort()
      val offset = raf.readUnsignedShort()
      if (length <= 0) continue
      val bytes = ByteArray(length)
      raf.seek(storage + offset)
      raf.readFully(bytes)
      // Platform 1 is Macintosh (single byte); 0 and 3 are UTF-16BE.
      names += String(bytes, if (platformId == 1) Charsets.ISO_8859_1 else Charsets.UTF_16BE)
    }
    return names
  }
}

/** The face's own Typeface, or the app-bundled file's while the load is in flight. */
internal val FontFace.resolvedTypeface: Typeface?
  get() = font ?: AppFonts.typeface(fontFamily, weight.weight, style is FontStyle.Italic, null)
