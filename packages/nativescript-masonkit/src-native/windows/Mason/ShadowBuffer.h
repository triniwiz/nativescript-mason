// Generated from tools/scripts/style-keys/shadow-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.
#pragma once
#include <cstdint>

namespace mason_shadow_buffer
{
    namespace header
    {
        inline constexpr uint32_t kStride = 4;
        inline constexpr uint32_t kCount = 0;
    }

    namespace shadow
    {
        inline constexpr uint32_t kStride = 28;
        inline constexpr uint32_t kFlags = 0; // FLAG bits
        inline constexpr uint32_t kXUnit = 1;
        inline constexpr uint32_t kYUnit = 2;
        inline constexpr uint32_t kBlurUnit = 3;
        inline constexpr uint32_t kSpreadUnit = 4;
        inline constexpr uint32_t kReserved0 = 5;
        inline constexpr uint32_t kReserved1 = 6;
        inline constexpr uint32_t kReserved2 = 7;
        inline constexpr uint32_t kX = 8;
        inline constexpr uint32_t kY = 12;
        inline constexpr uint32_t kBlur = 16; // a radius: twice the Gaussian's deviation
        inline constexpr uint32_t kSpread = 20;
        inline constexpr uint32_t kArgb = 24; // unless CURRENT_COLOR
    }

    namespace flag
    {
        inline constexpr uint8_t kInset = 1;
        inline constexpr uint8_t kCurrentColor = 2;
    }
}
