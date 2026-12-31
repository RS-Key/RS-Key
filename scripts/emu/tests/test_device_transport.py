# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors

"""Device-suite transport contracts with no host device discovery."""

import hmac
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock

import pytest


@pytest.fixture
def vendor(monkeypatch):
    monkeypatch.syspath_prepend(str(Path(__file__).resolve().parents[3] / "tests"))
    import rsk_vendor

    return rsk_vendor


@pytest.mark.parametrize("release", [None, 0, -1, 0x10000, True, "0x0C1B"])
def test_unknown_release_refuses_before_pin_or_io(vendor, monkeypatch, release):
    dev = SimpleNamespace(release_number=release)
    pin = Mock(side_effect=AssertionError("asked for a PIN token"))
    send = Mock(side_effect=AssertionError("sent a command"))
    monkeypatch.setattr(vendor.ctaphid, "pin_token", pin)
    monkeypatch.setattr(vendor.ctaphid, "send_cbor", send)
    with pytest.raises(SystemExit, match="bcdDevice"):
        vendor.gated_fields(vendor.LOAD, {1: bytes(60)}, dev, bytes(4), "1234")
    with pytest.raises(SystemExit, match="bcdDevice"):
        vendor.send_vendor(dev, bytes(4), {1: vendor.STATE})


@pytest.mark.parametrize(("release", "command"), [(0x0C1A, 0x41), (0x0C1B, 0x52)])
def test_export_binds_the_selected_command_without_fallback(vendor, monkeypatch, release, command):
    dev, cid = SimpleNamespace(release_number=release), b"abcd"
    token, public = bytes(range(32)), b"\x04" + bytes(range(64))
    pin = Mock(return_value=token)
    send = Mock(return_value=b"\x01")
    monkeypatch.setattr(vendor.ctaphid, "pin_token", pin)
    monkeypatch.setattr(vendor.ctaphid, "send_cbor", send)
    fields = vendor.gated_fields(vendor.EXPORT, None, dev, cid, "1234", mse_pub=public)
    pin.assert_called_once_with(dev, cid, "1234", 0x20)
    signed = b"\xff" * 32 + bytes([command, 2]) + public
    assert fields == {1: 2, 3: 2, 4: hmac.digest(token, signed, "sha256"), 5: public}
    with pytest.raises(SystemExit, match="rejected"):
        vendor.send_vendor(dev, cid, fields)
    send.assert_called_once_with(dev, cid, bytes([command]) + vendor.ctaphid.enc(fields))


@pytest.mark.parametrize("echo", [True, False])
def test_init_accepts_only_its_nonce(vendor, monkeypatch, echo):
    hid = vendor.ctaphid
    nonce = bytes(range(8))
    monkeypatch.setattr(hid.os, "urandom", lambda n: nonce[:n])
    reply = b"\xff" * 4 + b"\x86\x00\x11" + (nonce if echo else bytes(8)) + b"abcd" + bytes(5)
    dev = Mock()
    dev.read.return_value = reply.ljust(64, b"\x00")
    if echo:
        assert hid.ctaphid_init(dev) == b"abcd"
    else:
        with pytest.raises(IOError, match="nonce"):
            hid.ctaphid_init(dev)
    assert dev.write.call_args.args[0][8:16] == nonce


def test_continuations_share_the_keepalive_deadline(vendor, monkeypatch):
    hid = vendor.ctaphid
    dev = Mock()
    dev.read.side_effect = [b"abcd\x90\x00\x3a" + bytes(57), b"abcd\x00\x01"]
    monkeypatch.setattr(hid, "time", SimpleNamespace(monotonic=Mock(side_effect=[0, 121])))
    with pytest.raises(IOError, match="stalled mid-response"):
        hid.send_cbor(dev, b"abcd", b"\x04")
    assert dev.read.call_count == 1
