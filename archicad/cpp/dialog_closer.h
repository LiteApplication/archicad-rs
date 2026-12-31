// Archicad opens a modal warning when it finds no room for an automatic zone, and the DevKit has
// no way to turn that off. This closes it while the call runs, so that the call just fails.
#pragma once
#include "cpp/common.h"

#include <algorithm>

namespace arc {
#if defined(WINDOWS)
// Watches for a modal dialog that appears while it is alive. Main thread only, not nested.
class DialogCloser {
public:
    DialogCloser() {
        EnumThreadWindows(GetCurrentThreadId(), remember, reinterpret_cast<LPARAM>(this));
        current = this;
        // A modal dialog runs its own message loop, which still delivers this timer.
        timer = SetTimer(nullptr, 0, 100, tick);
        if (timer == 0) {
            current = nullptr;
            throw std::runtime_error("cannot watch for Archicad's warning dialog");
        }
    }
    ~DialogCloser() {
        KillTimer(nullptr, timer);
        current = nullptr;
    }
    DialogCloser(const DialogCloser &) = delete;
    DialogCloser &operator=(const DialogCloser &) = delete;

    bool closed() const { return acted; }
    // The title and texts of the last dialog that was closed.
    const std::wstring &text() const { return said; }

private:
    static inline DialogCloser *current = nullptr;

    std::vector<HWND> before;
    std::wstring said;
    HWND dialog = nullptr;
    int seen = 0;
    bool acted = false;
    UINT_PTR timer = 0;

    static BOOL CALLBACK remember(HWND window, LPARAM self) {
        if (IsWindowVisible(window))
            reinterpret_cast<DialogCloser *>(self)->before.push_back(window);
        return TRUE;
    }

    // A new window whose owner is disabled is a modal dialog.
    static BOOL CALLBACK find(HWND window, LPARAM found) {
        const std::vector<HWND> &old = current->before;
        const HWND owner = GetWindow(window, GW_OWNER);
        if (IsWindowVisible(window) && IsWindowEnabled(window) && owner != nullptr && !IsWindowEnabled(owner) &&
            std::find(old.begin(), old.end(), window) == old.end()) {
            *reinterpret_cast<HWND *>(found) = window;
            return FALSE;
        }
        return TRUE;
    }

    static void append(HWND window, std::wstring &to) {
        WCHAR part[512] = {};
        if (GetWindowTextW(window, part, 512) > 0) {
            if (!to.empty())
                to += L" | ";
            to += part;
        }
    }

    static BOOL CALLBACK texts(HWND child, LPARAM to) {
        if (IsWindowVisible(child))
            append(child, *reinterpret_cast<std::wstring *>(to));
        return TRUE;
    }

    static BOOL CALLBACK pushButtons(HWND child, LPARAM found) {
        WCHAR name[16] = {};
        GetClassNameW(child, name, 16);
        const LONG kind = GetWindowLongW(child, GWL_STYLE) & BS_TYPEMASK;
        if (lstrcmpiW(name, L"Button") == 0 && IsWindowVisible(child) && IsWindowEnabled(child) &&
            (kind == BS_PUSHBUTTON || kind == BS_DEFPUSHBUTTON || kind == BS_OWNERDRAW))
            reinterpret_cast<std::vector<HWND> *>(found)->push_back(child);
        return TRUE;
    }

    static void CALLBACK tick(HWND, UINT, UINT_PTR, DWORD) {
        if (current == nullptr)
            return;
        HWND window = nullptr;
        EnumThreadWindows(GetCurrentThreadId(), find, reinterpret_cast<LPARAM>(&window));
        if (window != current->dialog) {
            current->dialog = window;
            current->seen = 0;
        }
        if (window == nullptr)
            return;
        // Leaves a window that only flashes by alone.
        const int turn = ++current->seen - 3;
        if (turn < 0)
            return;
        current->acted = true;
        current->said.clear();
        append(window, current->said);
        EnumChildWindows(window, texts, reinterpret_cast<LPARAM>(&current->said));
        // One way after the other, until the dialog is gone.
        std::vector<HWND> buttons;
        switch (turn % 3) {
        case 0:
            EnumChildWindows(window, pushButtons, reinterpret_cast<LPARAM>(&buttons));
            if (buttons.size() == 1) {
                PostMessageW(buttons.front(), BM_CLICK, 0, 0);
                break;
            }
            [[fallthrough]];
        case 1: {
            const HWND focus = GetFocus();
            const HWND target = focus != nullptr && IsChild(window, focus) ? focus : window;
            PostMessageW(target, WM_KEYDOWN, VK_RETURN, 0x001C0001);
            PostMessageW(target, WM_KEYUP, VK_RETURN, 0xC01C0001);
            break;
        }
        default:
            PostMessageW(window, WM_CLOSE, 0, 0);
        }
    }
};
#else
// Only Windows: elsewhere the user closes the warning.
class DialogCloser {
public:
    bool closed() const { return false; }
};
#endif
} // namespace arc
