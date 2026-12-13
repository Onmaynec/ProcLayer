# ADR-001 — Hybrid architecture

Status: accepted design; implementation in progress.

Taskmgr.exe -> minimal Windhawk C++ bridge -> local IPC -> Rust agent -> documented Windows APIs.
CLI and future Studio are independent clients. The alpha.1 CLI collects a snapshot directly; IPC exposes only ping/status. The original alpha.1 probe remains diagnostic only. The alpha.3 Integration Lab uses the same v1 status endpoint from a dedicated native worker; see [native IPC](native-ipc.md).

## Trust boundaries
- No code injected except the user-installed Windhawk mod, scoped to taskmgr.exe x86-64.
- No private symbols, hooks, DLL modification or XAML changes in the initial probe.
- Named pipe endpoint includes user SID and session ID. Explicit user DACL, remote clients rejected, session IDs checked on both ends. Single first-instance server, one request per connection, 4 KiB maximum, 2-second exchange deadline.
- This is not strong server authentication against code running as the same user. The transport is read-only; do not use it for secrets or privileged operations. No elevation needed or recommended.
- Snapshot parent PID/name/thread count are hints. Creation FILETIME is best effort; missing identity remains null, never fabricated. Identity is not authorization. Future actions must revalidate the target on the same opened handle.
- No history persistence in alpha.1. No collection of command lines, full image paths or network payloads.
- Unknown builds are probe-only. Future native hooks require explicit profiles, safe rollback and empirical tests.

## Protocol v1
4-byte little-endian length followed by UTF-8 JSON (1..4096 bytes). Request: {"protocol":1,"method":"ping"} or "status". Response: protocol, ok, version, message. Client sends a one-byte ACK (1) after reading. Unknown methods and versions fail; malformed frames are disconnected. Pipe is local and single-session. One slow client can occupy the preview agent for at most the exchange timeout.

References: https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights ; https://learn.microsoft.com/en-us/windows/win32/api/namedpipeapi/nf-namedpipeapi-createnamedpipew ; https://windhawk.net/mods/task-manager-pause-button (feasibility reference, not reused code).
