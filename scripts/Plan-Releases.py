# SPDX-License-Identifier: GPL-3.0-only
import json
import os
import pathlib
import re
import subprocess
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[1]
VERSION = re.compile(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-(alpha|beta|rc)\.(0|[1-9]\d*))?")
repo = os.environ["GITHUB_REPOSITORY"]

def gh(*args):
    return json.loads(subprocess.check_output(["gh", "api", *args], text=True))

def checked_run(run_id, sha):
    result = gh(f"repos/{repo}/actions/runs/{run_id}")
    if (result["head_sha"] != sha or result["conclusion"] != "success"
            or result["path"] != ".github/workflows/ci.yml"
            or result["event"] != "push"):
        raise SystemExit(f"Unverified CI run {run_id} for {sha}")

def main():
    current = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    if not VERSION.fullmatch(current):
        raise SystemExit(f"Unsupported release version {current}")
    sha = os.environ["RELEASE_SHA"]
    run = int(os.environ["CI_RUN_ID"])
    checked_run(run, sha)
    history = json.loads((ROOT / ".github/release-history.json").read_text())
    candidates = {entry["version"]: entry for entry in history}
    if current not in candidates:
        candidates[current] = dict(version=current, sha=sha, run=run, title="")
    releases = gh(f"repos/{repo}/releases?per_page=100", "--paginate", "--slurp")
    existing = {r["tag_name"]: r for page in releases for r in page}
    result = []
    for version, entry in candidates.items():
        if not VERSION.fullmatch(version) or not re.fullmatch(r"[0-9a-f]{40}", entry["sha"]):
            raise SystemExit("Invalid release history entry")
        tag = "v" + version
        if tag in existing:
            if existing[tag]["draft"]:
                raise SystemExit(f"Existing draft requires maintainer review: {tag}")
            print(f"Already released: {tag}")
            continue
        if "-" not in version:
            acceptance = ROOT / ".github/stable-acceptance.json"
            evidence = json.loads(acceptance.read_text()) if acceptance.exists() else {}
            if evidence.get("version") != version or evidence.get("windhawk_verified") is not True or not evidence.get("evidence"):
                raise SystemExit(f"Stable release {tag} blocked: record actual Windhawk acceptance")
        checked_run(entry["run"], entry["sha"])
        result.append(entry)
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
        print("matrix=" + json.dumps({"include": result}, separators=(",", ":")), file=out)
        print("has_releases=" + str(bool(result)).lower(), file=out)

if __name__ == "__main__":
    main()
