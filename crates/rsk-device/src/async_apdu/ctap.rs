// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

//! CTAP 2.3 §11.3.7 over the selected FIDO applet. This profile uses
//! the PC/SC transaction itself for ownership and never accepts a v1 id.

use super::*;
use rsk_sdk::apdu::CLA_PROPRIETARY;

pub(super) const LEASE_MS: u64 = 500;
const POLLING: u8 = 0x80;
const CANCEL: u8 = 0x11;

impl Channel {
    pub fn ctap_active(&self) -> bool {
        matches!(self.state, State::CtapRunning | State::CtapReady(_))
    }

    pub fn receipt(&self) -> Reply {
        if self.ctap_active() {
            Reply::CtapProgress(false)
        } else {
            Reply::Progress(None)
        }
    }

    pub(super) fn ctap_start(&mut self, raw: &[u8], now: u64) -> bool {
        let Target::Fido {
            ctap: true,
            chain_open,
            ..
        } = self.target
        else {
            return false;
        };
        if self.occupied() {
            return false;
        }
        let Ok(cmd) = Apdu::parse(raw) else {
            return false;
        };
        if [cmd.cla, cmd.ins, cmd.p1, cmd.p2] != [CLA_PROPRIETARY, INS_CTAP_MSG, POLLING, 0]
            || cmd.data.is_empty()
            || (!chain_open && cmd.data == [rsk_fido::consts::CTAP_GET_INFO])
        {
            return false;
        }
        self.state = State::CtapRunning;
        self.since = now;
        true
    }

    pub(super) fn ctap_poll(
        &mut self,
        raw: &[u8],
        now: u64,
        prompt: Option<Prompt>,
    ) -> Result<Action, Sw> {
        let cmd = Apdu::parse(raw).map_err(|_| Sw::WRONG_LENGTH)?;
        if cmd.cla != CLA_PROPRIETARY || cmd.ins != INS_CTAP_GETRESPONSE {
            return Err(BUSY);
        }
        if !cmd.data.is_empty() {
            return Err(Sw::WRONG_LENGTH);
        }
        match (cmd.p1, cmd.p2) {
            (CANCEL, 0) => {
                self.clear();
                Ok(Action::Reply(Reply::CtapCancelled))
            }
            (0, 0) => {
                if let State::CtapReady(n) = self.state {
                    if n > cmd.frame_cap().saturating_add(2) {
                        return Err(Sw::WRONG_LENGTH);
                    }
                    self.clear();
                    Ok(Action::Reply(Reply::CtapResult(n)))
                } else {
                    self.since = now;
                    Ok(Action::Reply(Reply::CtapProgress(prompt.is_some())))
                }
            }
            _ => Err(Sw::INCORRECT_P1P2),
        }
    }
}
