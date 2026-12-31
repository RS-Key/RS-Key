# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors

"""Exercise PQ enterprise enrollment on the temporary USB/IP key."""

from hashlib import sha256
import sys

from rsk_vendor import check_touch, die, gated_fields, mse_handshake, require_pin_if_set, send_vendor

GENERATE, STAGE, INSTALL, CLEAR, STATUS = range(0x10, 0x15)
FIRST = 2048
MAX_LEAF = 4044
PROOF = b"RS-Key ML-DSA-44 enrollment v1\x00"


def _command(dev, cid, pin, subcommand, params, action):
    mse_handshake(dev, cid)
    fields = gated_fields(subcommand, params, dev, cid, pin)
    print(f"Confirm on the key to {action}.", file=sys.stderr)
    status, result = send_vendor(dev, cid, fields)
    require_pin_if_set(status)
    check_touch(status)
    if status:
        die(f"could not {action} (CTAP {status:#04x})")
    return result


def request(dev, cid, pin, challenge):
    from cryptography.exceptions import InvalidSignature
    from cryptography.hazmat.primitives.asymmetric.mldsa import MLDSA44PublicKey

    if len(challenge) != 32:
        die("the issuer challenge must be exactly 32 bytes")
    response = _command(dev, cid, pin, GENERATE, {1: challenge}, "generate a pending PQ key")
    try:
        pk, proof = response[1], response[2]
        MLDSA44PublicKey.from_public_bytes(pk).verify(
            proof, PROOF + challenge + sha256(pk).digest()
        )
    except (InvalidSignature, ValueError, TypeError, KeyError, IndexError) as error:
        die(f"invalid ML-DSA proof of possession ({type(error).__name__})")
    return {1: pk, 2: proof, 3: challenge}


def install(dev, cid, pin, der):
    digest = sha256(der).digest()
    if not FIRST < len(der) <= MAX_LEAF:
        die(f"expected a single ML-DSA-44 leaf of {FIRST + 1} to {MAX_LEAF} bytes")
    _command(dev, cid, pin, STAGE, {1: digest, 2: der[:FIRST]}, "stage the certificate")
    _command(dev, cid, pin, INSTALL, {1: digest, 2: der[FIRST:]}, "replace the PQ identity")
