# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors

"""RS-Key test transport for seed backup, soft lock and enterprise attestation."""

import os
import sys

from cryptography.hazmat.primitives import hashes, hmac as chmac
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305
from cryptography.hazmat.primitives.kdf.hkdf import HKDF

import ctaphid

try:
    from cryptography.hazmat.primitives.asymmetric.mlkem import MLKEM768PrivateKey
except ImportError:
    MLKEM768PrivateKey = None

LEGACY_VENDOR = 0x41
CTAP_VENDOR = 0x52
VENDOR_52_RELEASE = 0x0C1B
ERR_INVALID_COMMAND = 0x01
VENDOR_MSE, EXPORT, LOAD, FINALIZE, STATE = 1, 2, 3, 4, 5
PERM_ACFG = 0x20
ERR_OPERATION_DENIED, ERR_NOT_ALLOWED, ERR_PIN_REQUIRED = 0x27, 0x30, 0x36
ERR_MISSING_PARAMETER = 0x14
PINUV_PREFIX = b"\xff" * 32
MSE_PQ_SALT = b"RSK-MSE-PQ-v1"
CTAP_CONFIG = 0x0D
CONFIG_VENDOR = 0xFF
AUT_ENABLE = 0x03E43F56B34285E2
AUT_DISABLE = 0x1831A40F04A25ED9
VENDOR_UNLOCK = 6
CONFIG_EA_RPIDS = 0x0E6841934E719BE7


def die(reason):
    raise SystemExit(f"FAIL: {reason}")


def vendor_command(dev):
    release = getattr(dev, "release_number", None)
    if type(release) is not int or not 0 < release <= 0xFFFF:
        die("cannot read USB bcdDevice")
    return CTAP_VENDOR if release >= VENDOR_52_RELEASE else LEGACY_VENDOR


def send_vendor(dev, cid, fields):
    command = vendor_command(dev)
    reply = ctaphid.send_cbor(dev, cid, bytes([command]) + ctaphid.enc(fields))
    if not reply:
        die("empty vendor response")
    if reply[0] == ERR_INVALID_COMMAND:
        die(f"vendor command {command:#04x} rejected for this USB release")
    return reply[0], ctaphid.decode(reply[1:]) if reply[0] == 0 and len(reply) > 1 else None


def require_pin_if_set(st):
    if st == ERR_PIN_REQUIRED:
        die("device requires a PIN — pass --pin")


def check_touch(st):
    if st == ERR_OPERATION_DENIED:
        die("denied — no touch within 30 s; press the button when the LED blinks")


def mse_handshake(dev, cid):
    """Agree a one-use MSE channel and return the key and peer point."""
    priv = ec.generate_private_key(ec.SECP256R1())
    nums = priv.public_key().public_numbers()
    cose = {1: 2, 3: -25, -1: 1, -2: nums.x.to_bytes(32, "big"), -3: nums.y.to_bytes(32, "big")}
    subpara = {1: cose}
    kem = MLKEM768PrivateKey.generate() if MLKEM768PrivateKey is not None else None
    if kem is not None:
        subpara[2] = kem.public_key().public_bytes_raw()  # 1184-byte ek

    request = {1: VENDOR_MSE, 2: subpara}
    st, m = send_vendor(dev, cid, request)
    if st == ERR_NOT_ALLOWED:
        # A LOAD without a blob spends only the channel: it is refused before
        # PIN, presence and storage changes (protocol section 9.1).
        cleared, _ = send_vendor(dev, cid, {1: LOAD})
        if cleared != ERR_MISSING_PARAMETER:
            die(f"MSE channel cleanup failed: status {cleared:#x}")
        st, m = send_vendor(dev, cid, request)
    if st == ERR_NOT_ALLOWED:
        die("MSE channel busy — finish the pending operation or reconnect the key")
    if st != 0:
        die(f"MSE failed: status {st:#x}")
    dx, dy = m[1][-2], m[1][-3]
    peer = ec.EllipticCurvePublicNumbers(
        int.from_bytes(dx, "big"), int.from_bytes(dy, "big"), ec.SECP256R1()
    ).public_key()
    z = priv.exchange(ec.ECDH(), peer)
    aad = b"\x04" + dx + dy

    ct = m.get(2)  # present iff the device went hybrid
    if kem is not None and ct is not None:
        ss = kem.decapsulate(ct)
        key = HKDF(algorithm=hashes.SHA256(), length=32, salt=MSE_PQ_SALT, info=aad + ct).derive(
            z + ss
        )
        print("MSE channel: hybrid P-256 + ML-KEM-768", file=sys.stderr)
    else:
        key = HKDF(algorithm=hashes.SHA256(), length=32, salt=b"", info=aad).derive(z)
        print("MSE channel: classical P-256", file=sys.stderr)
    return key, aad


def gated_fields(subcmd, subpara, dev, cid, pin, *, mse_pub=None):
    fields = {1: subcmd}
    if subcmd == EXPORT:
        if mse_pub is None or len(mse_pub) != 65:
            die("seed export requires its MSE public key")
        fields[5] = mse_pub
    if subpara is not None:
        fields[2] = subpara
    if pin is not None:
        command = vendor_command(dev)
        token = ctaphid.pin_token(dev, cid, pin, PERM_ACFG)
        raw = ctaphid.enc(subpara) if subpara is not None else b""
        vp = PINUV_PREFIX + bytes([command, subcmd]) + raw
        if subcmd == EXPORT:
            vp += mse_pub
        h = chmac.HMAC(token, hashes.SHA256())
        h.update(vp)
        fields[3], fields[4] = 2, h.finalize()
    return fields


def read_seed(dev, cid, pin):
    """MSE handshake + EXPORT; returns the decrypted 32-byte seed."""
    key, aad = mse_handshake(dev, cid)
    st, m = send_vendor(dev, cid, gated_fields(EXPORT, None, dev, cid, pin, mse_pub=aad))
    require_pin_if_set(st)
    if st == ERR_NOT_ALLOWED:
        die("export refused — already sealed (run after a reset)")
    if st != 0:
        die(f"export failed: {st:#x}")
    seed = ChaCha20Poly1305(key).decrypt(m[1][:12], m[1][12:], aad)
    if len(seed) != 32:
        die("unexpected seed length")
    return seed


def write_seed(dev, cid, pin, seed):
    """MSE handshake + LOAD of `seed` (re-sealed under the device's own key)."""
    key, aad = mse_handshake(dev, cid)
    blob = wrap_for_channel(key, aad, seed)
    st, _ = send_vendor(dev, cid, gated_fields(LOAD, {1: blob}, dev, cid, pin))
    require_pin_if_set(st)
    if st != 0:
        die(f"restore failed: {st:#x}")


def state(dev, cid):
    st, m = send_vendor(dev, cid, {1: STATE})
    if st != 0:
        die(f"state read failed: {st:#x}")
    if not isinstance(m, dict) or 3 not in m:
        die("firmware too old — no soft-lock support (need bcdDevice >= 0x0742)")
    return {
        "sealed": bool(m.get(1)),
        "has_seed": bool(m.get(2)),
        "locked": bool(m.get(3)),
        "unlocked": bool(m.get(4)),
    }


def wrap_for_channel(key, aad, secret):
    nonce = os.urandom(12)
    return nonce + ChaCha20Poly1305(key).encrypt(nonce, secret, aad)


def config_vendor(dev, cid, pin, vendor_id, param=None, rp_ids=None):
    """Authorize the vendor selector under standard authenticatorConfig."""
    subpara = {1: vendor_id}
    if param is not None:
        subpara[2] = param
    if rp_ids is not None:
        subpara[4] = rp_ids
    token = ctaphid.pin_token(dev, cid, pin, PERM_ACFG)
    vp = PINUV_PREFIX + bytes([CTAP_CONFIG, CONFIG_VENDOR]) + ctaphid.enc(subpara)
    h = chmac.HMAC(token, hashes.SHA256())
    h.update(vp)
    req = {1: CONFIG_VENDOR, 2: subpara, 3: 2, 4: h.finalize()}
    r = ctaphid.send_cbor(dev, cid, bytes([CTAP_CONFIG]) + ctaphid.enc(req))
    return r[0]


def unlock(dev, cid, key):
    chan_key, aad = mse_handshake(dev, cid)
    blob = wrap_for_channel(chan_key, aad, key)
    st, _ = send_vendor(dev, cid, {1: VENDOR_UNLOCK, 2: {1: blob}})
    if st == 0x3D:
        die("device is not locked")
    if st != 0:
        die(f"unlock failed: {st:#x} (wrong key?)")
