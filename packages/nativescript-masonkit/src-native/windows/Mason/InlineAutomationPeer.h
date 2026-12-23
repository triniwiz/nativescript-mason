#pragma once
#include "InlineAutomationPeer.g.h"
namespace winrt::NativeScript::Mason::implementation
{
    struct InlineAutomationPeer : InlineAutomationPeerT<InlineAutomationPeer>
    {
        InlineAutomationPeer(winrt::NativeScript::Mason::Text const& host, winrt::Windows::Foundation::IInspectable const& element);

        void Update(winrt::Windows::Foundation::Rect const& bounds, winrt::hstring const& label, bool isLink);
        winrt::Windows::Foundation::IInspectable Element() const { return m_element; }

        winrt::hstring GetClassNameCore() const;
        winrt::xaml::Automation::Peers::AutomationControlType GetAutomationControlTypeCore() const;
        winrt::hstring GetNameCore() const;
        winrt::hstring GetHelpTextCore() const;
        winrt::Windows::Foundation::Rect GetBoundingRectangleCore() const;
        bool IsControlElementCore() const;
        bool IsContentElementCore() const { return IsControlElementCore(); }
        bool IsEnabledCore() const;
        bool IsKeyboardFocusableCore() const;
        bool HasKeyboardFocusCore() const;
        void SetFocusCore();
        bool IsOffscreenCore() const { return false; }
        winrt::Windows::Foundation::IInspectable GetPatternCore(winrt::xaml::Automation::Peers::PatternInterface const& pattern) const;

    private:
        winrt::weak_ref<winrt::NativeScript::Mason::Text> m_host;
        winrt::Windows::Foundation::IInspectable m_element;
        winrt::Windows::Foundation::Rect m_bounds{};
        winrt::hstring m_label;
        bool m_isLink{ false };
    };
}
