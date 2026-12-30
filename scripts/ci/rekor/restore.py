# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
"""Restore only a scan whose notifications also succeeded on main."""

import hashlib
import io
import json
from pathlib import Path
import subprocess
import zipfile

REPO = "RS-Key/RS-Key"
WORKFLOW = "rekor-monitor.yml"


def api(path):
    return subprocess.check_output(["gh", "api", f"repos/{REPO}/actions/{path}"])


def trusted(run):
    return (run["path"] == f".github/workflows/{WORKFLOW}"
            and run["event"] in {"schedule", "workflow_dispatch"}
            and run["head_branch"] == "main" and run["conclusion"] == "success"
            and run["repository"]["full_name"] == REPO
            and run["head_repository"]["full_name"] == REPO)


def restore():
    runs = json.loads(api(f"workflows/{WORKFLOW}/runs?branch=main&status=success&per_page=20"))
    for run in sorted(filter(trusted, runs["workflow_runs"]), key=lambda r: r["updated_at"], reverse=True):
        run_id = run["id"]
        name = f"rekor-state-{run_id}-{run['run_attempt']}"
        artifacts = json.loads(api(f"runs/{run_id}/artifacts?name={name}"))["artifacts"]
        if not artifacts:
            continue
        artifact, = artifacts
        if artifact["name"] != name or artifact["workflow_run"]["id"] != run_id:
            raise ValueError("unexpected Rekor checkpoint source")
        if artifact["expired"]:
            continue
        data = api(f"artifacts/{artifact['id']}/zip")
        if "sha256:" + hashlib.sha256(data).hexdigest() != artifact["digest"]:
            raise ValueError("Rekor checkpoint digest mismatch")
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            if archive.namelist() != ["state.json"] or archive.getinfo("state.json").file_size > 4096:
                raise ValueError("unexpected Rekor checkpoint format")
            with Path("previous.json").open("xb") as out:
                out.write(archive.read("state.json"))
        print(f"Restored {name}")
        return
    print("::warning::No surviving trusted scan. Both ranges must be replayed from the fixed checkpoint.")


if __name__ == "__main__":
    restore()
