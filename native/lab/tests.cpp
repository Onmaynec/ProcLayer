// SPDX-License-Identifier: GPL-3.0-only
// Compiles the exact mod source against the Windows SDK. Windhawk API is stubbed;
// this deliberately does not simulate hook installation, GUI or unload.
#include <windows.h>
#include <cstdio>
#include <cwchar>
static void Wh_Log(PCWSTR, ...) {}
static PCWSTR Wh_GetStringSetting(PCWSTR) { return L""; }
static void Wh_FreeStringSetting(PCWSTR) {}
static int Wh_GetIntSetting(PCWSTR) { return 0; }
static BOOL Wh_SetFunctionHook(void*, void*, void**) { return FALSE; }
#include "../windhawk/proclayer-integration-lab.wh.cpp"
#define CHECK(x) do { if (!(x)) { std::fprintf(stderr, "Failed: %s\n", #x); return 1; } } while (0)
int main(int argc, char** argv) {
    if (argc == 3 && std::string_view(argv[1]) == "--gate") {
        auto expected = std::string_view(argv[2]);
        return LabAllowed() == (expected == "enabled") ? 0 : 1;
    }
    if (argc == 3 && std::string_view(argv[1]) == "--ipc") {
        AutoHandle stop(CreateEventW(nullptr, TRUE, FALSE, nullptr));
        CHECK(static_cast<bool>(stop));
        auto actual = QueryAgent(stop.h);
        auto expected = std::string_view(argv[2]);
        std::wprintf(L"%ls\n", AgentLabel(actual));
        if (expected == "online") return actual == AgentState::Online ? 0 : 1;
        if (expected == "offline") return actual == AgentState::Offline ? 0 : 1;
        return 2;
    }
    CHECK(Endpoint(12, L"S-1-5-21-123") == L"\\\\.\\pipe\\ProcLayer.v1.12.S-1-5-21-123");
    CHECK(ParseStatus("{\"protocol\":1,\"ok\":true,\"version\":\"0.2.0-alpha.1\",\"message\":\"read-only agent\"}") == AgentState::Online);
    CHECK(ParseStatus("{\"protocol\":1,\"ok\":true,\"version\":\"0.1.0-alpha.2\",\"message\":\"read-only agent\"}") == AgentState::Incompatible);
    CHECK(ParseStatus("{\"protocol\":2,\"ok\":true,\"version\":\"0.2.0-alpha.1\",\"message\":\"read-only agent\"}") == AgentState::Incompatible);
    CHECK(ParseStatus("{\"protocol\":1,\"ok\":false,\"version\":\"0.2.0-alpha.1\",\"message\":\"read-only agent\"}") == AgentState::Incompatible);
    CHECK(ParseStatus("") == AgentState::Incompatible);
    CHECK(ParseStatus(std::string(4096, 'x')) == AgentState::Incompatible);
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
