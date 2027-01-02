#include "pch.h"
#include "BatchExecutor.h"
#include <cstdint>

// cppwinrt's generated module.g.cpp defines the module entry points as WINRT_GetActivationFactory /
// WINRT_CanUnloadNow. The OS WinRT activator (RoGetActivationFactory) loads the in-proc server and
// calls the classic export names DllGetActivationFactory / DllCanUnloadNow. The cppwinrt NuGet does
// not emit these exports by itself (the VS template normally provides them), so a hand-authored
// component must surface them. Forward to the generated implementation.
//
// These extern declarations must match module.g.cpp's definitions exactly so the linker resolves
// them to the generated symbols.
int32_t __stdcall WINRT_GetActivationFactory(void* classId, void** factory) noexcept;
int32_t __stdcall WINRT_CanUnloadNow() noexcept;

extern "C" __declspec(dllexport) int32_t __stdcall DllGetActivationFactory(void* classId, void** factory) noexcept
{
    return WINRT_GetActivationFactory(classId, factory);
}

// pch.h's <unknwn.h> exposes the system combaseapi declaration of DllCanUnloadNow
// (HRESULT, no dllexport), so this definition must match it exactly — the export is added
// via the linker pragma instead of __declspec(dllexport). PRIVATE keeps it out of the
// import library (LNK4104), matching COM in-proc server convention.
#pragma comment(linker, "/export:DllCanUnloadNow,PRIVATE")
extern "C" HRESULT __stdcall DllCanUnloadNow()
{
    return WINRT_CanUnloadNow();
}

// Direct C ABI exports for zero-projection [DllImport] access from C# / .NET DotNetBridge
// implementing MASON_BATCH_PROTOCOL v1.

extern "C" __declspec(dllexport) void* __cdecl mason_win_batch_create(void) noexcept
{
    return mason_batch::CreateContext();
}

extern "C" __declspec(dllexport) void __cdecl mason_win_batch_destroy(void* ctx) noexcept
{
    mason_batch::DestroyContext(ctx);
}

extern "C" __declspec(dllexport) int32_t __cdecl mason_win_batch_exec(
    void* ctx,
    const uint8_t* cmd_ptr,
    uint32_t cmd_len,
    const uint8_t* str_ptr,
    uint32_t str_len) noexcept
{
    return mason_batch::ExecContext(ctx, cmd_ptr, cmd_len, str_ptr, str_len);
}

extern "C" __declspec(dllexport) void* __cdecl mason_win_batch_get_ui_abi(
    void* ctx,
    uint32_t node_id) noexcept
{
    return mason_batch::GetUiAbi(ctx, node_id);
}

extern "C" __declspec(dllexport) int32_t __cdecl mason_win_batch_set_foreign_ui_abi(
    void* ctx,
    uint32_t node_id,
    void* ui_inspectable_abi) noexcept
{
    return mason_batch::SetForeignUiAbi(ctx, node_id, ui_inspectable_abi);
}

extern "C" __declspec(dllexport) void __cdecl mason_win_batch_set_event_callback(
    void* ctx,
    void(__cdecl* cb)(void* user_ctx, uint32_t node_id, const char* event_type, const char* payload_json),
    void* user_ctx) noexcept
{
    mason_batch::SetEventCallback(ctx, cb, user_ctx);
}

extern "C" __declspec(dllexport) int32_t __cdecl mason_win_batch_get_rect(
    void* ctx,
    uint32_t node_id,
    float* out_xywh4) noexcept
{
    return mason_batch::GetRect(ctx, node_id, out_xywh4);
}

extern "C" __declspec(dllexport) int32_t __cdecl mason_win_batch_get_scroll_offset(
    void* ctx,
    uint32_t node_id,
    float* out_xy2) noexcept
{
    return mason_batch::GetScrollOffset(ctx, node_id, out_xy2);
}

extern "C" __declspec(dllexport) uint32_t __cdecl mason_win_batch_version(void) noexcept
{
    return mason_batch::Version();
}
