// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;

/// A fragment advances exactly once, stays within Le and cannot move expiry.
#[kani::proof]
#[kani::unwind(34)]
fn fragments_are_bounded_and_consumed_once() {
    let total = usize::from(kani::any::<u16>());
    let offset = usize::from(kani::any::<u16>());
    let cap = usize::from(kani::any::<u16>()).min(MAX_BODY);
    kani::assume((2..=MAX_COMMAND).contains(&total) && offset < total && cap >= 5);
    let mut channel = Channel::new();
    channel.state = State::Ready {
        total,
        offset,
        outcome: Outcome::Completed,
        tail: Tail::None,
    };
    let deadline = channel.deadline();
    let result = channel.poll(offset, cap, kani::any(), 100, None);
    let Ok(Action::Reply(Reply::Fragment {
        offset: at,
        end,
        total: n,
        ..
    })) = result
    else {
        panic!("valid fragment refused");
    };
    assert!(at == offset && n == total);
    assert!(at < end && end <= total && end - at + 4 <= cap);
    assert_eq!(channel.occupied(), end != total);
    if end < total {
        assert_eq!(end - at + 4, cap);
        assert_eq!(channel.deadline(), deadline);
        assert!(channel.poll(at, cap, false, 101, None).is_err());
    }
    kani::cover!(total == MAX_COMMAND && cap == MAX_BODY && end < total);
    kani::cover!(end == total && cap == 5);
}

/// A lost session cannot publish a late result, even if the worker completes.
#[kani::proof]
#[kani::unwind(34)]
fn completion_cannot_resurrect_a_revoked_exchange() {
    let mut channel = Channel::new();
    let ctap = kani::any();
    channel.state = if ctap {
        State::CtapRunning
    } else {
        State::Running {
            chain: kani::any(),
            cancelling: kani::any(),
        }
    };
    let deadline = if ctap { 500_u64 } else { 5_000 };
    assert!(!channel.expire(deadline - 1));
    if kani::any() {
        assert!(channel.expire(deadline));
    } else {
        channel.select(Target::None);
    }
    assert!(!channel.finish(&[0x90, 0], deadline + 1, Outcome::Completed));
    assert!(!channel.occupied());
    assert!(
        channel
            .poll(0, MAX_BODY, false, deadline + 2, None)
            .is_err()
    );
}

/// A request during processing cannot cancel a later prompt.
#[kani::proof]
#[kani::unwind(34)]
fn only_a_current_prompt_accepts_a_new_cancel() {
    let mut channel = Channel::new();
    channel.state = State::Running {
        chain: kani::any(),
        cancelling: false,
    };
    let requested = kani::any();
    let prompt = kani::any::<bool>().then_some(Prompt::Pin);
    let cancel = channel.poll(0, MAX_BODY, requested, 1, prompt);
    let accepted = requested && prompt.is_some();
    assert_eq!(cancel == Ok(Action::Cancel), accepted);
    let next = channel.poll(0, MAX_BODY, false, 2, Some(Prompt::Confirmation));
    assert_eq!(next == Ok(Action::Cancel), accepted);
    kani::cover!(accepted);
    kani::cover!(requested && !accepted);
}
