// Generated from tools/scripts/style-keys/clip-path-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
package org.nativescript.mason.masonkit

object ClipPathBuffer {
  object Header {
    const val STRIDE = 108
    const val SHAPE = 0 // SHAPE
    const val BOX = 1 // GEOMETRY_BOX
    const val EVEN_ODD = 2 // 1 for the evenodd fill rule
    const val ROUND = 3 // 1 when the shape has `round` corner radii
    const val RADIUS_X_KIND = 4 // RADIUS
    const val RADIUS_Y_KIND = 5 // RADIUS
    const val RADIUS_X_UNIT = 6
    const val RADIUS_Y_UNIT = 7
    const val CENTER_X_UNIT = 8 // UNIT of the offset
    const val CENTER_Y_UNIT = 9
    const val EDGE_0_UNIT = 10 // inset and rect: top right bottom left; xywh: x y width height
    const val EDGE_1_UNIT = 11
    const val EDGE_2_UNIT = 12
    const val EDGE_3_UNIT = 13
    const val CORNER_0_UNIT = 14 // corners: top-left x y, top-right x y, bottom-right x y, bottom-left x y
    const val CORNER_1_UNIT = 15
    const val CORNER_2_UNIT = 16
    const val CORNER_3_UNIT = 17
    const val CORNER_4_UNIT = 18
    const val CORNER_5_UNIT = 19
    const val CORNER_6_UNIT = 20
    const val CORNER_7_UNIT = 21
    const val RESERVED_0 = 22
    const val RESERVED_1 = 23
    const val RADIUS_X = 24
    const val RADIUS_Y = 28
    const val CENTER_X_FRACTION = 32 // centre: fraction * size + offset
    const val CENTER_X_OFFSET = 36
    const val CENTER_Y_FRACTION = 40
    const val CENTER_Y_OFFSET = 44
    const val EDGE_0 = 48
    const val EDGE_1 = 52
    const val EDGE_2 = 56
    const val EDGE_3 = 60
    const val CORNER_0 = 64
    const val CORNER_1 = 68
    const val CORNER_2 = 72
    const val CORNER_3 = 76
    const val CORNER_4 = 80
    const val CORNER_5 = 84
    const val CORNER_6 = 88
    const val CORNER_7 = 92
    const val POINT_COUNT = 96
    const val COMMAND_COUNT = 100 // f32 values after the points
    const val PATH_BYTES = 104 // UTF-8 path data after the commands
  }

  object Point {
    const val STRIDE = 12
    const val X = 0
    const val Y = 4
    const val X_UNIT = 8
    const val Y_UNIT = 9
  }

  object Shape {
    const val NONE = 0 // the reference box alone
    const val INSET = 1
    const val RECT = 2
    const val XYWH = 3
    const val CIRCLE = 4
    const val ELLIPSE = 5
    const val POLYGON = 6
    const val PATH = 7
  }

  object GeometryBox {
    const val BORDER_BOX = 0
    const val PADDING_BOX = 1
    const val CONTENT_BOX = 2
    const val MARGIN_BOX = 3
  }

  object Radius {
    const val CLOSEST_SIDE = 0
    const val FARTHEST_SIDE = 1
    const val CLOSEST_CORNER = 2
    const val FARTHEST_CORNER = 3
    const val LENGTH = 4
  }

  object PathOp {
    const val MOVE = 0 // x y
    const val LINE = 1 // x y
    const val CUBIC = 2 // x1 y1 x2 y2 x y
    const val QUAD = 3 // x1 y1 x y
    const val CLOSE = 4
  }
}
