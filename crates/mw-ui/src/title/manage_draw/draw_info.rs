//! 从 `manage_draw` 拆出：`draw_info`、`draw_footer`。

use super::*;

impl WorldManager {
    pub(super) fn draw_info(&self, out: &mut DrawList, p: Rect, reduced: bool) {
        let Some(w) = self.current() else { return };
        let tokens = out.look.tokens();
        let bp = self.breakpoint();
        let seed_str = w.seed.map_or_else(|| "-".to_owned(), |s| s.to_string());
        let none = crate::i18n::tr("ui.manage.none");
        let backup_str = self.current_backup().unwrap_or(&none);
        let info = crate::i18n::tr_args(
            "ui.manage.info",
            &[
                ("slug", &w.slug),
                ("seed", &seed_str),
                ("backup", backup_str),
            ],
        );
        let info = if w.light {
            format!("{}  {info}", crate::i18n::tr("ui.manage.light"))
        } else {
            info
        };
        let (prev_b, next_b) = self.backup_nav_rects();
        let max_w = (prev_b.x - p.x - PAD - 8.0).max(40.0);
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
