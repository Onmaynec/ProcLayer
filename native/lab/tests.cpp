// SPDX-License-Identifier: GPL-3.0-only
// Compiles the exact mod source against the Windows SDK. Windhawk API is stubbed;
// this deliberately does not simulate hook installation, GUI or unload.
#include <windows.h>
#include <cstdio>
static void Wh_Log(PCWSTR, ...) {}
static PCWSTR Wh_GetStringSetting(PCWSTR) { return L""; }
static void Wh_FreeStringSetting(PCWSTR) {}
static int Wh_GetIntSetting(PCWSTR) { return 0; }
static BOOL Wh_SetFunctionHook(void*, void*, void**) { return FALSE; }
#include "../windhawk/proclayer-integration-lab.wh.cpp"
#define CHECK(x) do { if (!(x)) { std::fprintf(stderr, "Failed: %s\n", #x); return 1; } } while (0)
int main() {
    CHECK(!ProfileMatches(false, L"1.2.3.4", L"1.2.3.4", L"Class"));
    CHECK(!ProfileMatches(true, L"", L"", L"Class"));
    CHECK(!ProfileMatches(true, L"1.2.3.4", L"1.2.3.5", L"Class"));
    CHECK(!ProfileMatches(true, L"1.2.3.4", L"1.2.3.4", L""));
    CHECK(!ProfileMatches(true, L"1.2.3.4", L"1.2.3.4", std::wstring(256, L'a')));
    CHECK(ProfileMatches(true, L"1.2.3.4", L"1.2.3.4", L"Class"));
    MSG m{};
    m.hwnd = reinterpret_cast<HWND>(1);
    m.message = WM_KEYDOWN;
    m.wParam = VK_F12;
    CHECK(IsShortcut(m, true, true, false, false));
    CHECK(!IsShortcut(m, false, true, false, false));
    CHECK(!IsShortcut(m, true, false, false, false));
    CHECK(!IsShortcut(m, true, true, true, false));
    CHECK(!IsShortcut(m, true, true, false, true));
    m.lParam = 1L << 30;
    CHECK(!IsShortcut(m, true, true, false, false));
    m.lParam = 0;
    m.message = WM_KEYUP;
    CHECK(!IsShortcut(m, true, true, false, false));
    m.message = WM_KEYDOWN;
    m.hwnd = nullptr;
    CHECK(!IsShortcut(m, true, true, false, false));
    return 0;
}
