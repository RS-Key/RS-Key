#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors

"""CTAP over CCID — the FIDO applet reached as ISO 7816 APDUs over PC/SC.

    nix develop -c python tests/42_fido_ccid.py
    python tests/emu.py tests/42_fido_ccid.py     # no board

The framing is CTAP 2.1 §11.2.1 and the client is `python-fido2`'s
`CtapPcscDevice`, spelled out here rather than imported: pyscard aborts under nix
on macOS 27 (libffi), and hand-writing the exchange is also what makes the
chaining visible.

  1. SELECT A0000006472F0001            -> 9000 with body "U2F_V2"
  2. 80 10 .. getInfo with Le 256 and 32 -> 61xx chained, CTAP2_OK, a CBOR map
  3. the AAGUID over CCID               -> the same one CTAPHID reports
  4. U2F VERSION on the same AID        -> 9000 with "U2F_V2"
  5. two clientPIN getKeyAgreement calls, one per transport
                                        -> the SAME ephemeral key
  6. polling, chaining, END and prefix selection
  7. BACKUP_STATE on both transports    -> 0x52 works, 0x41 is refused

Step 5 is the one worth the suite: the transports share one `FidoState`, so a
power cycle has exactly one key agreement. Two states would answer two — and
would also carry two per-boot PIN-mismatch budgets, which is why they do not.

On Linux, use the ccid-rs-key overlay if the driver does not bind the reader.
For Apple's raw TKSmartCard transport see tests/apple/FidoCCID.swift.
"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ctaphid import CTAPHID_INIT, decode, find, read, send_cbor, write  # noqa: E402
from _device import find_reader  # noqa: E402

FIDO_AID = [0xA0, 0x00, 0x00, 0x06, 0x47, 0x2F, 0x00, 0x01]
SELECT_FIDO = [0x00, 0xA4, 0x04, 0x00, len(FIDO_AID)] + FIDO_AID + [0x00]
U2F_VERSION = [0x00, 0x03, 0x00, 0x00, 0x00]
CTAP_GET_INFO = 0x04
CTAP_CLIENT_PIN = 0x06
# clientPIN {1: pinUvAuthProtocol 2, 2: subCommand getKeyAgreement}
GET_KEY_AGREEMENT = bytes([CTAP_CLIENT_PIN, 0xA2, 0x01, 0x02, 0x02, 0x02])


def fail(msg):
    print("FAIL:", msg)
    sys.exit(1)


def chain(conn, command, frames=None):
    """Send one APDU and follow 61xx with GET RESPONSE, as `_chain_apdus` does."""
    body = bytearray()
    resp, sw1, sw2 = conn.transmit(list(command))
    while True:
        body += bytes(resp)
        if frames is not None:
            frames.append((len(resp), sw1, sw2))
        if sw1 != 0x61:
            return bytes(body), (sw1, sw2)
        if not resp or len(body) > 65536:
            fail("GET RESPONSE chain stalled or exceeded the extended APDU limit")
        resp, sw1, sw2 = conn.transmit([0x00, 0xC0, 0x00, 0x00, sw2])


def ctap2(conn, payload, le=0, frames=None):
    """NFCCTAP_MSG: one CTAP2 command in the data field, Le appended."""
    apdu = [0x80, 0x10, 0x00, 0x00, len(payload)] + list(payload) + [le]
    return chain(conn, apdu, frames)


def short_info(conn, le):
    """Check the fragments as seen by a raw APDU client such as TKSmartCard."""
    frames = []
    body, sw = ctap2(conn, bytes([CTAP_GET_INFO]), le, frames)
    if sw != (0x90, 0) or body[:1] != b"\x00" or len(frames) < 2:
        fail(f"short getInfo with Le={le or 256} did not chain successfully: {frames}")
    left = len(body)
    limit = le or 256
    for size, sw1, sw2 in frames:
        if size != min(limit, left):
            fail(f"getInfo ignored short Le={limit}, received {size} bytes with {left} left")
        left -= size
        expected = (0x61, left if left < 256 else 0) if left else (0x90, 0)
        if (sw1, sw2) != expected:
            fail(f"wrong GET RESPONSE length for {left} remaining bytes")
        limit = sw2 or 256
    info = decode(body[1:])
    if not isinstance(info, dict):
        fail(f"getInfo body decoded to {type(info).__name__}, not a map")
    # Each call refreshes the IVs of encIdentifier and encCredStoreState.
    for key in (0x19, 0x1E):
        if key in info:
            if not isinstance(info[key], bytes) or len(info[key]) != 32:
                fail(f"invalid encrypted getInfo member {key:#x}")
            info[key] = None
    print(f"2. getInfo Le={le or 256}, {len(body)} bytes, {len(frames)} frames")
    return info


def vendor_state(conn, dev, cid):
    """Only the current vendor byte can read state, on either transport."""
    for command in (0x52, 0x41):
        request = bytes([command, 0xA1, 0x01, 0x05])
        hid = send_cbor(dev, cid, request)
        card, sw = ctap2(conn, request)
        if sw != (0x90, 0) or hid != card:
            fail(f"vendor command {command:#x} disagrees across HID and CCID")
        if command == 0x41:
            if card != b"\x01":
                fail("retired vendor command did not return INVALID_COMMAND")
        elif card[:1] != b"\x00" or not isinstance(decode(card[1:]).get(1), bool):
            fail("BACKUP_STATE did not return the sealed flag")
    print("7. vendor state agrees over HID and CCID, retired command refused")


def polling(conn, expected):
    ok = (0x90, 0)
    poll = [0x80, 0x11, 0, 0, 0]
    for request in (poll, [0x80, 0x11, 0x11, 0, 0]):
        if chain(conn, request) != (b"\x2f", ok):
            fail("an idle poll or cancel did not return USER_ACTION_TIMEOUT")

    message = [0x80, 0x10, 0x80, 0, len(GET_KEY_AGREEMENT), *GET_KEY_AGREEMENT, 0]
    for first, last in ((None, message), ([0x90, 0x10, 0x80, 0, 1, CTAP_CLIENT_PIN],
                                         [0x80, 0x10, 0x80, 0, 5, *GET_KEY_AGREEMENT[1:], 0])):
        if first and chain(conn, first) != (b"", ok):
            fail("CTAP input chain was not acknowledged")
        body, sw = chain(conn, last)
        deadline = time.monotonic() + 5
        while sw == (0x91, 0):
            if body != b"\x01" or time.monotonic() >= deadline:
                fail("getKeyAgreement must finish without a prompt")
            time.sleep(0.05)
            body, sw = chain(conn, poll)
        if sw != ok or body != expected:
            fail("opt-in polling changed the result of getKeyAgreement")
        if chain(conn, poll) != (b"\x2f", ok):
            fail("an already consumed result was still available")

    if chain(conn, [0x80, 0x12, 1, 0]) != (b"", ok):
        fail("END failed")
    if chain(conn, message) != (b"", (0x69, 0x86)):
        fail("END still permitted the polling profile")
    prefix = FIDO_AID[:-1]
    if chain(conn, [0, 0xA4, 4, 0, len(prefix), *prefix, 0]) != (b"U2F_V2", ok):
        fail("selecting the FIDO prefix after END failed")
    if chain(conn, U2F_VERSION) != (b"U2F_V2", ok):
        fail("the selection did not restore U2F")
    print("6. opt-in CTAP, input chain, idle status, END and prefix selection")


def main():
    target = find_reader()
    if not target:
        fail("no PC/SC readers — is the CCID interface bound? (see the docstring)")
    conn = target.createConnection()
    conn.connect()

    body, sw = chain(conn, SELECT_FIDO)
    if sw != (0x90, 0x00):
        fail(f"SELECT of the FIDO AID answered {sw[0]:02x}{sw[1]:02x}")
    if body != b"U2F_V2":
        fail(f"SELECT body is {body!r}, want b'U2F_V2' (a host reads it as CTAP1 support)")
    print("1. SELECT A0000006472F0001 -> 9000 U2F_V2")

    info = short_info(conn, 0)
    if short_info(conn, 32) != info:
        fail("changing short Le changed the getInfo fields")

    over_ccid_aaguid = info[0x03]

    # The same applet, reached the other way.
    hid = find()
    if not hid:
        fail("no FIDO HID device found")
    dev = __import__("hid").device()
    dev.open_path(hid["path"])
    try:
        write(dev, b"\xff\xff\xff\xff" + bytes([CTAPHID_INIT, 0, 8]) + bytes(range(8)))
        cid = read(dev)[15:19]
        r = send_cbor(dev, cid, bytes([CTAP_GET_INFO]))
        if r[0] != 0x00:
            fail(f"getInfo over CTAPHID answered {r[0]:#x}")
        if decode(r[1:])[0x03] != over_ccid_aaguid:
            fail("the two transports report different AAGUIDs — not the same applet")
        print("3. the AAGUID matches CTAPHID's: one applet, two transports")

        body, sw = chain(conn, U2F_VERSION)
        if sw != (0x90, 0x00) or body != b"U2F_V2":
            fail(f"U2F VERSION over CCID: {body!r} {sw[0]:02x}{sw[1]:02x}")
        print("4. U2F VERSION on the same AID -> 9000 U2F_V2")

        over_hid = send_cbor(dev, cid, GET_KEY_AGREEMENT)
        over_ccid, sw = ctap2(conn, GET_KEY_AGREEMENT)
        if sw != (0x90, 0x00):
            fail(f"clientPIN over CCID answered {sw[0]:02x}{sw[1]:02x}")
        if over_hid != over_ccid:
            fail("the transports returned different key agreements — the session "
                 "state is forked, which also forks the per-boot PIN retry budget")
        print("5. one clientPIN key agreement for both transports: state is shared")
        polling(conn, over_ccid)
        vendor_state(conn, dev, cid)
    finally:
        dev.close()
        conn.disconnect()
    print("\nPASS")


if __name__ == "__main__":
    main()
