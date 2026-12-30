// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

#![cfg_attr(not(test), no_std)]

//! P-521 multipliers used by rsk-ec. A separate crate lets the firmware tune
//! their code size independently of the other curves and the upstream field arithmetic.

mod comb_p521;
mod comb_p521_params;
mod ecdh_p521;

pub use comb_p521::comb_mul_p521;
pub use ecdh_p521::mul as ecdh;
