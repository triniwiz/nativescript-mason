#pragma once
#include <winrt/NativeScript.Mason.h>

// `role` and `aria-*` as UI Automation sees them.
namespace mason_aria
{
    // An empty value clears the attribute.
    void Set(winrt::xaml::UIElement const& element, winrt::hstring const& name, winrt::hstring const& value);
    // A list row's position, unless it has aria-posinset and aria-setsize of its own; 0 clears it.
    void SetPosition(winrt::xaml::UIElement const& element, int32_t position, int32_t count);
    // Writes the attributes again, to an input's new control.
    void Reapply(winrt::xaml::UIElement const& element);

    // Whether UI Automation is told about a plain box or run of text at all.
    bool IsExposed(winrt::xaml::UIElement const& element);
    bool IsHidden(winrt::xaml::UIElement const& element);
    bool IsControl(winrt::xaml::UIElement const& element);
    bool IsDisabled(winrt::xaml::UIElement const& element);
    winrt::hstring Name(winrt::xaml::UIElement const& element);
    // Empty where a title is already the name.
    winrt::hstring Description(winrt::xaml::UIElement const& element);
    winrt::xaml::Automation::Peers::AutomationControlType ControlType(winrt::xaml::UIElement const& element);
    winrt::xaml::Automation::Peers::AutomationOrientation Orientation(winrt::xaml::UIElement const& element);
    // The provider of a pattern the element's role has, else null.
    winrt::Windows::Foundation::IInspectable Pattern(winrt::xaml::UIElement const& element, winrt::xaml::Automation::Peers::PatternInterface pattern);
    void TitleChanged(winrt::xaml::UIElement const& element);
    void ExpandedChanged(winrt::xaml::UIElement const& element, bool open);

    bool HasLiveRegions();
    void TextChanged(winrt::xaml::UIElement const& text);
}
