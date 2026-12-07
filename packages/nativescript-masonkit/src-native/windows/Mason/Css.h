#pragma once
#include "Css.g.h"

namespace winrt::NativeScript::Mason::implementation
{
    struct Css
    {
        Css() = default;

        static void ApplyBackground(winrt::xaml::UIElement const& element, uint32_t argb);
        static void ClearBackground(winrt::xaml::UIElement const& element);

        static void ApplyOpacity(winrt::xaml::UIElement const& element, double opacity);

        static void ApplyTransform(winrt::xaml::UIElement const& element,
            double m11, double m12, double m21, double m22, double offsetX, double offsetY);
        static void ClearTransform(winrt::xaml::UIElement const& element);
        static void SetTransform(winrt::xaml::UIElement const& element, hstring const& value, double width, double height, float em, float rem);
        static void SetTransformOrigin(winrt::xaml::UIElement const& element, double x, double y);
        static void SetTransforms(winrt::xaml::UIElement const& element, double scaleX, double scaleY, double angle, double translateX, double translateY, double originX, double originY);

        static void ApplyCornerRadius(winrt::xaml::UIElement const& element,
            double offsetX, double offsetY, double width, double height, double radiusX, double radiusY);
        static void ClearClip(winrt::xaml::UIElement const& element);

        static winrt::NativeScript::Mason::CssImageResult CreateShadow(
            double width, double height, double blurRadius, double spread, double cornerRadius,
            double offsetX, double offsetY, uint32_t argb);

        static winrt::NativeScript::Mason::CssImageResult CreateBorder(
            double width, double height,
            double topWidth, double rightWidth, double bottomWidth, double leftWidth,
            uint32_t topArgb, uint32_t rightArgb, uint32_t bottomArgb, uint32_t leftArgb,
            double cornerRadius);

        static void ApplyLinearGradient(winrt::xaml::UIElement const& element,
            double angleDegrees, int32_t cornerX, int32_t cornerY, winrt::hstring const& stops, winrt::hstring const& interpolation);
        static void ApplyRadialGradientAt(winrt::xaml::UIElement const& element, double centerX, double centerY, double radiusX,
            double radiusY, hstring const& stops, hstring const& interpolation);
        static void ApplyRadialGradient(winrt::xaml::UIElement const& element,
            winrt::hstring const& stops, winrt::hstring const& interpolation);

        static void ReparentChild(winrt::xaml::Controls::Panel const& parent,
            winrt::xaml::UIElement const& child, int32_t index);

        static void RemoveChild(winrt::xaml::Controls::Panel const& parent,
            winrt::xaml::UIElement const& child);

        static void ApplyShadow(winrt::xaml::UIElement const& element,
            double offsetX, double offsetY, double blurRadius, uint32_t argb, double cornerRadius);
        static void SetBoxShadow(winrt::xaml::UIElement const& element, hstring const& shadows, uint32_t currentColor, float em, float rem);
        static void SetFilter(winrt::xaml::UIElement const& element, hstring const& filter, uint32_t currentColor, float em, float rem);
        static void SetBackdropFilter(winrt::xaml::UIElement const& element, hstring const& filter, uint32_t currentColor, float em, float rem);
        static void SetMask(winrt::xaml::UIElement const& element, hstring const& spec);
        static void SetBorderImage(winrt::xaml::UIElement const& element, hstring const& value);
        static double SetBackground(winrt::xaml::UIElement const& element, int32_t property, hstring const& value);
        // Set in an ApplyStyle property code for a plain element's leaf style.
        static constexpr int32_t kStyleWriteForeign = 0x100;
        static bool ApplyStyle(winrt::xaml::UIElement const& element, int32_t property, hstring const& value, float em, float rem);
        // An inline style attribute: see Css::ApplyDeclarations.
        static hstring ApplyDeclarations(winrt::xaml::UIElement const& element, hstring const& block, float em, float rem);
        static void SetAppFolder(hstring const& path);
        static void ClearShadow(winrt::xaml::UIElement const& element);
    };
}

namespace winrt::NativeScript::Mason::factory_implementation
{
    struct Css : CssT<Css, implementation::Css>
    {
    };
}
