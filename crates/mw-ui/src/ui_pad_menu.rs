//! 无修饰键弹出操作菜单构建与输入处理（供手柄 `Select` 与触控使用）。

use mw_items::{GroupMode, PlayerInv};

use crate::action::UiAction;
use crate::input::{Button, Key, UiEvent};
use crate::machine::MachineModel;
use crate::pad_nav::PadQuickAction;
use crate::ui::{Data, Screen, Ui};
use crate::ui_audio::UiSound;

impl Ui {
    pub(crate) fn build_pad_menu_items(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
    ) -> Vec<PadQuickAction> {
        let mut items = Vec::new();
        if self.hovered(data, player, machine).is_some() {
            items.extend([
                PadQuickAction::BookmarkItem,
                PadQuickAction::SaveRecipe,
                PadQuickAction::SaveChain,
                PadQuickAction::LookupRecipes,
                PadQuickAction::LookupUses,
                PadQuickAction::OpenBom,
            ]);
            if matches!(self.screen, Screen::Inventory(_)) {
                items.extend([PadQuickAction::FillOne, PadQuickAction::FillMax]);
            }
        }
        if self
            .bookmarks
            .groups
            .iter()
            .any(|g| g.mode == GroupMode::ChainMode)
        {
            items.extend([PadQuickAction::ChainCraft, PadQuickAction::PinHud]);
        }
        if !self.bookmarks.groups.is_empty() {
            items.push(PadQuickAction::ExportPreset);
        }
        items.push(PadQuickAction::ImportPreset);
        items
    }

    pub(crate) fn handle_action_menu(
        &mut self,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
        machine: Option<&dyn MachineModel>,
    ) -> Option<Vec<UiAction>> {
        let mut menu = self.col_nav.action_menu.take()?;
        let (box_r, _) = menu.rect(self.size, self.touch);
        let rows = menu.row_rects(self.size, self.touch);
        if let UiEvent::Move { x, y } = *ev {
            self.dock.pointer = (x, y);
            if let Some(i) = rows.iter().position(|r| r.contains(x, y)) {
                menu.selected = i;
            }
            self.col_nav.action_menu = Some(menu);
            return Some(vec![]);
        }
        if let Some((key, _)) = ev.key_info() {
            match key {
                Key::Escape => {
                    self.push_sound(UiSound::Back);
                    return Some(vec![]);
                }
                Key::Up | Key::Left => {
                    let n = menu.items.len().max(1);
                    menu.selected = (menu.selected + n - 1) % n;
                    self.push_sound(UiSound::Tick);
                }
                Key::Down | Key::Right => {
                    menu.selected = (menu.selected + 1) % menu.items.len().max(1);
                    self.push_sound(UiSound::Tick);
                }
                Key::Enter => {
                    let act = menu.items[menu.selected];
                    return Some(self.execute_pad_action(act, data, player, machine));
                }
                _ => {}
            }
        }
        if let Some((Button::Left, _)) = ev.press_info() {
            let (px, py) = self.dock.pointer;
            if let Some(i) = rows.iter().position(|r| r.contains(px, py)) {
                let act = menu.items[i];
                return Some(self.execute_pad_action(act, data, player, machine));
            }
            if !box_r.contains(px, py) {
                self.push_sound(UiSound::Back);
                return Some(vec![]);
            }
        }
        self.col_nav.action_menu = Some(menu);
        Some(vec![])
    }
}
