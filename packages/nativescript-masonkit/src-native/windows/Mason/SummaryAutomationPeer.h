#pragma once
#include "SummaryAutomationPeer.g.h"
namespace winrt::NativeScript::Mason::implementation
{
    struct SummaryAutomationPeer : SummaryAutomationPeerT<SummaryAutomationPeer>
    {
        SummaryAutomationPeer(winrt::NativeScript::Mason::View const& owner);

        winrt::hstring GetClassNameCore() const;
        winrt::xaml::Automation::Peers::AutomationControlType GetAutomationControlTypeCore() const;
        winrt::hstring GetNameCore() const;
        winrt::Windows::Foundation::IInspectable GetPatternCore(winrt::xaml::Automation::Peers::PatternInterface const& pattern) const;

        winrt::xaml::Automation::ExpandCollapseState ExpandCollapseState() const;
        void Expand();
        void Collapse();
        void Invoke();

    private:
        bool IsOpen() const;
        winrt::weak_ref<winrt::NativeScript::Mason::View> m_owner;
    };
}

namespace winrt::NativeScript::Mason::factory_implementation
{
    struct SummaryAutomationPeer : SummaryAutomationPeerT<SummaryAutomationPeer, implementation::SummaryAutomationPeer>
    {
    };
}
