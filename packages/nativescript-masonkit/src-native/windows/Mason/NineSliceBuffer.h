// Generated from tools/scripts/style-keys/nine-slice-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
#pragma once
#include <cstdint>

namespace mason_nine_slice_buffer
{
    namespace header
    {
        inline constexpr uint32_t kStride = 12;
        inline constexpr uint32_t kFill = 0; // 1 when the slice keeps the middle
        inline constexpr uint32_t kRepeatX = 1; // REPEAT
        inline constexpr uint32_t kRepeatY = 2; // REPEAT
        inline constexpr uint32_t kLuminance = 3; // 1 for mask-border-mode: luminance
        inline constexpr uint32_t kImageBytes = 4;
        inline constexpr uint32_t kSourceBytes = 8;
    }

    namespace value
    {
        inline constexpr uint32_t kStride = 8;
        inline constexpr uint32_t kValue = 0;
        inline constexpr uint32_t kKind = 4; // KIND
        inline constexpr uint32_t kUnit = 5; // background buffer UNIT for LENGTH
    }

    namespace kind
    {
        inline constexpr uint8_t kNumber = 0; // slice: image units; width and outset: multiple of the border width
        inline constexpr uint8_t kLength = 1;
        inline constexpr uint8_t kAuto = 2;
    }

    namespace repeat
    {
        inline constexpr uint8_t kStretch = 0;
        inline constexpr uint8_t kRepeat = 1;
        inline constexpr uint8_t kRound = 2;
        inline constexpr uint8_t kSpace = 3;
    }
}
