//! `fleet_screen` 停靠点与车队总览页签绘制。
use super::FleetScreen;
use crate::draw::{Align, Corners, DrawList, FontStyle, Rect};
use crate::i18n::tr;
use crate::tokens::{FONT_CAPTION, FONT_MICRO};

pub(super) fn draw_fleet_tab(s: &FleetScreen, panel: Rect, r_card: Corners, out: &mut DrawList) {
    let t = *out.look.tokens();
    out.styled_text(
        panel.x + 16.0,
        panel.y + 84.0,
        tr("ui.fleet.docks_heading"),
        FONT_CAPTION,
        FontStyle::Semibold,
        None,
        t.text_secondary,
        Align::Left,
    );
    if s.docks.is_empty() {
        out.styled_text(
            panel.x + 20.0,
            panel.y + 112.0,
            tr("ui.fleet.docks_empty"),
            FONT_CAPTION,
            FontStyle::Regular,
            None,
            t.text_disabled,
            Align::Left,
        );
    } else {
        for (i, d) in s.docks.iter().take(4).enumerate() {
            let y = panel.y + 106.0 + i as f32 * 34.0;
            let row = Rect::new(panel.x + 16.0, y, panel.w - 32.0, 28.0);
            out.skin("panel_inset", row, |out| {
                out.fill_rounded(row, r_card, t.surface_console);
                out.frame_rounded(row, r_card, t.border_subtle, 1.0);
            });
            let txt = format!(
                "#{} {}  ({} {} {})",
                d.number, d.name, d.pos[0], d.pos[1], d.pos[2]
            );
            out.styled_text(
                row.x + 10.0,
                row.y + 6.0,
                &txt,
                FONT_CAPTION,
                FontStyle::MonoNumeric,
                Some(row.w - 180.0),
                t.text_primary,
                Align::Left,
            );
            let open = s.creative || d.powered;
            let btn = s.dock_btn_rect(panel, i);
            let btn_skin = if open {
                "button_primary"
            } else {
                "button_disabled"
            };
            out.skin(btn_skin, btn, |out| {
                out.fill_rounded(
                    btn,
                    r_card,
                    if open {
                        t.func_logistics.bg
                    } else {
                        t.surface_recessed
                    },
                );
                out.frame_rounded(
                    btn,
                    r_card,
                    if open {
                        t.func_logistics.border
                    } else {
                        t.border_subtle
                    },
                    1.0,
                );
            });
            let lbl = tr(if open {
                "ui.fleet.dock_jump"
            } else {
                "ui.fleet.dock_offline"
            });
            out.styled_text(
                btn.x + btn.w * 0.5,
                btn.y + 4.0,
                &lbl,
                FONT_MICRO,
                FontStyle::Semibold,
                Some(btn.w - 6.0),
                if open {
                    t.func_logistics.fg
                } else {
                    t.text_disabled
                },
                Align::Center,
            );
        }
    }

    let fleet_y = panel.y + 252.0;
    out.styled_text(
        panel.x + 16.0,
        fleet_y,
        tr("ui.fleet.vehicles_heading"),
        FONT_CAPTION,
        FontStyle::Semibold,
        None,
        t.text_secondary,
        Align::Left,
    );
    if s.fleet.is_empty() {
        out.styled_text(
            panel.x + 20.0,
            fleet_y + 24.0,
            tr("ui.fleet.vehicles_empty"),
            FONT_CAPTION,
            FontStyle::Regular,
            None,
            t.text_disabled,
            Align::Left,
        );
    } else {
        for (i, v) in s.fleet.iter().take(4).enumerate() {
            let y = fleet_y + 22.0 + i as f32 * 30.0;
            let row = Rect::new(panel.x + 16.0, y, panel.w - 32.0, 26.0);
            out.skin("panel_inset", row, |out| {
                out.fill_rounded(row, r_card, t.surface_console);
                out.frame_rounded(row, r_card, t.border_subtle, 1.0);
            });
            let txt = format!(
                "#{} {}  ({} {} {})",
                v.id, v.label, v.pos[0], v.pos[1], v.pos[2]
            );
            out.styled_text(
                row.x + 10.0,
                row.y + 5.0,
                &txt,
                FONT_CAPTION,
                FontStyle::MonoNumeric,
                Some(row.w - 170.0),
                t.text_primary,
                Align::Left,
            );
            let status_key = if v.flood_pct >= 0.25 {
                ("ui.fleet.state_flood", t.func_danger.fg)
            } else if v.low_power {
                ("ui.fleet.state_low_pwr", t.func_power.fg)
            } else if v.driving {
                ("ui.fleet.state_driving", t.accent_primary.fg)
            } else if v.docked {
                ("ui.fleet.state_docked", t.func_logistics.fg)
            } else if v.asleep {
                ("ui.fleet.state_sleep", t.text_disabled)
            } else {
                ("ui.fleet.state_ready", t.func_process.fg)
            };
            out.styled_text(
                row.right() - 10.0,
                row.y + 5.0,
                tr(status_key.0),
                FONT_MICRO,
                FontStyle::Semibold,
                Some(120.0),
                status_key.1,
                Align::Right,
            );
        }
    }
}
