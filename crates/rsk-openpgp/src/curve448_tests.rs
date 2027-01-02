// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;
use rsk_ec::{Curve, MAX_EC_POINT, MAX_EC_SIG, PrivKey};

const ED: &[u8] = &[0x16, 0x2b, 0x65, 0x71];
const X: &[u8] = &[0x12, 0x2b, 0x65, 0x6f];

#[test]
fn attributes_bind_each_448_algorithm_to_its_operation_and_slot() {
    let rng = RefCell::new(CountRng(7));
    let mut fs = make_fs();
    let presence = RefCell::new(crate::AlwaysConfirm);
    let mut app = OpenpgpApplet::new(SERIAL_ID, SERIAL_HASH, None, &rng, &presence);
    verify_pin(&mut app, &mut fs, consts::PW3_MODE83, consts::PW3_DEFAULT);
    let (info, sw) = run(&mut app, &mut fs, &[0, 0xca, 0, 0xfa, 0]);
    assert_eq!(sw, Sw::OK);
    for (tag, good, wrong) in [(0xc1, ED, X), (0xc2, X, ED), (0xc3, ED, X)] {
        let advertised = |attr: &[u8]| {
            let entry = [&[tag, 4], attr].concat();
            info.windows(entry.len()).any(|item| item == entry)
        };
        assert!(advertised(good));
        assert!(!advertised(wrong));
        assert_eq!(put(&mut app, &mut fs, 0, tag, good), Sw::OK);
        for invalid in [
            wrong,
            &good[..3],
            &[0x13, 0x2b, 0x65, 0x6f],
            &[0x16, 0x2b, 0x65, 0x6f],
            &[0x12, 0x2b, 0x65, 0x71],
        ] {
            assert_eq!(put(&mut app, &mut fs, 0, tag, invalid), Sw::WRONG_DATA);
            assert_eq!(nested(&mut app, &mut fs, u16::from(tag)), good);
        }
    }
}

#[test]
fn import_and_generate_448_keys_then_read_and_use_them_after_reselect() {
    for import in [true, false] {
        for (tag, crt, attr, curve, width) in [
            (0xc1, 0xb6, ED, Curve::Ed448, 57),
            (0xc2, 0xb8, X, Curve::X448, 56),
            (0xc3, 0xa4, ED, Curve::Ed448, 57),
        ] {
            let rng = RefCell::new(CountRng(7));
            let mut fs = make_fs();
            let presence = RefCell::new(crate::AlwaysConfirm);
            let mut app = OpenpgpApplet::new(SERIAL_ID, SERIAL_HASH, None, &rng, &presence);
            verify_pin(&mut app, &mut fs, consts::PW3_MODE83, consts::PW3_DEFAULT);
            assert_eq!(put(&mut app, &mut fs, 0, tag, attr), Sw::OK);
            let material = (0..width as u8).collect::<Vec<_>>();
            let original = PrivKey::from_scalar(curve, &material).unwrap();
            let public = if import {
                assert_eq!(run(&mut app, &mut fs, &ec_import(crt, &material)).1, Sw::OK);
                let mut point = [0; MAX_EC_POINT];
                assert_eq!(original.public_point(&mut point), Ok(width));
                point[..width].to_vec()
            } else {
                let (data, sw) = keygen(&mut app, &mut fs, 0x80, crt);
                assert_eq!(sw, Sw::OK);
                ec_point(&data).to_vec()
            };
            assert_eq!(public.len(), width);
            for bad in [width - 1, width + 1] {
                assert_eq!(
                    run(&mut app, &mut fs, &ec_import(crt, &vec![0x55; bad])).1,
                    Sw::WRONG_DATA
                );
            }
            let mut app = OpenpgpApplet::new(SERIAL_ID, SERIAL_HASH, None, &rng, &presence);
            let (read, sw) = keygen(&mut app, &mut fs, 0x81, crt);
            assert_eq!(sw, Sw::OK);
            assert_eq!(ec_point(&read), public);
            let mode = if tag == 0xc1 {
                consts::PW1_MODE81
            } else {
                consts::PW1_MODE82
            };
            let msg = [0x42; 64];
            let mut cmd = if tag == 0xc1 {
                vec![0, consts::INS_PSO, 0x9e, 0x9a, 64]
            } else {
                vec![0, consts::INS_INTERNAL_AUT, 0, 0, 64]
            };
            cmd.extend_from_slice(&msg);
            if curve == Curve::X448 {
                cmd = ecdh_decipher(&[5; 56]);
            }
            assert_eq!(
                run(&mut app, &mut fs, &cmd).1,
                Sw::SECURITY_STATUS_NOT_SATISFIED
            );
            verify_pin(&mut app, &mut fs, mode, consts::PW1_DEFAULT);
            let (reply, sw) = run(&mut app, &mut fs, &cmd);
            assert_eq!(sw, Sw::OK);
            if curve == Curve::X448 {
                assert_eq!(reply.len(), 56);
                assert_eq!(
                    run(&mut app, &mut fs, &ecdh_decipher(&[0; 56])).1,
                    Sw::MEMORY_FAILURE
                );
                let peer = PrivKey::from_scalar(Curve::X448, &[7; 56]).unwrap();
                let mut point = [0; 56];
                peer.public_point(&mut point).unwrap();
                let mut shared = [0; 56];
                peer.ecdh(&public, &mut shared).unwrap();
                assert_eq!(
                    run(&mut app, &mut fs, &ecdh_decipher(&point)),
                    (shared.to_vec(), Sw::OK)
                );
            } else {
                assert_eq!(reply.len(), 114);
                if import {
                    let mut sig = [0; MAX_EC_SIG];
                    let n = original.sign(&msg, &mut sig).unwrap();
                    assert_eq!(reply, &sig[..n]);
                }
            }
        }
    }
}
