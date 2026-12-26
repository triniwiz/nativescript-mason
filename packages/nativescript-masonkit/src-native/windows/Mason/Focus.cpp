#include "pch.h"
#include "Focus.h"
#include "Event.h"
#include "Events.h"
#include "FormEvents.h"
#include "Input.h"
#include "Text.h"
#include "TextArea.h"
#include "View.h"
#include "VisualApply.h"
#include <memory>
#include <unordered_map>

namespace
{
    namespace nsm = winrt::NativeScript::Mason;
    namespace mux = winrt::xaml;
    namespace muxc = winrt::xaml::Controls;
    namespace muxi = winrt::xaml::Input;
    using winrt::Windows::Foundation::IInspectable;

    constexpr int32_t kSummary = 2;

    // UWP focuses only a Control, WinUI any element.
#ifdef NS_XAML_UWP
    using Stop = muxc::Control;
#else
    using Stop = mux::UIElement;
#endif

    struct State
    {
        winrt::weak_ref<mux::UIElement> element;
        int32_t tabIndex{ mason_focus::Unset };
        bool ring{ true };
        bool disabled{ false };
    };

    // Whether the last input was a key, which is what makes a focus :focus-visible.
    bool g_keyboard = true;
    bool g_asked = false;
    bool g_visible = false;
    uint64_t g_change = 0;
    winrt::weak_ref<mux::UIElement> g_focused;
    // Held by Space until it's released.
    winrt::weak_ref<mux::UIElement> g_armed;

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
        state = {};
        state.element = winrt::make_weak(element);
        return state;
    }

    bool IsInput(IInspectable const& element)
    {
        return element.try_as<nsm::Input>() || element.try_as<nsm::TextArea>();
    }

    bool IsSummary(mux::UIElement const& element)
    {
        auto view = element.try_as<nsm::View>();
        return view && view.Role() == kSummary;
    }

    bool IsLink(mux::UIElement const& element)
    {
        auto text = element.try_as<nsm::Text>();
        return text && winrt::get_self<nsm::implementation::Text>(text)->IsLink();
    }

    const uint8_t* StyleOf(mux::UIElement const& element, uint32_t& size)
    {
        auto mason = element.try_as<nsm::IMasonElement>();
        return mason ? mason_visual::StyleBytes(mason.Node(), size) : nullptr;
    }

    Stop StopOf(mux::UIElement const& element)
    {
        if (IsInput(element))
        {
            for (auto const& child : element.as<muxc::Panel>().Children())
            {
                if (auto control = child.try_as<muxc::Control>()) return control;
            }
            return nullptr;
        }
        if (auto text = element.try_as<nsm::Text>())
        {
            auto stop = winrt::get_self<nsm::implementation::Text>(text)->FocusStop();
            return stop ? stop.try_as<Stop>() : nullptr;
        }
        return element.try_as<Stop>();
    }

    int32_t TabIndexOf(mux::UIElement const& element)
    {
        auto* state = Find(element);
        return state ? state->tabIndex : mason_focus::Unset;
    }

    mux::UIElement HostOf(mux::UIElement const& element)
    {
        auto text = element.try_as<nsm::Text>();
        auto* host = text ? winrt::get_self<nsm::implementation::Text>(text)->TopHost() : nullptr;
        return host ? host->get_strong().as<mux::UIElement>() : element;
    }

    bool CanFocus(mux::UIElement const& element)
    {
        if (mason_focus::IsDisabled(element)) return false;
        if (TabIndexOf(element) != mason_focus::Unset || IsInput(element) || IsSummary(element)) return true;
        auto text = element.try_as<nsm::Text>();
        return text && text.IsButton();
    }

    bool IsTabbable(mux::UIElement const& element)
    {
        const int32_t index = TabIndexOf(element);
        return CanFocus(element) && (index == mason_focus::Unset || index >= 0);
    }

    // The innermost Mason element at or around source; a container's anonymous text is the container.
    mux::UIElement MasonOf(IInspectable const& source)
    {
        for (auto cur = source; cur; cur = mason_events::ParentOf(cur))
        {
            if (auto text = cur.try_as<nsm::Text>())
            {
                if (!winrt::get_self<nsm::implementation::Text>(text)->IsAnonymous()) return text;
            }
            else if (cur.try_as<nsm::IMasonElement>())
            {
                return cur.try_as<mux::UIElement>();
            }
        }
        return nullptr;
    }

    // The Mason element XAML's focus belongs to; none for a control hosted inside one.
    mux::UIElement OwnerOf(IInspectable const& focused)
    {
        auto element = focused ? MasonOf(focused) : nullptr;
        if (!element || !CanFocus(element)) return nullptr;
        return IsInput(element) || IInspectable(StopOf(element)) == focused ? element : nullptr;
    }

    mux::UIElement MasonUnder(mux::DependencyObject const& scope)
    {
        if (scope.try_as<nsm::IMasonElement>() || scope.try_as<nsm::Text>()) return scope.try_as<mux::UIElement>();
        for (int32_t i = mux::Media::VisualTreeHelper::GetChildrenCount(scope) - 1; i >= 0; --i)
        {
            auto child = mux::Media::VisualTreeHelper::GetChild(scope, i);
            if (auto ui = child.try_as<mux::UIElement>(); ui && ui.Visibility() == mux::Visibility::Collapsed) continue;
            if (auto found = MasonUnder(child)) return found;
        }
        return nullptr;
    }

    // Where key events start: the focus, or the topmost root when nothing in it has any, as on <body>.
    mux::UIElement KeyTarget(mux::UIElement const& content, IInspectable const& focused)
    {
        if (!focused) return MasonUnder(content);
        if (auto element = MasonOf(focused)) return element;
        auto scope = focused.try_as<mux::DependencyObject>();
        return scope ? MasonUnder(scope) : nullptr;
    }

    // XAML can't focus an element that isn't a tab stop: it's one only while it has the focus.
    bool Take(Stop const& stop, mux::FocusState state)
    {
        if (stop.IsTabStop()) return stop.Focus(state);
        stop.IsTabStop(true);
        if (!stop.Focus(state))
        {
            stop.IsTabStop(false);
            return false;
        }
        auto token = std::make_shared<winrt::event_token>();
        *token = stop.LostFocus([token](winrt::Windows::Foundation::IInspectable const& sender, auto&&)
        {
            auto stop = sender.try_as<Stop>();
            if (!stop) return;
            stop.LostFocus(*token);
            auto element = MasonOf(stop);
            stop.IsTabStop(element && IInspectable(StopOf(element)) == sender && IsTabbable(element));
        });
        return true;
    }

    bool FocusElement(mux::UIElement const& element, mux::FocusState state)
    {
        auto stop = CanFocus(element) ? StopOf(element) : nullptr;
        if (!stop) return false;
        g_asked = true;
        const bool taken = Take(stop, state);
        g_asked = false;
        return taken;
    }

    void DropFocus(mux::UIElement const& from)
    {
        auto content = mason_events::ContentOf(StopOf(from));
        auto stop = content ? content.try_as<Stop>() : nullptr;
        if (!stop) return;
        if (!MasonOf(content) || !CanFocus(content)) stop.UseSystemFocusVisuals(false);
        Take(stop, mux::FocusState::Programmatic);
    }

    void Raise(mux::UIElement const& target, winrt::hstring const& type, bool bubbles, mux::UIElement const& related)
    {
        auto event = winrt::make_self<nsm::implementation::Event>(type, false);
        event->relatedTarget = related;
        mason_events::DispatchEvent(target, event, bubbles);
    }

    void CancelPress(mux::UIElement const& element)
    {
        if (auto text = element.try_as<nsm::Text>()) winrt::get_self<nsm::implementation::Text>(text)->CancelPress();
    }

    void Changed(mux::UIElement const& next)
    {
        auto old = g_focused.get();
        if (old == next) return;
        g_focused = next ? winrt::make_weak(next) : winrt::weak_ref<mux::UIElement>{};
        g_armed = {};
        g_visible = false;
        if (old)
        {
            Raise(old, L"blur", false, next);
            Raise(old, L"focusout", true, next);
        }
        if (!next || g_focused.get() != next) return;
        g_visible = g_keyboard || IsInput(next);
        Raise(next, L"focus", false, old);
        Raise(next, L"focusin", true, old);
    }

    void OnGotFocus(IInspectable const&, muxi::FocusManagerGotFocusEventArgs const& e)
    {
        ++g_change;
        Changed(OwnerOf(e.NewFocusedElement()));
    }

    // Nothing gets the focus next when the window loses it.
    void OnLostFocus(IInspectable const&, muxi::FocusManagerLostFocusEventArgs const&)
    {
        const auto change = ++g_change;
        auto queue = winrt::xaml_dispatching::DispatcherQueue::GetForCurrentThread();
        if (!queue) return;
        queue.TryEnqueue([change]
        {
            if (change == g_change) Changed(nullptr);
        });
    }

    // Buttons activate themselves. A tabindex alone makes neither key do so.
    bool ActivateByKey(mux::UIElement const& target, IInspectable const& focused, winrt::Windows::System::VirtualKey key, bool down)
    {
        using winrt::Windows::System::VirtualKey;
        const bool space = key == VirtualKey::Space;
        if (!down)
        {
            auto armed = space ? g_armed.get() : nullptr;
            if (!armed) return false;
            g_armed = {};
            if (armed == target) mason_focus::Click(target);
            return true;
        }
        if (IInspectable(StopOf(target)) != focused) return false;
        const bool summary = IsSummary(target);
        if (key == VirtualKey::Enter && (summary || IsLink(target)))
        {
            mason_focus::Click(target);
            return true;
        }
        if (!space || !summary) return false;
        g_armed = winrt::make_weak(target);
        return true;
    }

    void OnKey(IInspectable const& sender, muxi::KeyRoutedEventArgs const& e, bool down)
    {
        using winrt::Windows::System::VirtualKey;
        const bool chord = mason_form::Down(VK_CONTROL) || mason_form::Down(VK_MENU) || mason_form::Down(VK_LWIN) || mason_form::Down(VK_RWIN);
        if (down && !chord) g_keyboard = true;
        if (e.Key() >= VirtualKey::GamepadA && e.Key() <= VirtualKey::GamepadRightThumbstickLeft) return;
        auto content = sender.try_as<mux::UIElement>();
        auto root = content ? content.XamlRoot() : nullptr;
        if (!root) return;
        auto focused = muxi::FocusManager::GetFocusedElement(root);
        auto target = KeyTarget(content, focused);
        // An input raises its own, ahead of what its control does with the key.
        if (!target || IsInput(target)) return;
        auto event = winrt::make_self<nsm::implementation::Event>(down ? L"keydown" : L"keyup", true);
        mason_form::FillKey(*event, e);
        if (!down) event->repeat = false;
        if (!mason_events::DispatchEvent(target, event, true))
        {
            e.Handled(true);
            if (!down)
            {
                g_armed = {};
                CancelPress(target);
            }
            return;
        }
        if (!(down && chord) && ActivateByKey(target, focused, e.Key(), down)) e.Handled(true);
    }

    void OnPressed(IInspectable const&, muxi::PointerRoutedEventArgs const& e)
    {
        g_keyboard = false;
        auto source = e.OriginalSource();
        if (auto text = source.try_as<nsm::Text>())
        {
            if (auto hit = winrt::get_self<nsm::implementation::Text>(text)->InlineElementAt(e.GetCurrentPoint(text).Position())) source = hit;
        }
        for (auto cur = source; cur; cur = mason_events::ParentOf(cur))
        {
            auto element = cur.try_as<mux::UIElement>();
            if (!element) continue;
            if (cur.try_as<nsm::IMasonElement>() || cur.try_as<nsm::Text>())
            {
                if (!CanFocus(element)) continue;
                auto stop = StopOf(element);
                if (!stop) continue;
                const bool own = IsInput(element) && stop.IsTabStop();
                if (!own && g_focused.get() != element) Take(stop, mux::FocusState::Pointer);
                // XAML's root gives the focus to itself on a press nothing handled.
                e.Handled(true);
                return;
            }
            auto control = cur.try_as<muxc::Control>();
            if (control && control.IsTabStop() && !cur.try_as<muxc::ScrollViewer>()) return;
        }
        if (auto focused = g_focused.get()) DropFocus(focused);
    }

    bool HookContent(mux::UIElement const& element)
    {
        auto content = mason_events::ContentOf(element);
        if (!content) return false;
        static auto* hooked = new std::unordered_map<void*, winrt::weak_ref<mux::UIElement>>();
        auto& known = (*hooked)[KeyOf(content)];
        if (known.get()) return true;
        known = winrt::make_weak(content);
        content.PreviewKeyDown([](IInspectable const& sender, muxi::KeyRoutedEventArgs const& e) { OnKey(sender, e, true); });
        content.PreviewKeyUp([](IInspectable const& sender, muxi::KeyRoutedEventArgs const& e) { OnKey(sender, e, false); });
        content.AddHandler(mux::UIElement::PointerPressedEvent(), winrt::box_value(muxi::PointerEventHandler(&OnPressed)), true);
        return true;
    }
}

namespace mason_focus
{
    void Watch(mux::UIElement const& element)
    {
        static bool subscribed = false;
        if (!subscribed)
        {
            subscribed = true;
            muxi::FocusManager::GotFocus(&OnGotFocus);
            muxi::FocusManager::LostFocus(&OnLostFocus);
        }
        if (HookContent(element)) return;
        auto fe = element.try_as<mux::FrameworkElement>();
        if (!fe) return;
        auto token = std::make_shared<winrt::event_token>();
        *token = fe.Loaded([token](winrt::Windows::Foundation::IInspectable const& sender, auto&&)
        {
            auto fe = sender.as<mux::FrameworkElement>();
            fe.Loaded(*token);
            HookContent(fe);
        });
    }

    void Click(mux::UIElement const& element)
    {
        auto event = winrt::make_self<nsm::implementation::Event>(L"click", true);
        if (!mason_events::DispatchEvent(element, event, true)) return;
        if (IsSummary(element)) winrt::get_self<nsm::implementation::View>(element.as<nsm::View>())->Activate();
    }

    bool IsFocusable(mux::UIElement const& element) { return CanFocus(element); }

    bool IsAsked() { return g_asked; }

    bool HasFocus(mux::UIElement const& element) { return g_focused.get() == element; }

    void Leave(muxc::Control const& stop)
    {
        auto root = stop.XamlRoot();
        if (root && muxi::FocusManager::GetFocusedElement(root) == winrt::Windows::Foundation::IInspectable(stop)) DropFocus(stop);
    }

#ifdef NS_XAML_UWP
    void StyleRing(muxc::Control const& stop)
    {
        stop.UseSystemFocusVisuals(true);
        stop.FocusVisualPrimaryBrush(mux::Media::SolidColorBrush(winrt::Windows::UI::Color{ 255, 255, 255, 255 }));
        stop.FocusVisualPrimaryThickness({ 2, 2, 2, 2 });
        stop.FocusVisualSecondaryThickness({ 0, 0, 0, 0 });
        stop.FocusVisualMargin({ -4, -4, -4, -4 });
    }
#endif

    void Sync(mux::UIElement const& element)
    {
        auto host = HostOf(element);
        if (host != element) winrt::get_self<nsm::implementation::Text>(host.as<nsm::Text>())->SyncStops();
        ApplyStop(element);
    }

    void ApplyStop(mux::UIElement const& element)
    {
        auto stop = StopOf(element);
        if (!stop) return;
        stop.IsTabStop(IsTabbable(element));
        if (IsInput(element)) return;
        auto* state = Find(element);
        // The element's own outline, `none` included, takes the ring's place.
        uint32_t size = 0;
        const uint8_t* style = StyleOf(element, size);
        const bool outlined = style && size > mason_style_keys::kOutlineStyle && style[mason_style_keys::kOutlineStyle] != 0;
        bool ring = !outlined && (!state || state->ring);
        auto fe = stop.try_as<mux::FrameworkElement>();
#ifndef NS_XAML_UWP
        if (fe) fe.FocusVisualMargin({ -3, -3, -3, -3 });
#endif
        if (outlined && fe && HostOf(element) != element)
        {
            // Inline text has no box to outline, so the ring stands in.
            const auto outline = mason_outline::Read(style, size, INFINITY, INFINITY, [&] { return mason_visual::CurrentColor(element); });
            ring = outline.Drawn();
            fe.FocusVisualPrimaryBrush(mux::Media::SolidColorBrush(mason_visual::ColorFromArgb(outline.color)));
            fe.FocusVisualPrimaryThickness({ outline.width, outline.width, outline.width, outline.width });
            fe.FocusVisualSecondaryThickness({ 0, 0, 0, 0 });
            fe.FocusVisualMargin({ -outline.reach, -outline.reach, -outline.reach, -outline.reach });
        }
        stop.UseSystemFocusVisuals(CanFocus(element) && ring);
        if (!CanFocus(element)) return;
        // A panel is only hit, and so focused by a press, where it has a brush.
        auto host = HostOf(element);
        mason_events::HookTaps(host);
        Watch(host);
    }

    void SetTabIndex(mux::UIElement const& element, int32_t value)
    {
        if (!element) return;
        Ensure(element).tabIndex = value;
        Sync(element);
    }

    bool IsDisabled(winrt::Windows::Foundation::IInspectable const& element)
    {
        auto ui = element ? element.try_as<mux::UIElement>() : nullptr;
        auto* state = ui ? Find(ui) : nullptr;
        return state && state->disabled;
    }

    void SetDisabled(mux::UIElement const& element, bool disabled)
    {
        if (!element || IsDisabled(element) == disabled) return;
        if (disabled) Blur(element);
        Ensure(element).disabled = disabled;
        if (auto input = element.try_as<nsm::Input>()) winrt::get_self<nsm::implementation::Input>(input)->Enable(!disabled);
        else if (auto area = element.try_as<nsm::TextArea>()) winrt::get_self<nsm::implementation::TextArea>(area)->Enable(!disabled);
        else if (auto text = element.try_as<nsm::Text>()) winrt::get_self<nsm::implementation::Text>(text)->Enable(!disabled);
        Sync(element);
    }

    bool Focus(mux::UIElement const& element)
    {
        return element && FocusElement(element, g_keyboard ? mux::FocusState::Keyboard : mux::FocusState::Programmatic);
    }

    void Blur(mux::UIElement const& element)
    {
        if (element && g_focused.get() == element) DropFocus(element);
    }

    bool IsVisible(mux::UIElement const& element)
    {
        return element && g_visible && g_focused.get() == element;
    }

    void SetRing(mux::UIElement const& element, bool on)
    {
        if (!element || (on && !Find(element))) return;
        Ensure(element).ring = on;
        Sync(element);
    }
}
