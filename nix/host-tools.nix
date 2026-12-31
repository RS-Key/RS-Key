# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
#
# The shell provides the Go CLI, the dashboard and Python for device tests.
{
  pkgs,
  rskBin,
  pythonSDK,
  rskTui,
}:
let
  # ML-DSA (FIPS 204) reference implementation in pure Python — not in nixpkgs;
  # used by the PQC device test to verify signatures.
  dilithiumPy = pkgs.python3Packages.buildPythonPackage rec {
    pname = "dilithium_py";
    version = "1.4.0";
    pyproject = true;
    src = pkgs.fetchPypi {
      inherit pname version;
      sha256 = "0ai54hjqniwcyqw4kibxnd3by0vqc78nm45gl1i2009lmz35bm5n";
    };
    build-system = [ pkgs.python3Packages.hatchling ];
    # the 'pkcs' extra (ecdsa) is not needed; no runtime deps
    doCheck = false;
  };

  # Tiny prompt-with-timeout helper the vendored third-party test suite imports — not
  # in nixpkgs.
  inputimeoutPy = pkgs.python3Packages.buildPythonPackage rec {
    pname = "inputimeout";
    version = "1.0.4";
    format = "wheel";
    src = pkgs.fetchPypi {
      inherit pname version;
      format = "wheel";
      python = "py3";
      dist = "py3";
      sha256 = "0hss8wij922igihjdliiv052hinw7qmdbj7giqk2bz1wflkkvqpl";
    };
    doCheck = false;
  };

  # Device tests use the transport helpers under tests/.
  rskPython = pkgs.python3.withPackages (ps: [
    pythonSDK
    ps.hidapi # FIDO CTAPHID transport
    ps.pyusb # raw USB: the descriptor/interface-order suites (02, 77)
    ps.cryptography # P-256 ECDH / AES-CBC / HMAC (clientPIN + MSE backup)
    ps.pyscard # PC/SC for the CCID applets
    ps.mnemonic # BIP-39 seed rendering
    ps.shamir-mnemonic # SLIP-39 Shamir shares
    ps.fido2 # CTAP interoperability tests
    ps.pytest # third_party/ conformance suites
    ps.pytest-xdist # distribute independent host test cases across CPU cores
    ps.coverage # branch coverage for Python test runners
    ps.makefun # ykman's tests/device (condition.py)
    ps.pillow # deterministic IBM Plex rasterisation for the trusted-display assets
    inputimeoutPy # prompt helper used by the vendored FIDO suite
    dilithiumPy # ML-DSA-44 verification (PQC device test)
    # ykman as an importable module (keyboard-OTP test drives its OtpConnection)
    (ps.toPythonModule pkgs.yubikey-manager)
  ]);
in
{
  inherit rskPython rskBin rskTui;
}
