//! 联机登录页的键盘、文本输入与鼠标点击处理。

use super::connect::{
    ConnectPage, FOCUS_ADVANCED, FOCUS_BACK, FOCUS_LAN, FOCUS_MODE, FOCUS_REGISTER, FOCUS_RELAY,
    LIMITS, MODES,
};
use crate::input::{Button, Key, UiEvent};
use crate::title::action::TitleAction;
use crate::ui_audio::UiSound;
use crate::widgets::segment_rects;

impl ConnectPage {
    fn active_buf_mut(&mut self) -> Option<(&mut String, usize)> {
        if self.focus < self.fields.len() {
            Some((&mut self.fields[self.focus], LIMITS[self.focus]))
        } else if self.focus == FOCUS_RELAY && self.advanced {
            Some((&mut self.relay, LIMITS[FOCUS_RELAY]))
        } else {
            None
        }
    }

    fn push_char(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        if let Some((buf, limit)) = self.active_buf_mut() {
            if buf.chars().count() < limit {
                buf.push(c);
                self.error_key = None;
            }
        }
    }

    fn handle_left_click(&mut self) -> (Vec<TitleAction>, bool) {
        let (x, y) = self.pointer;
        let [login, register, back] = self.buttons();
        let [toggle, mode] = self.advanced_buttons();
        let row = (0..self.found.len()).find(|&i| self.lan_row(i).contains(x, y));
        if let Some(i) = row {
            self.sounds.push(UiSound::Click);
            return (self.pick_lan(i), false);
        }
        if self.privacy_rect().contains(x, y) {
            self.privacy_toggled = true;
            return (vec![], false);
        }
        if toggle.contains(x, y) {
            self.advanced = !self.advanced;
            self.sounds.push(UiSound::Toggle(self.advanced));
        } else if self.shows_mode() && mode.contains(x, y) {
            let rects = segment_rects(mode, MODES.len());
            let hit = rects
                .iter()
                .position(|r| x >= r.x && x < r.right())
                .map(|i| MODES[i]);
            self.chosen = Some(
                hit.filter(|&m| m != self.mode())
                    .unwrap_or_else(|| self.mode().next()),
            );
            self.error_key = None;
            self.sounds.push(UiSound::Click);
        } else if self.advanced && self.relay_rect().contains(x, y) {
            self.focus = FOCUS_RELAY;
            self.sounds.push(UiSound::Click);
        } else if let Some(i) = (0..5).find(|&i| self.field_rect(i).contains(x, y)) {
            self.focus = i;
            self.sounds.push(UiSound::Click);
        } else if login.contains(x, y) {
            return (self.submit(false), false);
        } else if register.contains(x, y) {
            return (self.submit(true), false);
        } else if back.contains(x, y) {
            self.sounds.push(UiSound::Back);
            return (vec![], true);
        }
        (vec![], false)
    }

    pub(in crate::title) fn event(&mut self, ev: &UiEvent) -> (Vec<TitleAction>, bool) {
        match *ev {
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return (vec![], true);
            }
            UiEvent::Key(Key::Tab) => self.step_focus(1),
            UiEvent::Key(Key::Up) => self.step_focus(-1),
            UiEvent::Key(Key::Down) => self.step_focus(1),
            UiEvent::Key(Key::Left | Key::Right) => {
                let delta: isize = if *ev == UiEvent::Key(Key::Left) {
                    -1
                } else {
                    1
                };
                if self.focus == FOCUS_MODE && self.shows_mode() {
                    let cur = MODES.iter().position(|&m| m == self.mode()).unwrap_or(0) as isize;
                    let next = (cur + delta).rem_euclid(MODES.len() as isize) as usize;
                    self.chosen = Some(MODES[next]);
                    self.sounds.push(UiSound::Tab);
                } else if self.focus >= FOCUS_ADVANCED {
                    self.step_focus(delta);
                }
            }
            UiEvent::Key(Key::Enter) => match self.focus {
                FOCUS_ADVANCED => {
                    self.advanced = !self.advanced;
                    self.sounds.push(UiSound::Toggle(self.advanced));
                }
                FOCUS_MODE => {
                    self.chosen = Some(self.mode().next());
                    self.error_key = None;
                    self.sounds.push(UiSound::Tab);
                }
                FOCUS_REGISTER => return (self.submit(true), false),
                FOCUS_BACK => {
                    self.sounds.push(UiSound::Back);
                    return (vec![], true);
                }
                i if i >= FOCUS_LAN => return (self.pick_lan(i - FOCUS_LAN), false),
                _ => return (self.submit(false), false),
            },
            UiEvent::Key(Key::Backspace) => {
                if let Some((buf, _)) = self.active_buf_mut() {
                    buf.pop();
                    self.error_key = None;
                }
            }
            UiEvent::Char(c) => self.push_char(c),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => return self.handle_left_click(),
            _ => {}
        }
        (vec![], false)
    }
}
