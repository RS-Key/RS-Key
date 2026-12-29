# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
"""Async APDU v1 reference client for isolated CCID tests.

The caller holds the PC/SC transaction and selects the applet. Failure
after EXECUTE can mean the command took effect. Never retry it here.
"""

import struct
import time
from contextlib import contextmanager

OK = bytes.fromhex("9000")
STALE = bytes.fromhex("6a88")
BUSY = bytes.fromhex("6985")
ACCEPTED = bytes.fromhex("01009000")
CAPABILITIES = bytes.fromhex("524b0101010bf60bf40c00003213889000")
POLL_INTERVAL = int.from_bytes(CAPABILITIES[11:13], "big") / 1000
MAX_COMMAND = 3062
PREFIX = 32
ID_LEN = 16


class ProtocolError(RuntimeError):
    """Malformed response or unknown outcome. Contains no command data."""


def control(op, body, extended=False):
    header = bytes([0xA0, 0x7B, 1, op])
    if extended or len(body) > 255:
        return header + struct.pack(">BH", 0, len(body)) + body + bytes(2)
    return header + bytes([len(body)]) + body + bytes(1)


def supported(tx, header):
    if len(header) != 4:
        raise ValueError("expected an APDU header")
    reply = tx(control(0, header))
    if not reply or reply in (bytes.fromhex("6d00"), bytes.fromhex("6e00")):
        return False
    if len(reply) != len(CAPABILITIES) or reply[3] not in (1, 3) or reply[4] not in (0, 1):
        raise ProtocolError("unsupported capability record")
    if reply[:3] != CAPABILITIES[:3] or reply[5:] != CAPABILITIES[5:]:
        raise ProtocolError("unknown version, limits or status")
    return reply[4] == 1


def prepare(tx, raw, owner=b""):
    if not 4 <= len(raw) <= MAX_COMMAND or len(owner) not in (0, ID_LEN):
        raise ValueError("invalid command or continuation")
    body = owner + struct.pack(">H", len(raw)) + raw[:PREFIX]
    reply = tx(control(5 if owner else 1, body))
    if len(reply) != ID_LEN + 2 or reply[-2:] != OK:
        raise ProtocolError("reservation refused")
    handle = reply[:ID_LEN]
    return handle, control(2, handle + raw[PREFIX:])


def poll(tx, handle, offset=0, cancel=False, extended=False):
    return tx(control(4 if cancel else 3, handle + struct.pack(">H", offset), extended))


def finish(tx, handle, on_prompt=None, interval=POLL_INTERVAL, timeout=60):
    deadline = time.monotonic() + timeout
    result = bytearray()
    terminal = None
    cancel = False
    while time.monotonic() < deadline:
        reply = poll(tx, handle, len(result), cancel)
        cancel = False
        if len(reply) < 4 or reply[-2:] != OK:
            raise ProtocolError("control failed after execution")
        state, flags = reply[:2]
        if state in (1, 2, 3, 4):
            if terminal or len(reply) != 4 or (flags not in (0, 2) if state == 1 else flags != 1):
                raise ProtocolError("invalid progress")
            if state != 1 and on_prompt is not None:
                cancel = on_prompt(state)
            remaining = deadline - time.monotonic()
            if remaining > 0:
                time.sleep(min(max(POLL_INTERVAL, interval), remaining))
            continue
        if state not in (0x10, 0x11, 0x12, 0x13) or flags not in (0, 4) or len(reply) < 7:
            raise ProtocolError("invalid result header")
        size = int.from_bytes(reply[2:4], "big")
        if not 2 <= size <= MAX_COMMAND or (terminal and terminal != (state, size)):
            raise ProtocolError("inconsistent result")
        terminal = (state, size)
        result.extend(reply[4:-2])
        if len(result) > size or bool(flags) != (len(result) < size):
            raise ProtocolError("invalid fragment boundary")
        if not flags:
            return state, bytes(result)
    raise ProtocolError("deadline expired after execution")


def execute(tx, raw, owner=b"", **options):
    if not supported(tx, raw[:4]):
        raise ProtocolError("no wrapped command on this selection")
    return _submit(tx, raw, owner, **options)


def _submit(tx, raw, owner, **options):
    handle, request = prepare(tx, raw, owner)
    if tx(request) != ACCEPTED:
        raise ProtocolError("unknown execution outcome")
    state, result = finish(tx, handle, **options)
    more = result[-2] == 0x61 or (raw[0] & 0x10 and result[-2:] == OK)
    return state, result, handle if more else b""


class ProbeLost(ProtocolError):
    """Reconnect before choosing a protocol. No command was submitted."""


def read_version(tx, *, blocking=False, probe_error=()):
    """Read the OpenPGP application version on one exclusive connection."""
    if tx(bytes.fromhex("00a4040006d27600012401"))[-2:] != OK:
        raise ProtocolError("OpenPGP selection failed")
    raw = bytes.fromhex("00f1000000")
    try:
        wrapped = not blocking and supported(tx, raw[:4])
    except probe_error as exc:
        raise ProbeLost("connection lost during discovery") from exc
    if wrapped:
        state, result, owner = _submit(tx, raw, b"")
        if state != 0x10 or owner:
            raise ProtocolError("unexpected version response")
    else:
        result = tx(raw)
    if len(result) != 5 or result[-2:] != OK:
        raise ProtocolError("version unavailable")
    return wrapped, result[:-2]


def pcsc(reader):
    from smartcard.Exceptions import CardConnectionException
    from smartcard.ExclusiveTransmitCardConnection import ExclusiveTransmitCardConnection
    from smartcard.System import readers

    matches = [r for r in readers() if str(r) == reader]
    if len(matches) != 1:
        raise ProtocolError("specify one exact test reader name")

    @contextmanager
    def transaction():
        card = ExclusiveTransmitCardConnection(matches[0].createConnection())

        def tx(raw):
            data, sw1, sw2 = card.transmit(list(raw))
            return bytes(data) + bytes([sw1, sw2])

        card.connect()
        try:
            card.lock()
            try:
                yield tx
            finally:
                card.unlock()
        finally:
            card.disconnect()

    # Some drivers turn the empty response of an older card into a transport
    # error. Only discovery may trigger a fresh, blocking transaction.
    try:
        with transaction() as tx:
            return read_version(tx, probe_error=CardConnectionException)
    except ProbeLost:
        with transaction() as tx:
            return read_version(tx, blocking=True)


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reader", required=True, help="exact PC/SC name of a disposable test reader")
    wrapped, version = pcsc(parser.parse_args().reader)
    print("Async APDU v1" if wrapped else "Blocking", "OpenPGP version", ".".join(map(str, version)))
