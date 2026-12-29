// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;
use rsk_sdk::presence::{Account, AccountChoice, AccountPicker, Accounts};

pub(super) struct Discovery<'a, S: Storage> {
    pub fs: &'a mut rsk_fs::Fs<S>,
    pub rp_id_hash: &'a [u8; 32],
    pub seed: &'a [u8; 32],
    pub uv: bool,
    pub slots: &'a [u16],
    pub best: &'a mut Best,
}

impl<S: Storage> Discovery<'_, S> {
    pub fn select(mut self, picker: &mut dyn AccountPicker, rp: &str) -> Result<(), CtapError> {
        let count = u16::try_from(self.slots.len()).map_err(|_| CtapError::Other)?;
        match picker.select_account(rp, count, &mut self) {
            AccountChoice::Selected(index) => {
                // The last label drawn need not be the row that was tapped.
                self.account(index).ok_or(CtapError::Other)?;
                self.best.user_selected = true;
                Ok(())
            }
            AccountChoice::Declined | AccountChoice::Timeout => Err(CtapError::OperationDenied),
            AccountChoice::Cancelled => Err(CtapError::KeepAliveCancel),
            AccountChoice::Unavailable => Err(CtapError::Other),
        }
    }
}

impl<S: Storage> Accounts for Discovery<'_, S> {
    fn account(&mut self, index: u16) -> Option<Account<'_>> {
        let slot = *self.slots.get(usize::from(index))?;
        let mut rec = [0; CRED_REC_MAX];
        let n = self.fs.read(EF_CRED + slot, &mut rec)?;
        let record = rec.get(..n)?;
        if record.get(..32)? != self.rp_id_hash {
            return None;
        }
        // Recheck the same visibility rules as discovery, including credProtect.
        *self.best = Best::new();
        self.best.consider(
            self.seed,
            self.rp_id_hash,
            cred_record_box(record),
            Some(record.get(32..RECORD_PREFIX)?),
            Some(slot),
            self.uv,
            false,
            &mut [0; CRED_REC_MAX],
        )?;
        Some(Account {
            name: self.best.name.get(..self.best.name_len)?,
            display_name: self.best.display.get(..self.best.display_len)?,
            slot,
        })
    }
}
