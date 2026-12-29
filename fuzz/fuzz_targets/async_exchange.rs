// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

//! Keep the original parser input intact. Wrap the same bytes to exercise
//! reconstruction without requiring the fuzzer to guess a matching handle.

use rsk_device::async_apdu::{Action, Channel, ID_LEN, Outcome, Reply, Target};
use rsk_sdk::{Apdu, Sw};
use rsk_usb::ccid::{HEADER, MAX_CCID_MSG};

const ROOM: usize = MAX_CCID_MSG - HEADER;
const ID: [u8; ID_LEN] = [0x73; ID_LEN];

pub fn check(raw: &[u8]) {
    let mut slot = Channel::new();
    slot.select(Target::Other);
    let mut buffer = [0; ROOM];
    if let Some(dst) = buffer.get_mut(..raw.len()) {
        dst.copy_from_slice(raw);
    }
    let action = slot.route(&mut buffer, raw.len(), 0, None);
    if action == Action::Prepare {
        let _ = slot.prepare(raw, 0, &ID, &mut [0; ID_LEN]);
    }
    if !(4..=ROOM).contains(&raw.len()) {
        return;
    }
    slot.select(Target::Other);
    let (prefix, rest) = raw.split_at(raw.len().min(32));
    let mut prepare = vec![0xa0, 0x7b, 1, 1, u8::try_from(prefix.len() + 2).unwrap()];
    prepare.extend(u16::try_from(raw.len()).unwrap().to_be_bytes());
    prepare.extend(prefix);
    prepare.push(0);
    let mut id = [0; ID_LEN];
    if slot.prepare(&prepare, 1, &ID, &mut id).is_err() {
        return;
    }
    assert_eq!(id, ID);
    let len = ID_LEN + rest.len();
    let mut execute = vec![0xa0, 0x7b, 1, 2, 0];
    execute.extend(u16::try_from(len).unwrap().to_be_bytes());
    execute.extend(id);
    execute.extend(rest);
    execute.extend([0, 0]);
    let n = execute.len();
    buffer[..n].copy_from_slice(&execute);
    let result = slot.route(&mut buffer, n, 2, None);
    if Apdu::parse(raw).is_err() {
        assert_eq!(result, Action::Reply(Reply::Error(Sw::WRONG_LENGTH)));
        return;
    }
    assert_eq!(result, Action::Execute(raw.len()));
    assert_eq!(&buffer[..raw.len()], raw);
    assert!(!matches!(
        slot.route(&mut execute, n, 3, None),
        Action::Execute(_)
    ));
    assert!(slot.finish(&[0x90, 0], 4, Outcome::Completed));
    assert!(!slot.finish(&[0x90, 0], 5, Outcome::Completed));
}
