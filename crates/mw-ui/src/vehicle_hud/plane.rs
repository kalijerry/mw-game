//! 固定翼飞机平视仪表：居中轻量化人工地平线/俯仰刻度、高度爬升率标尺、起飞引导、AoA/失速告警。
use super::{draw_bar, hud_chip, pulse_alpha, VehicleHudModel};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::tokens::{FONT_CAPTION, FONT_MICRO, FONT_TITLE};

pub(super) fn draw_plane(
    out: &mut DrawList,
    screen: Rect,
    y_cursor: f32,
    model: &VehicleHudModel,
) -> Vec<Rect> {
    let mut rects = Vec::new();
    let t = *out.look.tokens();
    let tel = &model.tel;

    // 居中轻量化人工地平线（仅在有姿态角或画面足够宽敞时显示，避开准星中心）。
    if let (Some(pitch), Some(roll)) = (tel.pitch_deg, tel.roll_deg) {
        let cx = screen.x + screen.w * 0.5;
        let cy = screen.y + screen.h * 0.5;
        let r = roll.to_radians();
        let (sin_r, cos_r) = r.sin_cos();
        let pitch_px = pitch.clamp(-35.0, 35.0) * 1.4;
        let line_c = t.accent_primary.fg.with_alpha(120);
        let gap = 28.0;
        let half = 76.0;
        let pt = |dx: f32, dy: f32| [cx + dx * cos_r - dy * sin_r, cy + dx * sin_r + dy * cos_r];
        out.polyline(
            vec![pt(-half, pitch_px), pt(-gap, pitch_px)],
            line_c,
            1.2,
            false,
        );
        out.polyline(
            vec![pt(gap, pitch_px), pt(half, pitch_px)],
            line_c,
            1.2,
            false,
        );
        for deg in [-15.0_f32, -10.0, 10.0, 15.0] {
            let dy = pitch_px - deg * 1.4;
            let span = if deg.abs() > 12.0 { 44.0 } else { 32.0 };
            let tick = if deg > 0.0 { 4.0 } else { -4.0 };
            let c = t.text_secondary.with_alpha(95);
            out.polyline(vec![pt(-span, dy), pt(-gap - 4.0, dy)], c, 1.0, false);
            out.polyline(vec![pt(-span, dy), pt(-span, dy + tick)], c, 1.0, false);
            out.polyline(vec![pt(gap + 4.0, dy), pt(span, dy)], c, 1.0, false);
            out.polyline(vec![pt(span, dy), pt(span, dy + tick)], c, 1.0, false);
        }
        rects.push(Rect::new(cx - half, cy - 52.0, half * 2.0, 104.0));
    }

    // 左侧 IAS/TAS 与 AoA 紧凑胶囊（缺失时优雅隐藏）。
    let has_aero = tel.ias.is_some() || tel.tas.is_some() || tel.aoa_deg.is_some();
    if has_aero {
        let card = Rect::new(
            screen.x + 16.0,
            screen.y + (screen.h - 68.0) * 0.5,
            118.0,
            68.0,
        );
        hud_chip(out, card, tel.stall_warn.then_some(t.func_danger.fg));
        if let (Some(ias), Some(tas)) = (tel.ias, tel.tas) {
            out.styled_text(
                card.x + 8.0,
                card.y + 6.0,
                format!("IAS {ias:.1}"),
                FONT_CAPTION,
                FontStyle::MonoNumeric,
                Some(card.w - 16.0),
                t.text_primary,
                Align::Left,
            );
            out.styled_text(
                card.x + 8.0,
                card.y + 22.0,
                format!("TAS {tas:.1}"),
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(card.w - 16.0),
                t.text_secondary,
                Align::Left,
            );
        }
        if let Some(aoa) = tel.aoa_deg {
            let fg = if tel.stall_warn || aoa.abs() > 16.0 {
                t.func_danger.fg
            } else {
                t.func_process.fg
            };
            out.styled_text(
                card.x + 8.0,
                card.y + 38.0,
                format!("{} {aoa:+.1}°", model.labels.aoa_label),
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(card.w - 16.0),
                fg,
                Align::Left,
            );
            draw_bar(
                out,
                Rect::new(card.x + 8.0, card.y + 54.0, card.w - 16.0, 6.0),
                (aoa.max(0.0) / 24.0).clamp(0.0, 1.0),
                fg,
                Some(0.75),
            );
        }
        rects.push(card);
    }

    // 右侧高度标尺与爬升率箭头。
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
            let arrow = if vs > 0.3 {
                "▲"
            } else if vs < -0.3 {
                "▼"
            } else {
                "▶"
            };
            let color = if vs > 0.3 {
                t.func_logistics.fg
            } else if vs < -0.3 {
                t.func_power.fg
            } else {
                t.text_secondary
            };
            out.styled_text(
                card.x + 8.0,
                card.y + 40.0,
                format!("{arrow} {vs:+.1}"),
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(card.w - 16.0),
                color,
                Align::Left,
            );
        }
        rects.push(card);
    }

    // 失速高对比呼吸告警或起飞引导条。
    if tel.stall_warn {
        let alpha = pulse_alpha(model, 250, 120);
        let fg = t.func_danger.fg.with_alpha(alpha);
        let banner = Rect::new(
            screen.x + (screen.w - 196.0) * 0.5,
            y_cursor - 24.0,
            196.0,
            24.0,
        );
        hud_chip(out, banner, Some(fg));
        out.styled_text(
            banner.x + banner.w * 0.5,
            banner.y + 5.0,
            &model.labels.stall_warn,
            FONT_CAPTION,
            FontStyle::Semibold,
            Some(banner.w - 12.0),
            fg,
            Align::Center,
        );
        rects.push(banner);
    } else if let Some(hint) = model.takeoff {
        let fg = if hint.pull_up {
            t.func_logistics.fg
        } else {
            t.func_power.fg
        };
        let text = if hint.pull_up {
            model.labels.pull_up.clone()
        } else {
            format!("{} {:.0}", model.labels.accelerate, hint.need_speed)
        };
        let bar = Rect::new(
            screen.x + (screen.w - 220.0) * 0.5,
            y_cursor - 24.0,
            220.0,
            24.0,
        );
        hud_chip(out, bar, Some(fg));
        out.styled_text(
            bar.x + bar.w * 0.5,
            bar.y + 5.0,
            &text,
            FONT_CAPTION,
            FontStyle::Semibold,
            Some(bar.w - 12.0),
            fg,
            Align::Center,
        );
        rects.push(bar);
    }

    rects
}
