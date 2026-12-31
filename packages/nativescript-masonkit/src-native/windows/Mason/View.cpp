#include "pch.h"
#include "View.h"
#include "View.g.cpp"
#include <winrt/NativeScript.Mason.h>
#include "PanelCore.h"
#include "VisualApply.h"
#include "BufferUtil.h"
#include "Events.h"
#include "Focus.h"
#include "Text.h"
#include "Aria.h"
#include "ElementAutomationPeer.h"
using namespace winrt;
using namespace winrt::Windows::Foundation;

namespace
{
    namespace nsm = winrt::NativeScript::Mason;

    nsm::Node CreateNodeForKind(nsm::Mason const& engine, int32_t kind)
    {
        switch (kind)
        {
        case 1: return engine.CreateTextNode(false);
        case 2: return engine.CreateImageNode();
        case 3: return engine.CreateButtonNode();
        case 4: return engine.CreateListItemNode();
        default: return engine.CreateNode(false);
        }
    }
}

namespace winrt::NativeScript::Mason::implementation
{
    View::View(int32_t nodeKind)
    {
        m_engine = nsm::Mason::Instance();
        m_nodeKind = nodeKind;
        m_node = CreateNodeForKind(m_engine, nodeKind);

        Loaded([weak = get_weak()](winrt::Windows::Foundation::IInspectable const&, winrt::xaml::RoutedEventArgs const&)
        {
            auto self = weak.get();
            if (!self || !self->m_node) return;
            if (self->m_laidOut && !self->m_node.IsDirty()) return;
            if (mason_panel::HasMasonAncestor(self->get_strong().as<winrt::xaml::UIElement>())) return;
            self->m_node.MarkDirty();
            self->InvalidateMeasure();
            self->InvalidateArrange();
        });

        Unloaded([weak = get_weak()](winrt::Windows::Foundation::IInspectable const&, winrt::xaml::RoutedEventArgs const&)
        {
            if (auto self = weak.get()) self->m_laidOut = false;
        });
    }

    void View::Invalidate()
    {
        InvalidateMeasure();
        InvalidateArrange();
    }

    void View::SyncStyle(int32_t d0, int32_t d1, int32_t d2, int32_t d3)
    {
        m_visual.styleDirty = true;
        mason_leaf::StyleSynced(get_strong().as<winrt::xaml::UIElement>(), m_node, mason_leaf::DirtyWords(d0, d1, d2, d3));
    }

    Size View::MeasureOverride(Size const& availableSize)
    {
        if (!m_node) return Size{ 0, 0 };
        // Children added to a closed details since the last pass are hidden before they're synced.
        if (m_role == 1)
        {
            if (!mason_panel::HasMasonAncestor(get_strong().as<winrt::xaml::UIElement>())) mason_content::Flush();
            HideClosedContent(false);
        }
        return mason_panel::Measure(m_engine, m_node, get_strong().as<winrt::xaml::UIElement>(), Children(), availableSize);
    }

    Size View::ArrangeOverride(Size const& finalSize)
    {
        if (!m_node) return finalSize;
        m_laidOut = true;
        auto result = mason_panel::Arrange(get_strong().as<winrt::xaml::UIElement>(), m_node, Children(), finalSize);
        mason_visual::Apply(get_strong().as<winrt::xaml::UIElement>(), m_node, finalSize.Width, finalSize.Height, m_visual);
        mason_cssmask::RepaintTextClips(get_strong().as<winrt::xaml::UIElement>(), false);
        return result;
    }

    // ---- <details> / <summary> ---------------------------------------------------------------

    namespace
    {
        constexpr int32_t kDetails = 1;
        constexpr int32_t kSummary = 2;

        // A summary's marker is drawn by its text.
        void RefreshMarkers(nsm::View const& summary)
        {
            for (auto const& child : summary.Children())
            {
                if (auto text = child.try_as<nsm::Text>()) winrt::get_self<winrt::NativeScript::Mason::implementation::Text>(text)->RefreshMarker();
            }
        }

        // The View a panel child stands for: itself, or the content of its ScrollViewer host.
        nsm::View ViewOf(winrt::xaml::UIElement const& child)
        {
            if (auto view = child.try_as<nsm::View>()) return view;
            if (auto host = child.try_as<winrt::xaml::Controls::ScrollViewer>()) return host.Content().try_as<nsm::View>();
            return nullptr;
        }
    }

    void View::Role(int32_t value)
    {
        if (m_role == value) return;
        const bool wasDetails = m_role == kDetails;
        m_role = value;
        if (m_role == kSummary && !m_tapHooked)
        {
            m_tapHooked = true;
            Tapped([weak = get_weak()](auto&&, winrt::xaml::Input::TappedRoutedEventArgs const& e)
            {
                // The click may be sent from an ancestor, after this handler.
                auto toggle = [weak, e]
                {
                    if (mason_events::IsPrevented(e)) return;
                    if (auto self = weak.get()) self->Activate();
                };
                auto queue = winrt::xaml_dispatching::DispatcherQueue::GetForCurrentThread();
                if (!queue || !queue.TryEnqueue(toggle)) toggle();
            });
        }
        mason_focus::Sync(get_strong().as<winrt::xaml::UIElement>());
        if (wasDetails || m_role == kDetails) HideClosedContent(true);
        // Its text was built before it was a summary: the marker goes in now.
        RefreshMarkers(*this);
    }

    void View::Open(bool value)
    {
        if (m_open == value) return;
        m_open = value;
        HideClosedContent(true);
        RefreshSummary();
    }

    nsm::View View::Details()
    {
        if (m_role != kSummary) return nullptr;
        auto fe = get_strong().as<winrt::xaml::FrameworkElement>();
        auto parent = fe.Parent();
        if (auto host = parent.try_as<winrt::xaml::Controls::ScrollViewer>()) parent = host.Parent();
        auto details = parent.try_as<nsm::View>();
        return details && winrt::get_self<View>(details)->m_role == kDetails ? details : nullptr;
    }

    void View::Activate()
    {
        auto details = Details();
        if (!details) return;
        auto* impl = winrt::get_self<View>(details);
        impl->Open(!impl->m_open);
        mason_events::Dispatch(details, L"toggle", false, impl->m_open ? L"open" : L"closed");
    }

    // A closed details lays out only its first summary: the rest is collapsed (and so left out of
    // its Mason children) for as long as it's closed.
    void View::HideClosedContent(bool resync)
    {
        winrt::xaml::UIElement summary{ nullptr };
        if (m_role == kDetails)
        {
            for (auto const& child : Children())
            {
                auto view = ViewOf(child);
                if (view && winrt::get_self<View>(view)->m_role == kSummary)
                {
                    summary = child;
                    break;
                }
            }
        }
        const bool closed = m_role == kDetails && !m_open;
        for (auto const& child : Children())
        {
            if (mason_filter::AsHost(child)) continue;
            mason_leaf::SetHidden(child, mason_leaf::HiddenByDetails, closed && child != summary, resync);
        }
    }

    // The summary's marker and its expanded state follow the details.
    void View::RefreshSummary()
    {
        for (auto const& child : Children())
        {
            auto view = ViewOf(child);
            if (!view || winrt::get_self<View>(view)->m_role != kSummary) continue;
            RefreshMarkers(view);
            mason_aria::ExpandedChanged(view, m_open);
            break;
        }
    }

    winrt::xaml::Automation::Peers::AutomationPeer View::OnCreateAutomationPeer()
    {
        // A plain box has none: its children are its parent's.
        if (!mason_aria::IsExposed(get_strong().as<winrt::xaml::UIElement>())) return base_type::OnCreateAutomationPeer();
        return winrt::make<ElementAutomationPeer>(get_strong().as<winrt::xaml::FrameworkElement>());
    }
}
