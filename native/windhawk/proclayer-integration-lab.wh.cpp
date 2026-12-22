// SPDX-License-Identifier: GPL-3.0-only
// ==WindhawkMod==
// @id              proclayer-integration-lab
// @name            ProcLayer Integration Lab
// @description     Opt-in diagnostics menu with read-only ProcLayer Core status (Ctrl+Shift+F12).
// @version         0.2.0-alpha.2
// @author          ProcLayer contributors
// @github          https://github.com/Onmaynec/ProcLayer
// @include         taskmgr.exe
// @architecture    x86-64
// @compilerOptions -lversion -luser32 -ladvapi32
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
#include <sddl.h>
#include <string_view>
#include <atomic>
#include <string>
#include <vector>

static std::wstring g_version;
static std::wstring g_class;
static std::atomic<bool> g_enabled{false};
static std::atomic<bool> g_settingsChanged{false};
static bool g_hookReady = false;

// Missing, invalid or inaccessible values are safe mode. This is a local
// operator-controlled recovery switch, not an authorization boundary.
static bool LabAllowed() {
    DWORD value = 0, size = sizeof(value);
    return RegGetValueW(HKEY_CURRENT_USER, L"Software\\ProcLayer\\Lab",
        L"EnableProcessAlpha2", RRF_RT_REG_DWORD | RRF_SUBKEY_WOW6464KEY,
        nullptr, &value, &size) == ERROR_SUCCESS && size == sizeof(value) && value == 1;
}

static thread_local bool g_inMenu = false;
using DispatchFn = decltype(&DispatchMessageW);
static DispatchFn g_dispatch = nullptr;


// Read-only v1 IPC. Kept inline so Windhawk's local editor needs only one file.
enum class AgentState : unsigned { Unknown, Offline, Online, Incompatible, Error };
static std::atomic<AgentState> g_agent{AgentState::Unknown};
static HANDLE g_stop = nullptr;
static HANDLE g_refresh = nullptr;
static HANDLE g_worker = nullptr;

struct AutoHandle {
    HANDLE h = nullptr;
    explicit AutoHandle(HANDLE value = nullptr) : h(value) {}
    ~AutoHandle() { if (h && h != INVALID_HANDLE_VALUE) CloseHandle(h); }
    AutoHandle(const AutoHandle&) = delete;
    AutoHandle& operator=(const AutoHandle&) = delete;
    explicit operator bool() const { return h && h != INVALID_HANDLE_VALUE; }
};

static std::wstring Endpoint(DWORD session, const std::wstring& sid) {
    return L"\\\\.\\pipe\\ProcLayer.v1." + std::to_wstring(session) + L"." + sid;
}

static std::wstring CurrentSid() {
    HANDLE raw = nullptr;
    if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw)) return {};
    AutoHandle token(raw);
    DWORD size = 0;
    GetTokenInformation(token.h, TokenUser, nullptr, 0, &size);
    if (size < sizeof(TOKEN_USER) || size > 65536) return {};
    std::vector<ULONG_PTR> bytes((size + sizeof(ULONG_PTR) - 1) / sizeof(ULONG_PTR));
    if (!GetTokenInformation(token.h, TokenUser, bytes.data(), size, &size)) return {};
    auto* user = reinterpret_cast<TOKEN_USER*>(bytes.data());
    LPWSTR sid = nullptr;
    if (!ConvertSidToStringSidW(user->User.Sid, &sid)) return {};
    struct LocalGuard { LPWSTR p; ~LocalGuard() { LocalFree(p); } } guard{sid};
    return std::wstring(sid);
}

// v1 intentionally accepts only the canonical status response emitted by
// the current Rust serializer. Unknown layouts fail closed; never display
// arbitrary peer-supplied strings inside Task Manager.
static AgentState ParseStatus(const std::string& data) {
    constexpr std::string_view prefix = "{\"protocol\":1,\"ok\":true,\"version\":\"";
    constexpr std::string_view suffix = "\",\"message\":\"read-only agent\"}";
    std::string_view body(data);
    if (body.size() <= prefix.size() + suffix.size() ||
        body.substr(0, prefix.size()) != prefix ||
        body.substr(body.size() - suffix.size()) != suffix) return AgentState::Incompatible;
    auto version = body.substr(prefix.size(), body.size() - prefix.size() - suffix.size());
    if (version == "0.2.0-alpha.2") return AgentState::Online;
    return AgentState::Incompatible;
}

static DWORD Remaining(ULONGLONG deadline) {
    ULONGLONG now = GetTickCount64();
    return now >= deadline ? 0 : static_cast<DWORD>(deadline - now);
}

// A single absolute deadline covers the exchange, not each fragment.
// On timeout/stop, cancel AND drain pending I/O before stack buffers disappear.
static bool Transfer(HANDLE pipe, HANDLE stop, bool write, void* bytes, DWORD length,
                     ULONGLONG deadline) {
    auto* cursor = static_cast<BYTE*>(bytes);
    AutoHandle event(CreateEventW(nullptr, TRUE, FALSE, nullptr));
    if (!event) return false;
    while (length) {
        if (!Remaining(deadline) || WaitForSingleObject(stop, 0) != WAIT_TIMEOUT) return false;
        OVERLAPPED ov{};
        ov.hEvent = event.h;
        ResetEvent(event.h);
        DWORD done = 0;
        BOOL ok = write ? WriteFile(pipe, cursor, length, &done, &ov)
                        : ReadFile(pipe, cursor, length, &done, &ov);
        if (!ok) {
            if (GetLastError() != ERROR_IO_PENDING) return false;
            HANDLE waits[]{stop, event.h};
            if (WaitForMultipleObjects(2, waits, FALSE, Remaining(deadline)) != WAIT_OBJECT_0 + 1) {
                CancelIoEx(pipe, &ov);
                GetOverlappedResult(pipe, &ov, &done, TRUE);
                return false;
            }
            if (!GetOverlappedResult(pipe, &ov, &done, FALSE)) return false;
        }
        if (!done || done > length) return false;
        cursor += done;
        length -= done;
    }
    return true;
}

static AgentState QueryAgent(HANDLE stop) {
    DWORD session = 0;
    if (!ProcessIdToSessionId(GetCurrentProcessId(), &session)) return AgentState::Error;
    auto sid = CurrentSid();
    if (sid.empty()) return AgentState::Error;
    auto path = Endpoint(session, sid);
    // No WaitNamedPipe, no elevation, no server impersonation rights.
    AutoHandle pipe(CreateFileW(path.c_str(), GENERIC_READ | GENERIC_WRITE, 0, nullptr,
        OPEN_EXISTING, FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, nullptr));
    if (!pipe) {
        DWORD error = GetLastError();
        return error == ERROR_FILE_NOT_FOUND || error == ERROR_PIPE_BUSY
            ? AgentState::Offline : AgentState::Error;
    }
    ULONG serverSession = 0;
    if (!GetNamedPipeServerSessionId(pipe.h, &serverSession) || serverSession != session)
        return AgentState::Error;
    char request[] = "{\"protocol\":1,\"method\":\"status\"}";
    DWORD size = sizeof(request) - 1;
    const auto deadline = GetTickCount64() + 1500;
    if (!Transfer(pipe.h, stop, true, &size, sizeof(size), deadline) ||
        !Transfer(pipe.h, stop, true, request, size, deadline) ||
        !Transfer(pipe.h, stop, false, &size, sizeof(size), deadline)) return AgentState::Error;
    if (!size || size > 4096) return AgentState::Incompatible;
    std::string response(size, '\0');
    if (!Transfer(pipe.h, stop, false, response.data(), size, deadline)) return AgentState::Error;
    BYTE ack = 1;
    if (!Transfer(pipe.h, stop, true, &ack, 1, deadline)) return AgentState::Error;
    return ParseStatus(response);
}

static PCWSTR AgentLabel(AgentState state) {
    switch (state) {
        case AgentState::Online: return L"ProcLayer Core: connected (Process Alpha 2)";
        case AgentState::Offline: return L"ProcLayer Core: unavailable / busy";
        case AgentState::Incompatible: return L"ProcLayer Core: incompatible response";
        case AgentState::Error: return L"ProcLayer Core: transport error";
        default: return L"ProcLayer Core: not checked";
    }
}

static DWORD WINAPI AgentWorker(LPVOID) {
    HANDLE waits[]{g_stop, g_refresh};
    while (WaitForSingleObject(g_stop, 0) == WAIT_TIMEOUT) {
        if (!LabAllowed()) {
            g_enabled.store(false, std::memory_order_release);
            g_agent.store(AgentState::Unknown, std::memory_order_release);
            Wh_Log(L"ProcLayer: safe mode observed; restart required to enable");
            break;
        }
        AgentState state = AgentState::Error;
        try { state = QueryAgent(g_stop); } catch (...) {}
        if (WaitForSingleObject(g_stop, 0) != WAIT_TIMEOUT) break;
        auto previous = g_agent.exchange(state, std::memory_order_acq_rel);
        if (previous != state) Wh_Log(L"%s", AgentLabel(state));
        DWORD result = WaitForMultipleObjects(2, waits, FALSE, 5000);
        if (result != WAIT_TIMEOUT && result != WAIT_OBJECT_0 + 1) break;
    }
    return 0;
}

static void StopWorker() {
    if (g_stop) SetEvent(g_stop);
    if (g_worker) {
        // Joining is mandatory before module unload. Never terminate a worker
        // or release its code/buffers while overlapped I/O is outstanding.
        WaitForSingleObject(g_worker, INFINITE);
        CloseHandle(g_worker);
        g_worker = nullptr;
    }
    // Events live until final uninit so a concurrent menu cannot use a closed handle.
    g_agent.store(AgentState::Unknown, std::memory_order_release);
}

static bool StartWorker() {
    g_stop = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    g_refresh = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    if (!g_stop || !g_refresh || g_settingsChanged.load() || !LabAllowed()) return false;
    g_enabled.store(true, std::memory_order_release);
    g_worker = CreateThread(nullptr, 0, AgentWorker, nullptr, 0, nullptr);
    if (!g_worker || g_settingsChanged.load(std::memory_order_acquire)) {
        g_enabled.store(false, std::memory_order_release);
        if (g_stop) SetEvent(g_stop);
    }
    return g_worker != nullptr;
}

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
    if (!AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, AgentLabel(g_agent.load(std::memory_order_acquire))) ||
        !AppendMenuW(menu, MF_STRING, 3, L"ProcLayer: Refresh Core status") ||
        !AppendMenuW(menu, MF_SEPARATOR, 0, nullptr) ||
        !AppendMenuW(menu, MF_STRING, 1, L"ProcLayer: Log window diagnostics") ||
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
    // Modal menu dispatch may have changed focus, ownership or settings.
    // Revalidate the original root before ALL commands; cancellation does
    // not need a further registry lookup. Never enumerate desktop windows
    // from the host UI thread in response to the diagnostics command.
    if (!command || g_settingsChanged.load(std::memory_order_acquire) ||
        !g_enabled.load(std::memory_order_acquire) || !RootMatches(root) ||
        !LabAllowed()) return true;
    if (command == 3) {
        if (g_refresh) SetEvent(g_refresh);
    } else if (command == 1) {
        Wh_Log(L"ProcLayer: diagnostic command invoked; class=%s version=%s",
               g_class.c_str(), g_version.c_str());
    } else if (command == 2) {
        std::wstring message = L"ProcLayer 0.2.0-alpha.2\nTaskmgr " + g_version +
            L"\nExperimental Win32 menu. Read-only IPC; no process actions.";
        MessageBoxW(root, message.c_str(), L"ProcLayer Integration Lab", MB_OK | MB_ICONINFORMATION);
    }
    return true;
}

static LRESULT WINAPI DispatchHook(const MSG* msg) {
    if (!g_inMenu && !g_settingsChanged.load(std::memory_order_acquire) && g_enabled.load(std::memory_order_acquire) && msg &&
        msg->message == WM_KEYDOWN && msg->wParam == VK_F12 &&
        IsShortcut(*msg, Down(VK_CONTROL), Down(VK_SHIFT), Down(VK_MENU),
                   Down(VK_LWIN) || Down(VK_RWIN))) {
        HWND root = GetAncestor(msg->hwnd, GA_ROOT);
        if (RootMatches(root) && LabAllowed() && ShowMenu(root)) return 0;
    }
    return g_dispatch(msg);
}

BOOL Wh_ModInit() {
    g_version = HostVersion();
    g_class = ReadSetting(L"exactClass");
    const auto expected = ReadSetting(L"exactVersion");
    Wh_Log(L"ProcLayer Integration Lab: Taskmgr version=%s", g_version.c_str());
    if (!LabAllowed()) {
        Wh_Log(L"ProcLayer: safe mode (local opt-in absent); probe only");
        return TRUE;
    }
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
    g_hookReady = true;
    return TRUE;
}

void Wh_ModAfterInit() {
    if (g_hookReady && !StartWorker()) Wh_Log(L"ProcLayer: Core worker unavailable");
    EnumWindows(ProbeWindow, 0);
    Wh_Log(L"ProcLayer: %s", g_enabled.load() ? L"experimental menu enabled" : L"probe only");
}

void Wh_ModSettingsChanged() {
    g_settingsChanged.store(true, std::memory_order_release);
    // Immutable profile data for the lifetime of the loaded module.
    // Disable immediately; restart Taskmgr to apply a new profile.
    g_enabled.store(false, std::memory_order_release);
    if (g_stop) SetEvent(g_stop);
    Wh_Log(L"ProcLayer settings changed: restart Task Manager to apply");
}

void Wh_ModBeforeUninit() {
    g_enabled.store(false, std::memory_order_release);
    StopWorker();
}

void Wh_ModUninit() {
    StopWorker();
    if (g_stop) { CloseHandle(g_stop); g_stop = nullptr; }
    if (g_refresh) { CloseHandle(g_refresh); g_refresh = nullptr; }
    Wh_Log(L"ProcLayer Integration Lab unloaded");
}
