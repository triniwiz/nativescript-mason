#pragma once

// mason-core's resolved drawing data for filters and shadows, held as raw floats in a wstring.
// The wstring is compared, keyed on and read back with StepFloats; it is never text.

#include <cstring>
#include <string>
#include <unordered_map>
#include <utility>
#include <string_view>
#include <vector>
#include <winrt/Microsoft.UI.Xaml.h>

namespace mason_steps
{
    // The element's window size in DIPs, for vw and vh.
    inline std::pair<float, float> ViewportOf(winrt::Microsoft::UI::Xaml::UIElement const& element)
    {
        auto root = element ? element.XamlRoot() : nullptr;
        if (!root) return { 0.0f, 0.0f };
        const auto size = root.Size();
        return { static_cast<float>(size.Width), static_cast<float>(size.Height) };
    }

    // The viewport only when `css` has a viewport unit: the lookup costs WinRT calls.
    inline std::pair<float, float> ViewportFor(winrt::Microsoft::UI::Xaml::UIElement const& element, std::string_view css)
    {
        for (size_t i = 0; i + 1 < css.size(); ++i)
        {
            const char c = static_cast<char>(css[i] | 0x20), n = static_cast<char>(css[i + 1] | 0x20);
            if (c == 'v' && (n == 'w' || n == 'h' || n == 'm')) return ViewportOf(element);
        }
        return { 0.0f, 0.0f };
    }

    inline std::wstring Take(CMasonBuffer* buffer)
    {
        std::wstring out;
        if (!buffer) return out;
        if (buffer->data && buffer->size) out.assign(reinterpret_cast<wchar_t const*>(buffer->data), buffer->size / sizeof(wchar_t));
        mason_background_buffer_release(buffer);
        return out;
    }

    inline std::vector<float> StepFloats(std::wstring_view packed)
    {
        std::vector<float> out(packed.size() * sizeof(wchar_t) / sizeof(float));
        if (!out.empty()) std::memcpy(out.data(), packed.data(), out.size() * sizeof(float));
        return out;
    }

    inline uint32_t Bits(float v)
    {
        uint32_t u;
        std::memcpy(&u, &v, sizeof u);
        return u;
    }

    // Resolved steps by value and inputs: the same values recur across elements and re-renders.
    template <typename Resolve>
    inline std::wstring Cached(wchar_t kind, winrt::Microsoft::UI::Xaml::UIElement const& element, winrt::hstring const& value,
        uint32_t current, float em, float rem, Resolve&& resolve)
    {
        if (value.empty()) return {};
        const std::string css = winrt::to_string(value);
        const auto [vw, vh] = ViewportFor(element, css);
        const float inputs[5]{ em, rem, vw, vh, 0.0f };
        std::wstring key(1, kind);
        key.append(reinterpret_cast<wchar_t const*>(inputs), sizeof inputs / sizeof(wchar_t));
        key.append(reinterpret_cast<wchar_t const*>(&current), sizeof current / sizeof(wchar_t));
        key.append(value.c_str(), value.size());
        thread_local auto* cache = new std::unordered_map<std::wstring, std::wstring>();
        if (auto it = cache->find(key); it != cache->end()) return it->second;
        if (cache->size() > 512) cache->clear();
        auto steps = Take(resolve(css, vw, vh));
        cache->emplace(std::move(key), steps);
        return steps;
    }

    // Filter steps (mason_css_filter_steps); empty for none or an invalid value.
    inline std::wstring Filter(winrt::Microsoft::UI::Xaml::UIElement const& element, winrt::hstring const& value, uint32_t current, float em, float rem)
    {
        return Cached(L'f', element, value, current, em, rem, [&](std::string const& css, float vw, float vh)
        {
            return mason_css_filter_steps(css.c_str(), em, rem, vw, vh, current);
        });
    }

    // Shadows, six floats each: inset, x, y, blur, spread, ARGB bits (mason_css_shadow_steps).
    inline std::wstring Shadows(winrt::Microsoft::UI::Xaml::UIElement const& element, winrt::hstring const& value, bool text, uint32_t current, float em, float rem)
    {
        return Cached(text ? L't' : L'b', element, value, current, em, rem, [&](std::string const& css, float vw, float vh)
        {
            return mason_css_shadow_steps(css.c_str(), text, em, rem, vw, vh, current);
        });
    }

    inline std::wstring PackShadow(bool inset, float x, float y, float blur, float spread, uint32_t argb)
    {
        float v[6]{ inset ? 1.0f : 0.0f, x, y, blur, spread, 0.0f };
        std::memcpy(&v[5], &argb, sizeof argb);
        return std::wstring(reinterpret_cast<wchar_t const*>(v), sizeof v / sizeof(wchar_t));
    }
}
