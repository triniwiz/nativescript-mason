#include "pch.h"
#include "InlineStop.h"
#include "InlineStop.g.cpp"
#include "Events.h"
#include "Focus.h"
#include "InlineAutomationPeer.h"
#include "Text.h"
namespace winrt::NativeScript::Mason::implementation
{
    InlineStop::InlineStop(winrt::NativeScript::Mason::Text const& text) : m_text(text)
    {
        IsHitTestVisible(false);
#ifdef NS_XAML_UWP
        mason_focus::StyleRing(*this);
        KeyUp([this](auto&&, winrt::xaml::Input::KeyRoutedEventArgs const& e)
        {
            auto text = m_text.get();
            if (e.Key() != winrt::Windows::System::VirtualKey::GamepadA || !text || !winrt::get_self<Text>(text)->IsLink()) return;
            e.Handled(true);
            mason_events::Dispatch(text, L"click", true);
        });
#else
        FocusVisualMargin({ -3, -3, -3, -3 });
#endif
    }

    winrt::xaml::Automation::Peers::AutomationPeer InlineStop::OnCreateAutomationPeer()
    {
        auto text = m_text.get();
        if (!text) return base_type::OnCreateAutomationPeer();
        auto* top = winrt::get_self<Text>(text)->TopHost();
        winrt::NativeScript::Mason::Text host = *top;
        auto peer = winrt::make<InlineAutomationPeer>(host, text);
        for (auto const& item : top->InlineItems())
        {
            if (item.element == text) winrt::get_self<InlineAutomationPeer>(peer)->Update(item.bounds, item.label, item.isLink);
        }
        return peer;
    }
}
