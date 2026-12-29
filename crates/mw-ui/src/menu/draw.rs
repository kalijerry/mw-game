//! 暂停菜单与各子页的「暮锻曜仪」绘制：居中磨砂卡片、主次按钮分层与图形键帽提示。

use super::{Menu, Page, GAP, ROW, WIDTH};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::keybinds::gamepad::PadButton;
use crate::measure::FallbackMeasure;
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Elevation, Radius, FONT_H2, TOUCH_TARGET_MIN};
use crate::widgets::{draw_button, draw_input_prompt, ButtonOptions, ButtonState, ButtonVariant};

/// 窄屏/手机视口（< 520pt）隐藏底部功能键提示（#2037）。
const HINT_MIN_WIDTH: f32 = 520.0;
/// 触屏模式下极小视口的按钮最小高度兜底（界面单位）。
const MIN_TOUCH_ROW: f32 = 16.0;

impl Menu {
    /// 切换触屏模式（隐藏纯键盘提示，并将主菜单按钮放大到触控易点尺寸）。
    pub fn set_touch(&mut self, touch: bool) {
        self.touch = touch;
    }

    /// 设置当前界面缩放，供触屏模式把按钮高度折算到至少 [`TOUCH_TARGET_MIN`] 个屏幕点。
    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale.max(0.5);
    }

    /// 当前行数下的按钮高度；桌面键鼠模式保持 [`ROW`] 不变。
    pub(super) fn row_height(&self, rows: usize) -> f32 {
        if !self.touch {
            return ROW;
        }
        let target = (TOUCH_TARGET_MIN / self.scale.max(0.5)).max(TOUCH_TARGET_MIN);
        let avail = (self.size.1 - 8.0 - 44.0).max(0.0);
        let max_fit = avail / rows.max(1) as f32 - GAP;
        target.min(max_fit).max(ROW.min(max_fit.max(MIN_TOUCH_ROW)))
    }

    pub(super) fn column(&self, rows: usize) -> Rect {
        let rh = self.row_height(rows);
        let w = WIDTH.min((self.size.0 - 16.0).max(180.0));
        let h = rows as f32 * (rh + GAP) + 44.0;
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    pub(super) fn row(&self, rows: usize, i: usize) -> Rect {
        let rh = self.row_height(rows);
        let c = self.column(rows);
        Rect::new(
            c.x + PAD,
            c.y + 34.0 + i as f32 * (rh + GAP),
            c.w - 2.0 * PAD,
            rh,
        )
    }

    /// 设置页最后一行是“返回”。
    pub(super) fn hit_row(&self, rows: usize) -> Option<usize> {
        (0..rows).find(|&i| self.row(rows, i).contains(self.pointer.0, self.pointer.1))
    }

    /// 绘制当前暂停菜单或设置/按键/实验子页（零发声）。
    pub fn draw(&self, out: &mut DrawList) {
        out.look = self.settings.look();
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let reduced = self.settings.accessibility.reduces_motion();
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        let (px, py) = self.pointer;
        match self.page {
            Page::Main => {
                let items = self.main_items();
                let c = self.column(items.len());
                let rad = if classic {
                    Radius::R0.corners()
                } else {
                    Radius::R3.corners()
                };
                if !classic {
                    if let Some(sh) = Elevation::E3.shadow(rad) {
                        out.shadow(c, sh);
                    }
                }
                out.skin("panel_menu", c, |out| {
                    out.fill_rounded(c, rad, tokens.surface_base.with_alpha(238));
                    if !classic {
                        out.highlight_edge(c, rad, tokens.border_highlight);
                    }
                    out.frame_rounded(c, rad, tokens.border_default, 1.5);
                });
                out.styled_text(
                    c.x + PAD,
                    c.y + 8.0,
                    crate::i18n::tr("ui.menu.title"),
                    FONT_H2,
                    FontStyle::Semibold,
                    Some((c.w - 2.0 * PAD).max(60.0)),
                    tokens.text_primary,
                    Align::Left,
                );
                for (i, key) in items.iter().enumerate() {
                    let r = self.row(items.len(), i);
                    let variant = match *key {
                        "ui.menu.resume" => ButtonVariant::Primary,
                        "ui.menu.quit_to_title" | "ui.menu.exit" => ButtonVariant::Ghost,
                        _ => ButtonVariant::Secondary,
                    };
                    if *key == "ui.menu.quit_to_title" {
                        out.fill(
                            Rect::new(r.x + 8.0, r.y - 4.0, (r.w - 16.0).max(20.0), 1.0),
                            tokens.border_subtle,
                        );
                    }
                    let opts = ButtonOptions {
                        variant,
                        state: ButtonState {
                            hover: r.contains(px, py),
                            focused: self.main_focus == Some(i),
                            ..ButtonState::default()
                        },
                        reduced_motion: reduced,
                        breakpoint: bp,
                        ..ButtonOptions::default()
                    };
                    draw_button(out, r, &crate::i18n::tr(key), &opts);
                }
                let hint_y = c.bottom() + 10.0;
                if !self.touch
                    && self.size.0 >= HINT_MIN_WIDTH
                    && hint_y + 22.0 <= self.size.1 - 4.0
                {
                    let measure = FallbackMeasure;
                    let prompts = [
                        ("Esc", PadButton::East, crate::i18n::tr("ui.menu.resume")),
                        ("E", PadButton::North, crate::i18n::tr("ui.menu.settings")),
                    ];
                    let total_w = 210.0;
                    let mut x = (self.size.0 - total_w) * 0.5;
                    for (k, pb, desc) in prompts {
                        let used = draw_input_prompt(
                            out,
                            x,
                            hint_y,
                            self.prompt_mode,
                            k,
                            pb,
                            &desc,
                            &measure,
                        );
                        x = used.right() + 16.0;
                    }
                    let fn_y = hint_y + 24.0;
                    if fn_y + 14.0 <= self.size.1 - 4.0
                        && self.prompt_mode
                            == crate::keybinds::pad_adapter::InputPromptMode::KeyboardMouse
                    {
                        out.styled_text(
                            c.x + c.w * 0.5,
                            fn_y,
                            crate::keybinds::function_hint(&self.settings.keys),
                            crate::tokens::FONT_CAPTION,
                            FontStyle::MonoNumeric,
                            Some((self.size.0 - 24.0).max(120.0)),
                            tokens.text_secondary,
                            Align::Center,
                        );
                    }
                }
            }
            Page::Settings => self
                .settings_page
                .draw(self.size, self.pointer, &self.settings, out),
            Page::Keys => self.keys.draw(self.size, self.pointer, &self.settings, out),
            Page::PadBinds => self
                .pad_binds
                .draw(self.size, self.pointer, &self.settings, out),
            Page::SoundMute => self.sound_mute.draw(
                self.size,
                self.pointer,
                &self.sound_mute_state,
                &self.settings,
                out,
            ),
            Page::Lab => self.draw_lab(out),
            Page::Lan => self.draw_lan(out),
        }
    }
}
