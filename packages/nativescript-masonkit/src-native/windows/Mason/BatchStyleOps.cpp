#include "pch.h"
#include "BatchProtocol.h"

#include <winrt/NativeScript.Mason.h>
#include <algorithm>
#include <cmath>
#include <cstdlib>
#include <cstring>
#include <limits>
#include <string>
#include <string_view>

#include "ChildContent.h"
#include "Css.h"
#include "CssSteps.h"
#include "Events.h"
#include "Focus.h"
#include "Hover.h"
#include "Input.h"
#include "Invalidation.h"
#include "Node.h"
#include "ScrollHost.h"
#include "StyleKeys.h"
#include "Text.h"
#include "TextArea.h"
#include "VisualApply.h"

namespace mason_batch
{
    namespace
    {
        namespace native = winrt::NativeScript::Mason::implementation;

        struct ScopedComputeScale
        {
            float saved;
            explicit ScopedComputeScale() noexcept : saved(mason_visual::g_computeScale) {}
            ~ScopedComputeScale() noexcept { mason_visual::g_computeScale = saved; }
        };

        void ApplyRestCss(
            mux::UIElement const& element,
            ::CMason* masonPtr,
            ::CMasonNode* nodePtr,
            uint8_t* styleData,
            uint64_t (&state)[2],
            std::string_view rest,
            uint32_t currentColor,
            float em,
            float rem)
        {
            constexpr size_t kGridCount = 12;
            static constexpr std::string_view kGridNames[kGridCount] = {
                "grid-auto-rows", "grid-auto-columns", "grid-column", "grid-column-start",
                "grid-column-end", "grid-row", "grid-row-start", "grid-row-end",
                "grid-template-rows", "grid-template-columns", "grid-area", "grid-template-areas",
            };
            std::string gridVals[kGridCount];
            bool gridSet[kGridCount]{};
            bool hasGrid = false;

            size_t pos = 0;
            while (pos < rest.size())
            {
                size_t rs = rest.find('\x1e', pos);
                if (rs == std::string_view::npos) rs = rest.size();
                const std::string_view entry = rest.substr(pos, rs - pos);
                pos = rs + 1;
                const size_t us = entry.find('\x1f');
                if (us == std::string_view::npos) continue;
                const std::string_view name = entry.substr(0, us);
                const std::string_view value = entry.substr(us + 1);
                winrt::hstring hval;
                TryUtf8ToHstring(
                    reinterpret_cast<const uint8_t*>(value.data()),
                    static_cast<uint32_t>(value.size()),
                    hval);

                if (name == "opacity")
                {
                    char* end = nullptr;
                    std::string tmp(value);
                    const double v = std::strtod(tmp.c_str(), &end);
                    if (end != tmp.c_str() && std::isfinite(v)) native::Css::ApplyOpacity(element, std::clamp(v, 0.0, 1.0));
                }
                else if (name == "font-family")
                {
                    mason_content::SetFont(element, hval);
                    if (auto inp = element.try_as<nsm::Input>()) inp.SetFontFamily(hval);
                    else if (auto ta = element.try_as<nsm::TextArea>()) ta.SetFontFamily(hval);
                }
                else if (name == "text-shadow")
                {
                    if (auto txt = element.try_as<nsm::Text>()) txt.SetTextShadow(hval, currentColor, em, rem);
                    else if (auto inp = element.try_as<nsm::Input>()) inp.SetTextShadow(hval, currentColor, em, rem);
                }
                else if (name == "font-feature-settings")
                {
                    if (auto txt = element.try_as<nsm::Text>()) txt.SetFontFeatureSettings(hval);
                }
                else if (name == "box-shadow") { native::Css::SetBoxShadow(element, hval, currentColor, em, rem); }
                else if (name == "transform")
                {
                    double w = 0.0, h = 0.0;
                    if (auto fe = element.try_as<mux::FrameworkElement>()) { w = fe.ActualWidth(); h = fe.ActualHeight(); }
                    native::Css::SetTransform(element, hval, w, h, em, rem);
                }
                else if (name == "cursor") { mason_hover::SetCursor(element, hval); }
                else if (name == "pointer-events") { mason_events::SetPointerEvents(element, value == "none" ? 1 : 0); }
                else if (name == "filter") { native::Css::SetFilter(element, hval, currentColor, em, rem); }
                else if (name == "backdrop-filter") { native::Css::SetBackdropFilter(element, hval, currentColor, em, rem); }
                else if (name == "background" || name == "background-image")
                {
                    const double bgRes = native::Css::SetBackground(element, name == "background" ? 0 : 1, hval);
                    if (bgRes >= 4294967296.0 && styleData)
                    {
                        const uint32_t argb = (bgRes >= 8589934592.0) ? currentColor : static_cast<uint32_t>(bgRes - 4294967296.0);
                        std::memcpy(styleData + mason_style_keys::kBackgroundColor, &argb, sizeof(argb));
                        styleData[mason_style_keys::kBackgroundColorState] = 1;
                        styleData[mason_style_keys::kBackgroundColorType] = 0;
                        state[0] |= (1ull << mason_state_keys::kBackgroundColor);
                    }
                }
                else if (name == "border-image") { native::Css::SetBorderImage(element, hval); }
                else
                {
                    for (size_t i = 0; i < kGridCount; ++i)
                    {
                        if (name == kGridNames[i])
                        {
                            gridVals[i].assign(value);
                            gridSet[i] = hasGrid = true;
                            break;
                        }
                    }
                }
            }

            if (hasGrid && masonPtr && nodePtr)
            {
                auto gp = [&](size_t i) -> const char* { return gridSet[i] ? gridVals[i].c_str() : nullptr; };
                mason_style_update_non_buffer_data(
                    masonPtr, nodePtr,
                    gp(0), gp(1), gp(2), gp(3), gp(4), gp(5),
                    gp(6), gp(7), gp(8), gp(9), gp(10), gp(11));
                state[0] |= (1ull << mason_state_keys::kDisplay);
            }
        }
    }

    void SyncOverflowDirty(nsm::IMasonElement const& element)
    {
        if (!element) return;
        constexpr auto dirty = mason_leaf::StateFlags({
            { mason_state_keys::kOverflowX, mason_state_keys::kOverflowY },
        });
        element.SyncStyle(
            static_cast<int32_t>(dirty[0]),
            static_cast<int32_t>(dirty[1]),
            static_cast<int32_t>(dirty[2]),
            static_cast<int32_t>(dirty[3]));
    }

    void State::ApplyCssDecls(NodeEntry& entry, std::string const& css)
    {
        if (!entry.node || !entry.masonElement) return;
        auto* impl = winrt::get_self<native::Node>(entry.node);
        uint8_t* data = mason_style_prepare_mut_ptr(impl->MasonPtr(), impl->NodePtr());
        if (!data) return;

        const auto [vw, vh] = mason_steps::ViewportFor(entry.contentUI, css);
        uint32_t current = 0;
        std::memcpy(&current, data + mason_style_keys::kFontColor, sizeof(current));
        if (!current) current = 0xFF000000u;
        float em = 16.0f;
        if (data[mason_style_keys::kFontSizeState] != 0 && data[mason_style_keys::kFontSizeType] == 0)
        {
            float fs = 0.0f;
            std::memcpy(&fs, data + mason_style_keys::kFontSize, sizeof(fs));
            if (fs > 0.0f) em = fs;
        }
        constexpr float rem = 16.0f;
        uint64_t state[2]{};
        char* rest = mason_css_apply_declarations(
            css.c_str(), em, rem, vw, vh, 1.0f, current, data,
            mason_style_keys::kStyleBufferSize, state);
        bool hasRest = false;
        if (rest)
        {
            const std::string_view restView(rest);
            hasRest = !restView.empty();
            if (hasRest) ApplyRestCss(entry.contentUI, impl->MasonPtr(), impl->NodePtr(), data, state, restView, current, em, rem);
            mason_util_destroy_string(rest);
        }
        if ((state[0] | state[1]) != 0)
        {
            entry.masonElement.SyncStyle(
                static_cast<int32_t>(static_cast<uint32_t>(state[0])),
                static_cast<int32_t>(static_cast<uint32_t>(state[0] >> 32)),
                static_cast<int32_t>(static_cast<uint32_t>(state[1])),
                static_cast<int32_t>(static_cast<uint32_t>(state[1] >> 32)));
        }
        else if (hasRest && entry.contentUI)
        {
            entry.contentUI.InvalidateArrange();
        }
    }

    void State::SetScrollOptions(NodeEntry& entry, uint16_t extra, uint32_t scrollFlags, float scrollX, float scrollY)
    {
        const bool allowX = (scrollFlags & kScrollFlagX) != 0u;
        const bool allowY = (scrollFlags & kScrollFlagY) != 0u;
        const bool showIndicator = (scrollFlags & kScrollFlagShowIndicator) != 0u;
        if (entry.node)
        {
            auto* impl = winrt::get_self<native::Node>(entry.node);
            if (uint8_t* style = mason_style_prepare_mut_ptr(impl->MasonPtr(), impl->NodePtr()))
            {
                style[mason_style_keys::kOverflowX] = allowX ? 4 : 1;
                style[mason_style_keys::kOverflowY] = allowY ? 4 : 1;
                SyncOverflowDirty(entry.masonElement);
            }
        }
        if (auto sv = entry.scrollViewer ? entry.scrollViewer : mason_scroll::ScrollerOf(entry.contentUI))
        {
            sv.HorizontalScrollMode(allowX ? muxc::ScrollMode::Enabled : muxc::ScrollMode::Disabled);
            sv.VerticalScrollMode(allowY ? muxc::ScrollMode::Enabled : muxc::ScrollMode::Disabled);
            sv.HorizontalScrollBarVisibility(!allowX ? muxc::ScrollBarVisibility::Disabled
                : (showIndicator ? muxc::ScrollBarVisibility::Auto : muxc::ScrollBarVisibility::Hidden));
            sv.VerticalScrollBarVisibility(!allowY ? muxc::ScrollBarVisibility::Disabled
                : (showIndicator ? muxc::ScrollBarVisibility::Auto : muxc::ScrollBarVisibility::Hidden));
        }
        if ((extra & kScrollExtraApplyScrollTo) != 0u && entry.contentUI)
        {
            const float sx = std::isfinite(scrollX) ? scrollX : 0.0f;
            const float sy = std::isfinite(scrollY) ? scrollY : 0.0f;
            mason_scroll::ScrollTo(entry.contentUI, sx, sy, false, false);
        }
    }

    void State::SetInputProp(NodeEntry& entry, uint16_t propId, uint16_t intVal, winrt::hstring const& strVal)
    {
        if (!entry.contentUI) return;
        switch (propId)
        {
        case kInputPropValue:
            if (entry.kind == kKindInput) entry.contentUI.as<nsm::Input>().Value(strVal);
            else if (entry.kind == kKindTextArea) entry.contentUI.as<nsm::TextArea>().Value(strVal);
            break;
        case kInputPropPlaceholder:
            if (entry.kind == kKindInput) entry.contentUI.as<nsm::Input>().Placeholder(strVal);
            else if (entry.kind == kKindTextArea) entry.contentUI.as<nsm::TextArea>().Placeholder(strVal);
            break;
        case kInputPropDisabled:
            mason_focus::SetDisabled(entry.contentUI, intVal != 0);
            break;
        case kInputPropReadOnly:
            if (entry.kind == kKindInput) entry.contentUI.as<nsm::Input>().ReadOnly(intVal != 0);
            else if (entry.kind == kKindTextArea) entry.contentUI.as<nsm::TextArea>().ReadOnly(intVal != 0);
            break;
        case kInputPropSecure:
            if (entry.kind == kKindInput) entry.contentUI.as<nsm::Input>().Type(intVal != 0 ? 4 : 0);
            break;
        case kInputPropMultiline:
            break;
        case kInputPropMaxLength:
        {
            const int32_t maxLen = intVal == 0xFFFFu ? -1 : static_cast<int32_t>(intVal);
            if (entry.kind == kKindInput) entry.contentUI.as<nsm::Input>().MaxLength(maxLen);
            else if (entry.kind == kKindTextArea) entry.contentUI.as<nsm::TextArea>().MaxLength(maxLen);
            break;
        }
        case kInputPropChecked:
            if (entry.kind == kKindInput) entry.contentUI.as<nsm::Input>().Checked(intVal != 0);
            break;
        case kInputPropFocus:
            if (intVal != 0) mason_focus::Focus(entry.contentUI);
            else mason_focus::Blur(entry.contentUI);
            break;
        default:
            break;
        }
    }

    void State::SetText(NodeEntry& entry, winrt::hstring const& text)
    {
        if (!entry.contentUI) return;
        if (entry.kind == kKindText || entry.kind == kKindButton) entry.contentUI.as<nsm::Text>().Content(text);
        else if (entry.kind == kKindTextNode) entry.contentUI.as<nsm::TextNode>().Data(text);
        else if (entry.kind == kKindInput) entry.contentUI.as<nsm::Input>().Value(text);
        else if (entry.kind == kKindTextArea) entry.contentUI.as<nsm::TextArea>().Value(text);
    }

    void State::LayoutRoot(NodeEntry& entry, float availW, float availH, float dpiScale)
    {
        if (!entry.outerUI || !entry.node) return;
        auto* impl = winrt::get_self<native::Node>(entry.node);
        ScopedComputeScale scaleGuard;
        if (dpiScale > 0.0f && std::isfinite(dpiScale))
        {
            mason_set_device_scale(impl->MasonPtr(), dpiScale);
            mason_visual::g_computeScale = dpiScale;
        }
        mason_content::Flush();
        mason_leaf::FlushBeforeCompute();
        const float inf = std::numeric_limits<float>::infinity();
        const winrt::Windows::Foundation::Size avail{
            (availW < 0.0f || !std::isfinite(availW)) ? inf : availW,
            (availH < 0.0f || !std::isfinite(availH)) ? inf : availH
        };
        entry.outerUI.Measure(avail);
        entry.outerUI.InvalidateArrange();
    }

    void State::SetPseudoState(NodeEntry& entry, uint16_t pseudoMask)
    {
        if (!entry.node) return;
        if (entry.node.PseudoStates() == static_cast<uint32_t>(pseudoMask)) return;
        entry.node.PseudoStates(static_cast<uint32_t>(pseudoMask));
        if (!entry.masonElement) return;
        namespace st = mason_state_keys;
        constexpr auto full = mason_leaf::StyleDirty{
            mason_leaf::kLayoutKeys[0] | mason_leaf::kTextKeys[0],
            mason_leaf::kLayoutKeys[1] | mason_leaf::kTextKeys[1],
            mason_leaf::kLayoutKeys[2] | mason_leaf::kTextKeys[2],
            mason_leaf::kLayoutKeys[3] | mason_leaf::kTextKeys[3],
        };
        constexpr auto visual = mason_leaf::StateFlags({
            { st::kBorderStyle, st::kBorderColor },
            { st::kFontColor, st::kDecorationColor },
            { st::kBackgroundColor, st::kBackgroundColor },
            { st::kDecorationStyle, st::kDecorationStyle },
            { st::kDecorationThickness, st::kTextShadows },
            { st::kOutline, st::kOutline },
        });
        auto const& mask = entry.node.IsDirty() ? full : visual;
        entry.masonElement.SyncStyle(
            static_cast<int32_t>(mask[0]), static_cast<int32_t>(mask[1]),
            static_cast<int32_t>(mask[2]), static_cast<int32_t>(mask[3]));
    }
}
