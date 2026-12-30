// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;
use p521::elliptic_curve::{PrimeField, sec1::ToSec1Point};

#[test]
fn private_key_ecdh_matches_upstream_and_preserves_output_canaries() {
    let mut top = p521::FieldBytes::default();
    top[0] = 1;
    let top = p521::Scalar::from_repr(top).unwrap();
    for scalar in [
        p521::Scalar::ONE,
        p521::Scalar::from(17u64),
        -p521::Scalar::ONE,
        top - p521::Scalar::ONE,
        top,
        top + p521::Scalar::ONE,
    ] {
        let bytes = scalar.to_repr();
        let key = crate::PrivKey::from_scalar(crate::Curve::P521, bytes.as_slice()).unwrap();
        let reference_key = p521::SecretKey::from_bytes(&bytes).unwrap();
        for peer_scalar in [
            p521::Scalar::ONE,
            p521::Scalar::from(17u64),
            -p521::Scalar::from(6u64),
        ] {
            let peer = p521::PublicKey::from_affine(
                (p521::ProjectivePoint::GENERATOR * peer_scalar).to_affine(),
            )
            .unwrap();
            let encoded = peer.to_sec1_point(false);
            let expected =
                p521::ecdh::diffie_hellman(reference_key.to_nonzero_scalar(), peer.as_affine());
            let mut out = [0xa5; 72];
            assert_eq!(key.ecdh(encoded.as_bytes(), &mut out[2..70]), Ok(66));
            assert_eq!(&out[2..68], expected.raw_secret_bytes().as_slice());
            assert_eq!(&out[..2], &[0xa5; 2]);
            assert_eq!(&out[68..], &[0xa5; 4]);
        }
    }
}

#[test]
fn private_key_ecdh_preserves_validation_order_errors_and_output() {
    let key = crate::PrivKey::from_scalar(crate::Curve::P521, &[1]).unwrap();
    let point = p521::AffinePoint::GENERATOR.to_sec1_point(false);
    let compressed = p521::AffinePoint::GENERATOR.to_sec1_point(true);
    let mut off_curve = point.as_bytes().to_vec();
    *off_curve.last_mut().unwrap() ^= 1;
    let mut past_field = point.as_bytes().to_vec();
    past_field[1..67].fill(0xff);
    for (peer, error) in [
        (&[][..], EcError::BadPoint),
        (&[0][..], EcError::BadPoint),
        (&[4][..], EcError::BadPoint),
        (compressed.as_bytes(), EcError::BadPoint),
        (off_curve.as_slice(), EcError::RejectedPoint),
        (past_field.as_slice(), EcError::RejectedPoint),
    ] {
        let mut out = [0xa5; 72];
        assert_eq!(key.ecdh(peer, &mut out), Err(error));
        assert_eq!(out, [0xa5; 72]);
    }

    fn increment(bytes: &mut [u8]) {
        for byte in bytes.iter_mut().rev() {
            let (next, carry) = byte.overflowing_add(1);
            *byte = next;
            if !carry {
                break;
            }
        }
    }

    let mut order = (-p521::Scalar::ONE).to_repr();
    increment(&mut order);
    let mut above_order = order;
    increment(&mut above_order);
    for scalar in [
        p521::FieldBytes::default(),
        order,
        above_order,
        p521::FieldBytes::from([0xff; 66]),
    ] {
        let key = crate::PrivKey::from_scalar(crate::Curve::P521, scalar.as_slice()).unwrap();
        for peer in [point.as_bytes(), &[][..]] {
            let mut out = [0xa5; 72];
            assert_eq!(key.ecdh(peer, &mut out), Err(EcError::Failed));
            assert_eq!(out, [0xa5; 72]);
        }
    }
}
