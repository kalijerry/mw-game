//! 切场景时的按键提示：什么时候出现、列哪些键。画法归客户端。
//!
//! 场景由客户端判断后传进来；键名按玩家当前的改键现取，改了键提示跟着变。

use crate::keybinds::gamepad::PadBinds;
use crate::keybinds::pad_adapter::InputPromptMode;
use crate::keybinds::{key_label, Action, KeyBinds};
use crate::settings::SceneHintMode;
use mw_keymap::Scene;

/// 一行提示最多列几个键。
pub const MAX_HINT_KEYS: usize = 6;
/// 提示停留的秒数。
pub const HINT_SECS: f32 = 5.0;
const FADE_IN: f32 = 0.2;
const FADE_OUT: f32 = 0.6;

/// 提示里的一项：键帽上的字和动作名。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HintKey {
    /// 键帽文字（手柄模式下是手柄键名）。
    pub key: String,
    /// 动作名。
    pub name: String,
}

/// 一局游戏里的提示状态。
#[derive(Clone, Debug, Default)]
pub struct SceneHint {
    current: Option<Scene>,
    seen: Vec<Scene>,
    left: f32,
}

impl SceneHint {
    /// 走一帧。`hidden` 是界面被整个藏起来：这时不出现，也不算提示过。
    pub fn tick(
        &mut self,
        dt: f32,
        scene: &Scene,
        flying: bool,
        mode: SceneHintMode,
        hidden: bool,
        keys: &KeyBinds,
    ) {
        if hidden || mode == SceneHintMode::Off {
            self.left = 0.0;
            return;
        }
        if self.current.as_ref() == Some(scene) {
            self.left = (self.left - dt.max(0.0)).max(0.0);
            return;
        }
        self.current = Some(scene.clone());
        self.left = 0.0;
        // 还没有专用键的场景不占掉“提示过”，等动作登记进来再提示。
        if keys
            .keymap()
            .primary(scene, flying, MAX_HINT_KEYS)
            .is_empty()
        {
            return;
        }
        let seen = self.seen.contains(scene);
        if !seen {
            self.seen.push(scene.clone());
        }
        if mode == SceneHintMode::Every || !seen {
            self.left = HINT_SECS;
        }
    }

    /// 当前的不透明度；不该画时返回 `None`。减少动效时不做淡入淡出。
    pub fn alpha(&self, reduced_motion: bool) -> Option<f32> {
        if self.left <= 0.0 {
            return None;
        }
        if reduced_motion {
            return Some(1.0);
        }
        let age = HINT_SECS - self.left;
        let fade_in = age / FADE_IN;
        let fade_out = self.left / FADE_OUT;
        // 第一帧也要看得见，不从全透明起。
        Some(fade_in.min(fade_out).clamp(0.05, 1.0))
    }
}

/// 处在 `scene` 时该列的键。没绑键的不列。
pub fn hint_keys(
    keys: &KeyBinds,
    pad: &PadBinds,
    prompt: InputPromptMode,
    scene: &Scene,
    flying: bool,
) -> Vec<HintKey> {
    let map = keys.keymap();
    map.primary(scene, flying, MAX_HINT_KEYS)
        .into_iter()
        .filter_map(|def| {
            let action = Action::from_id(&def.id);
            let key = match prompt {
                InputPromptMode::KeyboardMouse => key_label(map.binding(&def.id)),
                InputPromptMode::Gamepad => pad.button_of(action?)?.label(),
            };
            let name = match (scene, action) {
                (Scene::Flight, Some(Action::Jump)) => "key.hint.rise",
                (Scene::Flight, Some(Action::Sneak)) => "key.hint.descend",
                _ => def.name.as_str(),
            };
            Some(HintKey {
                key,
                name: crate::i18n::tr(name),
            })
        })
        .collect()
}
