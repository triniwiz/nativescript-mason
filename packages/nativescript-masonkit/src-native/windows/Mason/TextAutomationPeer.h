#pragma once
#include "TextAutomationPeer.g.h"
#include <vector>

namespace winrt::NativeScript::Mason::implementation
{
    struct TextAutomationPeer : TextAutomationPeerT<TextAutomationPeer>
    {
        TextAutomationPeer(winrt::NativeScript::Mason::Text const& owner);

        winrt::hstring GetClassNameCore() const;
        winrt::xaml::Automation::Peers::AutomationControlType GetAutomationControlTypeCore() const;
        winrt::hstring GetNameCore() const;
        winrt::hstring GetHelpTextCore() const;
        bool IsControlElementCore() const;
        bool IsContentElementCore() const;
        bool IsEnabledCore() const;
        winrt::Windows::Foundation::IInspectable GetPatternCore(winrt::xaml::Automation::Peers::PatternInterface const& pattern) const;
        winrt::Windows::Foundation::Collections::IVector<winrt::xaml::Automation::Peers::AutomationPeer> GetChildrenCore() const;

    private:
        bool IsButton() const;

        winrt::weak_ref<winrt::NativeScript::Mason::Text> m_owner;
        mutable std::vector<winrt::NativeScript::Mason::InlineAutomationPeer> m_inline;
    };
}

namespace winrt::NativeScript::Mason::factory_implementation
{
    struct TextAutomationPeer : TextAutomationPeerT<TextAutomationPeer, implementation::TextAutomationPeer>
    {
    };
}
