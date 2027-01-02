#pragma once
#include "BatchExecutor.h"
#include "StyleKeys.h"

#include <winrt/NativeScript.Mason.h>
#include <cstdint>
#include <cstring>
#include <limits>
#include <memory>
#include <mutex>
#include <string>
#include <string_view>
#include <unordered_map>
#include <utility>
#include <vector>

namespace mason_batch
{
    namespace nsm = winrt::NativeScript::Mason;
    namespace mux = winrt::xaml;
    namespace muxc = winrt::xaml::Controls;

    // MASON_BATCH_PROTOCOL v1 framing (exact parity with crates/mason-core/src/batch.rs).
    inline constexpr uint32_t kHeaderLen = 8u;
    inline constexpr uint32_t kRecordHeaderLen = 8u;
    inline constexpr uint32_t kRefCountOffset = mason_style_keys::kRefCount; // 320
    inline constexpr uint32_t kRefCountSize = 4u;                            // [320..324)

    enum Opcode : uint8_t
    {
        kOpCreateNode = 0x01,
        kOpDestroyNode = 0x02,
        kOpInsertChild = 0x03,
        kOpRemoveChild = 0x04,
        kOpWriteStyleBytes = 0x05,
        kOpCommitStyle = 0x06,
        kOpApplyCssDecls = 0x07,
        kOpSetText = 0x08,
        kOpSetImageSrc = 0x09,
        kOpSetScrollOptions = 0x0A,
        kOpSetInputProp = 0x0B,
        kOpSetEventMask = 0x0C,
        kOpLayoutRoot = 0x0D,
        kOpSetPseudoState = 0x0E,
        kOpSetAria = 0x0F,
    };

    enum NodeKind : uint8_t
    {
        kKindView = 0,
        kKindText = 1,
        kKindTextNode = 2,
        kKindImage = 3,
        kKindScroll = 4,
        kKindButton = 5,
        kKindInput = 6,
        kKindTextArea = 7,
        kKindList = 8,
        kKindLi = 9,
        kKindBr = 10,
        kKindForeign = 11,
    };

    inline constexpr uint16_t kNodeFlagAnonymous = 1u << 0;

    inline constexpr uint32_t kScrollFlagX = 1u << 0;
    inline constexpr uint32_t kScrollFlagY = 1u << 1;
    inline constexpr uint32_t kScrollFlagShowIndicator = 1u << 2;
    inline constexpr uint16_t kScrollExtraApplyScrollTo = 1u << 0;

    enum InputProp : uint16_t
    {
        kInputPropValue = 1,
        kInputPropPlaceholder = 2,
        kInputPropDisabled = 3,
        kInputPropReadOnly = 4,
        kInputPropSecure = 5,
        kInputPropMultiline = 6,
        kInputPropMaxLength = 7,
        kInputPropChecked = 8,
        kInputPropFocus = 9,
    };

    enum EventMaskBits : uint32_t
    {
        kEvtClick = 1u << 0,
        kEvtPointer = 1u << 1,
        kEvtHover = 1u << 2,
        kEvtInput = 1u << 3,
        kEvtFocus = 1u << 4,
        kEvtScroll = 1u << 5,
        kEvtLayout = 1u << 6,
        kEvtKey = 1u << 7,
    };

    // Canonical MasonBatchAriaProp v1 IDs (1..12 only; exact parity with crates/mason-core/src/batch.rs).
    enum AriaProp : uint16_t
    {
        kAriaLabel = 1,
        kAriaRole = 2,
        kAriaChecked = 3,
        kAriaDisabled = 4,
        kAriaExpanded = 5,
        kAriaHidden = 6,
        kAriaSelected = 7,
        kAriaLive = 8,
        kAriaValueMin = 9,
        kAriaValueMax = 10,
        kAriaValueNow = 11,
        kAriaValueText = 12,
    };

    inline winrt::hstring AriaAttrName(uint16_t propId)
    {
        switch (propId)
        {
        case kAriaLabel: return L"aria-label";
        case kAriaRole: return L"role";
        case kAriaChecked: return L"aria-checked";
        case kAriaDisabled: return L"aria-disabled";
        case kAriaExpanded: return L"aria-expanded";
        case kAriaHidden: return L"aria-hidden";
        case kAriaSelected: return L"aria-selected";
        case kAriaLive: return L"aria-live";
        case kAriaValueMin: return L"aria-valuemin";
        case kAriaValueMax: return L"aria-valuemax";
        case kAriaValueNow: return L"aria-valuenow";
        case kAriaValueText: return L"aria-valuetext";
        default: return {};
        }
    }

    template <typename T>
    inline T ReadLE(const uint8_t* ptr) noexcept
    {
        T v{};
        std::memcpy(&v, ptr, sizeof(T));
        return v;
    }

    inline constexpr uint32_t Align4(uint32_t n) noexcept
    {
        return (n + 3u) & ~3u;
    }

    inline constexpr bool IsAligned4(uint32_t n) noexcept
    {
        return (n & 3u) == 0u;
    }

    // Overflow-safe check: cmd_len - pos >= need.
    inline constexpr bool HasBytes(uint32_t pos, uint32_t need, uint32_t total) noexcept
    {
        return pos <= total && need <= total - pos;
    }

    // True when [styleOffset, styleOffset + byteLen) touches StyleKeys::REF_COUNT [320..324).
    inline constexpr bool OverlapsRefCount(uint32_t styleOffset, uint32_t byteLen) noexcept
    {
        if (byteLen == 0u) return false;
        const uint32_t end = styleOffset + byteLen;
        return styleOffset < (kRefCountOffset + kRefCountSize) && end > kRefCountOffset;
    }

    // Validates string slice bounds even when len == 0 (offset must be <= strLen).
    inline bool ValidateStringSlice(const uint8_t* strPtr, uint32_t strLen, uint32_t offset, uint32_t len) noexcept
    {
        if (offset > strLen || len > strLen - offset) return false;
        if (len > 0u && !strPtr) return false;
        if (len > static_cast<uint32_t>((std::numeric_limits<int>::max)())) return false;
        return true;
    }

    inline bool IsValidUtf8(const uint8_t* data, uint32_t len) noexcept
    {
        if (len == 0u) return true;
        if (!data || len > static_cast<uint32_t>((std::numeric_limits<int>::max)())) return false;
        return MultiByteToWideChar(
            CP_UTF8,
            MB_ERR_INVALID_CHARS,
            reinterpret_cast<const char*>(data),
            static_cast<int>(len),
            nullptr,
            0) > 0;
    }

    // Strict UTF-8 -> HSTRING decoder: rejects len > INT_MAX and malformed UTF-8 sequences.
    inline bool TryUtf8ToHstring(const uint8_t* data, uint32_t len, winrt::hstring& out)
    {
        out = {};
        if (len == 0u) return true;
        if (!data || len > static_cast<uint32_t>((std::numeric_limits<int>::max)())) return false;
        const char* src = reinterpret_cast<const char*>(data);
        const int ilen = static_cast<int>(len);
        wchar_t stack[256];
        if (len < 256u)
        {
            const int n = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, src, ilen, stack, 256);
            if (n > 0)
            {
                out = winrt::hstring(stack, static_cast<uint32_t>(n));
                return true;
            }
            if (GetLastError() != ERROR_INSUFFICIENT_BUFFER) return false;
        }
        const int needed = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, src, ilen, nullptr, 0);
        if (needed <= 0) return false;
        std::wstring wide(static_cast<size_t>(needed), L'\0');
        const int written = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, src, ilen, wide.data(), needed);
        if (written <= 0) return false;
        out = winrt::hstring(wide.data(), static_cast<uint32_t>(written));
        return true;
    }

    inline bool DecodeStringSlice(
        const uint8_t* strPtr,
        uint32_t strLen,
        uint32_t offset,
        uint32_t len,
        winrt::hstring& out)
    {
        if (!ValidateStringSlice(strPtr, strLen, offset, len)) return false;
        return TryUtf8ToHstring(len > 0u ? (strPtr + offset) : nullptr, len, out);
    }

    struct NodeEntry
    {
        uint32_t id{ 0 };
        uint8_t kind{ 0 };
        uint8_t subkind{ 0 };
        uint16_t flags{ 0 };
        mux::UIElement outerUI{ nullptr };
        mux::UIElement contentUI{ nullptr };
        nsm::IMasonElement masonElement{ nullptr };
        nsm::Node node{ nullptr };
        muxc::ScrollViewer scrollViewer{ nullptr };
        mux::UIElement foreignChild{ nullptr };
        uint32_t parentId{ 0 };
        uint32_t eventMask{ 0 };
        std::vector<std::pair<winrt::hstring, int64_t>> listeners;
        winrt::event_token sizeChangedToken{};
        bool sizeChangedHooked{ false };
    };

    struct State : std::enable_shared_from_this<State>
    {
        std::unordered_map<uint32_t, NodeEntry> nodes;
        std::unordered_map<uint32_t, mux::UIElement> pendingForeign;
        mutable std::mutex callbackMutex;
        EventCallback eventCallback{ nullptr };
        void* eventUserCtx{ nullptr };
        bool destroyed{ false };

        ~State();

        void Shutdown() noexcept;
        void ClearAll();

        // BatchEvents.cpp
        void SetCallback(EventCallback cb, void* userCtx) noexcept;
        bool HasEventCallback() const noexcept;
        void EmitEvent(uint32_t nodeId, const char* eventType, const char* payloadJson) const noexcept;
        void UnhookEvents(NodeEntry& entry);
        void AddMasonEvent(NodeEntry& entry, winrt::hstring const& type);
        void RemoveMasonEventType(NodeEntry& entry, std::wstring_view type);
        void HookLayoutEvent(NodeEntry& entry);
        void SetEventMask(NodeEntry& entry, uint32_t newMask);

        // BatchExecutor.cpp
        void CreateNode(uint32_t nodeId, uint8_t kind, uint8_t subkind, uint16_t nodeFlags);
        void DestroyNode(uint32_t nodeId);
        void InsertChild(uint32_t parentId, uint32_t childId, int32_t index);
        void RemoveChild(uint32_t parentId, uint32_t childId);
        int32_t SetForeignElement(uint32_t nodeId, mux::UIElement const& element);
        void ApplyCssDecls(NodeEntry& entry, std::string const& css);
        void SetScrollOptions(NodeEntry& entry, uint16_t extra, uint32_t scrollFlags, float scrollX, float scrollY);
        void SetInputProp(NodeEntry& entry, uint16_t propId, uint16_t intVal, winrt::hstring const& strVal);
        void SetText(NodeEntry& entry, winrt::hstring const& text);
        void LayoutRoot(NodeEntry& entry, float availW, float availH, float dpiScale);
        void SetPseudoState(NodeEntry& entry, uint16_t pseudoMask);
        int32_t Exec(const uint8_t* cmd_ptr, uint32_t cmd_len, const uint8_t* str_ptr, uint32_t str_len);
    };

    void SyncOverflowDirty(nsm::IMasonElement const& element);
}
