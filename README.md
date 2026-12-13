# ProcLayer

**Extend the native. Understand the system.**

An experimental, open-source extension platform for Windows Task Manager. ProcLayer combines a small Windhawk integration layer with a separate Rust runtime. It is not a replacement Task Manager.

## Status — v0.2.0-alpha.2 (Advanced Process Inspector preview)

- Real Windows process snapshots with PID, parent PID hint, image name, thread count and best-effort creation FILETIME.
- Read-only local named pipe agent with ping/status, bounded frames and deadlines.
- Experimental Windhawk Integration Lab: opt-in Ctrl+Shift+F12 native Win32 diagnostics menu, gated by exact host version and root class. Default is probe-only, including when the local recovery switch is missing.
- Native bridge status: read-only IPC on a dedicated worker, cached menu status, reconnect checks and manual refresh. See [native IPC](docs/native-ipc.md).
- Compatibility profile discovery/validation, local fail-closed opt-in, Safe Mode, Doctor 2.0 and per-user portable installation. See [compatibility and recovery](docs/compat-recovery.md) before enabling the mod.
- No driver, elevation, persistent service, telemetry, process mutation or system-file changes.

Windows 11 x64 is the first target. Windows 10 is planned, not validated. Permanent native button and XAML integration are not implemented in this preview. Native bridge IPC is implemented experimentally; live host behavior remains unverified. The experimental menu is not yet verified in real Task Manager. No compatibility profile is certified yet.

## Advanced Process Inspector

New: `proclayer process advanced 1234 --json` for priority, affinity, elevation, thread and module snapshots. See [advanced inspector](docs/advanced-inspector.md).

`proclayer process tree --json`, `proclayer process find explorer`, `proclayer process inspect 1234 --json`. See [process intelligence](docs/process-intelligence.md).

Use `proclayer menu` for interactive CLI or `proclayer process summary --json` for aggregate snapshot coverage. Build a portable ZIP and SHA256 manifest using `scripts/New-ProcLayerPackage.ps1` after building. See [acceptance gates](docs/foundation-acceptance.md). The stable release is blocked on real Windhawk acceptance.

## Build and test (PowerShell)

Install Rust stable (MSVC target) and Visual Studio Build Tools with Desktop development with C++.

```powershell
cargo test --workspace
cargo build --workspace --release
.\target\release\proclayer.exe version
.\target\release\proclayer.exe doctor
.\target\release\proclayer.exe process list --json
```

Run the agent in a separate non-elevated terminal:
```powershell
.\target\release\proclayer.exe agent run
```
Then from another terminal in the same user session:
```powershell
.\target\release\proclayer.exe ping
.\target\release\proclayer.exe status --json
```
Stop the agent with Ctrl+C. It is never installed as a service.

Native lab: see [alpha.2 integration and test plan](docs/integration-lab.md). Alpha.1 regression: [manual test plan](docs/testing.md). Architecture and limitations: [design](docs/architecture.md). [Roadmap](ROADMAP.md).

## Releases

Download versioned packages from [GitHub Releases](https://github.com/Onmaynec/ProcLayer/releases). CI and publication are automated; see [release policy](docs/releases.md). Pre-releases are experimental.

## License

GPL-3.0-only. See [LICENSE](LICENSE).
