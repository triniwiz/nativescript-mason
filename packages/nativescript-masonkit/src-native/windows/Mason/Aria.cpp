#include "pch.h"
#include "Aria.h"
#include "Events.h"
#include "Focus.h"
#include "Hover.h"
#include "Text.h"
#include "View.h"
#include <algorithm>
#include <cwctype>
#include <string_view>
#include <unordered_map>

namespace
{
    namespace nsm = winrt::NativeScript::Mason;
    namespace mux = winrt::xaml;
    namespace muxc = winrt::xaml::Controls;
    namespace automation = winrt::xaml::Automation;
    namespace peers = winrt::xaml::Automation::Peers;
    namespace provider = winrt::xaml::Automation::Provider;
    using automation::AutomationProperties;
    using peers::AutomationControlType;
    using winrt::Windows::Foundation::IInspectable;

    constexpr int32_t kSummary = 2;

    struct State
    {
        winrt::weak_ref<mux::UIElement> element;
        std::unordered_map<std::wstring, winrt::hstring> attributes;
    };

    bool g_live = false;

    const std::unordered_map<std::wstring_view, AutomationControlType> kControlTypes{
        { L"alert", AutomationControlType::Group },
        { L"alertdialog", AutomationControlType::Pane },
        { L"application", AutomationControlType::Pane },
        { L"article", AutomationControlType::Group },
        { L"banner", AutomationControlType::Group },
        { L"blockquote", AutomationControlType::Group },
        { L"button", AutomationControlType::Button },
        { L"cell", AutomationControlType::DataItem },
        { L"checkbox", AutomationControlType::CheckBox },
        { L"columnheader", AutomationControlType::HeaderItem },
        { L"combobox", AutomationControlType::ComboBox },
        { L"complementary", AutomationControlType::Group },
        { L"contentinfo", AutomationControlType::Group },
        { L"dialog", AutomationControlType::Pane },
        { L"document", AutomationControlType::Document },
        { L"feed", AutomationControlType::Group },
        { L"figure", AutomationControlType::Group },
        { L"form", AutomationControlType::Group },
        { L"generic", AutomationControlType::Group },
        { L"grid", AutomationControlType::DataGrid },
        { L"gridcell", AutomationControlType::DataItem },
        { L"group", AutomationControlType::Group },
        { L"heading", AutomationControlType::Text },
        { L"image", AutomationControlType::Image },
        { L"img", AutomationControlType::Image },
        { L"link", AutomationControlType::Hyperlink },
        { L"list", AutomationControlType::List },
        { L"listbox", AutomationControlType::List },
        { L"listitem", AutomationControlType::ListItem },
        { L"log", AutomationControlType::Group },
        { L"main", AutomationControlType::Group },
        { L"menu", AutomationControlType::Menu },
        { L"menubar", AutomationControlType::MenuBar },
        { L"menuitem", AutomationControlType::MenuItem },
        { L"menuitemcheckbox", AutomationControlType::CheckBox },
        { L"menuitemradio", AutomationControlType::RadioButton },
        { L"meter", AutomationControlType::ProgressBar },
        { L"navigation", AutomationControlType::Group },
        { L"none", AutomationControlType::Group },
        { L"note", AutomationControlType::Group },
        { L"option", AutomationControlType::ListItem },
        { L"paragraph", AutomationControlType::Text },
        { L"presentation", AutomationControlType::Group },
        { L"progressbar", AutomationControlType::ProgressBar },
        { L"radio", AutomationControlType::RadioButton },
        { L"radiogroup", AutomationControlType::List },
        { L"region", AutomationControlType::Group },
        { L"row", AutomationControlType::DataItem },
        { L"rowgroup", AutomationControlType::Group },
        { L"rowheader", AutomationControlType::HeaderItem },
        { L"scrollbar", AutomationControlType::ScrollBar },
        { L"search", AutomationControlType::Group },
        { L"searchbox", AutomationControlType::Edit },
        { L"separator", AutomationControlType::Separator },
        { L"slider", AutomationControlType::Slider },
        { L"spinbutton", AutomationControlType::Spinner },
        { L"status", AutomationControlType::Group },
        { L"switch", AutomationControlType::Button },
        { L"tab", AutomationControlType::TabItem },
        { L"table", AutomationControlType::Table },
        { L"tablist", AutomationControlType::Tab },
        { L"tabpanel", AutomationControlType::Pane },
        { L"text", AutomationControlType::Text },
        { L"textbox", AutomationControlType::Edit },
        { L"timer", AutomationControlType::Group },
        { L"toolbar", AutomationControlType::ToolBar },
        { L"tooltip", AutomationControlType::ToolTip },
        { L"tree", AutomationControlType::Tree },
        { L"treegrid", AutomationControlType::DataGrid },
        { L"treeitem", AutomationControlType::TreeItem },
    };

    bool OneOf(std::wstring_view value, std::initializer_list<std::wstring_view> list)
    {
        return std::find(list.begin(), list.end(), value) != list.end();
    }

    void* KeyOf(IInspectable const& element)
    {
        return winrt::get_abi(element.as<winrt::Windows::Foundation::IUnknown>());
    }

    std::unordered_map<void*, State>& States()
    {
        static auto* states = new std::unordered_map<void*, State>();
        return *states;
    }

    State* Find(mux::UIElement const& element)
    {
        auto& states = States();
        auto it = states.find(KeyOf(element));
        if (it == states.end()) return nullptr;
        if (!it->second.element.get())
        {
            states.erase(it);
            return nullptr;
        }
        return &it->second;
    }

    winrt::hstring Attribute(mux::UIElement const& element, std::wstring_view name)
    {
        auto* state = Find(element);
        if (!state) return {};
        auto it = state->attributes.find(std::wstring(name));
        return it == state->attributes.end() ? winrt::hstring{} : it->second;
    }

    bool IsInput(IInspectable const& element)
    {
        return element.try_as<nsm::Input>() || element.try_as<nsm::TextArea>();
    }

    bool IsSummary(mux::UIElement const& element)
    {
        auto view = element.try_as<nsm::View>();
        return view && view.Role() == kSummary;
    }

    // The first role in the list that's known, else the element's own.
    std::wstring_view RoleOf(mux::UIElement const& element)
    {
        const auto value = Attribute(element, L"role");
        for (std::wstring_view rest = value; !rest.empty();)
        {
            const auto end = (std::min)(rest.find(L' '), rest.size());
            if (auto it = kControlTypes.find(rest.substr(0, end)); it != kControlTypes.end()) return it->first;
            rest.remove_prefix((std::min)(end + 1, rest.size()));
        }
        if (auto text = element.try_as<nsm::Text>())
        {
            auto* self = winrt::get_self<nsm::implementation::Text>(text);
            return self->IsButton() ? L"button" : self->IsLink() ? L"link" : self->IsListItem() ? L"listitem" : L"text";
        }
        if (IsSummary(element)) return L"button";
        if (element.try_as<nsm::Li>()) return L"listitem";
        if (element.try_as<nsm::List>()) return L"list";
        if (element.try_as<nsm::Image>()) return L"img";
        return L"";
    }

    bool NamedByContent(std::wstring_view role)
    {
        return OneOf(role, { L"button", L"cell", L"checkbox", L"columnheader", L"gridcell", L"heading", L"link", L"menuitem", L"menuitemcheckbox",
            L"menuitemradio", L"option", L"radio", L"row", L"rowheader", L"switch", L"tab", L"tooltip", L"treeitem" });
    }

    mux::FrameworkElement TargetOf(mux::UIElement const& element)
    {
        if (!IsInput(element)) return element.try_as<mux::FrameworkElement>();
        auto children = element.as<muxc::Panel>().Children();
        for (auto const& child : children)
        {
            if (auto control = child.try_as<muxc::Control>()) return control;
        }
        return children.Size() ? children.GetAt(0).try_as<mux::FrameworkElement>() : nullptr;
    }

    double Number(winrt::hstring const& value, double fallback)
    {
        wchar_t* end = nullptr;
        const double number = std::wcstod(value.c_str(), &end);
        return end != value.c_str() && std::isfinite(number) ? number : fallback;
    }

    automation::ToggleState ToggleStateOf(std::wstring_view value)
    {
        return value == L"true" ? automation::ToggleState::On : value == L"mixed" ? automation::ToggleState::Indeterminate : automation::ToggleState::Off;
    }

    automation::ExpandCollapseState ExpandStateOf(bool open)
    {
        return open ? automation::ExpandCollapseState::Expanded : automation::ExpandCollapseState::Collapsed;
    }

    bool IsRadio(std::wstring_view role) { return OneOf(role, { L"radio", L"menuitemradio" }); }

    bool IsSelected(mux::UIElement const& element)
    {
        return Attribute(element, IsRadio(RoleOf(element)) ? L"aria-checked" : L"aria-selected") == L"true";
    }

    bool IsOpen(mux::UIElement const& element)
    {
        if (!IsSummary(element)) return Attribute(element, L"aria-expanded") == L"true";
        auto details = winrt::get_self<nsm::implementation::View>(element.as<nsm::View>())->Details();
        return details && details.Open();
    }

    void Click(mux::UIElement const& element)
    {
        auto text = element.try_as<nsm::Text>();
        if (text && text.IsButton()) winrt::get_self<nsm::implementation::Text>(text)->RaiseInvoked();
        else mason_focus::Click(element);
    }

    // UI Automation acts on an element by clicking it, as browsers have it do.
    struct Provider : winrt::implements<Provider, provider::IInvokeProvider, provider::IToggleProvider, provider::IExpandCollapseProvider,
        provider::ISelectionItemProvider, provider::IRangeValueProvider>
    {
        explicit Provider(mux::UIElement const& element) : m_element(element) {}

        void Invoke() { Act(true); }

        automation::ToggleState ToggleState()
        {
            auto element = m_element.get();
            if (!element) return automation::ToggleState::Off;
            const auto checked = Attribute(element, L"aria-checked");
            return ToggleStateOf(checked.empty() ? Attribute(element, L"aria-pressed") : checked);
        }
        void Toggle() { Act(true); }

        automation::ExpandCollapseState ExpandCollapseState()
        {
            auto element = m_element.get();
            return ExpandStateOf(element && IsOpen(element));
        }
        void Expand() { if (auto element = m_element.get()) Act(!IsOpen(element)); }
        void Collapse() { if (auto element = m_element.get()) Act(IsOpen(element)); }

        bool IsSelected()
        {
            auto element = m_element.get();
            return element && ::IsSelected(element);
        }
        provider::IRawElementProviderSimple SelectionContainer() { return nullptr; }
        void Select() { Act(!IsSelected()); }
        void AddToSelection() { Act(!IsSelected()); }
        void RemoveFromSelection() { Act(IsSelected()); }

        bool IsReadOnly() { return true; }
        double Minimum() { return Read(L"aria-valuemin", 0.0); }
        double Maximum() { return Read(L"aria-valuemax", 100.0); }
        double Value() { return Read(L"aria-valuenow", Minimum()); }
        double SmallChange() { return 0.0; }
        double LargeChange() { return 0.0; }
        void SetValue(double) { throw winrt::hresult_not_implemented(); }

    private:
        double Read(std::wstring_view name, double fallback)
        {
            auto element = m_element.get();
            return element ? Number(Attribute(element, name), fallback) : fallback;
        }
        void Act(bool changes)
        {
            auto element = m_element.get();
            if (element && changes) Click(element);
        }

        winrt::weak_ref<mux::UIElement> m_element;
    };

    struct ValueText : winrt::implements<ValueText, provider::IValueProvider>
    {
        explicit ValueText(mux::UIElement const& element) : m_element(element) {}

        bool IsReadOnly() { return true; }
        winrt::hstring Value()
        {
            auto element = m_element.get();
            return element ? Attribute(element, L"aria-valuetext") : winrt::hstring{};
        }
        void SetValue(winrt::hstring const&) { throw winrt::hresult_not_implemented(); }

    private:
        winrt::weak_ref<mux::UIElement> m_element;
    };

    void Write(mux::DependencyObject const& target, mux::DependencyProperty const& property, IInspectable const& value)
    {
        if (value) target.SetValue(property, value);
        else target.ClearValue(property);
    }

    IInspectable Text(winrt::hstring const& value)
    {
        return value.empty() ? nullptr : winrt::box_value(value);
    }

    IInspectable Count(winrt::hstring const& value)
    {
        const auto number = static_cast<int32_t>(Number(value, 0.0));
        return number > 0 ? winrt::box_value(number) : nullptr;
    }

    void WriteLevel(mux::UIElement const& element, mux::DependencyObject const& target)
    {
        const auto value = Attribute(element, L"aria-level");
        const bool heading = RoleOf(element) == L"heading";
        const auto level = std::clamp(static_cast<int32_t>(Number(value, 2.0)), 1, 9);
        Write(target, AutomationProperties::HeadingLevelProperty(),
            heading ? winrt::box_value(static_cast<peers::AutomationHeadingLevel>(level)) : nullptr);
        Write(target, AutomationProperties::LevelProperty(), heading ? nullptr : Count(value));
    }

    void WriteDialog(mux::UIElement const& element, mux::DependencyObject const& target)
    {
        const bool dialog = OneOf(RoleOf(element), { L"dialog", L"alertdialog" }) || Attribute(element, L"aria-modal") == L"true";
        Write(target, AutomationProperties::IsDialogProperty(), dialog ? winrt::box_value(true) : nullptr);
    }

    std::wstring_view LiveOf(mux::UIElement const& element)
    {
        const auto live = Attribute(element, L"aria-live");
        if (live == L"assertive") return L"assertive";
        if (live == L"polite") return L"polite";
        if (!live.empty()) return L"off";
        const auto role = Attribute(element, L"role");
        return role == L"alert" ? L"assertive" : OneOf(role, { L"status", L"log" }) ? L"polite" : L"";
    }

    void WriteLive(mux::UIElement const& element, mux::DependencyObject const& target)
    {
        using peers::AutomationLiveSetting;
        const auto live = LiveOf(element);
        const bool on = !live.empty() && live != L"off";
        g_live = g_live || on;
        Write(target, AutomationProperties::LiveSettingProperty(),
            on ? winrt::box_value(live == L"assertive" ? AutomationLiveSetting::Assertive : AutomationLiveSetting::Polite) : nullptr);
    }

    void WriteLandmark(mux::UIElement const& element, mux::DependencyObject const& target)
    {
        using peers::AutomationLandmarkType;
        const auto role = RoleOf(element);
        const auto type = role == L"main" ? AutomationLandmarkType::Main
            : role == L"navigation" ? AutomationLandmarkType::Navigation
            : role == L"search" ? AutomationLandmarkType::Search
            : role == L"form" ? AutomationLandmarkType::Form
            : OneOf(role, { L"banner", L"complementary", L"contentinfo", L"region" }) ? AutomationLandmarkType::Custom
            : AutomationLandmarkType::None;
        Write(target, AutomationProperties::LandmarkTypeProperty(), type == AutomationLandmarkType::None ? nullptr : winrt::box_value(type));
    }

    void Apply(mux::UIElement const& element, std::wstring_view name, winrt::hstring const& value)
    {
        auto target = TargetOf(element);
        if (!target) return;
        const bool on = value == L"true";
        if (name == L"role")
        {
            WriteLevel(element, target);
            WriteDialog(element, target);
            WriteLive(element, target);
            WriteLandmark(element, target);
        }
        else if (name == L"aria-label") Write(target, AutomationProperties::NameProperty(), Text(value));
        else if (name == L"aria-description") Write(target, AutomationProperties::HelpTextProperty(), Text(value.empty() ? mason_hover::Title(element) : value));
        else if (name == L"aria-roledescription") Write(target, AutomationProperties::LocalizedControlTypeProperty(), Text(value));
        else if (name == L"aria-keyshortcuts") Write(target, AutomationProperties::AcceleratorKeyProperty(), Text(value));
        else if (name == L"aria-posinset") Write(target, AutomationProperties::PositionInSetProperty(), Count(value));
        else if (name == L"aria-setsize") Write(target, AutomationProperties::SizeOfSetProperty(), Count(value));
        else if (name == L"aria-required") Write(target, AutomationProperties::IsRequiredForFormProperty(), on ? winrt::box_value(true) : nullptr);
        else if (name == L"aria-invalid")
            Write(target, AutomationProperties::IsDataValidForFormProperty(), value.empty() || value == L"false" ? nullptr : winrt::box_value(false));
        else if (name == L"aria-hidden")
            Write(target, AutomationProperties::AccessibilityViewProperty(), on ? winrt::box_value(peers::AccessibilityView::Raw) : nullptr);
        else if (name == L"aria-level") WriteLevel(element, target);
        else if (name == L"aria-modal") WriteDialog(element, target);
        else if (name == L"aria-live") WriteLive(element, target);
    }

    void RaiseChange(mux::UIElement const& element, std::wstring_view name, winrt::hstring const& before, winrt::hstring const& value)
    {
        auto peer = peers::FrameworkElementAutomationPeer::FromElement(element);
        if (!peer) return;
        const bool was = before == L"true";
        const bool is = value == L"true";
        if (name == L"aria-disabled")
        {
            peer.RaisePropertyChangedEvent(automation::AutomationElementIdentifiers::IsEnabledProperty(), winrt::box_value(!was), winrt::box_value(!is));
        }
        else if (name == L"aria-expanded") mason_aria::ExpandedChanged(element, is);
        else if (name == L"aria-valuenow")
        {
            peer.RaisePropertyChangedEvent(automation::RangeValuePatternIdentifiers::ValueProperty(),
                winrt::box_value(Number(before, 0.0)), winrt::box_value(Number(value, 0.0)));
        }
        else if (name == L"aria-valuetext")
        {
            peer.RaisePropertyChangedEvent(automation::ValuePatternIdentifiers::ValueProperty(), winrt::box_value(before), winrt::box_value(value));
        }
        else if (name == L"aria-selected" || (name == L"aria-checked" && IsRadio(RoleOf(element))))
        {
            peer.RaisePropertyChangedEvent(automation::SelectionItemPatternIdentifiers::IsSelectedProperty(), winrt::box_value(was), winrt::box_value(is));
            if (is) peer.RaiseAutomationEvent(peers::AutomationEvents::SelectionItemPatternOnElementSelected);
        }
        else if (name == L"aria-checked" || name == L"aria-pressed")
        {
            peer.RaisePropertyChangedEvent(automation::TogglePatternIdentifiers::ToggleStateProperty(),
                winrt::box_value(ToggleStateOf(before)), winrt::box_value(ToggleStateOf(value)));
        }
    }

    void CollectText(mux::UIElement const& element, std::wstring& out, bool deep)
    {
        if (element.Visibility() == mux::Visibility::Collapsed || mason_aria::IsHidden(element)) return;
        const auto label = AutomationProperties::GetName(element);
        auto text = element.try_as<nsm::Text>();
        const auto own = !label.empty() ? label : text ? winrt::get_self<nsm::implementation::Text>(text)->AccessibleText() : winrt::hstring{};
        out.append(own).push_back(L' ');
        if (!deep || !label.empty() || IsInput(element)) return;
        if (auto panel = element.try_as<muxc::Panel>())
        {
            for (auto const& child : panel.Children()) CollectText(child, out, true);
        }
        else if (auto host = element.try_as<muxc::ScrollViewer>())
        {
            if (auto content = host.Content().try_as<mux::UIElement>()) CollectText(content, out, true);
        }
    }

    winrt::hstring TextOf(mux::UIElement const& element, bool deep = true)
    {
        std::wstring raw;
        CollectText(element, raw, deep);
        std::wstring out;
        for (const wchar_t ch : raw)
        {
            if (!std::iswspace(ch)) out.push_back(ch);
            else if (!out.empty() && out.back() != L' ') out.push_back(L' ');
        }
        if (!out.empty() && out.back() == L' ') out.pop_back();
        return winrt::hstring{ out };
    }
}

namespace mason_aria
{
    void Set(mux::UIElement const& element, winrt::hstring const& name, winrt::hstring const& value)
    {
        if (!element) return;
        const auto before = Attribute(element, name);
        if (before == value) return;
        auto* state = Find(element);
        if (!state)
        {
            state = &States()[KeyOf(element)];
            state->element = winrt::make_weak(element);
        }
        const std::wstring key{ name };
        if (value.empty()) state->attributes.erase(key);
        else state->attributes[key] = value;
        Apply(element, name, value);
        RaiseChange(element, name, before, value);
    }

    void SetPosition(mux::UIElement const& element, int32_t position, int32_t count)
    {
        for (auto const& [name, value] : { std::pair{ L"aria-posinset", position }, std::pair{ L"aria-setsize", count } })
        {
            if (Attribute(element, name).empty()) Apply(element, name, value > 0 ? winrt::to_hstring(value) : winrt::hstring{});
        }
    }

    void Reapply(mux::UIElement const& element)
    {
        auto* state = Find(element);
        if (!state) return;
        for (auto const& [name, value] : state->attributes) Apply(element, name, value);
    }

    bool IsHidden(mux::UIElement const& element) { return Attribute(element, L"aria-hidden") == L"true"; }

    bool IsDisabled(mux::UIElement const& element) { return Attribute(element, L"aria-disabled") == L"true" || mason_focus::IsDisabled(element); }

    bool IsExposed(mux::UIElement const& element)
    {
        auto* state = Find(element);
        return (state && !state->attributes.empty()) || !mason_hover::Title(element).empty() || !OneOf(RoleOf(element), { L"", L"text" }) || mason_focus::IsFocusable(element);
    }

    bool IsControl(mux::UIElement const& element)
    {
        if (IsHidden(element) || OneOf(RoleOf(element), { L"none", L"presentation" })) return false;
        return element.try_as<nsm::Text>() || IsExposed(element);
    }

    winrt::hstring Name(mux::UIElement const& element)
    {
        const auto label = AutomationProperties::GetName(element);
        if (!label.empty()) return label;
        const bool deep = NamedByContent(RoleOf(element));
        const auto text = deep || element.try_as<nsm::Text>() ? TextOf(element, deep) : winrt::hstring{};
        return text.empty() ? mason_hover::Title(element) : text;
    }

    winrt::hstring Description(mux::UIElement const& element)
    {
        const auto text = AutomationProperties::GetHelpText(element);
        return text.empty() || text != Name(element) ? text : winrt::hstring{};
    }

    AutomationControlType ControlType(mux::UIElement const& element)
    {
        auto it = kControlTypes.find(RoleOf(element));
        return it == kControlTypes.end() ? AutomationControlType::Group : it->second;
    }

    peers::AutomationOrientation Orientation(mux::UIElement const& element)
    {
        const auto value = Attribute(element, L"aria-orientation");
        return value == L"horizontal" ? peers::AutomationOrientation::Horizontal
            : value == L"vertical" ? peers::AutomationOrientation::Vertical
            : peers::AutomationOrientation::None;
    }

    IInspectable Pattern(mux::UIElement const& element, peers::PatternInterface pattern)
    {
        using peers::PatternInterface;
        const auto role = RoleOf(element);
        const auto has = [&](std::wstring_view name) { return !Attribute(element, name).empty(); };
        const bool toggles = OneOf(role, { L"checkbox", L"switch", L"menuitemcheckbox" }) || (role == L"button" && has(L"aria-pressed"));
        const bool selects = IsRadio(role) || OneOf(role, { L"tab", L"option" }) || has(L"aria-selected");
        bool provides = false;
        switch (pattern)
        {
        case PatternInterface::Invoke:
            provides = !toggles && !selects && (OneOf(role, { L"button", L"link", L"menuitem" }) || mason_events::HasListener(element, L"click"));
            break;
        case PatternInterface::Toggle: provides = toggles; break;
        case PatternInterface::SelectionItem: provides = selects; break;
        case PatternInterface::ExpandCollapse: provides = IsSummary(element) || has(L"aria-expanded"); break;
        case PatternInterface::RangeValue:
            provides = OneOf(role, { L"meter", L"progressbar", L"scrollbar", L"slider", L"spinbutton" }) && has(L"aria-valuenow");
            break;
        case PatternInterface::Value: return has(L"aria-valuetext") ? winrt::make<ValueText>(element) : nullptr;
        default: break;
        }
        return provides ? winrt::make<Provider>(element).as<IInspectable>() : nullptr;
    }

    void TitleChanged(mux::UIElement const& element) { Apply(element, L"aria-description", Attribute(element, L"aria-description")); }

    void ExpandedChanged(mux::UIElement const& element, bool open)
    {
        auto peer = peers::FrameworkElementAutomationPeer::FromElement(element);
        if (!peer) return;
        peer.RaisePropertyChangedEvent(automation::ExpandCollapsePatternIdentifiers::ExpandCollapseStateProperty(),
            winrt::box_value(ExpandStateOf(!open)), winrt::box_value(ExpandStateOf(open)));
    }

    bool HasLiveRegions() { return g_live; }

    void TextChanged(mux::UIElement const& text)
    {
        for (IInspectable at = text; at; at = mason_events::ParentOf(at))
        {
            auto region = at.try_as<mux::FrameworkElement>();
            const auto live = region ? LiveOf(region) : std::wstring_view{};
            if (live.empty()) continue;
            // What a region is created with is only read out by an alert.
            const auto role = RoleOf(region);
            if (live == L"off" || (region.ActualWidth() == 0.0 && role != L"alert")) return;
            const auto atomic = Attribute(region, L"aria-atomic");
            const bool whole = atomic.empty() ? OneOf(role, { L"alert", L"status" }) : atomic == L"true";
            const auto processing = live == L"assertive" ? peers::AutomationNotificationProcessing::ImportantAll : peers::AutomationNotificationProcessing::All;
            auto queue = winrt::ns_xaml::DispatcherQueueOf(region);
            if (!queue) return;
            queue.TryEnqueue([region = winrt::make_weak(region), from = winrt::make_weak(whole ? region.as<mux::UIElement>() : text), processing]
            {
                auto element = region.get();
                auto source = from.get();
                auto peer = element && source ? peers::FrameworkElementAutomationPeer::CreatePeerForElement(element) : nullptr;
                const auto said = peer ? TextOf(source) : winrt::hstring{};
                if (!said.empty()) peer.RaiseNotificationEvent(peers::AutomationNotificationKind::Other, processing, said, L"MasonLiveRegion");
            });
            return;
        }
    }
}
