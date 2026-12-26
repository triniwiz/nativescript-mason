#pragma once
#include <memory>
#include <vector>
#include <winrt/NativeScript.Mason.h>

// A container's children in author order, and the anonymous Texts its inline ones are drawn in.
namespace mason_content
{
    struct Item
    {
        void* key{ nullptr };
        winrt::xaml::UIElement element{ nullptr };
        winrt::NativeScript::Mason::Node node{ nullptr };
        // A TextNode, or the one that stands for a <br> inside a Text.
        winrt::NativeScript::Mason::TextNode run{ nullptr };
    };

    struct State
    {
        std::vector<Item> items;
        std::vector<winrt::NativeScript::Mason::Text> anonymous;
        winrt::hstring fontFamily;
        uint8_t layout{ 0 };
        bool queued{ false };

        // As a child itself:
        winrt::weak_ref<winrt::xaml::UIElement> container;
        uint8_t signature{ 0 };
        bool blockified{ false };
    };

    void Insert(winrt::xaml::UIElement const& parent, winrt::xaml::UIElement const& element, int32_t index);
    void Remove(winrt::xaml::UIElement const& parent, winrt::xaml::UIElement const& element);
    void Clear(winrt::xaml::UIElement const& parent);
    void SetFont(winrt::xaml::UIElement const& element, winrt::hstring const& families);
    void Flush();
    void StyleSynced(winrt::xaml::UIElement const& element, winrt::NativeScript::Mason::Node const& node);
}
