// Generated from tools/scripts/style-keys/background-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
package org.nativescript.mason.masonkit

object BackgroundBuffer {
  object Header {
    const val STRIDE = 24
    const val VERSION = 0 // bumped on every change
    const val LAYER_COUNT = 4
    const val STOP_COUNT = 8
    const val URL_BYTES = 12
    const val COLOR = 16 // shorthand background-color, ARGB
    const val COLOR_FLAGS = 20 // COLOR_FLAG bits
  }

  object Layer {
    const val STRIDE = 96
    const val IMAGE_KIND = 0 // IMAGE_KIND
    const val REPEATING = 1
    const val INTERPOLATION = 2 // INTERPOLATION
    const val HUE = 3 // HUE
    const val REPEAT_X = 4 // REPEAT
    const val REPEAT_Y = 5 // REPEAT
    const val ATTACHMENT = 6 // ATTACHMENT
    const val ORIGIN = 7 // BG_BOX
    const val CLIP = 8 // BG_BOX
    const val BLEND = 9 // index into the CSS blend-mode list
    const val SIZE_KIND = 10 // SIZE
    const val SIZE_W_UNIT = 11 // UNIT
    const val SIZE_H_UNIT = 12 // UNIT
    const val POS_X_UNIT = 13 // UNIT of the offset
    const val POS_Y_UNIT = 14 // UNIT of the offset
    const val DIRECTION = 15 // DIRECTION
    const val SIZE_W = 16
    const val SIZE_H = 20
    const val POS_X_FRACTION = 24 // position: fraction * (area - image) + offset
    const val POS_X_OFFSET = 28
    const val POS_Y_FRACTION = 32
    const val POS_Y_OFFSET = 36
    const val ANGLE = 40 // linear angle or conic start, CSS degrees
    const val CORNER_X = 44 // -1 left, 1 right (DIRECTION corner)
    const val CORNER_Y = 45 // -1 top, 1 bottom
    const val SHAPE = 46 // SHAPE
    const val RADIAL_SIZE = 47 // RADIAL_SIZE
    const val CENTER_X_FRACTION = 48 // radial and conic centre
    const val CENTER_X_OFFSET = 52
    const val CENTER_Y_FRACTION = 56
    const val CENTER_Y_OFFSET = 60
    const val CENTER_X_UNIT = 64 // UNIT of the offset
    const val CENTER_Y_UNIT = 65
    const val RADIUS_X_UNIT = 66 // UNIT (RADIAL_SIZE lengths)
    const val RADIUS_Y_UNIT = 67
    const val RADIUS_X = 68
    const val RADIUS_Y = 72
    const val STOP_START = 76 // index of the first stop record
    const val STOP_COUNT = 80
    const val URL_OFFSET = 84 // byte offset into the url bytes
    const val URL_LENGTH = 88
    const val MASK_MODE = 92 // MASK_MODE (mask layers)
    const val COMPOSITE = 93 // COMPOSITE (mask layers)
  }

  object Stop {
    const val STRIDE = 12
    const val ARGB = 0
    const val POSITION = 4 // fraction or length; conic angles are fractions of a turn
    const val POSITION_UNIT = 8 // UNIT
    const val FLAGS = 9 // STOP_FLAG bits
  }

  object ImageKind {
    const val NONE = 0
    const val URL = 1
    const val LINEAR = 2
    const val RADIAL = 3
    const val CONIC = 4
  }

  object Interpolation {
    const val NONE = 0 // legacy sRGB blend
    const val SRGB = 1
    const val SRGB_LINEAR = 2
    const val OKLAB = 3
    const val OKLCH = 4
    const val LAB = 5
    const val LCH = 6
    const val XYZ_D65 = 7
    const val XYZ_D50 = 8
    const val HSL = 9
    const val HWB = 10
    const val DISPLAY_P3 = 11
  }

  object Hue {
    const val SHORTER = 0
    const val LONGER = 1
    const val INCREASING = 2
    const val DECREASING = 3
  }

  object Repeat {
    const val REPEAT = 0
    const val NO_REPEAT = 1
    const val SPACE = 2
    const val ROUND = 3
  }

  object Attachment {
    const val SCROLL = 0
    const val FIXED = 1
    const val LOCAL = 2
  }

  object BgBox {
    const val BORDER_BOX = 0
    const val PADDING_BOX = 1
    const val CONTENT_BOX = 2
    const val TEXT = 3
    const val NO_CLIP = 4 // mask-clip only
  }

  object Size {
    const val AUTO = 0
    const val COVER = 1
    const val CONTAIN = 2
    const val EXPLICIT = 3
  }

  object Unit {
    const val PX = 0 // CSS pixel
    const val PERCENT = 1 // stored as a fraction
    const val EM = 2
    const val REM = 3
    const val VW = 4
    const val VH = 5
    const val VMIN = 6
    const val VMAX = 7
    const val DPPX = 8 // device pixel
    const val ABSENT = 255
  }

  object Direction {
    const val ANGLE = 0
    const val CORNER = 1
  }

  object Shape {
    const val ELLIPSE = 0
    const val CIRCLE = 1
  }

  object RadialSize {
    const val CLOSEST_SIDE = 0
    const val CLOSEST_CORNER = 1
    const val FARTHEST_SIDE = 2
    const val FARTHEST_CORNER = 3
    const val LENGTHS = 4
  }

  object StopFlag {
    const val HINT = 1
    const val CURRENT_COLOR = 2
  }

  object ColorFlag {
    const val SET = 1 // the shorthand set background-color
    const val CURRENT_COLOR = 2
  }

  object MaskMode {
    const val MATCH_SOURCE = 0
    const val ALPHA = 1
    const val LUMINANCE = 2
  }

  object Composite {
    const val ADD = 0
    const val SUBTRACT = 1
    const val INTERSECT = 2
    const val EXCLUDE = 3
  }

  object Property {
    const val SHORTHAND = 0
    const val IMAGE = 1
    const val POSITION = 2
    const val POSITION_X = 3
    const val POSITION_Y = 4
    const val SIZE = 5
    const val REPEAT = 6
    const val ATTACHMENT = 7
    const val ORIGIN = 8
    const val CLIP = 9
    const val BLEND_MODE = 10
  }
}
