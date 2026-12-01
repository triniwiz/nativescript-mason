#pragma once
// Background buffers from mason-core (background-buffer.schema) as CssMask layers.

#include "BackgroundBuffer.h"
#include "CssMask.h"
#include <cstring>
#include <functional>
#include <optional>
#include <utility>

namespace mason_background
{
    namespace bb = mason_background_buffer;

    // The window size for vw/vh, asked for only when a length uses them.
    struct Viewport
    {
        std::function<std::pair<float, float>()> provider;
        mutable std::optional<std::pair<float, float>> size;
        std::pair<float, float> Get() const
        {
            if (!size) size = provider ? provider() : std::pair<float, float>{ 0.0f, 0.0f };
            return *size;
        }
    };

    inline std::wstring& AppFolder()
    {
        static std::wstring folder;
        return folder;
    }

    // `~/` is the app folder, as on the other platforms.
    inline std::wstring ImageSource(std::string_view url)
    {
        std::wstring src = winrt::to_hstring(url).c_str();
        if (src.rfind(L"~/", 0) != 0 || AppFolder().empty()) return src;
        std::wstring rest = src.substr(2);
        for (auto& c : rest) if (c == L'/') c = L'\\';
        return AppFolder() + L"\\" + rest;
    }

    inline uint8_t U8(uint8_t const* p, size_t at) { return p[at]; }
    inline int I8(uint8_t const* p, size_t at) { return static_cast<int8_t>(p[at]); }
    inline uint32_t U32(uint8_t const* p, size_t at) { uint32_t v; std::memcpy(&v, p + at, 4); return v; }
    inline float F32(uint8_t const* p, size_t at) { float v; std::memcpy(&v, p + at, 4); return v; }

    // DIPs for a non-percent length.
    inline float Dips(uint8_t unit, float value, Viewport const& vp)
    {
        switch (unit)
        {
        case bb::unit::kEm:
        case bb::unit::kRem: return value * 16.0f;
        case bb::unit::kVw: return value / 100.0f * vp.Get().first;
        case bb::unit::kVh: return value / 100.0f * vp.Get().second;
        case bb::unit::kVmin: return value / 100.0f * (std::min)(vp.Get().first, vp.Get().second);
        case bb::unit::kVmax: return value / 100.0f * (std::max)(vp.Get().first, vp.Get().second);
        default: return value;
        }
    }

    inline std::optional<mason_cssmask::Len> LenOf(uint8_t unit, float value, Viewport const& vp)
    {
        if (unit == bb::unit::kAbsent) return std::nullopt;
        if (unit == bb::unit::kPercent) return mason_cssmask::Len{ 0.0f, value * 100.0f };
        return mason_cssmask::Len{ Dips(unit, value, vp), 0.0f };
    }

    struct Decoded
    {
        mason_cssmask::Spec spec;
        bool colorSet{ false };
        bool currentColor{ false };
        uint32_t color{ 0 };
    };

    inline Decoded Decode(uint8_t const* p, size_t size, mason_cssmask::Loader const& load, Viewport const& vp)
    {
        Decoded out;
        if (!p || size < bb::header::kStride) return out;
        const uint32_t layers = U32(p, bb::header::kLayerCount);
        const uint32_t stopCount = U32(p, bb::header::kStopCount);
        const uint32_t flags = U32(p, bb::header::kColorFlags);
        out.colorSet = (flags & bb::color_flag::kSet) != 0;
        out.currentColor = (flags & bb::color_flag::kCurrentColor) != 0;
        out.color = U32(p, bb::header::kColor);
        const size_t layersAt = bb::header::kStride;
        const size_t stopsAt = layersAt + layers * bb::layer::kStride;
        const size_t urlsAt = stopsAt + stopCount * bb::stop::kStride;
        const float nan = std::numeric_limits<float>::quiet_NaN();

        for (uint32_t i = 0; i < layers; ++i)
        {
            const uint8_t* l = p + layersAt + i * bb::layer::kStride;
            const uint8_t kind = U8(l, bb::layer::kImageKind);
            if (kind == bb::image_kind::kNone) continue;
            mason_cssmask::Layer layer;
            auto& image = layer.image;
            if (kind == bb::image_kind::kUrl)
            {
                const uint32_t off = U32(l, bb::layer::kUrlOffset), len = U32(l, bb::layer::kUrlLength);
                if (load) image = load(ImageSource(std::string_view(reinterpret_cast<char const*>(p + urlsAt + off), len)));
            }
            else
            {
                image.kind = kind == bb::image_kind::kRadial ? mason_cssmask::Image::Kind::Radial
                    : kind == bb::image_kind::kConic ? mason_cssmask::Image::Kind::Conic
                    : mason_cssmask::Image::Kind::Linear;
                image.repeating = U8(l, bb::layer::kRepeating) != 0;
                image.angle = F32(l, bb::layer::kAngle);
                if (U8(l, bb::layer::kDirection) == bb::direction::kCorner)
                {
                    image.cornerX = static_cast<float>(I8(l, bb::layer::kCornerX));
                    image.cornerY = static_cast<float>(I8(l, bb::layer::kCornerY));
                }
                image.cx = F32(l, bb::layer::kCenterXFraction);
                image.cy = F32(l, bb::layer::kCenterYFraction);
                image.cxPx = U8(l, bb::layer::kCenterXUnit) == bb::unit::kAbsent ? 0.0f : Dips(U8(l, bb::layer::kCenterXUnit), F32(l, bb::layer::kCenterXOffset), vp);
                image.cyPx = U8(l, bb::layer::kCenterYUnit) == bb::unit::kAbsent ? 0.0f : Dips(U8(l, bb::layer::kCenterYUnit), F32(l, bb::layer::kCenterYOffset), vp);
                const bool circle = U8(l, bb::layer::kShape) == bb::shape::kCircle;
                const uint8_t radialSize = U8(l, bb::layer::kRadialSize);
                // Buffer extents run closest-side, closest-corner, farthest-side, farthest-corner;
                // CssMask's run closest-side, farthest-side, closest-corner, farthest-corner.
                const int extent = radialSize == bb::radial_size::kClosestSide ? 0 : radialSize == bb::radial_size::kFarthestSide ? 1 : radialSize == bb::radial_size::kClosestCorner ? 2 : 3;
                if (radialSize == bb::radial_size::kLengths)
                {
                    image.rx = image.ry = 0.0f;
                    if (auto rx = LenOf(U8(l, bb::layer::kRadiusXUnit), F32(l, bb::layer::kRadiusX), vp))
                    {
                        image.rx = rx->pct / 100.0f;
                        image.rxPx = rx->px;
                    }
                    if (circle)
                    {
                        image.circleRadius = image.rxPx;
                    }
                    else if (auto ry = LenOf(U8(l, bb::layer::kRadiusYUnit), F32(l, bb::layer::kRadiusY), vp))
                    {
                        image.ry = ry->pct / 100.0f;
                        image.ryPx = ry->px;
                    }
                }
                else if (circle)
                {
                    image.circle = extent;
                }
                else
                {
                    image.ellipse = extent;
                }

                const uint32_t first = U32(l, bb::layer::kStopStart), count = U32(l, bb::layer::kStopCount);
                for (uint32_t k = 0; k < count; ++k)
                {
                    const uint8_t* s = p + stopsAt + (first + k) * bb::stop::kStride;
                    const uint8_t sflags = U8(s, bb::stop::kFlags);
                    const auto pos = LenOf(U8(s, bb::stop::kPositionUnit), F32(s, bb::stop::kPosition), vp);
                    const float pct = pos && pos->pct != 0.0f ? pos->pct / 100.0f : (pos && pos->px == 0.0f ? 0.0f : nan);
                    const float px = pos && pos->pct == 0.0f && pos->px != 0.0f ? pos->px : nan;
                    if (sflags & bb::stop_flag::kHint)
                    {
                        if (!image.hintPct.empty())
                        {
                            image.hintPct.back() = pct;
                            image.hintPx.back() = px;
                        }
                        continue;
                    }
                    image.stops.emplace_back(0.0f, U32(s, bb::stop::kArgb));
                    image.stopCurrent.push_back((sflags & bb::stop_flag::kCurrentColor) ? 1 : 0);
                    image.stopPct.push_back(pct);
                    image.stopPx.push_back(px);
                    image.hintPct.push_back(nan);
                    image.hintPx.push_back(nan);
                }
                if (std::all_of(image.hintPct.begin(), image.hintPct.end(), [](float v) { return std::isnan(v); }) &&
                    std::all_of(image.hintPx.begin(), image.hintPx.end(), [](float v) { return std::isnan(v); }))
                {
                    image.hintPct.clear();
                    image.hintPx.clear();
                }
                if (std::none_of(image.stopCurrent.begin(), image.stopCurrent.end(), [](uint8_t c) { return c != 0; })) image.stopCurrent.clear();
                // VisualApply only resolves the element's color for layers that ask for it.
                image.currentColor = !image.stopCurrent.empty();
                if (image.stops.empty()) continue;
                // The conic painter samples stop offsets directly; its positions never need a line length.
                if (image.kind == mason_cssmask::Image::Kind::Conic)
                {
                    const auto positions = mason_cssmask::StopPositions(image, 0.0f);
                    for (size_t k = 0; k < positions.size(); ++k) image.stops[k].first = positions[k];
                }
            }

            switch (U8(l, bb::layer::kSizeKind))
            {
            case bb::size::kCover: layer.sizeKind = 1; break;
            case bb::size::kContain: layer.sizeKind = 2; break;
            case bb::size::kExplicit:
                layer.width = LenOf(U8(l, bb::layer::kSizeWUnit), F32(l, bb::layer::kSizeW), vp);
                layer.height = LenOf(U8(l, bb::layer::kSizeHUnit), F32(l, bb::layer::kSizeH), vp);
                break;
            default: break;
            }
            auto axis = [&](size_t fraction, size_t unit, size_t offset)
            {
                const uint8_t u = U8(l, unit);
                return mason_cssmask::Len{ u == bb::unit::kAbsent ? 0.0f : Dips(u, F32(l, offset), vp), F32(l, fraction) * 100.0f };
            };
            layer.x = axis(bb::layer::kPosXFraction, bb::layer::kPosXUnit, bb::layer::kPosXOffset);
            layer.y = axis(bb::layer::kPosYFraction, bb::layer::kPosYUnit, bb::layer::kPosYOffset);
            layer.repeatX = U8(l, bb::layer::kRepeatX);
            layer.repeatY = U8(l, bb::layer::kRepeatY);
            auto box = [](uint8_t b) { return b == bb::bg_box::kText ? static_cast<int>(mason_cssmask::TextClip) : static_cast<int>(b); };
            layer.origin = box(U8(l, bb::layer::kOrigin));
            layer.clip = box(U8(l, bb::layer::kClip));
            layer.attachment = U8(l, bb::layer::kAttachment);
            layer.blend = U8(l, bb::layer::kBlend);
            if (layer.clip == mason_cssmask::TextClip) out.spec.hasTextClip = true;
            out.spec.layers.push_back(std::move(layer));
        }
        return out;
    }
}
