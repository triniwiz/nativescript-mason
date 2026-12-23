#include "pch.h"
#include "Hover.h"
#include "Aria.h"
#include "Events.h"
#include "Text.h"
#include <chrono>
#include <string_view>
#include <unordered_map>

namespace
{
    namespace nsm = winrt::NativeScript::Mason;
    namespace mux = winrt::xaml;
    namespace muxc = winrt::xaml::Controls;
    namespace muxi = winrt::xaml::Input;
    using winrt::Windows::Foundation::IInspectable;

    struct State
    {
        winrt::weak_ref<mux::UIElement> element;
        winrt::hstring cursor;
        winrt::hstring title;
        bool follows{ false };
        // For a Text that follows the pointer: the element its tooltip is for.
        winrt::weak_ref<mux::UIElement> titled;
        muxc::ToolTip tip{ nullptr };
        winrt::xaml_dispatching::DispatcherQueueTimer timer{ nullptr };
    };

    void* KeyOf(IInspectable const& element)
    {
        return winrt::get_abi(element.as<winrt::Windows::Foundation::IUnknown>());
    }

    std::unordered_map<void*, State>& States()
    {
        static auto* states = new std::unordered_map<void*, State>();
        return *states;
    }

    State* Find(mux::UIElement const& element)
    {
        auto& states = States();
        auto it = states.find(KeyOf(element));
        if (it == states.end()) return nullptr;
        if (!it->second.element.get())
        {
            states.erase(it);
            return nullptr;
        }
        return &it->second;
    }

    State& Ensure(mux::UIElement const& element)
    {
        if (auto* state = Find(element)) return *state;
        auto& state = States()[KeyOf(element)];
        state.element = winrt::make_weak(element);
        return state;
    }

    // An input's control covers it.
    mux::UIElement TargetOf(mux::UIElement const& element)
    {
        if (!element.try_as<nsm::Input>() && !element.try_as<nsm::TextArea>()) return element;
        auto children = element.as<muxc::Panel>().Children();
        return children.Size() ? children.GetAt(0) : element;
    }

    nsm::Text HostOf(mux::UIElement const& element)
    {
        auto text = element.try_as<nsm::Text>();
        auto* host = text ? winrt::get_self<nsm::implementation::Text>(text)->TopHost() : nullptr;
        return host ? host->get_strong().as<nsm::Text>() : nullptr;
    }

#ifndef NS_XAML_UWP
    using Shape = winrt::Microsoft::UI::Input::InputSystemCursorShape;

    Shape ShapeOf(std::wstring_view name)
    {
        static const std::unordered_map<std::wstring_view, Shape> shapes{
            { L"pointer", Shape::Hand },
            { L"grab", Shape::Hand },
            { L"text", Shape::IBeam },
            { L"vertical-text", Shape::IBeam },
            { L"crosshair", Shape::Cross },
            { L"cell", Shape::Cross },
            { L"help", Shape::Help },
            { L"wait", Shape::Wait },
            { L"progress", Shape::AppStarting },
            { L"not-allowed", Shape::UniversalNo },
            { L"no-drop", Shape::UniversalNo },
            { L"move", Shape::SizeAll },
            { L"grabbing", Shape::SizeAll },
            { L"all-scroll", Shape::SizeAll },
            { L"n-resize", Shape::SizeNorthSouth },
            { L"s-resize", Shape::SizeNorthSouth },
            { L"ns-resize", Shape::SizeNorthSouth },
            { L"row-resize", Shape::SizeNorthSouth },
            { L"e-resize", Shape::SizeWestEast },
            { L"w-resize", Shape::SizeWestEast },
            { L"ew-resize", Shape::SizeWestEast },
            { L"col-resize", Shape::SizeWestEast },
            { L"ne-resize", Shape::SizeNortheastSouthwest },
            { L"sw-resize", Shape::SizeNortheastSouthwest },
            { L"nesw-resize", Shape::SizeNortheastSouthwest },
            { L"nw-resize", Shape::SizeNorthwestSoutheast },
            { L"se-resize", Shape::SizeNorthwestSoutheast },
            { L"nwse-resize", Shape::SizeNorthwestSoutheast },
        };
        auto it = shapes.find(name);
        return it == shapes.end() ? Shape::Arrow : it->second;
    }

    void SetCursors(mux::DependencyObject const& element, winrt::Microsoft::UI::Input::InputCursor const& cursor)
    {
        if (auto shown = element.try_as<winrt::Microsoft::UI::Xaml::IUIElementProtected>()) shown.ProtectedCursor(cursor);
        using mux::Media::VisualTreeHelper;
        for (int32_t i = VisualTreeHelper::GetChildrenCount(element) - 1; i >= 0; --i) SetCursors(VisualTreeHelper::GetChild(element, i), cursor);
    }

    // The parts of an input's control set their own cursor.
    void CoverInput(mux::UIElement const& input)
    {
        auto* state = Find(input);
        if (!state) return;
        winrt::Microsoft::UI::Input::InputCursor cursor{ nullptr };
        if (!state->cursor.empty()) cursor = winrt::Microsoft::UI::Input::InputSystemCursor::Create(ShapeOf(state->cursor));
        SetCursors(input, cursor);
    }

    void ShowCursor(mux::UIElement const& element, winrt::hstring const& name)
    {
        winrt::Microsoft::UI::Input::InputCursor cursor{ nullptr };
        if (!name.empty()) cursor = winrt::Microsoft::UI::Input::InputSystemCursor::Create(ShapeOf(name));
        element.as<winrt::Microsoft::UI::Xaml::IUIElementProtected>().ProtectedCursor(cursor);
    }
#else
    void CoverInput(mux::UIElement const&) {}
    void ShowCursor(mux::UIElement const&, winrt::hstring const&) {}
#endif

    void CloseTip(State& state)
    {
        if (state.timer) state.timer.Stop();
        if (state.tip) state.tip.IsOpen(false);
        state.tip = nullptr;
        state.titled = {};
    }

    void OpenTip(nsm::Text const& host, State& state, mux::UIElement const& element, winrt::hstring const& title)
    {
        CloseTip(state);
        state.titled = winrt::make_weak(element);
        state.tip = muxc::ToolTip();
        state.tip.Content(winrt::box_value(title));
        if (element != host) state.tip.PlacementRect(winrt::get_self<nsm::implementation::Text>(host)->InlineBounds(element.as<nsm::Text>()));
        muxc::ToolTipService::SetToolTip(host, state.tip);
        if (!state.timer)
        {
            state.timer = winrt::ns_xaml::DispatcherQueueOf(host).CreateTimer();
            state.timer.IsRepeating(false);
            state.timer.Interval(std::chrono::milliseconds(600));
            state.timer.Tick([weak = winrt::make_weak(host)](auto&&, auto&&)
            {
                auto host = weak.get();
                auto* state = host ? Find(host) : nullptr;
                if (state && state->tip) state->tip.IsOpen(true);
            });
        }
        state.timer.Start();
    }

    void OnMoved(IInspectable const& sender, muxi::PointerRoutedEventArgs const& e)
    {
        auto host = sender.as<nsm::Text>();
        auto hit = winrt::get_self<nsm::implementation::Text>(host)->InlineElementAt(e.GetCurrentPoint(host).Position());
        winrt::hstring cursor, title;
        mux::UIElement titled{ nullptr };
        for (IInspectable at = hit ? hit : IInspectable(host); at; at = mason_events::ParentOf(at))
        {
            auto element = at.try_as<mux::UIElement>();
            auto* state = element ? Find(element) : nullptr;
            if (state && cursor.empty()) cursor = state->cursor;
            // A box shows its own.
            if (state && title.empty() && !state->title.empty() && element.try_as<nsm::Text>())
            {
                title = state->title;
                titled = element;
            }
            if (element == host) break;
        }
        auto* state = Find(host);
        if (!state) return;
        ShowCursor(host, cursor);
        if (state->titled.get() == titled) return;
        if (titled) OpenTip(host, *state, titled, title);
        else CloseTip(*state);
    }

    void Apply(mux::UIElement const& element, State& state)
    {
        auto target = TargetOf(element);
        if (target == element) ShowCursor(target, state.cursor);
        else
        {
            CoverInput(element);
            if (!std::exchange(state.follows, true))
            {
                auto entered = muxi::PointerEventHandler([](IInspectable const& sender, auto&&) { CoverInput(sender.as<mux::UIElement>()); });
                element.AddHandler(mux::UIElement::PointerEnteredEvent(), winrt::box_value(entered), true);
            }
        }
        muxc::ToolTipService::SetToolTip(target, state.title.empty() ? nullptr : winrt::box_value(state.title));
        mason_events::TakeHits(element);
    }

    void Changed(mux::UIElement const& element)
    {
        auto host = HostOf(element);
        if (host && element != host) mason_hover::Follow(host);
        else Apply(element, *Find(element));
    }
}

namespace mason_hover
{
    void SetCursor(mux::UIElement const& element, winrt::hstring const& name)
    {
        if (!element || (name.empty() && !Find(element))) return;
        Ensure(element).cursor = name;
        Changed(element);
    }

    void SetTitle(mux::UIElement const& element, winrt::hstring const& text)
    {
        if (!element || (text.empty() && !Find(element))) return;
        Ensure(element).title = text;
        Changed(element);
        mason_aria::TitleChanged(element);
    }

    winrt::hstring Title(mux::UIElement const& element)
    {
        auto* state = Find(element);
        return state ? state->title : winrt::hstring{};
    }

    void Reapply(mux::UIElement const& element)
    {
        if (auto* state = Find(element)) Apply(element, *state);
    }

    bool HasAny(mux::UIElement const& element)
    {
        auto* state = Find(element);
        return state && !(state->cursor.empty() && state->title.empty());
    }

    void Follow(nsm::Text const& host)
    {
        auto& state = Ensure(host);
        if (state.follows) return;
        state.follows = true;
        host.AddHandler(mux::UIElement::PointerMovedEvent(), winrt::box_value(muxi::PointerEventHandler(&OnMoved)), true);
        auto left = muxi::PointerEventHandler([](IInspectable const& sender, auto&&)
        {
            if (auto* state = Find(sender.as<mux::UIElement>())) CloseTip(*state);
        });
        host.AddHandler(mux::UIElement::PointerExitedEvent(), winrt::box_value(left), true);
        host.AddHandler(mux::UIElement::PointerPressedEvent(), winrt::box_value(left), true);
        mason_events::TakeHits(host);
    }
}
