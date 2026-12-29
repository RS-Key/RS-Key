// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

use super::*;

/// Cancel takes the place of the tab bar for the duration of a host request.
pub const ACCOUNT_CANCEL_RECT: Rect = Rect::new(14, NAV_TOP, PANEL_W - 28, crate::NAV_H - 4);
const _: () = assert!(PAGER_NEXT_RECT.y + PAGER_NEXT_RECT.h < ACCOUNT_CANCEL_RECT.y);

/// Show the real RP suffix and a local number even if two labels look alike.
pub fn render_account_picker<D: DrawTarget<Color = Rgb565>>(
    t: &mut D,
    rp: &Label,
    accounts: &[(Label, u16)],
    page: u16,
    total: u16,
) -> Result<(), D::Error> {
    t.clear(crate::theme::color(BG))?;
    render_header(t, "Choose account", true, Some(Glyph::Key))?;
    title_bar_to(
        t,
        rp.as_str(),
        theme::TEXT,
        false,
        PANEL_W - 13,
        true,
        rp.truncated,
    )?;
    let rows = accounts.len().min(crate::PK_ROWS_MAX);
    components::list::group_card(t, PK_LIST_TOP, rows as u16)?;
    for (i, (name, number)) in accounts.iter().take(rows).enumerate() {
        let mut buf = [0; 5];
        components::list::row(
            t,
            PK_LIST_TOP,
            i as u16,
            Glyph::Key,
            name.as_str(),
            Some((fmt_u16(*number, &mut buf), theme::ACCENT)),
            true,
            false,
            false,
            name.truncated,
        )?;
    }
    let pages = page_count(total);
    if pages > 1 {
        render_pager(t, page.min(pages - 1), pages)?;
    }
    outline_button(t, ACCOUNT_CANCEL_RECT, "Cancel", theme::DANGER)
}
