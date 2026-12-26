#pragma once
#include <array>
#include <cstdint>
#include <memory>
#include <string>
namespace mason_shadow
{
    struct State;
}

namespace mason_visual
{
    // Bumped when a window's rasterization scale changes, so masks drawn in device pixels redraw.
    inline uint32_t g_scaleEpoch = 1;

    // What mason_visual::Apply last installed. Arrange reaches every ancestor of a changed node, so
    // Apply skips rebuilding brushes, clips and borders unless inputs changed or something else
    // replaced the brush or clip.
    struct AppliedState
    {
        static constexpr size_t kInputs = 20;
        std::array<uint32_t, kInputs> inputs{};
        winrt::xaml::Media::Brush background{ nullptr };
        // The brush Apply itself painted, to tell it apart from a gradient set through Css.
        winrt::xaml::Media::Brush installed{ nullptr };
        // The Css gradient a masked background rounds, while `installed` is that mask.
        winrt::xaml::Media::LinearGradientBrush gradient{ nullptr };
        winrt::xaml_composition::CompositionClip clip{ nullptr };
        winrt::xaml_composition::Visual visual{ nullptr };
        bool border{ false };
        // The element's native content fills its border box, so the border has to paint over it.
        bool borderOnTop{ false };
        winrt::xaml_composition::ShapeVisual borderVisual{ nullptr };
        winrt::xaml_composition::CompositionRoundedRectangleGeometry borderGeometry{ nullptr };
        float borderStroke{ 0.0f };
        uint32_t borderColor{ 0 };
        float borderRadius{ 0.0f };
        winrt::xaml_composition::SpriteVisual borderSprite{ nullptr };
        std::string borderKey;
        winrt::xaml_composition::SpriteVisual outlineSprite{ nullptr };
        std::shared_ptr<mason_shadow::State> shadow;
        uint64_t shadowVersion{ 0 };
        uint64_t filterVersion{ 0 };
        int32_t zIndex{ 0 };
        bool watchingBackground{ false };
        float width{ -1.0f };
        float height{ -1.0f };
        uint32_t scaleEpoch{ 0 };
        // Set by SyncStyle: the style buffer may no longer match `inputs`.
        bool styleDirty{ true };
        // A rounded clip that depends on whether descendants overflow can't be skipped on size alone.
        bool subtreeDependent{ false };
        bool valid{ false };
    };
}
