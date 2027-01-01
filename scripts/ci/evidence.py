# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
"""Reuse a completed Actions job only within one upstream dev -> main PR."""

from dataclasses import dataclass
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

REPO = "RS-Key/RS-Key"
REPO_ID = 1266469959
PR = "pull_request"
DEV = "refs/heads/dev"
MAIN = "refs/heads/main"
IMAGES = ("platform", "operations-core", "rsa-piv-4096", "rsa-openpgp", "rsa-openpgp-4096")
KNOBS = ("vidpid-1", "vidpid-2", "vidpid-3", "identity", "misc")
CLIENTS = {"ubuntu-24.04": "X64", "ubuntu-24.04-arm": "ARM64"}
TESTS = {
    "check": "Run check.sh including host tests",
    "clients": "Exercise USB/IP and usbredir in the guest",
    "usb": "the suites that need a real USB stack, in a QEMU guest",
    "sockets": "Test this firmware over sockets",
    "image": "run the firmware image suite",
    "proofs": "prove the fast tier",
    "knob-builds": "knobs ({})",
}


def require(ok):
    if not ok:
        raise ValueError("no equivalent run")


def one(items):
    result, = items
    return result


def sha(value):
    require(re.fullmatch("[0-9a-f]{40}", value))
    return value


def command(*args):
    return subprocess.check_output(args, timeout=10, text=True, stderr=subprocess.PIPE).rstrip("\n")


def api(path):
    return json.loads(command("gh", "api", f"repos/{REPO}/{path}"))


def git(*args):
    return command("git", *args)


def tree(commit):
    return git("rev-parse", sha(commit) + "^{tree}")


def guides_only(old, new):
    # Check every push, including code changed and then reverted between two
    # runs. No rename, mode change, symlink, merge or missing parent qualifies.
    require(git("merge-base", old, new) == old)
    commits = git("rev-list", "--parents", "--max-count=33", f"{old}..{new}").splitlines()
    require(0 < len(commits) <= 32)
    for line in commits:
        commit, parent = line.split()
        paths = git("diff-tree", "-r", "-z", "--raw", "--no-renames", parent, commit)
        require(re.fullmatch(
            r"(?::100644 100644 [a-f0-9]+ [a-f0-9]+ M\0docs/guides/[a-zA-Z0-9_-]+\.md\0)+", paths,
        ))


@dataclass(frozen=True)
class Candidate:
    number: int
    base: str
    head: str
    merge: str
    main: bool

    def check_merge(self, tested, head):
        commit = api(f"git/commits/{sha(tested)}")
        require(commit["sha"] == tested and commit["tree"]["sha"] == tree(head))
        require([p["sha"] for p in commit["parents"]] == [self.base, head])


def candidate(event):
    ref = os.environ["GITHUB_REF"]
    current = sha(os.environ["GITHUB_SHA"])
    require(git("rev-parse", "HEAD") == current == os.environ["GITHUB_WORKFLOW_SHA"])
    require(not git("status", "--porcelain", "--untracked-files=no"))
    if ref == MAIN:
        require(not event["forced"] and event["after"] == current)
        number = one(p["number"] for p in api(f"commits/{current}/pulls")
                     if p["merge_commit_sha"] == current)
    elif ref == DEV:
        require(not event["forced"] and event["after"] == current)
        number = one(api("pulls?state=open&head=RS-Key:dev&base=main"))["number"]
    else:
        number = event["number"]
        require(event["action"] in ("opened", "synchronize") and ref == f"refs/pull/{number}/merge")
    require(isinstance(number, int) and number > 0)
    live = api(f"pulls/{number}")
    base, head = live["base"], live["head"]
    require(live["number"] == number and (base["ref"], head["ref"]) == ("main", "dev"))
    require(base["repo"]["id"] == head["repo"]["id"] == REPO_ID)
    merge = sha(live["merge_commit_sha"])
    result = Candidate(number, sha(base["sha"]), sha(head["sha"]), merge, ref == MAIN)
    require(current == (result.head if ref == DEV else merge))
    require(live["merged"] == result.main and live["state"] == ("closed" if result.main else "open"))
    if result.main:
        require(event["before"] == result.base)
    elif ref != DEV:
        pull = event["pull_request"]
        require(pull["base"]["sha"] == result.base and pull["head"]["sha"] == result.head)
        require(pull["head"]["repo"]["id"] == REPO_ID)
    result.check_merge(merge, result.head)
    return result


def kani_bundle(version):
    root = Path.home() / ".kani" / f"kani-{version}"
    digest = hashlib.sha256((root / "rust-toolchain-version").read_bytes())
    for name in ("cbmc", "kani-compiler", "kani-driver", "goto-instrument", "kissat"):
        with (root / "bin" / name).open("rb") as binary:
            digest.update(hashlib.file_digest(binary, "sha256").digest())
    return digest.hexdigest()


@dataclass(frozen=True)
class Row:
    job: str
    variant: str

    @property
    def workflow(self):
        return "ci" if self.job in ("check", "proofs", "knob-builds") else "integration"

    @property
    def same_head(self):
        return self.job in ("check", "clients")

    @property
    def name(self):
        return self.job if not self.variant else f"{self.job} ({self.variant})"

    def matrix(self):
        require(self.job in TESTS)
        if self.job == "image":
            variants = IMAGES
        elif self.job == "clients":
            variants = CLIENTS
        elif self.job == "knob-builds":
            variants = ("quick",) if self.variant == "quick" else KNOBS
        else:
            variants = ("",)
        require(self.variant in variants)
        return {Row(self.job, variant).name for variant in variants}

    def fingerprint(self, pr, workflow_id):
        # The checked trees are compared separately. They include both locks,
        # all build inputs, suite definitions and the workflow itself.
        self.matrix()
        env = os.environ
        tools = [env[name] for name in ("RUNNER_OS", "RUNNER_ARCH", "ImageOS", "ImageVersion")]
        arch = CLIENTS[self.variant] if self.job == "clients" else "X64"
        require(all(tools) and tools[:2] == ["Linux", arch] and env["RUNNER_ENVIRONMENT"] == "github-hosted")
        tools.append(command("uname", "-r"))
        if self.job == "proofs":
            require(env["STATE"] in ("true", "false"))
            tools.extend([env["STATE"], env["KANI_VERSION"], command("cargo", "kani", "--version"),
                          command("rustc", "-vV"), kani_bundle(env["KANI_VERSION"])])
        else:
            tools.append(command("nix", "--version"))
        if self.job == "clients":
            require(env["CLIENT_MODE"] == "full" and re.fullmatch("[0-9a-f]{64}", env["GUEST_INPUTS"]))
            tools.append(env["GUEST_INPUTS"])
        if self.job == "check":
            require(env["HOST_TARGET"] == "x86_64-unknown-linux-gnu")
            tools.append(env["HOST_TARGET"])
        if self.same_head:
            inputs = [pr.head, tree(pr.head)]
        else:
            inputs = git("ls-files", "-sz", "--", ".", ":(exclude)docs/guides/*.md")
        require(inputs)
        data = [REPO_ID, pr.number, pr.base, workflow_id, self.name, tools, inputs]
        return hashlib.sha256(json.dumps(data).encode()).hexdigest()


def trusted(run, workflow, event, head, workflow_id):
    require(run["repository"]["id"] == run["head_repository"]["id"] == REPO_ID)
    require(run["path"] == f".github/workflows/{workflow}.yml" and run["workflow_id"] == workflow_id)
    require(run["event"] == event and run["head_branch"] == "dev" and run["head_sha"] == head)
    require(run["run_attempt"] == 1 and type(run["id"]) is int)


def successful(item):
    return item["status"] == "completed" and item["conclusion"] == "success"


def checked_row(run, row, key, pr, previous):
    run_id = run["id"]
    response = api(f"actions/runs/{run_id}/attempts/1/jobs?per_page=100")
    jobs = response["jobs"]
    require(len(jobs) == response["total_count"])
    matrix = [j for j in jobs if j["name"].split(" (")[0] == row.job]
    require(len(matrix) == len(row.matrix()) and {j["name"] for j in matrix} == row.matrix())
    job = one(j for j in matrix if j["name"] == row.name)
    require(job["run_id"] == run_id and job["run_attempt"] == 1 and job["head_sha"] == run["head_sha"])
    label = row.variant if row.job == "clients" else "ubuntu-latest"
    require(job["labels"] == [label] and successful(job) and type(job["id"]) is int)
    require(all(j["conclusion"] in (None, "success") for j in matrix))
    require(successful(one(j for j in jobs if j["name"] == "changes")))
    steps = job["steps"]
    marker = one(s for s in steps if s["name"].startswith("CI evidence "))
    require(successful(marker))
    _, _, tested, fingerprint, source = marker["name"].split()
    require(key == fingerprint and re.fullmatch(r"[0-9]+", source))
    if run["event"] == PR:
        if not (pr.main or previous):
            require(tested == pr.merge)
        pr.check_merge(tested, run["head_sha"])
    else:
        require(tested == run["head_sha"])
    commands = [TESTS[row.job].format(row.variant)]
    if row.job == "clients":
        commands.extend(["Verify guest user verification", "Build and save the standalone client images",
                         "Run every guest example and the SDK tests on both backends"])
    if row.job == "proofs" and os.environ["STATE"] == "true":
        commands.append("prove the security-state crates")
    for name in commands:
        step = one(s for s in steps if s["name"] == name)
        require(step["number"] < marker["number"] and step["status"] == "completed")
        require(step["conclusion"] == ("success" if source == "0" else "skipped"))
    if row.job == "check" and source != "0":
        gate = one(s for s in steps if s["name"] == "Run check.sh with verified host tests")
        require(successful(gate) and gate["number"] < marker["number"])
    return job["id"], int(source)


def find_source(event, row, pr, key, workflow_id):
    page = api(f"actions/workflows/{row.workflow}.yml/runs?branch=dev&per_page=30")
    runs = page["workflow_runs"]
    here = int(os.environ["GITHUB_RUN_ID"])
    prior = os.environ["GITHUB_REF"] == DEV or event.get("action") == "synchronize"
    head = pr.head
    previous = False
    if prior and not row.same_head:
        # Use the immediate predecessor, never search past a red or cancelled
        # run. GitHub updates pull_requests[].head.sha on old runs.
        before = sha(event["before"])
        require(git("merge-base", before, head) == before)
        changed = git("diff", "--name-only", "--no-renames", before, head).splitlines()
        if changed and all(p.startswith("docs/guides/") for p in changed):
            guides_only(before, head)
            pulls = [r for r in runs if r["event"] == PR and r["head_sha"] != head]
            require(pulls[0]["head_sha"] == before)
            head, previous = before, True
    kind = PR if pr.main or previous or os.environ["GITHUB_REF"] == DEV else "push"

    def verify(kind, revision, expected=None):
        run = one(r for r in runs if r["event"] == kind and r["head_sha"] == revision)
        trusted(run, row.workflow, kind, revision, workflow_id)
        require(run["id"] != here and (expected is None or run["id"] == expected))
        if kind == PR:
            require(one(run["pull_requests"])["number"] == pr.number)
        job_id, source = checked_row(run, row, key, pr, previous)
        for snapshot in (run, api(f"actions/runs/{run['id']}")):
            trusted(snapshot, row.workflow, kind, revision, workflow_id)
            require(snapshot["id"] == run["id"])
            if pr.main or previous or expected is not None:
                require(successful(snapshot))
            else:
                require(successful(snapshot) or (snapshot["status"] in ("queued", "in_progress")
                                                and snapshot["conclusion"] is None))
        return run["id"], job_id, source

    run_id, job_id, source = verify(kind, head)
    if source:
        # A receipt points directly to the execution. Recheck that job and
        # the intervening PR history, never follow a chain of receipts.
        require(kind == PR and (pr.main or previous))
        origin = one(r for r in runs if r["id"] == source)
        revision = sha(origin["head_sha"])
        require(origin["event"] in (PR, "push") and source != run_id)
        if revision != head:
            require(not row.same_head)
            guides_only(revision, head)
            for run in runs:
                if run["event"] == PR and source < run["id"] < run_id:
                    require(successful(run) and run["run_attempt"] == 1)
                    require(one(run["pull_requests"])["number"] == pr.number)
        run_id, job_id, source = verify(origin["event"], revision, source)
        require(source == 0)
    require(candidate(event) == pr)
    reason = "guide edits" if previous else ("merged PR" if pr.main else "same candidate")
    return run_id, job_id, reason


def main():
    env = os.environ
    if (env["GITHUB_REPOSITORY"] != REPO or env["GITHUB_RUN_ATTEMPT"] != "1"
            or env["GITHUB_EVENT_NAME"] not in ("push", PR)):
        return
    row = Row(env["GITHUB_JOB"], env.get("VARIANT", ""))
    event = json.loads(Path(env["GITHUB_EVENT_PATH"]).read_text())
    require(event["repository"]["id"] == REPO_ID)
    require((env["GITHUB_EVENT_NAME"] == PR) == env["GITHUB_REF"].startswith("refs/pull/"))
    pr = candidate(event)
    current = api(f"actions/runs/{int(env['GITHUB_RUN_ID'])}")
    workflow_id = current["workflow_id"]
    require(current["id"] == int(env["GITHUB_RUN_ID"]) and type(workflow_id) is int)
    require(current["repository"]["id"] == current["head_repository"]["id"] == REPO_ID)
    require(current["event"] == env["GITHUB_EVENT_NAME"] and current["run_attempt"] == 1)
    require(current["head_sha"] == (pr.merge if pr.main else pr.head))
    require(current["head_branch"] == ("main" if pr.main else "dev"))
    require(current["path"] == f".github/workflows/{row.workflow}.yml")
    key = row.fingerprint(pr, workflow_id)
    origin = 0
    try:
        run_id, job_id, reason = find_source(event, row, pr, key, workflow_id)
    except (ValueError, KeyError, TypeError, IndexError, OSError, subprocess.SubprocessError) as error:
        print(f"No equivalent successful job ({type(error).__name__}). Running {row.name}.")
    else:
        link = f"https://github.com/{REPO}/actions/runs/{run_id}/job/{job_id}"
        with Path(env["GITHUB_STEP_SUMMARY"]).open("a") as summary:
            print(f"{row.name} passed in [run {run_id}, attempt 1]({link}) ({reason}).", file=summary)
        origin = run_id
    with Path(env["GITHUB_OUTPUT"]).open("a") as output:
        print(f"evidence={env['GITHUB_SHA']} {key} {origin}", file=output)
        if row.job == "clients" and not pr.main:
            print(f"head={pr.head}", file=output)
        if origin:
            print("hit=true", file=output)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, IndexError, OSError, subprocess.SubprocessError) as error:
        print(f"Cannot establish provenance ({type(error).__name__}). Running the full check.")
