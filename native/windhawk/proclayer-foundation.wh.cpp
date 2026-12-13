// SPDX-License-Identifier: GPL-3.0-only
// ==WindhawkMod==
// @id              proclayer-foundation
// @name            ProcLayer Foundation (diagnostic preview)
// @description     Read-only Task Manager integration probe; no hooks or UI mutations.
// @version         0.1.0-alpha.1
// @author          ProcLayer contributors
// @github          https://github.com/Onmaynec/ProcLayer
// @include         taskmgr.exe
// @architecture    x86-64
// @compilerOptions -lversion
// ==/WindhawkMod==

#include <windows.h>
#include <winver.h>
#include <vector>

static BOOL CALLBACK ProbeWindow(HWND hwnd, LPARAM) {
    DWORD pid = 0;
    GetWindowThreadProcessId(hwnd, &pid);
    if (pid == GetCurrentProcessId()) {
        wchar_t cls[256]{};
        if (GetClassNameW(hwnd, cls, ARRAYSIZE(cls))) {
            Wh_Log(L"ProcLayer probe: Task Manager top-level class=%s", cls);
        }
    }
    return TRUE;
}

BOOL Wh_ModInit() {
    wchar_t path[MAX_PATH]{};
    DWORD n = GetModuleFileNameW(nullptr, path, ARRAYSIZE(path));
    if (!n || n >= ARRAYSIZE(path)) {
        Wh_Log(L"ProcLayer: cannot determine host executable");
        return FALSE;
    }
    DWORD ignored = 0;
    DWORD size = GetFileVersionInfoSizeW(path, &ignored);
    if (!size || size > 1024 * 1024) {
        Wh_Log(L"ProcLayer: host version unavailable; no integration enabled");
        return FALSE;
    }
    std::vector<BYTE> data(size);
    if (!GetFileVersionInfoW(path, 0, size, data.data())) return FALSE;
    VS_FIXEDFILEINFO* version = nullptr;
    UINT length = 0;
    if (!VerQueryValueW(data.data(), L"\\", reinterpret_cast<void**>(&version), &length) ||
        !version || length < sizeof(*version) || version->dwSignature != VS_FFI_SIGNATURE) {
        return FALSE;
    }
    Wh_Log(L"ProcLayer probe: Taskmgr version %u.%u.%u.%u; PID=%lu; read-only",
        HIWORD(version->dwFileVersionMS), LOWORD(version->dwFileVersionMS),
        HIWORD(version->dwFileVersionLS), LOWORD(version->dwFileVersionLS),
        GetCurrentProcessId());
    return TRUE;
}

void Wh_ModAfterInit() {
    EnumWindows(ProbeWindow, 0);
}

void Wh_ModUninit() {
    Wh_Log(L"ProcLayer probe unloaded; no UI state or hooks to restore");
}
