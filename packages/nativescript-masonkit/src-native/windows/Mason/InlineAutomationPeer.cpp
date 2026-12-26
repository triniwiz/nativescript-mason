#include "pch.h"
#include "InlineAutomationPeer.h"
#include "InlineAutomationPeer.g.cpp"
#include "Aria.h"
#include "Focus.h"
namespace winrt::NativeScript::Mason::implementation
{
    namespace peers = winrt::xaml::Automation::Peers;

    InlineAutomationPeer::InlineAutomationPeer(winrt::NativeScript::Mason::Text const& host, winrt::Windows::Foundation::IInspectable const& element)
        : m_host(host), m_element(element)
    {
    }

    void InlineAutomationPeer::Update(winrt::Windows::Foundation::Rect const& bounds, winrt::hstring const& label, bool isLink)
    {
        m_bounds = bounds;
        m_label = label;
        m_isLink = isLink;
    }

    winrt::hstring InlineAutomationPeer::GetClassNameCore() const { return m_isLink ? L"Hyperlink" : L"TextBlock"; }

    peers::AutomationControlType InlineAutomationPeer::GetAutomationControlTypeCore() const
    {
        auto element = m_element.try_as<winrt::xaml::UIElement>();
        return element ? mason_aria::ControlType(element) : m_isLink ? peers::AutomationControlType::Hyperlink : peers::AutomationControlType::Text;
    }

    winrt::hstring InlineAutomationPeer::GetNameCore() const
    {
        auto element = m_element.try_as<winrt::xaml::UIElement>();
        const auto label = element ? winrt::xaml::Automation::AutomationProperties::GetName(element) : winrt::hstring{};
        return label.empty() ? m_label : label;
    }

    winrt::hstring InlineAutomationPeer::GetHelpTextCore() const
    {
        auto element = m_element.try_as<winrt::xaml::UIElement>();
        return element ? mason_aria::Description(element) : winrt::hstring{};
    }

    bool InlineAutomationPeer::IsControlElementCore() const
    {
        auto element = m_element.try_as<winrt::xaml::UIElement>();
        return !element || mason_aria::IsControl(element);
    }

    bool InlineAutomationPeer::IsEnabledCore() const
    {
        auto element = m_element.try_as<winrt::xaml::UIElement>();
        return !element || !mason_aria::IsDisabled(element);
    }

    bool InlineAutomationPeer::IsKeyboardFocusableCore() const
    {
        auto element = m_element.try_as<winrt::xaml::UIElement>();
        return element && mason_focus::IsFocusable(element);
    }

    bool InlineAutomationPeer::HasKeyboardFocusCore() const
    {
        auto element = m_element.try_as<winrt::xaml::UIElement>();
        return element && mason_focus::HasFocus(element);
    }

    void InlineAutomationPeer::SetFocusCore()
    {
        if (auto element = m_element.try_as<winrt::xaml::UIElement>()) mason_focus::Focus(element);
    }

    winrt::Windows::Foundation::Rect InlineAutomationPeer::GetBoundingRectangleCore() const
    {
        auto host = m_host.get();
        if (!host) return {};
        auto hostPeer = peers::FrameworkElementAutomationPeer::FromElement(host);
        if (!hostPeer) return {};
        const auto origin = hostPeer.GetBoundingRectangle();
        auto root = host.XamlRoot();
        const float scale = root ? static_cast<float>(root.RasterizationScale()) : 1.0f;
        return { origin.X + m_bounds.X * scale, origin.Y + m_bounds.Y * scale, m_bounds.Width * scale, m_bounds.Height * scale };
    }

    winrt::Windows::Foundation::IInspectable InlineAutomationPeer::GetPatternCore(peers::PatternInterface const& pattern) const
    {
        auto element = m_element.try_as<winrt::xaml::UIElement>();
        if (auto provider = element ? mason_aria::Pattern(element, pattern) : nullptr) return provider;
        return InlineAutomationPeerT<InlineAutomationPeer>::GetPatternCore(pattern);
    }
}
