// Generated from tools/scripts/style-keys/filter-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
package org.nativescript.mason.masonkit

object FilterBuffer {
  object Header {
    const val STRIDE = 4
    const val COUNT = 0
  }

  object Func {
    const val STRIDE = 24
    const val KIND = 0 // KIND
    const val FLAGS = 1 // FLAG bits
    const val UNIT_0 = 2 // blur and drop-shadow x: UNIT of VALUE_0
    const val UNIT_1 = 3 // drop-shadow y
    const val UNIT_2 = 4 // drop-shadow blur
    const val RESERVED_0 = 5
    const val RESERVED_1 = 6
    const val RESERVED_2 = 7
    const val VALUE_0 = 8 // amount (1 = 100%), degrees, or a length
    const val VALUE_1 = 12
    const val VALUE_2 = 16
    const val ARGB = 20 // drop-shadow colour unless CURRENT_COLOR
  }

  object Kind {
    const val BLUR = 0
    const val BRIGHTNESS = 1
    const val CONTRAST = 2
    const val GRAYSCALE = 3
    const val HUE_ROTATE = 4
    const val INVERT = 5
    const val OPACITY = 6
    const val SATURATE = 7
    const val SEPIA = 8
    const val DROP_SHADOW = 9
  }

  object Flag {
    const val CURRENT_COLOR = 1
  }
}
