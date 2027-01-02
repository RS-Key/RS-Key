// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;
use rsk_sdk::presence::{AccountChoice, AccountPicker, Accounts};

struct Display {
    choice: AccountChoice,
    slots: Vec<u16>,
    approvals: usize,
}

impl Display {
    fn new(choice: AccountChoice) -> Self {
        Self {
            choice,
            slots: Vec::new(),
            approvals: 0,
        }
    }
}

impl crate::UserPresence for Display {
    fn account_picker(&mut self) -> Option<&mut dyn AccountPicker> {
        Some(self)
    }

    fn shows_confirm(&self) -> bool {
        true
    }

    fn request(&mut self, confirm: crate::Confirm<'_>) -> crate::Presence {
        assert_eq!(confirm.title, "Sign in?");
        self.approvals += 1;
        crate::Presence::Confirmed
    }
}

impl AccountPicker for Display {
    fn select_account(
        &mut self,
        rp: &str,
        count: u16,
        accounts: &mut dyn Accounts,
    ) -> AccountChoice {
        assert_eq!(rp, "example.com");
        assert!(count > 1);
        assert!(accounts.account(count).is_none());
        for i in 0..count {
            let account = accounts.account(i).unwrap();
            assert!(matches!(account.name, b"user" | b"bob"));
            assert!(account.display_name.is_empty());
            self.slots.push(account.slot);
        }
        self.choice
    }
}

#[test]
fn display_selects_one_account_before_signing() {
    let (mut fs, mut rng) = setup();
    let keys = [1, 2, 3].map(|i| parse_mc(&run_make(&mut fs, &mut rng, &mc_request_user(&[i]))));
    let mut display = Display::new(AccountChoice::Selected(1));
    let mut state = crate::FidoState::new();
    let mut out = [0; 1024];
    let mut ctx = Ctx {
        presence: &mut display,
        dev: dev(),
        fs: &mut fs,
        rng: &mut rng,
        state: &mut state,
        now_ms: 20,
    };
    let n = get_assertion(&mut ctx, &ga_request(None), &mut out).unwrap();
    let reply = &out[..n];
    assert_eq!(user_and_count(reply), (vec![2], None));
    let (id, x, y) = &keys[1];
    assert_eq!(cred_id_of(reply), *id);
    assert_eq!(verify_assertion(reply, x, y), 5);
    assert_eq!(assertion_sign_count(reply), 1);
    let mut d = Decoder::new(reply);
    assert_eq!(d.map().unwrap(), Some(5));
    for k in 1..4 {
        assert_eq!(d.u8().unwrap(), k);
        d.skip().unwrap();
    }
    assert_eq!(d.u8().unwrap(), 4);
    assert_eq!(d.map().unwrap(), Some(1));
    assert_eq!(d.str().unwrap(), "id");
    assert_eq!(d.bytes().unwrap(), &[2]);
    assert_eq!(d.u8().unwrap(), 6);
    assert!(d.bool().unwrap());
    assert_eq!(d.position(), n);
    assert!(!ctx.state.gna.active);
    assert_eq!(
        get_next_assertion(&mut ctx, &mut out),
        Err(CtapError::NotAllowed)
    );
    assert_eq!(display.slots, [2, 1, 0]);
    assert_eq!(display.approvals, 1);
    for ((id, _, _), expected) in keys.iter().zip([1, 2, 1]) {
        let resp = run_assert(&mut fs, &mut rng, &ga_request(Some(id)));
        assert_eq!(assertion_sign_count(&resp), expected);
    }
}

#[test]
fn display_reaches_the_oldest_match_beyond_the_allow_list_limit() {
    let (mut fs, mut rng) = setup();
    let last = MAX_CREDENTIAL_LIST_LEN as u16;
    for i in 0..=last {
        run_make(&mut fs, &mut rng, &mc_request_user(&i.to_be_bytes()));
    }
    let mut display = Display::new(AccountChoice::Selected(last));
    let mut state = crate::FidoState::new();
    let mut out = [0; 1024];
    let mut ctx = Ctx {
        presence: &mut display,
        dev: dev(),
        fs: &mut fs,
        rng: &mut rng,
        state: &mut state,
        now_ms: 20,
    };
    let n = get_assertion(&mut ctx, &ga_request(None), &mut out).unwrap();
    assert_eq!(user_and_count(&out[..n]), (vec![0, 0], None));
    assert_eq!(display.slots, (0..=last).rev().collect::<Vec<_>>());
}

#[test]
fn only_eligible_accounts_reach_the_screen_and_uv_still_requires_approval() {
    for protection in [CRED_PROT_UV_OPTIONAL_WITH_LIST, CRED_PROT_UV_REQUIRED] {
        let (mut fs, mut rng) = setup();
        let mut state = crate::FidoState::new();
        let visible = parse_mc(&run_make(&mut fs, &mut rng, &mc_request_user(&[1])));
        let protected = parse_mc(&run_make(
            &mut fs,
            &mut rng,
            &mc_request_credprotect(protection),
        ));
        let mut display = Display::new(AccountChoice::Selected(0));
        let mut out = [0; 1024];
        let mut ctx = Ctx {
            presence: &mut display,
            dev: dev(),
            fs: &mut fs,
            rng: &mut rng,
            state: &mut state,
            now_ms: 20,
        };
        let n = get_assertion(&mut ctx, &ga_request(None), &mut out).unwrap();
        assert_eq!(cred_id_of(&out[..n]), visible.0);
        assert_eq!(verify_assertion(&out[..n], &visible.1, &visible.2), 4);
        assert!(display.slots.is_empty());

        let token = arm_pin(&mut fs, &mut state);
        let mut param = [0; 32];
        let plen =
            rsk_crypto::pinproto::authenticate(PinProto::Two, &token, &CDH, &mut param).unwrap();
        let mut buf = [0; 256];
        let mut req = Encoder::new(Cursor::new(&mut buf[..]));
        req.map(5)
            .unwrap()
            .u8(1)
            .unwrap()
            .str("example.com")
            .unwrap()
            .u8(2)
            .unwrap()
            .bytes(&CDH)
            .unwrap()
            .u8(4)
            .unwrap()
            .map(1)
            .unwrap()
            .str("uvm")
            .unwrap()
            .bool(true)
            .unwrap()
            .u8(6)
            .unwrap()
            .bytes(&param[..plen])
            .unwrap()
            .u8(7)
            .unwrap()
            .u8(2)
            .unwrap();
        let mut ctx = Ctx {
            presence: &mut display,
            dev: dev(),
            fs: &mut fs,
            rng: &mut rng,
            state: &mut state,
            now_ms: 30,
        };
        let len = req.writer().position();
        let n = get_assertion(&mut ctx, &buf[..len], &mut out).unwrap();
        assert_eq!(cred_id_of(&out[..n]), protected.0);
        assert_eq!(verify_assertion(&out[..n], &protected.1, &protected.2), 5);
        let ad = assertion_auth_data(&out[..n]);
        assert_eq!(ad[32], FLAG_UP | FLAG_UV | FLAG_ED);
        let mut extensions = Decoder::new(&ad[37..]);
        assert_eq!(extensions.map().unwrap(), Some(1));
        assert_eq!(extensions.str().unwrap(), "uvm");
        assert_eq!(display.slots, [1, 0]);
        assert_eq!(display.approvals, 2);
        assert_eq!(state.paut.permissions & PERM_GA, 0);
    }
}

#[test]
fn silent_discovery_keeps_the_platform_walk_until_a_new_request() {
    let (mut fs, mut rng) = setup();
    let mut state = crate::FidoState::new();
    let mut display = Display::new(AccountChoice::Declined);
    let ids = [1, 2, 3].map(|i| parse_mc(&run_make(&mut fs, &mut rng, &mc_request_user(&[i]))).0);
    let mut out = [0; 1024];
    let mut ctx = Ctx {
        presence: &mut display,
        dev: dev(),
        fs: &mut fs,
        rng: &mut rng,
        state: &mut state,
        now_ms: 20,
    };
    let mut buf = [0; 256];
    buf[0] = crate::consts::CTAP_GET_ASSERTION;
    let mut silent = Encoder::new(Cursor::new(&mut buf[1..]));
    silent
        .map(3)
        .unwrap()
        .u8(1)
        .unwrap()
        .str("example.com")
        .unwrap()
        .u8(2)
        .unwrap()
        .bytes(&CDH)
        .unwrap()
        .u8(5)
        .unwrap()
        .map(1)
        .unwrap()
        .str("up")
        .unwrap()
        .bool(false)
        .unwrap();
    let len = silent.writer().position();
    let n = crate::process_cbor(&mut ctx, &buf[..=len], &mut out);
    assert_eq!(out[0], 0);
    assert_eq!(user_and_count(&out[1..n]), (vec![3], Some(3)));
    assert_eq!(assertion_auth_data(&out[1..n])[32] & FLAG_UP, 0);
    assert_eq!(Decoder::new(&out[1..n]).map().unwrap(), Some(5));
    let next = [crate::consts::CTAP_GET_NEXT_ASSERTION];
    let n = crate::process_cbor(&mut ctx, &next, &mut out);
    assert_eq!(user_and_count(&out[1..n]), (vec![2], None));
    assert_eq!(Decoder::new(&out[1..n]).map().unwrap(), Some(4));
    let allow = ga_request_list(&[("public-key", &ids[0]), ("public-key", &ids[2])]);
    let n = crate::process_cbor(
        &mut ctx,
        &[&[crate::consts::CTAP_GET_ASSERTION][..], &allow].concat(),
        &mut out,
    );
    assert_eq!(out[0], 0);
    assert_eq!(Decoder::new(&out[1..n]).map().unwrap(), Some(4));
    assert_eq!(crate::process_cbor(&mut ctx, &next, &mut out), 1);
    assert_eq!(out[0], CtapError::NotAllowed.as_u8());
    assert!(display.slots.is_empty());
}

#[test]
fn unfinished_selection_issues_no_assertion_and_spends_no_count() {
    let (mut fs, mut rng) = setup();
    let keys = [1, 2].map(|i| parse_mc(&run_make(&mut fs, &mut rng, &mc_request_user(&[i]))));
    for (choice, error) in [
        (AccountChoice::Declined, CtapError::OperationDenied),
        (AccountChoice::Timeout, CtapError::OperationDenied),
        (AccountChoice::Cancelled, CtapError::KeepAliveCancel),
        (AccountChoice::Unavailable, CtapError::Other),
        (AccountChoice::Selected(2), CtapError::Other),
    ] {
        let mut display = Display::new(choice);
        let mut state = crate::FidoState::new();
        let mut out = [0; 1024];
        let mut ctx = Ctx {
            presence: &mut display,
            dev: dev(),
            fs: &mut fs,
            rng: &mut rng,
            state: &mut state,
            now_ms: 20,
        };
        assert_eq!(
            get_assertion(&mut ctx, &ga_request(None), &mut out),
            Err(error)
        );
        assert!(!ctx.state.gna.active);
        assert_eq!(display.approvals, 0);
    }
    for (id, _, _) in keys {
        assert_eq!(
            assertion_sign_count(&run_assert(&mut fs, &mut rng, &ga_request(Some(&id)))),
            1
        );
    }
}
