#pragma once
#include "Input.g.h"
#include "FormEvents.h"
#include "FormStyle.h"
#include "FormTextShadow.h"
#include "Invalidation.h"
#include "VisualState.h"
#include <memory>
#include <optional>
#include <vector>

namespace winrt::NativeScript::Mason::implementation
{
    struct Input : InputT<Input>
    {
        Input();

        winrt::NativeScript::Mason::Node Node() const { return m_node; }
        winrt::NativeScript::Mason::Style Style() const { return m_node.Style(); }

        void SyncStyle(int32_t d0, int32_t d1, int32_t d2, int32_t d3);
        void SetFontFamily(hstring const& families);

        int32_t Type() const noexcept { return m_type; }
        void Type(int32_t value);
        hstring Value() const;
        void Value(hstring const& value);
        bool Checked() const noexcept { return m_checked; }
        void Checked(bool value);
        bool AppearanceNone() const noexcept { return m_appearanceNone; }
        void AppearanceNone(bool value);
        hstring Placeholder() const { return m_placeholder; }
        void Placeholder(hstring const& value);
        bool Multiple() const noexcept { return m_multiple; }
        void Multiple(bool value) { m_multiple = value; }
        hstring Accept() const { return m_accept; }
        void Accept(hstring const& value) { m_accept = value; }
        bool ReadOnly() const noexcept { return m_readOnly; }
        void ReadOnly(bool value);
        int32_t MaxLength() const noexcept { return m_maxLength; }
        void MaxLength(int32_t value);
        int32_t SelectionStart() const;
        int32_t SelectionEnd() const;
        void Select(int32_t start, int32_t end);
        void SetBounds(hstring const& min, hstring const& max, hstring const& step);
        hstring Options() const { return m_options; }
        void Options(hstring const& value);
        int32_t SelectedIndex() const noexcept { return m_selected; }
        void SelectedIndex(int32_t value);
        void ActivateControl();
        void Enable(bool value);
        void SetPlaceholderColor(uint32_t argb);
        void ClearPlaceholderColor();
        void SetTextShadow(hstring const& shadows, uint32_t currentColor, float em, float rem);

        int64_t AddEventListener(hstring const& type, winrt::NativeScript::Mason::EventListener const& listener);
        bool RemoveEventListener(hstring const& type, int64_t id);

        winrt::Windows::Foundation::Size MeasureOverride(winrt::Windows::Foundation::Size const& available);
        winrt::Windows::Foundation::Size ArrangeOverride(winrt::Windows::Foundation::Size const& finalSize);

    private:
        void Rebuild();
        void ApplyValue(hstring const& value);
        void ApplyChecked();
        void ApplyAppearance();
        void ApplyLimits();
        void LimitStep();
        void FillMenu();
        void ShowSelected();
        void PressAround(winrt::xaml::Input::PointerRoutedEventArgs const& args);
        bool Bare() const;
        void ApplyPlaceholder(hstring const& value);
        void ApplyPlaceholderColor();
        void StripChrome();
        float FieldWidth();
        // The text's baseline in a content box this tall, which centers it; NaN without text.
        float TextBaseline(float height);
        void SyncOrientation();
        void SyncTextStyle(bool force);
        winrt::xaml::FrameworkElement BuildColor();
        winrt::xaml::FrameworkElement BuildFile();
        winrt::fire_and_forget PickFiles();
        void FilesPicked(std::vector<hstring> names, std::vector<hstring> uris);
        void ResetFiles();

        winrt::NativeScript::Mason::Node m_node{ nullptr };
        mason_visual::AppliedState m_visual;
        winrt::xaml::FrameworkElement m_control{ nullptr };
        int32_t m_type{ 0 };
        hstring m_value;
        hstring m_checkableValue{ L"on" };
        bool m_checked{ false };
        bool m_appearanceNone{ false };
        std::optional<uint32_t> m_placeholderColor;
        float m_fieldWidth{ -1.0f };
        hstring m_placeholder;
        bool m_multiple{ false };
        hstring m_accept;
        bool m_readOnly{ false };
        bool m_enabled{ true };
        int32_t m_maxLength{ -1 };
        hstring m_min;
        hstring m_max;
        hstring m_step;
        hstring m_options;
        int32_t m_selected{ -1 };
        hstring m_fontFamily;
        std::shared_ptr<mason_form::Events> m_events;
        mason_form::TextStyle m_textApplied;
        mason_form::TextShadows m_textShadows;
        winrt::xaml::Controls::Border m_swatch{ nullptr };
        winrt::xaml::Controls::Button m_fileButton{ nullptr };
        winrt::xaml::Controls::TextBlock m_fileLabel{ nullptr };
        std::vector<hstring> m_fileNames;
        bool m_picking{ false };
        bool m_wasHidden{ false };
    };
}

namespace winrt::NativeScript::Mason::factory_implementation
{
    struct Input : InputT<Input, implementation::Input>
    {
    };
}
