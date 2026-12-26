#pragma once
#include "InlineStop.g.h"
namespace winrt::NativeScript::Mason::implementation
{
    struct InlineStop : InlineStopT<InlineStop>
    {
        explicit InlineStop(winrt::NativeScript::Mason::Text const& text);

        winrt::NativeScript::Mason::Text Element() const { return m_text.get(); }
        winrt::xaml::Automation::Peers::AutomationPeer OnCreateAutomationPeer();

    private:
        winrt::weak_ref<winrt::NativeScript::Mason::Text> m_text;
    };
}
