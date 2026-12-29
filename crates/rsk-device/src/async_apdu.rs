// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

//! One CCID exchange. The worker keeps the full APDU and answer in its existing
//! buffers. Only a short reservation and routing state live between commands.

#![deny(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_possible_truncation
)]

use crate::ccid_fido::{INS_CTAP_CONTROL, INS_CTAP_GETRESPONSE, INS_CTAP_MSG};
use rsk_sdk::{Apdu, Sw, apdu::INS_GET_RESPONSE, applet::is_select};
use rsk_secret::Secret;
use rsk_usb::ccid::{HEADER, MAX_CCID_MSG};

mod ctap;
mod wire;
use wire::Control;
pub use wire::{Action, Operation, Reply, reserved};

const MAX_COMMAND: usize = MAX_CCID_MSG - HEADER;
const MAX_BODY: usize = MAX_COMMAND - 2;
const PREFIX: usize = 32;
pub const ID_LEN: usize = 16;
/// Extended framing, an id and the two-byte offset. No second APDU buffer.
pub const MAX_CONTROL: usize = 9 + ID_LEN + 2;
pub const INTERVAL_MS: u16 = 50;
pub const LEASE_MS: u16 = 5_000;
const BUSY: Sw = Sw::CONDITIONS_NOT_SATISFIED;
const STALE: Sw = Sw::REFERENCE_NOT_FOUND;
const _: () = assert!(ID_LEN + 9 <= PREFIX);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    None,
    Oath,
    Fido {
        ctap: bool,
        u2f: bool,
        chain_open: bool,
    },
    Other,
}

impl Target {
    fn accepts(self, header: &[u8]) -> bool {
        let Ok(cmd) = Apdu::parse(header) else {
            return false;
        };
        if !cmd.is_served_over_ccid() || is_select(&cmd) || wire::reserved(header) {
            return false;
        }
        match self {
            Self::None => false,
            Self::Fido { ctap, u2f, .. } => match cmd.ins {
                INS_CTAP_CONTROL | INS_CTAP_GETRESPONSE => false,
                INS_CTAP_MSG => ctap && cmd.p1 == 0 && cmd.p2 == 0,
                INS_GET_RESPONSE => true,
                _ => u2f,
            },
            Self::Other | Self::Oath => true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Prompt {
    Presence = 2,
    Confirmation = 3,
    Pin = 4,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Outcome {
    Completed = 0x10,
    Declined = 0x11,
    TimedOut = 0x12,
    Cancelled = 0x13,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tail {
    None,
    Response,
    Input,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Idle,
    Prepared {
        total: usize,
        tail: Tail,
    },
    Running {
        chain: bool,
        cancelling: bool,
    },
    Ready {
        total: usize,
        offset: usize,
        outcome: Outcome,
        tail: Tail,
    },
    Continue(Tail),
    CtapRunning,
    CtapReady(usize),
}

pub struct Channel {
    target: Target,
    state: State,
    id: Secret<[u8; ID_LEN]>,
    prefix: Secret<[u8; PREFIX]>,
    since: u64,
}

impl Default for Channel {
    fn default() -> Self {
        Self::new()
    }
}

impl Channel {
    pub const fn new() -> Self {
        Self {
            target: Target::None,
            state: State::Idle,
            id: Secret::zeroed(),
            prefix: Secret::zeroed(),
            since: 0,
        }
    }

    pub fn select(&mut self, target: Target) {
        self.clear();
        self.target = target;
    }

    fn clear(&mut self) {
        let Self {
            target: _,
            state,
            id,
            prefix,
            since,
        } = self;
        *state = State::Idle;
        id.wipe();
        prefix.wipe();
        *since = 0;
    }

    pub fn occupied(&self) -> bool {
        self.state != State::Idle
    }

    /// Snapshot before handing a fragment to a separate transport ticket.
    /// The ticket cannot extend the original deadline, even on the last read.
    pub fn deadline(&self) -> u64 {
        let lease = if self.ctap_active() {
            ctap::LEASE_MS
        } else {
            u64::from(LEASE_MS)
        };
        self.since.saturating_add(lease)
    }

    /// True asks the owner to discard any running work and reset the card
    /// before the next dispatch. Polling a completed answer never extends it.
    pub fn expire(&mut self, now: u64) -> bool {
        if self.occupied() && now >= self.deadline() {
            let reset = !matches!(
                self.state,
                State::Prepared {
                    tail: Tail::None,
                    ..
                }
            );
            self.clear();
            return reset;
        }
        false
    }

    /// Called once by the worker with fresh randomness. Never calls an applet.
    pub fn prepare(
        &mut self,
        raw: &[u8],
        now: u64,
        nonce: &[u8; ID_LEN],
        out: &mut [u8],
    ) -> Result<(), Sw> {
        let control = Control::parse(raw)?;
        let (body, tail) = match (control.op, self.state) {
            (Operation::Prepare, State::Idle) => (control.data, Tail::None),
            (Operation::Continue, State::Continue(tail)) => (self.auth(control.data)?, tail),
            (Operation::Continue, _) => return Err(STALE),
            _ => return Err(BUSY),
        };
        let (len, prefix) = body.split_first_chunk::<2>().ok_or(Sw::WRONG_LENGTH)?;
        let total = usize::from(u16::from_be_bytes(*len));
        if !(4..=MAX_COMMAND).contains(&total)
            || prefix.len() != total.min(PREFIX)
            || control.cap < ID_LEN
        {
            return Err(Sw::WRONG_LENGTH);
        }
        let header = prefix.first_chunk::<4>().ok_or(Sw::WRONG_LENGTH)?;
        if !self.target.accepts(header) {
            return Err(BUSY);
        }
        let cmd = Apdu::parse(header).map_err(|_| Sw::WRONG_LENGTH)?;
        if tail == Tail::Response {
            let continues = match self.target {
                Target::Oath => cmd.is_basic_class() && cmd.ins == rsk_oath::INS_SEND_REMAINING,
                _ => !cmd.is_chaining() && cmd.ins == INS_GET_RESPONSE,
            };
            if !continues {
                return Err(BUSY);
            }
        }
        let dst = out.first_chunk_mut::<ID_LEN>().ok_or(Sw::WRONG_LENGTH)?;
        self.prefix
            .expose_mut()
            .get_mut(..prefix.len())
            .ok_or(Sw::WRONG_LENGTH)?
            .copy_from_slice(prefix);
        self.id.expose_mut().copy_from_slice(nonce);
        dst.copy_from_slice(nonce);
        self.since = now;
        self.state = State::Prepared { total, tail };
        Ok(())
    }

    fn auth<'a>(&self, data: &'a [u8]) -> Result<&'a [u8], Sw> {
        let (id, rest) = data.split_first_chunk::<ID_LEN>().ok_or(Sw::WRONG_LENGTH)?;
        if !rsk_crypto::ct_eq(id, self.id.expose()) {
            return Err(STALE);
        }
        Ok(rest)
    }

    /// Call after checking the lease, with a Secure-owned copy. For Execute
    /// the first n bytes become the ordinary APDU, including its original Le.
    pub fn route(
        &mut self,
        buf: &mut [u8],
        len: usize,
        now: u64,
        prompt: Option<Prompt>,
    ) -> Action {
        self.route_checked(buf, len, now, prompt)
            .unwrap_or_else(Action::error)
    }

    fn route_checked(
        &mut self,
        buf: &mut [u8],
        len: usize,
        now: u64,
        prompt: Option<Prompt>,
    ) -> Result<Action, Sw> {
        let raw = buf.get(..len).ok_or(Sw::WRONG_LENGTH)?;
        if raw.len() > MAX_CONTROL
            && (self.ctap_active()
                || matches!(self.state, State::Running { .. } | State::Ready { .. }))
        {
            return Err(BUSY);
        }
        if self.ctap_active() {
            if wire::reserved(raw) {
                let control = Control::parse(raw)?;
                return match control.op {
                    Operation::Capabilities => {
                        Ok(Action::Reply(control.capabilities(self.target)?))
                    }
                    Operation::Poll | Operation::Cancel | Operation::Execute => Err(STALE),
                    _ => Err(BUSY),
                };
            }
            return self.ctap_poll(raw, now, prompt);
        }
        if !wire::reserved(raw) {
            if self.ctap_start(raw, now) {
                return Ok(Action::Execute(len));
            }
            if self.occupied() {
                if matches!(self.state, State::Running { .. } | State::Ready { .. })
                    || !Apdu::parse(raw).is_ok_and(|cmd| is_select(&cmd) && !cmd.is_chaining())
                {
                    return Err(BUSY);
                }
                self.select(Target::None);
            }
            return Ok(Action::Blocking);
        }
        let control = Control::parse(raw)?;
        match control.op {
            Operation::Capabilities => Ok(Action::Reply(control.capabilities(self.target)?)),
            Operation::Prepare | Operation::Continue => match self.state {
                State::Idle | State::Continue(_) => Ok(Action::Prepare),
                _ => Err(BUSY),
            },
            Operation::Execute => {
                let State::Prepared { total, .. } = self.state else {
                    return Err(STALE);
                };
                let rest = self.auth(control.data)?;
                let n = total.min(PREFIX);
                if rest.len() != total - n || control.cap < 2 || buf.len() < total {
                    return Err(Sw::WRONG_LENGTH);
                }
                let from = control.data_offset + ID_LEN;
                let end = from + rest.len();
                // Both ranges were bounded above, even when the APDU grows in place.
                buf.copy_within(from..end, n);
                buf.get_mut(..n)
                    .ok_or(Sw::WRONG_LENGTH)?
                    .copy_from_slice(self.prefix.expose().get(..n).ok_or(Sw::WRONG_LENGTH)?);
                let inner = Apdu::parse(buf.get(..total).ok_or(Sw::WRONG_LENGTH)?)
                    .map_err(|_| Sw::WRONG_LENGTH)?;
                self.state = State::Running {
                    chain: inner.is_chaining(),
                    cancelling: false,
                };
                self.since = now;
                self.prefix.wipe();
                Ok(Action::Execute(total))
            }
            Operation::Poll | Operation::Cancel => {
                let offset = self.auth(control.data)?;
                let offset = usize::from(u16::from_be_bytes(
                    offset.try_into().map_err(|_| Sw::WRONG_LENGTH)?,
                ));
                self.poll(
                    offset,
                    control.cap,
                    control.op == Operation::Cancel,
                    now,
                    prompt,
                )
            }
        }
    }

    fn poll(
        &mut self,
        offset: usize,
        cap: usize,
        cancel: bool,
        now: u64,
        prompt: Option<Prompt>,
    ) -> Result<Action, Sw> {
        if cap < 5 {
            return Err(Sw::WRONG_LENGTH);
        }
        match self.state {
            State::Running { chain, cancelling } => {
                if offset != 0 {
                    return Err(Sw::WRONG_LENGTH);
                }
                self.since = now;
                if cancelling || (cancel && prompt.is_some()) {
                    self.state = State::Running {
                        chain,
                        cancelling: true,
                    };
                    return Ok(Action::Cancel);
                }
                Ok(Action::Reply(Reply::Progress(prompt)))
            }
            State::Ready {
                total,
                offset: expected,
                outcome,
                tail,
            } => {
                if expected != offset {
                    return Err(Sw::WRONG_LENGTH);
                }
                let end = total.min(offset + cap - 4);
                if end < total {
                    self.state = State::Ready {
                        total,
                        offset: end,
                        outcome,
                        tail,
                    };
                } else if tail != Tail::None {
                    self.state = State::Continue(tail);
                    self.since = now;
                } else {
                    self.clear();
                }
                Ok(Action::Reply(Reply::Fragment {
                    outcome,
                    total,
                    offset,
                    end,
                }))
            }
            _ => Err(STALE),
        }
    }

    /// A lost lease or reset may have revoked the worker during dispatch.
    pub fn finish(&mut self, response: &[u8], now: u64, outcome: Outcome) -> bool {
        if response.len() > MAX_COMMAND {
            self.select(Target::None);
            return false;
        }
        if self.state == State::CtapRunning {
            self.state = State::CtapReady(response.len());
            return true;
        }
        let State::Running { chain, .. } = self.state else {
            return false;
        };
        let tail = match response.last_chunk::<2>() {
            Some([0x61, _]) => Tail::Response,
            Some(sw) if chain && *sw == Sw::OK.to_bytes() => Tail::Input,
            _ => Tail::None,
        };
        self.since = now;
        self.state = State::Ready {
            total: response.len(),
            offset: 0,
            outcome,
            tail,
        };
        true
    }
}

#[cfg(kani)]
#[path = "async_apdu_kani.rs"]
mod proofs;

#[cfg(test)]
#[allow(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test vectors have fixed bounds and panic on unexpected replies"
)]
#[path = "async_apdu_tests.rs"]
mod tests;
