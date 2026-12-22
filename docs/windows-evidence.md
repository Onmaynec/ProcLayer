# Windows 11 x64 evidence collection — issues #2 and #3

These are **real-host acceptance gates**, not CI-only milestones. Automated Windows SDK
builds cannot establish that a local Windhawk mod actually compiles, loads, unloads,
or renders in the native Task Manager. Do not close either issue based only on CI.

## Repeatable preflight

On a disposable Windows 11 x64 VM, from the repository root, using 64-bit PowerShell 7 and a normal
(non-elevated) user account:

```powershell
cargo test --workspace
cargo build --workspace --release
.\scripts\Collect-WindowsEvidence.ps1 -Stage Alpha1 -OutputDirectory .\local-evidence\alpha1
.\scripts\Collect-WindowsEvidence.ps1 -Stage Alpha2 -OutputDirectory .\local-evidence\alpha2
```

The script requires a 64-bit Windows 11 client (not Windows Server). It writes a timestamped local JSON with OS and Taskmgr discovery, executable and source SHA-256 hashes, command exit codes,
and an explicit **NOT VERIFIED** status. It does **not** install Windhawk, start
the IPC server or activate hooks. Command outputs and machine details may be
sensitive; inspect before sharing. Keep evidence outside commits.

## Issue #2 — alpha.1 real-host checks

- [ ] Record Windows edition/build, x64, exact taskmgr.exe file version, main
      window class and Windhawk version.
- [ ] In Windhawk's *local mod editor*, compile
      `native/windhawk/proclayer-foundation.wh.cpp`. Capture actual compiler
      result and enable the read-only probe.
- [ ] Launch/relaunch Task Manager and capture probe logs for window class and
      version. Compare expected taskmgr.exe process and recorded version.
- [ ] Verify Task Manager normal operation, close, reopen, mod disable/reload.
      Watch for errors, crashes and hangs.
- [ ] Compare CLI process snapshot to Task Manager; check protected/ephemeral
      processes are not treated as fatal errors.
- [ ] Start the agent unprivileged, verify `ping` and `status --json`, stop
      and verify failure, reconnect after restart, and rejection of a second
      instance. Record commands, exit codes and relevant logs.
- [ ] Test probe-only behavior on an unknown host version; do not certify it.
- [ ] Record each outcome and rollback, including any negative result.

## Issue #3 — alpha.2 native-command research

Use one Windhawk ProcLayer mod at a time. Follow
[the integration lab setup](integration-lab.md) and
[compatibility/recovery guide](compat-recovery.md).

- [ ] Compile `native/windhawk/proclayer-integration-lab.wh.cpp` in **real**
      Windhawk, not only the SDK/stub harness; capture output.
- [ ] Confirm default probe-only behavior and fail-closed wrong version/class,
      missing local recovery opt-in, and safe-mode disable.
- [ ] Record exact host version and class, enable the experimental gate, restart
      Task Manager, and capture hook-enabled diagnostics.
- [ ] With Task Manager focused, test Ctrl+Shift+F12 on Processes and Details.
      Test wrong modifiers, key repeats, other-app focus and normal shortcuts.
- [ ] Test the diagnostics command, About dialog and Escape; record whether
      the shortcut is actually delivered to DispatchMessageW. **No delivery
      is a negative research result**, not success.
- [ ] Verify status refresh, offline, running, stopped and reconnected agent.
      All IPC remains worker-only; the UI must not block on a request.
- [ ] Dismiss every menu/dialog *before* disabling or reloading; verify a
      normal host exit and recovery. Concurrent modal unload is unverified and
      is not part of a safe-use claim.
- [ ] Record exact Windows/Windhawk versions, pass/fail, logs, observed
      lifecycle, known limitations and rollback outcome.

## Evidence record template

For each check, record timestamp (UTC), OS build, taskmgr.exe four-part
version, root window class, Windhawk version, mod revision SHA, commands,
exit codes, expected/observed behavior, resulting verdict, and sanitized
log or screenshot path. Treat missing evidence as **NOT TESTED**. A
compatible build may only be identified after real host verification.

Both issues stay open until their acceptance evidence exists. A CI green
result or a preflight JSON file does not substitute for the manual gates.

## Automatic regression coverage

GitHub Actions runs the original foundation probe in a synthetic SDK test executable with a known file version; no injection or actual Windhawk lifecycle is simulated. The Windows Rust tests exercise the actual named pipe loop with an isolated endpoint, exclusive server ownership, several ping/status requests, unsupported method rejection, shutdown with an incomplete request, and restart. The Windows CLI smoke launches the real executable twice, tests rejection of a competing instance, then cleans up its own processes and verifies offline status. Forced cleanup in hosted CI is not proof that a normal user Ctrl+C, actual Windows 11 Task Manager, or Windhawk unload succeeded. Preserve that distinction in any report.
