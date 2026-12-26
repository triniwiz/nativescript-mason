#pragma once
#include "Mason.g.h"

namespace winrt::NativeScript::Mason::implementation
{
    struct Mason : MasonT<Mason>
    {
        Mason();
        ~Mason();

        static winrt::NativeScript::Mason::Mason Instance();

        void Clear();
        void SetDeviceScale(float scale);
        bool Preflight();
        void Preflight(bool value);

        winrt::NativeScript::Mason::Node CreateNode(bool anonymous);
        winrt::NativeScript::Mason::Node CreateTextNode(bool anonymous);
        winrt::NativeScript::Mason::Node CreateImageNode();
        winrt::NativeScript::Mason::Node CreateButtonNode();
        winrt::NativeScript::Mason::Node CreateLineBreakNode();
        winrt::NativeScript::Mason::Node CreateListItemNode();

        void PrintTree(winrt::NativeScript::Mason::Node const& node);

        winrt::Windows::Storage::Streams::IBuffer StyleValues(winrt::NativeScript::Mason::IMasonElement const& element);
        winrt::Windows::Storage::Streams::IBuffer ForeignStyleValues(winrt::xaml::UIElement const& element);
        void SyncForeignStyle(winrt::xaml::UIElement const& element, int32_t d0, int32_t d1, int32_t d2, int32_t d3);
        void ReparentChild(winrt::xaml::Controls::Panel const& parent, winrt::xaml::UIElement const& child, int32_t index);
        void RemoveChild(winrt::xaml::Controls::Panel const& parent, winrt::xaml::UIElement const& child);
        void InsertContent(winrt::xaml::UIElement const& parent, winrt::xaml::UIElement const& item, int32_t index);
        void RemoveContent(winrt::xaml::UIElement const& parent, winrt::xaml::UIElement const& item);
        void ClearContent(winrt::xaml::UIElement const& parent);
        void FlushContent();
        void SetContentFont(winrt::xaml::UIElement const& element, hstring const& families);
        void SetPercentWidth(winrt::xaml::UIElement const& element, float fraction);
        void SetPercentHeight(winrt::xaml::UIElement const& element, float fraction);
        int64_t AddEventListener(winrt::xaml::UIElement const& element, hstring const& type, winrt::NativeScript::Mason::EventListener const& listener);
        void RemoveEventListener(winrt::xaml::UIElement const& element, hstring const& type, int64_t id);
        winrt::Windows::Foundation::IInspectable ElementFromPoint(winrt::xaml::UIElement const& element, float x, float y);
        void SetPointerEvents(winrt::xaml::UIElement const& element, int32_t value);
        void SetTabIndex(winrt::xaml::UIElement const& element, int32_t value);
        void SetDisabled(winrt::xaml::UIElement const& element, bool disabled);
        bool Focus(winrt::xaml::UIElement const& element);
        void Blur(winrt::xaml::UIElement const& element);
        bool IsFocusVisible(winrt::xaml::UIElement const& element);
        void SetFocusRing(winrt::xaml::UIElement const& element, bool on);
        void SetAria(winrt::xaml::UIElement const& element, hstring const& name, hstring const& value);
        void SetCursor(winrt::xaml::UIElement const& element, hstring const& name);
        void RequestViewport(winrt::xaml::UIElement const& element);
        void SetListPosition(winrt::xaml::UIElement const& element, int32_t position, int32_t count);
        void SetTitle(winrt::xaml::UIElement const& element, hstring const& text);
        bool SetPointerCapture(winrt::xaml::UIElement const& element, int32_t pointerId);
        void ReleasePointerCapture(winrt::xaml::UIElement const& element, int32_t pointerId);
        bool HasPointerCapture(winrt::xaml::UIElement const& element, int32_t pointerId);
        double ScrollLeft(winrt::xaml::UIElement const& element);
        double ScrollTop(winrt::xaml::UIElement const& element);
        double ScrollWidth(winrt::xaml::UIElement const& element);
        double ScrollHeight(winrt::xaml::UIElement const& element);
        double ClientWidth(winrt::xaml::UIElement const& element);
        double ClientHeight(winrt::xaml::UIElement const& element);
        void ScrollTo(winrt::xaml::UIElement const& element, double left, double top, bool smooth);
        winrt::xaml::UIElement HostRoot(winrt::xaml::UIElement const& element);
        void ReleaseRoot(winrt::xaml::UIElement const& element);
        void ScrollRelative(winrt::xaml::UIElement const& element, double left, double top, bool smooth);
        hstring ClientRects(winrt::xaml::UIElement const& element);
        hstring OffsetBox(winrt::xaml::UIElement const& element, winrt::xaml::UIElement const& ancestor);
        void ScrollIntoView(winrt::xaml::UIElement const& element, int32_t block, int32_t inlineMode, bool smooth);

        // Not projected; used internally by the factory.
        ::CMason* Ptr() const noexcept { return m_ptr; }

    private:
        ::CMason* m_ptr{ nullptr };
    };
}

namespace winrt::NativeScript::Mason::factory_implementation
{
    struct Mason : MasonT<Mason, implementation::Mason>
    {
    };
}
