#pragma once
#include <algorithm>
#include <functional>
#include <memory>
#include <string>
#include <string_view>
#include <windows.h>
#include <winrt/Windows.System.h>
#include "Event.h"
#include "Events.h"
#include "Focus.h"

namespace mason_form
{
    namespace mux = winrt::xaml;
    namespace muxc = winrt::xaml::Controls;
    using EventPtr = winrt::com_ptr<winrt::NativeScript::Mason::implementation::Event>;

    inline bool Down(int vk) { return (GetKeyState(vk) & 0x8000) != 0; }

    inline winrt::hstring KeyName(int32_t vk, uint32_t scanCode)
    {
        switch (vk)
        {
        case VK_RETURN: return L"Enter";
        case VK_ESCAPE: return L"Escape";
        case VK_TAB: return L"Tab";
        case VK_BACK: return L"Backspace";
        case VK_DELETE: return L"Delete";
        case VK_INSERT: return L"Insert";
        case VK_LEFT: return L"ArrowLeft";
        case VK_RIGHT: return L"ArrowRight";
        case VK_UP: return L"ArrowUp";
        case VK_DOWN: return L"ArrowDown";
        case VK_HOME: return L"Home";
        case VK_END: return L"End";
        case VK_PRIOR: return L"PageUp";
        case VK_NEXT: return L"PageDown";
        case VK_SHIFT: case VK_LSHIFT: case VK_RSHIFT: return L"Shift";
        case VK_CONTROL: case VK_LCONTROL: case VK_RCONTROL: return L"Control";
        case VK_MENU: case VK_LMENU: case VK_RMENU: return L"Alt";
        case VK_LWIN: case VK_RWIN: return L"Meta";
        case VK_CAPITAL: return L"CapsLock";
        case VK_NUMLOCK: return L"NumLock";
        case VK_SCROLL: return L"ScrollLock";
        case VK_PAUSE: return L"Pause";
        case VK_SNAPSHOT: return L"PrintScreen";
        case VK_APPS: return L"ContextMenu";
        default: break;
        }
        if (vk >= VK_F1 && vk <= VK_F24) return L"F" + winrt::to_hstring(vk - VK_F1 + 1);
        BYTE state[256]{};
        if (!GetKeyboardState(state)) return L"Unidentified";
        if (!(state[VK_MENU] & 0x80)) state[VK_CONTROL] = state[VK_LCONTROL] = state[VK_RCONTROL] = 0;
        wchar_t text[8]{};
        const int n = ToUnicodeEx(static_cast<UINT>(vk), scanCode, state, text, 8, 0x4, GetKeyboardLayout(0));
        if (n < 0) return L"Dead";
        return n > 0 ? winrt::hstring(text, static_cast<uint32_t>(n)) : winrt::hstring(L"Unidentified");
    }

    inline void FillKey(winrt::NativeScript::Mason::implementation::Event& e, mux::Input::KeyRoutedEventArgs const& args)
    {
        const auto status = args.KeyStatus();
        e.key = KeyName(static_cast<int32_t>(args.Key()), status.ScanCode);
        // Tab comes without its scan code.
        const uint32_t scan = status.ScanCode ? status.ScanCode : MapVirtualKeyW(static_cast<UINT>(args.Key()), MAPVK_VK_TO_VSC);
        e.code = winrt::to_hstring(mason_key_code_name(scan & 0xFF, status.IsExtendedKey));
        e.repeat = status.WasKeyDown;
        e.ctrlKey = Down(VK_CONTROL);
        e.shiftKey = Down(VK_SHIFT);
        e.altKey = Down(VK_MENU);
        e.metaKey = Down(VK_LWIN) || Down(VK_RWIN);
    }

    // XAML's text boxes break lines with \r, the DOM with \n.
    inline winrt::hstring WithBreaks(std::wstring_view text, bool dom)
    {
        std::wstring out;
        out.reserve(text.size());
        for (size_t i = 0; i < text.size(); ++i)
        {
            const bool cr = text[i] == L'\r';
            if (cr && i + 1 < text.size() && text[i + 1] == L'\n') ++i;
            out += cr || text[i] == L'\n' ? (dom ? L'\n' : L'\r') : text[i];
        }
        return winrt::hstring(out);
    }

    inline void DescribeEdit(std::wstring_view before, std::wstring_view after, winrt::hstring& data, winrt::hstring& inputType)
    {
        size_t start = 0;
        while (start < before.size() && start < after.size() && before[start] == after[start]) ++start;
        size_t end = 0;
        while (end < before.size() - start && end < after.size() - start && before[before.size() - 1 - end] == after[after.size() - 1 - end]) ++end;
        const auto inserted = after.substr(start, after.size() - start - end);
        data = WithBreaks(inserted, true);
        if (inserted.empty() && before.size() > after.size()) inputType = L"deleteContentBackward";
        else if (data == L"\n")
        {
            inputType = L"insertLineBreak";
            data = {};
        }
        else inputType = L"insertText";
    }

    inline bool PointerOver(mux::UIElement const& element)
    {
        try
        {
            auto root = element.XamlRoot();
#ifndef NS_XAML_UWP
            auto env = root ? root.ContentIslandEnvironment() : nullptr;
            HWND hwnd = env ? winrt::Microsoft::UI::GetWindowFromWindowId(env.AppWindowId()) : nullptr;
#else
            // UWP (Xbox): no HWND or cursor position; hover is driven by pointer events instead.
            HWND hwnd = nullptr;
#endif
            POINT p{};
            if (!hwnd || !GetCursorPos(&p) || !ScreenToClient(hwnd, &p)) return false;
            const float scale = static_cast<float>(root.RasterizationScale());
            auto fe = element.as<mux::FrameworkElement>();
            auto box = element.TransformToVisual(nullptr).TransformBounds({ 0.0f, 0.0f, static_cast<float>(fe.ActualWidth()), static_cast<float>(fe.ActualHeight()) });
            const float x = p.x / scale, y = p.y / scale;
            return x >= box.X && x <= box.X + box.Width && y >= box.Y && y <= box.Y + box.Height;
        }
        catch (...)
        {
            return false;
        }
    }

    struct Events : std::enable_shared_from_this<Events>
    {
        std::function<winrt::hstring()> value;
        // Puts an edit to a read-only control back; false when it takes edits.
        std::function<bool()> refuse;
        // Holds a number field to its limits while a key or the wheel steps it.
        std::function<void()> limitStep;
        winrt::weak_ref<mux::FrameworkElement> control;
        bool applying{ false };
        winrt::hstring reported;
        winrt::hstring committed;
        winrt::hstring pendingData;
        winrt::hstring pendingType;
        bool pendingComposing{ false };
        bool composing{ false };
        winrt::hstring hint;
        uint64_t revealUntil{ 0 };

        void AllowReveal() { revealUntil = GetTickCount64() + 500; }

        winrt::hstring Current() const { return value ? value() : winrt::hstring{}; }

        bool Dispatch(EventPtr const& e, bool bubbles)
        {
            auto hosted = control.get();
            auto target = hosted ? hosted.Parent() : nullptr;
            return target ? mason_events::DispatchEvent(target, e, bubbles) : true;
        }

        void Commit()
        {
            if (applying) return;
            const winrt::hstring current = Current();
            if (current == committed) return;
            committed = current;
            Dispatch(winrt::make_self<winrt::NativeScript::Mason::implementation::Event>(L"change", false), true);
        }

        void Edited(winrt::hstring const& fallbackType)
        {
            if (applying) return;
            const winrt::hstring current = Current();
            if (current == reported || (refuse && refuse())) return;
            reported = current;
            auto e = winrt::make_self<winrt::NativeScript::Mason::implementation::Event>(L"input", false);
            e->data = pendingData;
            e->inputType = pendingType.empty() ? fallbackType : pendingType;
            e->isComposing = pendingComposing;
            pendingData = {};
            pendingType = {};
            pendingComposing = false;
            Dispatch(e, true);
        }

        void Settled()
        {
            reported = committed = Current();
        }

        void Wire(mux::FrameworkElement const& hosted, bool multiline = false)
        {
            control = winrt::make_weak(hosted);
            std::weak_ptr<Events> weak = weak_from_this();
            hosted.BringIntoViewRequested([weak](auto&&, mux::BringIntoViewRequestedEventArgs const& args)
            {
                auto self = weak.lock();
                if (self && GetTickCount64() > self->revealUntil) args.Handled(true);
            });
            hosted.GettingFocus([weak](mux::UIElement const& sender, mux::Input::GettingFocusEventArgs const& args)
            {
                auto self = weak.lock();
                if (!self) return;
                auto old = args.OldFocusedElement();
                if (!mason_focus::IsAsked() && old && !mux::Media::VisualTreeHelper::GetParent(old) && args.Direction() == mux::Input::FocusNavigationDirection::None && !PointerOver(sender))
                {
                    args.TryCancel();
                    return;
                }
                if (args.FocusState() == mux::FocusState::Keyboard) self->AllowReveal();
            });
            hosted.AddHandler(mux::UIElement::PointerPressedEvent(), winrt::box_value(mux::Input::PointerEventHandler([weak](auto&&, auto&&)
            {
                if (auto self = weak.lock()) self->AllowReveal();
            })), true);
            hosted.PreviewKeyDown([weak, multiline](auto&&, mux::Input::KeyRoutedEventArgs const& args)
            {
                auto self = weak.lock();
                if (!self) return;
                self->AllowReveal();
                auto e = winrt::make_self<winrt::NativeScript::Mason::implementation::Event>(L"keydown", true);
                FillKey(*e, args);
                e->isComposing = self->composing;
                if (!self->Dispatch(e, true))
                {
                    args.Handled(true);
                    return;
                }
                using winrt::Windows::System::VirtualKey;
                const auto key = args.Key();
                if (self->limitStep && (key == VirtualKey::Up || key == VirtualKey::Down || key == VirtualKey::PageUp || key == VirtualKey::PageDown)) self->limitStep();
                self->hint = {};
                if (e->ctrlKey && !e->altKey)
                {
                    switch (key)
                    {
                    case VirtualKey::Z: self->hint = e->shiftKey ? L"historyRedo" : L"historyUndo"; break;
                    case VirtualKey::Y: self->hint = L"historyRedo"; break;
                    case VirtualKey::X: self->hint = L"deleteByCut"; break;
                    default: break;
                    }
                }
                if (!multiline && key == VirtualKey::Enter) self->Commit();
            });
            hosted.PreviewKeyUp([weak](auto&&, mux::Input::KeyRoutedEventArgs const& args)
            {
                auto self = weak.lock();
                if (!self) return;
                auto e = winrt::make_self<winrt::NativeScript::Mason::implementation::Event>(L"keyup", true);
                FillKey(*e, args);
                e->repeat = false;
                e->isComposing = self->composing;
                if (!self->Dispatch(e, true)) args.Handled(true);
            });
            hosted.LostFocus([weak](auto&&, auto&&)
            {
                if (auto self = weak.lock()) self->Commit();
            });
            mason_focus::Watch(hosted);

            auto edited = [weak](winrt::hstring const& type) { if (auto self = weak.lock()) self->Edited(type); };
            auto editedAndCommitted = [weak](winrt::hstring const& type)
            {
                auto self = weak.lock();
                if (!self) return;
                self->Edited(type);
                self->Commit();
            };
            if (auto tb = hosted.try_as<muxc::TextBox>())
            {
                tb.BeforeTextChanging([weak](muxc::TextBox const& box, muxc::TextBoxBeforeTextChangingEventArgs const& args)
                {
                    auto self = weak.lock();
                    if (!self || self->applying) return;
                    self->AllowReveal();
                    auto e = winrt::make_self<winrt::NativeScript::Mason::implementation::Event>(L"beforeinput", true);
                    DescribeEdit(box.Text(), args.NewText(), e->data, e->inputType);
                    if (self->hint == L"insertFromPaste" && e->inputType == L"insertLineBreak") e->data = L"\n";
                    if (self->composing)
                    {
                        e->inputType = e->data.empty() ? L"deleteCompositionText" : L"insertCompositionText";
                        e->isComposing = true;
                    }
                    else if (!self->hint.empty())
                    {
                        e->inputType = self->hint;
                        if (self->hint != L"insertFromPaste") e->data = {};
                    }
                    self->hint = {};
                    self->pendingData = e->data;
                    self->pendingType = e->inputType;
                    self->pendingComposing = e->isComposing;
                    if (!self->Dispatch(e, true)) args.Cancel(true);
                });
                tb.TextChanged([edited](auto&&, auto&&) { edited(L"insertText"); });
                tb.Paste([weak](auto&&, auto&&)
                {
                    if (auto self = weak.lock()) self->hint = L"insertFromPaste";
                });
                auto composition = [weak](wchar_t const* type, muxc::TextBox const& box, int32_t start, int32_t length)
                {
                    auto self = weak.lock();
                    if (!self) return;
                    auto e = winrt::make_self<winrt::NativeScript::Mason::implementation::Event>(type, false);
                    const std::wstring_view text{ box.Text() };
                    if (start >= 0 && static_cast<size_t>(start) <= text.size())
                    {
                        e->data = winrt::hstring(text.substr(start, (std::min)(static_cast<size_t>((std::max)(length, 0)), text.size() - start)));
                    }
                    e->isComposing = self->composing;
                    self->Dispatch(e, true);
                };
                tb.TextCompositionStarted([weak, composition](muxc::TextBox const& box, muxc::TextCompositionStartedEventArgs const& args)
                {
                    if (auto self = weak.lock())
                    {
                        self->composing = true;
                        self->AllowReveal();
                    }
                    composition(L"compositionstart", box, args.StartIndex(), 0);
                });
                tb.TextCompositionChanged([weak, composition](muxc::TextBox const& box, muxc::TextCompositionChangedEventArgs const& args)
                {
                    if (auto self = weak.lock()) self->AllowReveal();
                    composition(L"compositionupdate", box, args.StartIndex(), args.Length());
                });
                tb.TextCompositionEnded([weak, composition](muxc::TextBox const& box, muxc::TextCompositionEndedEventArgs const& args)
                {
                    if (auto self = weak.lock()) self->composing = false;
                    composition(L"compositionend", box, args.StartIndex(), args.Length());
                });
            }
            else if (auto pb = hosted.try_as<muxc::PasswordBox>())
            {
                pb.PasswordChanged([weak](auto&&, auto&&)
                {
                    auto self = weak.lock();
                    if (!self || self->applying) return;
                    DescribeEdit(self->reported, self->Current(), self->pendingData, self->pendingType);
                    self->Edited(L"insertText");
                });
            }
#ifndef NS_XAML_UWP
            else if (auto nb = hosted.try_as<muxc::NumberBox>())
            {
                nb.ValueChanged([editedAndCommitted](auto&&, auto&&) { editedAndCommitted(L"insertReplacementText"); });
            }
#endif
            else if (auto toggle = hosted.try_as<muxc::Primitives::ToggleButton>())
            {
                auto toggled = [editedAndCommitted](auto&&, auto&&) { editedAndCommitted(L"insertReplacementText"); };
                toggle.Checked(toggled);
                toggle.Unchecked(toggled);
            }
            else if (auto slider = hosted.try_as<muxc::Slider>())
            {
                slider.ValueChanged([edited](auto&&, auto&&) { edited(L"insertReplacementText"); });
                slider.PointerCaptureLost([weak](auto&&, auto&&) { if (auto self = weak.lock()) self->Commit(); });
            }
            else if (auto menu = hosted.try_as<muxc::ComboBox>())
            {
                menu.SelectionChanged([editedAndCommitted](auto&&, auto&&) { editedAndCommitted(L"insertReplacementText"); });
            }
            else if (auto date = hosted.try_as<muxc::CalendarDatePicker>())
            {
                date.DateChanged([editedAndCommitted](auto&&, auto&&) { editedAndCommitted(L"insertReplacementText"); });
            }
            else if (auto time = hosted.try_as<muxc::TimePicker>())
            {
                time.SelectedTimeChanged([editedAndCommitted](auto&&, auto&&) { editedAndCommitted(L"insertReplacementText"); });
            }
        }
    };
}
