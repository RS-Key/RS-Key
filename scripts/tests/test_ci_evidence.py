# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
"""Drive the evidence lookup and the corresponding workflow steps together."""

import json
import os
from pathlib import Path
import re
import subprocess
import textwrap

import pytest

ROOT = Path(__file__).resolve().parents[2]
ROWS = {
    "knob-builds": ("ci", "knobs (${{ matrix.group }})"),
    "proofs": ("ci", "prove the fast tier"),
    "image": ("integration", "run the firmware image suite"),
    "sockets": ("integration", "Test this firmware over sockets"),
    "usb": ("integration", "the suites that need a real USB stack, in a QEMU guest"),
}


PAIR_ROWS = {
    "check": ("ci", "Run check.sh including host tests"),
    "clients": ("integration", "Exercise USB/IP and usbredir in the guest"),
}
MUTATION_ROW = {"diff": ("mutants", "mutants over the changed lines")}


def workflow(job):
    name, _ = (ROWS | PAIR_ROWS | MUTATION_ROW)[job]
    text = (ROOT / f".github/workflows/{name}.yml").read_text()
    return re.split(r"\n  [a-z-]+:\n", text.split(f"\n  {job}:\n", 1)[1])[0]


@pytest.mark.parametrize("job", ROWS)
def test_only_verified_evidence_can_replace_a_command(job):
    block = workflow(job)
    assert "id: reuse\n" in block
    assert "cancel-in-progress:" not in block
    assert "needs.changes.outputs.pair" in block
    assert "actions: read" in block and "pull-requests: read" in block
    step = block.split("      - name: " + ROWS[job][1] + "\n")[1].split("\n      - ")[0]
    assert "if: steps.reuse.outputs.hit != 'true'\n" in step
    assert "run:" in step
    assert "      - name: CI evidence ${{ steps.reuse.outputs.evidence }}" in block
    if job == "proofs":
        assert "if: needs.changes.outputs.proofs_state == 'true' && steps.reuse.outputs.hit != 'true'" in block


REPO = {"id": 1266469959}
OK = {"status": "completed", "conclusion": "success"}
PR = "pull_request"
VARIANTS = {
    "diff": ("1/2", "2/2"),
    "clients": ("ubuntu-24.04", "ubuntu-24.04-arm"),
    "image": ("platform", "operations-core", "rsa-piv-4096", "rsa-openpgp", "rsa-openpgp-4096"),
    "knob-builds": ("vidpid-1", "vidpid-2", "vidpid-3", "identity", "misc"),
}


def history(folder):
    def git(*args):
        return subprocess.check_output(
            ["git", "-c", "user.name=CI", "-c", "user.email=ci@example.invalid",
             "-c", "commit.gpgsign=false", *args], cwd=folder, text=True,
        ).strip()

    git("init", "-q")
    script = folder / "scripts/ci/evidence.py"
    script.parent.mkdir(parents=True)
    script.write_bytes((ROOT / "scripts/ci/evidence.py").read_bytes())
    return git


class Actions:
    def __init__(self, folder, job="usb", variant=""):
        self.folder, self.job, self.variant = folder, job, variant
        self.git = history(folder)
        self.api = {}
        self.probes = {}
        self.tools = folder / "bin"
        self.tools.mkdir()
        if job == "proofs":
            bundle = folder / ".kani/kani-0.67.0"
            (bundle / "bin").mkdir(parents=True)
            (bundle / "rust-toolchain-version").write_text("nightly")
            for name in ("cbmc", "kani-compiler", "kani-driver", "goto-instrument", "kissat"):
                (bundle / "bin" / name).write_bytes(b"fixture")
        for tool in ("gh", "cargo", "nix", "rustc"):
            command = 'cat "api/$2.json"' if tool == "gh" else 'echo "tool version 1"'
            path = self.tools / tool
            path.write_text("#!/bin/sh\n" + command + "\n")
            path.chmod(0o755)
        self.base = self.commit("docs/guides/device.md", "old")
        self.head = self.commit("firmware/usb.rs", "usb")
        self.runs = []
        self.workflow, self.test = (ROWS | PAIR_ROWS | MUTATION_ROW)[job]
        self.listing = f"actions/workflows/{self.workflow}.yml/runs?branch=dev&per_page=30"
        self.api[self.listing] = {"workflow_runs": self.runs}
        self.env = {"HOST_TARGET": "x86_64-unknown-linux-gnu"}
        if job == "clients":
            self.env.update(CLIENT_MODE="full", GUEST_INPUTS="b" * 64,
                            RUNNER_ARCH="ARM64" if variant.endswith("-arm") else "X64")

    def commit(self, path, value):
        file = self.folder / path
        file.parent.mkdir(exist_ok=True, parents=True)
        file.write_text(value)
        self.git("add", "scripts", path)
        self.git("commit", "-qm", "change")
        return self.git("rev-parse", "HEAD")

    def change(self, file="docs/guides/device.md", content="typo"):
        self.git("checkout", "-q", "--detach", self.head)
        self.head = self.commit(file, content)

    def start(self, event, before=None):
        main = event == "main"
        merge = self.git("commit-tree", self.head + "^{tree}", "-p", self.base, "-p", self.head,
                         "-m", "merge" if main else "probe")
        if not main:
            merge = self.probes.setdefault((self.base, self.head), merge)
        self.api["git/commits/" + merge] = {
            "sha": merge, "tree": {"sha": self.git("rev-parse", self.head + "^{tree}")},
            "parents": [{"sha": self.base}, {"sha": self.head}],
        }
        live = {"number": 191, "state": "closed" if main else "open", "merged": main,
                "merge_commit_sha": merge, "head": {"ref": "dev", "repo": REPO, "sha": self.head},
                "base": {"ref": "main", "repo": REPO, "sha": self.base}}
        self.api["pulls/191"] = live
        self.api["pulls?state=open&head=RS-Key:dev&base=main"] = [live]
        self.api[f"commits/{merge}/pulls"] = [live]
        self.current = merge if event != "dev" else self.head
        self.git("checkout", "-q", "--detach", self.current)
        self.ref = "refs/pull/191/merge" if event == PR else "refs/heads/" + event
        self.event = {"repository": REPO, "number": 191, "pull_request": live,
                      "action": "synchronize" if before else "opened", "forced": False,
                      "before": before or self.base, "after": self.current}
        self.run_id = 10 + len(self.runs)
        self.run = {"id": self.run_id, "run_attempt": 1, "workflow_id": 5,
                    "head_branch": "main" if main else "dev", "repository": REPO, "head_repository": REPO,
                    "event": PR if event == PR else "push", "pull_requests": [{"number": 191}],
                    "head_sha": self.current if main else self.head,
                    "path": f".github/workflows/{self.workflow}.yml",
                    "status": "in_progress", "conclusion": None}
        self.api[f"actions/runs/{self.run_id}"] = self.run
        if not main:
            self.runs.insert(0, self.run)

    def lookup(self):
        for endpoint, value in self.api.items():
            path = self.folder / "api/repos/RS-Key/RS-Key" / (endpoint + ".json")
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps(value))
        (self.folder / "event").write_text(json.dumps(self.event))
        for name in ("outputs", "summary"):
            (self.folder / name).write_text("")
        env = dict(os.environ, HOME=str(self.folder), PATH=str(self.tools) + os.pathsep + os.environ["PATH"],
                   GITHUB_REPOSITORY="RS-Key/RS-Key", GITHUB_RUN_ATTEMPT="1", GITHUB_JOB=self.job,
                   GITHUB_EVENT_NAME=self.run["event"], GITHUB_EVENT_PATH="event", GITHUB_REF=self.ref,
                   GITHUB_SHA=self.current, GITHUB_WORKFLOW_SHA=self.current, GITHUB_RUN_ID=str(self.run_id),
                   RUNNER_OS="Linux", RUNNER_ARCH="X64", RUNNER_ENVIRONMENT="github-hosted",
                   ImageOS="ubuntu24", ImageVersion="123", GITHUB_OUTPUT="outputs",
                   GITHUB_STEP_SUMMARY="summary", VARIANT=self.variant, STATE="true", KANI_VERSION="0.67.0")
        env.update(self.env)
        block = workflow(self.job).split("id: reuse\n", 1)[1]
        command = block.split("run: ", 1)[1].splitlines()[0]
        subprocess.run(["bash", "-ec", command], cwd=self.folder, env=env, check=True)
        self.outputs = dict(line.split("=", 1) for line in (self.folder / "outputs").read_text().splitlines())
        self.summary = (self.folder / "summary").read_text()
        return self.outputs.get("hit") == "true"

    def finish(self):
        self.run.update(OK)
        test = self.test.replace("${{ matrix.group }}", self.variant)
        commands = [test] + (["prove the security-state crates"] if self.job == "proofs" else [])
        if self.job == "clients":
            commands.extend(["Verify guest user verification", "Build and save the standalone client images",
                             "Run every guest example and the SDK tests on both backends"])
        steps = [dict(OK, name=cmd, number=i) for i, cmd in enumerate(commands, 1)]
        if "hit" in self.outputs:
            for step in steps:
                step["conclusion"] = "skipped"
            if self.job == "check":
                steps.append(dict(OK, name="Run check.sh with verified host tests", number=len(steps) + 1))
        steps.append(dict(OK, name="CI evidence " + self.outputs["evidence"], number=len(steps) + 1))
        jobs = [dict(OK, name="changes")]
        for variant in VARIANTS.get(self.job, ("",)):
            name = self.job + (f" ({variant})" if variant else "")
            job = dict(OK, name=name, id=900 + len(jobs), labels=[variant if self.job == "clients" else "ubuntu-latest"],
                       run_id=self.run_id, run_attempt=1, head_sha=self.head, steps=[])
            if variant == self.variant:
                self.checked = job
                job["steps"] = steps
            jobs.append(job)
        self.matrix = {"jobs": jobs, "total_count": len(jobs)}
        self.api[f"actions/runs/{self.run_id}/attempts/1/jobs?per_page=100"] = self.matrix


@pytest.mark.parametrize(("name", "variant"), [
    (name, variant) for name in ROWS | PAIR_ROWS for variant in VARIANTS.get(name, ("",))
])
def test_push_pr_and_merge_cite_an_executed_row(tmp_path, name, variant):
    ci = Actions(tmp_path, name, variant)
    ci.start("dev")
    assert not ci.lookup()
    ci.finish()
    ci.start(PR)
    assert ci.lookup() and "actions/runs/10/job/" in ci.summary
    ci.finish()
    ci.start("main")
    assert ci.lookup() and "run 10, attempt 1" in ci.summary
    if name == "check":
        gate = ci.checked["steps"][-2]
        gate["conclusion"] = "skipped"
        assert not ci.lookup()
        gate.update(OK)
    ci.runs[1]["run_attempt"] = 2
    assert not ci.lookup()


def test_pr_can_finish_first_without_waiting(tmp_path):
    ci = Actions(tmp_path)
    ci.start(PR)
    assert not ci.lookup()
    ci.finish()
    ci.start("dev")
    assert ci.lookup()
    ci.runs[1]["conclusion"] = "cancelled"
    assert not ci.lookup()


def test_same_pr_guide_typo_uses_last_green_merge(tmp_path):
    ci = Actions(tmp_path)
    ci.start(PR)
    assert not ci.lookup()
    ci.finish()
    old = ci.head
    ci.change()
    ci.start(PR, old)
    assert ci.lookup() and "guide edits" in ci.summary
    ci.env["ImageVersion"] = "456"
    assert not ci.lookup()


@pytest.mark.parametrize("conclusion", ["cancelled", "failure", "skipped", None])
def test_typo_after_failed_usb_push_cannot_restore_an_older_green(tmp_path, conclusion):
    ci = Actions(tmp_path)
    ci.start(PR)
    assert not ci.lookup()
    ci.finish()
    old = ci.head
    ci.change("firmware/usb.rs", "new")
    ci.start(PR, old)
    assert not ci.lookup()
    ci.finish()
    ci.run["conclusion"] = ci.checked["conclusion"] = conclusion
    old = ci.head
    ci.change()
    ci.start(PR, old)
    assert not ci.lookup()


@pytest.mark.parametrize("file", ["flake.lock", ".github/workflows/integration.yml", "firmware/usb.rs"])
def test_intervening_inputs_even_if_reverted(tmp_path, file):
    ci = Actions(tmp_path)
    ci.start(PR)
    assert not ci.lookup()
    ci.finish()
    old = ci.head
    ci.change(file, "new")
    if file == "firmware/usb.rs":
        ci.change(file, "usb")
    ci.change()
    ci.start(PR, old)
    assert not ci.lookup()


def test_no_partial_matrix_or_untrusted_status(tmp_path):
    ci = Actions(tmp_path, "image", "platform")
    ci.start("dev")
    assert not ci.lookup()
    ci.finish()
    run = ci.run
    ci.start(PR)
    assert ci.lookup()
    merge = ci.api[f"git/commits/{ci.current}"]
    for obj, key, wrong in [
        (merge["tree"], "sha", "0" * 40), (merge["parents"][0], "sha", "1" * 40),
        (ci.api["pulls/191"], "state", "closed"), (run, "head_repository", {"id": 123}),
        (run, "path", "other.yml"), (run, "workflow_id", 9), (run, "event", PR),
        (ci.checked, "labels", ["ubuntu-24.04-arm"]), (ci.checked, "run_attempt", 2),
        (ci.checked["steps"][0], "conclusion", "skipped"), (ci.checked, "conclusion", "failure"),
        (ci.checked, "status", "in_progress"), (ci.checked, "head_sha", "f" * 40),
        (ci.checked["steps"][-1], "name", "CI evidence fabricated"),
        (ci.matrix["jobs"][-1], "name", "image (platform)"),
    ]:
        original = obj[key]
        obj[key] = wrong
        assert not ci.lookup(), key
        obj[key] = original
    ci.matrix["jobs"].pop()
    ci.matrix["total_count"] -= 1
    assert not ci.lookup()
    ci.api[ci.listing] = {}
    assert not ci.lookup()


def test_new_base_or_rewritten_history_is_not_an_incremental_update(tmp_path):
    ci = Actions(tmp_path)
    ci.start(PR)
    assert not ci.lookup()
    ci.finish()
    base, old = ci.base, ci.head
    ci.change()
    ci.base = old
    ci.start(PR, old)
    assert not ci.lookup()
    ci.base = base
    ci.git("checkout", "-q", "--detach", base)
    ci.head = ci.commit("docs/guides/device.md", "rebase")
    ci.start(PR, old)
    assert not ci.lookup()


def test_source_and_pr_must_still_be_current_at_the_end(tmp_path):
    ci = Actions(tmp_path)
    ci.start(PR)
    assert not ci.lookup()
    ci.finish()
    source = ci.run
    ci.start("main")
    assert ci.lookup()
    ci.api["actions/runs/10"] = dict(source, run_attempt=2)
    assert not ci.lookup()
    ci.api["actions/runs/10"] = source
    live = ci.api["pulls/191"]
    (ci.folder / "closed").write_text(json.dumps(dict(live, merged=False)))
    (ci.tools / "gh").write_text(
        '#!/bin/sh\ncase "$2" in */pulls/191) if test -f seen; then cat closed; exit; fi; '
        'touch seen;; esac\ncat "api/$2.json"\n'
    )
    assert not ci.lookup() and (ci.folder / "seen").exists()


def test_no_lookup_for_other_events_or_jobs(tmp_path):
    ci = Actions(tmp_path)
    ci.start("dev")
    assert not ci.lookup()
    ci.finish()
    ci.start(PR)
    assert ci.lookup()
    for var, value in [("GITHUB_RUN_ATTEMPT", "2"), ("GITHUB_EVENT_NAME", "schedule"),
                       ("GITHUB_EVENT_NAME", "workflow_dispatch"), ("GITHUB_REPOSITORY", "fork/RS-Key"),
                       ("GITHUB_WORKFLOW_SHA", "7" * 40), ("GITHUB_JOB", "clients")]:
        ci.env = {var: value}
        assert not ci.lookup() and not ci.summary
    ci.env = {}
    (ci.tools / "gh").write_text("#!/bin/sh\nexit 1\n")
    assert not ci.lookup()
    for file, jobs in [("ci", ["assurance", "docs", "miri-smoke", "flavors"])]:
        text = (ROOT / f".github/workflows/{file}.yml").read_text()
        for job in jobs:
            block = re.split(r"\n  [a-z-]+:\n", text.split(f"\n  {job}:\n", 1)[1])[0]
            assert "steps.reuse" not in block and "evidence.py" not in block


@pytest.mark.parametrize("event", ["dev", PR])
@pytest.mark.parametrize(("job", "variant"), [
    ("check", ""), ("clients", "ubuntu-24.04"), ("clients", "ubuntu-24.04-arm"),
])
def test_same_candidate_only(tmp_path, job, variant, event):
    ci = Actions(tmp_path, job, variant)
    ci.start(event)
    assert not ci.lookup()
    ci.finish()
    ci.start("dev" if event == PR else PR)
    assert ci.lookup() and "run 10, attempt 1" in ci.summary
    block = workflow(job)
    assert "needs.changes.outputs.pair" in block and "cancel-in-progress:" not in block
    assert "actions: read" in block and "pull-requests: read" in block
    assert "CI evidence ${{ steps.reuse.outputs.evidence }}" in block
    for step in ci.checked["steps"][:-1]:
        step["conclusion"] = "skipped"
        assert not ci.lookup()
        step["conclusion"] = "success"
    ci.env["ImageVersion"] = "456"
    assert not ci.lookup()
    ci.env.pop("ImageVersion")
    if job == "clients":
        assert ci.outputs["head"] == ci.head
        for field in ("CLIENT_MODE", "RUNNER_ARCH", "GUEST_INPUTS"):
            ci.env[field] = {"CLIENT_MODE": "quick", "RUNNER_ARCH": "other", "GUEST_INPUTS": "8" * 64}[field]
            assert not ci.lookup()
            del ci.env[field]
        ci.env["GUEST_INPUTS"] = ""
        assert not ci.lookup() and not ci.outputs
        del ci.env["GUEST_INPUTS"]
        ci.matrix["jobs"].pop()
        ci.matrix["total_count"] -= 1
        assert not ci.lookup()
    ci.start("main")
    # Only the host PR that ran first still has complete evidence here.
    assert ci.lookup() == (job == "check" and event == PR)
    assert "head" not in ci.outputs


@pytest.mark.parametrize(("job", "variant"), [
    ("check", ""), ("clients", "ubuntu-24.04"), ("clients", "ubuntu-24.04-arm"),
])
def test_main_checks_the_same_head_and_base(tmp_path, job, variant):
    ci = Actions(tmp_path, job, variant)
    ci.start(PR)
    assert not ci.lookup()
    ci.finish()
    tested = ci.current
    ci.start("main")
    assert ci.lookup() and ci.outputs["evidence"].split()[0] == ci.current != tested
    assert "head" not in ci.outputs and "merged PR" in ci.summary
    guard = workflow(job).split("id: reuse\n")[1].split("env:")[0]
    assert "github.ref == 'refs/heads/main'" in guard and "github.event_name == 'push'" in guard
    if job == "clients":
        assert "client_mode == 'full'" in guard
        ci.env["GUEST_INPUTS"] = "c" * 64
        assert not ci.lookup() and "head" not in ci.outputs
        ci.env["GUEST_INPUTS"] = "b" * 64
    for sha in (tested, ci.current):
        obj = ci.api["git/commits/" + sha]
        obj["parents"].reverse()
        assert not ci.lookup()
        obj["parents"].reverse()
    ci.event["before"] = ci.head
    assert not ci.lookup()
    ci.event["before"] = ci.base
    ci.runs[0]["conclusion"] = "cancelled"
    assert not ci.lookup()
    ci.runs[0].update(OK)
    assert ci.lookup()
    before = ci.head
    ci.change()
    ci.start(PR, before)
    assert not ci.lookup()


def test_reuse_never_replaces_sha_sensitive_checks():
    clients = workflow("clients")
    for step in clients.split("\n      - name: ")[1:]:
        conditional = "steps.reuse.outputs.hit" in step
        assert conditional == step.startswith(("Exercise USB/IP and usbredir", "Verify guest user verification",
                                               "Build and save the standalone", "Run every guest example"))
    assert 'nix build .#rsk-emu -o "$RUNNER_TEMP/launcher"' in clients
    assert 'git+file://$GITHUB_WORKSPACE?rev=$HEAD_SHA#rsk-emu' in clients
    assert "matrix.runner" in clients.split("concurrency:")[1].splitlines()[0]
    assert "GUEST_INPUTS: ${{ steps.guest.outputs.inputs }}" in clients
    check = workflow("check")
    assert check.count("run: nix develop -c ./scripts/check.sh") == 2
    assert "if: steps.reuse.outputs.hit != 'true'" in check
    assert "if: steps.reuse.outputs.hit == 'true'" in check
    assert check.count("RSK_HOST_EVIDENCE: ${{ steps.reuse.outputs.evidence }}") == 1


def test_guest_fingerprint_receives_the_sdk_wheel(tmp_path):
    step = workflow("clients").split("      - name: Prepare the guest VM")[1].split("\n      - name:")[0]
    script = textwrap.dedent(step.split("        run: |\n")[1])
    script = script[script.index("wheel=("):]
    for tool in ("python", "docker"):
        (tmp_path / tool).symlink_to("/usr/bin/true")
    jq = tmp_path / "jq"
    jq.write_text('#!/bin/sh\necho "$WORK/rom"\n')
    jq.chmod(0o755)
    work = tmp_path / "guest inputs"
    wheel = work / "sdk-wheel-dist" / "sdk.whl"
    wheel.parent.mkdir(parents=True)
    wheel.touch()
    (work / "rom").touch()
    (tmp_path / "tests.tar").touch()
    output = tmp_path / "out"
    env = dict(os.environ, WORK=str(work), GITHUB_OUTPUT=str(output), PATH=f"{tmp_path}:{os.environ['PATH']}")
    for present in (True, False):
        output.write_text("")
        subprocess.run(["bash", "-ec", script], cwd=tmp_path, env=env, check=True)
        if present:
            assert re.fullmatch(r"inputs=[0-9a-f]{64}\n", output.read_text())
            assert str(wheel.resolve()) in (work / "inputs").read_text()
            wheel.unlink()
        else:
            assert not output.read_text()


def test_host_receipt_limited_to_current_upstream_check(tmp_path):
    ci = Actions(tmp_path, "check")
    ci.start("dev")
    assert not ci.lookup()
    ci.finish()
    ci.start(PR)
    assert ci.lookup()
    gate = (ROOT / "scripts/check.sh").read_text()
    functions = gate[gate.index("run_tests() {"):gate.index("lock_in_sync() {")]
    script = 'set -euo pipefail\nGATE_TMP=()\n' + functions + '\nrun_tests fixture false'
    env = dict(os.environ, GITHUB_ACTIONS="true", GITHUB_JOB="check", GITHUB_REPOSITORY="RS-Key/RS-Key",
               HOST="x86_64-unknown-linux-gnu", GITHUB_SHA=ci.current, RSK_HOST_EVIDENCE=ci.outputs["evidence"])
    for override in [{}, {"GITHUB_ACTIONS": ""}, {"GITHUB_JOB": "other"}, {"HOST": "other"},
                     {"GITHUB_SHA": ci.head}, {"RSK_HOST_EVIDENCE": ""}, {"GITHUB_REPOSITORY": "fork/RS-Key"},
                     {"RSK_HOST_EVIDENCE": ci.current + " " + "c" * 64 + " 0"}]:
        result = subprocess.run(["bash", "-c", script], cwd=tmp_path, env={**env, **override})
        assert (result.returncode == 0) == (not override)


def test_two_guide_pushes_and_merge_trace_back_to_the_real_execution(tmp_path):
    ci = Actions(tmp_path, "image", "platform")
    ci.start(PR)
    assert not ci.lookup()
    ci.finish()
    for change in ("typo", "second typo"):
        old = ci.head
        ci.change(content=change)
        for event in ("dev", PR):
            ci.start(event, old)
            assert ci.lookup() and "actions/runs/10/job/" in ci.summary
            ci.finish()
    ci.start("main")
    assert ci.lookup() and "actions/runs/10/job/" in ci.summary
    ci.runs[-1]["conclusion"] = "cancelled"
    assert not ci.lookup()
