# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors

"""Prepare the Yubico test identity before ykman chooses its protocol by version."""

from contextlib import contextmanager
import os
from pathlib import Path
import socket
import subprocess
import sys
import time

import emu

YKMAN_VERSION = bytes((5, 8, 0))


@contextmanager
def emulator(binary, store):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    os.environ[emu.ENV_CCID_ADDR] = f"127.0.0.1:{port}"
    args = [binary, "raw", "--store", store, "--yubico", "--fido-port", "0", "--ccid-port", str(port)]
    with subprocess.Popen(args) as process:
        try:
            for _ in range(300):
                assert process.poll() is None, "emulator exited before serving CCID"
                try:
                    with socket.create_connection(("127.0.0.1", port)):
                        break
                except OSError:
                    time.sleep(0.1)
            else:
                raise TimeoutError("emulator CCID socket")
            yield
        finally:
            process.terminate()


def boot(binary, store, *, configure=False):
    with emulator(binary, store):
        card = emu.EmuCard()
        card.connect()

        def send(command):
            data, sw1, sw2 = card.transmit(command)
            assert (sw1, sw2) == (0x90, 0), (hex(sw1), hex(sw2))
            return bytes(data)

        try:
            send(bytes.fromhex("00a4040008 a0583fc19b7e4f21"))
            report = send(bytes.fromhex("801e0a0000"))
            assert len(report) == 11
            if configure:
                version = bytes.fromhex("10 03") + YKMAN_VERSION
                send(bytes.fromhex("801c0100") + bytes([len(version)]) + version)
            return report
        finally:
            card.disconnect()


def prepare(binary, store):
    """Only configure a new disposable store. Check the effect after a cold boot."""
    if store.exists():
        raise FileExistsError(store)
    before = boot(binary, store, configure=True)
    assert before[3:6] == before[6:9]
    after = boot(binary, store)
    assert after == before[:6] + YKMAN_VERSION + before[9:]


if __name__ == "__main__":
    prepare(Path(sys.argv[1]).resolve(), Path(sys.argv[2]))
