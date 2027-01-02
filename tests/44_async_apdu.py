# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
"""Exercise all eight applets through a raw rsk-emu slot on loopback."""

import argparse
import os

from async_apdu import ACCEPTED, BUSY, OK, STALE, control, execute, finish, poll, prepare, supported
from ctaphid import decode
from emu import CCID_HEADER, CCID_SECURE, CCID_XFR_BLOCK, DEFAULT_CCID_ADDR, ENV_CCID_ADDR, EmuCard

B = bytes.fromhex
READS = (
    ("OpenPGP", "d27600012401", "00f1000000"),
    ("PIV", "a000000308000010000100", "00fd000000"),
    ("OATH", "a0000005272101", "00a1000000"),
    ("OTP", "a0000005272001", "00011000"),
    ("Management", "a000000527471117", "001d000000"),
    ("Rescue", "a0583fc19b7e4f21", "801e030000"),
    ("Vendor", "f000000001", "0002000000"),
    ("FIDO", "a0000006472f0001", "0003000000"),
)


def select(tx, aid):
    raw = B(aid)
    assert tx(B("00a40400") + bytes([len(raw)]) + raw)[-2:] == OK


def reads(tx, legacy=False):
    for name, aid, query in READS:
        select(tx, aid)
        raw = B(query)
        assert supported(tx, raw[:4]) != legacy, name
        expected = tx(raw)
        assert expected[-2:] == OK, (name, expected[-2:].hex())
        if not legacy:
            handle, request = prepare(tx, raw)
            select(tx, aid)
            assert tx(request) == STALE, name
            assert poll(tx, handle, cancel=True) == STALE, name
            assert execute(tx, raw) == (0x10, expected, b""), name
            assert not supported(tx, B("00a40400"))
            assert not supported(tx, B("a07b0102"))
        bad = B("00ee000000")
        expected = tx(bad)
        assert len(expected) >= 2 and expected[-2:] != OK, name
        if not legacy:
            assert execute(tx, bad) == (0x10, expected, b""), name
        print(name, "passed", flush=True)


def tails(tx):
    select(tx, READS[-1][1])
    info = B("80100000010400")
    get = B("00c0000000")
    first = tx(info)
    assert first[-2:] == B("6100")
    assert supported(tx, info[:4])
    second = tx(get)
    third = tx(get)
    assert [len(part) - 2 for part in (first, second, third)] == [256, 256, 125]
    assert second[-2:] == bytes([0x61, len(third) - 2]) and third[-2:] == OK
    state, data, owner = execute(tx, info)
    assert state == 0x10 and data == first and owner
    assert tx(get) == BUSY
    assert poll(tx, owner) == STALE
    assert tx(control(5, bytes(16) + B("0005") + get)) == STALE
    state, middle, other = execute(tx, get, owner)
    assert state == 0x10 and middle == second and other and owner != other
    state, end, last = execute(tx, get, other)
    assert state == 0x10 and len(end) == len(third) and end[-2:] == OK and not last
    assert poll(tx, other) == STALE
    assert data[0] == 0
    direct = decode(first[1:-2] + second[:-2] + third[:-2])
    queued = decode(data[1:-2] + middle[:-2] + end[:-2])
    # encIdentifier and encCredStoreState each use a fresh IV per getInfo.
    for key in (0x19, 0x1E):
        left, right = direct.pop(key), queued.pop(key)
        assert isinstance(left, bytes) and isinstance(right, bytes)
        assert len(left) == len(right) == 32 and left[:16] != right[:16]
    assert direct == queued
    print("CTAP response ownership passed", flush=True)


def secure_busy(card, tx):
    # Even a malformed PIN template must be refused before the pad is called.
    select(tx, READS[-1][1])
    assert card.message(CCID_SECURE, b"")[7:9] == B("4000")
    handle, request = prepare(tx, B("00030000"))
    reply = card.message(CCID_SECURE, b"")
    assert len(reply) == CCID_HEADER and reply[7:9] == B("40e0")
    assert tx(request) == ACCEPTED
    assert finish(tx, handle) == (0x10, b"U2F_V2" + OK)
    print("CCID secure entry refused while reserved", flush=True)


def check(card, *, compare_native=False, image=False):
    def tx(data):
        return bytes(card._exchange(CCID_XFR_BLOCK, data))

    legacy = False
    if compare_native:
        # The pinned Native adapter predates v1. All eight selections must
        # agree, and the image check always requires the complete protocol.
        _, aid, query = READS[0]
        select(tx, aid)
        legacy = not supported(tx, B(query)[:4])
    reads(tx, legacy)
    if legacy:
        print("Native adapter without v1, checked blocking responses")
    else:
        tails(tx)
        if image:
            secure_busy(card, tx)


def test_card(*, compare_native=False):
    if not os.environ.get(ENV_CCID_ADDR, DEFAULT_CCID_ADDR).startswith("127.0.0.1:"):
        raise RuntimeError("set RSK_EMU_CCID to a disposable loopback emulator")
    card = EmuCard()
    card.connect()
    try:
        check(card, compare_native=compare_native)
    finally:
        card.disconnect()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compare-native", action="store_true", help="also accept a pre-v1 Native adapter")
    test_card(compare_native=parser.parse_args().compare_native)
