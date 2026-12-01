// Generated from tools/scripts/style-keys/shadow-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.

public enum ShadowBuffer {
  public enum Header {
    public static let STRIDE = 4
    public static let COUNT = 0
  }

  public enum Shadow {
    public static let STRIDE = 28
    public static let FLAGS = 0 // FLAG bits
    public static let X_UNIT = 1
    public static let Y_UNIT = 2
    public static let BLUR_UNIT = 3
    public static let SPREAD_UNIT = 4
    public static let RESERVED_0 = 5
    public static let RESERVED_1 = 6
    public static let RESERVED_2 = 7
    public static let X = 8
    public static let Y = 12
    public static let BLUR = 16 // a radius: twice the Gaussian's deviation
    public static let SPREAD = 20
    public static let ARGB = 24 // unless CURRENT_COLOR
  }

  public enum Flag {
    public static let INSET: UInt8 = 1
    public static let CURRENT_COLOR: UInt8 = 2
  }
}
