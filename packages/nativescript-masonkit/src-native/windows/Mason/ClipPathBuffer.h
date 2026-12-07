// Generated from tools/scripts/style-keys/clip-path-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
#pragma once
#include <cstdint>

namespace mason_clip_path_buffer
{
    namespace header
    {
        inline constexpr uint32_t kStride = 108;
        inline constexpr uint32_t kShape = 0; // SHAPE
        inline constexpr uint32_t kBox = 1; // GEOMETRY_BOX
        inline constexpr uint32_t kEvenOdd = 2; // 1 for the evenodd fill rule
        inline constexpr uint32_t kRound = 3; // 1 when the shape has `round` corner radii
        inline constexpr uint32_t kRadiusXKind = 4; // RADIUS
        inline constexpr uint32_t kRadiusYKind = 5; // RADIUS
        inline constexpr uint32_t kRadiusXUnit = 6;
        inline constexpr uint32_t kRadiusYUnit = 7;
        inline constexpr uint32_t kCenterXUnit = 8; // UNIT of the offset
        inline constexpr uint32_t kCenterYUnit = 9;
        inline constexpr uint32_t kEdge0Unit = 10; // inset and rect: top right bottom left; xywh: x y width height
        inline constexpr uint32_t kEdge1Unit = 11;
        inline constexpr uint32_t kEdge2Unit = 12;
        inline constexpr uint32_t kEdge3Unit = 13;
        inline constexpr uint32_t kCorner0Unit = 14; // corners: top-left x y, top-right x y, bottom-right x y, bottom-left x y
        inline constexpr uint32_t kCorner1Unit = 15;
        inline constexpr uint32_t kCorner2Unit = 16;
        inline constexpr uint32_t kCorner3Unit = 17;
        inline constexpr uint32_t kCorner4Unit = 18;
        inline constexpr uint32_t kCorner5Unit = 19;
        inline constexpr uint32_t kCorner6Unit = 20;
        inline constexpr uint32_t kCorner7Unit = 21;
        inline constexpr uint32_t kReserved0 = 22;
        inline constexpr uint32_t kReserved1 = 23;
        inline constexpr uint32_t kRadiusX = 24;
        inline constexpr uint32_t kRadiusY = 28;
        inline constexpr uint32_t kCenterXFraction = 32; // centre: fraction * size + offset
        inline constexpr uint32_t kCenterXOffset = 36;
        inline constexpr uint32_t kCenterYFraction = 40;
        inline constexpr uint32_t kCenterYOffset = 44;
        inline constexpr uint32_t kEdge0 = 48;
        inline constexpr uint32_t kEdge1 = 52;
        inline constexpr uint32_t kEdge2 = 56;
        inline constexpr uint32_t kEdge3 = 60;
        inline constexpr uint32_t kCorner0 = 64;
        inline constexpr uint32_t kCorner1 = 68;
        inline constexpr uint32_t kCorner2 = 72;
        inline constexpr uint32_t kCorner3 = 76;
        inline constexpr uint32_t kCorner4 = 80;
        inline constexpr uint32_t kCorner5 = 84;
        inline constexpr uint32_t kCorner6 = 88;
        inline constexpr uint32_t kCorner7 = 92;
        inline constexpr uint32_t kPointCount = 96;
        inline constexpr uint32_t kCommandCount = 100; // f32 values after the points
        inline constexpr uint32_t kPathBytes = 104; // UTF-8 path data after the commands
    }

    namespace point
    {
        inline constexpr uint32_t kStride = 12;
        inline constexpr uint32_t kX = 0;
        inline constexpr uint32_t kY = 4;
        inline constexpr uint32_t kXUnit = 8;
        inline constexpr uint32_t kYUnit = 9;
    }

    namespace shape
    {
        inline constexpr uint8_t kNone = 0; // the reference box alone
        inline constexpr uint8_t kInset = 1;
        inline constexpr uint8_t kRect = 2;
        inline constexpr uint8_t kXywh = 3;
        inline constexpr uint8_t kCircle = 4;
        inline constexpr uint8_t kEllipse = 5;
        inline constexpr uint8_t kPolygon = 6;
        inline constexpr uint8_t kPath = 7;
    }

    namespace geometry_box
    {
        inline constexpr uint8_t kBorderBox = 0;
        inline constexpr uint8_t kPaddingBox = 1;
        inline constexpr uint8_t kContentBox = 2;
        inline constexpr uint8_t kMarginBox = 3;
    }

    namespace radius
    {
        inline constexpr uint8_t kClosestSide = 0;
        inline constexpr uint8_t kFarthestSide = 1;
        inline constexpr uint8_t kClosestCorner = 2;
        inline constexpr uint8_t kFarthestCorner = 3;
        inline constexpr uint8_t kLength = 4;
    }

    namespace path_op
    {
        inline constexpr uint8_t kMove = 0; // x y
        inline constexpr uint8_t kLine = 1; // x y
        inline constexpr uint8_t kCubic = 2; // x1 y1 x2 y2 x y
        inline constexpr uint8_t kQuad = 3; // x1 y1 x y
        inline constexpr uint8_t kClose = 4;
    }
}
