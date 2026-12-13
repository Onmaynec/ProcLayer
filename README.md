# ProcLayer

**Extend the native. Understand the system.**

An experimental, open-source extension platform for Windows Task Manager. ProcLayer combines a small Windhawk integration layer with a separate Rust runtime. It is not a replacement Task Manager.

## Status — v0.1.0-alpha.1 (development preview)

- Real Windows process snapshots with PID, parent PID hint, image name, thread count and best-effort creation FILETIME.
- Read-only local named pipe agent with ping/status, bounded frames and deadlines.
- Experimental Windhawk diagnostic probe: logs Taskmgr file version and window classes; no UI hooks yet.
- No driver, elevation, persistent service, telemetry, process mutation or system-file changes.

Windows 11 x64 is the first target. Windows 10 is planned, not validated. The native button and bridge-to-agent connection are not implemented in this preview. No compatibility profile is certified yet.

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

Native probe: see [manual test plan](docs/testing.md). Architecture and limitations: [design](docs/architecture.md). [Roadmap](ROADMAP.md).

## License

GPL-3.0-only. See [LICENSE](LICENSE).
