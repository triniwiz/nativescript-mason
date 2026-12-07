// Generated from tools/scripts/style-keys/nine-slice-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.

public enum NineSliceBuffer {
  public enum Header {
    public static let STRIDE = 12
    public static let FILL = 0 // 1 when the slice keeps the middle
    public static let REPEAT_X = 1 // REPEAT
    public static let REPEAT_Y = 2 // REPEAT
    public static let LUMINANCE = 3 // 1 for mask-border-mode: luminance
    public static let IMAGE_BYTES = 4
    public static let SOURCE_BYTES = 8
  }

  public enum Value {
    public static let STRIDE = 8
    public static let VALUE = 0
    public static let KIND = 4 // KIND
    public static let UNIT = 5 // background buffer UNIT for LENGTH
  }

  public enum Kind {
    public static let NUMBER: UInt8 = 0 // slice: image units; width and outset: multiple of the border width
    public static let LENGTH: UInt8 = 1
    public static let AUTO: UInt8 = 2
  }

  public enum Repeat {
    public static let STRETCH: UInt8 = 0
    public static let REPEAT: UInt8 = 1
    public static let ROUND: UInt8 = 2
    public static let SPACE: UInt8 = 3
  }
}
