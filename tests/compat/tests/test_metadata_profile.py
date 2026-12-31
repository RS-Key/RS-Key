# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors

from datetime import datetime, timedelta, timezone
from hashlib import sha256
from pathlib import Path
import sys

import pytest
from cryptography import x509
from cryptography.hazmat.primitives import hashes
from cryptography.hazmat.primitives.asymmetric import ec, ed25519
from cryptography.hazmat.primitives.serialization import Encoding
from fido2 import cbor
from fido2.attestation.base import InvalidSignature

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from scenarios.metadata_profile import register_test_key


def test_pin_only_the_leaf_presented_for_this_challenge_and_model():
    aaguid = bytes(range(16))
    signer = ec.generate_private_key(ec.SECP256R1())
    subject = x509.Name([x509.NameAttribute(oid, text) for oid, text in (
        (x509.NameOID.COUNTRY_NAME, "US"), (x509.NameOID.ORGANIZATION_NAME, "Test"),
        (x509.NameOID.ORGANIZATIONAL_UNIT_NAME, "Authenticator Attestation"),
        (x509.NameOID.COMMON_NAME, "Test Key"))])
    now = datetime.now(timezone.utc)
    oid = x509.ObjectIdentifier("1.3.6.1.4.1.45724.1.1.4")
    leaf = (x509.CertificateBuilder().subject_name(subject).issuer_name(subject)
            .public_key(signer.public_key()).serial_number(1)
            .not_valid_before(now - timedelta(days=1)).not_valid_after(now + timedelta(days=1))
            .add_extension(x509.BasicConstraints(False, None), critical=True)
            .add_extension(x509.UnrecognizedExtension(oid, b"\x04\x10" + aaguid), critical=False)
            .sign(signer, hashes.SHA256()).public_bytes(Encoding.DER))
    pub = ed25519.Ed25519PrivateKey.generate().public_key().public_bytes_raw()
    cose = cbor.encode({1: 1, 3: -8, -1: 6, -2: pub})

    def reply(cmd, request, *, chain=None, stale=False):
        assert cmd == 1 and request[7] == {"rk": False} and 10 not in request
        assert request[4] == [{"alg": -8, "type": "public-key"}]
        data = (sha256(request[2]["id"].encode()).digest() + b"\x41" + bytes(4)
                + aaguid + b"\x00\x01x" + cose)
        sig = signer.sign(data + (bytes(32) if stale else request[1]), ec.ECDSA(hashes.SHA256()))
        stmt = {"alg": -7, "sig": sig, "x5c": [leaf] if chain is None else chain}
        return b"\x00" + cbor.encode({1: "packed", 2: data, 3: stmt})

    assert register_test_key(reply, aaguid) == leaf
    with pytest.raises(ValueError, match="registration data"):
        register_test_key(reply, bytes(16))
    for chain in ([], [leaf, leaf]):
        with pytest.raises(ValueError, match="one packed"):
            register_test_key(lambda *a: reply(*a, chain=chain), aaguid)
    with pytest.raises(InvalidSignature):
        register_test_key(lambda *a: reply(*a, stale=True), aaguid)
    with pytest.raises(ValueError, match="status 30"):
        register_test_key(lambda *_: b"\x30", aaguid)
