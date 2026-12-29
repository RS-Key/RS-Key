// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;

#[test]
fn a_chained_select_does_not_replace_a_prepared_owner() {
    let mut ch = Channel::new();
    ch.select(Target::Oath);
    let mut id = [0; 16];
    ch.prepare(&prepare(CALC, None), 0, &A, &mut id).unwrap();
    let mut select = [0x10, 0xa4, 4, 0, 1, 0x7f];
    assert_eq!(send(&mut ch, &select, 1, None, &mut []), [0x69, 0x85]);
    assert!(ch.occupied());
    select[0] = 0;
    assert_eq!(ch.route(&mut select, 6, 2, None), Action::Blocking);
    assert!(!ch.occupied());
    assert_eq!(
        send(&mut ch, &control(2, &A), 3, None, &mut []),
        [0x6a, 0x88]
    );
}

#[test]
fn only_a_successful_chained_command_reserves_the_next_input() {
    for (cla, status, held) in [
        (0x10, [0x90, 0], true),
        (0x10, [0x69, 0x82], false),
        (0, [0x90, 0], false),
    ] {
        let mut ch = Channel::new();
        ch.select(Target::Other);
        run(&mut ch, &[cla, 0xdb, 0, 0, 1, 7], &A, None);
        let mut response = status;
        assert!(ch.finish(&response, 2, Outcome::Completed));
        assert_eq!(
            send(&mut ch, &poll(&A, 0, false), 3, None, &mut response),
            [0x10, 0, 0, 2, status[0], status[1], 0x90, 0]
        );
        assert_eq!(ch.occupied(), held);
        let next = [0, 0xdb, 0, 0, 1, 8];
        if held {
            assert_eq!(send(&mut ch, &next, 4, None, &mut []), [0x69, 0x85]);
            run(&mut ch, &next, &B, Some(&A));
        } else {
            assert_eq!(
                ch.prepare(&prepare(&next, Some(&A)), 4, &B, &mut [0; 16]),
                Err(STALE)
            );
        }
    }
}

#[test]
fn only_the_last_fragment_releases_the_response_buffer() {
    let mut ch = Channel::new();
    ch.select(Target::Other);
    run(&mut ch, CALC, &A, None);
    assert_eq!(ch.receipt().reads_response(), None);
    assert!(ch.finish(&[0x5a; 253], 2, Outcome::Completed));
    for (offset, last) in [(0, false), (252, true)] {
        let mut req = poll(&A, offset, false);
        let n = req.len();
        let Action::Reply(reply) = ch.route(&mut req, n, 3, None) else {
            panic!("fragment poll did not reply")
        };
        assert_eq!(reply.reads_response(), Some(last));
    }
}

#[test]
fn discovery_fits_the_exact_response_buffer_with_or_without_ctap() {
    for (ctap, flags) in [(false, 1), (true, 3)] {
        let reply = Reply::Capabilities {
            available: true,
            ctap,
        };
        let mut out = [0; 17];
        assert_eq!(reply.write(&mut out[..16], &mut []), None);
        assert_eq!(reply.write(&mut out, &mut []), Some(17));
        assert_eq!(
            out,
            [
                0x52, 0x4b, 1, flags, 1, 0x0b, 0xf6, 0x0b, 0xf4, 0x0c, 0, 0, 50, 0x13, 0x88, 0x90,
                0,
            ]
        );
    }
}

#[test]
fn an_expired_owner_cannot_turn_a_continuation_into_new_work() {
    let mut ch = Channel::new();
    ch.select(Target::Oath);
    run(&mut ch, CALC, &A, None);
    assert!(ch.expire(5001));
    let mut req = prepare(&[0, 0xa5, 0, 0], Some(&A));
    let len = req.len();
    assert_eq!(ch.route(&mut req, len, 5002, None), Action::Prepare);
    let mut id = [0; 16];
    assert_eq!(ch.prepare(&req, 5002, &B, &mut id), Err(STALE));
    assert_eq!(id, [0; 16]);
    assert!(!ch.occupied());
}

#[test]
fn the_busy_path_admits_an_extended_poll_but_no_larger_frame() {
    let mut ch = Channel::new();
    ch.select(Target::Oath);
    run(&mut ch, CALC, &A, None);
    let mut req = vec![0xa0, 0x7b, 1, 3, 0, 0, 18];
    req.extend(A);
    req.extend([0; 4]);
    assert_eq!(req.len(), 27);
    assert_eq!(
        ch.route(&mut req, 27, 2, None),
        Action::Reply(Reply::Progress(None))
    );
    req[3] = 2;
    assert_eq!(send(&mut ch, &req, 3, None, &mut []), [0x6a, 0x88]);
    req[6] += 1;
    req.push(0);
    assert_eq!(send(&mut ch, &req, 4, None, &mut []), [0x69, 0x85]);
    assert!(ch.expire(5002));
}

#[test]
fn discovery_distinguishes_fido_controls_from_wrappable_commands() {
    for (ctap, u2f) in [(true, false), (false, true), (true, true)] {
        let target = Target::Fido {
            ctap,
            u2f,
            chain_open: false,
        };
        for (header, expected) in [
            ([0x80, 0x10, 0, 0], ctap),
            ([0x80, 0x10, 0, 1], false),
            ([0x80, 0x10, 0x80, 0], false),
            ([0x80, 0x11, 0, 0], false),
            ([0x80, 0x12, 1, 0], false),
            ([0, 3, 0, 0], u2f),
            ([0, 0xc0, 0, 0], true),
        ] {
            assert_eq!(target.accepts(&header), expected, "{target:?} {header:?}");
        }
    }
    for header in [[0, 0xa4, 4, 0], [0xa0, 0x7b, 1, 1], [0x40, 0, 0, 0]] {
        assert!(!Target::Other.accepts(&header), "{header:?}");
    }
    assert!(Target::Other.accepts(&[0x90, 0x10, 0, 0]));
    assert!(Operation::identify(&[0, 0x7b, 1, 0]).is_none());
}

#[test]
fn outer_lengths_are_independent_of_inner_command_and_reply_limits() {
    let mut ch = Channel::new();
    ch.select(Target::Oath);
    let mut cap = CAP.to_vec();
    cap[9] = 14;
    assert_eq!(send(&mut ch, &cap, 1, None, &mut []), [0x67, 0]);
    cap[9] = 15;
    assert_eq!(send(&mut ch, &cap, 1, None, &mut []).len(), 17);
    for size in [3053, 3054] {
        let raw = control(2, &vec![0; size]);
        assert_eq!(Control::parse(&raw).is_ok(), size == 3053);
    }
    assert!(Control::parse(CALC).is_err());
    let mut req = prepare(CALC, None);
    let last = req.len() - 1;
    req[last] = 15;
    let mut id = [0; 16];
    assert_eq!(ch.prepare(&req, 2, &A, &mut id), Err(Sw::WRONG_LENGTH));
    req[last] = 16;
    req[6] += 1;
    assert_eq!(ch.prepare(&req, 2, &A, &mut id), Err(Sw::WRONG_LENGTH));
    req[6] -= 1;
    assert_eq!(ch.prepare(&req, 2, &A, &mut id), Ok(()));
    assert_eq!(id, A);
    let mut exec = control(2, &A);
    let n = exec.len();
    exec[n - 1] = 1;
    assert_eq!(
        ch.route(&mut exec, n, 3, None),
        Action::error(Sw::WRONG_LENGTH)
    );
    exec[n - 1] = 2;
    assert_eq!(ch.route(&mut exec, n, 4, None), Action::Execute(CALC.len()));
    assert_eq!(ch.receipt(), Reply::Progress(None));
    let mut frame = [0; 27];
    frame[..7].copy_from_slice(&[0xa0, 0x7b, 1, 3, 0, 0, 18]);
    frame[7..23].copy_from_slice(&A);
    frame[26] = 4;
    assert_eq!(send(&mut ch, &frame, 6, None, &mut []), [0x67, 0]);
    assert_eq!(ch.deadline(), 5004);
    frame[26] = 5;
    assert_eq!(send(&mut ch, &frame, 7, None, &mut []), [1, 0, 0x90, 0]);
    assert_eq!(ch.deadline(), 5007);
    assert!(!ch.finish(&[0; 3063], 8, Outcome::Completed));
    assert!(!ch.occupied());
}

#[test]
fn a_control_poll_cannot_take_a_ctap_reply_or_extend_its_lease() {
    let mut ch = Channel::new();
    ch.select(Target::Fido {
        ctap: true,
        u2f: true,
        chain_open: false,
    });
    for mut cmd in [
        vec![0x80, 0x10, 0x80, 0, 0],
        vec![0x80, 0x10, 0x80, 1, 1, 1],
        vec![0x80, 0x10, 0, 0, 1, 1],
    ] {
        let len = cmd.len();
        assert_eq!(ch.route(&mut cmd, len, 0, None), Action::Blocking);
    }
    let mut start = [0x80, 0x10, 0x80, 0, 1, 1, 0];
    assert_eq!(ch.route(&mut start, 7, 1, None), Action::Execute(7));
    assert_eq!(send(&mut ch, CAP, 22, None, &mut [])[3], 3);
    assert_eq!(
        send(&mut ch, &poll(&A, 0, true), 23, None, &mut []),
        [0x6a, 0x88]
    );
    assert_eq!(
        send(&mut ch, &[0x80, 0x11, 0, 0, 1, 0], 24, None, &mut []),
        [0x67, 0]
    );
    assert_eq!(
        send(&mut ch, &[0x80, 0x12, 1, 0], 25, None, &mut []),
        [0x69, 0x85]
    );
    assert_eq!(ch.deadline(), 501);
    assert!(ch.finish(&[0x90, 0], 28, Outcome::Completed));
    let action = ch.route(&mut [0x80, 0x11, 0, 0, 0], 5, 30, None);
    assert_eq!(action, Action::Reply(Reply::CtapResult(2)));
    assert_eq!(Reply::CtapResult(2).reads_response(), Some(true));
}
