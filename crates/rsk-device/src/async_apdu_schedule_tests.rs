// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;
use crate::transport_session::{Job, Poll, Session};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    Finish,
    Read,
    Cancel,
    Repeat,
    Foreign,
    Revoke,
    Probe,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Expected {
    Waiting,
    Cancelling,
    Answer,
    Closed,
}

fn exercise(order: &[Event], reset: bool) -> bool {
    use Expected::*;
    let mut channel = Channel::new();
    channel.select(Target::Oath);
    run(&mut channel, CALC, &A, None);
    let mut jobs = Session::new();
    let owner = jobs.submit().unwrap();
    assert_eq!(jobs.next_job(), Some(Job::Dispatch(owner)));
    let mut expected = Waiting;
    let mut answer = [0x90, 0];
    let mut delivered = false;
    let mut now = 1;
    let mut deadline = now + 5_000;
    for event in order {
        now += 1;
        let prompt = Some(Prompt::Confirmation);
        match event {
            Event::Finish => {
                // A write can win a race against a cancellation request.
                let current = expected != Closed;
                assert_eq!(jobs.finish(owner), current);
                assert_eq!(channel.finish(&answer, now, Outcome::Completed), current);
                if current {
                    expected = Answer;
                    deadline = now + 5_000;
                }
            }
            Event::Revoke => {
                if reset {
                    channel.select(Target::None);
                    jobs.reset();
                } else {
                    now = deadline;
                    assert!(!channel.expire(now - 1));
                    assert_eq!(channel.expire(now), expected != Closed);
                    jobs.abandon(owner);
                }
                expected = Closed;
            }
            Event::Read | Event::Cancel => {
                let cancel = *event == Event::Cancel;
                let reply = send(&mut channel, &poll(&A, 0, cancel), now, prompt, &mut answer);
                match expected {
                    Closed => assert_eq!(reply, [0x6a, 0x88]),
                    Waiting | Cancelling => {
                        deadline = now + 5_000;
                        if cancel || expected == Cancelling {
                            assert_eq!(reply, [1, 2, 0x90, 0]);
                            expected = Cancelling;
                        } else {
                            assert_eq!(reply, [3, 1, 0x90, 0]);
                        }
                    }
                    Answer => {
                        assert_eq!(jobs.poll(owner), Poll::Ready);
                        assert_eq!(reply, [0x10, 0, 0, 2, 0x90, 0, 0x90, 0]);
                        assert_eq!(answer, [0, 0]);
                        assert!(jobs.release(owner));
                        assert!(!delivered);
                        delivered = true;
                        expected = Closed;
                    }
                }
            }
            Event::Repeat | Event::Foreign => {
                let raw = if *event == Event::Foreign {
                    poll(&B, 0, true)
                } else {
                    control(2, &A)
                };
                assert_eq!(
                    send(&mut channel, &raw, now, prompt, &mut answer),
                    [0x6a, 0x88]
                );
            }
            Event::Probe => {
                let reply = send(&mut channel, CAP, now, prompt, &mut answer);
                assert_eq!(&reply[..3], b"RK\x01");
            }
        }
        assert_eq!(channel.occupied(), expected != Closed);
        if expected != Closed {
            assert_eq!(channel.deadline(), deadline);
            assert!(jobs.submit().is_none());
        }
    }
    if !delivered {
        assert_eq!(jobs.next_job(), Some(Job::Discard(owner)));
        assert!(jobs.release(owner));
    }
    if reset {
        assert_eq!(jobs.next_job(), Some(Job::Reset));
        jobs.reset_complete();
    }
    assert!(jobs.idle());
    assert_eq!(jobs.poll(owner), Poll::Abandoned);
    assert_ne!(jobs.submit().unwrap(), owner);
    delivered
}

#[test]
fn every_order_of_cancel_completion_and_revocation_releases_the_slot() {
    use Event::*;
    let events = [Finish, Read, Cancel, Repeat, Foreign, Revoke, Probe];
    for reset in [false, true] {
        let mut delivered = 0;
        // Factoradic digits enumerate each ordering once.
        for mut rank in 0..5_040 {
            let mut order = events;
            for n in (2..=order.len()).rev() {
                order.swap(n - 1, rank % n);
                rank /= n;
            }
            delivered += usize::from(exercise(&order, reset));
        }
        // Among Finish, Revoke and the two reads, six of 24 orders deliver.
        assert_eq!(delivered, 1_260);
    }
}
