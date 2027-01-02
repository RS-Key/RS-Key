# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2027 RS-Key contributors
"""Verify mutation reuse through the job command with real Git history."""

import os
import subprocess
import textwrap

import pytest

from test_ci_evidence import Actions, OK, PR, ROOT, workflow


def test_mutation_step_requires_a_verified_shard():
    diff = workflow("diff")
    assert "id: reuse" in diff
    assert "nix develop -c ./scripts/mutants/mutants-container.sh --list-diff" in diff
    assert "ROSTER: ${{ steps.selection.outputs.digest }}" in diff
    assert "if: steps.reuse.outputs.hit != 'true'" in diff.split("name: mutants over the changed lines")[1]
    assert 'cmp "$RUNNER_TEMP/selected/mutants.out/selection.txt"' in diff
    assert "name: CI evidence ${{ steps.reuse.outputs.evidence }}" in diff
    workflow_file = (ROOT / ".github/workflows/mutants.yml").read_text()
    assert "reuse" not in workflow_file.split("  baseline:")[1].split("  diff:")[0]


def test_evidence_step_rejects_an_incomplete_execution(tmp_path):
    step = workflow("diff").split("      - name: CI evidence ")[1]
    script = textwrap.dedent(step.split("        run: |\n")[1])
    selected = tmp_path / "selected/mutants.out/selection.txt"
    actual = tmp_path / "target/mutants/mutants.out/selection.txt"
    selected.parent.mkdir(parents=True)
    actual.parent.mkdir(parents=True)
    selected.write_text("first\nsecond\n")
    for data, valid in [("first\n", False), ("second\nfirst\n", False), (selected.read_text(), True)]:
        actual.write_text(data)
        result = subprocess.run(["bash", "-ec", script], cwd=tmp_path, env=dict(os.environ, RUNNER_TEMP=str(tmp_path), HIT=""))
        assert (result.returncode == 0) == valid


def fixture(tmp_path):
    ci = Actions(tmp_path, "diff", "2/2")
    path = "scripts/ci/mutation_evidence.py"
    (ci.folder / path).write_bytes((ROOT / path).read_bytes())
    docker = ci.tools / "docker"
    docker.write_text("#!/bin/sh\necho '29.4.0 x86_64 2'\n")
    docker.chmod(0o755)
    (ci.tools / "nix").write_text("#!/bin/sh\necho /nix/store/testing.drv\n")
    ci.env.update(BASE=ci.base, MUTANTS_SHARD=ci.variant, ROSTER="a" * 64)
    ci.change(".github/workflows/integration.yml", "original")
    ci.start(PR)
    assert not ci.lookup()
    return ci


def finish(ci):
    ci.finish()
    jobs = ci.matrix["jobs"]
    jobs.insert(1, dict(OK, name="baseline"))
    ci.matrix["total_count"] = len(jobs)
    steps = ci.checked["steps"]
    steps[:0] = [dict(OK, name=name, number=i) for i, name in enumerate(
        ["Select this revision's mutations in the pinned container", "Check the previous execution of this shard"], -1)]


def advance(ci, *changes):
    old = ci.head
    for path, content in changes:
        ci.change(path, content)
    ci.start(PR, old)


def test_successful_shard_survives_sibling_cancellation(tmp_path):
    ci = fixture(tmp_path)
    finish(ci)
    ci.run["conclusion"] = "failure"
    ci.matrix["jobs"][2]["conclusion"] = "cancelled"
    advance(ci, (".github/workflows/integration.yml", "wheel"), ("docs/guides/device.md", "updated"))
    assert ci.lookup() and "actions/runs/10/job/" in ci.summary
    finish(ci)
    advance(ci, ("docs/guides/device.md", "typo"))
    assert ci.lookup() and "actions/runs/10/job/" in ci.summary
    ci.runs[2]["run_attempt"] = 2
    assert not ci.lookup()


@pytest.mark.parametrize("path", [
    "crates/rsk-fido/src/lib.rs", "crates/rsk-fido/src/tests.rs", ".config/nextest.toml",
    "scripts/mutants/mutants-accepted.txt", "scripts/mutants/mutants-container.sh", "flake.lock",
    ".github/workflows/mutants.yml", "Cargo.lock", "unknown",
])
def test_mutation_inputs_always_invalidate(tmp_path, path):
    ci = fixture(tmp_path)
    finish(ci)
    advance(ci, (path, "changed"))
    assert not ci.lookup()


def test_no_hidden_changes_or_older_success(tmp_path):
    ci = fixture(tmp_path)
    finish(ci)
    advance(ci, ("firmware/usb.rs", "changed"), ("firmware/usb.rs", "usb"))
    assert not ci.lookup()
    finish(ci)
    failed = ci.checked
    advance(ci, ("docs/guides/device.md", "typo"))
    assert ci.lookup()
    for conclusion in ("cancelled", "failure", "skipped", None):
        failed["conclusion"] = conclusion
        assert not ci.lookup()


def test_mutation_receipt_needs_the_entire_proof(tmp_path):
    ci = fixture(tmp_path)
    finish(ci)
    job = ci.checked
    run = ci.run
    prior = ci.head
    advance(ci, ("docs/guides/device.md", "typo"))
    assert ci.lookup()
    for obj, field, wrong in [
        (ci.env, "ROSTER", "b" * 64), (ci.env, "MUTANTS_SHARD", "1/2"),
        (ci.env, "MUTANTS_SHARD", "2/3"), (ci.env, "BASE", prior),
        (ci.event, "before", ci.base), (ci.event, "forced", True),
        (run, "head_repository", {"id": 9}), (run, "event", "push"), (run, "run_attempt", 2),
        (run, "pull_requests", [{"number": 123}]), (run, "workflow_id", 9),
        (job, "labels", ["self-hosted"]), (job, "status", "queued"), (job, "head_sha", ci.base),
        (ci.matrix, "total_count", 8), (ci.matrix["jobs"][1], "conclusion", "failure"),
        (job["steps"][-1], "name", "CI evidence garbage"),
    ]:
        original, obj[field] = obj[field], wrong
        assert not ci.lookup(), field
        obj[field] = original
    for step in job["steps"]:
        step["conclusion"] = "skipped"
        assert not ci.lookup()
        step.update(OK)
    ci.env["ImageVersion"] = "different cloud"
    assert ci.lookup()
    for tool, change in [("docker", "29.5.0 x86_64 2"), ("nix", "/nix/store/other.drv")]:
        path = ci.tools / tool
        old = path.read_text()
        path.write_text(f"#!/bin/sh\necho '{change}'\n")
        assert not ci.lookup()
        path.write_text(old)
    ci.env["GITHUB_RUN_ATTEMPT"] = "2"
    assert not ci.lookup() and not ci.outputs


def test_mutation_receipt_cannot_move_to_another_base(tmp_path):
    ci = fixture(tmp_path)
    finish(ci)
    ci.base = ci.head
    ci.env["BASE"] = ci.base
    advance(ci, ("docs/guides/device.md", "typo"))
    assert not ci.lookup()


def test_missing_or_untrusted_execution_cannot_grant_a_hit(tmp_path):
    ci = fixture(tmp_path)
    finish(ci)
    advance(ci, ("docs/guides/device.md", "typo"))
    assert ci.lookup()
    source = ci.runs[1]
    ci.api["actions/runs/10"] = dict(source, run_attempt=2)
    assert not ci.lookup()
    ci.api["actions/runs/10"] = source
    ci.matrix["jobs"].pop()
    ci.matrix["total_count"] -= 1
    assert not ci.lookup()
    ci.start("dev")
    assert not ci.lookup() and not ci.outputs
