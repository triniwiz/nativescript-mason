#include "pch.h"
#include "BatchProtocol.h"

#include <cmath>
#include <cstdio>
#include <string>
#include <string_view>

#include "Event.h"
#include "Events.h"
#include "Input.h"
#include "Node.h"
#include "ScrollHost.h"
#include "TextArea.h"

namespace mason_batch
{
    namespace
    {
        namespace native = winrt::NativeScript::Mason::implementation;

        struct EventMaskGroup
        {
            uint32_t bit;
            const wchar_t* names[4];
        };

        constexpr EventMaskGroup kEventMaskGroups[] = {
            { kEvtClick,   { L"click", nullptr, nullptr, nullptr } },
            { kEvtPointer, { L"pointerdown", L"pointermove", L"pointerup", L"pointercancel" } },
            { kEvtHover,   { L"pointerenter", L"pointerleave", nullptr, nullptr } },
            { kEvtInput,   { L"input", L"change", nullptr, nullptr } },
            { kEvtFocus,   { L"focus", L"blur", nullptr, nullptr } },
            { kEvtScroll,  { L"scroll", L"scrollend", nullptr, nullptr } },
            { kEvtKey,     { L"keydown", L"keyup", nullptr, nullptr } },
        };

        void AppendJsonEscaped(std::string& out, std::string_view s)
        {
            out.push_back('"');
            for (unsigned char c : s)
            {
                switch (c)
                {
                case '"': out += "\\\""; break;
                case '\\': out += "\\\\"; break;
                case '\b': out += "\\b"; break;
                case '\f': out += "\\f"; break;
                case '\n': out += "\\n"; break;
                case '\r': out += "\\r"; break;
                case '\t': out += "\\t"; break;
                default:
                    if (c < 0x20)
                    {
                        char buf[8];
                        std::snprintf(buf, sizeof(buf), "\\u%04x", static_cast<unsigned int>(c));
                        out += buf;
                    }
                    else
                    {
                        out.push_back(static_cast<char>(c));
                    }
                    break;
                }
            }
            out.push_back('"');
        }

        void AppendJsonDouble(std::string& out, double v)
        {
            if (!std::isfinite(v))
            {
                out += "0";
                return;
            }
            char buf[48];
            std::snprintf(buf, sizeof(buf), "%.6g", v);
            out += buf;
        }

        std::string SerializeEventJson(mux::UIElement const& target, nsm::Event const& e)
        {
            const std::string type = winrt::to_string(e.Type());
            std::string json;
            json.reserve(160);
            json += "{\"type\":";
            AppendJsonEscaped(json, type);
            json += ",\"timeStamp\":";
            AppendJsonDouble(json, e.TimeStamp());

            if (type.starts_with("pointer"))
            {
                json += ",\"pointerId\":" + std::to_string(e.PointerId());
                json += ",\"pointerType\":";
                AppendJsonEscaped(json, winrt::to_string(e.PointerType()));
                json += ",\"isPrimary\":";
                json += e.IsPrimary() ? "true" : "false";
                json += ",\"clientX\":"; AppendJsonDouble(json, e.ClientX());
                json += ",\"clientY\":"; AppendJsonDouble(json, e.ClientY());
                json += ",\"offsetX\":"; AppendJsonDouble(json, e.OffsetX());
                json += ",\"offsetY\":"; AppendJsonDouble(json, e.OffsetY());
                json += ",\"button\":" + std::to_string(e.Button());
                json += ",\"buttons\":" + std::to_string(e.Buttons());
                json += ",\"pressure\":"; AppendJsonDouble(json, e.Pressure());
            }
            else if (type == "input" || type == "change")
            {
                if (auto inp = target ? target.try_as<nsm::Input>() : nullptr)
                {
                    json += ",\"value\":";
                    AppendJsonEscaped(json, winrt::to_string(inp.Value()));
                    json += ",\"checked\":";
                    json += inp.Checked() ? "true" : "false";
                }
                else if (auto ta = target ? target.try_as<nsm::TextArea>() : nullptr)
                {
                    json += ",\"value\":";
                    AppendJsonEscaped(json, winrt::to_string(ta.Value()));
                }
                const auto data = e.Data();
                if (!data.empty())
                {
                    json += ",\"data\":";
                    AppendJsonEscaped(json, winrt::to_string(data));
                }
                const auto inputType = e.InputType();
                if (!inputType.empty())
                {
                    json += ",\"inputType\":";
                    AppendJsonEscaped(json, winrt::to_string(inputType));
                }
            }
            else if (type == "scroll" || type == "scrollend")
            {
                const double sx = target ? mason_scroll::Offset(target, false) : 0.0;
                const double sy = target ? mason_scroll::Offset(target, true) : 0.0;
                json += ",\"scrollLeft\":"; AppendJsonDouble(json, sx);
                json += ",\"scrollTop\":"; AppendJsonDouble(json, sy);
            }
            else if (type == "keydown" || type == "keyup")
            {
                json += ",\"key\":"; AppendJsonEscaped(json, winrt::to_string(e.Key()));
                json += ",\"code\":"; AppendJsonEscaped(json, winrt::to_string(e.Code()));
                json += ",\"repeat\":"; json += e.Repeat() ? "true" : "false";
                json += ",\"ctrlKey\":"; json += e.CtrlKey() ? "true" : "false";
                json += ",\"shiftKey\":"; json += e.ShiftKey() ? "true" : "false";
                json += ",\"altKey\":"; json += e.AltKey() ? "true" : "false";
                json += ",\"metaKey\":"; json += e.MetaKey() ? "true" : "false";
            }
            json.push_back('}');
            return json;
        }
    }

    void State::SetCallback(EventCallback cb, void* userCtx) noexcept
    {
        std::lock_guard<std::mutex> lock(callbackMutex);
        if (destroyed) return;
        eventCallback = cb;
        eventUserCtx = userCtx;
    }

    bool State::HasEventCallback() const noexcept
    {
        std::lock_guard<std::mutex> lock(callbackMutex);
        return !destroyed && eventCallback != nullptr;
    }

    void State::EmitEvent(uint32_t nodeId, const char* eventType, const char* payloadJson) const noexcept
    {
        if (!eventType) return;
        EventCallback cb = nullptr;
        void* userCtx = nullptr;
        {
            std::lock_guard<std::mutex> lock(callbackMutex);
            if (destroyed || !eventCallback) return;
            cb = eventCallback;
            userCtx = eventUserCtx;
        }
        try
        {
            cb(userCtx, nodeId, eventType, payloadJson ? payloadJson : "{}");
        }
        catch (...)
        {
        }
    }

    void State::UnhookEvents(NodeEntry& entry)
    {
        if (entry.contentUI)
        {
            for (auto const& [type, listenerId] : entry.listeners)
            {
                mason_events::Remove(entry.contentUI, type, listenerId);
            }
        }
        entry.listeners.clear();
        if (entry.sizeChangedHooked)
        {
            if (auto fe = entry.outerUI ? entry.outerUI.try_as<mux::FrameworkElement>() : nullptr)
            {
                fe.SizeChanged(entry.sizeChangedToken);
            }
            entry.sizeChangedHooked = false;
        }
        entry.eventMask = 0;
    }

    void State::AddMasonEvent(NodeEntry& entry, winrt::hstring const& type)
    {
        if (!entry.contentUI) return;
        const uint32_t nodeId = entry.id;
        std::weak_ptr<State> weakState = weak_from_this();
        auto weakTarget = winrt::make_weak(entry.contentUI);
        nsm::EventListener listener = [weakState, weakTarget, nodeId](nsm::Event const& e)
        {
            auto state = weakState.lock();
            if (!state || !e || !state->HasEventCallback()) return;
            auto target = weakTarget.get();
            const std::string typeUtf8 = winrt::to_string(e.Type());
            const std::string json = SerializeEventJson(target, e);
            state->EmitEvent(nodeId, typeUtf8.c_str(), json.c_str());
        };
        const int64_t listenerId = mason_events::Add(entry.contentUI, type, listener);
        if (listenerId != 0) entry.listeners.emplace_back(type, listenerId);
    }

    void State::RemoveMasonEventType(NodeEntry& entry, std::wstring_view type)
    {
        if (!entry.contentUI) return;
        std::erase_if(entry.listeners, [&](auto const& pair)
        {
            if (std::wstring_view(pair.first) != type) return false;
            mason_events::Remove(entry.contentUI, pair.first, pair.second);
            return true;
        });
    }

    void State::HookLayoutEvent(NodeEntry& entry)
    {
        auto fe = entry.outerUI ? entry.outerUI.try_as<mux::FrameworkElement>() : nullptr;
        if (!fe) return;
        const uint32_t nodeId = entry.id;
        std::weak_ptr<State> weakState = weak_from_this();
        auto weakNode = winrt::make_weak(entry.node);
        entry.sizeChangedToken = fe.SizeChanged([weakState, weakNode, nodeId](auto&&, mux::SizeChangedEventArgs const& args)
        {
            auto state = weakState.lock();
            if (!state || !state->HasEventCallback()) return;
            float x = 0.0f, y = 0.0f;
            const auto sz = args.NewSize();
            if (auto node = weakNode.get())
            {
                auto* impl = winrt::get_self<native::Node>(node);
                x = impl->ArrangeX;
                y = impl->ArrangeY;
            }
            std::string json;
            json.reserve(96);
            json += "{\"type\":\"layout\",\"x\":"; AppendJsonDouble(json, x);
            json += ",\"y\":"; AppendJsonDouble(json, y);
            json += ",\"width\":"; AppendJsonDouble(json, sz.Width);
            json += ",\"height\":"; AppendJsonDouble(json, sz.Height);
            json.push_back('}');
            state->EmitEvent(nodeId, "layout", json.c_str());
        });
        entry.sizeChangedHooked = true;
    }

    void State::SetEventMask(NodeEntry& entry, uint32_t newMask)
    {
        if (entry.eventMask == newMask) return;
        const uint32_t oldMask = entry.eventMask;
        const uint32_t added = newMask & ~oldMask;
        const uint32_t removed = oldMask & ~newMask;

        for (auto const& group : kEventMaskGroups)
        {
            if (removed & group.bit)
            {
                for (const wchar_t* name : group.names)
                {
                    if (name) RemoveMasonEventType(entry, name);
                }
            }
            if (added & group.bit)
            {
                for (const wchar_t* name : group.names)
                {
                    if (name) AddMasonEvent(entry, name);
                }
            }
        }

        if ((removed & kEvtLayout) && entry.sizeChangedHooked)
        {
            if (auto fe = entry.outerUI ? entry.outerUI.try_as<mux::FrameworkElement>() : nullptr)
            {
                fe.SizeChanged(entry.sizeChangedToken);
            }
            entry.sizeChangedHooked = false;
        }
        if ((added & kEvtLayout) && !entry.sizeChangedHooked)
        {
            HookLayoutEvent(entry);
        }

        entry.eventMask = newMask;
    }
}
