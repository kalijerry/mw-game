//! 标题主菜单及其子页面的绘制入口（左侧半透明磨砂导览栏 + 定制徽标 + CTA 分层 + 语义 Toast）。

use super::hero::{draw_build_badge, draw_frosted_rail, draw_hero_emblem};
use super::{Title, ITEMS};
use crate::draw::{Align, DrawList, FontStyle, Rect, UiRole};
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION, FONT_MICRO};
use crate::widgets::{draw_button, draw_toasts, ButtonOptions, ButtonState, ButtonVariant};

impl Title {
    /// 绘制当前激活的标题页面或主菜单（零发声）。
    pub fn draw(&self, out: &mut DrawList) {
        self.text_sel.begin(out);
        out.look = self.settings().look();
        let reduced = self.settings().accessibility.reduces_motion();
        let bp = Breakpoint::from_size(self.size.0, self.size.1);

        if self.in_create {
            self.create.draw(out, reduced);
        } else if self.in_connect {
            self.connect
                .draw_with_privacy(out, reduced, self.settings().privacy_mode);
        } else if self.in_settings {
            self.menu.draw(out);
        } else if self.in_credits {
            self.credits.draw(out, reduced);
        } else if self.in_trials {
            self.trials.draw(out, reduced);
        } else if self.in_manage {
            self.manage.draw(out, reduced);
        } else if self.crash.is_open() {
            self.crash.draw_modal(out);
        } else {
            self.draw_main(out, bp, reduced);
        }

        // E4 语义 Toast 始终置顶（彻底取代旧版裸 `egui::Area` 红字）。
        let toast_anchor = Rect::new(
            (self.size.0 - 320.0).max(12.0),
            if self.has_crash_banner() && !self.in_any_subpage() {
                60.0
            } else {
                14.0
            },
            (self.size.0 - 24.0).clamp(120.0, 308.0),
            (self.size.1 - 28.0).max(40.0),
        );
        draw_toasts(out, toast_anchor, &self.toasts, reduced, bp);
        self.text_sel.end(out);
    }

    fn draw_main(&self, out: &mut DrawList, bp: Breakpoint, reduced: bool) {
        let compact = bp == Breakpoint::Compact;
        let rail = self.rail();
        draw_frosted_rail(out, self.size, rail);
        let _ = draw_hero_emblem(out, rail, compact);
        self.crash.draw_banner(out);

        let message = self.manage.list_message();
        let primary_idx = if self.has_save { 1 } else { 0 };
        let tokens = out.look.tokens();
        for (i, key) in ITEMS.iter().enumerate() {
            let r = self.row(i);
            let enabled = self.enabled(i);
            let hover = r.contains(self.pointer.0, self.pointer.1);
            let focused = self.focus == Some(i);
            let variant = if i == primary_idx && enabled {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            };
            let opts = ButtonOptions {
                variant,
                state: ButtonState {
                    hover,
                    focused,
                    enabled,
                    ..ButtonState::default()
                },
                reduced_motion: reduced,
                breakpoint: bp,
                ..ButtonOptions::default()
            };
            if i == 1 && self.has_save {
                // 主行动「继续游戏」按钮附带最近游玩世界摘要与健康状态点。
                draw_button(out, r, "", &opts);
                let title_text = crate::i18n::tr(key);
                let title_y = r.y + if compact { 4.0 } else { 6.0 };
                out.styled_text(
                    r.x + 14.0,
                    title_y,
                    &title_text,
                    crate::tokens::FONT_TITLE,
                    FontStyle::Semibold,
                    Some((r.w - 28.0).max(40.0)),
                    tokens.text_on_accent,
                    Align::Left,
                );
                if let Some(recent) = self.recent_world() {
                    let sub = crate::i18n::tr_args(
                        "ui.title.recent_world",
                        &[("name", &recent.display_name)],
                    );
                    let dot = Rect::new(r.x + 14.0, r.bottom() - 13.0, 6.0, 6.0);
                    out.fill_rounded(dot, Radius::R4.corners(), recent.health.color());
                    out.styled_text(
                        r.x + 24.0,
                        r.bottom() - 16.0,
                        &sub,
                        FONT_MICRO,
                        FontStyle::Regular,
                        Some((r.w - 36.0).max(40.0)),
                        tokens.text_on_accent.with_alpha(220),
                        Align::Left,
                    );
                    crate::draw::label_last_hint(out, UiRole::Button, || {
                        format!("{title_text}（{sub}）")
                    });
                } else {
                    crate::draw::label_last_hint(out, UiRole::Button, || title_text);
                }
            } else {
                let label = crate::i18n::tr(key);
                let text = if i == 1 {
                    message.as_deref().unwrap_or(&label)
                } else {
                    &label
                };
                draw_button(out, r, text, &opts);
            }
        }
        if !self.has_save && message.is_none() && !compact {
            let hint_y = self.row(ITEMS.len() - 1).bottom() + 10.0;
            if hint_y + FONT_CAPTION < self.credits_rect().y - 6.0 {
                out.styled_text(
                    rail.x + 28.0,
                    hint_y,
                    crate::i18n::tr("ui.title.no_world_hint"),
                    FONT_CAPTION,
                    FontStyle::Regular,
                    Some((rail.w - 56.0).max(60.0)),
                    tokens.text_secondary,
                    Align::Left,
                );
            }
        }
        self.draw_corner_buttons(out, bp, reduced);
        draw_build_badge(out, self.size, &self.build_info);
    }
}
