#pragma once
#include <string_view>
#include <winrt/NativeScript.Mason.h>
#include "Event.h"

namespace mason_events
{
    int64_t Add(winrt::xaml::UIElement const& element, winrt::hstring const& type, winrt::NativeScript::Mason::EventListener const& listener);
    void Remove(winrt::xaml::UIElement const& element, winrt::hstring const& type, int64_t id);
    bool HasListener(winrt::Windows::Foundation::IInspectable const& element, std::wstring_view type);
    winrt::Windows::Foundation::IInspectable ElementAt(winrt::xaml::UIElement const& element, float x, float y);

    winrt::Windows::Foundation::IInspectable ParentOf(winrt::Windows::Foundation::IInspectable const& element);
    winrt::xaml::UIElement ContentOf(winrt::Windows::Foundation::IInspectable const& source);

    void HookTaps(winrt::xaml::UIElement const& element);
    // Whether a listener called preventDefault() on this tap's click. Known once the tap has finished routing.
    bool IsPrevented(winrt::xaml::Input::TappedRoutedEventArgs const& e);
    void HookPointers(winrt::xaml::UIElement const& element);
    // Gives an element the brush a panel needs to be hit.
    void TakeHits(winrt::xaml::UIElement const& element);

    // CSS pointer-events: 0 auto, 1 none.
    // Gives a tappable panel its transparent hit brush, or takes it from one that isn't hit.
    void SyncHitBrush(winrt::xaml::UIElement const& element);
    void SetPointerEvents(winrt::xaml::UIElement const& element, int32_t value);
    bool IsPointerNone(winrt::Windows::Foundation::IInspectable const& element);
    // A child was attached under parent or removed from it: none ancestors recheck their hit testing.
    void SubtreeChanged(winrt::xaml::DependencyObject const& parent);
    bool SetPointerCapture(winrt::xaml::UIElement const& element, int32_t pointerId);
    void ReleasePointerCapture(winrt::xaml::UIElement const& element, int32_t pointerId);
    bool HasPointerCapture(winrt::xaml::UIElement const& element, int32_t pointerId);

    bool Dispatch(winrt::Windows::Foundation::IInspectable const& target, winrt::hstring const& type, bool bubbles, winrt::hstring const& data = {});
    bool DispatchEvent(winrt::Windows::Foundation::IInspectable const& target, winrt::com_ptr<winrt::NativeScript::Mason::implementation::Event> const& event, bool bubbles);
}
