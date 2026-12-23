//! 站点页的事件处理：键盘焦点、滚轮翻页、滚动条拖拽、蓝图控件与按钮命中。

use super::{blueprint, general, SiteLayout, SiteScreen, SiteView};
use crate::action::UiAction;
use crate::input::{Button, Key, UiEvent};
use crate::ui_audio::UiSound;

impl SiteScreen {
    fn move_focus(&mut self, delta: isize) {
        let count = self.buttons.len() + 1;
        let next = match self.focus {
            None if delta >= 0 => 0,
            None => count - 1,
            Some(i) => (i as isize + delta).rem_euclid(count as isize) as usize,
        };
        self.focus = Some(next);
    }

    fn scroll(&mut self, by: i64) {
        match &self.view {
            SiteView::Blueprint(v) => blueprint::scroll(self, v.items.len(), by),
            SiteView::General(_) => {
                let max = self.rows.len().saturating_sub(self.shown) as i64;
                self.first = (self.first as i64 + by).clamp(0, max) as usize;
            }
            _ => {
                let next = (self.sub_scroll as i64 + by).max(0) as usize;
                self.sub_scroll = next;
            }
        }
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Key(Key::Enter) => {
                return match self.focus {
                    Some(i) if i < self.buttons.len() => {
                        self.sounds.push(UiSound::Click);
                        vec![UiAction::SitePress(i)]
                    }
                    _ => {
                        self.sounds.push(UiSound::Back);
                        vec![UiAction::Closed]
                    }
                };
            }
            UiEvent::Key(Key::Tab | Key::Right) => self.move_focus(1),
            UiEvent::Key(Key::Left) => self.move_focus(-1),
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                if self.dragging_scroll {
                    general::jump_scroll(self, y);
                }
            }
            UiEvent::Release {
                button: Button::Left,
            } => self.dragging_scroll = false,
            UiEvent::Scroll(d) => self.scroll(i64::from(d)),
            UiEvent::Key(Key::Up) => self.scroll(-1),
            UiEvent::Key(Key::Down) => self.scroll(1),
            UiEvent::Key(Key::PrevPage) => self.scroll(-(self.shown.max(4) as i64)),
            UiEvent::Key(Key::NextPage) => self.scroll(self.shown.max(4) as i64),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                if let SiteView::Blueprint(bp) = &self.view {
                    let bp = bp.clone();
                    if let Some(sound) = blueprint::handle_controls(self, bp, ev) {
                        self.sounds.push(sound);
                        return vec![];
                    }
                }
                let (x, y) = self.pointer;
                if self.layout_kind() == SiteLayout::General
                    && self.shown < self.rows.len()
                    && self.scrollbar_track().contains(x, y)
                {
                    self.dragging_scroll = true;
                    general::jump_scroll(self, y);
                    return vec![];
                }
                let hit = (0..=self.buttons.len()).find(|&i| self.button_rect(i).contains(x, y));
                match hit {
                    Some(i) if i == self.buttons.len() => {
                        self.sounds.push(UiSound::Back);
                        return vec![UiAction::Closed];
                    }
                    Some(i) => {
                        self.focus = Some(i);
                        self.sounds.push(UiSound::Click);
                        return vec![UiAction::SitePress(i)];
                    }
                    None => {}
                }
            }
            _ => {}
        }
        vec![]
    }
}
