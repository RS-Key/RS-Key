// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;
use crate::theme::Theme;

#[test]
fn account_picker_reserves_cancel_and_clamps_the_last_page() {
    assert_eq!(ACCOUNT_CANCEL_RECT, Rect::new(14, NAV_TOP, 212, 32));
    let rp = Label::clamp(b"example.org");
    let names = [(Label::clamp(b"Alex"), 1)];
    for palette in [Theme::Dark, Theme::Light] {
        palette.with(|| {
            for (page, total, last) in [(0, 1, None), (2, 6, Some(1))] {
                let mut panel = Rec::new();
                render_account_picker(&mut panel, &rp, &names, page, total).unwrap();
                let mut expected = Rec::new();
                expected.clear(theme::color(BG)).unwrap();
                if let Some(last) = last {
                    render_pager(&mut expected, last, 2).unwrap();
                }
                for y in PAGER_PREV_RECT.y..NAV_TOP {
                    for x in 0..PANEL_W {
                        assert_eq!(panel.at(x, y), expected.at(x, y), "{palette:?} ({x},{y})");
                    }
                }
            }
        });
    }
}

#[test]
fn account_picker_keeps_the_domain_suffix_and_separates_duplicate_names() {
    let rp =
        Label::clamp_domain(b"login.this-is-a-long-subdomain-for-a-padded-lookalike.example.org");
    let names = [
        (Label::clamp(&[b'W'; 70]), 256),
        (Label::clamp(&[b'W'; 70]), 1),
    ];
    for palette in [Theme::Dark, Theme::Light] {
        let mut panel = Rec::new();
        palette
            .with(|| render_account_picker(&mut panel, &rp, &names, 0, 6))
            .unwrap();
        assert!(!panel.oob);
        let mut expected = Rec::new();
        palette.with(|| {
            for (i, label) in ["256", "1"].iter().enumerate() {
                let row = crate::row_rect(PK_LIST_TOP, i as u16);
                font::right(
                    &mut expected,
                    label,
                    EgPoint::new(208, i32::from(row.y + row.h / 2)),
                    Role::Body,
                    theme::ACCENT,
                    theme::ROW_BG,
                )
                .unwrap();
            }
            render_pager(&mut expected, 0, 2).unwrap();
        });
        for (i, written) in expected.writes.iter().enumerate() {
            if *written {
                assert_eq!(panel.px[i], expected.px[i], "{palette:?} pixel {i}");
            }
        }
        assert!(has_color(
            &panel,
            ACCOUNT_CANCEL_RECT,
            palette.color(theme::DANGER)
        ));
        let mut title = Rec::new();
        palette
            .with(|| {
                title_bar_to(
                    &mut title,
                    rp.as_str(),
                    theme::TEXT,
                    false,
                    PANEL_W - 13,
                    true,
                    true,
                )
            })
            .unwrap();
        for y in STATUS_BAR_H..CONTENT_TOP {
            for x in 0..PANEL_W {
                if title.at(x, y) == palette.color(theme::TEXT) {
                    assert_eq!(panel.at(x, y), palette.color(theme::TEXT));
                }
            }
        }
    }
}

#[test]
fn onboarding_lock_has_a_tinted_background_only_in_light_mode() {
    for (palette, disc) in [
        (Theme::Dark, theme::SURFACE),
        (Theme::Light, theme::TINT_BLUE),
        (Theme::Nord, theme::SURFACE),
    ] {
        let mut panel = Rec::new();
        palette
            .with(|| render(&mut panel, &Screen::Onboard))
            .unwrap();
        assert_eq!(panel.at(96, 68), palette.color(disc), "{palette:?}");
    }
}

#[test]
fn splash_edges_blend_into_the_panel_outside_and_the_logo_inside() {
    let blue = theme::LOGO_BLUE;
    let white = Rgb565::new(31, 63, 31);
    for palette in [Theme::Dark, Theme::Light] {
        let mut panel = Rec::new();
        palette
            .with(|| render(&mut panel, &Screen::Splash))
            .unwrap();
        assert_eq!(
            panel.at(117, 86),
            crate::aa::blend_coverage(blue, palette.color(BG), 8)
        );
        assert_eq!(panel.at(116, 96), crate::aa::blend_coverage(white, blue, 6));
    }
}

#[test]
fn primary_and_secondary_buttons_keep_their_own_caption_colors() {
    for palette in [Theme::Dark, Theme::Light, Theme::Nord] {
        for (rect, label, fill, ink) in [
            (ALLOW_RECT, "Allow", theme::APPROVE, theme::ON_ACTION),
            (BACKUP_SEAL_RECT, "Seal backup", theme::KEY_BG, theme::TEXT),
        ] {
            let mut panel = Rec::new();
            palette
                .with(|| button(&mut panel, rect, label, fill))
                .unwrap();
            assert!(
                has_color(&panel, rect, palette.color(ink)),
                "{palette:?} {label}"
            );
        }
    }
}

#[test]
fn theme_picker_clamps_a_stale_page_to_the_last_available_choices() {
    let mut last = Rec::new();
    let mut stale = Rec::new();
    render(&mut last, &Screen::Settings(view(SettingsPage::Themes(1)))).unwrap();
    render(
        &mut stale,
        &Screen::Settings(view(SettingsPage::Themes(u16::MAX))),
    )
    .unwrap();
    assert_eq!(last.px, stale.px);
    assert!(!last.oob && !stale.oob);
}

#[test]
fn theme_picker_marks_only_the_selected_row_and_keeps_swatches_in_their_own_colors() {
    assert_eq!(Theme::on_page(0).next(), Some(Theme::Dark));
    assert_eq!(Theme::on_page(0).nth(1), Some(Theme::Light));
    assert_eq!(Theme::Dark.label(), "RS-Key Dark");
    assert_eq!(Theme::Light.label(), "RS-Key Light");
    for active in [Theme::Dark, Theme::Light, Theme::TokyoNight] {
        active.with(|| {
            for page in [0, 1] {
                let mut panel = Rec::new();
                render(
                    &mut panel,
                    &Screen::Settings(view(SettingsPage::Themes(page))),
                )
                .unwrap();
                assert!(!panel.oob);
                for (i, choice) in Theme::on_page(page).enumerate() {
                    let r = crate::row_rect(PK_LIST_TOP, i as u16);
                    let check = Rect::new(r.x + 8, r.y + 9, 16, 16);
                    assert_eq!(
                        has_color(&panel, check, active.color(theme::ACCENT)),
                        active == choice
                    );
                    let y = r.y + r.h / 2;
                    let label = Rect::new(38, y - 10, 90, 20);
                    let ink = if active == choice {
                        theme::ACCENT_TEXT
                    } else {
                        theme::TEXT
                    };
                    assert!(has_color(&panel, label, active.color(ink)), "{choice:?}");
                    let x = r.x + r.w - 69;
                    assert_eq!(panel.at(x, y), choice.color(theme::BG));
                    assert_eq!(panel.at(x + 34, y), choice.color(theme::ACCENT));
                    // A second opaque square behind the fill leaks into these corners.
                    for cx in [x, x + 17, x + 34, x + 51] {
                        for px in [cx - 6, cx + 5] {
                            for py in [y - 6, y + 5] {
                                assert_eq!(panel.at(px, py), active.color(theme::ROW_BG));
                            }
                        }
                    }
                }
            }
        });
    }
}

#[test]
fn only_the_pin_removal_prompt_has_a_destructive_hold_button() {
    use crate::PinRemoval;
    for palette in [Theme::Dark, Theme::Light] {
        for (state, ink) in [
            (PinRemoval::Confirm, theme::WARN),
            (PinRemoval::Removed, theme::OK),
            (PinRemoval::Failed, theme::DANGER),
        ] {
            let mut panel = Rec::new();
            palette
                .with(|| render_remove_pin(&mut panel, state))
                .unwrap();
            assert!(!panel.oob);
            let lock = Rect::new(PANEL_W / 2 - 16, 51, 32, 32);
            assert!(has_color(&panel, lock, palette.color(ink)));
            assert_eq!(
                has_color(&panel, DEL_HOLD_RECT, palette.color(theme::DANGER_FILL)),
                state == PinRemoval::Confirm
            );
        }
    }
}
