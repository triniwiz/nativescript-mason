#pragma once

#include "CssSteps.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <cwchar>
#include <string>
#include <unordered_map>
#include <vector>
#include <windows.graphics.effects.interop.h>
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Graphics.Effects.h>
#include "Decoration.h"
#include "CssMask.h"
#include "EffectHost.h"
#include "Positioning.h"
#include "ScrollHost.h"

namespace mason_filter
{
    namespace mux = winrt::xaml;
    namespace muxc = winrt::xaml::Controls;
    namespace mucomp = winrt::xaml_composition;
    namespace nsm = winrt::NativeScript::Mason;
    namespace wf = winrt::Windows::Foundation;
    namespace wge = winrt::Windows::Graphics::Effects;
    namespace abi = ABI::Windows::Graphics::Effects;

    inline constexpr GUID kGaussianBlur = { 0x1feb6d69, 0x2fe6, 0x4ac9, { 0x8c, 0x58, 0x1d, 0x7f, 0x93, 0xe7, 0xa6, 0xa5 } };
    inline constexpr GUID kColorMatrix = { 0x921f03d6, 0x641c, 0x47df, { 0x85, 0x2d, 0xb4, 0xbb, 0x61, 0x53, 0xae, 0x11 } };
    inline constexpr GUID kComposite = { 0x48fc9f51, 0xf6ac, 0x48f1, { 0x8b, 0x58, 0x3b, 0x28, 0xac, 0x46, 0xf7, 0x6d } };
    inline constexpr GUID kAffineTransform = { 0x6aa97485, 0x6354, 0x4cfc, { 0x90, 0x8c, 0xe4, 0xa7, 0x4f, 0x62, 0xc9, 0x6c } };

    struct Effect : winrt::implements<Effect, wge::IGraphicsEffect, wge::IGraphicsEffectSource, abi::IGraphicsEffectD2D1Interop>
    {
        GUID id{};
        std::vector<wf::IPropertyValue> properties;
        std::vector<wge::IGraphicsEffectSource> sources;
        winrt::hstring name;

        winrt::hstring Name() const { return name; }
        void Name(winrt::hstring const& value) { name = value; }

        HRESULT __stdcall GetEffectId(GUID* out) noexcept override
        {
            *out = id;
            return S_OK;
        }

        HRESULT __stdcall GetNamedPropertyMapping(LPCWSTR, UINT*, abi::GRAPHICS_EFFECT_PROPERTY_MAPPING*) noexcept override
        {
            return E_INVALIDARG;
        }

        HRESULT __stdcall GetPropertyCount(UINT* count) noexcept override
        {
            *count = static_cast<UINT>(properties.size());
            return S_OK;
        }

        HRESULT __stdcall GetProperty(UINT index, ABI::Windows::Foundation::IPropertyValue** value) noexcept override
        {
            if (index >= properties.size()) return E_INVALIDARG;
            wf::IPropertyValue copy = properties[index];
            *value = static_cast<ABI::Windows::Foundation::IPropertyValue*>(winrt::detach_abi(copy));
            return S_OK;
        }

        HRESULT __stdcall GetSource(UINT index, abi::IGraphicsEffectSource** source) noexcept override
        {
            if (index >= sources.size()) return E_INVALIDARG;
            wge::IGraphicsEffectSource copy = sources[index];
            *source = static_cast<abi::IGraphicsEffectSource*>(winrt::detach_abi(copy));
            return S_OK;
        }

        HRESULT __stdcall GetSourceCount(UINT* count) noexcept override
        {
            *count = static_cast<UINT>(sources.size());
            return S_OK;
        }
    };

    inline wf::IPropertyValue Float(float v) { return wf::PropertyValue::CreateSingle(v).as<wf::IPropertyValue>(); }
    inline wf::IPropertyValue UInt(uint32_t v) { return wf::PropertyValue::CreateUInt32(v).as<wf::IPropertyValue>(); }
    inline wf::IPropertyValue Bool(bool v) { return wf::PropertyValue::CreateBoolean(v).as<wf::IPropertyValue>(); }
    inline wf::IPropertyValue Floats(std::vector<float> const& v) { return wf::PropertyValue::CreateSingleArray(v).as<wf::IPropertyValue>(); }

    inline wge::IGraphicsEffectSource Make(GUID const& id, std::vector<wf::IPropertyValue> properties, std::vector<wge::IGraphicsEffectSource> sources)
    {
        auto effect = winrt::make_self<Effect>();
        effect->id = id;
        effect->properties = std::move(properties);
        effect->sources = std::move(sources);
        return effect.as<wge::IGraphicsEffectSource>();
    }

    inline wge::IGraphicsEffectSource Blur(wge::IGraphicsEffectSource const& input, float sigma, bool hard)
    {
        return Make(kGaussianBlur, { Float(sigma), UInt(1), UInt(hard ? 1 : 0) }, { input });
    }

    inline wge::IGraphicsEffectSource Matrix(wge::IGraphicsEffectSource const& input, std::array<float, 20> const& rows)
    {
        std::vector<float> d2d(20);
        for (int i = 0; i < 5; ++i)
        {
            for (int j = 0; j < 4; ++j) d2d[i * 4 + j] = rows[j * 5 + i];
        }
        return Make(kColorMatrix, { Floats(d2d), UInt(1), Bool(false) }, { input });
    }

    inline wge::IGraphicsEffectSource Over(std::vector<wge::IGraphicsEffectSource> layers)
    {
        return Make(kComposite, { UInt(0) }, std::move(layers));
    }

    inline wge::IGraphicsEffectSource Translate(wge::IGraphicsEffectSource const& input, float x, float y)
    {
        return Make(kAffineTransform, { UInt(1), UInt(0), Floats({ 1.0f, 0.0f, 0.0f, 1.0f, x, y }), Float(1.0f) }, { input });
    }

    // A filter spec is mason-core's step buffer (mason_steps::Filter), which also keys the effect
    // factories: a tag then its values, as floats.
    inline constexpr float kStepMatrix = 0.0f, kStepBlur = 1.0f, kStepShadow = 2.0f;

    template <typename Visit>
    inline void EachStep(std::wstring_view spec, Visit&& visit)
    {
        const auto v = mason_steps::StepFloats(spec);
        for (size_t i = 0; i < v.size();)
        {
            const float tag = v[i++];
            const size_t count = tag == kStepMatrix ? 20 : tag == kStepBlur ? 1 : 4;
            if (i + count > v.size()) break;
            visit(tag, v.data() + i);
            i += count;
        }
    }

    inline float Bleed(std::wstring_view spec)
    {
        float bleed = 0.0f;
        EachStep(spec, [&](float tag, float const* n)
        {
            if (tag == kStepBlur) bleed += 3.0f * n[0];
            else if (tag == kStepShadow) bleed += 3.0f * n[2] + (std::max)(std::abs(n[0]), std::abs(n[1]));
        });
        return bleed;
    }

    inline wge::IGraphicsEffectSource Chain(wge::IGraphicsEffectSource input, std::wstring_view spec, bool hard)
    {
        EachStep(spec, [&](float tag, float const* n)
        {
            if (tag == kStepMatrix)
            {
                std::array<float, 20> rows{};
                std::copy(n, n + 20, rows.begin());
                input = Matrix(input, rows);
            }
            else if (tag == kStepBlur)
            {
                if (n[0] > 0.0f) input = Blur(input, n[0], hard);
            }
            else
            {
                const uint32_t argb = mason_steps::Bits(n[3]);
                const float a = ((argb >> 24) & 0xFF) / 255.0f, r = ((argb >> 16) & 0xFF) / 255.0f;
                const float g = ((argb >> 8) & 0xFF) / 255.0f, b = (argb & 0xFF) / 255.0f;
                std::array<float, 20> tint{ 0, 0, 0, 0, r, 0, 0, 0, 0, g, 0, 0, 0, 0, b, 0, 0, 0, a, 0 };
                auto shadow = Matrix(input, tint);
                if (n[2] > 0.0f) shadow = Blur(shadow, n[2], false);
                shadow = Translate(shadow, n[0], n[1]);
                input = Over({ shadow, input });
            }
        });
        return input;
    }

    inline mucomp::CompositionEffectFactory Factory(mucomp::Compositor const& comp, std::wstring const& key, wge::IGraphicsEffect const& graph)
    {
        thread_local auto* factories = new std::unordered_map<std::wstring, mucomp::CompositionEffectFactory>();
        auto it = factories->find(key);
        if (it != factories->end()) return it->second;
        if (factories->size() > 256) factories->clear();
        mucomp::CompositionEffectFactory factory{ nullptr };
        try
        {
            factory = comp.CreateEffectFactory(graph);
        }
        catch (winrt::hresult_error const&)
        {
        }
        factories->emplace(key, factory);
        return factory;
    }

    inline mucomp::CompositionBrush Brush(mucomp::Compositor const& comp, std::wstring_view spec, bool hard, mucomp::CompositionBrush const& source,
        mucomp::CompositionBrush const& over)
    {
        if (!comp || !source) return nullptr;
        auto graph = Chain(mucomp::CompositionEffectSourceParameter(L"source"), spec, hard);
        if (over) graph = Over({ graph, mucomp::CompositionEffectSourceParameter(L"over") });
        std::wstring key(spec);
        key += hard ? L"|h" : L"|s";
        if (over) key += L"|o";
        auto factory = Factory(comp, key, graph.as<wge::IGraphicsEffect>());
        if (!factory) return nullptr;
        auto brush = factory.CreateBrush();
        brush.SetSourceParameter(L"source", source);
        if (over) brush.SetSourceParameter(L"over", over);
        return brush;
    }

    struct Entry
    {
        winrt::weak_ref<mux::UIElement> element;
        std::wstring filter;
        std::wstring backdrop;
        uint64_t version{ 0 };
        winrt::weak_ref<mux::UIElement> host;
        winrt::weak_ref<mux::UIElement> layer;
        winrt::weak_ref<mux::UIElement> source;
        winrt::weak_ref<mux::UIElement> ordered;
        mucomp::Visual drawn{ nullptr };
        wf::Size size{ 0.0f, 0.0f };
        bool hidden{ false };
        bool clipped{ false };
        bool hooked{ false };
    };

    inline uint64_t NextVersion()
    {
        static uint64_t next = 1;
        return next++;
    }

    inline std::unordered_map<void*, Entry>& Registry()
    {
        thread_local auto* registry = new std::unordered_map<void*, Entry>();
        return *registry;
    }

    inline Entry* Find(mux::UIElement const& element)
    {
        auto& registry = Registry();
        if (registry.empty() || !element) return nullptr;
        auto it = registry.find(winrt::get_abi(element.as<wf::IUnknown>()));
        if (it == registry.end()) return nullptr;
        if (it->second.element.get() != element)
        {
            registry.erase(it);
            return nullptr;
        }
        return &it->second;
    }

    inline uint64_t Version(mux::UIElement const& element)
    {
        auto* entry = Find(element);
        return entry ? entry->version : 0;
    }

    // Something else drawn through the effect sprite (a mask, a border-image) changed: the next
    // VisualApply::Apply syncs the element again.
    inline void Touch(mux::UIElement const& element)
    {
        if (!element) return;
        auto* entry = Find(element);
        if (!entry)
        {
            entry = &Registry()[winrt::get_abi(element.as<wf::IUnknown>())];
            entry->element = winrt::make_weak(element);
        }
        entry->version = NextVersion();
    }

    inline void Set(mux::UIElement const& element, bool backdrop, std::wstring_view spec)
    {
        if (!element) return;
        auto* entry = Find(element);
        if (!entry)
        {
            if (spec.empty()) return;
            auto& registry = Registry();
            entry = &registry[winrt::get_abi(element.as<wf::IUnknown>())];
            entry->element = winrt::make_weak(element);
        }
        auto& target = backdrop ? entry->backdrop : entry->filter;
        if (target == spec) return;
        target = spec;
        entry->version = NextVersion();
    }

    inline mux::UIElement TargetOf(mux::UIElement const& element)
    {
        auto scroller = mason_scroll::HostOf(element);
        return scroller ? scroller.as<mux::UIElement>() : element;
    }

    inline bool ClipsVisual(mux::UIElement const& element)
    {
        if (!mason_cssmask::ClipOnly(element)) return false;
        auto* entry = Find(element);
        return !entry || entry->filter.empty();
    }

    // Whether the element's clip-path clips its own visual rather than masking the filter's sprite.
    inline bool ClipsOwnVisual(mux::UIElement const& element)
    {
        return ClipsVisual(element) && !mason_scroll::HostOf(element);
    }

    inline bool Draws(Entry const& entry, mux::UIElement const& element)
    {
        return !entry.filter.empty() || (mason_cssmask::HasMask(element) && !ClipsVisual(element));
    }

    inline winrt::hstring TagOf(mux::UIElement const& element)
    {
        return winrt::hstring{ L"mason-filter-" + std::to_wstring(reinterpret_cast<uintptr_t>(winrt::get_abi(element.as<wf::IUnknown>()))) };
    }

    inline muxc::Panel PanelOf(mux::UIElement const& element)
    {
        auto fe = element.try_as<mux::FrameworkElement>();
        auto parent = fe ? fe.Parent() : nullptr;
        if (!parent || !(parent.try_as<nsm::View>() || parent.try_as<nsm::Li>() || parent.try_as<nsm::List>())) return nullptr;
        return parent.as<muxc::Panel>();
    }

    inline std::unordered_map<void*, uint32_t>& HostCounts()
    {
        thread_local auto* counts = new std::unordered_map<void*, uint32_t>();
        return *counts;
    }

    inline uint32_t NativeIndex(muxc::Panel const& panel, uint32_t index)
    {
        auto& counts = HostCounts();
        if (counts.empty() || !counts.contains(winrt::get_abi(panel.as<wf::IUnknown>()))) return index;
        auto children = panel.Children();
        const uint32_t size = children.Size();
        uint32_t at = 0;
        for (uint32_t left = index; at < size; ++at)
        {
            if (AsHost(children.GetAt(at))) continue;
            if (left-- == 0) break;
        }
        return at;
    }

    inline void TakeOut(mux::UIElement const& host)
    {
        auto panel = host.as<mux::FrameworkElement>().Parent().try_as<muxc::Panel>();
        if (!panel) return;
        uint32_t at = 0;
        auto children = panel.Children();
        if (!children.IndexOf(host, at)) return;
        children.RemoveAt(at);
        auto& counts = HostCounts();
        auto count = counts.find(winrt::get_abi(panel.as<wf::IUnknown>()));
        if (count != counts.end() && --count->second == 0) counts.erase(count);
    }

    inline void Show(Entry& entry, mux::UIElement const& element, mux::UIElement const& layer)
    {
        const auto tag = TagOf(element);
        if (auto old = entry.layer.get(); old && old != layer) mason_deco::SetLayer(old, tag, nullptr);
        mason_deco::SetLayer(layer, tag, entry.drawn);
        entry.layer = winrt::make_weak(layer);
    }

    inline void DropHost(mux::UIElement const& element)
    {
        auto* entry = Find(element);
        if (!entry) return;
        auto host = entry->host.get();
        entry->host = nullptr;
        if (!host) return;
        TakeOut(host);
        if (entry->layer.get() != host) return;
        mason_deco::SetLayer(host, TagOf(element), nullptr);
        entry->layer = nullptr;
        entry->version = NextVersion();
        element.InvalidateArrange();
    }

    inline void PlaceHost(mux::UIElement const& element)
    {
        auto* entry = Find(element);
        if (!entry) return;
        const auto target = TargetOf(element);
        auto panel = Draws(*entry, element) ? PanelOf(target) : nullptr;
        if (!panel)
        {
            DropHost(element);
            return;
        }
        auto children = panel.Children();
        uint32_t at = 0;
        if (!children.IndexOf(target, at)) return;
        auto host = entry->host.get();
        if (host && AsHost(host)->m_target.get() != target)
        {
            DropHost(element);
            children.IndexOf(target, at);
            host = nullptr;
        }
        if (host)
        {
            uint32_t from = 0;
            if (children.IndexOf(host, from) && from == at + 1) return;
            TakeOut(host);
            children.IndexOf(target, at);
        }
        else
        {
            host = winrt::make<nsm::implementation::EffectHost>(element, target).as<mux::UIElement>();
            entry->host = winrt::make_weak(host);
        }
        muxc::Canvas::SetZIndex(host, muxc::Canvas::GetZIndex(target));
        children.InsertAt(at + 1, host);
        ++HostCounts()[winrt::get_abi(panel.as<wf::IUnknown>())];
        if (entry->drawn) Show(*entry, element, host);
    }

    inline void PlaceHostLater(mux::UIElement const& element)
    {
        mason_position::Defer(element, [weak = winrt::make_weak(element)]
        {
            if (auto element = weak.get()) PlaceHost(element);
        });
    }

    inline void SettleHostLater(mux::UIElement const& host)
    {
        mason_position::Defer(host, [weak = winrt::make_weak(host)]
        {
            auto host = weak.get();
            if (!host) return;
            auto element = AsHost(host)->m_element.get();
            auto* entry = Find(element);
            if (entry && entry->host.get() == host) PlaceHost(element);
            else TakeOut(host);
        });
    }

    inline void Unshow(Entry& entry, mux::UIElement const& element)
    {
        if (auto layer = entry.layer.get()) mason_deco::SetLayer(layer, TagOf(element), nullptr);
        entry.layer = nullptr;
        entry.drawn = nullptr;
        auto source = entry.source.get();
        auto visual = source && (entry.hidden || entry.clipped) ? mux::Hosting::ElementCompositionPreview::GetElementVisual(source) : nullptr;
        if (visual && entry.hidden) visual.IsVisible(true);
        if (visual && entry.clipped) visual.Clip(nullptr);
        entry.hidden = false;
        entry.clipped = false;
        entry.source = nullptr;
    }

    inline void Fit(mux::UIElement const& element, float width, float height)
    {
        auto* entry = Find(element);
        if (!entry || entry->size == wf::Size{ width, height }) return;
        entry->size = { width, height };
        entry->version = NextVersion();
        element.InvalidateArrange();
    }

    inline void HookOrder(Entry& entry, mux::UIElement const& element, mux::UIElement const& target)
    {
        if (entry.ordered.get() == target) return;
        entry.ordered = winrt::make_weak(target);
        target.RegisterPropertyChangedCallback(muxc::Canvas::ZIndexProperty(), [weak = winrt::make_weak(element)](mux::DependencyObject const& sender, mux::DependencyProperty const&)
        {
            auto* e = Find(weak.get());
            auto host = e ? e->host.get() : nullptr;
            if (host && AsHost(host)->m_target.get() == sender) muxc::Canvas::SetZIndex(host, muxc::Canvas::GetZIndex(sender.as<mux::UIElement>()));
        });
    }

    inline void Hook(Entry& entry, mux::UIElement const& element)
    {
        auto fe = element.try_as<mux::FrameworkElement>();
        if (entry.hooked || !fe) return;
        entry.hooked = true;
        fe.Unloaded([](wf::IInspectable const& sender, mux::RoutedEventArgs const&)
        {
            auto unloaded = sender.try_as<mux::FrameworkElement>();
            auto* e = Find(unloaded);
            if (!e) return;
            Unshow(*e, unloaded);
            e->version = NextVersion();
            unloaded.InvalidateArrange();
            auto host = e->host.get();
            if (host && host.as<mux::FrameworkElement>().Parent() != TargetOf(unloaded).as<mux::FrameworkElement>().Parent()) DropHost(unloaded);
        });
    }

    inline void Follow(mucomp::Compositor const& comp, mucomp::Visual const& visual, mucomp::Visual const& source, winrt::hstring const& property)
    {
        auto follow = comp.CreateExpressionAnimation(L"src." + property);
        follow.SetReferenceParameter(L"src", source);
        visual.StartAnimation(property, follow);
    }

    template <typename Node>
    inline void Sync(mux::UIElement const& element, Node const& node, float width, float height)
    {
        auto* entry = Find(element);
        if (!entry) return;
        const bool draws = Draws(*entry, element);
        const auto target = TargetOf(element);
        const bool scrolls = target != element;
        if (scrolls)
        {
            const auto box = winrt::get_self<nsm::implementation::Node>(node)->LayoutSize();
            width = box.Width;
            height = box.Height;
        }
        if (entry->source.get() != target) Unshow(*entry, element);
        if (scrolls && ClipsVisual(element))
        {
            Unshow(*entry, element);
            if (entry->host.get()) PlaceHostLater(element);
            auto shape = width > 0.0f && height > 0.0f ? mason_cssmask::ClipPathGeometry(element, node, width, height) : nullptr;
            auto comp = mason_deco::ThreadCompositor();
            auto visual = shape && comp ? mux::Hosting::ElementCompositionPreview::GetElementVisual(target) : nullptr;
            if (!visual) return;
            Hook(*entry, element);
            visual.Clip(comp.CreateGeometricClip(comp.CreatePathGeometry(mucomp::CompositionPath(winrt::make<mason_shape::GeometrySource>(shape)))));
            entry->source = winrt::make_weak(target);
            entry->clipped = true;
            return;
        }
        if (!draws || width <= 0.0f || height <= 0.0f)
        {
            Unshow(*entry, element);
            if (!draws && entry->host.get()) PlaceHostLater(element);
            return;
        }
        const bool masked = mason_cssmask::HasMask(element) && !ClipsVisual(element);
        auto parent = mux::Media::VisualTreeHelper::GetParent(target).try_as<mux::UIElement>();
        auto comp = mason_deco::ThreadCompositor();
        auto source = mux::Hosting::ElementCompositionPreview::GetElementVisual(target);
        if (!parent || !comp || !source) return;
        Hook(*entry, element);
        HookOrder(*entry, element, target);

        const float pad = entry->filter.empty() ? 0.0f : std::ceil(Bleed(entry->filter));
        const winrt::Windows::Foundation::Numerics::float2 size{ width + 2.0f * pad, height + 2.0f * pad };
        auto surface = comp.CreateVisualSurface();
        surface.SourceVisual(source);
        surface.SourceOffset({ -pad, -pad });
        surface.SourceSize(size);
        auto surfaceBrush = comp.CreateSurfaceBrush(surface);
        surfaceBrush.Stretch(mucomp::CompositionStretch::None);
        mucomp::CompositionBrush brush = entry->filter.empty() ? surfaceBrush : Brush(comp, entry->filter, false, surfaceBrush, nullptr);
        if (!brush) return;
        if (masked)
        {
            auto mask = mason_cssmask::MaskBrush(element, node, width, height, pad);
            if (!mask) return;
            auto masking = comp.CreateMaskBrush();
            masking.Source(brush);
            masking.Mask(mask);
            brush = masking;
        }

        auto sprite = comp.CreateSpriteVisual();
        sprite.Size(size);
        sprite.Brush(brush);
        sprite.Offset({ -pad, -pad, 0.0f });
        auto drawn = comp.CreateContainerVisual();
        drawn.Children().InsertAtTop(sprite);
        Follow(comp, drawn, source, L"Offset");
        Follow(comp, drawn, source, L"TransformMatrix");
        Follow(comp, drawn, source, L"Opacity");
        entry->drawn = drawn;
        auto panel = PanelOf(target);
        auto host = entry->host.get();
        const bool placed = panel && host && AsHost(host)->m_target.get() == target && host.as<mux::FrameworkElement>().Parent() == panel;
        Show(*entry, element, placed ? host : parent);
        if (panel && !placed) PlaceHostLater(element);
        source.IsVisible(false);
        entry->source = winrt::make_weak(target);
        entry->hidden = true;
    }
}
