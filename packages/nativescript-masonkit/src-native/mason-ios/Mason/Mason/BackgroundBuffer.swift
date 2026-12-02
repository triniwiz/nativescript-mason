// Generated from tools/scripts/style-keys/background-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.

public enum BackgroundBuffer {
  public enum Header {
    public static let STRIDE = 24
    public static let VERSION = 0 // bumped on every change
    public static let LAYER_COUNT = 4
    public static let STOP_COUNT = 8
    public static let URL_BYTES = 12
    public static let COLOR = 16 // shorthand background-color, ARGB
    public static let COLOR_FLAGS = 20 // COLOR_FLAG bits
  }

  public enum Layer {
    public static let STRIDE = 96
    public static let IMAGE_KIND = 0 // IMAGE_KIND
    public static let REPEATING = 1
    public static let INTERPOLATION = 2 // INTERPOLATION
    public static let HUE = 3 // HUE
    public static let REPEAT_X = 4 // REPEAT
    public static let REPEAT_Y = 5 // REPEAT
    public static let ATTACHMENT = 6 // ATTACHMENT
    public static let ORIGIN = 7 // BG_BOX
    public static let CLIP = 8 // BG_BOX
    public static let BLEND = 9 // index into the CSS blend-mode list
    public static let SIZE_KIND = 10 // SIZE
    public static let SIZE_W_UNIT = 11 // UNIT
    public static let SIZE_H_UNIT = 12 // UNIT
    public static let POS_X_UNIT = 13 // UNIT of the offset
    public static let POS_Y_UNIT = 14 // UNIT of the offset
    public static let DIRECTION = 15 // DIRECTION
    public static let SIZE_W = 16
    public static let SIZE_H = 20
    public static let POS_X_FRACTION = 24 // position: fraction * (area - image) + offset
    public static let POS_X_OFFSET = 28
    public static let POS_Y_FRACTION = 32
    public static let POS_Y_OFFSET = 36
    public static let ANGLE = 40 // linear angle or conic start, CSS degrees
    public static let CORNER_X = 44 // -1 left, 1 right (DIRECTION corner)
    public static let CORNER_Y = 45 // -1 top, 1 bottom
    public static let SHAPE = 46 // SHAPE
    public static let RADIAL_SIZE = 47 // RADIAL_SIZE
    public static let CENTER_X_FRACTION = 48 // radial and conic centre
    public static let CENTER_X_OFFSET = 52
    public static let CENTER_Y_FRACTION = 56
    public static let CENTER_Y_OFFSET = 60
    public static let CENTER_X_UNIT = 64 // UNIT of the offset
    public static let CENTER_Y_UNIT = 65
    public static let RADIUS_X_UNIT = 66 // UNIT (RADIAL_SIZE lengths)
    public static let RADIUS_Y_UNIT = 67
    public static let RADIUS_X = 68
    public static let RADIUS_Y = 72
    public static let STOP_START = 76 // index of the first stop record
    public static let STOP_COUNT = 80
    public static let URL_OFFSET = 84 // byte offset into the url bytes
    public static let URL_LENGTH = 88
    public static let MASK_MODE = 92 // MASK_MODE (mask layers)
    public static let COMPOSITE = 93 // COMPOSITE (mask layers)
  }

  public enum Stop {
    public static let STRIDE = 12
    public static let ARGB = 0
    public static let POSITION = 4 // fraction or length; conic angles are fractions of a turn
    public static let POSITION_UNIT = 8 // UNIT
    public static let FLAGS = 9 // STOP_FLAG bits
  }

  public enum ImageKind {
    public static let NONE: UInt8 = 0
    public static let URL: UInt8 = 1
    public static let LINEAR: UInt8 = 2
    public static let RADIAL: UInt8 = 3
    public static let CONIC: UInt8 = 4
  }

  public enum Interpolation {
    public static let NONE: UInt8 = 0 // legacy sRGB blend
    public static let SRGB: UInt8 = 1
    public static let SRGB_LINEAR: UInt8 = 2
    public static let OKLAB: UInt8 = 3
    public static let OKLCH: UInt8 = 4
    public static let LAB: UInt8 = 5
    public static let LCH: UInt8 = 6
    public static let XYZ_D65: UInt8 = 7
    public static let XYZ_D50: UInt8 = 8
    public static let HSL: UInt8 = 9
    public static let HWB: UInt8 = 10
    public static let DISPLAY_P3: UInt8 = 11
  }

  public enum Hue {
    public static let SHORTER: UInt8 = 0
    public static let LONGER: UInt8 = 1
    public static let INCREASING: UInt8 = 2
    public static let DECREASING: UInt8 = 3
  }

  public enum Repeat {
    public static let REPEAT: UInt8 = 0
    public static let NO_REPEAT: UInt8 = 1
    public static let SPACE: UInt8 = 2
    public static let ROUND: UInt8 = 3
  }

  public enum Attachment {
    public static let SCROLL: UInt8 = 0
    public static let FIXED: UInt8 = 1
    public static let LOCAL: UInt8 = 2
  }

  public enum BgBox {
    public static let BORDER_BOX: UInt8 = 0
    public static let PADDING_BOX: UInt8 = 1
    public static let CONTENT_BOX: UInt8 = 2
    public static let TEXT: UInt8 = 3
    public static let NO_CLIP: UInt8 = 4 // mask-clip only
  }

  public enum Size {
    public static let AUTO: UInt8 = 0
    public static let COVER: UInt8 = 1
    public static let CONTAIN: UInt8 = 2
    public static let EXPLICIT: UInt8 = 3
  }

  public enum Unit {
    public static let PX: UInt8 = 0 // CSS pixel
    public static let PERCENT: UInt8 = 1 // stored as a fraction
    public static let EM: UInt8 = 2
    public static let REM: UInt8 = 3
    public static let VW: UInt8 = 4
    public static let VH: UInt8 = 5
    public static let VMIN: UInt8 = 6
    public static let VMAX: UInt8 = 7
    public static let DPPX: UInt8 = 8 // device pixel
    public static let ABSENT: UInt8 = 255
  }

  public enum Direction {
    public static let ANGLE: UInt8 = 0
    public static let CORNER: UInt8 = 1
  }

  public enum Shape {
    public static let ELLIPSE: UInt8 = 0
    public static let CIRCLE: UInt8 = 1
  }

  public enum RadialSize {
    public static let CLOSEST_SIDE: UInt8 = 0
    public static let CLOSEST_CORNER: UInt8 = 1
    public static let FARTHEST_SIDE: UInt8 = 2
    public static let FARTHEST_CORNER: UInt8 = 3
    public static let LENGTHS: UInt8 = 4
  }

  public enum StopFlag {
    public static let HINT: UInt8 = 1
    public static let CURRENT_COLOR: UInt8 = 2
  }

  public enum ColorFlag {
    public static let SET: UInt8 = 1 // the shorthand set background-color
    public static let CURRENT_COLOR: UInt8 = 2
  }

  public enum MaskMode {
    public static let MATCH_SOURCE: UInt8 = 0
    public static let ALPHA: UInt8 = 1
    public static let LUMINANCE: UInt8 = 2
  }

  public enum Composite {
    public static let ADD: UInt8 = 0
    public static let SUBTRACT: UInt8 = 1
    public static let INTERSECT: UInt8 = 2
    public static let EXCLUDE: UInt8 = 3
  }

  public enum Property {
    public static let SHORTHAND: UInt8 = 0
    public static let IMAGE: UInt8 = 1
    public static let POSITION: UInt8 = 2
    public static let POSITION_X: UInt8 = 3
    public static let POSITION_Y: UInt8 = 4
    public static let SIZE: UInt8 = 5
    public static let REPEAT: UInt8 = 6
    public static let ATTACHMENT: UInt8 = 7
    public static let ORIGIN: UInt8 = 8
    public static let CLIP: UInt8 = 9
    public static let BLEND_MODE: UInt8 = 10
  }
}
