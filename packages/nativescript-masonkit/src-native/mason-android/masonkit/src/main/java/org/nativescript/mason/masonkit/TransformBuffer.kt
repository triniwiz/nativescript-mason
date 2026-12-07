// Generated from tools/scripts/style-keys/transform-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
package org.nativescript.mason.masonkit

object TransformBuffer {
  object Header {
    const val STRIDE = 4
    const val COUNT = 0
  }

  object Func {
    const val STRIDE = 24
    const val KIND = 0 // KIND
    const val UNIT_0 = 1 // translate x, perspective
    const val UNIT_1 = 2 // translate y
    const val UNIT_2 = 3 // translate z
    const val VALUE_0 = 4 // translate x, scale x, rotate axis x, skew x, perspective
    const val VALUE_1 = 8 // translate y, scale y, rotate axis y, skew y
    const val VALUE_2 = 12 // translate z, scale z, rotate axis z
    const val VALUE_3 = 16 // rotate degrees
    const val MATRIX = 20 // index of the matrix after the functions
  }

  object Kind {
    const val TRANSLATE = 0
    const val SCALE = 1
    const val ROTATE = 2
    const val SKEW = 3 // degrees
    const val MATRIX = 4
    const val PERSPECTIVE = 5 // UNIT_0 ABSENT is none
  }
}
