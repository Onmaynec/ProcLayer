// SPDX-License-Identifier: GPL-3.0-only
// Synthetic SDK host only; never injects the probe into Task Manager.
#include <windows.h>
#include <cstdarg>
#include <cstdio>
#include <cwchar>

static bool g_versionLogged = false;
static bool g_unloaded = false;
static void Wh_Log(PCWSTR format, ...) {
    if (std::wcscmp(format, L"ProcLayer probe: Taskmgr version %u.%u.%u.%u; PID=%lu; read-only") == 0) {
        va_list args;
        va_start(args, format);
        // HIWORD/LOWORD values are promoted to int in variadic calls.
        const auto major = va_arg(args, int);
        const auto minor = va_arg(args, int);
        const auto build = va_arg(args, int);
        const auto revision = va_arg(args, int);
        const auto pid = va_arg(args, DWORD);
        va_end(args);
        g_versionLogged = major == 10 && minor == 2 && build == 12345 &&
                          revision == 67 && pid == GetCurrentProcessId();
    }
    if (std::wcscmp(format, L"ProcLayer probe unloaded; no UI state or hooks to restore") == 0)
        g_unloaded = true;
}
#include "../windhawk/proclayer-foundation.wh.cpp"

int main() {
    if (!Wh_ModInit() || !g_versionLogged) {
        std::fprintf(stderr, "Foundation probe failed to read the synthetic host version\n");
        return 1;
    }
    Wh_ModAfterInit();
    Wh_ModUninit();
    if (!g_unloaded) {
        std::fprintf(stderr, "Foundation probe did not emit uninit diagnostic\n");
        return 1;
    }
    return 0;
}
