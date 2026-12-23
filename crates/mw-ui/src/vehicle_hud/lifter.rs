//! 飞艇/升力器平视仪表：高度与升降速标尺 + 气囊温度与浮重比双条（含 `1.0` 悬停平衡刻度）。
use super::{draw_bar, hud_chip, VehicleHudModel};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::tokens::{FONT_MICRO, FONT_TITLE};

pub(super) fn draw_lifter(
    out: &mut DrawList,
    screen: Rect,
    y_cursor: f32,
    model: &VehicleHudModel,
) -> Vec<Rect> {
    let mut rects = Vec::new();
    let t = *out.look.tokens();
    let tel = &model.tel;

    // 底部气囊温度与浮重比双条卡片（存在任一可选字段时展示）。
    if tel.heat.is_some() || tel.buoyant.is_some() {
        let w = 236.0_f32.min((screen.w - 32.0).max(120.0));
        let h = 42.0;
        let card = Rect::new(screen.x + (screen.w - w) * 0.5, y_cursor - h, w, h);
        hud_chip(out, card, None);
        if let Some(heat) = tel.heat {
            let pct = (heat * 100.0).clamp(0.0, 100.0);
            out.styled_text(
                card.x + 10.0,
                card.y + 5.0,
                format!("{} {pct:.0}%", model.labels.heat_label),
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(88.0),
                t.func_power.fg,
                Align::Left,
            );
            draw_bar(
                out,
                Rect::new(
                    card.x + 100.0,
                    card.y + 8.0,
                    (card.w - 110.0).max(16.0),
                    7.0,
                ),
                heat.clamp(0.0, 1.0),
                t.func_power.fg,
                None,
            );
        }
        if let Some(buoy) = tel.buoyant {
            let fg = if buoy >= 1.0 {
                t.func_logistics.fg
            } else {
                t.func_process.fg
            };
            out.styled_text(
                card.x + 10.0,
                card.y + 23.0,
                format!("{} {buoy:.2}", model.labels.buoy_label),
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(88.0),
                fg,
                Align::Left,
            );
            // 0.0..=2.0 映射到进度条，1.0 悬停平衡刻度固定居中 (0.5)。
            draw_bar(
                out,
                Rect::new(
                    card.x + 100.0,
                    card.y + 26.0,
                    (card.w - 110.0).max(16.0),
                    7.0,
                ),
                (buoy / 2.0).clamp(0.0, 1.0),
                fg,
                Some(0.5),
            );
        }
        rects.push(card);
    }

    // 右侧高度与升降速率标尺。
    if let Some(alt) = tel.altitude.or(model.height) {
        let card = Rect::new(
            screen.right() - 108.0,
            screen.y + (screen.h - 58.0) * 0.5,
            92.0,
            58.0,
        );
        hud_chip(out, card, None);
        out.styled_text(
            card.x + 8.0,
            card.y + 5.0,
            &model.labels.alt_label,
            FONT_MICRO,
            FontStyle::Regular,
            Some(card.w - 16.0),
            t.text_secondary,
            Align::Left,
        );
        out.styled_text(
            card.x + 8.0,
            card.y + 18.0,
            format!("{alt:.0}"),
            FONT_TITLE,
            FontStyle::MonoNumeric,
            Some(card.w - 16.0),
            t.text_primary,
            Align::Left,
        );
        if let Some(vs) = tel.climb_rate {
            let arrow = if vs > 0.25 {
                "▲"
            } else if vs < -0.25 {
                "▼"
            } else {
                "─"
            };
            out.styled_text(
                card.x + 8.0,
                card.y + 40.0,
                format!("{arrow} {vs:+.1}"),
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(card.w - 16.0),
                t.func_fluid.fg,
                Align::Left,
            );
        }
        rects.push(card);
    }

    rects
}
