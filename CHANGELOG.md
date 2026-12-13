# Changelog

## 0.2.0-alpha.2 — Advanced Process Inspector (unreleased)
- Add read-only priority class, affinity masks, token elevation, thread and module snapshots.
- Hold original process handle and discard PID-based results when process exits during collection.
- Add bounded snapshot sizes and limited module retry; inaccessible data stays null.
- Add native Windows self-inspection and CLI smoke coverage; no process actions or signature validation.
- Fix missing SystemInformation Windows feature inherited from alpha.1.

## 0.2.0-alpha.1 — Process Intelligence (unreleased)
- Add chronological-hint process tree and case-insensitive process search.
- Add read-only process inspector with same-handle identity, executable path, architecture, memory, handles, I/O counters and sampled CPU (one-logical-CPU units).
- Add explicit unavailable fields, unit and Windows smoke tests.
- Fix missing-tag detection in automatic release publication; preserve historical tags and artifacts.
- Native menu still experimental, no process mutation or signature verification.

## 0.1.0-rc.1 — Foundation Release Candidate (unreleased)
- Consolidate the four alpha versions into a single candidate for main.
- Add process summary, interactive CLI, agent release mismatch and responsive shutdown during active requests.
- Introduce fresh RC1 recovery opt-in; strengthen shortcut checks.
- Add staged portable installation, portable ZIP with file manifest and SHA256, packaging and installer smoke tests.
- Stable release remains gated on actual Windhawk and Task Manager acceptance.

## 0.1.0-alpha.4 — Compatibility & Recovery (unreleased)
- Add fail-closed local alpha.4 opt-in with worker revocation and safe-mode recovery.
- Add experimental profile discovery/validation, Doctor report and portable install/uninstall scripts.
- Gate regression tests and manual recovery plan. No certified builds or automated Windhawk installation.

## 0.1.0-alpha.3 — Native Bridge & IPC (unreleased)
- Connect native bridge to Rust status endpoint with same-user/session pipe naming, bounded frames and cancellable overlapped I/O.
- Add cached status, on-demand refresh, periodic recovery and explicit worker shutdown.
- Add cross-language wire contract and native client/agent smoke tests.
- Live Windhawk integration, concurrent modal unload and permanent XAML controls remain unverified.

## 0.1.0-alpha.2 — Task Manager Integration Lab (unreleased)
- Add opt-in, version/class-gated native Win32 diagnostics menu experiment.
- Add Task Manager profile discovery script and Windows SDK compile/predicate tests.
- Add explicit live acceptance and rollback plan. No certified build, permanent XAML control or native IPC yet.

## 0.1.0-alpha.1 — Research & Foundation (unreleased)
- Add Rust workspace, read-only Windows process snapshot and CLI.
- Add bounded local IPC ping/status and protocol tests.
- Add Windhawk diagnostic probe and manual acceptance plan.
- Native UI elements, bridge IPC and real Windows validation remain pending.
