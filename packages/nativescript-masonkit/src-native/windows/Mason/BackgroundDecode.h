#pragma once

#include "BackgroundBuffer.h"
#include "ClipPathBuffer.h"
#include "NineSliceBuffer.h"
#include "CssMask.h"
#include <cstring>
#include <functional>
#include <optional>
#include <utility>

namespace mason_background
{
    namespace bb = mason_background_buffer;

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

    // Masks keep `none` layers in their slot and read mode and composite.
    inline Decoded Decode(uint8_t const* p, size_t size, mason_cssmask::Loader const& load, Viewport const& vp, bool mask = false)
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
            if (kind == bb::image_kind::kNone && !mask) continue;
            mason_cssmask::Layer layer;
            auto& image = layer.image;
            if (kind == bb::image_kind::kNone)
            {
            }
            else if (kind == bb::image_kind::kUrl)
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
                // CssMask orders extents closest-side, farthest-side, closest-corner, farthest-corner.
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
                // The conic painter reads stop offsets directly.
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
            auto box = [](uint8_t b)
            {
                if (b == bb::bg_box::kText) return static_cast<int>(mason_cssmask::TextClip);
                if (b == bb::bg_box::kNoClip) return static_cast<int>(mason_cssmask::NoClip);
                return static_cast<int>(b);
            };
            layer.origin = box(U8(l, bb::layer::kOrigin));
            layer.clip = box(U8(l, bb::layer::kClip));
            layer.attachment = U8(l, bb::layer::kAttachment);
            layer.blend = U8(l, bb::layer::kBlend);
            layer.mode = U8(l, bb::layer::kMaskMode);
            layer.composite = U8(l, bb::layer::kComposite);
            if (layer.clip == mason_cssmask::TextClip) out.spec.hasTextClip = true;
            out.spec.layers.push_back(std::move(layer));
        }
        return out;
    }

    namespace cb = mason_clip_path_buffer;

    // The clip-path buffer as CssMask's shape: rect() and xywh() become insets.
    inline std::optional<mason_cssmask::ClipShape> DecodeClip(uint8_t const* p, size_t size, Viewport const& vp)
    {
        if (!p || size < cb::header::kStride) return std::nullopt;
        using mason_cssmask::Len;
        auto len = [&](size_t unitAt, size_t valueAt) { return LenOf(U8(p, unitAt), F32(p, valueAt), vp); };
        auto sum = [](Len a, Len b) { return Len{ a.px + b.px, a.pct + b.pct }; };
        auto farEdge = [](Len a) { return Len{ -a.px, 100.0f - a.pct }; };
        mason_cssmask::ClipShape clip;
        switch (U8(p, cb::header::kBox))
        {
        case cb::geometry_box::kPaddingBox: clip.box = mason_cssmask::PaddingBox; break;
        case cb::geometry_box::kContentBox: clip.box = mason_cssmask::ContentBox; break;
        case cb::geometry_box::kMarginBox: clip.box = mason_cssmask::MarginBox; break;
        default: clip.box = mason_cssmask::BorderBox; break;
        }
        clip.evenOdd = U8(p, cb::header::kEvenOdd) != 0;
        const size_t edgeUnits[4] = { cb::header::kEdge0Unit, cb::header::kEdge1Unit, cb::header::kEdge2Unit, cb::header::kEdge3Unit };
        const size_t edgeValues[4] = { cb::header::kEdge0, cb::header::kEdge1, cb::header::kEdge2, cb::header::kEdge3 };
        const size_t cornerUnits[8] = { cb::header::kCorner0Unit, cb::header::kCorner1Unit, cb::header::kCorner2Unit, cb::header::kCorner3Unit,
                                        cb::header::kCorner4Unit, cb::header::kCorner5Unit, cb::header::kCorner6Unit, cb::header::kCorner7Unit };
        const size_t cornerValues[8] = { cb::header::kCorner0, cb::header::kCorner1, cb::header::kCorner2, cb::header::kCorner3,
                                         cb::header::kCorner4, cb::header::kCorner5, cb::header::kCorner6, cb::header::kCorner7 };
        std::optional<Len> e[4];
        for (int i = 0; i < 4; ++i) e[i] = len(edgeUnits[i], edgeValues[i]);
        auto zero = [](std::optional<Len> const& l) { return l.value_or(Len{}); };
        auto inset = [&](Len top, Len right, Len bottom, Len left)
        {
            clip.shape = 1;
            clip.values = { top, right, bottom, left };
            const bool round = U8(p, cb::header::kRound) != 0;
            for (int i = 0; i < 8; ++i) clip.values.push_back(round ? zero(len(cornerUnits[i], cornerValues[i])) : Len{});
        };
        auto radius = [&](size_t kindAt, size_t unitAt, size_t valueAt)
        {
            switch (U8(p, kindAt))
            {
            case cb::radius::kClosestSide: clip.kinds.push_back(1); break;
            case cb::radius::kFarthestSide: clip.kinds.push_back(2); break;
            case cb::radius::kClosestCorner: clip.kinds.push_back(3); break;
            case cb::radius::kFarthestCorner: clip.kinds.push_back(4); break;
            default: clip.kinds.push_back(0); break;
            }
            clip.values.push_back(zero(len(unitAt, valueAt)));
        };
        auto center = [&]()
        {
            auto axis = [&](size_t fraction, size_t unit, size_t offset)
            {
                const uint8_t u = U8(p, unit);
                return Len{ u == bb::unit::kAbsent ? 0.0f : Dips(u, F32(p, offset), vp), F32(p, fraction) * 100.0f };
            };
            clip.values.push_back(axis(cb::header::kCenterXFraction, cb::header::kCenterXUnit, cb::header::kCenterXOffset));
            clip.values.push_back(axis(cb::header::kCenterYFraction, cb::header::kCenterYUnit, cb::header::kCenterYOffset));
        };
        const uint32_t pointCount = U32(p, cb::header::kPointCount);
        const size_t commandsAt = cb::header::kStride + pointCount * cb::point::kStride;
        const uint32_t commandCount = U32(p, cb::header::kCommandCount);
        const uint32_t pathBytes = U32(p, cb::header::kPathBytes);
        if (commandsAt + commandCount * 4 + pathBytes > size) return std::nullopt;
        switch (U8(p, cb::header::kShape))
        {
        case cb::shape::kInset: inset(zero(e[0]), zero(e[1]), zero(e[2]), zero(e[3])); break;
        case cb::shape::kRect:
            // rect(t r b l): right and bottom are measured from the left and top edges; auto is the box edge.
            inset(zero(e[0]), e[1] ? farEdge(*e[1]) : Len{}, e[2] ? farEdge(*e[2]) : Len{}, zero(e[3]));
            break;
        case cb::shape::kXywh:
            inset(zero(e[1]), farEdge(sum(zero(e[0]), zero(e[2]))), farEdge(sum(zero(e[1]), zero(e[3]))), zero(e[0]));
            break;
        case cb::shape::kCircle:
            clip.shape = 2;
            center();
            radius(cb::header::kRadiusXKind, cb::header::kRadiusXUnit, cb::header::kRadiusX);
            break;
        case cb::shape::kEllipse:
            clip.shape = 3;
            center();
            radius(cb::header::kRadiusXKind, cb::header::kRadiusXUnit, cb::header::kRadiusX);
            radius(cb::header::kRadiusYKind, cb::header::kRadiusYUnit, cb::header::kRadiusY);
            break;
        case cb::shape::kPolygon:
            clip.shape = 4;
            for (uint32_t i = 0; i < pointCount; ++i)
            {
                const uint8_t* pt = p + cb::header::kStride + i * cb::point::kStride;
                clip.values.push_back(LenOf(U8(pt, cb::point::kXUnit), F32(pt, cb::point::kX), vp).value_or(Len{}));
                clip.values.push_back(LenOf(U8(pt, cb::point::kYUnit), F32(pt, cb::point::kY), vp).value_or(Len{}));
            }
            break;
        case cb::shape::kPath:
            clip.shape = 5;
            clip.commands.resize(commandCount);
            if (commandCount) std::memcpy(clip.commands.data(), p + commandsAt, commandCount * 4);
            clip.path.assign(reinterpret_cast<char const*>(p + commandsAt + commandCount * 4), pathBytes);
            break;
        default: clip.shape = 0; break;
        }
        return clip;
    }

    namespace nb = mason_nine_slice_buffer;

    // The 9-slice buffer as CssMask's border image.
    inline std::optional<mason_cssmask::NineSlice> DecodeNineSlice(uint8_t const* p, size_t size, mason_cssmask::Loader const& load, Viewport const& vp)
    {
        const size_t imageAt = nb::header::kStride + 12 * nb::value::kStride;
        if (!p || size < imageAt) return std::nullopt;
        const uint32_t imageBytes = U32(p, nb::header::kImageBytes);
        if (imageAt + imageBytes > size) return std::nullopt;
        mason_cssmask::NineSlice nine;
        auto side = [&](int i) { return p + nb::header::kStride + i * nb::value::kStride; };
        for (int i = 0; i < 4; ++i)
        {
            const uint8_t* s = side(i);
            const float v = F32(s, nb::value::kValue);
            const bool number = U8(s, nb::value::kKind) == nb::kind::kNumber;
            nine.slice[i] = number ? v : v * 100.0f;
            nine.slicePct[i] = !number;

            const uint8_t* w = side(4 + i);
            switch (U8(w, nb::value::kKind))
            {
            case nb::kind::kAuto: nine.widthKind[i] = 2; break;
            case nb::kind::kNumber: nine.widthKind[i] = 0; nine.width[i] = { F32(w, nb::value::kValue), 0.0f }; break;
            default: nine.widthKind[i] = 1; nine.width[i] = LenOf(U8(w, nb::value::kUnit), F32(w, nb::value::kValue), vp).value_or(mason_cssmask::Len{}); break;
            }

            const uint8_t* o = side(8 + i);
            const bool multiple = U8(o, nb::value::kKind) == nb::kind::kNumber;
            nine.outsetKind[i] = multiple ? 0 : 1;
            nine.outset[i] = multiple ? F32(o, nb::value::kValue) : Dips(U8(o, nb::value::kUnit), F32(o, nb::value::kValue), vp);
        }
        auto repeat = [](uint8_t r)
        {
            switch (r)
            {
            case nb::repeat::kRepeat: return static_cast<int>(mason_cssmask::RepeatTile);
            case nb::repeat::kRound: return static_cast<int>(mason_cssmask::Round);
            case nb::repeat::kSpace: return static_cast<int>(mason_cssmask::Space);
            default: return static_cast<int>(mason_cssmask::Stretch);
            }
        };
        nine.fill = U8(p, nb::header::kFill) != 0;
        nine.repeatX = repeat(U8(p, nb::header::kRepeatX));
        nine.repeatY = repeat(U8(p, nb::header::kRepeatY));
        nine.luminance = U8(p, nb::header::kLuminance) != 0;
        auto image = Decode(p + imageAt, imageBytes, load, vp, true);
        if (!image.spec.layers.empty()) nine.image = std::move(image.spec.layers.front().image);
        return nine;
    }
}
