# Alpha.2 — Task Manager Integration Lab

Experimental, no Windows build certified. Alpha.1 diagnostic probe remains available; use one mod at a time.

## Approach

The new self-contained Windhawk mod optionally hooks the documented DispatchMessageW API inside taskmgr.exe only. It exposes a transient Win32 menu via Ctrl+Shift+F12; it does not inject a XAML button, add a permanent tab, modify any system menu, or connect to Rust IPC. The actual Task Manager message path may consume the shortcut before DispatchMessageW; that is a valid negative research result. We deliberately avoid private symbols and persistent window subclasses. See [Windhawk mod lifecycle](https://github.com/ramensoftware/windhawk/wiki/Creating-a-new-mod), [DispatchMessageW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-dispatchmessagew) and [TrackPopupMenuEx](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-trackpopupmenuex).

The hook is off by default. Exact host file version and a nonempty root window class must be supplied; dispatch additionally requires a visible foreground root owned by the current Taskmgr process and current UI thread. Settings changes immediately disable handling until restart. Unknown/mismatched versions are probe-only. This is a user-supplied experimental gate, not a compatibility certification.

Menu operations only log diagnostics or display a local About dialog. No callbacks are registered with the window, no child controls survive the menu, no process mutation, elevation or network. The native UI is modal only during a user-invoked command; dismiss the menu/dialog before disabling/reloading the mod. Concurrent unloading during a modal call has NOT been validated. Windhawk manages hook removal. Do not infer safe unload from stub tests.

## Manual acceptance (VM preferred)
1. Open Task Manager on Windows 11 x64. Run scripts/Get-TaskManagerProfile.ps1; record OS build, exactVersion, exactClass, Windhawk version.
2. Create a local Windhawk mod using native/windhawk/proclayer-integration-lab.wh.cpp. Compile, enable logs and restart Task Manager. Leave enableMenu false: confirm probe-only log, normal UI and no menu.
3. Set enableMenu true but a deliberately wrong version; restart. Verify no hook activated.
4. Set exactVersion and exactClass from discovery/logs, enableMenu true, restart Task Manager. Confirm enabled log; focus Processes or Details, press Ctrl+Shift+F12. Repeat with wrong modifiers, focus in another app and held F12; verify no unexpected menu. If shortcut never reaches DispatchMessageW, record negative result (do not mark compatible).
5. Select Log window diagnostics; confirm log. Open About, dismiss it. Open menu and Escape. Verify normal Task Manager shortcuts, refresh, closing and relaunch. Test different DPI/theme and multiple launches.
6. Dismiss any menu/dialog, disable mod, restart Task Manager. Verify shortcut no longer opens menu. Re-enable with wrong class and repeat. Record crashes/hangs and revert if any.
7. Retest alpha.1 CLI and IPC according to docs/testing.md.

## Automated checks

CMake builds the actual alpha.2 source using Windows SDK and a minimal stub for Windhawk functions. Tests profile matching and shortcut predicate. This does not compile with Windhawk's actual compiler/headers or execute hooks, menu rendering, or lifecycle.

## Remaining gates
- Real Windhawk compile, menu visibility and live unload tests.
- Validated Windows build profile and XAML research, then first permanent native control.
- Native-to-agent IPC and nonblocking UI update (alpha.3).
