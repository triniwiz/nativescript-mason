// Generated from tools/scripts/style-keys/clip-path-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.

public enum ClipPathBuffer {
  public enum Header {
    public static let STRIDE = 108
    public static let SHAPE = 0 // SHAPE
    public static let BOX = 1 // GEOMETRY_BOX
    public static let EVEN_ODD = 2 // 1 for the evenodd fill rule
    public static let ROUND = 3 // 1 when the shape has `round` corner radii
    public static let RADIUS_X_KIND = 4 // RADIUS
    public static let RADIUS_Y_KIND = 5 // RADIUS
    public static let RADIUS_X_UNIT = 6
    public static let RADIUS_Y_UNIT = 7
    public static let CENTER_X_UNIT = 8 // UNIT of the offset
    public static let CENTER_Y_UNIT = 9
    public static let EDGE_0_UNIT = 10 // inset and rect: top right bottom left; xywh: x y width height
    public static let EDGE_1_UNIT = 11
    public static let EDGE_2_UNIT = 12
    public static let EDGE_3_UNIT = 13
    public static let CORNER_0_UNIT = 14 // corners: top-left x y, top-right x y, bottom-right x y, bottom-left x y
    public static let CORNER_1_UNIT = 15
    public static let CORNER_2_UNIT = 16
    public static let CORNER_3_UNIT = 17
    public static let CORNER_4_UNIT = 18
    public static let CORNER_5_UNIT = 19
    public static let CORNER_6_UNIT = 20
    public static let CORNER_7_UNIT = 21
    public static let RESERVED_0 = 22
    public static let RESERVED_1 = 23
    public static let RADIUS_X = 24
    public static let RADIUS_Y = 28
    public static let CENTER_X_FRACTION = 32 // centre: fraction * size + offset
    public static let CENTER_X_OFFSET = 36
    public static let CENTER_Y_FRACTION = 40
    public static let CENTER_Y_OFFSET = 44
    public static let EDGE_0 = 48
    public static let EDGE_1 = 52
    public static let EDGE_2 = 56
    public static let EDGE_3 = 60
    public static let CORNER_0 = 64
    public static let CORNER_1 = 68
    public static let CORNER_2 = 72
    public static let CORNER_3 = 76
    public static let CORNER_4 = 80
    public static let CORNER_5 = 84
    public static let CORNER_6 = 88
    public static let CORNER_7 = 92
    public static let POINT_COUNT = 96
    public static let COMMAND_COUNT = 100 // f32 values after the points
    public static let PATH_BYTES = 104 // UTF-8 path data after the commands
  }

  public enum Point {
    public static let STRIDE = 12
    public static let X = 0
    public static let Y = 4
    public static let X_UNIT = 8
    public static let Y_UNIT = 9
  }

  public enum Shape {
    public static let NONE: UInt8 = 0 // the reference box alone
    public static let INSET: UInt8 = 1
    public static let RECT: UInt8 = 2
    public static let XYWH: UInt8 = 3
    public static let CIRCLE: UInt8 = 4
    public static let ELLIPSE: UInt8 = 5
    public static let POLYGON: UInt8 = 6
    public static let PATH: UInt8 = 7
  }

  public enum GeometryBox {
    public static let BORDER_BOX: UInt8 = 0
    public static let PADDING_BOX: UInt8 = 1
    public static let CONTENT_BOX: UInt8 = 2
    public static let MARGIN_BOX: UInt8 = 3
  }

  public enum Radius {
    public static let CLOSEST_SIDE: UInt8 = 0
    public static let FARTHEST_SIDE: UInt8 = 1
    public static let CLOSEST_CORNER: UInt8 = 2
    public static let FARTHEST_CORNER: UInt8 = 3
    public static let LENGTH: UInt8 = 4
  }

  public enum PathOp {
    public static let MOVE: UInt8 = 0 // x y
    public static let LINE: UInt8 = 1 // x y
    public static let CUBIC: UInt8 = 2 // x1 y1 x2 y2 x y
    public static let QUAD: UInt8 = 3 // x1 y1 x y
    public static let CLOSE: UInt8 = 4
  }
}
