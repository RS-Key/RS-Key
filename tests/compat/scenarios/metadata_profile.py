# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
"""Bind a private conformance run to its emulator's existing attestation leaf."""

from datetime import datetime, timezone
from hashlib import sha256
from os import urandom

from cryptography import x509
from cryptography.hazmat.primitives.asymmetric import ec
from fido2 import cbor
from fido2.attestation import PackedAttestation
from fido2.attestation.packed import OID_AAGUID
from fido2.webauthn import AuthenticatorData

RP = "metadata.example"


def register_test_key(call, aaguid):
    # Standalone Ed25519 requests use the device leaf even with -8 unadvertised.
    challenge = urandom(32)
    reply = call(1, {1: challenge, 2: {"id": RP}, 3: {"id": urandom(16), "name": "test"},
                     4: [{"alg": -8, "type": "public-key"}], 7: {"rk": False}})
    if not reply or reply[0] != 0:
        raise ValueError(f"test makeCredential failed, status {reply[:1].hex()}")
    response = cbor.decode(reply[1:])
    data = AuthenticatorData(response[2])
    cred = data.credential_data
    if (not cred or cred.aaguid != aaguid or cred.public_key[3] != -8
            or data.rp_id_hash != sha256(RP.encode()).digest() or not data.is_user_present()):
        raise ValueError("unexpected registration data for test key")
    statement = response[3]
    if (response[1] != "packed" or 4 in response or set(statement) != {"alg", "sig", "x5c"}
            or statement["alg"] != -7 or not isinstance(statement["x5c"], list)
            or len(statement["x5c"]) != 1):
        raise ValueError("expected one packed device leaf")
    result = PackedAttestation().verify(statement, data, challenge)
    der, = result.trust_path
    cert = x509.load_der_x509_certificate(der)
    key = cert.public_key()
    if not isinstance(key, ec.EllipticCurvePublicKey) or not isinstance(key.curve, ec.SECP256R1):
        raise ValueError("expected an ES256 attestation key")
    cert.verify_directly_issued_by(cert)
    if cert.extensions.get_extension_for_oid(OID_AAGUID).value.value != b"\x04\x10" + aaguid:
        raise ValueError("unexpected certificate AAGUID")
    if not cert.not_valid_before_utc <= datetime.now(timezone.utc) <= cert.not_valid_after_utc:
        raise ValueError("test certificate outside its validity period")
    return der
