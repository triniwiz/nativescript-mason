package org.nativescript.mason.masonkit

internal object Constants {
  const val AUTO_VALUE = "auto"

  const val PX_UNIT = "px"

  const val PERCENT_UNIT = "%"

  const val UNSET_COLOR = 0xDEADBEEF

  const val VIEW_PLACEHOLDER = "\uFFFC"

  /**
   * Stands for the room an inline text element's margin takes: INVISIBLE PLUS has no ink and breaks
   * lines like a letter, so `margin-left` stays with the word after it.
   */
  const val MARGIN_SPACER = '\u2064'

  /** [text] without the characters that stand for boxes and margins. */
  fun plainText(text: String): String = text.replace(VIEW_PLACEHOLDER, "").replace(MARGIN_SPACER.toString(), "")

  const val DEFAULT_FONT_SIZE = 16f

  const val ZERO: Byte = 0

  const val ONE: Byte = 1

}
