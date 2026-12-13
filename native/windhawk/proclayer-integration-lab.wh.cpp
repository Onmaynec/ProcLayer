// SPDX-License-Identifier: GPL-3.0-only
// ==WindhawkMod==
// @id              proclayer-integration-lab
// @name            ProcLayer Integration Lab
// @description     Opt-in native diagnostic menu inside Task Manager (Ctrl+Shift+F12).
// @version         0.1.0-alpha.2
// @author          ProcLayer contributors
// @github          https://github.com/Onmaynec/ProcLayer
// @include         taskmgr.exe
// @architecture    x86-64
// @compilerOptions -lversion -luser32
// ==/WindhawkMod==

// ==WindhawkModSettings==
/*
- enableMenu: false
  $name: Enable experimental native menu
  $description: Requires exact host version and root window class. Restart Task Manager after changing settings.
- exactVersion: ""
  $name: Exact Taskmgr file version
  $description: Copy the four-part version from the diagnostic log.
- exactClass: ""
  $name: Exact root window class
  $description: Copy the visible Task Manager root class from the diagnostic log.
*/
// ==/WindhawkModSettings==

#include <windows.h>
#include <winver.h>
#include <atomic>
#include <string>
#include <vector>

static std::wstring g_version;
static std::wstring g_class;
static std::atomic<bool> g_enabled{false};
static thread_local bool g_inMenu = false;
using DispatchFn = decltype(&DispatchMessageW);
static DispatchFn g_dispatch = nullptr;

static bool ProfileMatches(bool optIn, const std::wstring& actual,
                           const std::wstring& expected, const std::wstring& cls) {
    return optIn && !actual.empty() && !expected.empty() &&
           !cls.empty() && cls.size() < 256 && actual == expected;
}

static std::wstring ReadSetting(PCWSTR name) {
    PCWSTR raw = Wh_GetStringSetting(name);
    if (!raw) return {};
    std::wstring value(raw);
    Wh_FreeStringSetting(raw);
    return value;
}

static std::wstring HostVersion() {
    wchar_t path[32768]{};
    DWORD n = GetModuleFileNameW(nullptr, path, ARRAYSIZE(path));
    if (!n || n >= ARRAYSIZE(path)) return {};
    DWORD ignored = 0;
    DWORD size = GetFileVersionInfoSizeW(path, &ignored);
    if (!size || size > 1024 * 1024) return {};
    std::vector<BYTE> data(size);
    if (!GetFileVersionInfoW(path, 0, size, data.data())) return {};
    VS_FIXEDFILEINFO* v = nullptr;
    UINT len = 0;
    if (!VerQueryValueW(data.data(), L"\\", reinterpret_cast<void**>(&v), &len) ||
        !v || len < sizeof(*v) || v->dwSignature != VS_FFI_SIGNATURE) return {};
    return std::to_wstring(HIWORD(v->dwFileVersionMS)) + L"." +
           std::to_wstring(LOWORD(v->dwFileVersionMS)) + L"." +
           std::to_wstring(HIWORD(v->dwFileVersionLS)) + L"." +
           std::to_wstring(LOWORD(v->dwFileVersionLS));
}

static bool RootMatches(HWND root) {
    if (!root || !IsWindowVisible(root)) return false;
    DWORD pid = 0;
    DWORD tid = GetWindowThreadProcessId(root, &pid);
    if (pid != GetCurrentProcessId() || tid != GetCurrentThreadId()) return false;
    if (GetForegroundWindow() != root) return false;
    wchar_t cls[256]{};
    return GetClassNameW(root, cls, ARRAYSIZE(cls)) > 0 && g_class == cls;
}

static BOOL CALLBACK ProbeWindow(HWND hwnd, LPARAM) {
    DWORD pid = 0;
    GetWindowThreadProcessId(hwnd, &pid);
    if (pid != GetCurrentProcessId() || !IsWindowVisible(hwnd)) return TRUE;
    wchar_t cls[256]{};
    if (GetClassNameW(hwnd, cls, ARRAYSIZE(cls)))
        Wh_Log(L"ProcLayer root: class=%s, hwnd=%p, version=%s", cls, hwnd, g_version.c_str());
    return TRUE;
}

static bool IsShortcut(const MSG& m, bool ctrl, bool shift, bool alt, bool win) {
    return m.hwnd && m.message == WM_KEYDOWN && m.wParam == VK_F12 &&
           !(static_cast<ULONG_PTR>(m.lParam) & (ULONG_PTR{1} << 30)) &&
           ctrl && shift && !alt && !win;
}

static bool Down(int key) { return (GetKeyState(key) & 0x8000) != 0; }

// Only temporary Win32 UI owned by the current UI thread. No persistent subclass,
// custom window procedure, timer, XAML object, or menu attached to Taskmgr.
static bool ShowMenu(HWND root) {
    HMENU menu = CreatePopupMenu();
    if (!menu) return false;
    if (!AppendMenuW(menu, MF_STRING, 1, L"ProcLayer: Log window diagnostics") ||
        !AppendMenuW(menu, MF_STRING, 2, L"ProcLayer: About Integration Lab")) {
        DestroyMenu(menu);
        return false;
    }
    POINT pt{};
    if (!GetCursorPos(&pt)) {
        DestroyMenu(menu);
        return false;
    }
    struct Guard {
        Guard() { g_inMenu = true; }
        ~Guard() { g_inMenu = false; }
    } guard;
    UINT command = static_cast<UINT>(TrackPopupMenuEx(
        menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
        pt.x, pt.y, root, nullptr));
    DestroyMenu(menu);
    if (!g_enabled.load(std::memory_order_acquire)) return true;
    if (command == 1) {
        EnumWindows(ProbeWindow, 0);
        Wh_Log(L"ProcLayer: diagnostic command invoked");
    } else if (command == 2 && RootMatches(root)) {
        std::wstring message = L"ProcLayer 0.1.0-alpha.2\nTaskmgr " + g_version +
            L"\nExperimental Win32 menu. No process actions or native IPC.";
        MessageBoxW(root, message.c_str(), L"ProcLayer Integration Lab", MB_OK | MB_ICONINFORMATION);
    }
    return true;
}

static LRESULT WINAPI DispatchHook(const MSG* msg) {
    if (!g_inMenu && g_enabled.load(std::memory_order_acquire) && msg &&
        msg->message == WM_KEYDOWN && msg->wParam == VK_F12 &&
        IsShortcut(*msg, Down(VK_CONTROL), Down(VK_SHIFT), Down(VK_MENU),
                   Down(VK_LWIN) || Down(VK_RWIN))) {
        HWND root = GetAncestor(msg->hwnd, GA_ROOT);
        if (RootMatches(root) && ShowMenu(root)) return 0;
    }
    return g_dispatch(msg);
}

BOOL Wh_ModInit() {
    g_version = HostVersion();
    g_class = ReadSetting(L"exactClass");
    const auto expected = ReadSetting(L"exactVersion");
    Wh_Log(L"ProcLayer Integration Lab: Taskmgr version=%s", g_version.c_str());
    if (!ProfileMatches(Wh_GetIntSetting(L"enableMenu") != 0, g_version, expected, g_class)) {
        Wh_Log(L"Probe only: opt-in/version/class gate not satisfied");
        return TRUE;
    }
    if (!Wh_SetFunctionHook(reinterpret_cast<void*>(DispatchMessageW),
                            reinterpret_cast<void*>(DispatchHook),
                            reinterpret_cast<void**>(&g_dispatch))) {
        Wh_Log(L"ProcLayer: DispatchMessageW hook failed; disabled");
        return FALSE;
    }
    g_enabled.store(true, std::memory_order_release);
    return TRUE;
}

void Wh_ModAfterInit() {
    EnumWindows(ProbeWindow, 0);
    Wh_Log(L"ProcLayer: %s", g_enabled.load() ? L"experimental menu enabled" : L"probe only");
}

void Wh_ModSettingsChanged() {
    // Immutable profile data for the lifetime of the loaded module.
    // Disable immediately; restart Taskmgr to apply a new profile.
    g_enabled.store(false, std::memory_order_release);
    Wh_Log(L"ProcLayer settings changed: restart Task Manager to apply");
}

void Wh_ModBeforeUninit() {
    g_enabled.store(false, std::memory_order_release);
}

void Wh_ModUninit() {
    Wh_Log(L"ProcLayer Integration Lab unloaded");
}
