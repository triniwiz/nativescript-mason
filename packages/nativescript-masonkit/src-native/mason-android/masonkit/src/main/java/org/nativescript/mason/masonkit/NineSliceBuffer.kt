// Generated from tools/scripts/style-keys/nine-slice-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
package org.nativescript.mason.masonkit

object NineSliceBuffer {
  object Header {
    const val STRIDE = 12
    const val FILL = 0 // 1 when the slice keeps the middle
    const val REPEAT_X = 1 // REPEAT
    const val REPEAT_Y = 2 // REPEAT
    const val LUMINANCE = 3 // 1 for mask-border-mode: luminance
    const val IMAGE_BYTES = 4
    const val SOURCE_BYTES = 8
  }

  object Value {
    const val STRIDE = 8
    const val VALUE = 0
    const val KIND = 4 // KIND
    const val UNIT = 5 // background buffer UNIT for LENGTH
  }

  object Kind {
    const val NUMBER = 0 // slice: image units; width and outset: multiple of the border width
    const val LENGTH = 1
    const val AUTO = 2
  }

  object Repeat {
    const val STRETCH = 0
    const val REPEAT = 1
    const val ROUND = 2
    const val SPACE = 3
  }
}
