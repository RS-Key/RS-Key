// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;
use rsk_secret::WipeGuard;

const CLASS_INS: [u8; 2] = [0xa0, 0x7b];
const VERSION: u8 = 1;
const CAP_BYTES: usize = 15;
const PROCESSING: u8 = 1;
const CANCELLABLE: u8 = 1;
const CANCEL_REQUESTED: u8 = 2;
const MORE: u8 = 4;
const CANCEL_ONLY: u8 = 0b01;
const CANCEL_AND_CTAP: u8 = 0b11;

pub fn reserved(raw: &[u8]) -> bool {
    raw.starts_with(&CLASS_INS)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Capabilities,
    Prepare,
    Execute,
    Poll,
    Cancel,
    Continue,
}

impl Operation {
    /// Identify the public header only. Execution still requires a valid control APDU.
    pub fn identify(raw: &[u8]) -> Option<Self> {
        if !reserved(raw) {
            return None;
        }
        match raw {
            [_, _, VERSION, 0, ..] => Some(Self::Capabilities),
            [_, _, VERSION, 1, ..] => Some(Self::Prepare),
            [_, _, VERSION, 2, ..] => Some(Self::Execute),
            [_, _, VERSION, 3, ..] => Some(Self::Poll),
            [_, _, VERSION, 4, ..] => Some(Self::Cancel),
            [_, _, VERSION, 5, ..] => Some(Self::Continue),
            _ => None,
        }
    }
}

pub(super) struct Control<'a> {
    pub op: Operation,
    pub data: &'a [u8],
    pub data_offset: usize,
    pub cap: usize,
}

impl<'a> Control<'a> {
    pub(super) fn parse(raw: &'a [u8]) -> Result<Self, Sw> {
        if raw.len() > MAX_COMMAND || !reserved(raw) {
            return Err(Sw::WRONG_LENGTH);
        }
        let apdu = Apdu::parse(raw).map_err(|_| Sw::WRONG_LENGTH)?;
        let op = Operation::identify(raw).ok_or(Sw::INCORRECT_P1P2)?;
        if apdu.nc == 0 {
            return Err(Sw::WRONG_LENGTH);
        }
        Ok(Self {
            op,
            data: apdu.data,
            data_offset: if apdu.extended { 7 } else { 5 },
            cap: apdu.frame_cap().min(MAX_BODY),
        })
    }

    pub(super) fn capabilities(&self, target: Target) -> Result<Reply, Sw> {
        if self.data.len() != 4 || self.cap < CAP_BYTES {
            return Err(Sw::WRONG_LENGTH);
        }
        Ok(Reply::Capabilities {
            available: target.accepts(self.data),
            ctap: matches!(target, Target::Fido { ctap: true, .. }),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Blocking,
    Prepare,
    Execute(usize),
    Cancel,
    Reply(Reply),
}

impl Action {
    pub(super) fn error(sw: Sw) -> Self {
        Self::Reply(Reply::Error(sw))
    }
}

/// No response bytes cross the worker boundary until a matching poll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Capabilities {
        available: bool,
        ctap: bool,
    },
    Error(Sw),
    Progress(Option<Prompt>),
    Cancelling,
    CtapProgress(bool),
    CtapCancelled,
    CtapResult(usize),
    Fragment {
        outcome: Outcome,
        total: usize,
        offset: usize,
        end: usize,
    },
}

impl Reply {
    /// A final read releases the worker only after the transport owns the bytes.
    pub fn reads_response(self) -> Option<bool> {
        match self {
            Self::CtapResult(_) => Some(true),
            Self::Fragment { total, end, .. } => Some(total == end),
            _ => None,
        }
    }

    pub fn write(self, out: &mut [u8], response: &mut [u8]) -> Option<usize> {
        let n = match self {
            Self::Error(sw) => {
                out.first_chunk_mut::<2>()?.copy_from_slice(&sw.to_bytes());
                return Some(2);
            }
            Self::CtapProgress(waiting) => {
                *out.first_chunk_mut::<3>()? = [if waiting { 2 } else { 1 }, 0x91, 0];
                return Some(3);
            }
            Self::CtapCancelled => {
                *out.first_chunk_mut::<3>()? =
                    [rsk_fido::CtapError::KeepAliveCancel as u8, 0x90, 0];
                return Some(3);
            }
            Self::CtapResult(len) => {
                let data = WipeGuard::new(response.get_mut(..len)?);
                out.get_mut(..len)?.copy_from_slice(&data);
                return Some(len);
            }
            Self::Capabilities { available, ctap } => {
                let (head, rest) = out.split_first_chunk_mut::<5>()?;
                *head = [
                    b'R',
                    b'K',
                    VERSION,
                    if ctap { CANCEL_AND_CTAP } else { CANCEL_ONLY },
                    u8::from(available),
                ];
                let limits = [
                    u16::try_from(MAX_COMMAND).ok()?,
                    u16::try_from(MAX_BODY).ok()?,
                    u16::try_from(rsk_sdk::applet::CHAIN_BUF_SIZE).ok()?,
                    INTERVAL_MS,
                    LEASE_MS,
                ];
                for (field, value) in rest
                    .get_mut(..CAP_BYTES - head.len())?
                    .as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .zip(limits)
                {
                    field.copy_from_slice(&value.to_be_bytes());
                }
                CAP_BYTES
            }
            Self::Progress(prompt) => {
                *out.first_chunk_mut::<2>()? = match prompt {
                    Some(p) => [p as u8, CANCELLABLE],
                    None => [PROCESSING, 0],
                };
                2
            }
            Self::Cancelling => {
                *out.first_chunk_mut::<2>()? = [PROCESSING, CANCEL_REQUESTED];
                2
            }
            Self::Fragment {
                outcome,
                total,
                offset,
                end,
            } => {
                let (head, rest) = out.split_first_chunk_mut::<4>()?;
                let [hi, lo] = u16::try_from(total).ok()?.to_be_bytes();
                *head = [outcome as u8, if end < total { MORE } else { 0 }, hi, lo];
                let fragment = response.get_mut(offset..end)?;
                rest.get_mut(..fragment.len())?.copy_from_slice(fragment);
                let n = 4 + fragment.len();
                let _consumed = WipeGuard::new(fragment);
                n
            }
        };
        out.get_mut(n..)?
            .first_chunk_mut::<2>()?
            .copy_from_slice(&Sw::OK.to_bytes());
        Some(n + 2)
    }
}
