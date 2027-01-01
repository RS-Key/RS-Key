// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;

#[test]
fn get_info_packs_the_release_above_the_legacy_version_range() {
    assert_eq!(BUILD_VERSION, [0, 5, 3]);
    assert_eq!(ctap_version([0, 0, 0]), 0x0100_0000);
    assert_eq!(ctap_version([255, 254, 253]), 0x01ff_fefd);
    let (major, minor, patch) = FIRMWARE_VERSION;
    assert_eq!(DEFAULT_VERSION, [major, minor, patch]);
    assert_eq!(FIRMWARE_VERSION_U32.to_be_bytes(), [1, major, minor, patch]);
    if option_env!("FW_VERSION").is_none() {
        assert_eq!(FIRMWARE_VERSION, (0, 5, 3));
    }
}

#[test]
fn serial4_masks_the_chip_id_to_eight_digits() {
    // The top 6 bits of byte 0 are cleared, so the serial never exceeds
    // 0x03FF_FFFF — ykman prints it as decimal and a wider value would not fit
    // the 8 digits every one of the four reporters is expected to show.
    assert_eq!(serial4([0xFF; 8]), [0x03, 0xFF, 0xFF, 0xFF]);
    assert_eq!(
        serial4([0x12, 0x34, 0x56, 0x78, 0xAA, 0xBB, 0xCC, 0xDD]),
        [0x02, 0x34, 0x56, 0x78]
    );
    assert!(u32::from_be_bytes(serial4([0xFF; 8])) <= 0x03FF_FFFF);
}

#[test]
fn the_build_version_decimal_parser_handles_every_supported_component() {
    for value in 0..=u8::MAX {
        let text = value.to_string();
        assert_eq!(env_u8(std::hint::black_box(&text)), value);
    }
    assert_eq!(env_u8(std::hint::black_box("")), 0);
}
