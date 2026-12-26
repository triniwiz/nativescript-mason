#pragma once
#include <cstdint>

// Keyboard focus as on the web: tabindex, focus and key events, keyboard activation.
namespace mason_focus
{
    // The tabindex of an element without one.
    constexpr int32_t Unset = INT32_MIN;

    bool IsFocusable(winrt::xaml::UIElement const& element);
    bool HasFocus(winrt::xaml::UIElement const& element);
    // While an element is given the focus it was asked to take, rather than one XAML picks itself.
    bool IsAsked();
    void SetTabIndex(winrt::xaml::UIElement const& element, int32_t value);
    // `disabled` on a control: no focus, keys or clicks.
    void SetDisabled(winrt::xaml::UIElement const& element, bool disabled);
    bool IsDisabled(winrt::Windows::Foundation::IInspectable const& element);
    bool Focus(winrt::xaml::UIElement const& element);
    void Blur(winrt::xaml::UIElement const& element);
    // Clicks an element as a key does, a summary's toggle included.
    void Click(winrt::xaml::UIElement const& element);
    bool IsVisible(winrt::xaml::UIElement const& element);
    void SetRing(winrt::xaml::UIElement const& element, bool on);

    // Applies an element's tab stop after its role or its hosted control changed.
    void Sync(winrt::xaml::UIElement const& element);
    void ApplyStop(winrt::xaml::UIElement const& element);
    void Leave(winrt::xaml::Controls::Control const& stop);
#ifdef NS_XAML_UWP
    // Xbox's focus look: one white ring just outside the element (not UWP's black/white pair).
    void StyleRing(winrt::xaml::Controls::Control const& stop);
#endif
    // Follows keys, presses and focus in the element's window, once it's in one.
    void Watch(winrt::xaml::UIElement const& element);
}
