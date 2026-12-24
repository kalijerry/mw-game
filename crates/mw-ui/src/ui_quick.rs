//! 弹出页的打开与收尾。
#![forbid(unsafe_code)]

use crate::action::UiAction;
use crate::keybinds::Action;
use crate::quick::{scene_key, QuickEntry, QuickScreen};
use crate::recipe_view::Mode;
use crate::ui::{Data, Screen, Ui};
use mw_items::ItemId;
use mw_keymap::Scene;

impl Ui {
    /// 轮盘摆法改了就记进设置。
    pub(crate) fn keep_wheel(&mut self, actions: &[UiAction]) {
        for a in actions {
            if let UiAction::WheelChanged(slots) = a {
                // 轮盘开着时场景可能又变了，摆法记到打开时的那个场景下。
                let scene = self.wheel_scene.clone();
                self.settings.wheels.insert(scene, slots.clone());
            }
        }
    }

    /// 宿主报告当前按键场景：轮盘按场景存摆法，动作搜索只列这个场景能用的。
    pub fn set_key_scene(&mut self, scene: Scene, flying: bool) {
        self.key_scene = (Some(scene), flying);
    }

    /// 当前按键场景；宿主没报告过就是步行。
    fn scene(&self) -> (Scene, bool) {
        let (scene, flying) = self.key_scene.clone();
        (scene.unwrap_or(Scene::Play), flying)
    }

    /// 打开轮盘。
    pub fn open_wheel(&mut self) {
        let (scene, flying) = self.scene();
        self.wheel_scene = scene_key(&scene);
        let page = QuickScreen::wheel(self.size, &self.settings, &scene, flying);
        self.screen = Screen::Quick(Box::new(page));
    }

    /// 打开动作搜索。
    pub fn open_palette(&mut self) {
        let (scene, flying) = self.scene();
        let page = QuickScreen::search(self.size, &self.settings, &scene, flying);
        self.screen = Screen::Quick(Box::new(page));
    }

    /// 打开对眼前目标的交互菜单。
    pub fn open_interact(&mut self, title: String, entries: Vec<QuickEntry>) {
        let page = QuickScreen::menu(self.size, title, entries);
        self.screen = Screen::Quick(Box::new(page));
    }

    /// 轮盘键松开：返回要做的事；轮盘没开着时什么也不做。
    pub fn release_wheel(&mut self) -> Vec<UiAction> {
        match &mut self.screen {
            Screen::Quick(q) if q.is_wheel() => {
                let out = q.release_wheel();
                let sounds = q.take_sounds();
                self.record_event_sounds(sounds, &out);
                self.screen = Screen::Hud;
                out
            }
            _ => vec![],
        }
    }

    /// 打开某个物品的配方页；`uses` 为真时看它的用途。
    pub fn open_recipes_for(&mut self, data: &Data, item: ItemId, uses: bool) {
        self.open_recipes(data);
        if let Screen::Recipes(s) = &mut self.screen {
            s.show(item, if uses { Mode::UsedFor } else { Mode::HowToMake });
        }
    }

    /// 本局能否打开配方页。
    pub fn has_recipes(&self) -> bool {
        self.scope.recipe_panel
    }
}

/// 交互菜单的一项，名称取自动作表。
pub fn interact_entry(action: Action, label_key: &str) -> QuickEntry {
    QuickEntry {
        id: action.id(),
        label: crate::i18n::tr(label_key),
        hint: String::new(),
    }
}
