#pragma once
#include <cstdint>

// Keyboard focus as on the web: tabindex, focus and key events, keyboard activation.
namespace mason_focus
{
    // The tabindex of an element without one.
    constexpr int32_t Unset = INT32_MIN;

    void SetTabIndex(winrt::xaml::UIElement const& element, int32_t value);
    bool Focus(winrt::xaml::UIElement const& element);
    void Blur(winrt::xaml::UIElement const& element);
    bool IsVisible(winrt::xaml::UIElement const& element);
    void SetRing(winrt::xaml::UIElement const& element, bool on);

    // Applies an element's tab stop after its role or its hosted control changed.
    void Sync(winrt::xaml::UIElement const& element);
    // Follows keys, presses and focus in the element's window, once it's in one.
    void Watch(winrt::xaml::UIElement const& element);
}
