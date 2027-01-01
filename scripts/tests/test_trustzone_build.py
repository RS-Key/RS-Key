# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors

"""Run the production build entry point with a recording cross toolchain."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tomllib

import pytest

ROOT = Path(__file__).resolve().parents[2]


@pytest.mark.parametrize("access,write", [(None, False), ("read", False), ("write", True), ("invalid", None)])
def test_hostile_probe_build_selects_read_or_write(tmp_path, access, write):
    binary = tmp_path / "build"
    subprocess.run(["rustc", "--edition=2024", str(ROOT / "firmware/trustzone/nonsecure/build.rs"),
                    "-o", str(binary)], check=True)
    memory = tmp_path / "ns-memory.x"
    memory.write_text("MEMORY")
    out = tmp_path / "out"
    out.mkdir()
    env = {key: value for key, value in os.environ.items() if not key.startswith("RSK_TZ_")}
    env.update(OUT_DIR=str(out), RSK_TZ_NS_MEMORY=str(memory), RSK_TZ_IMPLIB="unused.a",
               CARGO_FEATURE_TEST_HOSTILE_ACCESS="1", RSK_TZ_PROBE_ADDRESS="0x50110000")
    if access is not None:
        env["RSK_TZ_PROBE_ACCESS"] = access
    result = subprocess.run([str(binary)], env=env, text=True, capture_output=True, check=False)
    if write is None:
        assert result.returncode != 0
        assert "RSK_TZ_PROBE_ACCESS must be read or write" in result.stderr
    else:
        assert result.returncode == 0, result.stderr
        assert f"pub const PROBE_WRITE: bool = {str(write).lower()};" in (out / "probe_address.rs").read_text()


@pytest.fixture
def build(tmp_path):
    script = tmp_path / "scripts/build.sh"
    script.parent.mkdir(parents=True)
    shutil.copyfile(ROOT / "scripts/build.sh", script)
    host = tmp_path / "scripts/build"
    host.mkdir(parents=True)
    for name in ("host.rs", "compose.rs"):
        shutil.copyfile(ROOT / "scripts/build" / name, host / name)
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    tool = bin_dir / "cargo"
    tool.write_text('''#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
import json, os, pathlib, sys
args = sys.argv[1:]
with open(os.environ["BUILD_LOG"], "a") as log:
    log.write(json.dumps({"args": args, "product": os.environ.get("USB_PRODUCT"),
                         "target": os.environ.get("CARGO_TARGET_DIR"),
                         "stage": os.environ.get("RSK_TZ_STAGE"),
                         "ns_image": os.environ.get("RSK_TZ_NS_IMAGE"),
                         "env": {key: os.environ.get(key) for key in (
                             "RSK_BUILD_TEST_VALUE", "CARGO_NET_OFFLINE", "RUSTFLAGS",
                             "CARGO_ENCODED_RUSTFLAGS")}}) + "\\n")
if args[0] == "tree":
    selected = args[args.index("--features") + 1]
    print(os.environ.get("BUILD_OTP_FEATURES", "default,strict-config" if "strict-config" in selected else "default"))
    sys.exit(int(os.environ.get("BUILD_TREE_EXIT", "0")))
out = pathlib.Path(os.environ["CARGO_TARGET_DIR"])
package = args[args.index("-p") + 1]
binary = out / "thumbv8m.main-none-eabihf/release" / package
binary.parent.mkdir(parents=True, exist_ok=True)
binary.write_bytes(b"ELF")
if package == "firmware":
    pathlib.Path(os.environ["RSK_TZ_IMPLIB"]).write_bytes(b"ABI")
    pathlib.Path(os.environ["RSK_TZ_NS_MEMORY"]).write_text("MEMORY")
''')
    tool.chmod(0o755)
    tool = bin_dir / "arm-none-eabi-objcopy"
    tool.write_text('''#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
import pathlib, sys
pathlib.Path(sys.argv[-1]).write_bytes(b"IMAGE")
''')
    tool.chmod(0o755)
    nm = bin_dir / "arm-none-eabi-nm"
    nm.write_text('''#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
printf '%s\\n' '00280000 A __kvmain_start' '00400000 A __kvcnt_end'
''')
    nm.chmod(0o755)
    picotool = bin_dir / "picotool"
    picotool.write_text('''#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
import os, pathlib, sys
args = sys.argv[1:]
if args[:2] == ["partition", "create"]:
    pathlib.Path(args[3]).write_bytes(pathlib.Path(args[2]).read_bytes())
elif args[:2] == ["uf2", "convert"]:
    pathlib.Path(args[-1]).write_bytes(b"UF2:" + pathlib.Path(args[-2]).read_bytes())
    sys.exit(int(os.environ.get("BUILD_CONVERT_EXIT", "0")))
else:
    sys.exit("unexpected picotool command")
''')
    picotool.chmod(0o755)
    log = tmp_path / "build.jsonl"

    def run(*args, **knobs):
        env = {k: v for k, v in os.environ.items()
               if not k.startswith("RSK_TZ_") and k not in ("FEATURES", "CARGO_TARGET_DIR", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")}
        env.update(PATH=f"{bin_dir}:{env['PATH']}", BUILD_LOG=str(log), **knobs)
        result = subprocess.run(["bash", str(script), *args], env=env,
                                cwd=tmp_path, text=True, capture_output=True, check=False)
        calls = [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []
        return result, [call for call in calls if call["args"][0] == "build"]

    return run


def test_dependency_paths_are_remapped_in_every_link_stage(build, tmp_path):
    home = tmp_path / 'cargo "cache"'
    registry = home / "registry/src/index.crates.io-1234"
    registry.mkdir(parents=True)
    result, calls = build("--config", "build.jobs=2", CARGO_HOME=str(home))
    assert result.returncode == 0, result.stderr
    assert len(calls) == 3
    for call in calls:
        args = call["args"]
        configs = [value for key, value in zip(args, args[1:]) if key == "--config"]
        assert "build.jobs=2" in configs
        flags = [flag for value in configs if value.startswith("target.") for flag in
                 tomllib.loads(value)["target"]["thumbv8m"]["main-none-eabihf"]["rustflags"]]
        assert f"--remap-path-prefix={registry}=/registry" in flags
        assert f"--remap-path-prefix={home / 'git/checkouts'}=/git" in flags


def features(call):
    args = call["args"]
    return set(args[args.index("--features") + 1].replace(",", " ").split())


def test_composition_uses_the_desktop_build_path_for_all_tools(build, tmp_path):
    host = tmp_path / "scripts/build/host.rs"
    host.write_text(host.read_text().replace(
        'let mut cmd = Command::new("cargo");',
        'let mut cmd = Command::new("cargo"); cmd.env("PATH", env::var_os("BUILD_PATH").unwrap());',
    ))
    tools = tmp_path / "Desktop tools"
    tools.mkdir()
    for name in ("arm-none-eabi-objcopy", "arm-none-eabi-nm", "picotool"):
        wrapper = tools / name
        wrapper.write_text(f'''#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
touch "$MARKERS/{name}.ran"
exec "$FIXTURES/{name}" "$@"
''')
        wrapper.chmod(0o755)
    fixtures = tmp_path / "bin"
    result, _ = build(BUILD_PATH=f"{tools}:{fixtures}:{os.environ['PATH']}",
                      MARKERS=str(tools), FIXTURES=str(fixtures))
    assert result.returncode == 0, result.stderr
    assert {file.stem for file in tools.glob("*.ran")} == {
        "arm-none-eabi-objcopy", "arm-none-eabi-nm", "picotool",
    }


def test_features_and_env_reach_both_secure_links(build):
    product = "RS-Key $(false); literal product"
    result, calls = build("--features", "strict-config,advertise-pqc", "-F", "fips-profile",
                          FEATURES="no-touch", USB_PRODUCT=product)
    assert result.returncode == 0, result.stderr
    assert len(calls) == 3
    expected = {"strict-config", "advertise-pqc", "fips-profile", "no-touch"}
    assert features(calls[0]) == features(calls[2]) == expected
    assert all(call["product"] == product for call in calls)
    assert "strict-config" in features(calls[1])


def test_default_is_touch_enabled_with_no_test_probes(build):
    result, calls = build()
    assert result.returncode == 0, result.stderr
    assert features(calls[0]) == features(calls[2]) == set()
    assert "--features" not in calls[1]["args"]


def test_partition_table_is_the_default_and_can_be_omitted(build, tmp_path):
    result, _ = build()
    assert result.returncode == 0, result.stderr
    out = tmp_path / "target/trustzone"
    elf = out / "combined.elf"
    uf2 = out / "combined.uf2"
    table = json.loads(elf.read_bytes())
    firmware, store = table["partitions"]
    assert firmware["size"] == store["start"] == 0x280000
    assert store["size"] == 0x180000
    assert store["permissions"] == {"secure": "rw", "nonsecure": "", "bootloader": ""}
    assert table["unpartitioned"]["permissions"]["bootloader"] == "rw"
    assert uf2.read_bytes() == b"UF2:" + elf.read_bytes()

    result, _ = build("--no-partition-table")
    assert result.returncode == 0, result.stderr
    assert elf.read_bytes() == b"ELF"
    assert uf2.read_bytes() == b"UF2:ELF"


def test_failed_conversion_preserves_the_previous_output_pair(build, tmp_path):
    result, _ = build()
    assert result.returncode == 0, result.stderr
    out = tmp_path / "target/trustzone"
    outputs = [out / "combined.elf", out / "combined.uf2"]
    previous = [path.read_bytes() for path in outputs]

    result, _ = build("--no-partition-table", BUILD_CONVERT_EXIT="1")
    assert result.returncode != 0
    assert [path.read_bytes() for path in outputs] == previous


@pytest.mark.parametrize("selected", ["strict-config\tadvertise-pqc", "no-touch\nstrict-config"])
def test_cargo_whitespace_feature_lists_keep_ns_policy(build, selected):
    result, calls = build(FEATURES=selected)
    assert result.returncode == 0, result.stderr
    assert "strict-config" in features(calls[1])


@pytest.mark.parametrize("alias", ["firmware", "rsk-otp", "rsk-device", "rsk-display"])
def test_dependency_feature_aliases_keep_ns_transport_policy(build, alias):
    result, calls = build("--features", f"{alias}/strict-config")
    assert result.returncode == 0, result.stderr
    assert features(calls[0]) == features(calls[2]) == {f"{alias}/strict-config"}
    assert features(calls[1]) == {"strict-config"}


@pytest.mark.parametrize("enabled", [False, True])
def test_optional_dependency_policy_uses_cargos_resolved_features(build, enabled):
    selected = "rsk-display?/strict-config" + (",display" if enabled else "")
    resolved = "default,strict-config" if enabled else "default"
    result, calls = build("-F", selected, BUILD_OTP_FEATURES=resolved)
    assert result.returncode == 0, result.stderr
    assert ("--features" in calls[1]["args"]) == enabled
    if enabled:
        assert features(calls[1]) == {"strict-config"}


def test_feature_resolution_shares_configs_target_and_defaults(build, tmp_path):
    result, calls = build("--config=net.retry=3", "--offline", "--frozen",
                          "--no-default-features", "-Fstrict-config")
    assert result.returncode == 0, result.stderr
    all_calls = [json.loads(line) for line in (tmp_path / "build.jsonl").read_text().splitlines()]
    query, = [call for call in all_calls if call["args"][0] == "tree"]
    args = query["args"]
    assert features(query) == features(calls[0])
    assert args[args.index("--config") + 1] == "net.retry=3"
    assert args[args.index("--target") + 1] == "thumbv8m.main-none-eabihf"
    assert args[args.index("--invert") + 1] == "rsk-otp"
    assert args[args.index("--edges") + 1] == "normal,build"
    assert all(flag in args for flag in ("--offline", "--frozen", "--locked", "--no-default-features"))


def test_failed_feature_resolution_stops_before_nonsecure_link(build):
    result, calls = build(BUILD_TREE_EXIT="1")
    assert result.returncode != 0
    assert len(calls) == 1


def test_existing_test_env_is_supported_and_probes_compose(build):
    result, calls = build(RSK_TZ_NO_TOUCH="1", RSK_TZ_DISPLAY="1",
                          RSK_TZ_GATEWAY_PROBES="1", RSK_TZ_PROBE_ADDRESS="0x50110000")
    assert result.returncode == 0, result.stderr
    assert features(calls[0]) == features(calls[2]) == {"no-touch", "display"}
    assert features(calls[1]) == {"test-gateway-probes", "test-hostile-access"}


def test_cargo_options_and_arbitrary_environment_reach_all_stages(build):
    config = 'env.BUILD_LABEL = "literal $(false); label"'
    knobs = {"RSK_BUILD_TEST_VALUE": "a b; $(false)\nnext", "CARGO_NET_OFFLINE": "true",
             "RUSTFLAGS": "--cfg custom_build", "CARGO_ENCODED_RUSTFLAGS": "--cfg\x1fcustom_build"}
    options = ["--config", config, "--config=net.retry=3", "--jobs", "2", "--offline",
               "--frozen", "-vv", "--color=never"]
    result, calls = build(*options, **knobs)
    assert result.returncode == 0, result.stderr
    assert len(calls) == 3
    for call in calls:
        assert all(call["env"].get(k) == v for k, v in knobs.items())
        assert call["args"][call["args"].index("--target") + 1] == "thumbv8m.main-none-eabihf"
        assert all(option in call["args"] for option in options if not option.startswith("--config="))
        assert "net.retry=3" in call["args"]
        assert call["args"][call["args"].index("--target-dir") + 1] == call["target"]


@pytest.mark.parametrize("source", ["cli", "cargo_env", "out_env"])
def test_relative_output_paths_are_absolute_and_keep_worlds_separate(build, source):
    args, knobs = (), {}
    if source == "cli":
        args = ("--target-dir", "build files")
        knobs = {"CARGO_TARGET_DIR": "ignored cargo", "RSK_TZ_OUT": "ignored out"}
    elif source == "cargo_env":
        knobs = {"CARGO_TARGET_DIR": "build files"}
    else:
        knobs = {"RSK_TZ_OUT": "build files", "CARGO_TARGET_DIR": "ignored cargo"}
    result, calls = build(*args, **knobs)
    assert result.returncode == 0, result.stderr
    assert len(calls) == 3
    secure = Path(calls[0]["target"])
    assert secure.is_absolute() and secure.name == "secure"
    assert secure == Path(calls[2]["target"])
    assert Path(calls[1]["target"]) == secure.parent / "nonsecure"
    assert "build files" in secure.parts
    assert (secure.parent / "combined.elf").exists()
    assert (secure.parent / "combined.uf2").exists()
    assert Path(calls[2]["ns_image"]).is_absolute()


def test_attached_features_and_defaults_are_forwarded(build):
    result, calls = build("-Fstrict-config", "--features=strong-pin", "--no-default-features")
    assert result.returncode == 0, result.stderr
    assert features(calls[0]) == features(calls[2]) == {"strict-config", "strong-pin"}
    assert features(calls[1]) == {"strict-config"}
    assert all("--no-default-features" in call["args"] for call in calls)


def test_help_does_not_start_a_build(build):
    result, calls = build("--help")
    assert result.returncode == 0 and not calls
    assert "--features" in result.stdout and "CARGO_TARGET_DIR" in result.stdout


def test_config_file_paths_follow_the_caller_and_stage_vars_are_owned(build, tmp_path):
    config = tmp_path / "config files/local.toml"
    config.parent.mkdir()
    config.write_text("[net]\noffline = true\n")
    result, calls = build("--config", "config files/local.toml", RSK_TZ_STAGE="bogus",
                          RSK_TZ_NS_IMAGE="stale.bin", CARGO_BUILD_TARGET="wrong")
    assert result.returncode == 0, result.stderr
    assert all(str(config) in call["args"] for call in calls)
    assert calls[0]["ns_image"] is None and calls[1]["ns_image"] is None
    assert [call["stage"] for call in calls] == ["import", None, "final"]


@pytest.mark.parametrize("args", [
    ("--features",), ("--features=",), ("--target", "wrong"), ("--all-features",),
    ("--target-dir",), ("--target-dir=",), ("--config",), ("--config=",),
    ("--jobs",), ("--profile", "dev"), ("-p", "firmware"), ("--workspace",),
    ("--manifest-path", "Cargo.toml"), ("--bin", "firmware"), ("--unknown",),
])
def test_invalid_arguments_fail_before_compilation(build, args):
    result, calls = build(*args)
    assert result.returncode != 0
    assert calls == []


@pytest.mark.parametrize("args,knobs", [
    ((), {}),
    (("--no-default-features",), {"RSK_TRUSTZONE_PROTOTYPE": "0"}),
    (("--features=",), {}),
])
def test_no_feature_or_old_env_can_select_a_monolithic_build(build, args, knobs):
    result, calls = build(*args, **knobs)
    if "--features=" in args:
        assert result.returncode != 0 and not calls
        return
    assert result.returncode == 0, result.stderr
    assert [call["args"][call["args"].index("-p") + 1] for call in calls] == [
        "firmware", "firmware-ns", "firmware",
    ]
    assert calls[0]["stage"] == "import" and calls[0]["ns_image"] is None
    assert calls[2]["stage"] == "final" and calls[2]["ns_image"].endswith("nonsecure.bin")


@pytest.fixture(scope="module")
def firmware_build_script(tmp_path_factory):
    out = tmp_path_factory.mktemp("firmware-build-script") / "build"
    subprocess.run(["rustc", "--edition=2024", str(ROOT / "firmware/build.rs"), "-o", str(out)],
                   check=True, capture_output=True, text=True)
    return out


@pytest.fixture(scope="module")
def version_build_script(tmp_path_factory):
    out = tmp_path_factory.mktemp("version-build-script") / "build"
    subprocess.run(["rustc", "--edition=2024", ROOT / "crates/rsk-sdk/build.rs", "-o", out],
                   check=True)
    return out


def resolve_knobs(script, out, error=None, **settings):
    env = {"PATH": os.environ["PATH"], "OUT_DIR": str(out), "RSK_TZ_STAGE": "import",
           "RSK_TZ_IMPLIB": str(out / "import"), "RSK_TZ_SECURE_MEMORY": str(out / "memory"),
           "RSK_TZ_NS_MEMORY": str(out / "ns-memory")}
    result = subprocess.run([script], cwd=ROOT / "firmware", env={**env, **settings},
                            capture_output=True, text=True)
    if error is not None:
        assert result.returncode != 0 and error in result.stderr, result.stderr
        return {}
    assert result.returncode == 0, result.stderr
    lines = result.stdout.splitlines()
    for setting in settings:
        assert f"cargo:rerun-if-env-changed={setting}" in lines
    return dict(line.removeprefix("cargo:rustc-env=").split("=", 1)
                for line in lines if line.startswith("cargo:rustc-env="))


@pytest.mark.parametrize("preset,vid,pid", [
    (None, 0x1209, 0xF1D2), ("RSKey", 0x1209, 0xF1D2),
    ("Yubikey5", 0x1050, 0x0407), ("YubikeyNeo", 0x1050, 0x0116),
    ("YubiHSM", 0x1050, 0x0030), ("NitroHSM", 0x20A0, 0x4230),
    ("NitroFIDO2", 0x20A0, 0x42B1), ("NitroStart", 0x20A0, 0x4211),
    ("NitroPro", 0x20A0, 0x4108), ("Nitro3", 0x20A0, 0x42B2),
    ("Gnuk", 0x234B, 0x0000), ("GnuPG", 0x1209, 0x2440),
    ("Pico", 0x2E8A, 0x10FD), ("Dev", 0xFEFF, 0xFCFD),
])
def test_knob_presets(firmware_build_script, tmp_path, preset, vid, pid):
    knobs = {} if preset is None else {"VIDPID": preset}
    output = resolve_knobs(firmware_build_script, tmp_path, **knobs)
    assert (output["PK_USB_VID"], output["PK_USB_PID"]) == (str(vid), str(pid))
    assert output["PK_USB_MANUFACTURER"] == ("Yubico" if vid == 0x1050 else "RS-Key")
    product = "YubiKey RSK OTP+FIDO+CCID" if vid == 0x1050 else "RS-Key Security Key"
    assert output["PK_USB_PRODUCT"] == product
    assert output["PK_XOSC_DELAY_MULT"] == "128"
    assert not {"PK_FAKE_MKEK", "PK_FAKE_DEVK"} & output.keys()


def test_knob_overrides_follow_the_effective_vid(firmware_build_script, tmp_path):
    output = resolve_knobs(firmware_build_script, tmp_path, VIDPID="Dev",
                           USB_VID="0x1050", USB_PID="65535", XOSC_DELAY_MULT="512")
    assert output["PK_USB_MANUFACTURER"] == "Yubico"
    assert (output["PK_USB_VID"], output["PK_USB_PID"]) == ("4176", "65535")
    assert output["PK_XOSC_DELAY_MULT"] == "512"
    output = resolve_knobs(firmware_build_script, tmp_path, VIDPID="Yubikey5", USB_VID="0",
                           USB_MANUFACTURER="Lab", USB_PRODUCT="Test", XOSC_DELAY_MULT="1024",
                           FAKE_DEVK="CD" * 32, FAKE_MKEK="AB" * 32)
    assert output["PK_USB_MANUFACTURER"] == "Lab" and output["PK_USB_PRODUCT"] == "Test"
    assert output["PK_FAKE_MKEK"] == "ab" * 32 and output["PK_FAKE_DEVK"] == "cd" * 32
    assert output["PK_XOSC_DELAY_MULT"] == "1024"


@pytest.mark.parametrize("name,value,error", [
    ("VIDPID", "unknown", "unknown VIDPID preset"),
    ("USB_VID", "-1", "decimal number"), ("USB_PID", "0x10000", "exceeds 16 bits"),
    ("XOSC_DELAY_MULT", "0", "out of range"), ("XOSC_DELAY_MULT", "1025", "out of range"),
    ("FAKE_MKEK", "a" * 63, "exactly 64 hex"), ("FAKE_DEVK", "gg" * 32, "exactly 64 hex"),
])
def test_knob_invalid_inputs(firmware_build_script, tmp_path, name, value, error):
    resolve_knobs(firmware_build_script, tmp_path, error, **{name: value})


@pytest.mark.parametrize("version,expected", [
    (None, ("0", "5", "3")), ("1", ("1", "0", "0")), ("1.4", ("1", "4", "0")),
    ("1.4.0", ("1", "4", "0")), ("0.255.7", ("0", "255", "7")),
])
def test_knob_version(version_build_script, tmp_path, version, expected):
    options = {} if version is None else {"FW_VERSION": version}
    output = resolve_knobs(version_build_script, tmp_path, **options)
    fields = ("MAJOR", "MINOR", "PATCH")
    assert tuple(output["PK_FW_VERSION_" + k] for k in fields) == expected
    assert tuple(output["PK_BUILD_VERSION_" + k] for k in fields) == ("0", "5", "3")


def test_release_version_matches_both_metadata_statements(version_build_script, tmp_path):
    output = resolve_knobs(version_build_script, tmp_path)
    version = bytes(int(output["PK_FW_VERSION_" + k]) for k in ("MAJOR", "MINOR", "PATCH"))
    release = next(line for line in (ROOT / "CHANGELOG.md").read_text().splitlines()
                   if line.startswith("## [") and line[4:5].isdigit())
    assert release.startswith("## [" + ".".join(map(str, version)) + "]")
    packed = int.from_bytes(b"\x01" + version, "big")
    for profile in ("rs-key", "rs-key.conformance"):
        statement = json.loads((ROOT / f"metadata/{profile}.metadata.json").read_text())
        assert statement["aaguid"] == "2479c7bf-6b30-5683-9ec8-0e8171a918b7"
        assert statement["authenticatorVersion"] == packed
        assert statement["authenticatorGetInfo"]["firmwareVersion"] == packed


def test_knob_invalid_version(version_build_script, tmp_path):
    resolve_knobs(version_build_script, tmp_path, "0..=255", FW_VERSION="256.0")
    resolve_knobs(version_build_script, tmp_path, "must be X", FW_VERSION="1.2.3.4")


@pytest.mark.parametrize("knobs,expected", [
    ({}, "RS-Key requires Secure + Non-secure firmware"),
    ({"RSK_TRUSTZONE_PROTOTYPE": "0"}, "RS-Key requires Secure + Non-secure firmware"),
    ({"RSK_TRUSTZONE_PROTOTYPE": "1"}, "RS-Key requires Secure + Non-secure firmware"),
    ({"RSK_TZ_STAGE": "legacy"}, "RS-Key requires Secure + Non-secure firmware"),
    ({"RSK_TZ_STAGE": "final"}, "final TrustZone stage requires RSK_TZ_NS_IMAGE"),
    ({"RSK_TZ_STAGE": "import", "RSK_TZ_NS_IMAGE": "stale.bin"},
     "import-library stage must not embed a Non-secure image"),
])
def test_firmware_build_entry_refuses_missing_or_invalid_composition(firmware_build_script, knobs, expected):
    env = {k: v for k, v in os.environ.items() if not k.startswith("RSK_TZ_")}
    env.update(knobs)
    result = subprocess.run([str(firmware_build_script)], env=env, cwd=ROOT / "firmware",
                            capture_output=True, text=True, check=False)
    assert result.returncode != 0
    assert expected in result.stderr


@pytest.mark.parametrize("size", [0, 7, 65537])
def test_final_build_rejects_incomplete_or_oversized_ns(firmware_build_script, tmp_path, size):
    image = tmp_path / "ns.bin"
    image.write_bytes(bytes(size))
    env = dict(os.environ, RSK_TZ_STAGE="final", RSK_TZ_NS_IMAGE=str(image))
    result = subprocess.run([str(firmware_build_script)], env=env, cwd=ROOT / "firmware",
                            capture_output=True, text=True, check=False)
    assert result.returncode != 0 and "invalid Non-secure image size" in result.stderr
