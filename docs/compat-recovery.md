# Process Alpha 1 — Compatibility & Recovery

No build certified. The Process Alpha 1 mod defaults to probe-only unless both the local HKCU DWORD EnableProcessAlpha1=1 and the existing Windhawk version/class opt-in are present. A missing/malformed/inaccessible value disables the lab. The worker checks the switch between polls (normally every five seconds plus request time), stops on revocation and requires a restart to re-enable. This is not a hard unload guarantee or authorization boundary. Earlier alpha mods do not honor this switch. Process Alpha 1 requires new explicit opt-in; alpha.4 permission does not carry over.

## Setup (Windows 11 x64, VM preferred)
Build cargo build --release. Open Task Manager. From the repository:
- .\scripts\Manage-ProcLayerLab.ps1 -Action Discover | Set-Content -Encoding UTF8 .\local-profile.json
- .\scripts\Manage-ProcLayerLab.ps1 -Action Validate -ProfilePath .\local-profile.json
- .\scripts\Manage-ProcLayerLab.ps1 -Action EnableLab -ProfilePath .\local-profile.json
- Install current local Windhawk mod manually from native/windhawk/proclayer-integration-lab.wh.cpp; copy exactVersion/exactClass from JSON and set enableMenu=true. Restart Task Manager. Disable any older ProcLayer mod first.

Discovery requires one accessible visible Task Manager; use the native probe log if access fails. A matching profile is experimental, not certification. The registry switch is separate from the manually entered Windhawk profile; native gate independently checks actual file version and root class, not the JSON OS build. Never enable unknown builds automatically.

## Doctor and recovery
Run .\scripts\Get-ProcLayerDoctor.ps1 for a local JSON report; review before sharing. Run .\scripts\Manage-ProcLayerLab.ps1 -Action SafeMode to revoke Process Alpha 1 opt-in. Dismiss modal UI, disable mod in Windhawk, close and reopen Task Manager. If Task Manager cannot open, disable the mod in Windhawk before reopening. No system file or registry changes outside the ProcLayer-specific user key. Do not forcibly unload a running modal hook.

## Portable package
.\scripts\Install-ProcLayer.ps1 -Action Install stages known files under LOCALAPPDATA\ProcLayer-0.2.0-alpha.1, starts in safe mode, refuses existing destination. No automatic Windhawk installation, services, startup, PATH or elevation. Uninstall with -Action Uninstall after stopping the agent and disabling/removing the mod in Windhawk. It removes known package files (including edits to those files) only; keep personal files elsewhere. Unrelated files are preserved. If installation was interrupted, inspect the directory before manually removing remnants.

## Acceptance
CI exercises the gate via native test client (missing/wrong type/0/1), script syntax and existing C++/Rust IPC. Manual: verify default probe-only, invalid profile rejected, correct profile matches, menu and agent status, revoke while menu closed and verify next poll disables shortcuts, restart with safe mode, enable again, uninstall portable files. Real Windhawk compile and host behavior still pending. Older versions of the mod must be disabled separately.
