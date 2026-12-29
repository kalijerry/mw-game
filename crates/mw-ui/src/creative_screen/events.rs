//! 创造物品栏的鼠标、键盘与手柄事件分发。

use mw_items::PlayerInv;

use super::{CreativeScreen, COLS, ROWS};
use crate::action::UiAction;
use crate::input::{Button, Key, UiEvent};
use crate::keybinds::gamepad::NavDir;
use crate::ui_audio::UiSound;
use crate::Data;

impl CreativeScreen {
    /// 处理创造物品栏的鼠标、键盘与手柄导航事件。
    pub fn event(&mut self, ev: &UiEvent, data: &Data, player: &mut PlayerInv) -> Vec<UiAction> {
        let reg = data.items;
        if let UiEvent::Move { x, y } = *ev {
            self.pointer = (x, y);
            self.grid_focus = None;
            if self.dragging {
                self.set_scroll(self.scroll_at(self.rect(), y));
            }
        }
        if let UiEvent::Release { .. } = ev {
            self.dragging = false;
        }
        if let UiEvent::Press {
            button: Button::Left,
            ..
        } = ev
        {
            let panel = self.panel_of(data, player);
            let (x, y) = self.pointer;
            if let Some(i) = self.tab_rects(panel).iter().position(|r| r.contains(x, y)) {
                return self.switch(i, data, player);
            }
        }
        if self.tab == self.bag() {
            if matches!(ev, UiEvent::Key(Key::PrevPage | Key::NextPage)) {
                let len = self.tabs.len();
                let next = if matches!(ev, UiEvent::Key(Key::PrevPage)) {
                    (self.tab + len - 1) % len
                } else {
                    (self.tab + 1) % len
                };
                return self.switch(next, data, player);
            }
            let actions = self.inner.event(ev, data, player);
            self.sounds.extend(self.inner.take_sounds());
            return actions;
        }
        let panel = self.rect();
        let rows = self.results.len().div_ceil(COLS).saturating_sub(ROWS);
        match *ev {
            UiEvent::Key(Key::Escape) if self.focused && !self.query.is_empty() => {
                self.query.clear();
                self.requery(reg);
                self.sounds.push(UiSound::Click);
            }
            UiEvent::Key(Key::Escape) if self.focused => {
                self.focused = false;
                self.sounds.push(UiSound::Back);
            }
            UiEvent::Key(Key::Escape | Key::Inventory) => {
                if player.cursor.0.take().is_some() {
                    crate::slot_ops::record_palette(
                        &mut self.ops,
                        0,
                        crate::slot_ops::PALETTE_TRASH,
                    );
                }
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Key(Key::PrevPage) if !self.focused => {
                let len = self.tabs.len();
                return self.switch((self.tab + len - 1) % len, data, player);
            }
            UiEvent::Key(Key::NextPage) if !self.focused => {
                return self.switch((self.tab + 1) % self.tabs.len(), data, player);
            }
            UiEvent::Key(Key::Left) if !self.focused => self.step_grid_focus(NavDir::Left),
            UiEvent::Key(Key::Right) if !self.focused => self.step_grid_focus(NavDir::Right),
            UiEvent::Key(Key::Up) if !self.focused => self.step_grid_focus(NavDir::Up),
            UiEvent::Key(Key::Down) if !self.focused => self.step_grid_focus(NavDir::Down),
            UiEvent::Key(Key::Enter) if !self.focused => {
                if let Some(gf) = self.grid_focus {
                    if let Some(&item) = self.results.get(gf.index) {
                        self.give_focused_item(item, reg, player);
                        self.sounds.push(UiSound::Click);
                    }
                }
            }
            UiEvent::Char(c) if self.focused && !c.is_control() => {
                self.query.push(c);
                self.requery(reg);
            }
            UiEvent::Key(Key::Backspace) if self.focused => {
                self.query.pop();
                self.requery(reg);
            }
            UiEvent::Scroll(d) => {
                self.set_scroll((self.scroll as i32 + d).clamp(0, rows as i32) as usize);
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } if self.bar(panel).contains(self.pointer.0, self.pointer.1) => {
                self.dragging = true;
                self.set_scroll(self.scroll_at(panel, self.pointer.1));
            }
            UiEvent::Press { button, shift } => {
                let (was_focus, ops_before) = (self.focused, self.ops.len());
                self.press(button, shift, panel, reg, player);
                if self.ops.len() > ops_before || (self.focused && !was_focus) {
                    self.sounds.push(UiSound::Click);
                }
            }
            _ => {}
        }
        vec![]
    }
}
