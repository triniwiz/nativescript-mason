#include "pch.h"
#include "ElementAutomationPeer.h"
#include "ElementAutomationPeer.g.cpp"
#include "Aria.h"

namespace winrt::NativeScript::Mason::implementation
{
    namespace peers = winrt::xaml::Automation::Peers;
    using Base = ElementAutomationPeerT<ElementAutomationPeer>;

    ElementAutomationPeer::ElementAutomationPeer(winrt::xaml::FrameworkElement const& owner)
        : ElementAutomationPeerT<ElementAutomationPeer>(owner), m_owner(owner)
    {
    }

    peers::AutomationControlType ElementAutomationPeer::GetAutomationControlTypeCore() const
    {
        auto owner = m_owner.get();
        return owner ? mason_aria::ControlType(owner) : peers::AutomationControlType::Group;
    }

    peers::AutomationOrientation ElementAutomationPeer::GetOrientationCore() const
    {
        auto owner = m_owner.get();
        return owner ? mason_aria::Orientation(owner) : peers::AutomationOrientation::None;
    }

    winrt::hstring ElementAutomationPeer::GetNameCore() const
    {
        auto owner = m_owner.get();
        return owner ? mason_aria::Name(owner) : winrt::hstring{};
    }

    winrt::hstring ElementAutomationPeer::GetHelpTextCore() const
    {
        auto owner = m_owner.get();
        return owner ? mason_aria::Description(owner) : winrt::hstring{};
    }

    bool ElementAutomationPeer::IsControlElementCore() const
    {
        auto owner = m_owner.get();
        return owner && mason_aria::IsControl(owner);
    }

    bool ElementAutomationPeer::IsContentElementCore() const { return IsControlElementCore(); }

    bool ElementAutomationPeer::IsEnabledCore() const
    {
        auto owner = m_owner.get();
        return owner && !mason_aria::IsDisabled(owner) && Base::IsEnabledCore();
    }

    winrt::Windows::Foundation::IInspectable ElementAutomationPeer::GetPatternCore(peers::PatternInterface const& pattern) const
    {
        auto owner = m_owner.get();
        auto provider = owner ? mason_aria::Pattern(owner, pattern) : nullptr;
        return provider ? provider : Base::GetPatternCore(pattern);
    }

    winrt::Windows::Foundation::Collections::IVector<peers::AutomationPeer> ElementAutomationPeer::GetChildrenCore() const
    {
        auto owner = m_owner.get();
        if (owner && mason_aria::IsHidden(owner)) return winrt::single_threaded_vector<peers::AutomationPeer>();
        return Base::GetChildrenCore();
    }
}
