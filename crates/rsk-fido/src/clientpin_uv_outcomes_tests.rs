// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;

struct Interrupted(crate::Presence);

impl crate::UserPresence for Interrupted {
    fn request(&mut self, _: crate::Confirm<'_>) -> crate::Presence {
        unreachable!("a token request needs a ceremony")
    }

    fn request_ceremony(&mut self, confirm: crate::Confirm<'_>) -> crate::Presence {
        assert!(matches!(
            confirm.kind,
            crate::ConfirmKind::Permission { .. }
        ));
        self.0
    }

    fn shows_confirm(&self) -> bool {
        true
    }

    fn uv_available(&self) -> bool {
        true
    }

    fn collect_pin(&mut self, _: usize, _: &mut [u8]) -> PinEntry {
        unreachable!("the pad cannot precede consent")
    }
}

#[test]
fn interrupted_consent_preserves_the_transport_cancel_on_both_token_paths() {
    for (outcome, want) in [
        (crate::Presence::Timeout, CtapError::OperationDenied),
        (crate::Presence::Declined, CtapError::OperationDenied),
        (crate::Presence::Cancelled, CtapError::KeepAliveCancel),
    ] {
        for builtin in [false, true] {
            let (mut fs, mut rng, mut state, plat) = setup_with_pin(PIN);
            let request = if builtin {
                plat.get_uv_token_req(PERM_GA as u64)
            } else {
                plat.get_token_perms_req(WRONG_PIN, PERM_GA as u64)
            };
            let mut out = [0x55; 256];
            assert_eq!(
                run_with(
                    &mut Interrupted(outcome),
                    &mut fs,
                    &mut rng,
                    &mut state,
                    &request,
                    &mut out
                ),
                Err(want),
                "builtin={builtin}, consent={outcome:?}"
            );
            assert_eq!(ef_pin_retries(&mut fs), MAX_PIN_RETRIES);
            assert!(!state.paut.in_use);
            assert_eq!(out, [0x55; 256]);
        }
    }
}

#[test]
fn interrupted_builtin_uv_never_spends_a_retry_or_issues_a_token() {
    for (outcome, want) in [
        (PinEntry::Timeout, CtapError::UserActionTimeout),
        (PinEntry::Cancelled, CtapError::KeepAliveCancel),
        (PinEntry::Unsupported, CtapError::UnsupportedOption),
    ] {
        let (mut fs, mut rng, mut state, plat) = setup_with_pin(PIN);
        let mut pad = UvPad::ending(outcome);
        let mut out = [0x55; 256];
        assert_eq!(
            run_with(
                &mut pad,
                &mut fs,
                &mut rng,
                &mut state,
                &plat.get_uv_token_req(PERM_GA as u64),
                &mut out
            ),
            Err(want)
        );
        assert_eq!(ef_pin_retries(&mut fs), MAX_PIN_RETRIES);
        assert!(!state.paut.in_use);
        assert_eq!(out, [0x55; 256]);
    }
}

#[test]
fn builtin_uv_lockout_is_reported_in_the_uv_retry_response() {
    let (mut fs, mut rng, mut state, plat) = setup_with_pin(PIN);
    let mut pad = UvPad::typing(WRONG_PIN);
    let mut out = [0; 256];
    for want in [
        CtapError::UvInvalid,
        CtapError::UvInvalid,
        CtapError::UvBlocked,
    ] {
        assert_eq!(
            run_with(
                &mut pad,
                &mut fs,
                &mut rng,
                &mut state,
                &plat.get_uv_token_req(PERM_GA as u64),
                &mut out
            ),
            Err(want)
        );
    }
    assert!(state.needs_power_cycle);
    assert!(!state.paut.in_use);
    assert_eq!(ef_pin_retries(&mut fs), MAX_PIN_RETRIES - 3);
    let req = build(&[(1, V::U(plat.wire)), (2, V::U(7))]);
    let n = run_with(&mut pad, &mut fs, &mut rng, &mut state, &req, &mut out).unwrap();
    let mut d = Decoder::new(&out[..n]);
    assert_eq!(d.map().unwrap(), Some(2));
    assert_eq!(d.u8().unwrap(), 5);
    assert_eq!(d.u8().unwrap(), MAX_PIN_RETRIES - 3);
    assert_eq!(d.u8().unwrap(), 4);
    assert!(d.bool().unwrap());
    assert_eq!(d.position(), n);
}
