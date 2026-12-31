#include "pch.h"
#include "Viewport.h"
#include "Aria.h"
#include "Events.h"
#include "Li.h"
#include "Node.h"
#include "PanelCore.h"
#include "Text.h"
#include <array>
#include <cmath>
#include <unordered_map>

namespace
{
    namespace nsm = winrt::NativeScript::Mason;
    namespace mux = winrt::xaml;
    namespace muxc = winrt::xaml::Controls;
    using winrt::Windows::Foundation::IInspectable;

    constexpr auto kViewport = L"mason:viewport";

    struct State
    {
        winrt::weak_ref<mux::FrameworkElement> element;
        float top{ 0.0f };
        float bottom{ 0.0f };
        std::array<float, 4> last{ -1.0f, -1.0f, -1.0f, -1.0f };
        bool requested{ false };
        winrt::event_token layout{};
    };

    std::unordered_map<void*, State>& States()
    {
        static auto* states = new std::unordered_map<void*, State>();
        return *states;
    }

    State* Find(mux::UIElement const& element)
    {
        auto& states = States();
        auto it = states.find(winrt::get_abi(element.as<winrt::Windows::Foundation::IUnknown>()));
        return it == states.end() || !it->second.element.get() ? nullptr : &it->second;
    }

    void Append(std::wstring& out, float value)
    {
        wchar_t text[32];
        swprintf_s(text, L" %.2f", value);
        out += text;
    }

    // False when children were added or removed since the last layout.
    bool AppendBoxes(mux::UIElement const& element, nsm::implementation::Node* node, std::wstring& out)
    {
        std::vector<std::array<float, 4>> boxes;
        node->ChildBoxes(boxes);
        size_t next = 0;
        for (auto const& child : element.as<muxc::Panel>().Children())
        {
            const bool visible = child.Visibility() != mux::Visibility::Collapsed;
            if (visible && !child.try_as<nsm::IMasonElement>() && (mason_position::AsLayer(child) || mason_filter::AsHost(child))) continue;
            if (visible && next == boxes.size()) return false;
            const auto box = visible ? boxes[next++] : std::array<float, 4>{};
            for (float value : box) Append(out, value);
        }
        return next == boxes.size();
    }

    void Check(mux::UIElement const& element)
    {
        auto* state = Find(element);
        if (!state) return;
        auto* node = winrt::get_self<nsm::implementation::Node>(element.as<nsm::IMasonElement>().Node());
        const auto size = node->LayoutSize();
        const std::array<float, 4> now{ state->top, state->bottom, size.Width, size.Height };
        auto differs = [&](size_t from)
        {
            for (size_t i = from; i < now.size(); ++i)
            {
                if (std::abs(now[i] - state->last[i]) > 0.05f) return true;
            }
            return false;
        };
        if (!state->requested && !differs(0)) return;
        std::wstring data;
        for (float value : now) Append(data, value);
        if ((state->requested || differs(2)) && !AppendBoxes(element, node, data)) return;
        state->requested = false;
        state->last = now;
        mason_events::Dispatch(element, kViewport, false, winrt::hstring{ std::wstring_view(data).substr(1) });
    }

    mux::DependencyProperty const& PositionProperty()
    {
        static const mux::DependencyProperty position = mux::DependencyProperty::RegisterAttached(L"MasonListPosition",
            winrt::xaml_typename<IInspectable>(), winrt::xaml_typename<nsm::Mason>(), mux::PropertyMetadata{ nullptr });
        return position;
    }
}

namespace mason_viewport
{
    void Watch(mux::UIElement const& element)
    {
        auto fe = element.try_as<mux::FrameworkElement>();
        if (!fe || !element.try_as<muxc::Panel>() || Find(element)) return;
        auto& states = States();
        std::erase_if(states, [](auto const& entry) { return !entry.second.element.get(); });
        auto& state = states[winrt::get_abi(element.as<winrt::Windows::Foundation::IUnknown>())];
        state = {};
        state.element = winrt::make_weak(fe);
        fe.EffectiveViewportChanged([](mux::FrameworkElement const& sender, mux::EffectiveViewportChangedEventArgs const& args)
        {
            auto* state = Find(sender);
            if (!state) return;
            const auto view = args.EffectiveViewport();
            const bool seen = view.Width > 0.0f && view.Height > 0.0f;
            state->top = seen ? view.Y : 0.0f;
            state->bottom = seen ? view.Y + view.Height : 0.0f;
            Check(sender);
        });
        fe.SizeChanged([](winrt::Windows::Foundation::IInspectable const& sender, auto&&) { Check(sender.as<mux::UIElement>()); });
    }

    void Request(mux::UIElement const& element)
    {
        auto* state = Find(element);
        if (!state) return;
        state->requested = true;
        element.InvalidateArrange();
        if (state->layout) return;
        auto fe = element.as<mux::FrameworkElement>();
        state->layout = fe.LayoutUpdated([weak = winrt::make_weak(fe)](auto&&, auto&&)
        {
            auto fe = weak.get();
            auto* state = fe ? Find(fe) : nullptr;
            if (!state) return;
            if (state->requested) Check(fe);
            // The answer may have asked again.
            state = Find(fe);
            if (state && !state->requested) fe.LayoutUpdated(std::exchange(state->layout, {}));
        });
    }

    void SetListPosition(mux::UIElement const& element, int32_t position, int32_t count)
    {
        if (!element) return;
        mason_aria::SetPosition(element, position, count);
        if (ListPosition(element) == position) return;
        element.SetValue(PositionProperty(), position > 0 ? winrt::box_value(position) : nullptr);
        if (auto text = element.try_as<nsm::Text>()) winrt::get_self<nsm::implementation::Text>(text)->RefreshMarker();
        else if (auto item = element.try_as<nsm::Li>()) winrt::get_self<nsm::implementation::Li>(item)->RefreshMarker();
    }

    int32_t ListPosition(mux::UIElement const& element)
    {
        return winrt::unbox_value_or<int32_t>(element.GetValue(PositionProperty()), 0);
    }
}
