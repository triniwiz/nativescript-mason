#pragma once
// Element geometry for getBoundingClientRect and offset*, in DIPs.
#include <array>
#include <cmath>
#include <cstdio>
#include <string>
#include <vector>
#include <winrt/NativeScript.Mason.h>
#include "Node.h"
#include "Positioning.h"
#include "ScrollHost.h"
#include "Space.h"
#include "Text.h"

namespace mason_geometry
{
    namespace mux = winrt::xaml;
    namespace muxc = winrt::xaml::Controls;
    namespace nsm = winrt::NativeScript::Mason;
    using winrt::Windows::Foundation::Rect;

    inline void Append(std::string& out, float value)
    {
        char text[32];
        std::snprintf(text, sizeof(text), out.empty() ? "%.4g" : " %.4g", value);
        if (std::abs(value) >= 1000.0f) std::snprintf(text, sizeof(text), out.empty() ? "%.2f" : " %.2f", value);
        out += text;
    }

    inline nsm::implementation::Node* NodeOf(mux::UIElement const& element)
    {
        auto mason = element ? element.try_as<nsm::IMasonElement>() : nullptr;
        auto node = mason ? mason.Node() : nullptr;
        return node ? winrt::get_self<nsm::implementation::Node>(node) : nullptr;
    }

    inline bool IsUndisplayed(mux::UIElement const& element)
    {
        auto* node = NodeOf(element);
        if (!node) return false;
        uint32_t size = 0;
        const uint8_t* style = node->StyleData(size);
        int32_t display = 1;
        if (style && size >= 4) std::memcpy(&display, style, 4);
        return display == 0 || style && size > mason_style_keys::kDisplayMode && style[mason_style_keys::kDisplayMode] == mason_style_keys::kDisplayModeContents;
    }

    // The text that draws an inline element, or the element's own box: a scroller stands for its content.
    struct Place
    {
        mux::FrameworkElement box{ nullptr };
        nsm::Text inlined{ nullptr };
    };

    inline Place PlaceOf(mux::UIElement const& element)
    {
        Place place;
        if (auto text = element.try_as<nsm::Text>())
        {
            auto* impl = winrt::get_self<nsm::implementation::Text>(text);
            auto* host = impl->TopHost();
            if (host && host != impl)
            {
                place.box = host->get_strong().as<mux::FrameworkElement>();
                place.inlined = text;
                return place;
            }
        }
        if (auto sv = mason_scroll::ScrollerOf(element)) place.box = sv;
        else place.box = element.try_as<mux::FrameworkElement>();
        return place;
    }

    inline std::string ClientRects(mux::UIElement const& element)
    {
        std::string out;
        if (!element) return out;
        const Place place = PlaceOf(element);
        if (!place.box || !place.box.IsLoaded() || IsUndisplayed(element)) return out;
        place.box.UpdateLayout();
        std::vector<Rect> rects;
        if (place.inlined) rects = winrt::get_self<nsm::implementation::Text>(place.box.as<nsm::Text>())->InlineRects(place.inlined);
        else rects.push_back({ 0.0f, 0.0f, static_cast<float>(place.box.ActualWidth()), static_cast<float>(place.box.ActualHeight()) });
        for (auto const& rect : rects)
        {
            const Rect at = mason_space::InWindow(place.box, rect);
            for (float value : { at.X, at.Y, at.Width, at.Height }) Append(out, value);
        }
        return out;
    }

    // Where a sticky box is held from its place.
    inline winrt::Windows::Foundation::Point HeldBy(mux::UIElement const& element)
    {
        auto* link = mason_position::FindLink(element);
        if (!link || !link->sticky) return { 0.0f, 0.0f };
        auto offset = mason_position::PartsOf(element).offset;
        if (!offset) return { 0.0f, 0.0f };
        return { static_cast<float>(offset.X()), static_cast<float>(offset.Y()) };
    }

    // left and top from the padding edge of `ancestor` (or the outermost Mason element), width and height, then the borders
    // and the paddings (top, right, bottom, left), before transforms and scrolling.
    inline std::string OffsetBox(mux::UIElement const& element, mux::UIElement const& ancestor)
    {
        if (!element) return {};
        const Place place = PlaceOf(element);
        if (!place.box) return {};
        place.box.UpdateLayout();
        Rect box{ 0.0f, 0.0f, static_cast<float>(place.box.ActualWidth()), static_cast<float>(place.box.ActualHeight()) };
        if (place.inlined) box = winrt::get_self<nsm::implementation::Text>(place.box.as<nsm::Text>())->InlineBounds(place.inlined);
        const auto until = ancestor ? PlaceOf(ancestor).box : nullptr;
        mux::FrameworkElement at = place.box;
        mux::FrameworkElement edge{ nullptr };
        while (at && at != until)
        {
            const auto slot = muxc::Primitives::LayoutInformation::GetLayoutSlot(at);
            const auto held = HeldBy(at);
            mux::FrameworkElement parent = mason_position::HostedParentOf(at);
            if (!parent) parent = at.Parent().try_as<mux::FrameworkElement>();
            // A scrolled element is at the start of what its scroller holds.
            auto sv = parent ? parent.try_as<muxc::ScrollViewer>() : nullptr;
            if (!sv)
            {
                const bool isMason = parent && parent.try_as<nsm::IMasonElement>();
                if (!isMason && !until) break;
                box.X += slot.X + held.X;
                box.Y += slot.Y + held.Y;
            }
            at = parent;
            edge = sv ? sv.Content().try_as<mux::FrameworkElement>() : at;
        }
        std::array<float, 8> sides{};
        if (auto* node = NodeOf(edge))
        {
            float left = 0.0f, top = 0.0f, right = 0.0f, bottom = 0.0f;
            node->Borders(left, top, right, bottom);
            box.X -= left;
            box.Y -= top;
        }
        if (auto* node = NodeOf(element))
        {
            float left = 0.0f, top = 0.0f, right = 0.0f, bottom = 0.0f;
            float allLeft = 0.0f, allTop = 0.0f, allRight = 0.0f, allBottom = 0.0f;
            node->Borders(left, top, right, bottom);
            node->ContentInsets(allLeft, allTop, allRight, allBottom);
            sides = { top, right, bottom, left, allTop - top, allRight - right, allBottom - bottom, allLeft - left };
        }
        std::string out;
        for (float value : { box.X, box.Y, box.Width, box.Height }) Append(out, value);
        for (float value : sides) Append(out, value);
        return out;
    }
}
