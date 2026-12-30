//! 专题一：能源与核电控制台绘制（`PowerStation`）。

use super::chrome::{
    draw_action_button, draw_danger_zone, draw_kv_card, draw_panel_shell, radius, tone_colors,
};
use super::model::{tr_key, PowerView};
use super::power_layout::{
    button_rect, cards_bounds, danger_indices, danger_rect, has_danger_zone, max_scroll,
    other_indices, unit_card_rect, visible_unit_range,
};
use super::{SiteScreen, GAP};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::machine::Tone;
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION, FONT_MICRO, FONT_TITLE};
use crate::widgets::{draw_arc_gauge, scrollbar, ArcGaugeSpec, ArcThreshold, ButtonVariant};

pub(super) fn draw(s: &SiteScreen, v: &PowerView, out: &mut DrawList) {
    let t = out.look.tokens();
    let bp = s.breakpoint();
    let compact = bp == Breakpoint::Compact;
    let badge = tr_key("ui.site.badge.power");
    draw_panel_shell(out, s.rect, &s.title, t.func_power.fg, Some(&badge));

    let inner_w = s.rect.w - 2.0 * PAD;
    let x0 = s.rect.x + PAD;
    let summary_h = if compact { 66.0 } else { 78.0 };
    let sum_r = Rect::new(x0, s.rect.y + 34.0, inner_w, summary_h);
    let rad = radius(out, Radius::R2);
    out.fill_rounded(sum_r, rad, t.surface_console);
    out.frame_rounded(sum_r, rad, t.border_subtle, 1.0);

    let gauge_side = (summary_h - 8.0).min(86.0);
    let gauge_r = Rect::new(sum_r.x + 8.0, sum_r.y + 4.0, gauge_side, gauge_side);
    let pct = format!("{}%", (v.load_ratio.clamp(0.0, 1.0) * 100.0).round() as u32);
    let thresholds = [
        ArcThreshold {
            up_to: 0.7,
            color: t.func_power.fg,
        },
        ArcThreshold {
            up_to: 0.9,
            color: t.accent_primary.fg,
        },
        ArcThreshold {
            up_to: 1.0,
            color: t.func_danger.fg,
        },
    ];
    draw_arc_gauge(
        out,
        gauge_r,
        &ArcGaugeSpec {
            value: v.load_ratio.clamp(0.0, 1.0) * 100.0,
            min: 0.0,
            max: 100.0,
            unit: "LOAD",
            value_text: &pct,
            thickness: 5.5,
            ticks: 5,
            thresholds: &thresholds,
            ..ArcGaugeSpec::default()
        },
    );

    let kx = gauge_r.right() + 10.0;
    let kw = (sum_r.right() - kx - 8.0).max(80.0);
    let kh = ((summary_h - 14.0) / 2.0).max(20.0);
    draw_kv_card(
        out,
        Rect::new(kx, sum_r.y + 5.0, kw, kh),
        &v.output_label,
        &v.output_value,
        Tone::Waiting,
    );
    let half = (kw - GAP) * 0.5;
    let run_txt = format!("{} / {}", v.running_units, v.total_units);
    draw_kv_card(
        out,
        Rect::new(kx, sum_r.y + 9.0 + kh, half, kh),
        &tr_key("ui.site.power.running"),
        &run_txt,
        if v.running_units > 0 {
            Tone::Running
        } else {
            Tone::Quiet
        },
    );
    draw_kv_card(
        out,
        Rect::new(kx + half + GAP, sum_r.y + 9.0 + kh, half, kh),
        &tr_key("ui.site.power.faults"),
        &v.fault_units.to_string(),
        if v.fault_units > 0 {
            Tone::Blocked
        } else {
            Tone::Quiet
        },
    );

    let (cards_top, cards_bottom, cols, vis_rows, _) = cards_bounds(s, v);
    let (start, end) = visible_unit_range(s, v);
    let mut bottom_y = cards_top;
    let clip_r = Rect::new(x0, cards_top, inner_w, (cards_bottom - cards_top).max(0.0));
    out.with_clip(clip_r, |out| {
        for (ui, unit) in v.units.iter().enumerate().take(end).skip(start) {
            let Some(cr) = unit_card_rect(s, v, ui) else {
                continue;
            };
            bottom_y = bottom_y.max(cr.bottom() + GAP);
            let (fg, bg, border) = tone_colors(out, unit.tone);
            let card_bg = if unit.tone == Tone::Quiet {
                t.surface_elevated
            } else {
                bg
            };
            out.fill_rounded(cr, rad, card_bg);
            out.frame_rounded(cr, rad, border, 1.0);
            out.fill_rounded(
                Rect::new(cr.x + 8.0, cr.y + 9.0, 7.0, 7.0),
                Radius::R4.corners(),
                fg,
            );
            let label_margin = if unit.status.is_empty() { 28.0 } else { 92.0 };
            out.styled_text(
                cr.x + 20.0,
                cr.y + 5.0,
                &unit.label,
                FONT_TITLE.min(12.5),
                FontStyle::Semibold,
                Some((cr.w - label_margin).max(40.0)),
                t.text_primary,
                Align::Left,
            );
            out.styled_text(
                cr.right() - 8.0,
                cr.y + 6.0,
                &unit.status,
                FONT_CAPTION,
                FontStyle::MonoNumeric,
                Some(66.0),
                fg,
                Align::Right,
            );
            if let Some(detail) = &unit.detail {
                let max_dw = if unit.action_idx.is_some() {
                    (cr.w - 104.0).max(40.0)
                } else {
                    (cr.w - 16.0).max(40.0)
                };
                out.styled_text(
                    cr.x + 8.0,
                    cr.bottom() - 18.0,
                    detail,
                    FONT_MICRO,
                    FontStyle::Regular,
                    Some(max_dw),
                    t.text_secondary,
                    Align::Left,
                );
            }
            if let Some(idx) = unit.action_idx {
                if let Some(lbl) = s.buttons.get(idx) {
                    let br = button_rect(s, v, idx);
                    let var = if unit.danger_action {
                        ButtonVariant::Danger
                    } else {
                        ButtonVariant::Secondary
                    };
                    draw_action_button(
                        out,
                        br,
                        lbl,
                        var,
                        br.contains(s.pointer.0, s.pointer.1),
                        true,
                        s.focus == Some(idx),
                        bp,
                    );
                }
            }
        }
    });
    if max_scroll(s, v) > 0 && vis_rows > 0 {
        let total_rows = v.units.len().div_ceil(cols.max(1));
        let first_row = s.sub_scroll.min(max_scroll(s, v));
        let track = Rect::new(
            s.rect.right() - PAD - 7.0,
            cards_top,
            7.0,
            (cards_bottom - cards_top).max(16.0),
        );
        scrollbar(out, track, first_row, total_rows, vis_rows, false);
    }

    for (i, (note, tone)) in v.notes.iter().take(3).enumerate() {
        let ny = bottom_y + i as f32 * 17.0;
        if ny + 16.0 > cards_bottom {
            break;
        }
        let (fg, _, _) = tone_colors(out, *tone);
        out.styled_text(
            x0 + 4.0,
            ny,
            note,
            FONT_MICRO,
            FontStyle::Regular,
            Some(inner_w - 8.0),
            fg,
            Align::Left,
        );
    }

    for idx in other_indices(s.buttons.len(), v) {
        let br = button_rect(s, v, idx);
        draw_action_button(
            out,
            br,
            &s.buttons[idx],
            ButtonVariant::Secondary,
            br.contains(s.pointer.0, s.pointer.1),
            true,
            s.focus == Some(idx),
            bp,
        );
    }

    if has_danger_zone(v) {
        let zone = danger_rect(s, v);
        draw_danger_zone(out, zone, &tr_key("ui.site.power.scram_zone"));
        for idx in danger_indices(v) {
            if let Some(lbl) = s.buttons.get(idx) {
                let br = button_rect(s, v, idx);
                draw_action_button(
                    out,
                    br,
                    lbl,
                    ButtonVariant::Danger,
                    br.contains(s.pointer.0, s.pointer.1),
                    true,
                    s.focus == Some(idx),
                    bp,
                );
            }
        }
    }

    let close_idx = s.buttons.len();
    let close_r = button_rect(s, v, close_idx);
    draw_action_button(
        out,
        close_r,
        &crate::i18n::tr("ui.label.close"),
        ButtonVariant::Ghost,
        close_r.contains(s.pointer.0, s.pointer.1),
        true,
        s.focus == Some(close_idx),
        bp,
    );
}
