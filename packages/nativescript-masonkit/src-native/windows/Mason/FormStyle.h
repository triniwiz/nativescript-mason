#pragma once
#include <cmath>
#include <cstdint>
#include <cstring>
#include <winrt/Windows.UI.Text.h>
#include "Node.h"
#include "StyleKeys.h"
#include "VisualApply.h"

namespace mason_form
{
    namespace muxc = winrt::xaml::Controls;
    namespace muxm = winrt::xaml::Media;

    struct TextStyle
    {
        bool hasColor{ false };
        bool ownColor{ false };
        uint32_t color{ 0 };
        double fontSize{ 0.0 };
        int32_t fontWeight{ 0 };
        bool hasFontStyle{ false };
        uint8_t fontStyle{ 0 };
        double letterSpacing{ 0.0 };
        uint8_t textAlign{ 0 };
        bool rtl{ false };
        bool hasBackground{ false };
        winrt::hstring fontFamily;
        bool operator==(TextStyle const&) const = default;
    };

    inline bool IsRtl(winrt::NativeScript::Mason::implementation::Node& node)
    {
        return mason_node_get_direction(node.MasonPtr(), node.NodePtr()) != 0;
    }

    inline void ReadTextStyle(winrt::NativeScript::Mason::Node const& node, TextStyle& s)
    {
        if (!node) return;
        uint32_t len = 0;
        auto* impl = winrt::get_self<winrt::NativeScript::Mason::implementation::Node>(node);
        const uint8_t* d = impl->StyleData(len);
        if (!d) return;
        namespace sk = mason_style_keys;
        auto u8 = [&](uint32_t o) -> uint8_t { return o < len ? d[o] : 0; };
        auto i32 = [&](uint32_t o) -> int32_t { int32_t v = 0; if (o + 4 <= len) std::memcpy(&v, d + o, 4); return v; };
        auto f32 = [&](uint32_t o) -> float { float v = 0.0f; if (o + 4 <= len) std::memcpy(&v, d + o, 4); return v; };
        s.hasColor = u8(sk::kFontColorState) != 0;
        s.ownColor = u8(sk::kFontColorState) == 1;
        s.color = s.hasColor ? static_cast<uint32_t>(i32(sk::kFontColor)) : 0;
        s.fontSize = u8(sk::kFontSizeState) && f32(sk::kFontSize) > 0 ? static_cast<double>(f32(sk::kFontSize)) : 0.0;
        s.fontWeight = u8(sk::kFontWeightState) && i32(sk::kFontWeight) > 0 ? i32(sk::kFontWeight) : 0;
        s.hasFontStyle = u8(sk::kFontStyleState) != 0;
        s.fontStyle = s.hasFontStyle ? u8(sk::kFontStyleType) : 0;
        s.letterSpacing = u8(sk::kLetterSpacingState) ? static_cast<double>(f32(sk::kLetterSpacing)) : 0.0;
        s.textAlign = u8(sk::kTextAlign);
        s.rtl = IsRtl(*impl);
        uint32_t bg = 0;
        if (sk::kBackgroundColor + 4 <= len) std::memcpy(&bg, d + sk::kBackgroundColor, 4);
        s.hasBackground = (bg >> 24) != 0;
    }

    inline void OverrideTheme(muxc::Control const& control, std::initializer_list<const wchar_t*> keys, winrt::xaml::Media::Brush const& brush)
    {
        auto resources = control.Resources();
        for (auto key : keys)
        {
            auto boxed = winrt::box_value(winrt::hstring{ key });
            if (brush) resources.Insert(boxed, brush);
            else if (resources.HasKey(boxed)) resources.Remove(boxed);
        }
    }

    inline void StripFieldChrome(muxc::Control const& control)
    {
        namespace mux = winrt::xaml;
        control.MinWidth(0);
        control.MinHeight(0);
        control.Padding(mux::Thickness{});
        control.BorderThickness(mux::Thickness{});
        auto resources = control.Resources();
        resources.Insert(winrt::box_value(L"TextControlBorderThemeThickness"), winrt::box_value(mux::Thickness{}));
        resources.Insert(winrt::box_value(L"TextControlBorderThemeThicknessFocused"), winrt::box_value(mux::Thickness{}));
        resources.Insert(winrt::box_value(L"TextControlThemePadding"), winrt::box_value(mux::Thickness{}));
        resources.Insert(winrt::box_value(L"TextControlThemeMinHeight"), winrt::box_value(0.0));
        resources.Insert(winrt::box_value(L"TextControlThemeMinWidth"), winrt::box_value(0.0));
    }

    inline void RefreshTheme(muxc::Control const& control)
    {
        namespace mux = winrt::xaml;
        const auto theme = control.RequestedTheme();
        control.RequestedTheme(theme == mux::ElementTheme::Light ? mux::ElementTheme::Dark : mux::ElementTheme::Light);
        control.RequestedTheme(theme);
    }

    inline void ApplyBackground(muxc::Control const& control, bool transparent)
    {
        OverrideTheme(control, {
            L"TextControlBackground", L"TextControlBackgroundPointerOver", L"TextControlBackgroundFocused", L"TextControlBackgroundDisabled",
            L"ButtonBackground", L"ButtonBackgroundPointerOver", L"ButtonBackgroundPressed", L"ButtonBackgroundDisabled",
            L"ComboBoxBackground", L"ComboBoxBackgroundPointerOver", L"ComboBoxBackgroundPressed", L"ComboBoxBackgroundDisabled",
        }, transparent ? mason_visual::SharedSolid(0) : nullptr);
        if (transparent) control.Background(mason_visual::SharedSolid(0));
        else control.ClearValue(muxc::Control::BackgroundProperty());
    }

    inline void ApplyForeground(muxc::Control const& control, bool hasColor, uint32_t color, bool ownColor)
    {
        OverrideTheme(control, {
            L"TextControlForeground", L"TextControlForegroundPointerOver", L"TextControlForegroundFocused",
            L"ButtonForeground", L"ButtonForegroundPointerOver", L"ButtonForegroundPressed",
            L"ComboBoxForeground", L"ComboBoxForegroundFocused", L"ComboBoxForegroundFocusedPressed", L"ComboBoxDropDownGlyphForeground",
        }, hasColor ? mason_visual::SharedSolid(color) : nullptr);
        // A disabled control fades its text unless its own CSS colors it.
        OverrideTheme(control, {
            L"TextControlForegroundDisabled", L"ButtonForegroundDisabled", L"ComboBoxForegroundDisabled",
        }, ownColor ? mason_visual::SharedSolid(color) : nullptr);
    }

    inline void ApplyTextStyle(muxc::Control const& control, TextStyle const& s, TextStyle& applied, bool force)
    {
        if (!control || (!force && s == applied)) return;
        using winrt::Windows::UI::Text::FontStyle;
        const bool background = force || s.hasBackground != applied.hasBackground;
        const bool foreground = force || s.hasColor != applied.hasColor || s.color != applied.color || s.ownColor != applied.ownColor;
        if (background) ApplyBackground(control, s.hasBackground);
        if (foreground) ApplyForeground(control, s.hasColor, s.color, s.ownColor);
        if (background || foreground) RefreshTheme(control);
        const auto flow = s.rtl ? winrt::xaml::FlowDirection::RightToLeft : winrt::xaml::FlowDirection::LeftToRight;
        // A slider flips by itself.
        if (!control.try_as<muxc::Slider>() && control.FlowDirection() != flow) control.FlowDirection(flow);
        if (s.hasColor) control.Foreground(mason_visual::SharedSolid(s.color));
        else control.ClearValue(muxc::Control::ForegroundProperty());
        if (s.fontSize > 0.0) control.FontSize(s.fontSize);
        else control.ClearValue(muxc::Control::FontSizeProperty());
        if (s.fontWeight > 0) control.FontWeight(winrt::Windows::UI::Text::FontWeight{ static_cast<uint16_t>(s.fontWeight) });
        else control.ClearValue(muxc::Control::FontWeightProperty());
        if (s.hasFontStyle) control.FontStyle(s.fontStyle == 1 ? FontStyle::Italic : s.fontStyle == 2 ? FontStyle::Oblique : FontStyle::Normal);
        else control.ClearValue(muxc::Control::FontStyleProperty());
        if (!s.fontFamily.empty()) control.FontFamily(muxm::FontFamily(s.fontFamily));
        else control.ClearValue(muxc::Control::FontFamilyProperty());
        const double size = control.FontSize();
        if (s.letterSpacing != 0.0 && size > 0.0) control.CharacterSpacing(static_cast<int32_t>(std::lround(s.letterSpacing / size * 1000.0)));
        else control.ClearValue(muxc::Control::CharacterSpacingProperty());
        if (auto tb = control.try_as<muxc::TextBox>())
        {
            namespace mux = winrt::xaml;
            // Left and Right are mirrored in a right-to-left control.
            mux::TextAlignment a = mux::TextAlignment::Left;
            switch (s.textAlign)
            {
            case 1: a = s.rtl ? mux::TextAlignment::Right : mux::TextAlignment::Left; break;
            case 2: a = s.rtl ? mux::TextAlignment::Left : mux::TextAlignment::Right; break;
            case 6: a = mux::TextAlignment::Right; break;
            case 3: a = mux::TextAlignment::Center; break;
            case 4: a = mux::TextAlignment::Justify; break;
            default: break;
            }
            tb.TextAlignment(a);
        }
        applied = s;
    }
}
