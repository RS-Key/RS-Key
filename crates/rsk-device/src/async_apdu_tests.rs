// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;

#[path = "async_apdu_schedule_tests.rs"]
mod schedules;

#[path = "async_apdu_limits_tests.rs"]
mod limits;

#[test]
fn ctap_progress_belongs_to_the_selected_fido_transaction() {
    let mut ch = Channel::new();
    let mut start = [0x80, 0x10, 0x80, 0, 1, 1, 0];
    let poll = [0x80, 0x11, 0, 0, 0];
    assert_eq!(ch.route(&mut start, 7, 0, None), Action::Blocking);
    ch.select(Target::Fido {
        ctap: true,
        u2f: true,
        chain_open: false,
    });
    assert_eq!(ch.route(&mut start, 7, 0, None), Action::Execute(7));
    assert_eq!(ch.receipt(), Reply::CtapProgress(false));
    assert_eq!(send(&mut ch, &poll, 100, None, &mut []), [1, 0x91, 0]);
    assert_eq!(
        send(&mut ch, &poll, 200, Some(Prompt::Pin), &mut []),
        [2, 0x91, 0]
    );
    assert_eq!(
        send(&mut ch, &[0x80, 0x11, 0x11, 1, 0], 300, None, &mut []),
        [0x6a, 0x86]
    );
    assert_eq!(
        send(&mut ch, &control(3, &[0; 18]), 400, None, &mut []),
        [0x6a, 0x88]
    );
    assert_eq!(ch.deadline(), 700);
    assert!(!ch.expire(699));
    assert!(ch.expire(700));
    assert_eq!(ch.route(&mut start, 7, 701, None), Action::Execute(7));
    let mut result = [0, 5, 0x61, 0];
    assert!(ch.finish(&result, 702, Outcome::Completed));
    assert_eq!(
        send(&mut ch, &poll, 703, None, &mut result),
        [0, 5, 0x61, 0]
    );
    assert_eq!(result, [0; 4]);
    assert_eq!(ch.route(&mut start, 7, 704, None), Action::Execute(7));
    assert_eq!(
        send(&mut ch, &[0x80, 0x11, 0x11, 0, 0], 705, None, &mut []),
        [0x2d, 0x90, 0]
    );
    assert!(!ch.finish(&result, 706, Outcome::Completed));
}

#[test]
fn the_final_byte_of_a_chained_request_is_not_a_get_info_command() {
    let mut ch = Channel::new();
    let mut last = [0x80, 0x10, 0x80, 0, 1, 4, 0];
    for chain_open in [false, true] {
        ch.select(Target::Fido {
            ctap: true,
            u2f: true,
            chain_open,
        });
        let result = ch.route(&mut last, 7, 0, None);
        assert_eq!(
            result,
            if chain_open {
                Action::Execute(7)
            } else {
                Action::Blocking
            }
        );
    }
}

#[test]
fn an_oversized_duplicate_cannot_enter_the_status_path() {
    let mut ch = Channel::new();
    ch.select(Target::Oath);
    run(&mut ch, CALC, &A, None);
    let mut body = A.to_vec();
    body.extend([7; 64]);
    assert_eq!(
        send(&mut ch, &control(2, &body), 3, None, &mut []),
        [0x69, 0x85]
    );
    assert!(ch.expire(5001));
}

const CAP: &[u8] = &[0xa0, 0x7b, 1, 0, 4, 0, 0xa2, 0, 1, 0];
const CALC: &[u8] = &[
    0, 0xa2, 0, 1, 13, 0x71, 1, b'x', 0x74, 8, 0, 0, 0, 0, 0, 0, 0, 1,
];
const A: [u8; 16] = [0x53; 16];
const B: [u8; 16] = [0x72; 16];

fn control(op: u8, data: &[u8]) -> Vec<u8> {
    let mut raw = vec![0xa0, 0x7b, 1, op];
    if let Ok(n) = u8::try_from(data.len()) {
        raw.push(n);
        raw.extend(data);
        raw.push(0);
    } else {
        raw.push(0);
        raw.extend(u16::try_from(data.len()).unwrap().to_be_bytes());
        raw.extend(data);
        raw.extend([0, 0]);
    }
    raw
}

fn prepare(cmd: &[u8], owner: Option<&[u8; 16]>) -> Vec<u8> {
    let mut body = Vec::new();
    if let Some(id) = owner {
        body.extend(id);
    }
    body.extend(u16::try_from(cmd.len()).unwrap().to_be_bytes());
    body.extend(cmd.iter().take(32));
    control(if owner.is_some() { 5 } else { 1 }, &body)
}

fn send(
    ch: &mut Channel,
    req: &[u8],
    now: u64,
    prompt: Option<Prompt>,
    response: &mut [u8],
) -> Vec<u8> {
    let action = ch.route(&mut req.to_vec(), req.len(), now, prompt);
    let mut out = [0; 3062];
    let reply = match action {
        Action::Reply(r) => r,
        Action::Cancel => Reply::Cancelling,
        _ => panic!("unexpected dispatch"),
    };
    let n = reply.write(&mut out, response).unwrap();
    out[..n].to_vec()
}

fn run(ch: &mut Channel, cmd: &[u8], id: &[u8; 16], owner: Option<&[u8; 16]>) {
    let mut out = [0; 16];
    let mut req = prepare(cmd, owner);
    let n = req.len();
    assert_eq!(ch.route(&mut req, n, 0, None), Action::Prepare);
    ch.prepare(&req, 0, id, &mut out).unwrap();
    assert_eq!(&out, id);
    let mut data = id.to_vec();
    data.extend(cmd.iter().skip(32));
    let mut exec = control(2, &data);
    let len = exec.len();
    assert!(len <= 3062);
    exec.resize(3062, 0);
    assert_eq!(
        ch.route(&mut exec, len, 1, None),
        Action::Execute(cmd.len())
    );
    assert_eq!(&exec[..cmd.len()], cmd);
    assert_eq!(ch.prefix.expose(), &[0; 32]);
}

fn poll(id: &[u8; 16], offset: u16, cancel: bool) -> Vec<u8> {
    let mut body = id.to_vec();
    body.extend(offset.to_be_bytes());
    control(if cancel { 4 } else { 3 }, &body)
}

#[test]
fn discovery_and_polling_do_not_replay_or_accept_another_owner() {
    let mut ch = Channel::new();
    let mut answer = [0x69, 0x82];
    assert_eq!(send(&mut ch, CAP, 0, None, &mut [])[4], 0);
    ch.select(Target::Oath);
    let record = [
        0x52, 0x4b, 1, 1, 1, 0x0b, 0xf6, 0x0b, 0xf4, 0x0c, 0, 0, 50, 0x13, 0x88, 0x90, 0,
    ];
    assert_eq!(send(&mut ch, CAP, 0, None, &mut []), record);
    run(&mut ch, CALC, &A, None);
    let prompt = Some(Prompt::Presence);
    assert_eq!(send(&mut ch, CAP, 2, prompt, &mut []), record);
    assert_eq!(
        send(&mut ch, &control(2, &A), 3, None, &mut []),
        [0x6a, 0x88]
    );
    assert_eq!(
        send(&mut ch, &poll(&B, 0, true), 4, prompt, &mut []),
        [0x6a, 0x88]
    );
    assert_eq!(
        send(&mut ch, &poll(&A, 0, true), 5, None, &mut []),
        [1, 0, 0x90, 0]
    );
    assert_eq!(
        send(&mut ch, &poll(&A, 0, false), 6, prompt, &mut []),
        [2, 1, 0x90, 0]
    );
    assert_eq!(
        send(&mut ch, &poll(&A, 0, true), 7, prompt, &mut []),
        [1, 2, 0x90, 0]
    );
    assert!(ch.finish(&answer, 8, Outcome::Cancelled));
    assert_eq!(ch.deadline(), 5008);
    assert_eq!(
        send(&mut ch, &poll(&A, 0, false), 9, None, &mut answer),
        [0x13, 0, 0, 2, 0x69, 0x82, 0x90, 0]
    );
    assert_eq!(answer, [0, 0]);
    assert_eq!(ch.id.expose(), &[0; 16]);
    run(&mut ch, CALC, &B, None);
    assert_eq!(
        send(&mut ch, &poll(&A, 0, true), 4, prompt, &mut []),
        [0x6a, 0x88]
    );
    assert_eq!(
        send(&mut ch, &poll(&B, 0, false), 5, prompt, &mut []),
        [2, 1, 0x90, 0]
    );
    let mut result = [0x90, 0];
    assert!(ch.finish(&result, 6, Outcome::Completed));
    assert_eq!(
        send(&mut ch, &poll(&B, 0, true), 7, None, &mut result),
        [0x10, 0, 0, 2, 0x90, 0, 0x90, 0]
    );
    assert_eq!(
        send(&mut ch, &poll(&B, 0, false), 8, None, &mut result),
        [0x6a, 0x88]
    );
}

#[test]
fn full_frames_fit_and_each_output_byte_is_available_once() {
    let mut ch = Channel::new();
    ch.select(Target::Other);
    let mut cmd = vec![0, 0xdb, 0, 0, 0, 0x0b, 0xef];
    cmd.resize(3062, 0x9a);
    run(&mut ch, &cmd, &A, None);
    let mut response = [0x51; 3062];
    response[3060..].copy_from_slice(&[0x61, 0x23]);
    assert!(ch.finish(&response, 2, Outcome::Completed));
    let first = poll(&A, 0, false);
    let part = send(&mut ch, &first, 3, None, &mut response);
    assert_eq!(part.len(), 258);
    assert_eq!(part[..4], [16, 4, 0x0b, 0xf6]);
    assert_eq!(part[4..256], [0x51; 252]);
    assert_eq!(response[..252], [0; 252]);
    assert_eq!(send(&mut ch, &first, 4, None, &mut response), [0x67, 0]);
    let short = poll(&A, 252, false);
    let mut ext = vec![0xa0, 0x7b, 1, 3, 0, 0, 18];
    ext.extend(&short[5..]);
    ext.push(0);
    let last = send(&mut ch, &ext, 5, None, &mut response);
    assert_eq!(last.len(), 2816);
    assert_eq!(last[..4], [16, 0, 0x0b, 0xf6]);
    assert_eq!(last[2812..], [0x61, 0x23, 0x90, 0]);
    assert_eq!(response, [0; 3062]);
    let get = [0, 0xc0, 0, 0, 0];
    assert_eq!(send(&mut ch, &get, 6, None, &mut []), [0x69, 0x85]);
    assert_eq!(
        ch.prepare(&prepare(&get, Some(&B)), 7, &B, &mut [0; 16]),
        Err(STALE)
    );
    run(&mut ch, &get, &B, Some(&A));
}

#[test]
fn response_continuations_are_specific_to_the_selected_applet() {
    let get = [0, 0xc0, 0, 0, 0];
    let remaining = [0, 0xa5, 0, 0, 0];
    for (target, correct, wrong) in [
        (Target::Oath, remaining, get),
        (Target::Other, get, remaining),
    ] {
        let mut ch = Channel::new();
        ch.select(target);
        run(&mut ch, &[0, 0xa1, 0, 0, 1], &A, None);
        let mut result = [0x72, 0x61, 3];
        assert!(ch.finish(&result, 2, Outcome::Completed));
        assert_eq!(
            send(&mut ch, &poll(&A, 0, false), 3, None, &mut result),
            [0x10, 0, 0, 3, 0x72, 0x61, 3, 0x90, 0]
        );
        let deadline = ch.deadline();
        for header in [wrong, [0x10, correct[1], 0, 0, 0], [0, 0xa1, 0, 0, 0]] {
            assert_eq!(
                ch.prepare(&prepare(&header, Some(&A)), 4, &B, &mut [0; 16]),
                Err(BUSY),
                "{target:?} accepted {header:?}"
            );
            assert_eq!(ch.deadline(), deadline);
        }
        if target == Target::Oath {
            let sm = [4, 0xa5, 0, 0, 0];
            assert_eq!(
                ch.prepare(&prepare(&sm, Some(&A)), 4, &B, &mut [0; 16]),
                Err(BUSY)
            );
        }
        run(&mut ch, &correct, &B, Some(&A));
        assert_eq!(
            send(&mut ch, &poll(&A, 0, false), 5, None, &mut []),
            [0x6a, 0x88]
        );
    }
}

#[test]
fn a_short_poll_does_not_consume_or_extend_the_ctap_result() {
    let mut ch = Channel::new();
    ch.select(Target::Fido {
        ctap: true,
        u2f: true,
        chain_open: false,
    });
    let mut start = [0x80, 0x10, 0x80, 0, 1, 1, 0];
    assert_eq!(ch.route(&mut start, 7, 0, None), Action::Execute(7));
    let mut answer = [0x55; 259];
    answer[257..].copy_from_slice(&[0x90, 0]);
    assert!(ch.finish(&answer, 100, Outcome::Completed));
    for (header, expected) in [
        ([0x80, 0x11, 0, 0, 0], [0x67, 0]),
        ([0, 0x11, 0, 0, 0], [0x69, 0x85]),
        ([0x80, 0x11, 1, 0, 0], [0x6a, 0x86]),
        ([0x80, 0x11, 0, 1, 0], [0x6a, 0x86]),
        ([0, 0xc0, 0, 0, 0], [0x69, 0x85]),
    ] {
        assert_eq!(send(&mut ch, &header, 300, None, &mut answer), expected);
        assert_eq!(ch.deadline(), 500);
        assert!(ch.ctap_active());
    }
    let expected = answer;
    let poll = [0x80, 0x11, 0, 0, 0, 1, 1];
    assert_eq!(send(&mut ch, &poll, 499, None, &mut answer), expected);
    assert_eq!(answer, [0; 259]);
    assert!(!ch.occupied());
}

#[test]
fn no_fallback_for_bad_controls_or_expired_work() {
    let mut ch = Channel::new();
    ch.select(Target::Fido {
        ctap: true,
        u2f: false,
        chain_open: false,
    });
    for h in [
        [0, 0xa4, 4, 0],
        [0xa0, 0x7b, 1, 0],
        [0x80, 0x10, 0x80, 0],
        [0, 0x11, 0, 0],
        [0x80, 0x12, 1, 0],
        [0, 2, 0, 0],
    ] {
        assert_eq!(send(&mut ch, &control(0, &h), 1, None, &mut [])[4], 0);
        assert!(ch.prepare(&prepare(&h, None), 1, &A, &mut [0; 16]).is_err());
    }
    for n in 2..9 {
        assert_eq!(send(&mut ch, &CAP[..n], 2, None, &mut []), [0x67, 0]);
    }
    assert_eq!(
        send(&mut ch, &[0xa0, 0x7b, 2, 0, 1, 4], 2, None, &mut []),
        [0x6a, 0x86]
    );
    run(&mut ch, &[0x80, 0x10, 0, 0, 1, 4], &A, None);
    assert!(!ch.expire(5000));
    assert!(ch.expire(5001));
    assert!(!ch.finish(&[0x90, 0], 5001, Outcome::Completed));
    assert_eq!(
        send(&mut ch, &poll(&A, 0, false), 5002, None, &mut []),
        [0x6a, 0x88]
    );
    assert_eq!(ch.id.expose(), &[0; 16]);
}
