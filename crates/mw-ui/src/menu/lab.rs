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
mod draw_lab;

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
}

#[cfg(test)]
mod tests;
