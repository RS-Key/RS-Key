<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 RS-Key contributors -->

# AAGUID & metadata

If you run a WebAuthn service, use the **AAGUID** to look up which
model registered a credential. Many keys share this 128-bit identifier.
It cannot tell you which employee owns a key or who issued it.

1. Read the AAGUID from the attested credential data in the registration
   response (`makeCredential`). An ordinary sign-in omits it.
2. Compare it with [the default UUID](#rs-keys-aaguid) below and the
   `aaguid` in the [Metadata Statement](#the-metadata-statement).
   If a browser strips attestation, you may see an all-zero value.
3. For an issuer check, [verify the attestation chain](attestation.md).
   Anyone can copy a model ID. RS-Key publishes its own statement and
   has no FIDO certification.

## RS-Key's AAGUID

```
2479c7bf-6b30-5683-9ec8-0e8171a918b7
```

To reproduce this UUIDv5, use the original URL exactly as written.
It is a fixed input to the identifier even after the repository moves.

```sh
python -c 'import uuid; print(uuid.uuid5(uuid.NAMESPACE_URL, "https://github.com/TheMaxMur/RS-Key"))'
# -> 2479c7bf-6b30-5683-9ec8-0e8171a918b7
```

An AAGUID is self-assigned. Legacy registrations may contain the older
Pico FIDO2 identifier.

The default build and USB interop presets share this AAGUID. Changing
the VID, PID or reader name leaves the model ID unchanged. To set a
different model ID, use `AAGUID=<uuid-or-32-hex> bash scripts/build.sh`.
Use metadata for the resulting model.

## Token2 Pico

Starting with RS-Key 0.5.3, `BOARD=token2-pico` uses the AAGUID that
[Token2 publishes for Pico](https://www.token2.com/pages/token2-pico-rp2350-based-fido2-security-keys).

```
25cc5400-1f43-5d3f-889b-7a1e3f61040f
```

The official RS-Key 0.5.2 image for this board reported the RS-Key
AAGUID. After an update, existing credentials still sign in. The new
AAGUID appears in `getInfo` and new registrations. If you restrict
enrollment by model, check your allowlist before registering another
credential. Review [USB device rules](../hardware.md#romu-and-token2-pico)
separately.

The statements in this repository cover the RS-Key AAGUID. Consult
Token2 for metadata for its model. A matching AAGUID alone cannot
authenticate an issuer.

## The Metadata Statement

[`metadata/rs-key.metadata.json`](https://github.com/RS-Key/RS-Key/blob/main/metadata/rs-key.metadata.json)
is a [FIDO Metadata Statement v3.1.1](https://fidoalliance.org/specs/mds/fido-metadata-statement-v3.1.1-ps-20260105.html)
describing the **default build profile**. It declares the AAGUID, the supported
authentication algorithms, the attestation type, key/matcher protection, and an
embedded `authenticatorGetInfo` that mirrors exactly what the device returns to
`authenticatorGetInfo` (CTAP `0x04`).

| Field | RS-Key value |
|---|---|
| `authenticatorVersion` | `16778499` for RS-Key 0.5.3, the same integer as [getInfo firmwareVersion](../versioning.md#firmware-version). Overriding the reported version at build time or on the key can make getInfo differ from this statement. The model AAGUID stays the same. |
| `attestationTypes` | `["basic_full", "basic_surrogate"]`: packed self attestation by default, with [certificate-based exceptions](attestation.md#ordinary-registration) for standalone Ed25519, ML-DSA-87 and enterprise requests |
| `attestationRootCertificates` | `[]`: the leaf is per-device and self-signed, so there is no shareable root; a relying party requiring a trust anchor treats this attestation as untrusted |
| `legalHeader` | Standard MDS3 text, matching the official tool's Metadata P-36; the statement remains self-published |
| `authenticationAlgorithms` | secp256r1 / secp384r1 / secp521r1 / ed25519 (ECDSA + EdDSA) |
| `keyProtection` | `["hardware"]`: RP2350 flash/OTP, not a separate certified secure element |
| `matcherProtection` | `["on_chip"]`: the PIN is verified on the device |
| `attachmentHint` | `["external", "wired"]`: a USB roaming token |
| `upv` | `1.0`, `1.1`, `1.3`: one per FIDO2 entry the device advertises in `versions`. MDS 3.1.1 maps CTAP 2.0, 2.1 and 2.3 there and reserves 1.2, because CTAP 2.2 was skipped |

A drift guard, [`tests/62_metadata_statement.py`](https://github.com/RS-Key/RS-Key/blob/main/tests/62_metadata_statement.py),
checks the statement against both the firmware source (the default AAGUID in
`build.rs`) and a live device (the embedded `authenticatorGetInfo` vs the real
one). Run it by hand. It is not in the hardware gate.

### A local profile for Metadata-Stmt-1 P-27

The public templates describe `basic_full` but have no shared trust
anchor. For a conformance run, you can pin the certificate of one
disposable emulator key. [MDS 3.1.1 §4](https://fidoalliance.org/specs/mds/fido-metadata-statement-v3.1.1-ps-20260105.html#sctn-md-keys)
allows an exact match to the attestation certificate.

Start a fresh button key with a unique name. Keep the USB/IP export
on loopback and leave it free for the script.

```sh
rsk-emu start --name mds-trial --backend native --board default --auto --export-only --offline --json
```

In the firmware checkout, replace `PORT` with the reported
`export_port` and choose a new file outside the repository.

```sh
nix develop -c python tests/62_metadata_statement.py --test-port PORT --output "$HOME/mds-trial.json"
```

The script matches `getInfo` to the default or `fido-conformance`
template. It requests a non-discoverable Ed25519 credential, checks
the packed signature, AAGUID and self-signed device certificate, then
adds that certificate to the local copy. It leaves the key's attestation
settings alone and refuses to overwrite a file.

Load the copy in the conformance tool for **that same key**. Keep the
file private because the certificate identifies the key. Regenerate
it if the certificate changes. An enterprise chain needs its own
trust decision. This procedure gives no assurance about other devices
and does not certify the product.

### Two caveats baked into the statement

- **The published statements list classic algorithms.** Inspect the device's
  live `getInfo` for optional advertisements. `advertise-pqc` adds ML-DSA-87,
  -65 and -44. The independent `composite-pqc` feature prepends the five
  [draft composite algorithms](../protocol.md). The drift guard checks the
  full order of each advertised group and compares the remaining fields
  against the default or conformance statement.
- **One profile per statement.** The conformance variant omits EdDSA.
  `fips-profile` raises the PIN floor to 6. `largeblob-ext` swaps the
  `largeBlobKey` extension, the `largeBlobs` option and
  `maxSerializedLargeBlobArray` for the CTAP 2.3 `largeBlob` extension.
  A different advertised profile needs its own statement.

## What this does — and does not — get you

RS-Key works as a passkey/security key with the overwhelming majority of relying
parties **without any of this**. Self-attestation is accepted by GitHub,
Google, Microsoft consumer accounts, browsers, `ssh`, and any RP that does not
*enforce* attestation. The AAGUID and statement add a stable, honest identity
and a machine-readable capability description for tooling that wants one.

The hard boundary is **attestation enforcement**. Taking
[Microsoft Entra ID](https://learn.microsoft.com/en-us/entra/identity/authentication/concept-fido2-hardware-vendor)
as the strict reference:

| Entra policy | What RS-Key needs |
|---|---|
| Attestation **not** enforced (the common case) | Nothing extra: `none` / packed-surrogate / a custom format ≤ 32 chars is accepted. RS-Key works today. |
| Attestation **enforced** | A packed attestation chaining to a root **extracted from the FIDO MDS**, the model's metadata **uploaded to the FIDO MDS**, and a **FIDO2 certification** (any level). |

That second row is a deliberate **non-goal** here: official MDS listing and FIDO
certification require FIDO Alliance membership, a certification lab, and money,
none of which is a code change. The self-published statement is the part that
*is* actionable: an RP or library that can import a local metadata file (rather
than only trusting the MDS BLOB) can consume it directly. If RS-Key is ever
certified, its submission would need an attestation trust anchor for
the certified model.

See also: [Enterprise attestation](attestation.md) for the org-provisioned
cert-chain path, and the [FIDO2 interop results](https://github.com/RS-Key/RS-Key/blob/main/assurance/reports/interop.md#fido2--webauthn--u2f)
for hardware runs.
