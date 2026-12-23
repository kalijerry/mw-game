//! 船只平视仪表：航向弧度尺、吃水/干舷读数、进水条与稳性 `GM < 0` 倾覆告警。
use super::{draw_bar, hud_chip, pulse_alpha, VehicleHudModel};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::tokens::{FONT_CAPTION, FONT_MICRO};

pub(super) fn draw_boat(
    out: &mut DrawList,
    screen: Rect,
    y_cursor: f32,
    model: &VehicleHudModel,
) -> Vec<Rect> {
    let mut rects = Vec::new();
    let t = *out.look.tokens();
    let tel = &model.tel;

    // 顶部居中航向弧度尺。
    if let Some(heading) = tel.heading_deg {
        let card = Rect::new(
            screen.x + (screen.w - 156.0) * 0.5,
            screen.y + 18.0,
            156.0,
            30.0,
        );
        hud_chip(out, card, None);
        let center = [card.x + card.w * 0.5, card.bottom() + 26.0];
        let rad_start = std::f32::consts::PI * 1.28;
        let rad_end = std::f32::consts::PI * 1.72;
        out.arc(center, 46.0, rad_start, rad_end, t.border_default, 1.5);
        let norm = heading.rem_euclid(360.0) / 360.0;
        let ang = rad_start + (rad_end - rad_start) * norm;
        let (s, c) = ang.sin_cos();
        out.polyline(
            vec![
                [center[0] + c * 41.0, center[1] + s * 41.0],
                [center[0] + c * 50.0, center[1] + s * 50.0],
            ],
            t.func_fluid.fg,
            2.0,
            false,
        );
        out.styled_text(
            card.x + card.w * 0.5,
            card.y + 10.0,
            format!("{:03.0}°", heading.rem_euclid(360.0)),
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some(54.0),
            t.text_primary,
            Align::Center,
        );
        rects.push(card);
    }

    // 底部吃水/干舷/进水条卡片（仅在存在任一航海遥测字段时绘制）。
    let has_hydro = tel.draft.is_some()
        || tel.freeboard.is_some()
        || tel.flood_pct.is_some()
        || tel.gm_transverse.is_some();
    if has_hydro {
        let w = 236.0_f32.min((screen.w - 32.0).max(120.0));
        let h = if tel.flood_pct.is_some() { 40.0 } else { 22.0 };
        let card = Rect::new(screen.x + (screen.w - w) * 0.5, y_cursor - h, w, h);
        let danger = tel.capsize_warn || tel.gm_transverse.is_some_and(|gm| gm < 0.0);
        hud_chip(out, card, danger.then_some(t.func_danger.fg));
        let mut parts = Vec::new();
        if let Some(d) = tel.draft {
            parts.push(format!("{} {d:.1}", model.labels.draft_label));
        }
        if let Some(f) = tel.freeboard {
            parts.push(format!("{} {f:.1}", model.labels.freeboard_label));
        }
        if let Some(gm) = tel.gm_transverse {
            parts.push(format!("GM {gm:.2}"));
        }
        out.styled_text(
            card.x + 8.0,
            card.y + 5.0,
            parts.join(" · "),
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(card.w - 16.0),
            if danger {
                t.func_danger.fg
            } else {
                t.text_primary
            },
            Align::Left,
        );
        if let Some(flood) = tel.flood_pct {
            let pct = (flood * 100.0).clamp(0.0, 100.0);
            let fg = if flood >= 0.25 {
                t.func_danger.fg
            } else if flood > 0.01 {
                t.func_power.fg
            } else {
                t.func_fluid.fg
            };
            out.styled_text(
                card.x + 8.0,
                card.y + 22.0,
                format!("{} {pct:.0}%", model.labels.flood_label),
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(82.0),
                fg,
                Align::Left,
            );
            draw_bar(
                out,
                Rect::new(
                    card.x + 92.0,
                    card.y + 25.0,
                    (card.w - 102.0).max(16.0),
                    7.0,
                ),
                flood.clamp(0.0, 1.0),
                fg,
                Some(0.25),
            );
        }
        rects.push(card);
        if danger {
            let alpha = pulse_alpha(model, 250, 120);
            let fg = t.func_danger.fg.with_alpha(alpha);
            let alert = Rect::new(
                screen.x + (screen.w - 196.0) * 0.5,
                card.y - 28.0,
                196.0,
                22.0,
            );
            hud_chip(out, alert, Some(fg));
            out.styled_text(
                alert.x + alert.w * 0.5,
                alert.y + 4.0,
                &model.labels.capsize_warn,
                FONT_CAPTION,
                FontStyle::Semibold,
                Some(alert.w - 12.0),
                fg,
                Align::Center,
            );
            rects.push(alert);
        }
    }

    rects
}
