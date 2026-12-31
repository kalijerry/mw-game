//! 设置页底部说明栏。

use super::layout::Geometry;
use super::picture_ui;
use super::sections::describe_entry;
use super::*;
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_CAPTION, FONT_MICRO};

impl SettingsPage {
    pub(super) fn draw_description_bar(
        &self,
        out: &mut DrawList,
        g: &Geometry,
        entries: &[Entry],
        s: &Settings,
    ) {
        let tokens = out.look.tokens();
        let r = g.desc_rect;
        let rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        let active_idx = self.hovered.or_else(|| self.focus.map(|f| f.index));
        let active_entry = active_idx.and_then(|i| entries.get(i));
        let notice = self.notice(s);
        let (mut text, badge, mut warn) = match active_entry {
            Some(Entry::Cell(Cell::Pic(pic))) => self.describe_pic(*pic, s),
            Some(Entry::Cell(Cell::Field(Field::Shaders))) if !s.custom_items().is_empty() => {
                (picture_ui::reset_notice(s), None, false)
            }
            _ => describe_entry(self.tab, active_entry, s),
        };
        let is_audio_err = is_audio_tab(self.tab) && notice.is_some();
        if is_audio_err || active_entry.is_none() {
            if let Some(msg) = notice {
                text = msg;
                warn = true;
            }
        }
        let bg = if warn {
            tokens.func_power.bg
        } else {
            tokens.surface_recessed
        };
        let border = if warn {
            tokens.func_power.border
        } else {
            tokens.border_subtle
        };
        out.fill_rounded(r, rad, bg);
        out.frame_rounded(r, rad, border, 1.0);
        let icon = if warn { IconKind::Warn } else { IconKind::Info };
        let icon_c = if warn {
            tokens.func_power.fg
        } else {
            tokens.accent_primary.fg
        };
        out.icon(
            Rect::new(r.x + 8.0, r.y + (r.h - 14.0) * 0.5, 14.0, 14.0),
            icon,
            icon_c,
        );
        let badge_w = if let Some(b) = badge {
            let lbl = crate::i18n::tr(b.label_key());
            let bw = (crate::widgets::text_width_at(&lbl, FONT_MICRO) + 14.0).min(130.0);
            let br = Rect::new(r.right() - bw - 6.0, r.y + (r.h - 18.0) * 0.5, bw, 18.0);
            out.fill_rounded(br, Radius::R4.corners(), tokens.accent_primary.bg);
            out.frame_rounded(br, Radius::R4.corners(), tokens.accent_primary.border, 1.0);
            out.styled_text(
                br.x + br.w * 0.5,
                br.y + (br.h - FONT_MICRO) * 0.5,
                lbl,
                FONT_MICRO,
                FontStyle::Semibold,
                Some((br.w - 8.0).max(12.0)),
                tokens.accent_primary.fg,
                Align::Center,
            );
            bw + 12.0
        } else {
            0.0
        };
        let text_color = if is_audio_err {
            out.look.palette().map_or(crate::theme::WARN, |p| p.warn)
        } else if warn {
            tokens.text_primary
        } else {
            tokens.text_secondary
        };
        // 子页说明分两行：预期变化与性能、实际状态。
        let lines: Vec<&str> = text.split('\n').collect();
        let line_h = FONT_CAPTION + 3.0;
        let top = r.y + (r.h - line_h * lines.len() as f32) * 0.5 + 1.0;
        for (i, line) in lines.iter().enumerate() {
            out.styled_text(
                r.x + 28.0,
                top + i as f32 * line_h,
                *line,
                FONT_CAPTION,
                FontStyle::Regular,
                Some((r.w - 36.0 - badge_w).max(20.0)),
                text_color,
                Align::Left,
            );
        }
    }
}
