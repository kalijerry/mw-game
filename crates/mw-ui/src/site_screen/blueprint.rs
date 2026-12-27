//! 专题二：多方块与厂房分层蓝图视窗绘制与交互（`Blueprint`）。

use super::blueprint_layout::{button_rect, compute, MAT_ROW_H};
use super::chrome::{
    draw_action_button, draw_chip, draw_item_badge, draw_panel_shell, radius, tone_colors,
};
use super::model::{tr_key, BlueprintItem, BlueprintView};
use super::{SiteScreen, SiteView};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::input::UiEvent;
use crate::machine::Tone;
use crate::site_diagram;
use crate::tokens::{Radius, FONT_CAPTION, FONT_MICRO};
use crate::ui_audio::UiSound;
use crate::widgets::{draw_segmented, scrollbar, ButtonVariant};

const BAR_W: f32 = 7.0;

pub(super) fn scroll(s: &mut SiteScreen, total: usize, by: i64) {
    let visible = if let SiteView::Blueprint(v) = &s.view {
        compute(s, v).mat_rows
    } else {
        4
    };
    let max = total.saturating_sub(visible) as i64;
    s.bp_scroll = (s.bp_scroll as i64 + by).clamp(0, max) as usize;
}

/// 处理蓝图内部的页签切换、单层/全览切换与 L1..LN 步进器点击。
pub(super) fn handle_controls(
    s: &mut SiteScreen,
    v: BlueprintView,
    ev: &UiEvent,
) -> Option<UiSound> {
    let l = compute(s, &v);
    let (x, y) = s.pointer;
    if let Some(tab_r) = l.tab_bar {
        if let Some(snd) = s
            .bp_tab
            .handle_event(tab_r, 2, s.pointer, ev, s.breakpoint(), true)
        {
            return Some(snd);
        }
    }
    let show_diagram = !v.layers.is_empty() && (!l.compact || s.bp_tab.selected == 0);
    if !show_diagram {
        return None;
    }
    if let Some(snd) =
        s.bp_mode_seg
            .handle_event(l.mode_seg, 2, s.pointer, ev, s.breakpoint(), true)
    {
        s.bp_single = s.bp_mode_seg.selected == 0;
        return Some(snd);
    }
    if s.bp_single && v.layers.len() > 1 {
        if l.prev_layer.contains(x, y) {
            let next = s.bp_layer.saturating_sub(1);
            if next != s.bp_layer {
                s.bp_layer = next;
                return Some(UiSound::Click);
            }
            return None;
        }
        if l.next_layer.contains(x, y) {
            let next = (s.bp_layer + 1).min(v.layers.len() - 1);
            if next != s.bp_layer {
                s.bp_layer = next;
                return Some(UiSound::Click);
            }
            return None;
        }
    }
    None
}

pub(super) fn draw(s: &SiteScreen, v: &BlueprintView, out: &mut DrawList) {
    let t = out.look.tokens();
    let bp = s.breakpoint();
    let l = compute(s, v);
    let rad = radius(out, Radius::R2);
    let badge = if v.total_missing > 0 {
        format!("{} ×{}", tr_key("ui.site.bp.missing"), v.total_missing)
    } else {
        tr_key("ui.site.badge.blueprint")
    };
    draw_panel_shell(out, s.rect, &s.title, t.accent_primary.fg, Some(&badge));

    if let Some(tab_r) = l.tab_bar {
        let tabs = [
            tr_key("ui.site.bp.tab_layers"),
            tr_key("ui.site.bp.tab_items"),
        ];
        draw_segmented(
            out,
            tab_r,
            &[tabs[0].as_str(), tabs[1].as_str()],
            &s.bp_tab,
            true,
        );
    }

    let show_diagram = !v.layers.is_empty() && (!l.compact || s.bp_tab.selected == 0);
    let show_mats = v.layers.is_empty() || !l.compact || s.bp_tab.selected == 1;

    if show_diagram {
        out.fill_rounded(l.diagram_pane, rad, t.surface_console);
        out.frame_rounded(l.diagram_pane, rad, t.border_subtle, 1.0);
        let modes = [tr_key("ui.site.bp.single"), tr_key("ui.site.bp.overview")];
        draw_segmented(
            out,
            l.mode_seg,
            &[modes[0].as_str(), modes[1].as_str()],
            &s.bp_mode_seg,
            true,
        );
        let cur = s.bp_layer.min(v.layers.len().saturating_sub(1));
        if s.bp_single && !v.layers.is_empty() {
            if v.layers.len() > 1 {
                draw_action_button(
                    out,
                    l.prev_layer,
                    "<",
                    ButtonVariant::Secondary,
                    l.prev_layer.contains(s.pointer.0, s.pointer.1),
                    cur > 0,
                    false,
                    bp,
                );
                let lbl = format!("L{}/{}", cur + 1, v.layers.len());
                out.styled_text(
                    (l.prev_layer.right() + l.next_layer.x) * 0.5,
                    l.prev_layer.y + 4.0,
                    lbl,
                    FONT_MICRO,
                    FontStyle::MonoNumeric,
                    Some(50.0),
                    t.text_primary,
                    Align::Center,
                );
                draw_action_button(
                    out,
                    l.next_layer,
                    ">",
                    ButtonVariant::Secondary,
                    l.next_layer.contains(s.pointer.0, s.pointer.1),
                    cur + 1 < v.layers.len(),
                    false,
                    bp,
                );
            }
            site_diagram::draw_single_layer(out, &v.layers[cur], l.layer_canvas);
        } else {
            let cell = site_diagram::fit(&v.layers, l.layer_canvas.w, l.layer_canvas.h);
            out.with_clip(l.layer_canvas, |out| {
                site_diagram::draw(
                    out,
                    &v.layers,
                    (l.layer_canvas.x, l.layer_canvas.y),
                    l.layer_canvas.w,
                    cell,
                );
            });
        }
        site_diagram::draw_legend(out, l.legend, &v.legend);
    }

    if show_mats {
        out.fill_rounded(l.mat_pane, rad, t.surface_console);
        out.frame_rounded(l.mat_pane, rad, t.border_subtle, 1.0);
        out.styled_text(
            l.mat_pane.x + 8.0,
            l.mat_pane.y + 6.0,
            tr_key("ui.site.bp.materials"),
            FONT_CAPTION,
            FontStyle::Semibold,
            Some(l.mat_pane.w - 86.0),
            t.text_primary,
            Align::Left,
        );
        if v.wrong_count > 0 {
            let w_txt = format!("{} {}", tr_key("ui.site.bp.wrong"), v.wrong_count);
            let cr = Rect::new(l.mat_pane.right() - 72.0, l.mat_pane.y + 4.0, 64.0, 16.0);
            draw_chip(
                out,
                cr,
                &w_txt,
                t.func_power.fg,
                t.func_power.bg,
                t.func_power.border,
            );
        }
        // 说明行（状态、缺口、缺什么）排在前面，物料条目跟在后面，一起滚动。
        let total = v.notes.len() + v.items.len();
        let has_scroll = total > l.mat_rows;
        let first = s.bp_scroll.min(total.saturating_sub(l.mat_rows));
        let list_w = l.mat_pane.w - if has_scroll { BAR_W + 10.0 } else { 8.0 };
        for (line, i) in (first..total).take(l.mat_rows).enumerate() {
            let ry = l.mat_pane.y + 24.0 + line as f32 * MAT_ROW_H;
            let row_r = Rect::new(l.mat_pane.x + 4.0, ry, list_w, MAT_ROW_H - 2.0);
            match v.notes.get(i) {
                Some((note, tone)) => draw_note(out, row_r, note, *tone),
                None => draw_entry(out, row_r, &v.items[i - v.notes.len()]),
            }
        }
        if has_scroll {
            let track = Rect::new(
                l.mat_pane.right() - BAR_W - 3.0,
                l.mat_pane.y + 24.0,
                BAR_W,
                (l.mat_rows as f32 * MAT_ROW_H).max(16.0),
            );
            scrollbar(out, track, first, total, l.mat_rows, false);
        }
        if total == 0 {
            out.styled_text(
                l.mat_pane.x + l.mat_pane.w * 0.5,
                l.mat_pane.y + 42.0,
                tr_key("ui.site.bp.no_missing"),
                FONT_CAPTION,
                FontStyle::Regular,
                Some(l.mat_pane.w - 16.0),
                t.text_secondary,
                Align::Center,
            );
        }
    }

    for (idx, label) in s.buttons.iter().enumerate() {
        let br = button_rect(s, v, idx);
        let var = if v.primary_action_idx == Some(idx) {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Secondary
        };
        draw_action_button(
            out,
            br,
            label,
            var,
            br.contains(s.pointer.0, s.pointer.1),
            true,
            s.focus == Some(idx),
            bp,
        );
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

fn draw_note(out: &mut DrawList, row: Rect, note: &str, tone: Tone) {
    let (fg, _, _) = tone_colors(out, tone);
    out.styled_text(
        row.x + 4.0,
        row.y + 5.0,
        note,
        FONT_MICRO,
        FontStyle::Regular,
        Some(row.w - 8.0),
        fg,
        Align::Left,
    );
}

fn draw_entry(out: &mut DrawList, row: Rect, entry: &BlueprintItem) {
    let t = out.look.tokens();
    out.fill_rounded(row, radius(out, Radius::R1), t.surface_elevated);
    let icon = Rect::new(row.x + 3.0, row.y + 2.0, 18.0, 18.0);
    draw_item_badge(out, icon, entry.item, entry.color);
    out.styled_text(
        icon.right() + 6.0,
        row.y + 5.0,
        &entry.name,
        FONT_MICRO,
        FontStyle::Regular,
        Some((row.w - 72.0).max(24.0)),
        t.text_primary,
        Align::Left,
    );
    out.styled_text(
        row.right() - 6.0,
        row.y + 5.0,
        format!("×{}", entry.needed),
        FONT_MICRO,
        FontStyle::MonoNumeric,
        Some(42.0),
        t.func_danger.fg,
        Align::Right,
    );
}
