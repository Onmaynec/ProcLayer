# Alpha.3 — Native Bridge & IPC

The existing opt-in Integration Lab (introduced in alpha.3; current build Process Alpha 1) now displays cached Core connectivity in its transient menu. The original diagnostic-only mod is unchanged. Only enable one mod at a time. No permanent XAML element or process action has been implemented.

## Transport and lifetime
- Local Named Pipe endpoint derived from current user SID and session; identification-level SQOS, server session check, no impersonation or elevation.
- Existing v1 length-prefixed JSON status request, <=4096-byte response, one-byte acknowledgement. Native parser intentionally accepts only the canonical current Process Alpha 1 success response; older versions and malformed/unknown layouts are incompatible. This is not authentication against code running under the same account.
- Dedicated worker queries on startup, every five seconds and when refresh is selected; UI reads atomic cached enum only. Refresh appears on the next menu opening; it never blocks for IPC. Pipe busy is reported as unavailable/busy. No agent auto-start.
- 1.5 s absolute exchange deadline after pipe open. Overlapped reads/writes are canceled on deadline/stop and drained before stack buffers are released. A canceled operation must complete before worker teardown: no unconditional unload latency guarantee. Worker is joined before unload, never forcibly terminated. Settings changes signal stop and require restart.
- Keep the alpha.2 exact version/class gate. Dismiss modal menu/dialog before disabling or reloading the mod. Concurrent host hook unloading while modal UI is open remains unverified.

## Validation
CI compiles the actual native source using Windows SDK plus Windhawk stubs. A standalone native test client exercises the real Rust agent: offline, online, stopped, restarted. It does not execute the hook or prove Windhawk unload behavior.

On Windows 11 x64 (VM preferred):
1. Build with cargo build --release and run target/release/proclayer.exe agent run in a normal user terminal.
2. Follow integration-lab.md for local mod installation, exact file version/class and opt-in. Use the current Process Alpha 1 mod, not the old diagnostic probe.
3. Focus Task Manager; Ctrl+Shift+F12. Verify connected status after a poll; select Refresh Core status and reopen. Check normal UI behavior.
4. Stop agent, wait for next poll, reopen menu: unavailable or transport error. Restart same version and confirm connected after a subsequent poll. Try an older agent and confirm incompatible.
5. Dismiss menu/dialog, disable or change settings, restart Task Manager. Verify worker stops, original shortcuts and normal Task Manager shutdown. Record failures and revert if necessary.
6. Record build, version, class, Windhawk version and actual results. No build is certified until live evidence exists.

The displayed status is connectivity only, not privileged authentication or a process snapshot. Process metrics in native UI and permanent controls remain future work.
