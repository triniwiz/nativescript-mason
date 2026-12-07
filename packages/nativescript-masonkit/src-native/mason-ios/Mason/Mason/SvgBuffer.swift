// Generated from tools/scripts/style-keys/svg-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.

public enum SvgBuffer {
  public enum Header {
    public static let STRIDE = 32
    public static let WIDTH = 0 // intrinsic size, CSS px
    public static let HEIGHT = 4
    public static let VIEWBOX_X = 8
    public static let VIEWBOX_Y = 12
    public static let VIEWBOX_WIDTH = 16
    public static let VIEWBOX_HEIGHT = 20
    public static let HAS_VIEWBOX = 24
    public static let ALIGN_X = 25 // -1, 0 or 1; ALIGN_NONE for preserveAspectRatio none
    public static let ALIGN_Y = 26
    public static let SLICE = 27
    public static let USES_CURRENT_COLOR = 28
  }

  public enum Op {
    public static let SHAPE: UInt8 = 0
    public static let BEGIN_GROUP: UInt8 = 1
    public static let END_GROUP: UInt8 = 2
    public static let BEGIN_CLIP: UInt8 = 3
    public static let END_CLIP: UInt8 = 4
    public static let IMAGE: UInt8 = 5
    public static let MASKED: UInt8 = 6
  }

  public enum Paint {
    public static let NONE: UInt8 = 0
    public static let CURRENT_COLOR: UInt8 = 1
    public static let COLOR: UInt8 = 2
    public static let GRADIENT: UInt8 = 3
    public static let PATTERN: UInt8 = 4
  }

  public enum Cap {
    public static let BUTT: UInt8 = 0
    public static let ROUND: UInt8 = 1
    public static let SQUARE: UInt8 = 2
  }

  public enum Join {
    public static let MITER: UInt8 = 0
    public static let ROUND: UInt8 = 1
    public static let BEVEL: UInt8 = 2
  }

  public enum Spread {
    public static let PAD: UInt8 = 0
    public static let REFLECT: UInt8 = 1
    public static let REPEAT: UInt8 = 2
  }

  public enum Align {
    public static let NONE: UInt8 = 127
  }
}
