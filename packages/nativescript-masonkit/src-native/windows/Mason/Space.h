#pragma once
// 3D transforms. mason-core maps the plane of each box in its parent's; a Matrix3DProjection draws
// it there, and XAML hit tests through it.
#include <algorithm>
#include <array>
#include <cmath>
#include <cstring>
#include <optional>
#include <string>
#include <winrt/NativeScript.Mason.h>
#include "CssSteps.h"
#include "Node.h"
#include "Positioning.h"
#include "StyleKeys.h"
#include "VisualState.h"

namespace mason_space
{
    namespace mux = winrt::xaml;
    namespace muxc = winrt::xaml::Controls;
    namespace muxm = winrt::xaml::Media;
    namespace nsm = winrt::NativeScript::Mason;
    using winrt::Windows::Foundation::Point;
    using winrt::Windows::Foundation::Rect;

    // Row-major, (x, y, 1) to homogeneous coordinates.
    using Map = std::array<float, 9>;

    enum : uint32_t { kIs3d = 1, kHidden = 2, kIn3d = 4 };

    // Out of sight, for a box that shows its hidden back.
    inline constexpr float kAway = 1.0e6f;

    struct State
    {
        std::string css;
        float em{ 16.0f };
        float rem{ 16.0f };
        // The size its percentages were last resolved against.
        float width{ -1.0f };
        float height{ -1.0f };
        std::optional<Map> map;
        bool hidden{ false };
        bool ordered{ false };
        muxm::Matrix3DProjection projection{ nullptr };
    };

    // Whether anything has been in 3D: without it no box asks for its place.
    inline bool& Used()
    {
        thread_local bool used = false;
        return used;
    }

    inline nsm::implementation::Node* NodeOf(mux::UIElement const& element)
    {
        auto mason = element ? element.try_as<nsm::IMasonElement>() : nullptr;
        auto node = mason ? mason.Node() : nullptr;
        return node ? winrt::get_self<nsm::implementation::Node>(node) : nullptr;
    }

    inline uint8_t Bits(nsm::implementation::Node const& node)
    {
        uint32_t size = 0;
        const uint8_t* style = node.StyleData(size);
        return style && size > mason_style_keys::kSpace3d ? style[mason_style_keys::kSpace3d] : 0;
    }

    inline bool Preserves(nsm::implementation::Node const& node)
    {
        return (Bits(node) & mason_style_keys::kSpacePreserve) != 0;
    }

    // The children of a turned box have to be placed again, though their own style is as it was.
    inline void ChildrenChanged(mux::UIElement const& element)
    {
        auto* node = NodeOf(element);
        if (!node || !Preserves(*node)) return;
        element.InvalidateArrange();
        if (auto panel = element.try_as<muxc::Panel>())
        {
            for (auto const& child : panel.Children()) ChildrenChanged(child);
        }
    }

    inline void Changed(mux::UIElement const& element)
    {
        if (auto parent = muxm::VisualTreeHelper::GetParent(element).try_as<mux::UIElement>()) parent.InvalidateArrange();
        element.InvalidateArrange();
        ChildrenChanged(element);
    }

    inline void StyleChanged(mux::UIElement const& element)
    {
        auto* node = NodeOf(element);
        if (!node) return;
        uint32_t size = 0;
        const uint8_t* style = node->StyleData(size);
        float perspective = 0.0f;
        if (style && size > mason_style_keys::kPerspective + 4) std::memcpy(&perspective, style + mason_style_keys::kPerspective, 4);
        if (perspective > 0.0f || Preserves(*node)) Used() = true;
        if (Used()) Changed(element);
    }

    // The 2D transform, about the element's transform origin.
    inline void Apply2d(mux::UIElement const& element, State const& state, float width, float height)
    {
        float m[6]{};
        const auto [vw, vh] = mason_steps::ViewportFor(element, state.css);
        if (state.css.empty() || !mason_css_transform_affine(state.css.c_str(), width, height, state.em, state.rem, vw, vh, m))
        {
            mason_position::SetCssTransform(element, nullptr);
            return;
        }
        const muxm::Matrix matrix{ m[0], m[1], m[2], m[3], m[4], m[5] };
        if (mason_position::UpdateCssMatrix(element, matrix)) return;
        muxm::MatrixTransform transform;
        transform.Matrix(matrix);
        mason_position::SetCssTransform(element, transform);
    }

    // The element's CSS transform, as written.
    inline void SetTransform(mux::UIElement const& element, std::string css, float width, float height, float em, float rem)
    {
        auto* node = NodeOf(element);
        if (!node)
        {
            Apply2d(element, State{ std::move(css), em, rem }, width, height);
            return;
        }
        if (!node->Space)
        {
            if (css.empty()) return;
            node->Space = std::make_shared<State>();
        }
        auto& state = *node->Space;
        const auto [vw, vh] = mason_steps::ViewportFor(element, css);
        if (mason_node_set_transform(node->MasonPtr(), node->NodePtr(), css.c_str(), em, rem, vw, vh, 1.0f)) Used() = true;
        const bool has = !css.empty();
        if (((Bits(*node) & mason_style_keys::kSpaceTransformed) != 0) != has)
        {
            mason_style_prepare_mut_ptr(node->MasonPtr(), node->NodePtr())[mason_style_keys::kSpace3d] ^= static_cast<uint8_t>(mason_style_keys::kSpaceTransformed);
        }
        state.css = std::move(css);
        state.em = em;
        state.rem = rem;
        state.width = width;
        state.height = height;
        // One that is mapped keeps its map until it is placed again.
        if (!state.map) Apply2d(element, state, width, height);
        if (Used()) Changed(element);
    }

    inline muxm::Media3D::Matrix3D Matrix(Map const& m)
    {
        return { m[0], m[3], 0.0, m[6], m[1], m[4], 0.0, m[7], 0.0, 0.0, 1.0, 0.0, m[2], m[5], 0.0, m[8] };
    }

    // Call once `element` is arranged at `width` x `height`; `drawn` is it, or the scroller around it.
    inline void Place(mux::UIElement const& drawn, nsm::Node const& mason, float width, float height)
    {
        auto* node = mason ? winrt::get_self<nsm::implementation::Node>(mason) : nullptr;
        if (!node) return;
        if (!Used())
        {
            // Percentages are of the size it has now.
            auto* state = node->Space.get();
            if (!state || (state->width == width && state->height == height) || state->css.find('%') == std::string::npos) return;
            state->width = width;
            state->height = height;
            Apply2d(drawn, *state, width, height);
            return;
        }
        std::array<float, 11> placed{};
        const bool any = mason_node_placed_in_3d(node->MasonPtr(), node->NodePtr(), placed.data());
        if (!any && !node->Space) return;
        if (!node->Space) node->Space = std::make_shared<State>();
        auto& state = *node->Space;
        const uint32_t flags = any ? static_cast<uint32_t>(placed[0]) : 0;
        const bool wasMapped = state.map.has_value();
        if (flags & kIs3d)
        {
            Map map;
            std::copy_n(placed.begin() + 2, 9, map.begin());
            state.map = map;
        }
        else
        {
            state.map.reset();
        }
        if (state.map && !wasMapped) mason_position::SetCssTransform(drawn, nullptr);
        else if (!state.map && (wasMapped || state.width != width || state.height != height)) Apply2d(drawn, state, width, height);
        state.width = width;
        state.height = height;
        state.hidden = (flags & kHidden) != 0;
        if (state.map || state.hidden)
        {
            Map m = state.map.value_or(Map{ 1, 0, 0, 0, 1, 0, 0, 0, 1 });
            if (state.hidden)
            {
                m[2] += kAway * m[8];
                m[0] += kAway * m[6];
                m[1] += kAway * m[7];
            }
            const bool fresh = !state.projection;
            if (fresh) state.projection = muxm::Matrix3DProjection();
            state.projection.ProjectionMatrix(Matrix(m));
            if (fresh) drawn.Projection(state.projection);
        }
        else if (state.projection)
        {
            drawn.Projection(nullptr);
            state.projection = nullptr;
        }
        const bool ordered = (flags & kIn3d) != 0;
        if (!ordered && !state.ordered) return;
        uint32_t size = 0;
        const uint8_t* style = node->StyleData(size);
        int32_t z = 0;
        if (style && size > mason_style_keys::kZIndex + 4) std::memcpy(&z, style + mason_style_keys::kZIndex, 4);
        if (ordered)
        {
            const float quarters = std::clamp(std::round(placed[1] * 4.0f), -20000.0f, 20000.0f);
            z = static_cast<int32_t>(quarters) * 40 + std::clamp(z, -19, 19);
        }
        state.ordered = ordered;
        if (muxc::Canvas::GetZIndex(drawn) != z) muxc::Canvas::SetZIndex(drawn, z);
    }

    inline Map Mul(Map const& a, Map const& b)
    {
        Map out{};
        for (size_t row = 0; row < 3; ++row)
            for (size_t col = 0; col < 3; ++col)
                for (size_t k = 0; k < 3; ++k) out[row * 3 + col] += a[row * 3 + k] * b[k * 3 + col];
        return out;
    }

    inline Map AffineOf(muxm::GeneralTransform const& transform)
    {
        const Point o = transform.TransformPoint({ 0.0f, 0.0f }), x = transform.TransformPoint({ 1.0f, 0.0f }), y = transform.TransformPoint({ 0.0f, 1.0f });
        return { x.X - o.X, y.X - o.X, o.X, x.Y - o.Y, y.Y - o.Y, o.Y, 0.0f, 0.0f, 1.0f };
    }

    // The bounds in the window of a rectangle in `element`.
    inline Rect InWindow(mux::UIElement const& element, Rect const& rect)
    {
        if (!Used()) return element.TransformToVisual(nullptr).TransformBounds(rect);
        Map to{ 1, 0, 0, 0, 1, 0, 0, 0, 1 };
        mux::UIElement at = element;
        while (at)
        {
            mux::UIElement mapped = at;
            const Map* map = nullptr;
            for (; mapped; mapped = muxm::VisualTreeHelper::GetParent(mapped).try_as<mux::UIElement>())
            {
                mux::UIElement held = mapped;
                if (auto sv = mapped.try_as<muxc::ScrollViewer>()) held = sv.Content().try_as<mux::UIElement>();
                auto* node = NodeOf(held);
                if (node && node->Space && node->Space->map && node->Space->projection)
                {
                    // A scroller carries the map of what it scrolls.
                    if (held == mapped && mapped.Projection() != node->Space->projection) continue;
                    map = &*node->Space->map;
                    break;
                }
            }
            if (!map)
            {
                to = Mul(AffineOf(at.TransformToVisual(nullptr)), to);
                break;
            }
            if (mapped != at) to = Mul(AffineOf(at.TransformToVisual(mapped)), to);
            to = Mul(*map, to);
            const auto offset = mapped.ActualOffset();
            to = Mul(Map{ 1, 0, offset.x, 0, 1, offset.y, 0, 0, 1 }, to);
            at = muxm::VisualTreeHelper::GetParent(mapped).try_as<mux::UIElement>();
        }
        float left = 0.0f, top = 0.0f, right = 0.0f, bottom = 0.0f;
        for (int corner = 0; corner < 4; ++corner)
        {
            const float x = rect.X + (corner & 1 ? rect.Width : 0.0f), y = rect.Y + (corner & 2 ? rect.Height : 0.0f);
            const float w = to[6] * x + to[7] * y + to[8];
            const float px = (to[0] * x + to[1] * y + to[2]) / w, py = (to[3] * x + to[4] * y + to[5]) / w;
            left = corner ? (std::min)(left, px) : px;
            right = corner ? (std::max)(right, px) : px;
            top = corner ? (std::min)(top, py) : py;
            bottom = corner ? (std::max)(bottom, py) : py;
        }
        return { left, top, right - left, bottom - top };
    }
}
