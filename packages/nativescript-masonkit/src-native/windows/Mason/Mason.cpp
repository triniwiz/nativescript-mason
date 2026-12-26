#include "pch.h"
#include "Mason.h"
#include "Mason.g.cpp"
#include "Node.h"
#include "Aria.h"
#include "ChildContent.h"
#include "Css.h"
#include "PanelCore.h"
#include "Events.h"
#include "Focus.h"
#include "Geometry.h"
#include "Hover.h"
#include "Viewport.h"
#include <winrt/Windows.Storage.Streams.h>

using namespace winrt;

namespace
{
    namespace nsm = winrt::NativeScript::Mason;
}

namespace winrt::NativeScript::Mason::implementation
{
    Mason::Mason()
    {
        m_ptr = mason_init();
    }

    Mason::~Mason()
    {
        if (m_ptr != nullptr)
        {
            mason_release(m_ptr);
            m_ptr = nullptr;
        }
    }

    nsm::Mason Mason::Instance()
    {
        static nsm::Mason s_instance = winrt::make<Mason>();
        return s_instance;
    }

    void Mason::Clear()
    {
        mason_clear(m_ptr);
    }

    void Mason::SetDeviceScale(float scale)
    {
        mason_set_device_scale(m_ptr, scale);
    }

    bool Mason::Preflight()
    {
        return mason_get_preflight();
    }

    void Mason::Preflight(bool value)
    {
        // Sets the global flag and re-seeds this engine's arena defaults.
        mason_set_preflight(m_ptr, value);
    }

    nsm::Node Mason::CreateNode(bool anonymous)
    {
        auto keepAlive = get_strong().as<winrt::Windows::Foundation::IInspectable>();
        return implementation::Node::Wrap(keepAlive, m_ptr, mason_node_new_node(m_ptr, anonymous));
    }

    nsm::Node Mason::CreateTextNode(bool anonymous)
    {
        auto keepAlive = get_strong().as<winrt::Windows::Foundation::IInspectable>();
        return implementation::Node::Wrap(keepAlive, m_ptr, mason_node_new_text_node(m_ptr, anonymous));
    }

    nsm::Node Mason::CreateImageNode()
    {
        auto keepAlive = get_strong().as<winrt::Windows::Foundation::IInspectable>();
        return implementation::Node::Wrap(keepAlive, m_ptr, mason_node_new_image_node(m_ptr));
    }

    nsm::Node Mason::CreateButtonNode()
    {
        auto keepAlive = get_strong().as<winrt::Windows::Foundation::IInspectable>();
        return implementation::Node::Wrap(keepAlive, m_ptr, mason_node_new_button_node(m_ptr));
    }

    nsm::Node Mason::CreateLineBreakNode()
    {
        auto keepAlive = get_strong().as<winrt::Windows::Foundation::IInspectable>();
        return implementation::Node::Wrap(keepAlive, m_ptr, mason_node_new_line_break_node(m_ptr));
    }

    nsm::Node Mason::CreateListItemNode()
    {
        auto keepAlive = get_strong().as<winrt::Windows::Foundation::IInspectable>();
        return implementation::Node::Wrap(keepAlive, m_ptr, mason_node_new_list_item_node(m_ptr));
    }

    void Mason::PrintTree(nsm::Node const& node)
    {
        if (!node) return;
        mason_print_tree(m_ptr, winrt::get_self<implementation::Node>(node)->NodePtr());
    }

    winrt::Windows::Storage::Streams::IBuffer Mason::StyleValues(nsm::IMasonElement const& element)
    {
        if (!element) return nullptr;
        auto node = element.Node();
        return node ? node.Style().Values() : nullptr;
    }

    winrt::Windows::Storage::Streams::IBuffer Mason::ForeignStyleValues(winrt::xaml::UIElement const& element)
    {
        if (!element) return nullptr;
        return mason_panel::ForeignLeaf(*this, element).Style().Values();
    }

    void Mason::SyncForeignStyle(winrt::xaml::UIElement const& element, int32_t d0, int32_t d1, int32_t d2, int32_t d3)
    {
        if (!element) return;
        if (!mason_leaf::AnyDirty(mason_leaf::DirtyWords(d0, d1, d2, d3), mason_leaf::kLayoutKeys)) return;
        mason_leaf::StyleChanged(element, mason_panel::ForeignLeaf(*this, element));
    }

    void Mason::ReparentChild(winrt::xaml::Controls::Panel const& parent, winrt::xaml::UIElement const& child, int32_t index)
    {
        Css::ReparentChild(parent, child, index);
        mason_events::SubtreeChanged(parent);
    }

    void Mason::RemoveChild(winrt::xaml::Controls::Panel const& parent, winrt::xaml::UIElement const& child)
    {
        Css::RemoveChild(parent, child);
        mason_events::SubtreeChanged(parent);
    }

    void Mason::InsertContent(winrt::xaml::UIElement const& parent, winrt::xaml::UIElement const& item, int32_t index)
    {
        mason_content::Insert(parent, item, index);
    }

    void Mason::RemoveContent(winrt::xaml::UIElement const& parent, winrt::xaml::UIElement const& item)
    {
        mason_content::Remove(parent, item);
    }

    void Mason::ClearContent(winrt::xaml::UIElement const& parent)
    {
        mason_content::Clear(parent);
    }

    void Mason::FlushContent()
    {
        mason_content::Flush();
    }

    void Mason::SetContentFont(winrt::xaml::UIElement const& element, hstring const& families)
    {
        mason_content::SetFont(element, families);
    }

    static void SetPercent(winrt::xaml::UIElement const& element, bool horizontal, float fraction)
    {
        auto fe = element.try_as<winrt::xaml::FrameworkElement>();
        if (!fe) return;
        fe.SetValue(mason_panel::PercentProperty(horizontal), winrt::box_value(static_cast<double>(fraction)));
        // The parent syncs its children's boxes when it measures.
        if (auto parent = fe.Parent().try_as<winrt::xaml::UIElement>()) parent.InvalidateMeasure();
        mason_leaf::InvalidateLayoutRoot(element);
    }

    void Mason::SetPercentWidth(winrt::xaml::UIElement const& element, float fraction)
    {
        SetPercent(element, true, fraction);
    }

    void Mason::SetPercentHeight(winrt::xaml::UIElement const& element, float fraction)
    {
        SetPercent(element, false, fraction);
    }

    int64_t Mason::AddEventListener(winrt::xaml::UIElement const& element, hstring const& type, nsm::EventListener const& listener)
    {
        return mason_events::Add(element, type, listener);
    }

    winrt::Windows::Foundation::IInspectable Mason::ElementFromPoint(winrt::xaml::UIElement const& element, float x, float y)
    {
        return mason_events::ElementAt(element, x, y);
    }

    void Mason::RemoveEventListener(winrt::xaml::UIElement const& element, hstring const& type, int64_t id)
    {
        mason_events::Remove(element, type, id);
    }

    void Mason::SetPointerEvents(winrt::xaml::UIElement const& element, int32_t value)
    {
        mason_events::SetPointerEvents(element, value);
    }

    void Mason::SetDisabled(winrt::xaml::UIElement const& element, bool disabled)
    {
        mason_focus::SetDisabled(element, disabled);
    }

    void Mason::SetTabIndex(winrt::xaml::UIElement const& element, int32_t value)
    {
        mason_focus::SetTabIndex(element, value);
    }

    bool Mason::Focus(winrt::xaml::UIElement const& element)
    {
        return mason_focus::Focus(element);
    }

    void Mason::Blur(winrt::xaml::UIElement const& element)
    {
        mason_focus::Blur(element);
    }

    bool Mason::IsFocusVisible(winrt::xaml::UIElement const& element)
    {
        return mason_focus::IsVisible(element);
    }

    void Mason::SetFocusRing(winrt::xaml::UIElement const& element, bool on)
    {
        mason_focus::SetRing(element, on);
    }

    void Mason::SetAria(winrt::xaml::UIElement const& element, hstring const& name, hstring const& value)
    {
        mason_aria::Set(element, name, value);
    }

    void Mason::SetCursor(winrt::xaml::UIElement const& element, hstring const& name)
    {
        mason_hover::SetCursor(element, name);
    }

    void Mason::RequestViewport(winrt::xaml::UIElement const& element)
    {
        mason_viewport::Request(element);
    }

    void Mason::SetListPosition(winrt::xaml::UIElement const& element, int32_t position, int32_t count)
    {
        mason_viewport::SetListPosition(element, position, count);
    }

    void Mason::SetTitle(winrt::xaml::UIElement const& element, hstring const& text)
    {
        mason_hover::SetTitle(element, text);
    }

    bool Mason::SetPointerCapture(winrt::xaml::UIElement const& element, int32_t pointerId)
    {
        return mason_events::SetPointerCapture(element, pointerId);
    }

    void Mason::ReleasePointerCapture(winrt::xaml::UIElement const& element, int32_t pointerId)
    {
        mason_events::ReleasePointerCapture(element, pointerId);
    }

    bool Mason::HasPointerCapture(winrt::xaml::UIElement const& element, int32_t pointerId)
    {
        return mason_events::HasPointerCapture(element, pointerId);
    }

    double Mason::ScrollLeft(winrt::xaml::UIElement const& element)
    {
        return mason_scroll::Offset(element, false);
    }

    double Mason::ScrollTop(winrt::xaml::UIElement const& element)
    {
        return mason_scroll::Offset(element, true);
    }

    double Mason::ScrollWidth(winrt::xaml::UIElement const& element)
    {
        return mason_scroll::ScrollSize(element, false);
    }

    double Mason::ScrollHeight(winrt::xaml::UIElement const& element)
    {
        return mason_scroll::ScrollSize(element, true);
    }

    double Mason::ClientWidth(winrt::xaml::UIElement const& element)
    {
        return mason_scroll::ClientSize(element, false);
    }

    double Mason::ClientHeight(winrt::xaml::UIElement const& element)
    {
        return mason_scroll::ClientSize(element, true);
    }

    winrt::xaml::UIElement Mason::HostRoot(winrt::xaml::UIElement const& element)
    {
        auto wrap = mason_scroll::MakeRootWrap();
        nsm::Css::ReparentChild(wrap, element, 0);
        return wrap;
    }

    void Mason::ReleaseRoot(winrt::xaml::UIElement const& element)
    {
        if (element) mason_scroll::UnwrapRoot(element);
    }

    void Mason::ScrollTo(winrt::xaml::UIElement const& element, double left, double top, bool smooth)
    {
        mason_scroll::ScrollTo(element, left, top, smooth);
    }

    void Mason::ScrollRelative(winrt::xaml::UIElement const& element, double left, double top, bool smooth)
    {
        mason_scroll::ScrollTo(element, left, top, smooth, true);
    }

    hstring Mason::ClientRects(winrt::xaml::UIElement const& element)
    {
        return to_hstring(mason_geometry::ClientRects(element));
    }

    hstring Mason::OffsetBox(winrt::xaml::UIElement const& element, winrt::xaml::UIElement const& ancestor)
    {
        return to_hstring(mason_geometry::OffsetBox(element, ancestor));
    }

    void Mason::ScrollIntoView(winrt::xaml::UIElement const& element, int32_t block, int32_t inlineMode, bool smooth)
    {
        mason_scroll::ScrollIntoView(element, block, inlineMode, smooth);
    }
}
