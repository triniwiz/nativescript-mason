// Generated from tools/scripts/style-keys/background-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
#pragma once
#include <cstdint>

namespace mason_background_buffer
{
    namespace header
    {
        inline constexpr uint32_t kStride = 24;
        inline constexpr uint32_t kVersion = 0; // bumped on every change
        inline constexpr uint32_t kLayerCount = 4;
        inline constexpr uint32_t kStopCount = 8;
        inline constexpr uint32_t kUrlBytes = 12;
        inline constexpr uint32_t kColor = 16; // shorthand background-color, ARGB
        inline constexpr uint32_t kColorFlags = 20; // COLOR_FLAG bits
    }

    namespace layer
    {
        inline constexpr uint32_t kStride = 96;
        inline constexpr uint32_t kImageKind = 0; // IMAGE_KIND
        inline constexpr uint32_t kRepeating = 1;
        inline constexpr uint32_t kInterpolation = 2; // INTERPOLATION
        inline constexpr uint32_t kHue = 3; // HUE
        inline constexpr uint32_t kRepeatX = 4; // REPEAT
        inline constexpr uint32_t kRepeatY = 5; // REPEAT
        inline constexpr uint32_t kAttachment = 6; // ATTACHMENT
        inline constexpr uint32_t kOrigin = 7; // BG_BOX
        inline constexpr uint32_t kClip = 8; // BG_BOX
        inline constexpr uint32_t kBlend = 9; // index into the CSS blend-mode list
        inline constexpr uint32_t kSizeKind = 10; // SIZE
        inline constexpr uint32_t kSizeWUnit = 11; // UNIT
        inline constexpr uint32_t kSizeHUnit = 12; // UNIT
        inline constexpr uint32_t kPosXUnit = 13; // UNIT of the offset
        inline constexpr uint32_t kPosYUnit = 14; // UNIT of the offset
        inline constexpr uint32_t kDirection = 15; // DIRECTION
        inline constexpr uint32_t kSizeW = 16;
        inline constexpr uint32_t kSizeH = 20;
        inline constexpr uint32_t kPosXFraction = 24; // position: fraction * (area - image) + offset
        inline constexpr uint32_t kPosXOffset = 28;
        inline constexpr uint32_t kPosYFraction = 32;
        inline constexpr uint32_t kPosYOffset = 36;
        inline constexpr uint32_t kAngle = 40; // linear angle or conic start, CSS degrees
        inline constexpr uint32_t kCornerX = 44; // -1 left, 1 right (DIRECTION corner)
        inline constexpr uint32_t kCornerY = 45; // -1 top, 1 bottom
        inline constexpr uint32_t kShape = 46; // SHAPE
        inline constexpr uint32_t kRadialSize = 47; // RADIAL_SIZE
        inline constexpr uint32_t kCenterXFraction = 48; // radial and conic centre
        inline constexpr uint32_t kCenterXOffset = 52;
        inline constexpr uint32_t kCenterYFraction = 56;
        inline constexpr uint32_t kCenterYOffset = 60;
        inline constexpr uint32_t kCenterXUnit = 64; // UNIT of the offset
        inline constexpr uint32_t kCenterYUnit = 65;
        inline constexpr uint32_t kRadiusXUnit = 66; // UNIT (RADIAL_SIZE lengths)
        inline constexpr uint32_t kRadiusYUnit = 67;
        inline constexpr uint32_t kRadiusX = 68;
        inline constexpr uint32_t kRadiusY = 72;
        inline constexpr uint32_t kStopStart = 76; // index of the first stop record
        inline constexpr uint32_t kStopCount = 80;
        inline constexpr uint32_t kUrlOffset = 84; // byte offset into the url bytes
        inline constexpr uint32_t kUrlLength = 88;
        inline constexpr uint32_t kMaskMode = 92; // MASK_MODE (mask layers)
        inline constexpr uint32_t kComposite = 93; // COMPOSITE (mask layers)
    }

    namespace stop
    {
        inline constexpr uint32_t kStride = 12;
        inline constexpr uint32_t kArgb = 0;
        inline constexpr uint32_t kPosition = 4; // fraction or length; conic angles are fractions of a turn
        inline constexpr uint32_t kPositionUnit = 8; // UNIT
        inline constexpr uint32_t kFlags = 9; // STOP_FLAG bits
    }

    namespace image_kind
    {
        inline constexpr uint8_t kNone = 0;
        inline constexpr uint8_t kUrl = 1;
        inline constexpr uint8_t kLinear = 2;
        inline constexpr uint8_t kRadial = 3;
        inline constexpr uint8_t kConic = 4;
    }

    namespace interpolation
    {
        inline constexpr uint8_t kNone = 0; // legacy sRGB blend
        inline constexpr uint8_t kSrgb = 1;
        inline constexpr uint8_t kSrgbLinear = 2;
        inline constexpr uint8_t kOklab = 3;
        inline constexpr uint8_t kOklch = 4;
        inline constexpr uint8_t kLab = 5;
        inline constexpr uint8_t kLch = 6;
        inline constexpr uint8_t kXyzD65 = 7;
        inline constexpr uint8_t kXyzD50 = 8;
        inline constexpr uint8_t kHsl = 9;
        inline constexpr uint8_t kHwb = 10;
        inline constexpr uint8_t kDisplayP3 = 11;
    }

    namespace hue
    {
        inline constexpr uint8_t kShorter = 0;
        inline constexpr uint8_t kLonger = 1;
        inline constexpr uint8_t kIncreasing = 2;
        inline constexpr uint8_t kDecreasing = 3;
    }

    namespace repeat
    {
        inline constexpr uint8_t kRepeat = 0;
        inline constexpr uint8_t kNoRepeat = 1;
        inline constexpr uint8_t kSpace = 2;
        inline constexpr uint8_t kRound = 3;
    }

    namespace attachment
    {
        inline constexpr uint8_t kScroll = 0;
        inline constexpr uint8_t kFixed = 1;
        inline constexpr uint8_t kLocal = 2;
    }

    namespace bg_box
    {
        inline constexpr uint8_t kBorderBox = 0;
        inline constexpr uint8_t kPaddingBox = 1;
        inline constexpr uint8_t kContentBox = 2;
        inline constexpr uint8_t kText = 3;
        inline constexpr uint8_t kNoClip = 4; // mask-clip only
    }

    namespace size
    {
        inline constexpr uint8_t kAuto = 0;
        inline constexpr uint8_t kCover = 1;
        inline constexpr uint8_t kContain = 2;
        inline constexpr uint8_t kExplicit = 3;
    }

    namespace unit
    {
        inline constexpr uint8_t kPx = 0; // CSS pixel
        inline constexpr uint8_t kPercent = 1; // stored as a fraction
        inline constexpr uint8_t kEm = 2;
        inline constexpr uint8_t kRem = 3;
        inline constexpr uint8_t kVw = 4;
        inline constexpr uint8_t kVh = 5;
        inline constexpr uint8_t kVmin = 6;
        inline constexpr uint8_t kVmax = 7;
        inline constexpr uint8_t kDppx = 8; // device pixel
        inline constexpr uint8_t kAbsent = 255;
    }

    namespace direction
    {
        inline constexpr uint8_t kAngle = 0;
        inline constexpr uint8_t kCorner = 1;
    }

    namespace shape
    {
        inline constexpr uint8_t kEllipse = 0;
        inline constexpr uint8_t kCircle = 1;
    }

    namespace radial_size
    {
        inline constexpr uint8_t kClosestSide = 0;
        inline constexpr uint8_t kClosestCorner = 1;
        inline constexpr uint8_t kFarthestSide = 2;
        inline constexpr uint8_t kFarthestCorner = 3;
        inline constexpr uint8_t kLengths = 4;
    }

    namespace stop_flag
    {
        inline constexpr uint8_t kHint = 1;
        inline constexpr uint8_t kCurrentColor = 2;
    }

    namespace color_flag
    {
        inline constexpr uint8_t kSet = 1; // the shorthand set background-color
        inline constexpr uint8_t kCurrentColor = 2;
    }

    namespace mask_mode
    {
        inline constexpr uint8_t kMatchSource = 0;
        inline constexpr uint8_t kAlpha = 1;
        inline constexpr uint8_t kLuminance = 2;
    }

    namespace composite
    {
        inline constexpr uint8_t kAdd = 0;
        inline constexpr uint8_t kSubtract = 1;
        inline constexpr uint8_t kIntersect = 2;
        inline constexpr uint8_t kExclude = 3;
    }

    namespace property
    {
        inline constexpr uint8_t kShorthand = 0;
        inline constexpr uint8_t kImage = 1;
        inline constexpr uint8_t kPosition = 2;
        inline constexpr uint8_t kPositionX = 3;
        inline constexpr uint8_t kPositionY = 4;
        inline constexpr uint8_t kSize = 5;
        inline constexpr uint8_t kRepeat = 6;
        inline constexpr uint8_t kAttachment = 7;
        inline constexpr uint8_t kOrigin = 8;
        inline constexpr uint8_t kClip = 9;
        inline constexpr uint8_t kBlendMode = 10;
    }
}
