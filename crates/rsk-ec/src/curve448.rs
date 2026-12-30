// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use crate::EcError;
use cx448::x448::{PublicKey, StaticSecret};
use rsk_secret::Secret;

/// RFC 8032 §5.2. The seed and encoded point have the same width.
pub const ED448_KEY_LEN: usize = 57;
pub const ED448_SIG_LEN: usize = ED448_KEY_LEN * 2;
/// RFC 7748 §5. Scalar, public u-coordinate and shared secret.
pub const X448_KEY_LEN: usize = 56;

fn write(bytes: &[u8], out: &mut [u8]) -> Result<usize, EcError> {
    out.get_mut(..bytes.len())
        .ok_or(EcError::Failed)?
        .copy_from_slice(bytes);
    Ok(bytes.len())
}

pub fn sign(seed: &[u8; ED448_KEY_LEN], message: &[u8], out: &mut [u8]) -> Result<usize, EcError> {
    let key = Secret::new(cx448::SigningKey::from(seed));
    // Both applets supply the entire message for plain Ed448 with an empty context.
    let signature = key.expose().sign_raw(message);
    write(&signature.to_bytes(), out)
}

pub fn ed_public(seed: &[u8; ED448_KEY_LEN], out: &mut [u8]) -> Result<usize, EcError> {
    let key = Secret::new(cx448::SigningKey::from(seed));
    write(key.expose().verifying_key().as_bytes(), out)
}

pub(super) fn x_public(scalar: &[u8; X448_KEY_LEN], out: &mut [u8]) -> Result<usize, EcError> {
    let key = Secret::new(StaticSecret::from(*scalar));
    write(PublicKey::from(key.expose()).as_bytes(), out)
}

pub(super) fn agree(
    scalar: &[u8; X448_KEY_LEN],
    peer: &[u8],
    out: &mut [u8],
) -> Result<usize, EcError> {
    let peer = PublicKey::from_bytes_unchecked(peer).ok_or(EcError::BadPoint)?;
    let key = Secret::new(StaticSecret::from(*scalar));
    let shared = Secret::new(key.expose().diffie_hellman(&peer));
    // RFC 7748 §7. Check the actual result before exposing any byte to the caller.
    if !shared.expose().was_contributory() {
        return Err(EcError::RejectedPoint);
    }
    write(shared.expose().as_bytes(), out)
}
