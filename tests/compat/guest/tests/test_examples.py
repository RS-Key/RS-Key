# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors

"""Check standalone examples."""

import os
import re
from pathlib import Path
import subprocess

import pytest

ROOT = Path(__file__).resolve().parents[4]


def test_standalone_examples_parse():
    for path in (ROOT / "tests/compat/guest/examples").rglob("*"):
        if path.suffix == ".py":
            compile(path.read_text(), str(path), "exec")
        elif path.suffix == ".sh":
            subprocess.run(["bash", "-n", path], check=True)


def test_guest_images_have_fixed_inputs():
    root = ROOT / "tests/compat/guest/examples"
    recipe = (root / "Dockerfile").read_text()
    stages = set()
    for line in recipe.splitlines():
        if line.startswith("FROM "):
            _, source, _, name = line.split()
            assert source in stages or re.fullmatch(r".+@sha256:[0-9a-f]{64}", source)
            stages.add(name)
    assert "--only-binary=:all: --require-hashes -r /requirements.txt" in recipe
    assert "apt-get update --error-on=any" in recipe
    for archive, suite in (("debian", "bookworm"), ("debian-security", "bookworm-security")):
        assert re.search(rf"snapshot\.debian\.org/archive/{archive}/\d{{8}}T\d{{6}}Z/ {suite} main", recipe)
        assert re.search(rf"[0-9a-f]{{64}}  %s\\n' \*_{suite}_InRelease \| sha256sum -c -", recipe)


def test_sdk_example_waits_for_a_new_hid_node(tmp_path, monkeypatch):
    import runpy
    import sys
    import time
    from unittest.mock import Mock

    hid = tmp_path / "hid"
    hid.write_text("disconnected")
    replacement = tmp_path / "new"
    replacement.write_text("connected")
    changes = iter((hid.unlink, lambda: replacement.rename(hid)))
    monkeypatch.setenv("RSK_TEST_LIVE_HID", str(hid))
    monkeypatch.setitem(sys.modules, "fido2.hid", Mock(open_device=Mock(side_effect=OSError)))
    monkeypatch.setitem(sys.modules, "fido2.ctap2", Mock())
    monkeypatch.setattr(time, "sleep", lambda _: next(changes)())
    check = runpy.run_path
    verified = []
    monkeypatch.setattr(runpy, "run_path", lambda *a, **kw: verified.append(hid.read_text()))
    check(str(ROOT / "tests/compat/guest/examples/sdk/check.py"))
    assert verified == ["connected"]


@pytest.mark.parametrize("failure", ["", "pcsc.tar", "pytest"])
def test_linux_ci_runs_standalone_examples_with_installed_sdk(tmp_path, failure):
    workflow = (ROOT / ".github/workflows/integration.yml").read_text()
    linux = workflow.partition("\n  clients:\n")[2]
    program = ROOT / "tests/compat/guest-examples.sh"
    assert """client_mode == 'quick' && '["ubuntu-24.04"]' || '["ubuntu-24.04","ubuntu-24.04-arm"]'""" in linux
    common, *full = linux.split("if: needs.changes.outputs.client_mode == 'full'")
    assert len(full) == 5
    assert "python -I -m pip install --no-index" in common and "rs_key.__file__" in common
    assert "rs-key-tests-vm" not in common and "rs-key-tests-smoke" not in common
    for cmd in ("rs-key-tests-vm", "smoke.sh", "uv_check.py", "docker build", "guest-examples.sh"):
        assert any(cmd in step for step in full)
    launcher = "$RUNNER_TEMP/launcher"
    assert f'nix build .#rsk-emu -o "{launcher}"' in linux and "rs-key-sdk^dist" in linux
    assert f'{launcher}/bin:' in linux.partition('cd "$work"')[2]
    assert "git archive HEAD:tests/compat/guest/examples" in linux
    assert "tests/compat/boards.mjs" in linux and "tests/compat/smoke.sh" in linux
    assert "host-clients" in linux and ".#typescript-rs-key-sdk" in linux
    assert 'docker build --target "$name"' in linux and 'docker save -o "$WORK/$name.tar"' in linux
    targets = "hello c-fido python-fido pcsc otp upgrade sdk"
    assert f"for name in {targets}; do" in linux
    recipe = (ROOT / "tests/compat/guest/examples/Dockerfile").read_text()
    for name in targets.split():
        assert f" AS {name}\n" in recipe
    examples = str(program.relative_to(ROOT))
    assert linux.index("[pytest]") < linux.index("docker save") < linux.index(examples)
    script = """
python() {
    echo "$@"
    [[ "$FAILED" != pytest || "$*" != *pytest* ]] || return 92
    [[ "$FAILED" != pcsc.tar || "$*" != *pcsc.tar* ]] || return 91
}
source "$1"
"""
    result = subprocess.run(["bash", "-c", script, "--", program], cwd=tmp_path,
                            env=dict(os.environ, FAILED=failure), text=True, capture_output=True)
    assert result.returncode == {"": 0, "pcsc.tar": 91, "pytest": 92}[failure], result.stderr
    if failure == "pcsc.tar":
        assert "pytest" not in result.stdout
        return
    assert "-I -m pytest -v sdk --rskey-backend=both" in result.stdout
    for name in targets.split():
        if name != "sdk":
            assert f"--docker-archive {name}.tar" in result.stdout


@pytest.mark.parametrize("session, attachment, purpose, valid", [
    ("same", 1, "hold", True),
    ("same", 2, "hold", False),
    ("other", 1, "hold", False),
    ("same", 1, "save", False),
])
def test_onboarding_replaced_by_client(session, attachment, purpose, valid):
    import runpy
    from types import SimpleNamespace
    from unittest.mock import Mock

    from rs_key import StaleRequest

    example = runpy.run_path(str(ROOT / "tests/compat/guest/examples/python-fido/test_uv.py"))
    key = Mock()
    key.wait_for_prompt.side_effect = [
        SimpleNamespace(session="same", attachment=1, kind="selection", request="old"),
        SimpleNamespace(session=session, attachment=attachment, kind="confirmation", purpose=purpose),
    ]
    choice = key.selection.return_value.choose
    choice.side_effect = StaleRequest("stale", "prompt changed before input")
    if valid:
        example["skip_onboarding"](key)
    else:
        with pytest.raises(StaleRequest):
            example["skip_onboarding"](key)
    choice.assert_called_once_with("skip", request="old")
