# Alpha.2 — Task Manager Integration Lab

Experimental, no Windows build certified. Alpha.1 diagnostic probe remains available; use one mod at a time.

## Approach

The new self-contained Windhawk mod optionally hooks the documented DispatchMessageW API inside taskmgr.exe only. It exposes a transient Win32 menu via Ctrl+Shift+F12; it does not inject a XAML button, add a permanent tab, modify any system menu, or attach persistent controls. The original alpha.2 lab did not use IPC; the current 0.2.0-alpha.2 successor displays worker-cached read-only status (see [native IPC](native-ipc.md)). The actual Task Manager message path may consume the shortcut before DispatchMessageW; that is a valid negative research result. We deliberately avoid private symbols and persistent window subclasses. See [Windhawk mod lifecycle](https://github.com/ramensoftware/windhawk/wiki/Creating-a-new-mod), [DispatchMessageW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-dispatchmessagew) and [TrackPopupMenuEx](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-trackpopupmenuex).

The hook is off by default. For the current mod the separate local recovery opt-in in [compatibility and recovery](compat-recovery.md) is also required. Exact host file version and a nonempty root window class must be supplied; dispatch additionally requires a visible foreground root owned by the current Taskmgr process and current UI thread. Settings changes immediately disable handling until restart. Unknown/mismatched versions are probe-only. This is a user-supplied experimental gate, not a compatibility certification.

Menu operations log only the matched root class and version, request an asynchronous worker refresh, or display a local About dialog. The original root, settings and local recovery switch are checked again after the popup closes; cancellation performs no command. There is no desktop-window enumeration in the diagnostic command. No callbacks are registered with the window, no child controls survive the menu, no process mutation, elevation or network. The native UI is modal only during a user-invoked command; dismiss the menu/dialog before disabling/reloading the mod. Concurrent unloading during a modal call has NOT been validated. Windhawk manages hook removal. Do not infer safe unload from stub tests.

## Manual acceptance (VM preferred)
1. Open Task Manager on Windows 11 x64. Run scripts/Get-TaskManagerProfile.ps1; record OS build, exactVersion, exactClass, Windhawk version.
2. Create a local Windhawk mod using native/windhawk/proclayer-integration-lab.wh.cpp. Compile, enable logs and restart Task Manager. Leave enableMenu false: confirm probe-only log, normal UI and no menu.
3. In the disposable VM, use the current [compatibility and recovery setup](compat-recovery.md) to create and validate a local experimental profile and enable the local recovery opt-in. Set enableMenu true but a deliberately wrong version; restart. Verify no hook activated.
4. Set exactVersion and exactClass from discovery/logs, enableMenu true, restart Task Manager. Confirm enabled log; focus Processes or Details, press Ctrl+Shift+F12. Repeat with wrong modifiers, focus in another app and held F12; verify no unexpected menu. If shortcut never reaches DispatchMessageW, record negative result (do not mark compatible).
5. Select Log window diagnostics; confirm one log with the matching class/version. Open About, dismiss it. Open menu and Escape. Verify normal Task Manager shortcuts, refresh, closing and relaunch. Test different DPI/theme and multiple launches.
6. Dismiss any menu/dialog, invoke SafeMode as documented in the recovery guide, disable mod, restart Task Manager. Verify shortcut no longer opens menu. Re-enable with wrong class and repeat. Record crashes/hangs and revert if any.
7. Retest alpha.1 CLI and IPC according to docs/testing.md.

## Automated checks

CMake builds both actual mod sources using Windows SDK and minimal Windhawk stubs. Tests cover synthetic foundation host version/lifecycle diagnostics, integration profile matching, and the shortcut predicate. This does not compile with Windhawk's actual compiler/headers or execute hooks, menu rendering, or lifecycle.

## Remaining gates
- Real Windhawk compile, menu visibility and live unload tests.
- Validated Windows build profile and XAML research, then first permanent native control.
- Native-to-agent IPC was introduced after the original alpha.2 research; its actual host behavior is independently unverified.

## Evidence boundary

The only hook target is the documented `user32!DispatchMessageW`; no Taskmgr/private PDB symbols or offsets are assumed. The current code uses `TrackPopupMenuEx` with `TPM_RETURNCMD | TPM_NONOTIFY`, then destroys the temporary menu. `GetAncestor`, `GetWindowThreadProcessId`, `GetForegroundWindow` and `GetClassNameW` gate invocation to the expected existing foreground window on its owning thread. The exact four-part file version is a local experimental equality check, not a certified OS/build range. A matching class is required at dispatch time; a mismatching class means no menu, not necessarily that the hook was never registered. The OS build is recorded by the discovery tool, not independently checked by the hook. Settings changes and safe mode suppress future commands; Windhawk owns hook removal, and unload while modal UI is open remains unverified. See [real-host evidence checklist](windows-evidence.md) for the required observations and rollback.
