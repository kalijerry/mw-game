//! 从 `manage_draw` 拆出：`draw_info`、`draw_footer`。

use super::*;
use crate::title::WorldEntry;

impl WorldManager {
    pub(super) fn draw_info(&self, out: &mut DrawList, p: Rect, reduced: bool) {
        let Some(w) = self.current() else { return };
        let bp = self.breakpoint();
        let none = crate::i18n::tr("ui.manage.none");
        let backup = self.current_backup().unwrap_or(&none);
        let (prev_b, next_b) = self.backup_nav_rects();
        if self.uses_columns() {
            self.draw_column_info(out, w, backup);
        } else {
            self.draw_stacked_info(out, w, backup, p, prev_b);
        }
        let has_prev = !w.backups.is_empty() && self.backup_idx > 0;
        let has_next = self.backup_idx + 1 < w.backups.len();
        for (rect, key, en, foc) in [
            (prev_b, "ui.manage.prev", has_prev, ManageFocus::BackupPrev),
            (next_b, "ui.manage.next", has_next, ManageFocus::BackupNext),
        ] {
            let opts = ButtonOptions {
                variant: ButtonVariant::Secondary,
                state: ButtonState {
                    hover: !self.is_editing() && rect.contains(self.pointer.0, self.pointer.1),
                    focused: !self.is_editing() && self.focus == foc,
                    enabled: en,
                    ..ButtonState::default()
                },
                reduced_motion: reduced,
                breakpoint: bp,
                ..ButtonOptions::default()
            };
            draw_button(out, rect, &crate::i18n::tr(key), &opts);
        }
    }

    fn draw_stacked_info(
        &self,
        out: &mut DrawList,
        w: &WorldEntry,
        backup: &str,
        p: Rect,
        prev: Rect,
    ) {
        let tokens = out.look.tokens();
        let seed_str = w.seed.map_or_else(|| "-".to_owned(), |s| s.to_string());
        let info = crate::i18n::tr_args(
            "ui.manage.info",
            &[
                ("slug", &w.slug),
                ("seed", &seed_str),
                ("backup", backup),
            ],
        );
        let info = if w.light {
            format!("{}  {info}", crate::i18n::tr("ui.manage.light"))
        } else {
            info
        };
        let max_w = (prev.x - p.x - PAD - 8.0).max(40.0);
        out.styled_text(
            p.x + PAD,
            self.info_y() + 5.0,
            info,
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some(max_w),
            tokens.text_secondary,
            Align::Left,
        );
    }

    fn draw_column_info(&self, out: &mut DrawList, w: &WorldEntry, backup: &str) {
        let tokens = out.look.tokens();
        let detail = self.detail_rect().inset(PAD);
        let mut health = w.health.label();
        if w.light {
            health.push_str("  ·  ");
            health.push_str(&crate::i18n::tr("ui.manage.light"));
        }
        for (dy, text, font, style, color) in [
            (
                0.0,
                w.display_name.as_str(),
                FONT_H2,
                FontStyle::Semibold,
                tokens.text_primary,
            ),
            (
                22.0,
                health.as_str(),
                FONT_CAPTION,
                FontStyle::Regular,
                w.health.color(),
            ),
            (
                42.0,
                w.slug.as_str(),
                FONT_CAPTION,
                FontStyle::MonoNumeric,
                tokens.text_secondary,
            ),
        ] {
            out.styled_text(
                detail.x,
                detail.y + dy,
                text,
                font,
                style,
                Some(detail.w),
                color,
                Align::Left,
            );
        }

        let label = crate::i18n::tr("ui.manage.action.backup");
        out.styled_text(
            detail.x,
            self.info_y() - 20.0,
            format!("{label}  ·  {backup}"),
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some(detail.w),
            tokens.text_secondary,
            Align::Left,
        );
    }

    pub(super) fn draw_footer(&self, out: &mut DrawList, p: Rect, reduced: bool) {
        let tokens = out.look.tokens();
        let bp = self.breakpoint();
        let (back, ..) = self.footer_rects();
        let folder = self.folder_rect();
        if let Some(msg) = &self.status {
            out.styled_text(
                p.x + PAD,
                back.y + 8.0,
                msg,
                FONT_CAPTION,
                FontStyle::Regular,
                Some((folder.x - p.x - PAD - 8.0).max(20.0)),
                tokens.accent_primary.fg,
                Align::Left,
            );
        }
        for (rect, key, foc) in [
            (folder, "ui.manage.open_folder", ManageFocus::Folder),
            (back, "ui.manage.back", ManageFocus::Back),
        ] {
            let opts = ButtonOptions {
                variant: ButtonVariant::Secondary,
                state: ButtonState {
                    hover: !self.is_editing() && rect.contains(self.pointer.0, self.pointer.1),
                    focused: !self.is_editing() && self.focus == foc,
                    ..ButtonState::default()
                },
                reduced_motion: reduced,
                breakpoint: bp,
                ..ButtonOptions::default()
            };
            draw_button(out, rect, &crate::i18n::tr(key), &opts);
        }
    }
}
