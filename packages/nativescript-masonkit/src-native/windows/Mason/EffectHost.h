#pragma once
#include "EffectHost.g.h"

namespace winrt::NativeScript::Mason::implementation
{
    struct EffectHost : EffectHostT<EffectHost>
    {
        EffectHost(winrt::xaml::UIElement const& element, winrt::xaml::UIElement const& target)
            : m_element(winrt::make_weak(element)), m_target(winrt::make_weak(target))
        {
            IsHitTestVisible(false);
        }

        winrt::Windows::Foundation::Size MeasureOverride(winrt::Windows::Foundation::Size const&) { return { 0.0f, 0.0f }; }
        winrt::Windows::Foundation::Size ArrangeOverride(winrt::Windows::Foundation::Size const& finalSize) { return finalSize; }

        winrt::weak_ref<winrt::xaml::UIElement> m_element;
        winrt::weak_ref<winrt::xaml::UIElement> m_target;
    };
}

namespace mason_filter
{
    inline winrt::NativeScript::Mason::implementation::EffectHost* AsHost(winrt::Windows::Foundation::IInspectable const& element)
    {
        auto host = element.try_as<winrt::NativeScript::Mason::EffectHost>();
        return host ? winrt::get_self<winrt::NativeScript::Mason::implementation::EffectHost>(host) : nullptr;
    }
}
