//! 轮盘、交互菜单、动作搜索在桌面这边的打开与执行。
#![forbid(unsafe_code)]

use super::Play;
use mw_items::ItemId;
use mw_keymap::{Scene, Target, Trigger};
use mw_ui::i18n::tr;
use mw_ui::keybinds::Action;
use mw_ui::{interact_entry, QuickEntry, UiEvent};
use mw_world::Coord;
use std::time::Duration;

impl Play {
    /// 攻击或使用：只在游玩中（鼠标已捕获、没开界面和叠加层）生效。
    pub(super) fn pointer_button(&mut self, a: mw_ui::Action, down: bool) {
        let active = self.locked && !self.overlay.focus(self.vui.ui.open()).captured();
        (down && active).then(|| self.note_press(a));
        match a {
            mw_ui::Action::Attack => {
                self.attack = down && active;
                self.attack_pressed |= down && active;
            }
            mw_ui::Action::Use => {
                self.using = down && active;
                self.use_pressed |= down && active;
            }
            mw_ui::Action::PickBlock => {
                if down && active {
                    self.pick = true;
                    self.pick_data |= self.input.ctrl();
                }
            }
            _ => {}
        }
    }

    /// 只在游玩中（鼠标已捕获、没开界面）弹出。
    fn may_pop(&self) -> bool {
        self.locked && !self.vui.ui.open()
    }

    /// 弹出页已经换上：放开鼠标，并挡掉这次按键自带的文字。
    fn popped(&mut self) {
        self.overlay.swallow_keys();
        self.sync_cursor();
    }

    /// 轮盘和动作搜索按当前场景列内容。
    fn share_key_scene(&mut self) {
        let (scene, flying) = self.key_scene();
        self.vui.ui.ui.set_key_scene(scene, flying);
    }

    pub(super) fn open_wheel(&mut self) {
        if self.may_pop() {
            self.share_key_scene();
            self.vui.ui.ui.open_wheel();
            self.sync_cursor();
        }
    }

    pub(super) fn open_palette(&mut self) {
        if self.may_pop() {
            self.share_key_scene();
            self.vui.ui.ui.open_palette();
            self.popped();
        }
    }

    /// 只列对准星指着的东西能做的事。
    pub(super) fn open_interact(&mut self) {
        if !self.may_pop() {
            return;
        }
        let Some(Looked {
            title,
            item,
            target,
        }) = self.looked_at.clone()
        else {
            self.push_notice_for(tr("key.interact.none"), Duration::from_secs(2));
            return;
        };
        let mut entries = vec![
            interact_entry(Action::Use, "key.interact.use"),
            interact_entry(Action::PickBlock, "key.interact.pick"),
        ];
        if item.is_some() && self.vui.ui.ui.has_recipes() {
            entries.push(interact_entry(Action::Recipes, "key.interact.how"));
            let mut uses = interact_entry(Action::Recipes, "key.interact.uses");
            uses.id = USES.into();
            entries.push(uses);
        }
        // 扩展给这个方块登记的项排在通用项后面。
        entries.extend(
            self.extensions
                .block_items(&target.block)
                .map(|a| QuickEntry {
                    id: a.id.clone(),
                    label: tr(&a.name),
                    hint: String::new(),
                }),
        );
        self.interact_item = item;
        self.vui.ui.ui.open_interact(title, entries);
        self.popped();
    }

    /// 执行弹出页里选中的动作。
    pub(super) fn run_action(&mut self, id: &str) {
        // 交互菜单里的配方项针对指着的东西，不是打开总的配方页。
        let target = self.interact_item.take();
        if let Some(item) = target {
            if id == Action::Recipes.id() || id == USES {
                self.vui.ui.open_recipes_for(item, id == USES);
                return;
            }
        }
        if id == mw_ui::quick::FLEET_ACTION_ID {
            self.open_fleet_panel();
            return;
        }
        let Some(action) = Action::from_id(id) else {
            self.fire_extension(id);
            return;
        };
        match Some(action) {
            Some(Action::Inventory) => self.ui_key(mw_ui::Key::Inventory),
            Some(Action::Recipes) => self.ui_key(mw_ui::Key::Recipes),
            Some(Action::SwapHands) => self.ui_key(mw_ui::Key::SwapHands),
            Some(Action::Use) => {
                self.note_press(mw_ui::Action::Use);
                self.use_pressed = true;
            }
            Some(Action::PickBlock) => self.pick = true,
            Some(Action::Fullscreen) => self.toggle_fullscreen(),
            other => match other.and_then(super::binds::canonical) {
                Some(k) => {
                    self.press_key(k, None, false, true);
                    self.press_key(k, None, false, false);
                }
                None => {
                    if !self.run_bound(action) {
                        self.push_notice(tr("key.run.unavailable"));
                    }
                }
            },
        }
    }

    /// 按键绑在扩展动作上时触发它；返回是否已经用掉这个键。
    pub(super) fn extension_key(&mut self, chord: &str, down: bool) -> bool {
        if !self.may_pop() {
            return false;
        }
        let keys = self.vui.ui.ui.settings.keys.keymap();
        let plain = mw_keymap::split_chord(chord).3;
        let scenes = [Scene::Play, Scene::Global];
        let hit = keys
            .lookup(chord, &scenes)
            .or_else(|| keys.lookup(plain, &scenes));
        // 自带动作优先，走原来的路。
        let Some(id) = hit
            .filter(|a| Action::from_id(&a.id).is_none())
            .map(|a| a.id.clone())
        else {
            return false;
        };
        #[cfg(feature = "factory")]
        if id == crate::extensions::DEMO_SCENE {
            return false;
        }
        if down {
            self.fire_extension(&id);
        }
        true
    }

    /// 把“动作被触发”交给订阅它的扩展。
    fn fire_extension(&mut self, id: &str) {
        if let Some((_, _, clip)) = crate::extensions::GESTURES.iter().find(|g| g.0 == id) {
            if clip.is_some() && !self.shows_self() {
                let binding = self.vui.ui.ui.settings.keys.key(Action::CameraView);
                let message = if binding.is_empty() {
                    tr("key.gesture.unbound")
                } else {
                    let key = mw_ui::keybinds::key_label(binding);
                    mw_ui::i18n::tr_args("key.gesture.view", &[("key", &key)])
                };
                self.push_notice(message);
            } else {
                self.moving.gesture(*clip);
            }
            return;
        }
        let trigger = Trigger {
            action: id.to_string(),
            target: self.looked_at.as_ref().map(|l| l.target.clone()),
        };
        if !self.extensions.fire(&trigger) {
            self.push_notice(tr("key.run.unavailable"));
        }
    }

    /// 界面类动作走界面事件。
    fn ui_key(&mut self, key: mw_ui::Key) {
        self.vui.ui.push_events([UiEvent::Key(key)]);
    }
}

/// 交互菜单里“查能做什么”的临时 id。
const USES: &str = "mw:interact_uses";

/// 准星指着的东西。
#[derive(Clone)]
pub(super) struct Looked {
    title: String,
    item: Option<ItemId>,
    target: Target,
}

impl Looked {
    #[cfg(feature = "factory")]
    pub(super) fn block(&self) -> &str {
        &self.target.block
    }

    pub(super) fn new(title: String, item: Option<ItemId>, block: String, pos: [Coord; 3]) -> Self {
        Self {
            title,
            item,
            target: Target {
                block,
                pos: pos.map(|v| v),
            },
        }
    }
}
