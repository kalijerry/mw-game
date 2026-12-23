//! 按键绑定：自带动作登记进 [`mw_keymap::Keymap`]，改键、解绑、冲突查询、恢复默认都在这里。
//!
//! 键用物理键名保存（`KeyW`、`Ctrl+KeyG` 这类），与窗口库无关；设置里只存改过的键。

use mw_keymap::{ActionDef, Keymap, Scene};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod accessibility;
mod actions;
pub mod gamepad;
mod label;
pub mod lookup;
pub mod pad_adapter;
pub use actions::{Action, ACTIONS};
pub use label::{function_hint, hud_hint, key_label};
pub use lookup::{LookupAction, LOOKUP_ACTIONS};
mod scenes;

/// 当前键位。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Stored", into = "Stored")]
pub struct KeyBinds {
    map: Keymap,
}

/// 设置文件里的样子：只存玩家改过的键。
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Stored {
    overrides: BTreeMap<String, String>,
}

impl From<Stored> for KeyBinds {
    fn from(s: Stored) -> Self {
        let mut out = Self::default();
        out.map.set_overrides(s.overrides);
        out
    }
}

impl From<KeyBinds> for Stored {
    fn from(k: KeyBinds) -> Self {
        Stored {
            overrides: k.map.overrides().clone(),
        }
    }
}

impl Default for KeyBinds {
    fn default() -> Self {
        let mut map = Keymap::default();
        for (action, name, key) in ACTIONS {
            let def = ActionDef {
                id: action.id(),
                name: name.to_string(),
                scene: action.scene(),
                suggested: key.to_string(),
            };
            // 自带动作的 id 由本表生成，不会重复。
            let _ = map.add_builtin(def);
        }
        lookup::register(&mut map);
        scenes::register(&mut map);
        Self { map }
    }
}

impl KeyBinds {
    /// 动作当前绑定的键名；解绑了返回空串。
    pub fn key(&self, a: Action) -> &str {
        self.map.binding(&a.id())
    }

    /// 图鉴/收藏栏窗口动作当前绑定的组合键名；解绑了返回空串。
    pub fn lookup_key(&self, a: LookupAction) -> &str {
        self.map.binding(&a.id())
    }

    /// 在 `Scene::Window` 层按组合键名查找图鉴/收藏栏动作。
    pub fn lookup_action_in(&self, key: &str) -> Option<LookupAction> {
        let def = self.map.lookup(key, &[Scene::Window])?;
        LookupAction::from_id(&def.id)
    }

    /// 为图鉴/收藏栏动作改键，返回冲突动作的稳定标识列表。
    pub fn rebind_lookup(&mut self, a: LookupAction, key: &str) -> Vec<String> {
        self.map.bind(&a.id(), key);
        self.map
            .conflicts(&a.id())
            .into_iter()
            .map(|d| d.id.clone())
            .collect()
    }

    /// 键名对应的自带动作；走动层优先。
    pub fn action_of(&self, key: &str) -> Option<Action> {
        self.action_in(key, false)
    }

    /// 按当前场景找键名对应的自带动作：`window` 为真时窗口层优先于走动层。
    /// 当前层没有就看别的层，这样开着窗口时按住的走动键关窗后仍然有效。
    pub fn action_in(&self, key: &str, window: bool) -> Option<Action> {
        let (first, second) = if window {
            (Scene::Window, Scene::Play)
        } else {
            (Scene::Play, Scene::Window)
        };
        // 冲刺和调速登记在飞行层；分发还不分场景，跟步行层一起认。
        let mut near = vec![first.clone(), Scene::Global];
        let mut far = vec![second];
        if first == Scene::Play {
            near.push(Scene::Flight);
        } else {
            far.push(Scene::Flight);
        }
        let def = self
            .map
            .lookup(key, &near)
            .or_else(|| self.map.lookup(key, &far))?;
        Action::from_id(&def.id)
    }

    /// 把键绑给动作。允许撞键，返回同层里被撞上的第一个自带动作。
    pub fn rebind(&mut self, a: Action, key: &str) -> Option<Action> {
        self.map.bind(&a.id(), key);
        self.map
            .conflicts(&a.id())
            .iter()
            .find_map(|d| Action::from_id(&d.id))
    }

    /// 动作登记表（含扩展动作）。
    pub fn keymap(&self) -> &Keymap {
        &self.map
    }

    /// 改键、登记扩展动作用。
    pub fn keymap_mut(&mut self) -> &mut Keymap {
        &mut self.map
    }

    pub fn reset(&mut self) {
        self.map.reset_all();
    }
}

fn index(a: Action) -> usize {
    ACTIONS.iter().position(|x| x.0 == a).unwrap_or(0)
}

impl Action {
    /// 登记表里的 id。
    pub fn id(self) -> String {
        let name = ACTIONS[index(self)].1;
        format!("mw:{}", name.trim_start_matches("key.action."))
    }

    /// 由 id 找回自带动作。
    pub fn from_id(id: &str) -> Option<Self> {
        ACTIONS.iter().map(|a| a.0).find(|a| a.id() == id)
    }

    /// 功能键一类的动作：界面上单独成组，窗口层把它们转回固定的功能键处理。
    pub fn is_function(self) -> bool {
        matches!(
            self,
            Action::HideHud
                | Action::DebugInfo
                | Action::ProbePanel
                | Action::LookPanel
                | Action::Screenshot
        )
    }

    /// 动作的默认键名。
    pub fn default_key(self) -> &'static str {
        ACTIONS[index(self)].2
    }
}
