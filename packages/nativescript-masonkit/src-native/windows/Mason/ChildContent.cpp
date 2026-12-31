#include "pch.h"
#include "ChildContent.h"
#include <algorithm>
#include "Css.h"
#include "Events.h"
#include "Invalidation.h"
#include "Node.h"
#include "PanelCore.h"
#include "Positioning.h"
#include "ScrollHost.h"
#include "Text.h"
#include "TextNode.h"

namespace
{
    namespace nsm = winrt::NativeScript::Mason;
    namespace mux = winrt::xaml;
    namespace muxc = winrt::xaml::Controls;
    namespace native = winrt::NativeScript::Mason::implementation;

    using mason_content::Item;
    using mason_content::State;
    using mason_position::KeyOf;
    using Entries = std::vector<native::Text::Entry>;

    constexpr uint8_t kFlowRun = 0;
    constexpr uint8_t kFlowBreak = 1;
    constexpr uint8_t kFlowBlock = 4;
    constexpr uint8_t kFlowOutOfFlow = 5;
    constexpr uint8_t kJoinsText = 1 << 4;
    constexpr uint8_t kGroupsText = 1 << 0;
    constexpr uint8_t kLaysOutItems = 1 << 1;

    thread_local std::vector<winrt::weak_ref<mux::UIElement>> t_pending;

    struct Bytes
    {
        uint8_t const* data{ nullptr };
        uint32_t size{ 0 };
    };

    Bytes StyleOf(nsm::Node const& node)
    {
        Bytes style;
        if (node) style.data = winrt::get_self<native::Node>(node)->StyleData(style.size);
        return style;
    }

    uint8_t* MutableStyleOf(nsm::Node const& node, uint32_t& size)
    {
        auto* self = winrt::get_self<native::Node>(node);
        uint8_t* data = mason_style_prepare_mut_ptr(self->MasonPtr(), self->NodePtr());
        self->StyleData(size);
        return data;
    }

    native::Text* TextOf(mux::UIElement const& element)
    {
        auto text = element ? element.try_as<nsm::Text>() : nullptr;
        return text ? winrt::get_self<native::Text>(text) : nullptr;
    }

    native::Text* PlainTextOf(mux::UIElement const& element)
    {
        auto* text = TextOf(element);
        return text && !text->IsButton() ? text : nullptr;
    }

    nsm::Node NodeOf(mux::UIElement const& element)
    {
        if (auto own = element.try_as<nsm::IMasonElement>()) return own.Node();
        if (auto content = mason_panel::ScrollContentOf(element)) return content.Node();
        return mason_panel::ForeignLeaf(nsm::Mason::Instance(), element);
    }

    State* Find(nsm::Node const& node)
    {
        return node ? winrt::get_self<native::Node>(node)->Content.get() : nullptr;
    }

    State& StateOf(nsm::Node const& node)
    {
        auto& content = winrt::get_self<native::Node>(node)->Content;
        if (!content) content = std::make_shared<State>();
        return *content;
    }

    nsm::Node ContainerNode(mux::UIElement const& element)
    {
        if (!element) return nullptr;
        if (!element.try_as<nsm::View>() && !element.try_as<nsm::Text>() && !element.try_as<nsm::Li>() && !element.try_as<nsm::List>()) return nullptr;
        return element.as<nsm::IMasonElement>().Node();
    }

    bool IsForeign(mux::UIElement const& element)
    {
        return !element.try_as<nsm::IMasonElement>() && !mason_panel::ScrollContentOf(element);
    }

    uint8_t FlowOf(Item const& item)
    {
        if (item.run) return winrt::get_self<native::TextNode>(item.run)->IsBreak() ? kFlowBreak : kFlowRun;
        if (IsForeign(item.element)) return kFlowBlock;
        const auto style = StyleOf(item.node);
        return mason_runs_flow(style.data, style.size);
    }

    // An inline element its out-of-flow children are placed in is laid out as a box.
    bool JoinsText(mux::UIElement const& element, nsm::Node const& node)
    {
        if (!PlainTextOf(element)) return false;
        const auto style = StyleOf(node);
        if (!mason_runs_joins_text(style.data, style.size)) return false;
        auto* state = style.data[mason_style_keys::kPosition] != 0 ? Find(node) : nullptr;
        return !state || std::none_of(state->items.begin(), state->items.end(), [](Item const& item) { return FlowOf(item) == kFlowOutOfFlow; });
    }

    uint8_t SignatureOf(mux::UIElement const& element, nsm::Node const& node)
    {
        if (IsForeign(element)) return kFlowBlock;
        const auto style = StyleOf(node);
        const uint8_t flow = mason_runs_flow(style.data, style.size);
        return JoinsText(element, node) ? static_cast<uint8_t>(flow | kJoinsText) : flow;
    }

    uint8_t LayoutOf(nsm::Node const& node)
    {
        const auto style = StyleOf(node);
        return mason_runs_layout(style.data, style.size);
    }

    void Queue(mux::UIElement const& container, nsm::Node const& node)
    {
        auto& state = StateOf(node);
        if (state.queued) return;
        state.queued = true;
        t_pending.push_back(winrt::make_weak(container));
        if (auto* text = TextOf(container)) text->OnRunChanged();
        else mason_leaf::StyleChanged(container, node);
    }

    // Its ScrollViewer or fixed slot where one stands for it.
    mux::UIElement PlacedIn(muxc::Panel const& panel, mux::UIElement const& element)
    {
        auto fe = element.try_as<mux::FrameworkElement>();
        auto parent = fe ? fe.Parent() : nullptr;
        if (!parent) return nullptr;
        if (parent == panel) return element;
        if (auto host = mason_scroll::HostOf(element)) return host.Parent() == panel ? host.as<mux::UIElement>() : nullptr;
        if (auto* layer = mason_position::AsLayer(parent))
        {
            auto it = layer->m_slots.find(KeyOf(element));
            auto slot = it != layer->m_slots.end() ? it->second.get() : nullptr;
            if (slot && slot.as<mux::FrameworkElement>().Parent() == panel) return slot.as<mux::UIElement>();
        }
        return nullptr;
    }

    native::Text::Entry EntryOf(Item const& item, bool inButton)
    {
        if (item.run) return { item.run };
        const bool out = FlowOf(item) == kFlowOutOfFlow;
        if (PlainTextOf(item.element) && !out && (inButton || JoinsText(item.element, item.node))) return { nullptr, item.element.as<nsm::Text>() };
        return { nullptr, nullptr, item.element, out };
    }

    void CopyTextStyle(nsm::Node const& container, nsm::Text const& text)
    {
        uint32_t size = 0;
        uint8_t* to = MutableStyleOf(text.as<nsm::IMasonElement>().Node(), size);
        const auto from = StyleOf(container);
        if (!to || size != from.size) return;
        if (mason_runs_copy_text_style(from.data, to, size)) text.SyncStyle(-1, -1, -1, -1);
    }

    nsm::Text NewAnonymous(nsm::Node const& container, State const& state)
    {
        nsm::Text text;
        text.IsAnonymous(true);
        auto* node = winrt::get_self<native::Node>(text.as<nsm::IMasonElement>().Node());
        mason_node_set_anonymous(node->MasonPtr(), node->NodePtr(), true);
        if (!state.fontFamily.empty()) text.SetFontFamily(state.fontFamily);
        CopyTextStyle(container, text);
        return text;
    }

    void Blockify(std::vector<Item> const& items, bool asItems)
    {
        for (auto const& item : items)
        {
            auto* text = item.run ? nullptr : PlainTextOf(item.element);
            if (!text) continue;
            auto& child = StateOf(item.node);
            if (child.blockified == asItems) continue;
            uint32_t size = 0;
            uint8_t* style = MutableStyleOf(item.node, size);
            const bool changed = asItems ? mason_runs_blockify(style, size) : mason_runs_unblockify(style, size);
            child.blockified = asItems && changed;
            if (changed) text->OnRunChanged();
        }
    }

    // An anonymous Text per group: the one that already holds a member where there is one.
    std::vector<nsm::Text> Assign(nsm::Node const& node, State const& state, std::vector<Entries> const& members, std::vector<nsm::Text>& spare)
    {
        std::vector<nsm::Text> texts;
        texts.reserve(members.size());
        for (auto const& entries : members)
        {
            auto it = std::find_if(spare.begin(), spare.end(), [&](nsm::Text const& text) { return winrt::get_self<native::Text>(text)->HoldsAny(entries); });
            texts.push_back(it != spare.end() ? *it : nullptr);
            if (it != spare.end()) spare.erase(it);
        }
        for (auto& text : texts)
        {
            if (text) continue;
            if (spare.empty())
            {
                text = NewAnonymous(node, state);
                continue;
            }
            text = spare.back();
            spare.pop_back();
        }
        return texts;
    }

    void Place(muxc::Panel const& panel, std::vector<Item> const& items, std::vector<int32_t> const& groups, std::vector<nsm::Text> const& texts)
    {
        auto children = panel.Children();
        auto* text = TextOf(panel);
        std::vector<std::pair<void*, mux::UIElement>> current;
        for (auto const& child : children)
        {
            if ((text && text->IsOwnChild(child)) || mason_position::AsLayer(child) || mason_filter::AsHost(child)) continue;
            current.emplace_back(KeyOf(child), child);
        }

        size_t at = 0;
        int32_t lastGroup = -1;
        bool moved = false;
        for (size_t i = 0; i < items.size(); ++i)
        {
            const int32_t group = groups[i];
            if (group >= 0 && group == lastGroup) continue;
            if (group >= 0) lastGroup = group;
            const mux::UIElement element = group >= 0 ? texts[group].as<mux::UIElement>() : items[i].element;
            const auto placed = PlacedIn(panel, element);
            void* key = KeyOf(placed ? placed : element);
            if (at < current.size() && current[at].first == key)
            {
                ++at;
                continue;
            }
            auto found = std::find_if(current.begin() + at, current.end(), [key](auto const& child) { return child.first == key; });
            uint32_t from = 0;
            uint32_t to = 0;
            if (found != current.end() && children.IndexOf(placed, from) && children.IndexOf(current[at].second, to))
            {
                children.Move(from, to);
                current.erase(found);
            }
            else
            {
                native::Css::ReparentChild(panel, element, static_cast<int32_t>(at));
            }
            current.emplace(current.begin() + at, key, placed ? placed : element);
            ++at;
            moved = true;
        }
        if (!moved) return;
        panel.InvalidateMeasure();
        mason_leaf::StyleChanged(panel, panel.as<nsm::IMasonElement>().Node());
        mason_events::SubtreeChanged(panel);
    }

    void Apply(mux::UIElement const& container)
    {
        auto node = ContainerNode(container);
        auto* found = Find(node);
        if (!found) return;
        auto& state = *found;
        auto panel = container.as<muxc::Panel>();
        state.queued = false;
        state.layout = LayoutOf(node);

        const auto items = state.items;
        auto spare = std::move(state.anonymous);
        state.anonymous.clear();

        auto* text = TextOf(container);
        const bool itemized = text && (state.layout & kLaysOutItems)
            && std::any_of(items.begin(), items.end(), [](Item const& item) { return !item.run; });
        const bool hosts = text && !itemized;
        const bool groupsText = (state.layout & kGroupsText) != 0;
        if (text) text->LaysOutChildren(itemized);

        Blockify(items, !hosts && groupsText);
        for (auto const& item : items)
        {
            if (!item.run) StateOf(item.node).signature = SignatureOf(item.element, item.node);
        }

        std::vector<int32_t> groups(items.size(), -1);
        std::vector<Entries> members;
        Entries own;
        if (hosts)
        {
            own.reserve(items.size());
            for (auto const& item : items) own.push_back(EntryOf(item, text->IsButton()));
        }
        else
        {
            std::vector<uint8_t> flows;
            flows.reserve(items.size());
            for (auto const& item : items) flows.push_back(FlowOf(item));
            mason_runs_plan(groupsText, flows.data(), flows.size(), groups.data());
            for (size_t i = 0; i < items.size(); ++i)
            {
                if (groups[i] < 0) continue;
                const auto group = static_cast<size_t>(groups[i]);
                if (members.size() <= group) members.resize(group + 1);
                members[group].push_back(EntryOf(items[i], false));
            }
        }
        const auto texts = Assign(node, state, members, spare);

        // Everything is let go before anything is taken, as a child moves between texts.
        if (text) text->ReleaseEntries(own);
        for (auto const& old : spare)
        {
            winrt::get_self<native::Text>(old)->ReleaseEntries({});
            native::Css::RemoveChild(panel, old);
        }
        for (size_t i = 0; i < texts.size(); ++i) winrt::get_self<native::Text>(texts[i])->ReleaseEntries(members[i]);
        if (text) text->SetEntries(std::move(own));
        for (size_t i = 0; i < texts.size(); ++i) winrt::get_self<native::Text>(texts[i])->SetEntries(std::move(members[i]));

        if (!hosts) Place(panel, items, groups, texts);
        state.anonymous = texts;
        if (auto outer = state.container.get(); outer && state.signature != SignatureOf(container, node)) Queue(outer, ContainerNode(outer));
    }

    void Detach(mux::UIElement const& parent, State const& state, Item const& item)
    {
        if (item.run)
        {
            if (auto* owner = winrt::get_self<native::TextNode>(item.run)->Owner()) owner->RemoveRun(item.run);
        }
        else
        {
            if (auto* child = TextOf(item.element); child && child->InlineOwner())
            {
                child->InlineOwner()->RemoveInlineText(item.element.as<nsm::Text>());
                return;
            }
            const Entries box{ { nullptr, nullptr, item.element } };
            auto* host = TextOf(parent);
            if (!host || !host->HoldsAny(box))
            {
                host = nullptr;
                for (auto const& text : state.anonymous)
                {
                    auto* candidate = winrt::get_self<native::Text>(text);
                    if (candidate->HoldsAny(box)) { host = candidate; break; }
                }
            }
            if (host)
            {
                host->RemoveInlineBox(item.element);
                return;
            }
        }
        auto panel = parent.as<muxc::Panel>();
        if (PlacedIn(panel, item.element)) native::Css::RemoveChild(panel, item.element);
    }
}

namespace mason_content
{
    void Insert(mux::UIElement const& parent, mux::UIElement const& element, int32_t index)
    {
        auto container = ContainerNode(parent);
        if (!container || !element || parent == element) return;
        Item item{ KeyOf(element), element, NodeOf(element) };
        if (auto run = element.try_as<nsm::TextNode>())
        {
            item.run = run;
        }
        else if (element.try_as<nsm::Br>())
        {
            item.run = nsm::TextNode();
            item.run.SetBreak(true);
        }
        auto& child = StateOf(item.node);
        if (auto old = child.container.get()) Remove(old, element);
        child.container = winrt::make_weak(parent);

        auto& items = StateOf(container).items;
        const size_t at = index < 0 ? items.size() : (std::min)(static_cast<size_t>(index), items.size());
        items.insert(items.begin() + at, std::move(item));
        Queue(parent, container);
    }

    void Remove(mux::UIElement const& parent, mux::UIElement const& element)
    {
        auto container = ContainerNode(parent);
        auto* state = Find(container);
        if (!state || !element) return;
        void* key = KeyOf(element);
        auto it = std::find_if(state->items.begin(), state->items.end(), [key](Item const& item) { return item.key == key; });
        if (it == state->items.end()) return;
        const Item item = std::move(*it);
        state->items.erase(it);
        StateOf(item.node).container = nullptr;
        Detach(parent, *state, item);
        Queue(parent, container);
        mason_events::SubtreeChanged(parent);
    }

    void Clear(mux::UIElement const& parent)
    {
        auto container = ContainerNode(parent);
        if (!container) return;
        auto panel = parent.as<muxc::Panel>();
        if (auto* text = TextOf(parent)) text->ClearRuns();
        auto* state = Find(container);
        if (!state) return;
        const auto items = std::move(state->items);
        const auto anonymous = std::move(state->anonymous);
        state->items.clear();
        state->anonymous.clear();
        for (auto const& text : anonymous)
        {
            text.ClearRuns();
            native::Css::RemoveChild(panel, text);
        }
        for (auto const& item : items)
        {
            StateOf(item.node).container = nullptr;
            if (PlacedIn(panel, item.element)) native::Css::RemoveChild(panel, item.element);
        }
        Queue(parent, container);
        mason_events::SubtreeChanged(parent);
    }

    void SetFont(mux::UIElement const& element, winrt::hstring const& families)
    {
        auto container = ContainerNode(element);
        if (!container) return;
        if (auto text = element.try_as<nsm::Text>()) text.SetFontFamily(families);
        auto& state = StateOf(container);
        state.fontFamily = families;
        for (auto const& text : state.anonymous) text.SetFontFamily(families);
    }

    void Flush()
    {
        while (!t_pending.empty())
        {
            const auto pending = std::move(t_pending);
            t_pending.clear();
            for (auto const& weak : pending)
            {
                if (auto container = weak.get()) Apply(container);
            }
        }
    }

    void StyleSynced(mux::UIElement const& element, nsm::Node const& node)
    {
        auto* state = Find(node);
        if (!state) return;
        const auto style = StyleOf(node);
        if (state->blockified && !mason_runs_is_blockified(style.data, style.size)) state->blockified = false;
        if (auto container = state->container.get(); container && state->signature != SignatureOf(element, node))
        {
            Queue(container, ContainerNode(container));
        }
        if (state->items.empty()) return;
        if (state->layout != LayoutOf(node)) Queue(element, node);
        for (auto const& text : state->anonymous) CopyTextStyle(node, text);
    }
}
