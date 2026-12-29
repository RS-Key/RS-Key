// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

//! The applet owns EXCHANGE until its last authenticated read. A short
//! status reply has an independent ticket and never locks a running worker.

use super::{Cs, EXCHANGE, Exchange, Kind, REQ, RefCell, WipeGuard, session};
use embassy_sync::blocking_mutex::Mutex;
use embassy_time::Instant;
use rsk_device::async_apdu::{
    Action, Channel, ID_LEN, LEASE_MS, MAX_CONTROL, Outcome, Prompt, Reply, Target,
};
use rsk_device::transport_session::{Poll, Session};
use rsk_sdk::{Rng, Sw};
use rsk_secret::Secret;
use rsk_usb::worker_abi as abi;

#[derive(Clone, Copy)]
enum Direct {
    Apdu(Reply),
    SecureBusy,
}

#[derive(Clone, Copy)]
struct Inline {
    ticket: u32,
    reply: Direct,
    deadline: u64,
}

struct Slot {
    channel: Channel,
    owner: Option<u32>,
    direct: Option<Inline>,
    prompt: Prompt,
    outcome: Outcome,
    reset: bool,
    clear_tail: bool,
}

static SLOT: Mutex<Cs, RefCell<Slot>> = Mutex::new(RefCell::new(Slot {
    channel: Channel::new(),
    owner: None,
    direct: None,
    prompt: Prompt::Presence,
    outcome: Outcome::Completed,
    reset: false,
    clear_tail: false,
}));

fn slot<T>(f: impl FnOnce(&mut Slot) -> T) -> T {
    SLOT.lock(|cell| f(&mut cell.borrow_mut()))
}

fn now() -> u64 {
    Instant::now().as_millis()
}

impl Slot {
    fn discard(&mut self, jobs: &mut Session) {
        self.channel.select(Target::None);
        self.stop(jobs);
    }

    fn stop(&mut self, jobs: &mut Session) {
        self.direct = None;
        self.outcome = Outcome::Completed;
        if let Some(ticket) = self.owner.take() {
            jobs.abandon(ticket);
            crate::presence::cancel_ccid_wait();
            REQ.signal(());
        }
    }

    fn expire(&mut self, jobs: &mut Session) {
        let time = now();
        let ctap = self.channel.ctap_active();
        if self.channel.expire(time) || self.direct.is_some_and(|d| time >= d.deadline) {
            if ctap {
                self.stop(jobs);
                self.clear_tail = true;
            } else {
                self.discard(jobs);
                self.reset = true;
            }
            REQ.signal(());
        }
    }

    fn inline(&mut self, jobs: &mut Session, reply: Reply) -> u32 {
        self.stage(
            jobs,
            Direct::Apdu(reply),
            now().saturating_add(u64::from(LEASE_MS)),
        )
    }

    fn stage(&mut self, jobs: &mut Session, reply: Direct, deadline: u64) -> u32 {
        let Some(ticket) = jobs.reserve_ticket() else {
            self.discard(jobs);
            return abi::ABANDONED;
        };
        self.direct = Some(Inline {
            ticket,
            reply,
            deadline,
        });
        ticket
    }

    fn control(&mut self, jobs: &mut Session, request: &[u8]) -> u32 {
        let mut raw = Secret::<[u8; MAX_CONTROL]>::zeroed();
        let Some(dst) = raw.expose_mut().get_mut(..request.len()) else {
            return self.inline(jobs, Reply::Error(Sw::CONDITIONS_NOT_SATISFIED));
        };
        dst.copy_from_slice(request);
        let prompt = crate::presence::ccid_pending().then_some(self.prompt);
        let deadline = self.channel.deadline();
        let reply = match self
            .channel
            .route(raw.expose_mut(), request.len(), now(), prompt)
        {
            Action::Reply(reply) => reply,
            Action::Cancel => {
                crate::presence::cancel_ccid_wait();
                Reply::Cancelling
            }
            Action::Prepare | Action::Execute(_) | Action::Blocking => {
                Reply::Error(Sw::CONDITIONS_NOT_SATISFIED)
            }
        };
        if reply == Reply::CtapCancelled {
            self.stop(jobs);
            self.clear_tail = true;
        }
        if reply.reads_response().is_some() {
            self.stage(jobs, Direct::Apdu(reply), deadline)
        } else {
            self.inline(jobs, reply)
        }
    }

    fn submit(&mut self, jobs: &mut Session, kind: Kind, cid: u32, vcmd: u8, data: &[u8]) -> u32 {
        self.expire(jobs);
        if jobs.is_revoked() || self.reset || self.clear_tail {
            return abi::PENDING;
        }
        if kind == Kind::ResetCard {
            self.discard(jobs);
        }
        if self.direct.is_some() {
            return abi::PENDING;
        }
        if self.owner.is_some() && kind == Kind::Apdu {
            return self.control(jobs, data);
        }
        if kind == Kind::Secure && self.channel.occupied() {
            return self.stage(jobs, Direct::SecureBusy, self.channel.deadline());
        }
        if !jobs.idle() {
            return abi::PENDING;
        }
        let Ok(mut ex) = EXCHANGE.try_lock() else {
            return abi::PENDING;
        };
        let Some(dst) = ex.req.get_mut(..data.len()) else {
            return abi::INVALID;
        };
        dst.copy_from_slice(data);
        let action = if kind == Kind::Apdu {
            self.channel.route(&mut ex.req, data.len(), now(), None)
        } else {
            Action::Blocking
        };
        let (len, prepare) = match action {
            Action::Reply(reply) => {
                let _guard = WipeGuard::new(&mut ex.req);
                return self.inline(jobs, reply);
            }
            Action::Cancel => {
                let _guard = WipeGuard::new(&mut ex.req);
                return self.inline(jobs, Reply::Error(Sw::REFERENCE_NOT_FOUND));
            }
            Action::Blocking => (data.len(), false),
            Action::Prepare => (data.len(), true),
            Action::Execute(n) => {
                if let Some(extra) = ex.req.get_mut(n..data.len()) {
                    let _guard = WipeGuard::new(extra);
                }
                (n, false)
            }
        };
        let Some(ticket) = jobs.submit() else {
            let _guard = WipeGuard::new(&mut ex.req);
            self.discard(jobs);
            return abi::ABANDONED;
        };
        ex.kind = kind;
        ex.cid = cid;
        ex.vcmd = vcmd;
        ex.req_len = len;
        ex.prepare = prepare;
        REQ.signal(());
        if matches!(action, Action::Execute(_)) {
            self.owner = Some(ticket);
            self.outcome = Outcome::Completed;
            return self.inline(jobs, self.channel.receipt());
        }
        ticket
    }

    fn read(&mut self, jobs: &mut Session, ticket: u32, out: &mut [u8]) -> Option<u32> {
        self.expire(jobs);
        if self.owner == Some(ticket) {
            return Some(abi::ABANDONED);
        }
        let direct = self.direct?;
        if ticket != direct.ticket {
            return None;
        }
        let Some((header, dst)) = out.split_first_chunk_mut::<{ abi::REPLY_HEADER }>() else {
            return Some(abi::INVALID);
        };
        header.fill(0);
        let Direct::Apdu(reply) = direct.reply else {
            *header = [
                0,
                rsk_usb::ccid::SECURE_STATUS_FAILED,
                rsk_usb::ccid::CMD_SLOT_BUSY,
            ];
            self.direct = None;
            return Some(u32::try_from(abi::REPLY_HEADER).unwrap_or(abi::INVALID));
        };
        let n = if let Some(last) = reply.reads_response() {
            let Some(owner) = self.owner else {
                return Some(abi::ABANDONED);
            };
            if jobs.poll(owner) != Poll::Ready {
                return Some(abi::PENDING);
            }
            let Ok(mut ex) = EXCHANGE.try_lock() else {
                return Some(abi::PENDING);
            };
            let n = reply.write(dst, &mut ex.resp);
            if n.is_some() && last {
                ex.resp_len = 0;
                jobs.release(owner);
                self.owner = None;
                super::DONE.reset();
            }
            n
        } else {
            reply.write(dst, &mut [])
        };
        let Some(n) = n else {
            self.discard(jobs);
            self.reset = true;
            return Some(abi::INVALID);
        };
        self.direct = None;
        Some(u32::try_from(n + abi::REPLY_HEADER).unwrap_or(abi::INVALID))
    }
}

pub(super) fn submit(kind: Kind, cid: u32, vcmd: u8, data: &[u8]) -> u32 {
    session(|jobs| slot(|s| s.submit(jobs, kind, cid, vcmd, data)))
}

pub(super) fn read(ticket: u32, out: &mut [u8]) -> Option<u32> {
    session(|jobs| slot(|s| s.read(jobs, ticket, out)))
}

pub(super) fn abandon(ticket: u32) {
    session(|jobs| {
        slot(|s| {
            if s.direct.is_some_and(|d| d.ticket == ticket) {
                s.discard(jobs);
                s.reset = true;
            } else if s.owner != Some(ticket) {
                jobs.abandon(ticket);
            }
        })
    });
}

pub(super) fn revoke(jobs: &mut Session) {
    slot(|s| s.discard(jobs));
}

pub(crate) fn expire() {
    session(|jobs| {
        slot(|s| s.expire(jobs));
        if jobs.discarding_dispatch() {
            crate::presence::cancel_ccid_wait();
        }
    });
}

pub(super) fn clear_tail() -> bool {
    slot(|s| core::mem::take(&mut s.clear_tail))
}

pub(super) fn reset_due() -> bool {
    slot(|s| core::mem::take(&mut s.reset))
}

#[cfg(feature = "display")]
pub(crate) fn prompt(value: Prompt) {
    slot(|s| s.prompt = value);
}

#[cfg(any(feature = "display", not(feature = "no-touch")))]
pub(crate) fn outcome(value: Outcome) {
    slot(|s| {
        if s.owner.is_some() {
            s.outcome = value;
        }
    });
}

pub(super) fn finish(jobs: &mut Session, ticket: u32) -> bool {
    slot(|s| {
        s.expire(jobs);
        if !jobs.finish(ticket) {
            return false;
        }
        if s.owner == Some(ticket) {
            let ready = EXCHANGE.try_lock().is_ok_and(|ex| {
                ex.resp
                    .get(..ex.resp_len)
                    .is_some_and(|bytes| s.channel.finish(bytes, now(), s.outcome))
            });
            if !ready {
                s.discard(jobs);
                s.reset = true;
                return false;
            }
        }
        true
    })
}

pub(super) fn selection(target: Target) {
    session(|jobs| {
        slot(|s| {
            if !jobs.is_revoked() && !jobs.discarding_dispatch() && s.owner.is_none() && !s.reset {
                s.channel.select(target);
            }
        })
    });
}

pub(super) fn prepare(ex: &mut Exchange, rng: &RefCell<super::FidoRng>) {
    let mut nonce = Secret::<[u8; ID_LEN]>::zeroed();
    rng.borrow_mut().fill(nonce.expose_mut());
    let result = session(|jobs| {
        slot(|s| {
            if jobs.is_revoked() {
                return Err(Sw::CONDITIONS_NOT_SATISFIED);
            }
            let raw = ex.req.get(..ex.req_len).ok_or(Sw::WRONG_LENGTH)?;
            s.channel.prepare(raw, now(), nonce.expose(), &mut ex.resp)
        })
    });
    let (n, sw) = match result {
        Ok(()) => (ID_LEN, Sw::OK),
        Err(sw) => (0, sw),
    };
    ex.resp_len = n + 2;
    if let Some(status) = ex.resp.get_mut(n..ex.resp_len) {
        status.copy_from_slice(&sw.to_bytes());
    }
}
