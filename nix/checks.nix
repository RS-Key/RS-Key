# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
#
# `nix flake check` extras: keep the flake's own Nix formatted, and run the
# host-side cargo unit tests — the deterministic, sandbox-safe slice of
# scripts/check.sh — against the vendored deps. Run one alone with
# `nix build .#checks.<system>.<name>`.
{
  pkgs,
  toolchain,
  firmwareSrc,
  cargoDeps,
  clients,
  tuiSource,
  sdkSources,
}:
let
  hostTarget = pkgs.stdenv.hostPlatform.rust.rustcTarget;
  cliContracts = pkgs.lib.fileset.toSource {
    root = ../.;
    fileset = pkgs.lib.fileset.unions [
      ../README.md
      (pkgs.lib.fileset.fileFilter (file: file.hasExt "md") ../docs)
      ../crates/rsk-fido/src/cert.rs
      ../crates/rsk-fido/src/vendor.rs
      ../crates/rsk-fs/src/lib.rs
    ];
  };
  # Keep the CLI's fixture tests and also exercise the current firmware and TUI.
  checkedCli = clients.rsk.overrideAttrs (old: {
    checkPhase = old.checkPhase + ''

      RS_KEY_SOURCE=${cliContracts} RSK_TUI_SOURCE=${tuiSource} \
        go test -count=1 -json ./internal/rsk > "$TMPDIR/cli.json" || {
          cat "$TMPDIR/cli.json"
          exit 1
        }
      # The two TIMER plans cite this check even if the client drops or skips it.
      ${pkgs.lib.getExe pkgs.jq} -es \
        'any(.[]; .Action == "pass" and .Test == "TestAuditUptimeUsesMilliseconds")' \
        "$TMPDIR/cli.json" || { echo "Missing CLI uptime test" >&2; exit 1; }
    '';
  });
in
{
  rsk-cli = checkedCli;

  # Exercise the installed clients together, without a checkout on the import path.
  host-clients =
    pkgs.runCommand "rs-key-host-clients"
      {
        nativeBuildInputs = [
          checkedCli
          clients.rsk-tui
          (pkgs.python3.withPackages (_: [ clients.rs-key-sdk ]))
          pkgs.nodejs_24
        ];
      }
      ''
        for file in ${../tests/compat/contracts}/*.json; do
          for sdk in ${pkgs.lib.escapeShellArgs sdkSources}; do
            cmp "$file" "$sdk/contracts/$(basename "$file")"
          done
        done
        test "$(command -v rsk)" = "${checkedCli}/bin/rsk" || { echo "Another rsk shadows the Go CLI" >&2; exit 1; }
        test "$(rsk --version)" = "rsk ${clients.rsk.version}" || { echo "Go CLI version mismatch" >&2; exit 1; }
        rsk --help >/dev/null
        rsk-tui --demo --json > status.json
        python -P -c 'from rs_key import Library, Emulator'
        python -c 'import json; assert json.load(open("status.json"))["demo"]'
        ln -s ${clients.typescript-rs-key-sdk}/lib/node_modules node_modules
        node --input-type=module -e 'import {Emulator, Library} from "@rs-key/sdk"'
        test -f ${clients.rs-key-sdk.dist}/*.whl
        test -f ${clients.typescript-rs-key-sdk.dist}/*.tgz
        touch "$out"
      '';

  # The check half of `nix fmt` — fails if any tracked .nix drifts from nixfmt.
  nixfmt = pkgs.runCommand "rsk-nixfmt-check" { nativeBuildInputs = [ pkgs.nixfmt ]; } ''
    nixfmt --check ${firmwareSrc}/flake.nix ${firmwareSrc}/nix/*.nix
    touch $out
  '';

  # Host cargo unit tests over the vendored deps — offline and pure. Matches
  # check.sh's profile (default `test`, not --release) so it stays quick, and
  # its selection: the whole workspace less `firmware` and `rsk-wipe`, the only
  # two members outside crates/ and the only two that are thumbv8m-only. This
  # was a hand-written crate list, complete the day it was written and never
  # amended once — 12 of 24 by the time anyone checked, under a comment
  # promising all of them. The on-device tests/ scripts need real hardware and
  # stay out of the sandbox.
  cargo-test = pkgs.stdenv.mkDerivation {
    name = "rsk-cargo-test";
    src = firmwareSrc;
    inherit cargoDeps;
    nativeBuildInputs = [
      pkgs.rustPlatform.cargoSetupHook
      toolchain
      pkgs.gcc-arm-embedded # rsk-rsa's build.rs (cc) even on the host build
    ];
    buildPhase = ''
      runHook preBuild
      cargo test --offline --frozen --target ${hostTarget} \
        --workspace --exclude firmware --exclude firmware-ns --exclude rsk-wipe
      runHook postBuild
    '';
    installPhase = "touch $out";
    doCheck = false;
  };
}
