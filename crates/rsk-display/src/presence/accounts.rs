// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;
use rsk_sdk::presence::{Account, AccountChoice, AccountPicker, Accounts};
use rsk_ui::{ACCOUNT_CANCEL_RECT, Label, PK_LIST_TOP, PK_ROWS_MAX, PagerKey};

pub(super) fn label(account: Account<'_>) -> Label {
    let text = [account.name, account.display_name]
        .into_iter()
        .find(|s| s.iter().any(|b| !b.is_ascii_whitespace()))
        .unwrap_or(b"Unnamed account");
    Label::clamp(text)
}

impl<P: rsk_ui::scene::FrameTarget, T: TouchPad, H: Hooks> AccountPicker
    for TouchPresence<'_, P, T, H>
{
    fn select_account(
        &mut self,
        rp_id: &str,
        count: u16,
        accounts: &mut dyn Accounts,
    ) -> AccountChoice {
        let mut ui = self.ui.borrow_mut();
        let saved = ui.ceremony_begin();
        ui.wake();
        note_activity();
        ui.shown = None;
        let choice = ui.pick_account(&Label::clamp_domain(rp_id.as_bytes()), count, accounts);
        let result = match choice {
            AccountChoice::Selected(_) | AccountChoice::Unavailable => Completion::Completed,
            AccountChoice::Cancelled => Completion::Cancelled,
            AccountChoice::Timeout => Completion::TimedOut,
            AccountChoice::Declined => Completion::Declined,
        };
        ui.ceremony_end(saved, result);
        choice
    }
}

impl<P: rsk_ui::scene::FrameTarget, T: TouchPad, H: Hooks> Ui<'_, P, T, H> {
    fn pick_account(
        &mut self,
        rp: &Label,
        count: u16,
        accounts: &mut dyn Accounts,
    ) -> AccountChoice {
        let start = Instant::now();
        let timeout = Duration::from_millis(self.hooks.presence_timeout_ms().into());
        let pages = rsk_ui::page_count(count);
        let mut page = 0;
        loop {
            let first = page * PK_ROWS_MAX as u16;
            let len = (count - first).min(PK_ROWS_MAX as u16);
            let mut rows = [(Label::default(), 0); PK_ROWS_MAX];
            let visible = &mut rows[..usize::from(len)];
            for (index, row) in (first..).zip(visible.iter_mut()) {
                let Some(account) = accounts.account(index) else {
                    return AccountChoice::Unavailable;
                };
                let number = account.slot.saturating_add(1);
                *row = (label(account), number);
            }
            if rsk_ui::render_account_picker(&mut self.frame(), rp, visible, page, count).is_err() {
                return AccountChoice::Unavailable;
            }
            // Require a release on entry and after navigation. A finger sliding
            // from the previous page or PIN pad cannot choose a credential.
            let mut released = false;
            loop {
                if self.hooks.cancel_requested() || self.sleep_button_pressed() {
                    return AccountChoice::Cancelled;
                }
                if start.elapsed() >= timeout {
                    return AccountChoice::Timeout;
                }
                let point = self.touch.read();
                if released && let Some(p) = point {
                    if ACCOUNT_CANCEL_RECT.contains(p) {
                        return AccountChoice::Declined;
                    }
                    if let Some(row) = rsk_ui::hit_list(p, PK_LIST_TOP, len) {
                        return AccountChoice::Selected(first + row);
                    }
                    match rsk_ui::hit_pager(p) {
                        Some(PagerKey::Prev) if page > 0 => {
                            page -= 1;
                            break;
                        }
                        Some(PagerKey::Next) if page + 1 < pages => {
                            page += 1;
                            break;
                        }
                        _ => {}
                    }
                }
                released = point.is_none();
                block_for(Duration::from_millis(TOUCH_POLL_MS));
            }
        }
    }
}
