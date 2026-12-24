//! `fleet_screen` 纯 `DrawList` 绘制实现（暗色「暮锻」/浅色「瓷昼」/「经典」自适应）。
use super::{BlueprintCategory, FleetScreen, FleetTab};
use crate::draw::{Align, Color, Corners, DrawList, FontStyle, Rect};
use crate::i18n::{tr, tr_args};
use crate::measure::FallbackMeasure;
use crate::skin::Look;
use crate::tokens::{Radius, FONT_CAPTION, FONT_H2, FONT_MICRO, FONT_TITLE};
use crate::widgets::{draw_keycap, draw_segmented};

fn cat_badge(cat: BlueprintCategory, out: &DrawList) -> (&'static str, Color) {
    let t = out.look.tokens();
    match cat {
        BlueprintCategory::Land => ("ui.fleet.cat_land", t.func_power.fg),
        BlueprintCategory::Water => ("ui.fleet.cat_water", t.func_fluid.fg),
        BlueprintCategory::Air => ("ui.fleet.cat_air", t.func_process.fg),
    }
}

fn radius(look: Look, r: Radius) -> Corners {
    if look == Look::Classic {
        Radius::R0.corners()
    } else {
        r.corners()
    }
}

pub(super) fn draw_fleet_screen(s: &FleetScreen, out: &mut DrawList) {
    let t = *out.look.tokens();
    let panel = s.panel_rect();
    let r_panel = radius(out.look, Radius::R3);
    let r_card = radius(out.look, Radius::R2);

    out.fill(Rect::new(0.0, 0.0, s.size.0, s.size.1), t.bg_scrim);
    out.skin("panel_cockpit", panel, |out| {
        out.fill_rounded(panel, r_panel, t.surface_base);
        if out.look != Look::Classic {
            out.highlight_edge(panel, r_panel, t.border_highlight);
        }
        out.frame_rounded(panel, r_panel, t.border_default, 1.0);
    });

    out.styled_text(
        panel.x + 16.0,
        panel.y + 12.0,
        tr("ui.fleet.title"),
        FONT_H2,
        FontStyle::Semibold,
        Some(panel.w - 140.0),
        t.text_primary,
        Align::Left,
    );
    draw_keycap(
        out,
        panel.right() - 80.0,
        panel.y + 12.0,
        "Esc",
        &FallbackMeasure,
    );
    let close = s.close_rect(panel);
    out.skin("button", close, |out| {
        out.fill_rounded(close, radius(out.look, Radius::R1), t.surface_recessed);
        out.frame_rounded(close, radius(out.look, Radius::R1), t.border_subtle, 1.0);
    });
    out.styled_text(
        close.x + close.w * 0.5,
        close.y + 4.0,
        "×",
        FONT_TITLE,
        FontStyle::Semibold,
        None,
        t.text_primary,
        Align::Center,
    );

    let tab_blueprints = tr("ui.fleet.tab_blueprints");
    let tab_fleet = tr("ui.fleet.tab_fleet");
    draw_segmented(
        out,
        s.tab_rect(panel),
        &[tab_blueprints.as_str(), tab_fleet.as_str()],
        &s.tabs,
        true,
    );

    match s.tab {
        FleetTab::Blueprints => draw_blueprints_tab(s, panel, r_card, out),
        FleetTab::Fleet => super::draw_fleet::draw_fleet_tab(s, panel, r_card, out),
    }
}

fn draw_blueprints_tab(s: &FleetScreen, panel: Rect, r_card: Corners, out: &mut DrawList) {
    let t = *out.look.tokens();
    for (i, bp) in s.blueprints.iter().take(6).enumerate() {
        let card = s.card_rect(panel, i);
        let active = i == s.selected;
        out.skin("panel_inset", card, |out| {
            out.fill_rounded(
                card,
                r_card,
                if active {
                    t.surface_elevated
                } else {
                    t.surface_recessed
                },
            );
            if active && out.look != Look::Classic {
                out.highlight_edge(card, r_card, t.border_highlight);
            }
            out.frame_rounded(
                card,
                r_card,
                if active {
                    t.accent_primary.fg
                } else {
                    t.border_subtle
                },
                if active { 1.5 } else { 1.0 },
            );
        });
        let (cat_key, cat_color) = cat_badge(bp.category, out);
        let badge = Rect::new(card.right() - 42.0, card.y + 8.0, 34.0, 16.0);
        out.fill_rounded(
            badge,
            radius(out.look, Radius::R1),
            cat_color.with_alpha(41),
        );
        out.frame_rounded(
            badge,
            radius(out.look, Radius::R1),
            cat_color.with_alpha(140),
            1.0,
        );
        out.styled_text(
            badge.x + badge.w * 0.5,
            badge.y + 2.0,
            tr(cat_key),
            FONT_MICRO,
            FontStyle::Semibold,
            None,
            cat_color,
            Align::Center,
        );
        out.styled_text(
            card.x + 10.0,
            card.y + 10.0,
            &bp.name,
            FONT_TITLE,
            FontStyle::Semibold,
            Some(card.w - 58.0),
            t.text_primary,
            Align::Left,
        );
        let dim = format!("{}×{}×{}", bp.size[0], bp.size[1], bp.size[2]);
        out.styled_text(
            card.x + 10.0,
            card.y + 36.0,
            &dim,
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some(card.w - 20.0),
            t.text_secondary,
            Align::Left,
        );
        let count_txt = tr_args("ui.fleet.blocks", &[("n", &bp.total_blocks.to_string())]);
        let state_color = if bp.ready() {
            t.func_logistics.fg
        } else {
            t.func_power.fg
        };
        out.styled_text(
            card.x + 10.0,
            card.y + 56.0,
            &count_txt,
            FONT_MICRO,
            FontStyle::Regular,
            Some(card.w - 20.0),
            state_color,
            Align::Left,
        );
    }

    let rx = panel.x + 16.0 + (panel.w * 0.52).max(170.0) + 14.0;
    let rw = (panel.right() - 16.0 - rx).max(120.0);
    let detail = Rect::new(rx, panel.y + 84.0, rw, panel.h - 140.0);
    out.skin("panel_inset", detail, |out| {
        out.fill_rounded(detail, r_card, t.surface_console);
        out.frame_rounded(detail, r_card, t.border_subtle, 1.0);
    });
    if let Some(bp) = s.blueprints.get(s.selected) {
        out.styled_text(
            detail.x + 12.0,
            detail.y + 10.0,
            &bp.name,
            FONT_TITLE,
            FontStyle::Semibold,
            Some(detail.w - 24.0),
            t.text_primary,
            Align::Left,
        );
        for (idx, part) in bp.parts.iter().take(10).enumerate() {
            let py = detail.y + 38.0 + idx as f32 * 22.0;
            let ok = part.have >= part.need;
            out.styled_text(
                detail.x + 12.0,
                py,
                &part.label,
                FONT_CAPTION,
                FontStyle::Regular,
                Some(detail.w - 92.0),
                t.text_primary,
                Align::Left,
            );
            let qty = format!("{}/{}", part.have, part.need);
            out.styled_text(
                detail.right() - 12.0,
                py,
                &qty,
                FONT_CAPTION,
                FontStyle::MonoNumeric,
                Some(72.0),
                if ok {
                    t.func_logistics.fg
                } else {
                    t.func_danger.fg
                },
                Align::Right,
            );
        }
        let act = s.action_rect(panel);
        let btn_bg = if s.creative {
            t.accent_primary.fg
        } else {
            t.surface_elevated
        };
        let btn_fg = if s.creative {
            t.text_on_accent
        } else {
            t.text_primary
        };
        let act_skin = if s.creative {
            "button_primary"
        } else {
            "button"
        };
        out.skin(act_skin, act, |out| {
            out.fill_rounded(act, r_card, btn_bg);
            out.frame_rounded(act, r_card, t.accent_primary.border, 1.0);
        });
        let label = tr(if s.creative {
            "ui.fleet.deploy"
        } else {
            "ui.fleet.check_mats"
        });
        out.styled_text(
            act.x + act.w * 0.5,
            act.y + 7.0,
            &label,
            FONT_CAPTION,
            FontStyle::Semibold,
            Some(act.w - 12.0),
            btn_fg,
            Align::Center,
        );
    }
}
