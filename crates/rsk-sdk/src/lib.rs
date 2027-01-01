// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

#![cfg_attr(not(test), no_std)]

//! `rsk-sdk` — core smartcard machinery: ISO-7816 APDU parsing ([`apdu`]),
//! status words ([`sw`]), BER-TLV ([`tlv`]), the `Applet` trait with AID
//! registry/dispatch ([`applet`]), internal error codes ([`error`]), and the
//! two seams a composition root hands every applet: randomness ([`rng`]) and
//! user presence ([`presence`]).
//!
//! Plus the device identity every applet echoes but none owns —
//! [`FIRMWARE_VERSION`] and [`serial4`]. They are here for the same reason the
//! seams are: several applets report each of them for unrelated reasons, so
//! whichever applet reported it first is the wrong home.

pub mod apdu;
pub mod applet;
pub mod confirm;
pub mod error;
pub mod presence;
pub mod rng;
pub mod sw;
pub mod tlv;

pub use apdu::Apdu;
pub use applet::{Applet, Dispatcher, ResBuf};
pub use confirm::{Confirm, ConfirmKind};
pub use error::{Error, Result};
pub use presence::{AlwaysConfirm, PinEntry, Presence, UserPresence};
pub use rng::Rng;
pub use sw::Sw;

/// Parse a clean decimal env string to `u8` in const context (build.rs has
/// already validated the range, so this stays minimal).
const fn env_u8(s: &str) -> u8 {
    let b = s.as_bytes();
    let mut acc = 0u8;
    let mut i = 0;
    while i < b.len() {
        acc = acc * 10 + (b[i] - b'0');
        i += 1;
    }
    acc
}

/// Build default for the reported device firmware version `(major, minor, patch)`
/// for CTAPHID INIT/VERSION, FIDO getInfo (0x0E), the management DeviceInfo,
/// the OATH/OTP/PIV version fields and OpenPGP's vendor VERSION (INS 0xF1).
/// Defaults to the RS-Key release. Override with `FW_VERSION=X.Y.Z`.
/// The OpenPGP card version (3.4) is a separate number.
pub const FIRMWARE_VERSION: (u8, u8, u8) = (
    env_u8(env!("PK_FW_VERSION_MAJOR")),
    env_u8(env!("PK_FW_VERSION_MINOR")),
    env_u8(env!("PK_FW_VERSION_PATCH")),
);

/// Signed statements and diagnostics identify the compiled release even on
/// images with a different default for host compatibility.
pub const BUILD_VERSION: [u8; 3] = [
    env_u8(env!("PK_BUILD_VERSION_MAJOR")),
    env_u8(env!("PK_BUILD_VERSION_MINOR")),
    env_u8(env!("PK_BUILD_VERSION_PATCH")),
];

pub const DEFAULT_VERSION: [u8; 3] = [FIRMWARE_VERSION.0, FIRMWARE_VERSION.1, FIRMWARE_VERSION.2];

/// The series byte keeps getInfo 0x0E above the legacy three-byte values.
pub const fn ctap_version([major, minor, patch]: [u8; 3]) -> u32 {
    u32::from_be_bytes([1, major, minor, patch])
}

pub const FIRMWARE_VERSION_U32: u32 = ctap_version(DEFAULT_VERSION);

/// The form factor the device reports: a USB-A keychain. The management DeviceInfo
/// `FORM_FACTOR` byte and the PIV and OpenPGP attestation statements all carry it.
pub const FORM_FACTOR: u8 = 0x01;

/// First 4 bytes of the chip id with the top 6 bits cleared (`&= ~0xFC`) — the
/// 8-digit Yubico serial. The same device identity four applets report for four
/// unrelated reasons (the OpenPGP AID, PIV `INS 0xF8`, OTP GET SERIAL, the
/// management DeviceInfo `SERIAL` tag), so it is declared once here beside
/// [`FIRMWARE_VERSION`] rather than owned by whichever applet reports it first.
pub fn serial4(serial_id: [u8; 8]) -> [u8; 4] {
    let mut serial = [0u8; 4];
    serial.copy_from_slice(&serial_id[..4]);
    serial[0] &= 0x03;
    serial
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
