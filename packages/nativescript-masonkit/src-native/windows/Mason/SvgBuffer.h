// Generated from tools/scripts/style-keys/svg-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
#pragma once
#include <cstdint>

namespace mason_svg_buffer
{
    namespace header
    {
        inline constexpr uint32_t kStride = 32;
        inline constexpr uint32_t kWidth = 0; // intrinsic size, CSS px
        inline constexpr uint32_t kHeight = 4;
        inline constexpr uint32_t kViewboxX = 8;
        inline constexpr uint32_t kViewboxY = 12;
        inline constexpr uint32_t kViewboxWidth = 16;
        inline constexpr uint32_t kViewboxHeight = 20;
        inline constexpr uint32_t kHasViewbox = 24;
        inline constexpr uint32_t kAlignX = 25; // -1, 0 or 1; ALIGN_NONE for preserveAspectRatio none
        inline constexpr uint32_t kAlignY = 26;
        inline constexpr uint32_t kSlice = 27;
        inline constexpr uint32_t kUsesCurrentColor = 28;
    }

    namespace op
    {
        inline constexpr uint8_t kShape = 0;
        inline constexpr uint8_t kBeginGroup = 1;
        inline constexpr uint8_t kEndGroup = 2;
        inline constexpr uint8_t kBeginClip = 3;
        inline constexpr uint8_t kEndClip = 4;
        inline constexpr uint8_t kImage = 5;
        inline constexpr uint8_t kMasked = 6;
    }

    namespace paint
    {
        inline constexpr uint8_t kNone = 0;
        inline constexpr uint8_t kCurrentColor = 1;
        inline constexpr uint8_t kColor = 2;
        inline constexpr uint8_t kGradient = 3;
        inline constexpr uint8_t kPattern = 4;
    }

    namespace cap
    {
        inline constexpr uint8_t kButt = 0;
        inline constexpr uint8_t kRound = 1;
        inline constexpr uint8_t kSquare = 2;
    }

    namespace join
    {
        inline constexpr uint8_t kMiter = 0;
        inline constexpr uint8_t kRound = 1;
        inline constexpr uint8_t kBevel = 2;
    }

    namespace spread
    {
        inline constexpr uint8_t kPad = 0;
        inline constexpr uint8_t kReflect = 1;
        inline constexpr uint8_t kRepeat = 2;
    }

    namespace align
    {
        inline constexpr uint8_t kNone = 127;
    }
}
