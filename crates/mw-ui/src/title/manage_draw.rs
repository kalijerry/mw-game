//! 世界管理面板的「暮锻曜仪」绘制：卡片列表行、分层操作按钮、完整焦点环与标准模态框。

use super::manage::WorldManager;
use super::manage_focus::ManageFocus;
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION, FONT_H2, FONT_MICRO};
use crate::widgets::{
    draw_button, draw_focus_ring, scrollbar, ButtonOptions, ButtonState, ButtonVariant,
};

impl WorldManager {
    pub(super) fn draw(&self, out: &mut DrawList, reduced: bool) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let bp = self.breakpoint();
        let panel_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };

        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        let p = self.panel_rect();
        out.skin("panel_menu", p, |out| {
            out.fill_rounded(p, panel_r, tokens.surface_base);
            if !classic {
                out.highlight_edge(p, panel_r, tokens.border_highlight);
            }
            out.frame_rounded(p, panel_r, tokens.border_default, 1.5);
        });
        out.styled_text(
            p.x + PAD,
            p.y + 10.0,
            crate::i18n::tr("ui.title.manage"),
            FONT_H2,
            FontStyle::Semibold,
            Some((p.w - 2.0 * PAD).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );

        if self.worlds.is_empty() {
            let list = self.list_rect();
            out.styled_text(
                list.x + list.w * 0.5,
                list.y + list.h * 0.45,
                crate::i18n::tr("ui.manage.empty"),
                FONT_BODY,
                FontStyle::Regular,
                Some(list.w),
                tokens.text_secondary,
                Align::Center,
            );
        } else {
            self.draw_rows(out);
            self.draw_info(out, p, reduced);
        }

        let has_world = self.current().is_some();
        let has_backup = self.current_backup().is_some();
        let labels = ["open", "rename", "copy", "backup", "restore", "delete"]
            .map(|k| crate::i18n::tr(&format!("ui.manage.action.{k}")));
        let enabled = [
            has_world, has_world, has_world, has_world, has_backup, has_world,
        ];
        for (i, ((r, label), en)) in self
            .action_rects()
            .into_iter()
            .zip(labels)
            .zip(enabled)
            .enumerate()
        {
            let variant = match i {
                0 => ButtonVariant::Primary,
                5 => ButtonVariant::Danger,
                _ => ButtonVariant::Secondary,
            };
            let opts = ButtonOptions {
                variant,
                state: ButtonState {
                    hover: !self.is_editing() && r.contains(self.pointer.0, self.pointer.1),
                    focused: !self.is_editing() && self.focus == ManageFocus::Action(i),
                    enabled: en,
                    ..ButtonState::default()
                },
                reduced_motion: reduced,
                breakpoint: bp,
                ..ButtonOptions::default()
            };
            draw_button(out, r, &label, &opts);
        }
        self.draw_footer(out, p, reduced);
        self.draw_prompt_overlay(out, reduced);
    }

    fn draw_rows(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let card_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        let vis = self.visible_rows();
        let end = (self.scroll + vis).min(self.worlds.len());
        let list = self.list_rect();
        out.with_clip(list, |out| {
            for (slot, idx) in (self.scroll..end).enumerate() {
                let w = &self.worlds[idx];
                let r = self.row_rect(slot);
                let sel = idx == self.selected;
                let hover = !self.is_editing() && r.contains(self.pointer.0, self.pointer.1);
                let bg = if sel {
                    tokens.surface_elevated
                } else if hover {
                    tokens.surface_elevated.with_alpha(180)
                } else {
                    tokens.surface_recessed.with_alpha(165)
                };
                out.fill_rounded(r, card_r, bg);
                out.frame_rounded(
                    r,
                    card_r,
                    if sel {
                        tokens.accent_primary.border
                    } else {
                        tokens.border_subtle
                    },
                    1.0,
                );
                if sel {
                    out.fill(Rect::new(r.x, r.y, 3.0, r.h), tokens.accent_primary.fg);
                }
                // 主行：健康语义点 + 世界名称 + 健康胶囊。
                let dot = Rect::new(r.x + 10.0, r.y + 8.0, 7.0, 7.0);
                out.fill_rounded(dot, Radius::R4.corners(), w.health.color());
                let badge = w.health.label();
                let badge_w = (crate::widgets::text_width_at(&badge, FONT_MICRO) + 12.0).min(110.0);
                out.styled_text(
                    r.x + 22.0,
                    r.y + 5.0,
                    &w.display_name,
                    FONT_BODY,
                    FontStyle::Semibold,
                    Some((r.w - badge_w - 34.0).max(40.0)),
                    tokens.text_primary,
                    Align::Left,
                );
                let pill = Rect::new(r.right() - badge_w - 6.0, r.y + 4.0, badge_w, 16.0);
                out.fill_rounded(pill, Radius::R4.corners(), w.health.color().with_alpha(36));
                out.frame_rounded(
                    pill,
                    Radius::R4.corners(),
                    w.health.color().with_alpha(130),
                    1.0,
                );
                out.styled_text(
                    pill.x + pill.w * 0.5,
                    pill.y + (pill.h - FONT_MICRO) * 0.5,
                    badge,
                    FONT_MICRO,
                    FontStyle::Semibold,
                    Some((pill.w - 6.0).max(16.0)),
                    w.health.color(),
                    Align::Center,
                );

                // 副行：等宽种子 + 备份数摘要。
                let seed_str = w.seed.map_or_else(|| "-".to_owned(), |s| s.to_string());
                let backups = crate::i18n::tr_args(
                    "ui.manage.backups",
                    &[("n", &w.backup_count.to_string())],
                );
                let sub = format!("{}  ·  #{seed_str}  ·  {backups}", w.slug);
                out.styled_text(
                    r.x + 22.0,
                    r.bottom() - 15.0,
                    sub,
                    FONT_MICRO,
                    FontStyle::MonoNumeric,
                    Some((r.w - 30.0).max(40.0)),
                    tokens.text_secondary,
                    Align::Left,
                );
                if sel && !self.is_editing() && self.focus == ManageFocus::List {
                    draw_focus_ring(out, r);
                }
            }
        });
        if self.worlds.len() > vis {
            scrollbar(
                out,
                self.scroll_track(),
                self.scroll,
                self.worlds.len(),
                vis,
                false,
            );
        }
    }

    fn draw_info(&self, out: &mut DrawList, p: Rect, reduced: bool) {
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

    fn draw_footer(&self, out: &mut DrawList, p: Rect, reduced: bool) {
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
