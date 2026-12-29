#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors

# Build smokes for the compile-time env knobs (docs/build.md).
#
# Nothing else in the tree builds a `VIDPID=` or an `XOSC_DELAY_MULT=`, so
# without these a wrong value in the docs — the value a user gets by following
# them — reaches that user uncaught.
#
# Group presets so the five jobs can share the 20 hosted runners with the
# firmware matrix and the other checks.
set -euo pipefail
cd "$(dirname "$0")/../.."

# NOT `GROUPS`: bash owns that name (the caller's gid list) and silently
# discards the assignment, so `echo "$GROUPS"` printed a group id.
KNOB_GROUPS="vidpid-1 vidpid-2 vidpid-3 identity misc"

build() { # <label> <env…> -- <cargo args…>
  local label="$1"
  shift
  echo "::group::$label"
  env "$@" bash scripts/build.sh
  echo "::endgroup::"
}

vidpid() {
  for preset in "$@"; do
    build "VIDPID=$preset" "VIDPID=$preset"
  done
}

check_identity() {
  # The default build must bake THIS project's identity and the Yubico one must
  # be opt-in: the vendor-mimicking ids are local interop only and never ship as
  # a default. build.rs writes what it chose to `output`, which is where a swap
  # would show up.
  local o=target/trustzone/secure/thumbv8m.main-none-eabihf/release/build/firmware-*/output
  CARGO_TARGET_DIR=target/trustzone/secure cargo clean -p firmware
  bash scripts/build.sh >/dev/null
  # shellcheck disable=SC2086 # the glob is the point: one build dir, unknown hash
  grep -qx "cargo:rustc-env=PK_USB_VID=4617" $o
  # shellcheck disable=SC2086
  grep -qx "cargo:rustc-env=PK_USB_PID=61906" $o
  # shellcheck disable=SC2086
  grep -qx "cargo:rustc-env=PK_USB_MANUFACTURER=RS-Key" $o
  # shellcheck disable=SC2086
  grep -qx "cargo:rustc-env=PK_USB_PRODUCT=RS-Key Security Key" $o
  env VIDPID=Yubikey5 bash scripts/build.sh >/dev/null
  # shellcheck disable=SC2086
  grep -qx "cargo:rustc-env=PK_USB_VID=4176" $o
  # shellcheck disable=SC2086
  grep -qx "cargo:rustc-env=PK_USB_PID=1031" $o
  # shellcheck disable=SC2086
  grep -qx "cargo:rustc-env=PK_USB_MANUFACTURER=Yubico" $o
  # shellcheck disable=SC2086
  grep -qx "cargo:rustc-env=PK_USB_PRODUCT=YubiKey RSK OTP+FIDO+CCID" $o
  echo "default = RS-Key identity, Yubikey5 = Yubico identity: OK"
}

misc() {
  build "FW_VERSION + masquerade preset (the docs example)" \
    VIDPID=NitroFIDO2 FW_VERSION=1.4.0
  build "hardened XOSC startup delay" XOSC_DELAY_MULT=512
  build "FAKE_MKEK / FAKE_DEVK test build" \
    FAKE_MKEK=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa \
    FAKE_DEVK=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
}

case "${1:-}" in
  # The presets docs/build.md lists, split three ways. Keep every preset in
  # exactly one group — a dropped one is a smoke nobody runs.
  vidpid-1) vidpid RSKey Yubikey5 YubikeyNeo YubiHSM NitroHSM ;;
  vidpid-2) vidpid NitroFIDO2 NitroStart NitroPro Nitro3 Gnuk ;;
  vidpid-3) vidpid GnuPG Pico Dev ;;
  quick|identity)
    knob_tmp=$(mktemp -d)
    trap 'rm -rf -- "$knob_tmp"' EXIT
    python -m pytest -q scripts/tests/test_trustzone_build.py -k test_knob_ --basetemp="$knob_tmp/knobs"
    check_identity
    if [[ "$1" == identity ]]; then
      build "raw USB_VID/USB_PID override" VIDPID=Dev USB_VID=0xFEFF USB_PID=0x0001
    fi
    ;;
  misc) misc ;;
  --groups) echo "$KNOB_GROUPS" ;;
  --self-test)
    wf=.github/workflows/ci.yml
    grep -Fqx '        group: ${{ fromJSON(needs.changes.outputs.knob_groups) }}' "$wf"
    for pair in 'firmware/build.rs:full' 'crates/rsk-led/src/lib.rs:quick' 'README.md:off'; do
      scope=$(echo "${pair%:*}" | ./scripts/ci/ci-scope.sh)
      grep -qx "knobs=${pair#*:}" <<<"$scope"
      selected=$(sed -n 's/^knob_groups=//p' <<<"$scope")
      case "${pair#*:}" in
        full) expected=$KNOB_GROUPS ;;
        quick) expected=quick ;;
        off) expected="" ;;
      esac
      [[ "$(tr -d '[]"' <<<"$selected" | tr ',' ' ')" == "$expected" ]]
      grep -Fq "'$selected'" "$wf"
    done
    echo "ci-knobs: groups match the workflow matrix"
    ;;
  *)
    echo "usage: $0 <quick|${KNOB_GROUPS// /|}>" >&2
    exit 2
    ;;
esac
