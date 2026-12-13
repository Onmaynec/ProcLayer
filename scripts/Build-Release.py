# SPDX-License-Identifier: GPL-3.0-only
import hashlib
import json
import os
import pathlib
import re
import subprocess
import tomllib
import zipfile

root = pathlib.Path(os.environ["RELEASE_SOURCE"]).resolve()
out = pathlib.Path(os.environ["RELEASE_OUTPUT"]).resolve()
version = os.environ["RELEASE_VERSION"]
sha = os.environ["RELEASE_SHA"]
run = os.environ["CI_RUN_ID"]
if not re.fullmatch(r"\d+\.\d+\.\d+(?:-(?:alpha|beta|rc)\.\d+)?", version):
    raise SystemExit("Invalid version")
if tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]["version"] != version:
    raise SystemExit("Version mismatch")
if subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip() != sha:
    raise SystemExit("Commit mismatch")
exe = root / "target/release/proclayer.exe"
if subprocess.check_output([str(exe), "version"], text=True).strip() != "ProcLayer " + version:
    raise SystemExit("Executable version mismatch")
out.mkdir(parents=True, exist_ok=True)
prefix = f"ProcLayer-{version}"
portable = out / (prefix + "-windows-x64.zip")
source = out / (prefix + "-source.zip")
files = {"proclayer.exe": exe, "LICENSE": root / "LICENSE", "README.md": root / "README.md",
         "CHANGELOG.md": root / "CHANGELOG.md"}
for directory, pattern in [("native/windhawk", "*.wh.cpp"), ("scripts", "*.ps1"), ("docs", "*.md")]:
    for path in sorted((root / directory).glob(pattern)):
        if path.name in files:
            raise SystemExit("Duplicate portable filename")
        files[path.name] = path
manifest = {"version": version, "commit": sha, "historical_ci_run": int(run),
            "files": [{"path": name, "sha256": hashlib.sha256(path.read_bytes()).hexdigest()} for name, path in files.items()]}
with zipfile.ZipFile(portable, "w", zipfile.ZIP_DEFLATED) as z:
    for name, path in files.items():
        z.write(path, name)
    z.writestr("manifest.json", json.dumps(manifest, indent=2))
subprocess.run(["git", "archive", "--format=zip", "--output", str(source), sha], cwd=root, check=True)
with zipfile.ZipFile(source, "a", zipfile.ZIP_DEFLATED) as z:
    if "Cargo.lock" not in z.namelist():
        z.write(root / "Cargo.lock", "Cargo.lock")
for path in [portable, source]:
    with zipfile.ZipFile(path) as z:
        if z.testzip() is not None:
            raise SystemExit("Invalid ZIP")
(out / "SHA256SUMS.txt").write_text("".join(
    f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n" for p in (portable, source)), encoding="ascii")
changelog = (root / "CHANGELOG.md").read_text(encoding="utf-8")
match = re.search(r"^## " + re.escape(version) + r" — ([^\n]+)\n(.*?)(?=^## |\Z)", changelog, re.M | re.S)
if not match:
    raise SystemExit("Missing version section in CHANGELOG.md")
title = os.environ.get("RELEASE_TITLE") or match.group(1).replace(" (unreleased)", "").strip()
notes = f"# {title}\n\n{match.group(2).strip()}\n\n"
notes += f"## Build and verification\n- Source commit: {sha}\n- CI: https://github.com/{os.environ['GITHUB_REPOSITORY']}/actions/runs/{run}\n- Windows x64 binary rebuilt from this commit; Cargo.lock included in source ZIP.\n- SHA256SUMS.txt verifies both archives.\n"
if "-" in version:
    notes += "\n**Pre-release:** experimental. Actual Windhawk / Task Manager compatibility is not certified by CI. Use a test environment and follow the version-specific documentation.\n"
notes += "\n## Installation\nExtract the Windows x64 archive, review README.md and run proclayer.exe --help. Windhawk setup is manual; do not enable multiple versions at once.\n"
(out / "release-notes.md").write_text(notes, encoding="utf-8")
(out / "release-title.txt").write_text(f"v{version} — {title}", encoding="utf-8")
