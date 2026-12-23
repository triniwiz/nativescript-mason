#pragma once
#include <winrt/NativeScript.Mason.h>

// CSS `cursor` and the `title` tooltip, inline text elements included.
namespace mason_hover
{
    // A CSS keyword, or empty for an element that takes its parent's.
    void SetCursor(winrt::xaml::UIElement const& element, winrt::hstring const& name);
    void SetTitle(winrt::xaml::UIElement const& element, winrt::hstring const& text);
    winrt::hstring Title(winrt::xaml::UIElement const& element);
    // Writes them again, to an input's new control.
    void Reapply(winrt::xaml::UIElement const& element);

    bool HasAny(winrt::xaml::UIElement const& element);
    // Follows the pointer over the elements a Text draws inside itself.
    void Follow(winrt::NativeScript::Mason::Text const& host);
}
