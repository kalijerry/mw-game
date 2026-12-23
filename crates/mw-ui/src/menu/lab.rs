//! 暂停菜单里的实验功能页：标准 Toggle 开关行 + 醒目异常原因标签。
//!
//! 这里只管显示和点按：开关是否生效、为什么用不了，都由装配入口决定。

use super::{Menu, Page};
use crate::action::UiAction;
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::input::{is_left_press, Key, UiEvent};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Radius, FONT_BODY, FONT_CAPTION, FONT_H2, FONT_MICRO};
use crate::widgets::{
    draw_button, draw_focus_ring, draw_toggle, ButtonOptions, ButtonState, ButtonVariant,
    ToggleState, TOGGLE_HEIGHT, TOGGLE_WIDTH,
};

/// 实验页上的一项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabRow {
    pub title: String,
    pub summary: String,
    /// 玩家是否打开了它。
    pub on: bool,
    /// 打开了却没生效的原因。
    pub problem: Option<String>,
}

impl Menu {
    /// 各项之后是“跑性能测试”和“返回”。
    fn lab_rows(&self) -> usize {
        self.lab.len() + 2
    }

    fn lab_press(&mut self, row: Option<usize>) -> Vec<UiAction> {
        let Some(row) = row else {
            return vec![];
        };
        if row == self.lab.len() {
            self.sounds.push(crate::ui_audio::UiSound::Click);
            return vec![UiAction::LabBench];
        }
        match self.lab.get_mut(row) {
            Some(item) => {
                item.on = !item.on;
                item.problem = None;
                self.sounds.push(crate::ui_audio::UiSound::Toggle(item.on));
                vec![UiAction::ToggleLab(row, item.on)]
            }
            None => {
                self.sounds.push(crate::ui_audio::UiSound::Back);
                self.open_page(Page::Main);
                vec![]
            }
        }
    }

    pub(super) fn lab_event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        let len = self.lab_rows();
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                self.main_focus = None;
                vec![]
            }
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(crate::ui_audio::UiSound::Back);
                self.open_page(Page::Main);
                vec![]
            }
            UiEvent::Key(Key::Up) => {
                self.main_focus = Some(self.main_focus.map_or(0, |i| (i + len - 1) % len));
                vec![]
            }
            UiEvent::Key(Key::Down) => {
                self.main_focus = Some(self.main_focus.map_or(0, |i| (i + 1) % len));
                vec![]
            }
            UiEvent::Key(Key::Enter) => self.lab_press(self.main_focus),
            _ if is_left_press(ev) => self.lab_press(self.hit_row(len)),
            _ => vec![],
        }
    }

    pub(super) fn draw_lab(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let reduced = self.settings.accessibility.reduces_motion();
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        let panel_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };
        let card_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };

        let rows = self.lab_rows();
        let column = self.column(rows);
        out.skin("panel", column, |out| {
            out.fill_rounded(column, panel_r, tokens.surface_base.with_alpha(238));
            if !classic {
                out.highlight_edge(column, panel_r, tokens.border_highlight);
            }
            out.frame_rounded(column, panel_r, tokens.border_default, 1.5);
        });
        out.styled_text(
            column.x + PAD,
            column.y + 8.0,
            crate::i18n::tr("ui.lab.title"),
            FONT_H2,
            FontStyle::Semibold,
            Some((column.w - 2.0 * PAD).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );

        let (px, py) = self.pointer;
        let mut shown = None;
        for i in 0..rows {
            let r = self.row(rows, i);
            let hover = r.contains(px, py);
            let focused = self.main_focus == Some(i);
            let bench = i == self.lab.len();
            if let Some(item) = self.lab.get(i) {
                out.fill_rounded(
                    r,
                    card_r,
                    if hover || focused {
                        tokens.surface_elevated
                    } else {
                        tokens.surface_recessed.with_alpha(165)
                    },
                );
                out.frame_rounded(
                    r,
                    card_r,
                    if item.problem.is_some() {
                        tokens.func_danger.border
                    } else {
                        tokens.border_subtle
                    },
                    1.0,
                );
                out.styled_text(
                    r.x + 8.0,
                    r.y + (r.h - FONT_BODY) * 0.5,
                    &item.title,
                    FONT_BODY,
                    FontStyle::Semibold,
                    Some((r.w - 70.0).max(40.0)),
                    tokens.text_primary,
                    Align::Left,
                );
                if item.problem.is_some() {
                    out.icon(
                        Rect::new(
                            r.right() - TOGGLE_WIDTH - 24.0,
                            r.y + (r.h - 12.0) * 0.5,
                            12.0,
                            12.0,
                        ),
                        IconKind::Warn,
                        tokens.func_danger.fg,
                    );
                }
                let tog_r = Rect::new(
                    r.right() - TOGGLE_WIDTH - 6.0,
                    r.y + (r.h - TOGGLE_HEIGHT) * 0.5,
                    TOGGLE_WIDTH,
                    TOGGLE_HEIGHT,
                );
                let mut st = ToggleState::new(item.on);
                st.hover = hover;
                st.focused = focused;
                draw_toggle(out, tog_r, &st, reduced);
                if focused {
                    draw_focus_ring(out, r);
                }
                if hover || focused {
                    shown = Some((
                        item.problem.clone().unwrap_or_else(|| item.summary.clone()),
                        item.problem.is_some(),
                    ));
                }
            } else {
                let label = crate::i18n::tr(if bench { "ui.lab.bench" } else { "ui.lab.back" });
                let opts = ButtonOptions {
                    variant: if bench {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    },
                    state: ButtonState {
                        hover,
                        focused,
                        ..ButtonState::default()
                    },
                    reduced_motion: reduced,
                    breakpoint: bp,
                    ..ButtonOptions::default()
                };
                draw_button(out, r, &label, &opts);
                if (hover || focused) && bench {
                    shown = Some((crate::i18n::tr("ui.lab.bench_note"), false));
                }
            }
        }
        let (text, is_err) = shown.unwrap_or_else(|| (crate::i18n::tr("ui.lab.note"), false));
        let note_r = Rect::new(
            column.x,
            (column.bottom() + 8.0).min(self.size.1 - 24.0),
            column.w,
            22.0,
        );
        if is_err {
            out.fill_rounded(note_r, card_r, tokens.func_danger.bg);
            out.frame_rounded(note_r, card_r, tokens.func_danger.border, 1.0);
        }
        out.styled_text(
            note_r.x + note_r.w * 0.5,
            note_r.y + (note_r.h - FONT_CAPTION.min(FONT_MICRO + 2.0)) * 0.5,
            text,
            FONT_CAPTION,
            if is_err {
                FontStyle::Semibold
            } else {
                FontStyle::Regular
            },
            Some((note_r.w - 12.0).max(40.0)),
            if is_err {
                tokens.func_danger.fg
            } else {
                tokens.text_secondary
            },
            Align::Center,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    fn menu() -> Menu {
        let mut menu = Menu::new((800., 600.), Settings::default());
        menu.lab = vec![LabRow {
            title: "实验甲".into(),
            summary: String::new(),
            on: false,
            problem: None,
        }];
        menu
    }

    #[test]
    fn entry_appears_only_with_experiments_and_toggles() {
        let plain = Menu::new((800., 600.), Settings::default());
        assert!(!plain.main_items().contains(&"ui.menu.lab"));
        let mut menu = menu();
        let at = menu
            .main_items()
            .iter()
            .position(|k| *k == "ui.menu.lab")
            .unwrap();
        assert!(menu.main_action(Some(at)).is_empty());
        assert_eq!(menu.page, Page::Lab);
        menu.event(&UiEvent::Key(Key::Down));
        let actions = menu.event(&UiEvent::Key(Key::Enter));
        assert_eq!(actions, vec![UiAction::ToggleLab(0, true)]);
        assert!(menu.lab[0].on);
        menu.event(&UiEvent::Key(Key::Down));
        let actions = menu.event(&UiEvent::Key(Key::Enter));
        assert_eq!(actions, vec![UiAction::LabBench]);
        menu.event(&UiEvent::Key(Key::Escape));
        assert_eq!(menu.page, Page::Main);
    }
}
