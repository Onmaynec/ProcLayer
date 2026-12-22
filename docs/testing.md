# Alpha.1 manual acceptance (not yet executed)

Use a Windows 11 x64 test system, preferably a VM or a disposable session. Do not run the agent elevated.

1. Run cargo test --workspace and cargo build --workspace --release.
2. Run proclayer doctor and process list --json; compare known PIDs to Task Manager Details. Protected and exited processes may have null creation timestamps.
3. Start agent run in terminal A; in terminal B run ping and status --json. Stop agent; verify status exits nonzero. Restart and repeat. Attempt a second agent; it should fail instead of taking over the endpoint.
4. In Windhawk create a local mod from native/windhawk/proclayer-foundation.wh.cpp. Enable logging and compile. Start Task Manager; record OS build, Taskmgr version, visible window class log and Windhawk version. If no windows are logged, restart Task Manager and record that limitation.
5. Disable the mod, reopen Task Manager, verify normal behavior; exercise normal Task Manager exit and mod reload. No UI modification is expected.
6. Run the same probe on an unfamiliar build; it must remain diagnostic only. Do not declare that build compatible with future hooks.

Record exact commands, exit codes and any crashes; do not publish logs with private details. UI/button integration is a separate acceptance gate and has not been implemented.

For a reproducible run and the evidence format, see [Windows acceptance evidence](windows-evidence.md). The SDK test host and automated IPC lifecycle tests are not real Windhawk acceptance.
