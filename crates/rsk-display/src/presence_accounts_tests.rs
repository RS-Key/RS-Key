// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;
use rsk_sdk::UserPresence;
use rsk_sdk::presence::{Account, AccountChoice, Accounts};
use rsk_ui::{ACCOUNT_CANCEL_RECT, PAGER_NEXT_RECT, PAGER_PREV_RECT, PK_LIST_TOP, PK_ROWS_MAX};

struct Rows(u16);

#[test]
fn account_labels_handle_missing_names_controls_and_long_input() {
    let name = |name, display_name| {
        super::super::accounts::label(Account {
            name,
            display_name,
            slot: 1,
        })
    };
    assert_eq!(name(b"  ", b"Alternative").as_str(), "Alternative");
    assert_eq!(name(b"", b"").as_str(), "Unnamed account");
    assert_eq!(name(b"Alex", b"Alternative").as_str(), "Alex");
    assert_eq!(name("A\u{202e}B\n".as_bytes(), b"").as_str(), "A???B?");
    let clipped = name(&[b'X'; rsk_ui::LABEL_MAX + 1], b"");
    assert!(clipped.truncated);
    assert_eq!(clipped.as_str().len(), rsk_ui::LABEL_MAX);
}

impl Accounts for Rows {
    fn account(&mut self, index: u16) -> Option<Account<'_>> {
        (index < self.0).then_some(Account {
            name: b"same label",
            display_name: b"",
            slot: index,
        })
    }
}

fn pick<'a>(ui: &'a RefCell<TestUi<'a>>, total: u16, rows: &mut Rows) -> AccountChoice {
    TouchPresence::new(ui)
        .account_picker()
        .unwrap()
        .select_account("example.com", total, rows)
}

#[test]
fn navigation_and_selection_require_a_new_contact_on_each_page() {
    let env = Env::new();
    let first = center(rsk_ui::row_rect(PK_LIST_TOP, 0));
    let second = center(rsk_ui::row_rect(PK_LIST_TOP, 1));
    let next = center(PAGER_NEXT_RECT);
    let prev = center(PAGER_PREV_RECT);
    let total = PK_ROWS_MAX as u16 + 1;
    for (pad, expected) in [
        (Pad::held(first), AccountChoice::Timeout),
        (
            Pad::held_for(first, 2).then_taps(&[second]),
            AccountChoice::Selected(1),
        ),
        (
            Pad::taps(&[prev, next, next, second, first]),
            AccountChoice::Selected(total - 1),
        ),
        (Pad::taps(&[next, prev, second]), AccountChoice::Selected(1)),
        (
            Pad::taps(&[next, center(ACCOUNT_CANCEL_RECT)]),
            AccountChoice::Declined,
        ),
    ] {
        let ui = prompt(&env, pad, 1_000);
        assert_eq!(pick(&ui, total, &mut Rows(total)), expected);
        let u = ui.borrow();
        assert!(!u.hooks.up_pending && !u.hooks.cancel && !u.panel.oob);
        assert!(u.shown.is_none());
    }
}

#[test]
fn missing_rows_cancel_and_sleep_never_select_a_default() {
    let env = Env::new();
    let ui = prompt(&env, Pad::idle(), 2_000);
    assert_eq!(pick(&ui, 2, &mut Rows(1)), AccountChoice::Unavailable);
    for sleep in [false, true] {
        let ui = prompt(
            &env,
            Pad::hold(center(rsk_ui::row_rect(PK_LIST_TOP, 0))),
            2_000,
        );
        {
            let mut u = ui.borrow_mut();
            u.hooks.led = rsk_led::STATUS_BOOT;
            if sleep {
                u.hooks.press_wake(1);
            } else {
                u.hooks.cancel = true;
            }
        }
        let _fs = env.fs.borrow_mut();
        let _rng = env.rng.borrow_mut();
        assert_eq!(pick(&ui, 2, &mut Rows(2)), AccountChoice::Cancelled);
        let u = ui.borrow();
        assert_eq!(u.asleep, sleep);
        assert_eq!(u.hooks.led, rsk_led::STATUS_BOOT);
        assert!(!u.hooks.up_pending && !u.hooks.cancel);
    }
}
