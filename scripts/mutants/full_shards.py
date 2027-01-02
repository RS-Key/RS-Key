# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
"""Balance full mutation jobs without splitting a baseline name."""

from collections import Counter, defaultdict
import json
from pathlib import Path
import sys

FIDO = "crates/rsk-fido/"
PROFILES = 5  # default and four extra profiles in mutants-nextest.sh


def groups(rows):
    # A diff selects whole lines. A baseline entry counts all occurrences of
    # one name in a file. Join both kinds of overlap before assigning a job.
    blocks = []
    for name, end in sorted(rows):
        _, first, _, mutation = name.split(":", 3)
        if not 1 <= int(first) <= end:
            sys.exit(f"Invalid FIDO mutation span for {name}")
        lines = set(range(int(first), end + 1))
        names = {mutation.rstrip()}
        members = [name]
        for block in blocks.copy():
            if lines & block[0] or names & block[1]:
                blocks.remove(block)
                lines.update(block[0])
                names.update(block[1])
                members.extend(block[2])
        blocks.append((lines, names, members))
    return [(lines, members) for lines, _, members in blocks]


def plan(roster, spans, count):
    files = defaultdict(list)
    for name in roster:
        files[name.split(":", 1)[0]].append(name)
    parts = defaultdict(list)
    for row in spans:
        name = row["name"]
        parts[name.split(":", 1)[0]].append((name, row["span"]["end"]["line"]))
    fido = Counter(n for n in roster if n.startswith(FIDO))
    if count > 1 and Counter(row["name"] for row in spans) != fido:
        sys.exit("FIDO mutation spans differ from the full roster")
    work = []
    for path in sorted(files):
        if path in parts:
            for lines, rows in groups(parts[path]):
                work.append((PROFILES * len(rows), path, lines, rows))
        else:
            work.append((len(files[path]), path, None, files[path]))
    loads = [0] * count
    shards = [[] for _ in loads]
    for cost, path, lines, rows in sorted(work, key=lambda x: -x[0]):
        index = min(range(count), key=loads.__getitem__)
        shards[index].append((path, lines, rows))
        loads[index] += cost
    return shards


def selection(shard, out):
    paths = defaultdict(set)
    expected = []
    for path, lines, rows in shard:
        paths[path].update(lines or ())
        expected.extend(rows)
    (out / "files").write_text("".join(f"{p}\n" for p in paths))
    (out / "expected").write_text("".join(f"{n}\n" for n in sorted(expected)))
    if not any(paths.values()):
        return
    # cargo-mutants applies --in-diff to every selected file, including
    # whole files. Each added line must match the checkout byte for byte.
    with (out / "lines.diff").open("w") as patch:
        for path, selected in paths.items():
            source = Path(path).read_text().splitlines()
            print(f"--- a/{path}\n+++ b/{path}", file=patch)
            for added, line in enumerate(sorted(selected) or range(1, len(source) + 1)):
                print(f"@@ -{line - added - 1},0 +{line},1 @@\n+{source[line-1]}", file=patch)


def main():
    out, index, total = sys.argv[1:]
    out = Path(out)
    roster = (out / "list").read_text().splitlines()
    spans = json.loads((out / "spans.json").read_text())
    selection(plan(roster, spans, int(total))[int(index) - 1], out)


if __name__ == "__main__":
    main()
