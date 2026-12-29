#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors

"""Test: physical user presence via the BOOTSEL button.

    nix develop -c python tests/50_user_presence_button.py

Drives `authenticatorSelection` (CTAP 0x0B) — the canonical "touch this
authenticator" gesture — and watches the CTAPHID_KEEPALIVE stream. On the default button
build the device streams KEEPALIVE status UPNEEDED (0x02) until a press.
The no-touch test build can complete immediately.

  1. selection (0x0B): press BOOTSEL within 30s -> CTAP2_OK (0x00)

The same button gates makeCredential / getAssertion / reset / U2F-register and
U2F-authenticate-enforce; selection is just the cleanest single-shot demo.

Use --cancel with a presence-enabled key to test cancellation without a press.
For a socket test, start the emulator with --touch.
"""
import argparse
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ctaphid import (  # noqa: E402
    CTAPHID_CBOR,
    CTAPHID_KEEPALIVE,
    ctaphid_init,
    find,
    read,
    write,
)

CTAPHID_CANCEL = 0x91
KEEPALIVE_CANCEL = 0x2D
STATUS = {0x01: "PROCESSING", 0x02: "UPNEEDED"}
AUTHENTICATOR_SELECTION = 0x0B
USER_ACTION_TIMEOUT = 0x2F


def selection_with_touch(dev, cid, foreign=None):
    """Send authenticatorSelection and read its reply, surfacing each distinct
    KEEPALIVE status (so a UPNEEDED stream is visible). Returns the CBOR body."""
    write(dev, cid + bytes([CTAPHID_CBOR, 0x00, 0x01, AUTHENTICATOR_SELECTION]))
    last = None
    waiting = 0
    deadline = time.monotonic() + 120
    while time.monotonic() < deadline:
        r = read(dev)
        assert len(r) >= 5, "empty HID read (device timed out / dropped report)"
        assert r[:4] == cid, "report on another channel"
        if r[4] == CTAPHID_KEEPALIVE:
            st = r[7] if len(r) > 7 else 0
            if foreign is not None and st == 0x02:
                waiting += 1
                # A foreign CANCEL must leave the prompt live for its owner.
                if waiting in (1, 4):
                    channel = foreign if waiting == 1 else cid
                    write(dev, channel + bytes([CTAPHID_CANCEL, 0, 0]))
            if st != last:
                print(f"   keepalive: {STATUS.get(st, hex(st))}")
                last = st
            continue
        assert r[4] == CTAPHID_CBOR, f"unexpected cmd {r[4]:#x}"
        bcnt = (r[5] << 8) | r[6]
        if foreign is not None:
            assert waiting >= 4, "request ended before the owning channel cancelled"
        return bytes(r[7:7 + bcnt])
    raise TimeoutError("selection did not finish")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cancel", action="store_true", help="cancel after a foreign channel tries first")
    args = parser.parse_args()
    info = find()
    if not info:
        sys.exit("No FIDO HID device found — is the board plugged in?")
    rel = info.get("release_number")
    if rel:
        print(f"device bcdDevice = {rel:#06x}")
    dev = __import__("hid").device()
    dev.open_path(info["path"])
    try:
        cid = ctaphid_init(dev)
        if args.cancel:
            foreign = ctaphid_init(dev)
            assert foreign != cid
            assert selection_with_touch(dev, cid, foreign) == bytes([KEEPALIVE_CANCEL])
            print("PASS: foreign CANCEL ignored, owner received KEEPALIVE_CANCEL")
            return

        print("\nauthenticatorSelection — 👉 press the BOOTSEL button now (within 30s)...")
        t0 = time.time()
        resp = selection_with_touch(dev, cid)
        dt = time.time() - t0

        assert len(resp) >= 1, "empty selection response"
        status = resp[0]
        if status == USER_ACTION_TIMEOUT:
            sys.exit(f"selection timed out (0x2f) after {dt:.1f}s — no touch detected")
        assert status == 0x00, f"selection status {status:#x} (want CTAP2_OK)"

        print(f"selection: CTAP2_OK after {dt:.1f}s")
        if dt < 0.5:
            print(
                "\nSelection completed in under half a second. Check for a no-touch build."
            )
        else:
            print("\nPASS — BOOTSEL touch gated authenticatorSelection.")
    finally:
        dev.close()


if __name__ == "__main__":
    main()
