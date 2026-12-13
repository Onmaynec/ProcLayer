# Release policy

All versions are published as GitHub Releases with versioned tags, notes, Windows x64 portable ZIP, corresponding source ZIP (including the generated Cargo.lock), and SHA256SUMS.txt.

CI runs on pushes and pull requests. Release runs only after a successful **push CI on main**, never on an untrusted pull request. The workflow verifies the exact CI run and source commit, rebuilds and tests each version, validates archive hashes and uses a separate publication job with contents:write. Failed checks prevent publication. Existing releases are never replaced. History backfill uses five pinned original commits and their successful CI runs; future versions come from workspace.package.version and CHANGELOG.md. Historical binaries are new builds, not the original artifacts. The dependency lockfile generated during rebuilding is included in source; original alpha dependencies were not locked in git.

## New version
1. Bump Cargo.toml workspace version, update native mod/recovery/installer version references as applicable, and add a matching heading in CHANGELOG.md: `## 0.2.0-alpha.1 — Title`.
2. Open PR to main; ensure all CI checks pass. Merge to main to publish automatically after main CI passes.
3. Alpha, beta and RC are prereleases, not Latest. For stable releases also commit .github/stable-acceptance.json with version, windhawk_verified=true and evidence of the actual manual acceptance. Never invent evidence.
4. Verify Release workflow and assets. Re-run failed jobs from Actions if a transient failure occurs; no tag rewriting. If permissions reject creation, check Actions repository settings and token policy.

Actual Task Manager/Windhawk acceptance remains separate from automated SDK compilation. The repository currently has no certified Windows build.
