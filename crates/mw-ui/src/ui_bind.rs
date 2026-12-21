//! 按键页与手柄改键页：窗口层把等到的物理键交进来。

use crate::action::UiAction;
use crate::ui::{Screen, Ui};

impl Ui {
    /// 按键设置页正在等新键。窗口层此时应把物理键名交给 `bind_key`。
    pub fn listening_key(&self) -> bool {
        matches!(&self.screen, Screen::Menu(m) if m.listening())
    }

    /// 把物理键名绑给按键页里正在等待的动作，并同步设置。
    pub fn bind_key(&mut self, key: &str) -> Vec<UiAction> {
        let Screen::Menu(m) = &mut self.screen else {
            return vec![];
        };
        let actions = m.bind_key(key);
        self.settings = m.settings.clone();
        actions
    }

    /// 手柄改键页是否正在等待手柄按键。
    pub fn listening_pad(&self) -> bool {
        matches!(&self.screen, Screen::Menu(m) if m.listening_pad())
    }

    /// 把手柄按键绑给手柄改键页里正在等待的动作，并同步设置。
    pub fn bind_pad(&mut self, button: crate::keybinds::gamepad::PadButton) -> Vec<UiAction> {
        let Screen::Menu(m) = &mut self.screen else {
            return vec![];
        };
        let actions = m.bind_pad(button);
        self.settings = m.settings.clone();
        actions
    }
}
