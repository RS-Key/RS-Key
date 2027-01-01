// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;

#[test]
fn discovery_after_restart_follows_registration_order() {
    assert_discovery_walk(&[80_000, 10, 4], &[2, 1, 0]);
}

#[test]
fn discovery_serves_all_twenty_four_credentials() {
    let times: Vec<_> = (1..=24).collect();
    assert_discovery_walk(&times, &(0..24).rev().collect::<Vec<_>>());
}

#[cfg(not(feature = "largeblob-ext"))]
#[test]
fn discovery_returns_each_requested_blob_key_on_its_own_leg() {
    let (mut fs, mut rng) = setup();
    let mut keys = Vec::new();
    for (user, opted) in [(1, true), (2, false), (3, true), (4, false)] {
        let req = if opted {
            mc_request_lbk_user(&[user])
        } else {
            mc_request_user(&[user])
        };
        keys.push((parse_mc(&run_make(&mut fs, &mut rng, &req)), opted));
    }
    let seed = crate::seed::load_keydev(&dev(), &mut fs).unwrap();
    let mut state = crate::FidoState::new();
    let mut presence = crate::AlwaysConfirm;
    let mut ctx = Ctx {
        dev: dev(),
        fs: &mut fs,
        rng: &mut rng,
        state: &mut state,
        presence: &mut presence,
        now_ms: 20,
    };
    for request in [true, false] {
        let mut req = ga_request(None);
        if request {
            req[0] = 0xa3;
            req.extend_from_slice(b"\x04\xa1\x6clargeBlobKey\xf5");
        }
        let mut out = [0; 1024];
        for (i, ((id, x, y), opted)) in keys.iter().rev().enumerate() {
            let n = if i == 0 {
                get_assertion(&mut ctx, &req, &mut out)
            } else {
                get_next_assertion(&mut ctx, &mut out)
            }
            .unwrap();
            verify_assertion(&out[..n], x, y);
            assert_eq!(cred_id_of(&out[..n]), *id);
            let mut d = Decoder::new(&out[..n]);
            let mut key = None;
            for _ in 0..d.map().unwrap().unwrap() {
                if d.u8().unwrap() == 7 {
                    key = Some(d.bytes().unwrap());
                } else {
                    d.skip().unwrap();
                }
            }
            let expected = (request && *opted).then(|| derive_large_blob_key(seed.expose(), id));
            assert_eq!(key, expected.as_ref().map(|k| &k[..]), "leg {i}");
            assert_eq!(d.position(), n);
        }
    }
}

#[test]
fn same_tick_registrations_return_each_discovered_credential_once() {
    assert_discovery_walk(&[10, 10], &[1, 0]);
}

#[test]
fn discovery_includes_the_oldest_credential_beyond_the_list_limit() {
    let times: Vec<_> = (0..=MAX_CREDENTIAL_LIST_LEN).map(|i| i as u64).collect();
    let expected: Vec<_> = (0..=MAX_CREDENTIAL_LIST_LEN).rev().collect();
    assert_discovery_walk(&times, &expected);
}

#[test]
fn discovery_keeps_registration_order_across_repeated_clock_restarts() {
    let times: Vec<_> = (0..=MAX_CREDENTIAL_LIST_LEN)
        .rev()
        .map(|i| i as u64)
        .collect();
    let expected: Vec<_> = (0..=MAX_CREDENTIAL_LIST_LEN).rev().collect();
    assert_discovery_walk(&times, &expected);
}

#[test]
fn discovery_orders_same_tick_registrations_consistently_with_the_first_reply() {
    let times = [10; MAX_CREDENTIAL_LIST_LEN + 1];
    let expected: Vec<_> = (0..=MAX_CREDENTIAL_LIST_LEN).rev().collect();
    assert_discovery_walk(&times, &expected);
}

#[test]
fn equal_creation_times_preserve_allow_list_order_without_arming_a_walk() {
    use crate::credential::{
        CredExt, CredInput, credential_create, credential_store, derive_resident,
    };
    let (mut fs, mut rng) = setup();
    let seed = crate::seed::load_keydev(&dev(), &mut fs).unwrap();
    let rp = sha256(b"example.com");
    let mut state = crate::FidoState::new();
    let mut presence = crate::AlwaysConfirm;
    let mut out = [0; 1024];
    let mut ctx = Ctx {
        presence: &mut presence,
        dev: dev(),
        fs: &mut fs,
        rng: &mut rng,
        state: &mut state,
        now_ms: 10,
    };
    let mut credentials = Vec::new();
    // Older images stored uptime verbatim, so ties can survive an upgrade.
    for user in [1, 2] {
        let input = CredInput {
            rp_id: "example.com",
            user_id: &[user],
            user_name: "user",
            user_display_name: "",
            use_sign_count: true,
            rk: true,
            created_ms: 10,
            alg: ALG_ES256,
            curve: i64::from(CURVE_P256),
            ext: CredExt::default(),
        };
        let mut boxed = [0; crate::credential::CRED_BOX_MAX];
        let n =
            credential_create(seed.expose(), &dev(), &input, &rp, &[user; 12], &mut boxed).unwrap();
        let id = derive_resident(&boxed[..n], &dev());
        let mut raw = fido_load_key(seed.expose(), &id).unwrap();
        let key = CredKey::from_raw(input.curve, raw.expose()).unwrap();
        raw.wipe();
        let mut public = [0; 65];
        assert_eq!(key.public_point(&mut public), Some(65));
        credential_store(
            seed.expose(),
            &dev(),
            ctx.fs,
            ctx.rng,
            &boxed[..n],
            &rp,
            input.rp_id,
            input.user_id,
            &public,
        )
        .unwrap();
        credentials.push((
            id.to_vec(),
            public[1..33].try_into().unwrap(),
            public[33..].try_into().unwrap(),
        ));
    }
    let n = get_assertion(&mut ctx, &ga_request(None), &mut out).unwrap();
    assert_eq!(user_and_count(&out[..n]), (vec![2], Some(2)));
    let n = get_next_assertion(&mut ctx, &mut out).unwrap();
    assert_eq!(user_and_count(&out[..n]), (vec![1], None));
    for order in [[0, 1], [1, 0]] {
        let request = ga_request_list(&[
            ("public-key", &credentials[order[0]].0),
            ("public-key", &credentials[order[1]].0),
        ]);
        let n = get_assertion(&mut ctx, &request, &mut out).unwrap();
        let (id, x, y) = &credentials[order[1]];
        assert_eq!(cred_id_of(&out[..n]), *id);
        assert_eq!(user_and_count(&out[..n]).1, None);
        verify_assertion(&out[..n], x, y);
        assert!(!ctx.state.gna.active);
        assert_eq!(
            get_next_assertion(&mut ctx, &mut out),
            Err(CtapError::NotAllowed)
        );
    }
}

fn assert_discovery_walk(times: &[u64], expected: &[usize]) {
    let (mut fs, mut rng) = setup();
    let mut state = crate::FidoState::new();
    let mut presence = crate::AlwaysConfirm;
    let mut out = [0; 1024];
    let mut ctx = Ctx {
        presence: &mut presence,
        dev: dev(),
        fs: &mut fs,
        rng: &mut rng,
        state: &mut state,
        now_ms: 0,
    };
    let mut credentials = Vec::new();
    for (slot, &time) in times.iter().enumerate() {
        ctx.now_ms = time;
        let user = u8::try_from(slot + 1).unwrap();
        let n = make_credential(&mut ctx, &mc_request_user(&[user]), &mut out).unwrap();
        credentials.push(parse_mc(&out[..n]));
    }
    ctx.now_ms = times.iter().copied().max().unwrap() + 1;
    let mut returned = Vec::new();
    for (leg, &slot) in expected.iter().enumerate() {
        let n = if leg == 0 {
            get_assertion(&mut ctx, &ga_request(None), &mut out).unwrap()
        } else {
            get_next_assertion(&mut ctx, &mut out).unwrap()
        };
        let response = &out[..n];
        let (user, count) = user_and_count(response);
        assert_eq!(
            user,
            [u8::try_from(slot + 1).unwrap()],
            "discovery leg {leg}"
        );
        assert_eq!(count, (leg == 0).then_some(expected.len() as u32));
        let (id, x, y) = &credentials[slot];
        assert_eq!(cred_id_of(response), *id);
        assert!(!returned.contains(id), "a credential must not be repeated");
        returned.push(id.clone());
        verify_assertion(response, x, y);
    }
    assert_eq!(
        get_next_assertion(&mut ctx, &mut out),
        Err(CtapError::NotAllowed)
    );
}
