//! 从 `gamepad` 拆出：`default_binds`、按场景查询/改键/重置与 `GridFocus`。

use super::*;

fn default_scene_map(scene: PadScene) -> BTreeMap<String, PadButton> {
    let mut map = BTreeMap::new();
    match scene {
        PadScene::Walk => {
            for &(action, button) in &DEFAULT_BINDS {
                map.insert(action_id(action), button);
            }
        }
        PadScene::Flight => {
            for &(action, button) in &DEFAULT_FLIGHT_BINDS {
                map.insert(action_id(action), button);
            }
        }
        PadScene::Vehicle => {
            for &(action, button) in &DEFAULT_VEHICLE_BINDS {
                map.insert(action_id(action), button);
            }
        }
        PadScene::Console => {
            for &(action, button) in &DEFAULT_CONSOLE_BINDS {
                map.insert(action.id().to_string(), button);
            }
        }
    }
    map
}

fn default_scenes() -> BTreeMap<PadScene, BTreeMap<String, PadButton>> {
    let mut scenes = BTreeMap::new();
    for scene in [PadScene::Flight, PadScene::Vehicle, PadScene::Console] {
        scenes.insert(scene, default_scene_map(scene));
    }
    scenes
}

impl PadBinds {
    /// 构造默认手柄绑定表，各场景默认按键互不冲突。
    pub fn default_binds() -> Self {
        Self {
            bindings: default_scene_map(PadScene::Walk),
            scenes: default_scenes(),
        }
    }

    fn scene_map(&self, scene: PadScene) -> Option<&BTreeMap<String, PadButton>> {
        if scene == PadScene::Walk {
            Some(&self.bindings)
        } else {
            self.scenes.get(&scene)
        }
    }

    fn scene_map_mut(&mut self, scene: PadScene) -> &mut BTreeMap<String, PadButton> {
        if scene == PadScene::Walk {
            &mut self.bindings
        } else {
            self.scenes.entry(scene).or_default()
        }
    }

    /// 查询动作在步行场景当前绑定的手柄按键。
    pub fn button_of(&self, action: Action) -> Option<PadButton> {
        self.button_of_in(PadScene::Walk, action)
    }

    /// 查询动作在指定手柄场景下绑定的按键；飞行未覆盖时沿用步行，驾驶仅回落全局动作。
    pub fn button_of_in(&self, scene: PadScene, action: Action) -> Option<PadButton> {
        let key = action_id(action);
        match scene {
            PadScene::Walk => self.bindings.get(&key).copied(),
            PadScene::Flight => {
                if let Some(&btn) = self.scene_map(PadScene::Flight).and_then(|m| m.get(&key)) {
                    return Some(btn);
                }
                let btn = self.bindings.get(&key).copied()?;
                let shadowed = self
                    .scene_map(PadScene::Flight)
                    .is_some_and(|m| m.values().any(|&v| v == btn));
                (!shadowed).then_some(btn)
            }
            PadScene::Vehicle => {
                if let Some(&btn) = self.scene_map(PadScene::Vehicle).and_then(|m| m.get(&key)) {
                    return Some(btn);
                }
                if action.scene() != Scene::Global {
                    return None;
                }
                let btn = self.bindings.get(&key).copied()?;
                let shadowed = self
                    .scene_map(PadScene::Vehicle)
                    .is_some_and(|m| m.values().any(|&v| v == btn));
                (!shadowed).then_some(btn)
            }
            PadScene::Console => None,
        }
    }

    /// 查询手柄按键在步行场景当前绑定的动作。
    pub fn action_of(&self, button: PadButton) -> Option<Action> {
        self.action_of_in(PadScene::Walk, button)
    }

    /// 查询手柄按键在指定手柄场景下绑定的通用动作。
    pub fn action_of_in(&self, scene: PadScene, button: PadButton) -> Option<Action> {
        match scene {
            PadScene::Walk => ACTIONS
                .iter()
                .map(|entry| entry.0)
                .find(|&action| self.button_of_in(PadScene::Walk, action) == Some(button)),
            PadScene::Flight => {
                if let Some(m) = self.scene_map(PadScene::Flight) {
                    if let Some(a) = ACTIONS
                        .iter()
                        .map(|entry| entry.0)
                        .find(|&a| m.get(&action_id(a)) == Some(&button))
                    {
                        return Some(a);
                    }
                }
                self.action_of_in(PadScene::Walk, button)
            }
            PadScene::Vehicle => {
                if let Some(m) = self.scene_map(PadScene::Vehicle) {
                    if let Some(a) = ACTIONS
                        .iter()
                        .map(|entry| entry.0)
                        .find(|&a| m.get(&action_id(a)) == Some(&button))
                    {
                        return Some(a);
                    }
                }
                ACTIONS
                    .iter()
                    .map(|entry| entry.0)
                    .filter(|a| a.scene() == Scene::Global)
                    .find(|&a| self.bindings.get(&action_id(a)) == Some(&button))
            }
            PadScene::Console => None,
        }
    }

    /// 查询指挥台动作绑定的手柄按键。
    pub fn console_button(&self, action: PadConsoleAction) -> Option<PadButton> {
        self.scene_map(PadScene::Console)
            .and_then(|m| m.get(action.id()).copied())
    }

    /// 查询手柄按键在指挥台场景下绑定的动作。
    pub fn console_action_of(&self, button: PadButton) -> Option<PadConsoleAction> {
        PadConsoleAction::ALL
            .into_iter()
            .find(|&a| self.console_button(a) == Some(button))
    }

    /// 把手柄按键绑给步行场景的指定动作；冲突时互换并返回被换走的动作。
    pub fn rebind(&mut self, action: Action, button: PadButton) -> Option<Action> {
        self.rebind_in(PadScene::Walk, action, button)
    }

    /// 把手柄按键绑给指定场景的动作；仅在该场景内互换，不改动其他场景。
    pub fn rebind_in(
        &mut self,
        scene: PadScene,
        action: Action,
        button: PadButton,
    ) -> Option<Action> {
        if scene == PadScene::Console {
            return None;
        }
        let key = action_id(action);
        let old = self.button_of_in(scene, action);
        let other = match scene {
            PadScene::Vehicle => self.scene_map(PadScene::Vehicle).and_then(|m| {
                ACTIONS
                    .iter()
                    .map(|entry| entry.0)
                    .find(|&a| a != action && m.get(&action_id(a)) == Some(&button))
            }),
            _ => self.action_of_in(scene, button).filter(|&a| a != action),
        };
        let map = self.scene_map_mut(scene);
        if let Some(other_action) = other {
            let other_key = action_id(other_action);
            if let Some(prev) = old {
                map.insert(other_key, prev);
            } else {
                map.remove(&other_key);
            }
        }
        map.insert(key, button);
        other
    }

    /// 把手柄按键绑给指挥台动作；仅在指挥台场景内互换。
    pub fn rebind_console(
        &mut self,
        action: PadConsoleAction,
        button: PadButton,
    ) -> Option<PadConsoleAction> {
        let key = action.id().to_string();
        let old = self.console_button(action);
        let other = self.console_action_of(button).filter(|&a| a != action);
        let map = self.scene_map_mut(PadScene::Console);
        if let Some(other_action) = other {
            let other_key = other_action.id().to_string();
            if let Some(prev) = old {
                map.insert(other_key, prev);
            } else {
                map.remove(&other_key);
            }
        }
        map.insert(key, button);
        other
    }

    /// 仅将指定场景恢复为默认手柄绑定。
    pub fn reset_scene(&mut self, scene: PadScene) {
        *self.scene_map_mut(scene) = default_scene_map(scene);
    }

    /// 恢复全部场景为默认手柄绑定。
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

impl GridFocus {
    /// 创建从下标 `0` 开始的网格焦点。
    pub fn new(cols: usize, len: usize, wrap: bool) -> Self {
        Self {
            index: 0,
            cols,
            len,
            wrap,
        }
    }

    /// 按方向移动焦点并返回新下标。列数或格数为 `0` 时安全返回 `0`。
    pub fn move_dir(&mut self, dir: NavDir) -> usize {
        if self.len == 0 || self.cols == 0 {
            self.index = 0;
            return 0;
        }
        self.index = self.index.min(self.len - 1);
        let (row, col) = (self.index / self.cols, self.index % self.cols);
        let rows = self.len.div_ceil(self.cols);
        let row_end = ((row + 1) * self.cols).min(self.len) - 1;
        let last = self.len - 1;
        self.index = match dir {
            NavDir::Left if col > 0 => self.index - 1,
            NavDir::Left if self.wrap => row_end,
            NavDir::Right if self.index < row_end => self.index + 1,
            NavDir::Right if self.wrap => row * self.cols,
            NavDir::Up if row > 0 => self.index - self.cols,
            NavDir::Up if self.wrap => ((rows - 1) * self.cols + col).min(last),
            NavDir::Down if row + 1 < rows => (self.index + self.cols).min(last),
            NavDir::Down if self.wrap => col.min(last),
            _ => self.index,
        };
        self.index
    }
}
