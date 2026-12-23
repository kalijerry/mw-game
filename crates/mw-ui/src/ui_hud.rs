//! HUD 态下的按键与滚轮事件分发（从 `ui.rs` 原样拆出以保持单文件 ≤ 300 行）。

use crate::action::UiAction;
use crate::input::{Key, UiEvent};
use crate::menu::Menu;
use crate::ui::{Data, Screen, Ui};
use mw_items::PlayerInv;

impl Ui {
    pub(crate) fn hud_event(
        &mut self,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        if let Some((d, _)) = ev.scroll_info() {
            player.scroll(d);
        } else if let Some((key, _)) = ev.key_info() {
            match key {
                Key::Number(n) if (1..=9).contains(&n) => player.select(n as usize - 1),
                Key::Inventory if self.creative => self.open_creative(data.items),
                Key::Inventory => self.open_inventory(false),
                Key::Recipes if self.scope.recipe_panel => self.open_recipes(data),
                Key::SwapHands => player.swap_hands(),
                Key::Escape => {
                    let mut menu = Menu::with_recipes(
                        self.size,
                        self.settings.clone(),
                        self.scope.recipe_panel,
                    );
                    menu.set_audio_devices(self.audio_devices.clone());
                    menu.set_audio_notice(self.audio_notice.clone());
                    menu.set_touch(self.touch);
                    menu.set_scale(self.scale);
                    menu.lab = self.lab.clone();
                    menu.set_lan(self.lan.clone());
                    self.screen = Screen::Menu(Box::new(menu));
                }
                _ => return vec![],
            }
        } else {
            return vec![];
        }
        let opened = self.wants_pointer().then_some(UiAction::Opened);
        if opened.is_some() {
            self.push_sound(crate::ui_audio::UiSound::Click);
        }
        opened.into_iter().collect()
    }
}
