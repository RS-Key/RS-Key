# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
"""Rekor must resume the last completed scan, even after a timeout."""

import hashlib
import importlib.util
import io
import json
import shutil
from pathlib import Path
import subprocess
import textwrap
import zipfile

import pytest

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("restore", ROOT / "scripts/ci/rekor/restore.py")
restore = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(restore)


def test_monitor_preserves_the_last_checkpoint():
    workflow = (ROOT / ".github/workflows/rekor-monitor.yml").read_text()
    assert "actions: write" not in workflow
    assert "cancel-in-progress: false" in workflow
    recover = workflow.index("python3 scripts/ci/rekor/restore.py")
    scan = workflow.index("run: ./watch -backfill=")
    persist = workflow.index("actions/upload-artifact@")
    assert recover < scan < persist
    assert "if-no-files-found: error" in workflow
    assert "continue-on-error" not in workflow


@pytest.mark.parametrize("damage", ["none", "digest", "attempt", "run", "member", "expired", "api"])
def test_restore_only_complete_main_scans(tmp_path, monkeypatch, damage):
    monkeypatch.chdir(tmp_path)
    repo = {"full_name": restore.REPO}
    ok = {"id": 5, "path": ".github/workflows/rekor-monitor.yml", "repository": repo,
          "head_repository": repo, "conclusion": "success", "head_branch": "main",
          "event": "schedule", "updated_at": "2026-12-29", "run_attempt": 2}
    run_list = [ok]
    for change in ({"event": "pull_request"}, {"head_branch": "dev"}, {"path": "other"},
                   {"conclusion": "cancelled"}, {"conclusion": "failure"},
                   {"head_repository": {"full_name": "fork/RS-Key"}}):
        run_list.append(dict(ok, **change, id=6, updated_at="2026-12-30"))
    archive = io.BytesIO()
    with zipfile.ZipFile(archive, "w") as z:
        z.writestr("other" if damage == "member" else "state.json", b"saved")
    blob = archive.getvalue()
    artifact = {"name": "rekor-state-5-1" if damage == "attempt" else "rekor-state-5-2",
                "workflow_run": {"id": 6 if damage == "run" else 5}, "id": 19,
                "digest": "sha256:" + hashlib.sha256(blob).hexdigest(),
                "expired": damage == "expired"}

    def api(path):
        if path.startswith("workflows/rekor-monitor.yml/runs?"):
            return json.dumps({"workflow_runs": run_list})
        if path == "runs/5/artifacts?name=rekor-state-5-2":
            if damage == "api":
                raise subprocess.CalledProcessError(1, ["gh"])
            return json.dumps({"artifacts": [artifact]})
        assert path == "artifacts/19/zip"
        return blob + b"!" if damage == "digest" else blob

    monkeypatch.setattr(restore, "api", api)
    if damage in {"none", "expired"}:
        restore.restore()
    else:
        with pytest.raises(subprocess.CalledProcessError if damage == "api" else ValueError):
            restore.restore()
    if damage == "none":
        assert Path("previous.json").read_bytes() == b"saved"
    else:
        assert not Path("previous.json").exists()


@pytest.mark.parametrize(("result", "indices", "notify", "ok"), [
    ("success", "[5 7]", True, True),
    ("success", "[]", False, True),
    ("success", "", True, False),
    ("failure", "[]", True, False),
])
def test_notification_step_never_confuses_failure_with_no_matches(tmp_path, result, indices, notify, ok):
    workflow = (ROOT / ".github/workflows/rekor-monitor.yml").read_text()
    step = textwrap.dedent(workflow.rsplit("run: |\n", 1)[1])
    stub = tmp_path / "gh"
    stub.write_text('#!/bin/sh\nif [ "$2" = create ]; then echo "$*" > sent; fi\n')
    stub.chmod(0o700)
    env = {"RESULT": result, "INDICES": indices, "PATH": str(tmp_path), "GH_REPO": "test/repo",
           "GITHUB_SERVER_URL": "https://example.com", "GITHUB_RUN_ID": "10"}
    shell = shutil.which("bash")
    status = subprocess.run([shell, "-eo", "pipefail", "-c", step], cwd=tmp_path, env=env, check=False)
    assert (status.returncode == 0) == ok
    assert (tmp_path / "sent").exists() == notify
    if notify and ok:
        assert indices in (tmp_path / "sent").read_text()
