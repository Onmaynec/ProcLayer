# Foundation RC1 acceptance

This candidate consolidates alpha.1–alpha.4. No Windows host is certified. The native menu remains an experimental opt-in; a successful SDK compilation is not a Windhawk test.

## Portable use
Unzip the CI artifact, check the archive SHA256 against its sidecar, then compare files to manifest.json. The manifest checks consistency, not publisher authenticity. Run proclayer.exe menu, process summary --json, doctor, or agent run in an ordinary user terminal. Use another terminal for status. Run Get-ProcLayerDoctor.ps1 from the extracted directory. No installation, admin, service or PATH needed.

## Release gates
1. Windows and Linux CI, C++ SDK tests, Rust/native interop, recovery gate, portable archive and source installer smoke pass.
2. On a Windows 11 x64 VM or test machine, check process summary against the list and ensure unknown creation times stay explicit. Check agent restart, version mismatch, repeated client requests, Ctrl+C and no stale process.
3. With previous mods disabled, open Task Manager, use Manage-ProcLayerLab.ps1 -Action Discover and save JSON; Validate, EnableLab, then copy exactVersion/exactClass into the current Windhawk local mod, enableMenu=true, restart Task Manager. No profile is certified just by matching. RC1 uses its own registry switch; alpha.4 permissions do not transfer.
4. Verify Ctrl+Shift+F12, native menu, status, refresh, normal host behavior, unavailable agent, restart and recovery. If the shortcut is not delivered, record failure instead of claiming compatibility.
5. Dismiss modal UI; run SafeMode, verify subsequent shortcut blocked, disable mod in Windhawk and reopen Task Manager. Repeat enable/disable, relaunch and test DPI/theme. Do not unload while modal UI is open; concurrent modal unload is unverified.
6. Stop agent, test source installer and uninstall, confirm unrelated files retained. Review diagnostics before sharing; record actual OS/build, Taskmgr file version, Windhawk version, results and any failures.
7. Only then consider tagging v0.1.0. Permanent XAML controls, process metrics in the native UI and performance budgets are future work. No benchmark or lockfile validation claim.

## Known limitations
Named pipe status is not a strong identity guarantee against same-account programs. Native I/O cancellation drains before unload; no hard bound on that drain. The menu hook still depends on the actual host message path. Portable package does not install Windhawk or authorize the mod. Earlier alpha mods have separate settings and should be disabled manually.
