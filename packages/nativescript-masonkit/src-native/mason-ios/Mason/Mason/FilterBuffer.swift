// Generated from tools/scripts/style-keys/filter-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.

public enum FilterBuffer {
  public enum Header {
    public static let STRIDE = 4
    public static let COUNT = 0
  }

  public enum Func {
    public static let STRIDE = 24
    public static let KIND = 0 // KIND
    public static let FLAGS = 1 // FLAG bits
    public static let UNIT_0 = 2 // blur and drop-shadow x: UNIT of VALUE_0
    public static let UNIT_1 = 3 // drop-shadow y
    public static let UNIT_2 = 4 // drop-shadow blur
    public static let RESERVED_0 = 5
    public static let RESERVED_1 = 6
    public static let RESERVED_2 = 7
    public static let VALUE_0 = 8 // amount (1 = 100%), degrees, or a length
    public static let VALUE_1 = 12
    public static let VALUE_2 = 16
    public static let ARGB = 20 // drop-shadow colour unless CURRENT_COLOR
  }

  public enum Kind {
    public static let BLUR: UInt8 = 0
    public static let BRIGHTNESS: UInt8 = 1
    public static let CONTRAST: UInt8 = 2
    public static let GRAYSCALE: UInt8 = 3
    public static let HUE_ROTATE: UInt8 = 4
    public static let INVERT: UInt8 = 5
    public static let OPACITY: UInt8 = 6
    public static let SATURATE: UInt8 = 7
    public static let SEPIA: UInt8 = 8
    public static let DROP_SHADOW: UInt8 = 9
  }

  public enum Flag {
    public static let CURRENT_COLOR: UInt8 = 1
  }
}
