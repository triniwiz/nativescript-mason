#pragma once
#include <winrt/NativeScript.Mason.h>

// What a recycling list needs to know: which part of it can be seen, and where its rows ended up.
namespace mason_viewport
{
    // Raises "mason:viewport" on the element after a layout or a scroll changes what it reports:
    // "top bottom width height", then y, height, margin-top and margin-bottom of every child when asked
    // for or when the size changed.
    void Watch(winrt::xaml::UIElement const& element);
    void Request(winrt::xaml::UIElement const& element);

    void SetListPosition(winrt::xaml::UIElement const& element, int32_t position, int32_t count);
    // 0 where none is set.
    int32_t ListPosition(winrt::xaml::UIElement const& element);
}
