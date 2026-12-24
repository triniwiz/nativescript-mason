#include "pch.h"
#include "TextAutomationPeer.h"
#include "TextAutomationPeer.g.cpp"
#include "Text.h"
#include "InlineAutomationPeer.h"
#include "Aria.h"
namespace winrt::NativeScript::Mason::implementation
{
    namespace peers = winrt::xaml::Automation::Peers;

    TextAutomationPeer::TextAutomationPeer(winrt::NativeScript::Mason::Text const& owner)
        : TextAutomationPeerT<TextAutomationPeer>(owner), m_owner(owner)
    {
    }

    namespace
    {
        // A plain box has no peer: what's in it takes its place.
        void AppendPeers(winrt::xaml::UIElement const& element, winrt::Windows::Foundation::Collections::IVector<peers::AutomationPeer> const& out)
        {
            if (element.Visibility() == winrt::xaml::Visibility::Collapsed) return;
            if (auto peer = peers::FrameworkElementAutomationPeer::CreatePeerForElement(element))
            {
                out.Append(peer);
                return;
            }
            if (auto panel = element.try_as<winrt::xaml::Controls::Panel>())
            {
                for (auto const& child : panel.Children()) AppendPeers(child, out);
            }
        }
    }

    bool TextAutomationPeer::IsButton() const
    {
        auto owner = m_owner.get();
        return owner && winrt::get_self<implementation::Text>(owner)->IsButton();
    }

    winrt::hstring TextAutomationPeer::GetClassNameCore() const { return IsButton() ? L"Button" : L"TextBlock"; }

    peers::AutomationControlType TextAutomationPeer::GetAutomationControlTypeCore() const
    {
        auto owner = m_owner.get();
        return owner ? mason_aria::ControlType(owner) : peers::AutomationControlType::Text;
    }

    winrt::hstring TextAutomationPeer::GetNameCore() const
    {
        auto owner = m_owner.get();
        return owner ? mason_aria::Name(owner) : winrt::hstring{};
    }

    winrt::hstring TextAutomationPeer::GetHelpTextCore() const
    {
        auto owner = m_owner.get();
        return owner ? mason_aria::Description(owner) : winrt::hstring{};
    }

    bool TextAutomationPeer::IsControlElementCore() const
    {
        auto owner = m_owner.get();
        return owner && mason_aria::IsControl(owner);
    }

    bool TextAutomationPeer::IsContentElementCore() const { return IsControlElementCore(); }

    bool TextAutomationPeer::IsEnabledCore() const
    {
        auto owner = m_owner.get();
        return owner && !mason_aria::IsDisabled(owner) && TextAutomationPeerT<TextAutomationPeer>::IsEnabledCore();
    }

    winrt::Windows::Foundation::IInspectable TextAutomationPeer::GetPatternCore(peers::PatternInterface const& pattern) const
    {
        auto owner = m_owner.get();
        auto provider = owner ? mason_aria::Pattern(owner, pattern) : nullptr;
        return provider ? provider : TextAutomationPeerT<TextAutomationPeer>::GetPatternCore(pattern);
    }

    winrt::Windows::Foundation::Collections::IVector<peers::AutomationPeer> TextAutomationPeer::GetChildrenCore() const
    {
        auto owner = m_owner.get();
        if (!owner) return TextAutomationPeerT<TextAutomationPeer>::GetChildrenCore();
        if (mason_aria::IsHidden(owner)) return winrt::single_threaded_vector<peers::AutomationPeer>();
        auto items = winrt::get_self<implementation::Text>(owner)->InlineItems();
        if (items.empty())
        {
            m_inline.clear();
            return TextAutomationPeerT<TextAutomationPeer>::GetChildrenCore();
        }
        auto children = winrt::single_threaded_vector<peers::AutomationPeer>();
        std::vector<winrt::NativeScript::Mason::InlineAutomationPeer> kept;
        for (auto const& item : items)
        {
            if (item.isBox)
            {
                AppendPeers(item.element.as<winrt::xaml::UIElement>(), children);
                continue;
            }
            winrt::NativeScript::Mason::InlineAutomationPeer peer{ nullptr };
            if (auto text = item.element.try_as<winrt::NativeScript::Mason::Text>())
            {
                auto stop = winrt::get_self<implementation::Text>(text)->Stop();
                if (stop) peer = peers::FrameworkElementAutomationPeer::CreatePeerForElement(stop).try_as<winrt::NativeScript::Mason::InlineAutomationPeer>();
            }
            for (auto const& existing : m_inline)
            {
                if (peer) break;
                if (winrt::get_self<InlineAutomationPeer>(existing)->Element() == item.element) peer = existing;
            }
            if (!peer) peer = winrt::make<InlineAutomationPeer>(owner, item.element);
            winrt::get_self<InlineAutomationPeer>(peer)->Update(item.bounds, item.label, item.isLink);
            kept.push_back(peer);
            children.Append(peer);
        }
        m_inline = std::move(kept);
        return children;
    }
}
