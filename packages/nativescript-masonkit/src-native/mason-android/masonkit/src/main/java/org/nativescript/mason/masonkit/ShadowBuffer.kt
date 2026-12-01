// Generated from tools/scripts/style-keys/shadow-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
package org.nativescript.mason.masonkit

object ShadowBuffer {
  object Header {
    const val STRIDE = 4
    const val COUNT = 0
  }

  object Shadow {
    const val STRIDE = 28
    const val FLAGS = 0 // FLAG bits
    const val X_UNIT = 1
    const val Y_UNIT = 2
    const val BLUR_UNIT = 3
    const val SPREAD_UNIT = 4
    const val RESERVED_0 = 5
    const val RESERVED_1 = 6
    const val RESERVED_2 = 7
    const val X = 8
    const val Y = 12
    const val BLUR = 16 // a radius: twice the Gaussian's deviation
    const val SPREAD = 20
    const val ARGB = 24 // unless CURRENT_COLOR
  }

  object Flag {
    const val INSET = 1
    const val CURRENT_COLOR = 2
  }
}
