#pragma once

#include <algorithm>
#include <cstring>

#include "Decoration.h"
#include "RoundedMask.h"
#include "StyleKeys.h"
#include "VisualState.h"

// CSS outline: a composition layer around the element's box, drawn with the border's painter.
namespace mason_outline
{
    namespace mux = winrt::xaml;

    inline constexpr uint32_t kUnsetColor = 0xDEADBEEF;
    inline constexpr uint32_t kFocusColor = 0xFF005FCC;

    struct Outline
    {
        float width{ 0.0f };
        // How far the outer edge lies outside the border box.
        float reach{ 0.0f };
        uint32_t color{ 0 };
        int8_t style{ 0 };

        bool Drawn() const { return width > 0.0f && style > 1 && (color >> 24) != 0; }
    };

    template <typename CurrentColor>
    Outline Read(const uint8_t* data, uint32_t size, float width, float height, CurrentColor currentColor)
    {
        namespace sk = mason_style_keys;
        Outline o;
        if (size <= sk::kOutlineStyle) return o;
        const auto style = static_cast<int8_t>(data[sk::kOutlineStyle]);
        if (style == 0 || style == sk::kOutlineStyleNone) return o;
        const bool isAuto = style == sk::kOutlineStyleAuto;
        float offset = 0.0f;
        std::memcpy(&o.width, data + sk::kOutlineWidth, 4);
        std::memcpy(&offset, data + sk::kOutlineOffset, 4);
        std::memcpy(&o.color, data + sk::kOutlineColor, 4);
        if (o.color == kUnsetColor) o.color = isAuto ? kFocusColor : currentColor();
        o.style = isAuto ? 4 : style;
        // Never smaller than the ring itself, however negative the offset.
        const float least = -(std::max)(0.0f, (std::min)(width, height) / 2.0f - o.width);
        o.reach = (std::max)(offset, least) + o.width;
        return o;
    }

    // The box's corners grown by `by`; a square corner stays square.
    inline mason_shape::Radii Grown(mason_shape::Radii r, float by)
    {
        for (int i = 0; i < 4; ++i)
        {
            r.x[i] = r.x[i] > 0.0f ? (std::max)(0.0f, r.x[i] + by) : 0.0f;
            r.y[i] = r.y[i] > 0.0f ? (std::max)(0.0f, r.y[i] + by) : 0.0f;
        }
        return r;
    }

    // `clip`, which cuts the element off at its box, opened up where the outline draws.
    inline winrt::com_ptr<ID2D1Geometry> Unclipped(winrt::com_ptr<ID2D1Geometry> const& clip, Outline const& o, float width, float height,
        mason_shape::Radii const& radii)
    {
        auto* factory = mason_shape::Factory();
        auto edge = [&](float by)
        {
            winrt::com_ptr<ID2D1Geometry> out;
            if (auto path = mason_shape::Path(factory, D2D1::RectF(-by, -by, width + by, height + by), Grown(radii, by))) out = path.as<ID2D1Geometry>();
            return out;
        };
        auto outer = edge(o.reach), inner = edge(o.reach - o.width);
        auto ring = mason_mask::Combine(factory, outer.get(), inner.get(), D2D1_COMBINE_MODE_EXCLUDE);
        auto both = mason_mask::Combine(factory, clip.get(), ring.get(), D2D1_COMBINE_MODE_UNION);
        return both ? both : clip;
    }

    inline void Draw(mux::UIElement const& element, Outline const& o, float width, float height, mason_shape::Radii const& radii, float scale,
        mason_visual::AppliedState& state)
    {
        auto comp = o.Drawn() && width > 0.0f && height > 0.0f ? mason_deco::CompositorFor(element) : nullptr;
        if (!comp)
        {
            if (state.outlineSprite) mason_deco::SetLayer(element, L"mason-outline", nullptr);
            state.outlineSprite = nullptr;
            return;
        }
        mason_mask::Border border;
        border.width.fill(o.width);
        border.color.fill(o.color);
        border.style.fill(o.style);
        border.radii = Grown(radii, o.reach);
        const float w = width + o.reach * 2.0f, h = height + o.reach * 2.0f;
        auto brush = mason_mask::BorderBrush(comp, border, w, h, scale);
        if (!brush) return;
        if (!state.outlineSprite)
        {
            state.outlineSprite = comp.CreateSpriteVisual();
            mason_deco::SetLayer(element, L"mason-outline", state.outlineSprite);
        }
        state.outlineSprite.Brush(brush);
        state.outlineSprite.Offset({ -o.reach, -o.reach, 0.0f });
        state.outlineSprite.Size({ w, h });
    }
}
