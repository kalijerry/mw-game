//! HUD 态下的按键与滚轮事件分发（从 `ui.rs` 原样拆出以保持单文件 ≤ 300 行）。

use crate::action::UiAction;
use crate::draw::{DrawList, Rect};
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
                Key::SwapHands => {
                    // 本机先换，同时记给宿主：服务端照同一条规则换，否则下一份背包又换回来。
                    player.swap_hands();
                    crate::slot_ops::record_hands(&mut self.left_ops, player.selected);
                }
                Key::Escape => {
                    self.screen = Screen::Menu(Box::new(self.new_menu()));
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

    fn new_menu(&self) -> Menu {
        let mut menu =
            Menu::with_recipes(self.size, self.settings.clone(), self.scope.recipe_panel);
        menu.set_audio_devices(self.audio_devices.clone());
        menu.set_audio_notice(self.audio_notice.clone());
        menu.set_sound_catalog(self.sound_catalog.clone());
        menu.set_recent_sounds(self.recent_sounds.clone());
        menu.set_sound_mute_notice(self.sound_mute_notice.clone());
        menu.set_touch(self.touch);
        menu.set_scale(self.scale);
        menu.lab = self.lab.clone();
        menu.set_lan(self.lan.clone());
        let lang = self
            .settings
            .locale
            .split(['_', '-'])
            .next()
            .unwrap_or("zh");
        menu.sync_advancements_stats(self.adv_progress.clone(), self.player_stats.clone(), lang);
        menu
    }

    /// 直接打开设置页的“界面”页签（小地图信息栏和雷达的开关都在那里）。
    pub fn open_interface_settings(&mut self) {
        let mut menu = self.new_menu();
        menu.show_interface_settings();
        self.screen = Screen::Menu(Box::new(menu));
    }

    /// 按显式历练条比例与手持物品名不透明度绘制常驻 HUD 及屏角追踪清单。
    #[allow(clippy::too_many_arguments)]
    pub fn draw_hud_with_state(
        &self,
        data: &Data,
        player: &PlayerInv,
        size: (f32, f32),
        survival: bool,
        xp_ratio: Option<f32>,
        held_alpha: f32,
        out: &mut DrawList,
    ) -> Option<Rect> {
        let scoped = self.scope.cached_recipes(data.recipes, &self.dock.cache);
        let sd = Data {
            items: data.items,
            recipes: &scoped,
        };
        out.set_look(self.settings.look());
        crate::hud::draw_with_state(
            &sd, player, size, survival, xp_ratio, held_alpha, self.dead, out,
        );
        let materials = crate::hud_tracker::draw(
            &sd,
            player,
            &self.bookmarks,
            &self.hud_tracker,
            size,
            survival,
            &self.hud_avoid,
            out,
        );
        if !self.quest_tracker_external {
            if let Some(quests) = &self.quests {
                let mut avoid = self.hud_avoid.clone();
                avoid.extend(materials);
                quests.draw_tracker(data.items, size, survival, &avoid, out);
            }
        }
        materials
    }
}
