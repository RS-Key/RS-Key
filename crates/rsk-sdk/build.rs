// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

//! Resolve the reported device firmware version (its consumers are listed on
//! `rsk_sdk::FIRMWARE_VERSION`). `FW_VERSION=X.Y.Z` overrides the default
//! release, emitted as `PK_FW_VERSION_{MAJOR,MINOR,PATCH}` for `env!`.
use std::env;

const RELEASE: &str = "0.5.3";

fn main() {
    println!("cargo:rerun-if-env-changed=FW_VERSION");
    println!("cargo:rerun-if-changed=build.rs");

    for (prefix, [major, minor, patch]) in [
        ("PK_BUILD", components(RELEASE)),
        (
            "PK_FW",
            components(&env::var("FW_VERSION").unwrap_or_else(|_| RELEASE.into())),
        ),
    ] {
        println!("cargo:rustc-env={prefix}_VERSION_MAJOR={major}");
        println!("cargo:rustc-env={prefix}_VERSION_MINOR={minor}");
        println!("cargo:rustc-env={prefix}_VERSION_PATCH={patch}");
    }
}

fn components(raw: &str) -> [u8; 3] {
    let parts: Vec<&str> = raw.trim().split('.').collect();
    assert!(
        (1..=3).contains(&parts.len()),
        "FW_VERSION={raw:?} must be X, X.Y, or X.Y.Z"
    );
    let component = |i: usize| -> u8 {
        match parts.get(i) {
            None => 0,
            Some(s) => s.trim().parse::<u8>().unwrap_or_else(|_| {
                panic!("FW_VERSION={raw:?}: component {s:?} is not an integer 0..=255")
            }),
        }
    };
    [component(0), component(1), component(2)]
}
