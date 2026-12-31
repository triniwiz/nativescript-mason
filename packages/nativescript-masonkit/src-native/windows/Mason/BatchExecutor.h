#pragma once
#include "BatchExecutor.g.h"
#include <cstdint>
#include <memory>

namespace mason_batch
{
    using EventCallback = void(__cdecl*)(
        void* user_ctx,
        uint32_t node_id,
        const char* event_type,
        const char* payload_json);

    struct State;

    inline constexpr uint32_t kProtocolMagic = 0x4D424154u; // "MBAT"
    inline constexpr uint32_t kProtocolVersion = 1u;

    void* CreateContext() noexcept;
    void DestroyContext(void* ctx) noexcept;
    int32_t ExecContext(void* ctx, const uint8_t* cmd_ptr, uint32_t cmd_len, const uint8_t* str_ptr, uint32_t str_len) noexcept;
    void* GetUiAbi(void* ctx, uint32_t node_id) noexcept;
    int32_t SetForeignUiAbi(void* ctx, uint32_t node_id, void* ui_inspectable_abi) noexcept;
    void SetEventCallback(void* ctx, EventCallback cb, void* user_ctx) noexcept;
    int32_t GetRect(void* ctx, uint32_t node_id, float* out_xywh4) noexcept;
    int32_t GetScrollOffset(void* ctx, uint32_t node_id, float* out_xy2) noexcept;
    uint32_t Version() noexcept;
}

namespace winrt::NativeScript::Mason::implementation
{
    struct BatchExecutor : BatchExecutorT<BatchExecutor>
    {
        BatchExecutor();
        ~BatchExecutor();

        int32_t Exec(
            winrt::Windows::Storage::Streams::IBuffer const& cmdBuffer,
            int32_t byteLength,
            hstring const& stringBlob);
        winrt::xaml::UIElement GetElement(uint32_t nodeId);
        int32_t SetForeignElement(uint32_t nodeId, winrt::xaml::UIElement const& element);

        static uint32_t ProtocolVersion() noexcept { return mason_batch::kProtocolVersion; }

    private:
        std::shared_ptr<mason_batch::State> m_state;
    };
}

namespace winrt::NativeScript::Mason::factory_implementation
{
    struct BatchExecutor : BatchExecutorT<BatchExecutor, implementation::BatchExecutor>
    {
    };
}
