# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2027 RS-Key contributors
"""Verify one mutation shard from the preceding revision of the same upstream PR."""

import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

from evidence import PR, REPO, REPO_ID, api, candidate, command, git, one, require, sha, successful, trusted

# Only edits to existing files outside the mutation build and test inputs qualify.
UNRELATED = re.compile(
    r"(?::100644 100644 [a-f0-9]+ [a-f0-9]+ M\0(?:docs/(?:guides/)?[a-zA-Z0-9_-]+\.md"
    r"|\.github/workflows/(?:ci|integration)\.yml|scripts/tests/test_ci_evidence\.py)\0)+"
)
MISS = (KeyError, ValueError, TypeError, IndexError, OSError, subprocess.SubprocessError)


def unchanged(old, new):
    commits = git("rev-list", "--parents", "--max-count=33", f"{old}..{new}").splitlines()
    require(0 < len(commits) <= 32)
    for line in commits:
        commit, parent = line.split()
        require(commit == new)
        require(UNRELATED.fullmatch(git("diff-tree", "-r", "-z", "--raw", "--no-renames", parent, commit)))
        new = parent
    require(new == old)


def fingerprint(pr, shard, workflow):
    env = os.environ
    require(env["RUNNER_ENVIRONMENT"] == "github-hosted" and env["RUNNER_OS"] == "Linux")
    require(env["RUNNER_ARCH"] == "X64" and env["BASE"] == pr.base)
    require(re.fullmatch("[a-f0-9]{64}", env["ROSTER"]))
    # The container, its limits and the pinned Rust tools are tracked inputs.
    # Compare the selected mutants in order, including locations and duplicates.
    docker = command("docker", "info", "--format", "{{.ServerVersion}} {{.Architecture}} {{.CgroupVersion}}")
    require(re.fullmatch(r"\S+ (x86_64|amd64) [12]", docker))
    shell = command("nix", "eval", "--raw", ".#devShells.x86_64-linux.default.drvPath")
    require(shell.startswith("/nix/store/") and shell.endswith(".drv"))
    inputs = [REPO_ID, pr.number, pr.base, workflow, shard, env["ROSTER"], docker, shell]
    return hashlib.sha256(json.dumps(inputs).encode()).hexdigest()


def receipt(run, pr, shard, key, size):
    run_id = run["id"]
    page = api(f"actions/runs/{run_id}/attempts/1/jobs?per_page=100")
    jobs = page["jobs"]
    require(len(jobs) == page["total_count"])
    for name in ("changes", "baseline"):
        require(successful(one(j for j in jobs if j["name"] == name)))
    matrix = [j for j in jobs if j["name"].startswith("diff (")]
    require(len(matrix) == size and {j["name"] for j in matrix} == {f"diff ({i}/{size})" for i in range(1, size + 1)})
    row = one(j for j in matrix if j["name"] == f"diff ({shard})")
    require(successful(row) and row["run_id"] == run_id and row["run_attempt"] == 1)
    require(row["head_sha"] == run["head_sha"] and row["labels"] == ["ubuntu-latest"] and type(row["id"]) is int)
    marker = one(s for s in row["steps"] if s["name"].startswith("CI evidence "))
    _, _, tested, digest, origin = marker["name"].split()
    require(successful(marker) and digest == key and re.fullmatch("[0-9]+", origin))
    pr.check_merge(tested, run["head_sha"])
    for name in ("Select this revision's mutations in the pinned container", "Check the previous execution of this shard",
                 "mutants over the changed lines"):
        step = one(s for s in row["steps"] if s["name"] == name)
        skipped = origin != "0" and name == "mutants over the changed lines"
        require(step["number"] < marker["number"] and step["status"] == "completed")
        require(step["conclusion"] == ("skipped" if skipped else "success"))
    return row["id"], int(origin)


def previous(event, pr, here, key, shard, size):
    require(event["action"] == "synchronize" and not event.get("forced", False))
    page = api("actions/workflows/mutants.yml/runs?branch=dev&per_page=30")
    runs = [r for r in page["workflow_runs"] if r["event"] == PR]
    require(runs[0]["id"] == here["id"] and runs[1]["head_sha"] == sha(event["before"]))
    newer, origin = pr.head, None
    for run in runs[1:]:
        head = sha(run["head_sha"])
        trusted(run, "mutants", PR, head, here["workflow_id"])
        require(one(run["pull_requests"])["number"] == pr.number)
        require(run["status"] == "completed" and run["conclusion"] in ("success", "failure", "cancelled"))
        unchanged(head, newer)
        job, pointer = receipt(run, pr, shard, key, size)
        latest = api(f"actions/runs/{run['id']}")
        trusted(latest, "mutants", PR, head, here["workflow_id"])
        require(latest["id"] == run["id"] and latest["status"] == "completed" and latest["conclusion"] == run["conclusion"])
        if not pointer:
            require(origin in (None, run["id"]) and candidate(event) == pr)
            return run["id"], job
        require(origin in (None, pointer) and pointer < run["id"])
        newer, origin = head, pointer
    raise ValueError("missing original execution")


def main():
    env = os.environ
    if (env["GITHUB_REPOSITORY"] != REPO or env["GITHUB_EVENT_NAME"] != PR
            or env["GITHUB_RUN_ATTEMPT"] != "1" or env["GITHUB_JOB"] != "diff"):
        return
    try:
        event = json.loads(Path(env["GITHUB_EVENT_PATH"]).read_text())
        pr = candidate(event)
        require(not pr.main and env["GITHUB_REF"] == f"refs/pull/{pr.number}/merge")
        here = api(f"actions/runs/{int(env['GITHUB_RUN_ID'])}")
        trusted(here, "mutants", PR, pr.head, here["workflow_id"])
        require(here["id"] == int(env["GITHUB_RUN_ID"]) and type(here["workflow_id"]) is int)
        require(here["status"] in ("queued", "pending", "in_progress") and here["conclusion"] is None)
        shard = env["MUTANTS_SHARD"]
        index, size = map(int, shard.split("/"))
        require(1 <= index <= size <= 32 and shard == f"{index}/{size}")
        key = fingerprint(pr, shard, here["workflow_id"])
    except MISS as error:
        print(f"Cannot establish inputs ({type(error).__name__}). Testing all selected mutations.")
        return
    try:
        run, job = previous(event, pr, here, key, shard, size)
    except MISS as error:
        run = 0
        print(f"No equivalent execution ({type(error).__name__}). Testing shard {shard}.")
    with Path(env["GITHUB_OUTPUT"]).open("a") as out:
        print(f"evidence={pr.merge} {key} {run}", file=out)
        if run:
            link = f"https://github.com/{REPO}/actions/runs/{run}/job/{job}"
            with Path(env["GITHUB_STEP_SUMMARY"]).open("a") as summary:
                print(f"Shard {shard} passed in [run {run}, attempt 1]({link}).", file=summary)
            print("hit=true", file=out)


if __name__ == "__main__":
    main()
