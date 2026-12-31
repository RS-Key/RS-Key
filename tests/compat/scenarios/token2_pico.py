# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors

"""Check the Token2 Pico image on a disposable USB/IP export."""

import argparse
from pathlib import Path
import struct
from tempfile import TemporaryDirectory
from uuid import UUID

from cryptography import x509
from fido2 import cbor
from rs_key import Emulator

from .attestation import require, roundtrip
from .emulated_hid import Key

AAGUID = UUID("25cc5400-1f43-5d3f-889b-7a1e3f61040f").bytes


def check_usb(key):
    def descriptor(value, language=0, size=64):
        setup = struct.pack("<BBHHH", 0x80, 6, value, language, size)
        return key.transfer(0, length=size, setup=setup)

    device = descriptor(0x100, size=18)
    require(struct.unpack_from("<HH", device, 8) == (0x349E, 0x0010), "Token2 VID/PID")
    language, = struct.unpack_from("<H", descriptor(0x300), 2)
    for index, expected in ((device[14], "Token2"), (device[15], "Token2 PIN+ RSK OTP+FIDO+CCID")):
        value = descriptor(0x300 | index, language)
        require(value[:2] == bytes([len(value), 3]) and value[2:].decode("utf-16le") == expected,
                f"expected USB string {expected!r}")


def check_fido(key):
    info = key.exchange(0x90, b"\x04")
    require(info[:1] == b"\x00" and cbor.decode(info[1:])[3] == AAGUID, "Token2 getInfo AAGUID")

    def call(command, fields):
        raw = key(command, fields)
        if command == 1 and raw[:1] == b"\x00":
            response = cbor.decode(raw[1:])
            require(response[2][37:53] == AAGUID, "Token2 registration AAGUID")
            leaf = x509.load_der_x509_certificate(response[3]["x5c"][0])
            oid = x509.ObjectIdentifier("1.3.6.1.4.1.45724.1.1.4")
            ext = leaf.extensions.get_extension_for_oid(oid)
            require(not ext.critical and ext.value.value == b"\x04\x10" + AAGUID, "Token2 leaf AAGUID")
        return raw

    roundtrip(call, "token2.example", -8, "basic")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--emulator", type=Path, required=True)
    parser.add_argument("--image", type=Path, required=True)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        profile = Path(tmp) / "token2.toml"
        profile.write_text("version = 1\n[usb]\nvid = 0x349e\npid = 0x0010\n")
        with Emulator(backend="picoem", launcher=str(args.emulator.resolve()), image=args.image.resolve(),
                      profile=profile, offline=True, export_only=True, auto=True) as device:
            with Key(device.status().export_port) as key:
                check_usb(key)
                check_fido(key)
    print("Token2 Pico USB, getInfo, registration, certificate and assertion passed")


if __name__ == "__main__":
    main()
