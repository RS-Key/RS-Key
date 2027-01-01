<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 RS-Key contributors -->

# Versions

When a host tool reports an unexpected version, check which protocol
it queried. RS-Key exposes several identifiers. See [Build options](build.md)
for the settings and the [interop report](https://github.com/RS-Key/RS-Key/blob/main/assurance/reports/interop.md)
for results with real clients.

## Firmware version

Starting with 0.5.3, the firmware reports the RS-Key release by default. CTAPHID
`INIT`, Management, OATH, OTP, PIV and OpenPGP's vendor `VERSION` command
(INS 0xF1) all use the same major, minor and patch values.

CTAP getInfo field `0x0E` is an unsigned integer. Its big-endian bytes
are `01 major minor patch`. For 0.5.3 this gives `0x01000503` (16778499).
The leading byte puts the release above the earlier compatibility value
`0x00050800` and keeps the model's AAGUID stable. Both metadata statements
use the full integer for the official build in its default configuration.

Some Yubico applications hide features when they see an older version.
To use a different version for compatibility, follow the
[CLI guide](guides/cli.md#reported-firmware-version). At startup the key
uses the value saved in `EF_PHY`, then the build default (`FW_VERSION` or
the Nix option `fwVersion`), then the release number. Clearing the saved
value restores the build default on the next boot.

The reported version can decrease or differ from the published metadata.
It changes getInfo and the ordinary applet replies. The firmware release
in the [diagnostic](protocol.md#32-firmware-version--bcddevice) and in
PIV and OpenPGP attestations stays fixed. The setting leaves the AAGUID,
USB build counter, Secure Boot rollback epoch and feature set unchanged.
Use USB `bcdDevice` to choose a vendor command. A reported version alone
cannot establish which code is running.

| Surface | Advertised version | Spec implemented |
|---|---|---|
| FIDO / CTAPHID | getInfo `versions` = `U2F_V2`, `FIDO_2_0`, `FIDO_2_1`, `FIDO_2_3`; device version `0.5.3` | CTAP2 (FIDO2) + CTAP1 (U2F) |
| OpenPGP card | `3.4` | OpenPGP Smart Card Application 3.4 |
| PIV | `0.5.3` | NIST SP 800-73-4 (command subset) |
| OATH | SELECT version `0.5.3` | YKOATH (Yubico OATH over CCID), AID `A0 00 00 05 27 21 01 01` |
| Management | `DeviceInfo` version `0.5.3` | YubiKey Management over the FIDO / CCID transports |
| USB `bcdDevice` | a four-digit hex counter (current value: the top of [the changelog](https://github.com/RS-Key/RS-Key/blob/main/CHANGELOG.md)) | internal build counter — bumped on every behaviour change, **not** a protocol version |

`U2F_V2` drops out of `versions` on a build with `alwaysUv` enabled (CTAP 2.1
§7.2.4 disables U2F there). `FIDO_2_2` is deliberately absent: CTAP 2.3 §6.4 says
that string "MUST not be present", and the 2.2 surface is discovered through
option ids and getInfo members instead.

## Which build is on this device?

Use **`bcdDevice`** to distinguish builds within a release. Several earlier
releases reported the same compatibility version, and custom builds can
still override the version.

```sh
rsk-tui --once          # prints "bcdDevice 0x…" alongside the applet state
lsusb -v -d 1209:F1D2 | grep bcdDevice          # Linux
ioreg -p IOUSB -l | grep -i bcdDevice           # macOS
```

Map that value to a release through the [changelog](https://github.com/RS-Key/RS-Key/blob/main/CHANGELOG.md);
each entry names the counter it shipped at. A host tool that shows `bcdDevice`
and calls it "the version" is reading the right field — it is the only number
that changes between builds.

**The image file itself carries no version.** `nix build` output is unsigned and
unstamped, so nothing distinguishes two `.uf2`s but their bytes. If you need a
version readable from the file, `picotool seal --major/--minor` stamps one into
the RP2350 boot metadata that `picotool info` reads back without flashing
([production.md](production.md)); that is part of the signing path, not the plain
build.

## Algorithms, by build knob

The table separates algorithms listed in `getInfo` from those a client
can request in `pubKeyCredParams`. See [Build options](build.md) for
the other profiles.

| | Default | `--features advertise-pqc` | `--features fips-profile` |
|---|---|---|---|
| FIDO algorithms in `getInfo` | ES256 (−7), ES384 (−35), ES512 (−36), EdDSA / Ed25519 (−8) | ML-DSA-87 (−50), ML-DSA-65 (−49) and ML-DSA-44 (−48) precede the default list | same as default |
| ES256K (−47) | available on request, omitted from getInfo | same | disabled for new credentials |
| Ed448 (−53) | available on request, omitted from getInfo | same | same |
| Post-quantum | all three ML-DSA sets negotiable from `pubKeyCredParams` (capability always on); not advertised | advertised in getInfo | same as default |
| Minimum PIN length | 4 | 4 | 6 |
| Vendor seed export | allowed | allowed | refused |
| PIV | 3DES management keys + RSA-1024 import allowed | same | new 3DES management keys + RSA-1024 refused |

- **Standalone ML-DSA is on in every build.** `advertise-pqc` only controls whether
  the three ML-DSA sets appear in the getInfo `algorithms` list, in descending
  security order. It is off by default because released Firefox aborts the entire
  getInfo parse on an unknown COSE id. makeCredential negotiates −50 / −49 / −48
  from the request's `pubKeyCredParams` regardless — the RP lists the one it wants
  first, since the first supported entry is selected (CTAP 2.1 §6.1.2).
- `composite-pqc` enables and advertises five draft ML-DSA/EC combinations
  independently of `advertise-pqc`. All release variants leave it off.
- `fips-profile` is a locked policy, **not** a FIPS validation. See the
  [FIPS-style profile](guides/fips.md) guide.

## Toolchain

The project tracks the latest stable Rust, pinned hermetically rather than to a
declared MSRV. `nix develop` / `nix build` take the toolchain from the flake
(fenix `stable`, frozen in `flake.lock`, currently rustc 1.99.1), on Rust edition
2024. `rust-toolchain.toml` (`channel = "stable"`) is only the fallback for the
non-Nix rustup path. "Which Rust built this image" is answered by the committed
`flake.lock`, so there is no separate minimum-version commitment to drift.
