#include "pch.h"
#include "Li.h"
#include "Li.g.cpp"
#include "ElementAutomationPeer.h"
#include <winrt/NativeScript.Mason.h>
#include "PanelCore.h"
#include "Text.h"
#include "VisualApply.h"

using namespace winrt;
using namespace winrt::Windows::Foundation;

namespace
{
    namespace nsm = winrt::NativeScript::Mason;
}

namespace winrt::NativeScript::Mason::implementation
{
    Li::Li()
    {
        m_engine = nsm::Mason::Instance();
        m_node = m_engine.CreateListItemNode();
    }

    void Li::Invalidate()
    {
        InvalidateMeasure();
        InvalidateArrange();
    }

    void Li::SyncFirstText()
    {
        auto self = get_strong().as<winrt::xaml::UIElement>();
        auto first = Text::FirstIn(self);
        auto before = m_first.get();
        if (before == first) return;
        if (before) winrt::get_self<Text>(before)->StopMarking(self);
        if (first) winrt::get_self<Text>(first)->Mark(self);
        m_first = first ? winrt::make_weak(first) : winrt::weak_ref<nsm::Text>{};
    }

    void Li::RefreshMarker()
    {
        if (auto first = m_first.get()) winrt::get_self<Text>(first)->RefreshMarker();
    }

    winrt::xaml::Automation::Peers::AutomationPeer Li::OnCreateAutomationPeer()
    {
        return winrt::make<ElementAutomationPeer>(get_strong().as<winrt::xaml::FrameworkElement>());
    }

    Size Li::MeasureOverride(Size const& availableSize)
    {
        if (!m_node) return Size{ 0, 0 };
        SyncFirstText();
        return mason_panel::Measure(m_engine, m_node, get_strong().as<winrt::xaml::UIElement>(), Children(), availableSize);
    }

    Size Li::ArrangeOverride(Size const& finalSize)
    {
        if (!m_node) return finalSize;
        SyncFirstText();
        auto result = mason_panel::Arrange(get_strong().as<winrt::xaml::UIElement>(), m_node, Children(), finalSize);
        mason_visual::Apply(get_strong().as<winrt::xaml::UIElement>(), m_node, finalSize.Width, finalSize.Height, m_visual);
        mason_cssmask::RepaintTextClips(get_strong().as<winrt::xaml::UIElement>(), false);
        return result;
    }
}
