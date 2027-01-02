#include "pch.h"
#include "BatchExecutor.h"
#include "BatchProtocol.h"
#include "BatchExecutor.g.cpp"

#include <winrt/NativeScript.Mason.h>
#include <winrt/Windows.Storage.Streams.h>
#include <algorithm>
#include <cstring>
#include <string>
#include <utility>
#include <vector>

#include "Aria.h"
#include "BufferUtil.h"
#include "ChildContent.h"
#include "Css.h"
#include "Node.h"
#include "ScrollHost.h"
#include "StyleKeys.h"

using namespace winrt;

namespace mason_batch
{
    namespace
    {
        namespace native = winrt::NativeScript::Mason::implementation;
    }

    State::~State()
    {
        Shutdown();
    }

    void State::Shutdown() noexcept
    {
        {
            std::lock_guard<std::mutex> lock(callbackMutex);
            destroyed = true;
            eventCallback = nullptr;
            eventUserCtx = nullptr;
        }
        try
        {
            ClearAll();
        }
        catch (...)
        {
        }
    }

    void State::ClearAll()
    {
        std::vector<uint32_t> ids;
        ids.reserve(nodes.size());
        for (auto const& kv : nodes) ids.push_back(kv.first);
        for (uint32_t id : ids) DestroyNode(id);
        nodes.clear();
        pendingForeign.clear();
    }

    void State::CreateNode(uint32_t nodeId, uint8_t kind, uint8_t subkind, uint16_t nodeFlags)
    {
        if (nodes.contains(nodeId)) DestroyNode(nodeId);

        NodeEntry entry;
        entry.id = nodeId;
        entry.kind = kind;
        entry.subkind = subkind;
        entry.flags = nodeFlags;

        const bool isAnonymous = (nodeFlags & kNodeFlagAnonymous) != 0u;
        auto bindSimple = [&](auto const& el)
        {
            entry.outerUI = el;
            entry.contentUI = el;
            entry.masonElement = el;
        };

        switch (kind)
        {
        case kKindView: bindSimple(nsm::View()); break;
        case kKindText:
        {
            nsm::Text t;
            if (isAnonymous) t.IsAnonymous(true);
            bindSimple(t);
            break;
        }
        case kKindTextNode: bindSimple(nsm::TextNode()); break;
        case kKindImage: bindSimple(nsm::Image()); break;
        case kKindScroll:
        {
            nsm::View inner;
            muxc::ScrollViewer sv;
            sv.HorizontalContentAlignment(mux::HorizontalAlignment::Left);
            sv.VerticalContentAlignment(mux::VerticalAlignment::Top);
            sv.HorizontalScrollMode(muxc::ScrollMode::Disabled);
            sv.HorizontalScrollBarVisibility(muxc::ScrollBarVisibility::Disabled);
            sv.VerticalScrollMode(muxc::ScrollMode::Enabled);
            sv.VerticalScrollBarVisibility(muxc::ScrollBarVisibility::Auto);
            sv.Content(inner);
            entry.scrollViewer = sv;
            entry.outerUI = sv;
            entry.contentUI = inner;
            entry.masonElement = inner;
            entry.node = entry.masonElement.Node();
            auto* impl = winrt::get_self<native::Node>(entry.node);
            if (uint8_t* style = mason_style_prepare_mut_ptr(impl->MasonPtr(), impl->NodePtr()))
            {
                style[mason_style_keys::kOverflowX] = 1; // hidden
                style[mason_style_keys::kOverflowY] = 4; // auto
                SyncOverflowDirty(entry.masonElement);
            }
            break;
        }
        case kKindButton: bindSimple(nsm::Text::CreateButton()); break;
        case kKindInput:
        {
            nsm::Input inp;
            if (subkind != 0) inp.Type(static_cast<int32_t>(subkind));
            bindSimple(inp);
            break;
        }
        case kKindTextArea: bindSimple(nsm::TextArea()); break;
        case kKindList: bindSimple(nsm::List(subkind != 0)); break;
        case kKindLi: bindSimple(nsm::Li()); break;
        case kKindBr: bindSimple(nsm::Br()); break;
        case kKindForeign:
        default:
        {
            nsm::View host;
            bindSimple(host);
            if (auto pit = pendingForeign.find(nodeId); pit != pendingForeign.end())
            {
                mux::UIElement child = std::move(pit->second);
                pendingForeign.erase(pit);
                if (child)
                {
                    native::Css::ReparentChild(host, child, 0);
                    entry.foreignChild = child;
                }
            }
            break;
        }
        }

        if (kind != kKindForeign) pendingForeign.erase(nodeId);
        if (!entry.node && entry.masonElement) entry.node = entry.masonElement.Node();
        if (isAnonymous && entry.node)
        {
            auto* impl = winrt::get_self<native::Node>(entry.node);
            mason_node_set_anonymous(impl->MasonPtr(), impl->NodePtr(), true);
        }
        nodes.emplace(nodeId, std::move(entry));
    }

    void State::DestroyNode(uint32_t nodeId)
    {
        auto it = nodes.find(nodeId);
        if (it == nodes.end())
        {
            pendingForeign.erase(nodeId);
            return;
        }
        for (auto& [id, child] : nodes)
        {
            (void)id;
            if (child.parentId == nodeId) child.parentId = 0;
        }
        NodeEntry entry = std::move(it->second);
        nodes.erase(it);
        pendingForeign.erase(nodeId);

        UnhookEvents(entry);
        if (entry.parentId != 0)
        {
            auto pit = nodes.find(entry.parentId);
            if (pit != nodes.end() && pit->second.contentUI && entry.outerUI)
            {
                mason_content::Remove(pit->second.contentUI, entry.outerUI);
            }
        }
        if (entry.foreignChild && entry.contentUI)
        {
            if (auto panel = entry.contentUI.try_as<muxc::Panel>())
            {
                native::Css::RemoveChild(panel, entry.foreignChild);
            }
            entry.foreignChild = nullptr;
        }
        if (entry.scrollViewer) entry.scrollViewer.Content(nullptr);
        if (entry.contentUI)
        {
            mason_content::Clear(entry.contentUI);
            mason_scroll::Release(entry.contentUI);
        }
    }

    void State::InsertChild(uint32_t parentId, uint32_t childId, int32_t index)
    {
        auto pit = nodes.find(parentId);
        auto cit = nodes.find(childId);
        if (pit == nodes.end() || cit == nodes.end()) return;
        auto& parent = pit->second;
        auto& child = cit->second;
        if (!parent.contentUI || !child.outerUI) return;

        if (child.parentId != 0 && child.parentId != parentId)
        {
            auto oldIt = nodes.find(child.parentId);
            if (oldIt != nodes.end() && oldIt->second.contentUI)
            {
                mason_content::Remove(oldIt->second.contentUI, child.outerUI);
            }
        }
        mason_content::Insert(parent.contentUI, child.outerUI, index);
        child.parentId = parentId;
    }

    void State::RemoveChild(uint32_t parentId, uint32_t childId)
    {
        auto pit = nodes.find(parentId);
        auto cit = nodes.find(childId);
        if (pit == nodes.end() || cit == nodes.end()) return;
        if (pit->second.contentUI && cit->second.outerUI)
        {
            mason_content::Remove(pit->second.contentUI, cit->second.outerUI);
        }
        if (cit->second.parentId == parentId) cit->second.parentId = 0;
    }

    int32_t State::SetForeignElement(uint32_t nodeId, mux::UIElement const& element)
    {
        auto it = nodes.find(nodeId);
        if (it == nodes.end())
        {
            if (!element) return pendingForeign.erase(nodeId) > 0 ? 0 : -1;
            pendingForeign.insert_or_assign(nodeId, element);
            return 0;
        }
        auto& entry = it->second;
        auto panel = entry.contentUI ? entry.contentUI.try_as<muxc::Panel>() : nullptr;
        if (!panel) return -2;

        if (entry.foreignChild)
        {
            native::Css::RemoveChild(panel, entry.foreignChild);
            entry.foreignChild = nullptr;
        }
        if (element)
        {
            native::Css::ReparentChild(panel, element, 0);
            entry.foreignChild = element;
        }
        return 0;
    }

    int32_t State::Exec(const uint8_t* cmd_ptr, uint32_t cmd_len, const uint8_t* str_ptr, uint32_t str_len)
    {
        if (!cmd_ptr || cmd_len < kHeaderLen) return -1;
        if (ReadLE<uint32_t>(cmd_ptr) != kProtocolMagic) return -2;
        if (ReadLE<uint16_t>(cmd_ptr + 4u) != kProtocolVersion) return -3;
        if (!IsAligned4(cmd_len)) return -4;

        uint32_t pos = kHeaderLen;
        int32_t executed = 0;

        while (pos < cmd_len)
        {
            if (!HasBytes(pos, kRecordHeaderLen, cmd_len)) return -4;
            const uint8_t opcode = cmd_ptr[pos];
            const uint16_t extra = ReadLE<uint16_t>(cmd_ptr + pos + 2u);
            const uint32_t nodeId = ReadLE<uint32_t>(cmd_ptr + pos + 4u);

            switch (opcode)
            {
            case kOpCreateNode:
                if (!HasBytes(pos, 12u, cmd_len)) return -4;
                CreateNode(nodeId, cmd_ptr[pos + 8u], cmd_ptr[pos + 9u], ReadLE<uint16_t>(cmd_ptr + pos + 10u));
                pos += 12u;
                break;
            case kOpDestroyNode:
                DestroyNode(nodeId);
                pos += 8u;
                break;
            case kOpInsertChild:
                if (!HasBytes(pos, 16u, cmd_len)) return -4;
                InsertChild(nodeId, ReadLE<uint32_t>(cmd_ptr + pos + 8u), ReadLE<int32_t>(cmd_ptr + pos + 12u));
                pos += 16u;
                break;
            case kOpRemoveChild:
                if (!HasBytes(pos, 12u, cmd_len)) return -4;
                RemoveChild(nodeId, ReadLE<uint32_t>(cmd_ptr + pos + 8u));
                pos += 12u;
                break;
            case kOpWriteStyleBytes:
            {
                if (!HasBytes(pos, 12u, cmd_len)) return -4;
                const uint16_t styleOffset = ReadLE<uint16_t>(cmd_ptr + pos + 8u);
                const uint16_t byteLen = ReadLE<uint16_t>(cmd_ptr + pos + 10u);
                const uint32_t paddedLen = Align4(static_cast<uint32_t>(byteLen));
                if (!HasBytes(pos, 12u + paddedLen, cmd_len)) return -4;
                if (static_cast<uint32_t>(styleOffset) + static_cast<uint32_t>(byteLen) > mason_style_keys::kStyleBufferSize) return -6;
                if (OverlapsRefCount(styleOffset, byteLen)) return -5;
                if (auto it = nodes.find(nodeId); it != nodes.end() && it->second.node && byteLen > 0)
                {
                    auto* impl = winrt::get_self<native::Node>(it->second.node);
                    if (uint8_t* data = mason_style_prepare_mut_ptr(impl->MasonPtr(), impl->NodePtr()))
                    {
                        std::memcpy(data + styleOffset, cmd_ptr + pos + 12u, byteLen);
                    }
                }
                pos += 12u + paddedLen;
                break;
            }
            case kOpCommitStyle:
                if (!HasBytes(pos, 24u, cmd_len)) return -4;
                if (auto it = nodes.find(nodeId); it != nodes.end() && it->second.masonElement)
                {
                    it->second.masonElement.SyncStyle(
                        static_cast<int32_t>(ReadLE<uint32_t>(cmd_ptr + pos + 8u)),
                        static_cast<int32_t>(ReadLE<uint32_t>(cmd_ptr + pos + 12u)),
                        static_cast<int32_t>(ReadLE<uint32_t>(cmd_ptr + pos + 16u)),
                        static_cast<int32_t>(ReadLE<uint32_t>(cmd_ptr + pos + 20u)));
                }
                pos += 24u;
                break;
            case kOpApplyCssDecls:
            {
                if (!HasBytes(pos, 16u, cmd_len)) return -4;
                const uint32_t strOffset = ReadLE<uint32_t>(cmd_ptr + pos + 8u);
                const uint32_t sLen = ReadLE<uint32_t>(cmd_ptr + pos + 12u);
                if (!ValidateStringSlice(str_ptr, str_len, strOffset, sLen)) return -6;
                const uint8_t* raw = sLen > 0u ? (str_ptr + strOffset) : nullptr;
                if (!IsValidUtf8(raw, sLen)) return -6;
                if (sLen > 0u && std::memchr(raw, '\0', sLen) != nullptr) return -6;
                if (auto it = nodes.find(nodeId); it != nodes.end())
                {
                    ApplyCssDecls(it->second, sLen > 0u ? std::string(reinterpret_cast<const char*>(raw), sLen) : std::string{});
                }
                pos += 16u;
                break;
            }
            case kOpSetText:
            {
                if (!HasBytes(pos, 16u, cmd_len)) return -4;
                winrt::hstring text;
                if (!DecodeStringSlice(str_ptr, str_len, ReadLE<uint32_t>(cmd_ptr + pos + 8u), ReadLE<uint32_t>(cmd_ptr + pos + 12u), text)) return -6;
                if (auto it = nodes.find(nodeId); it != nodes.end()) SetText(it->second, text);
                pos += 16u;
                break;
            }
            case kOpSetImageSrc:
            {
                if (!HasBytes(pos, 16u, cmd_len)) return -4;
                winrt::hstring src;
                if (!DecodeStringSlice(str_ptr, str_len, ReadLE<uint32_t>(cmd_ptr + pos + 8u), ReadLE<uint32_t>(cmd_ptr + pos + 12u), src)) return -6;
                if (auto it = nodes.find(nodeId); it != nodes.end() && it->second.kind == kKindImage && it->second.contentUI)
                    it->second.contentUI.as<nsm::Image>().Source(src);
                pos += 16u;
                break;
            }
            case kOpSetScrollOptions:
                if (!HasBytes(pos, 20u, cmd_len)) return -4;
                if (auto it = nodes.find(nodeId); it != nodes.end())
                    SetScrollOptions(it->second, extra, ReadLE<uint32_t>(cmd_ptr + pos + 8u), ReadLE<float>(cmd_ptr + pos + 12u), ReadLE<float>(cmd_ptr + pos + 16u));
                pos += 20u;
                break;
            case kOpSetInputProp:
            {
                if (!HasBytes(pos, 20u, cmd_len)) return -4;
                winrt::hstring strVal;
                if (!DecodeStringSlice(str_ptr, str_len, ReadLE<uint32_t>(cmd_ptr + pos + 12u), ReadLE<uint32_t>(cmd_ptr + pos + 16u), strVal)) return -6;
                if (auto it = nodes.find(nodeId); it != nodes.end())
                    SetInputProp(it->second, ReadLE<uint16_t>(cmd_ptr + pos + 8u), ReadLE<uint16_t>(cmd_ptr + pos + 10u), strVal);
                pos += 20u;
                break;
            }
            case kOpSetEventMask:
                if (!HasBytes(pos, 12u, cmd_len)) return -4;
                if (auto it = nodes.find(nodeId); it != nodes.end()) SetEventMask(it->second, ReadLE<uint32_t>(cmd_ptr + pos + 8u));
                pos += 12u;
                break;
            case kOpLayoutRoot:
                if (!HasBytes(pos, 20u, cmd_len)) return -4;
                if (auto it = nodes.find(nodeId); it != nodes.end())
                    LayoutRoot(it->second, ReadLE<float>(cmd_ptr + pos + 8u), ReadLE<float>(cmd_ptr + pos + 12u), ReadLE<float>(cmd_ptr + pos + 16u));
                pos += 20u;
                break;
            case kOpSetPseudoState:
                if (!HasBytes(pos, 12u, cmd_len)) return -4;
                if (auto it = nodes.find(nodeId); it != nodes.end()) SetPseudoState(it->second, ReadLE<uint16_t>(cmd_ptr + pos + 8u));
                pos += 12u;
                break;
            case kOpSetAria:
            {
                if (!HasBytes(pos, 20u, cmd_len)) return -4;
                const uint16_t propId = ReadLE<uint16_t>(cmd_ptr + pos + 8u);
                winrt::hstring raw;
                if (!DecodeStringSlice(str_ptr, str_len, ReadLE<uint32_t>(cmd_ptr + pos + 12u), ReadLE<uint32_t>(cmd_ptr + pos + 16u), raw)) return -6;
                if (auto it = nodes.find(nodeId); it != nodes.end() && it->second.contentUI)
                    if (const winrt::hstring name = AriaAttrName(propId); !name.empty()) mason_aria::Set(it->second.contentUI, name, raw);
                pos += 20u;
                break;
            }
            default:
                return -5;
            }

            ++executed;
        }
        return executed;
    }

    struct ContextHolder
    {
        std::shared_ptr<State> state{ std::make_shared<State>() };
    };

    void* CreateContext() noexcept
    {
        try { return new ContextHolder(); }
        catch (...) { return nullptr; }
    }

    void DestroyContext(void* ctx) noexcept
    {
        if (!ctx) return;
        try
        {
            auto* holder = static_cast<ContextHolder*>(ctx);
            if (holder->state) holder->state->Shutdown();
            delete holder;
        }
        catch (...) {}
    }

    int32_t ExecContext(void* ctx, const uint8_t* cmd_ptr, uint32_t cmd_len, const uint8_t* str_ptr, uint32_t str_len) noexcept
    {
        if (!ctx) return -1;
        try { return static_cast<ContextHolder*>(ctx)->state->Exec(cmd_ptr, cmd_len, str_ptr, str_len); }
        catch (...) { return -99; }
    }

    void* GetUiAbi(void* ctx, uint32_t node_id) noexcept
    {
        if (!ctx) return nullptr;
        try
        {
            auto& nodes = static_cast<ContextHolder*>(ctx)->state->nodes;
            auto it = nodes.find(node_id);
            if (it == nodes.end() || !it->second.outerUI) return nullptr;
            winrt::Windows::Foundation::IInspectable insp = it->second.outerUI;
            return winrt::detach_abi(insp);
        }
        catch (...) { return nullptr; }
    }

    int32_t SetForeignUiAbi(void* ctx, uint32_t node_id, void* ui_inspectable_abi) noexcept
    {
        if (!ctx) return -1;
        try
        {
            mux::UIElement element{ nullptr };
            if (ui_inspectable_abi)
            {
                winrt::Windows::Foundation::IInspectable insp{ nullptr };
                winrt::copy_from_abi(insp, ui_inspectable_abi);
                element = insp.try_as<mux::UIElement>();
                if (!element) return -2;
            }
            return static_cast<ContextHolder*>(ctx)->state->SetForeignElement(node_id, element);
        }
        catch (...) { return -99; }
    }

    void SetEventCallback(void* ctx, EventCallback cb, void* user_ctx) noexcept
    {
        if (!ctx) return;
        static_cast<ContextHolder*>(ctx)->state->SetCallback(cb, user_ctx);
    }

    int32_t GetRect(void* ctx, uint32_t node_id, float* out_xywh4) noexcept
    {
        if (!ctx || !out_xywh4) return -1;
        try
        {
            auto& nodes = static_cast<ContextHolder*>(ctx)->state->nodes;
            auto it = nodes.find(node_id);
            if (it == nodes.end() || !it->second.node) return -1;
            std::vector<winrt::Windows::Foundation::Rect> frames;
            winrt::get_self<native::Node>(it->second.node)->ShallowFrames(frames);
            if (frames.empty()) out_xywh4[0] = out_xywh4[1] = out_xywh4[2] = out_xywh4[3] = 0.0f;
            else { out_xywh4[0] = frames[0].X; out_xywh4[1] = frames[0].Y; out_xywh4[2] = frames[0].Width; out_xywh4[3] = frames[0].Height; }
            return 0;
        }
        catch (...) { return -99; }
    }

    int32_t GetScrollOffset(void* ctx, uint32_t node_id, float* out_xy2) noexcept
    {
        if (!ctx || !out_xy2) return -1;
        try
        {
            auto& nodes = static_cast<ContextHolder*>(ctx)->state->nodes;
            auto it = nodes.find(node_id);
            if (it == nodes.end() || !it->second.contentUI) return -1;
            out_xy2[0] = static_cast<float>(mason_scroll::Offset(it->second.contentUI, false));
            out_xy2[1] = static_cast<float>(mason_scroll::Offset(it->second.contentUI, true));
            return 0;
        }
        catch (...) { return -99; }
    }

    uint32_t Version() noexcept { return kProtocolVersion; }
}

namespace winrt::NativeScript::Mason::implementation
{
    BatchExecutor::BatchExecutor() : m_state(std::make_shared<mason_batch::State>()) {}
    BatchExecutor::~BatchExecutor() { if (m_state) m_state->Shutdown(); }

    int32_t BatchExecutor::Exec(
        winrt::Windows::Storage::Streams::IBuffer const& cmdBuffer,
        int32_t byteLength,
        hstring const& stringBlob)
    {
        if (!cmdBuffer || byteLength <= 0) return -1;
        uint8_t* ptr = nullptr;
        auto access = cmdBuffer.try_as<mason_buf::IBufferByteAccess>();
        if (!access || FAILED(access->Buffer(&ptr)) || !ptr) return -1;
        const uint32_t len = (std::min)(static_cast<uint32_t>(byteLength), cmdBuffer.Capacity());
        const std::string utf8 = stringBlob.empty() ? std::string{} : winrt::to_string(stringBlob);
        return m_state->Exec(ptr, len, reinterpret_cast<const uint8_t*>(utf8.data()), static_cast<uint32_t>(utf8.size()));
    }

    winrt::xaml::UIElement BatchExecutor::GetElement(uint32_t nodeId)
    {
        auto it = m_state->nodes.find(nodeId);
        return it != m_state->nodes.end() ? it->second.outerUI : nullptr;
    }

    int32_t BatchExecutor::SetForeignElement(uint32_t nodeId, winrt::xaml::UIElement const& element)
    {
        return m_state->SetForeignElement(nodeId, element);
    }
}
