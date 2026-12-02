// Generated from tools/scripts/style-keys/svg-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
package org.nativescript.mason.masonkit

object SvgBuffer {
  object Header {
    const val STRIDE = 32
    const val WIDTH = 0 // intrinsic size, CSS px
    const val HEIGHT = 4
    const val VIEWBOX_X = 8
    const val VIEWBOX_Y = 12
    const val VIEWBOX_WIDTH = 16
    const val VIEWBOX_HEIGHT = 20
    const val HAS_VIEWBOX = 24
    const val ALIGN_X = 25 // -1, 0 or 1; ALIGN_NONE for preserveAspectRatio none
    const val ALIGN_Y = 26
    const val SLICE = 27
    const val USES_CURRENT_COLOR = 28
  }

  object Op {
    const val SHAPE = 0
    const val BEGIN_GROUP = 1
    const val END_GROUP = 2
    const val BEGIN_CLIP = 3
    const val END_CLIP = 4
    const val IMAGE = 5
    const val MASKED = 6
  }

  object Paint {
    const val NONE = 0
    const val CURRENT_COLOR = 1
    const val COLOR = 2
    const val GRADIENT = 3
    const val PATTERN = 4
  }

  object Cap {
    const val BUTT = 0
    const val ROUND = 1
    const val SQUARE = 2
  }

  object Join {
    const val MITER = 0
    const val ROUND = 1
    const val BEVEL = 2
  }

  object Spread {
    const val PAD = 0
    const val REFLECT = 1
    const val REPEAT = 2
  }

  object Align {
    const val NONE = 127
  }
}
