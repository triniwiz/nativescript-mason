#pragma once
#include "ElementAutomationPeer.g.h"
namespace winrt::NativeScript::Mason::implementation
{
    struct ElementAutomationPeer : ElementAutomationPeerT<ElementAutomationPeer>
    {
        ElementAutomationPeer(winrt::xaml::FrameworkElement const& owner);

        winrt::xaml::Automation::Peers::AutomationControlType GetAutomationControlTypeCore() const;
        winrt::xaml::Automation::Peers::AutomationOrientation GetOrientationCore() const;
        winrt::hstring GetNameCore() const;
        winrt::hstring GetHelpTextCore() const;
        bool IsControlElementCore() const;
        bool IsContentElementCore() const;
        bool IsEnabledCore() const;
        winrt::Windows::Foundation::IInspectable GetPatternCore(winrt::xaml::Automation::Peers::PatternInterface const& pattern) const;
        winrt::Windows::Foundation::Collections::IVector<winrt::xaml::Automation::Peers::AutomationPeer> GetChildrenCore() const;

    private:
        winrt::weak_ref<winrt::xaml::FrameworkElement> m_owner;
    };
}

namespace winrt::NativeScript::Mason::factory_implementation
{
    struct ElementAutomationPeer : ElementAutomationPeerT<ElementAutomationPeer, implementation::ElementAutomationPeer>
    {
    };
}
