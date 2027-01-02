// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

mod build_p521;
#[path = "src/comb_p521_params.rs"]
mod comb_p521_params;

fn main() {
    build_p521::generate();
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/comb_p521_params.rs");
    println!("cargo:rerun-if-changed=build_p521.rs");
}
