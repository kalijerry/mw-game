//! 当前处在哪个按键场景，以及没有原键、按动作直接执行的那些键。

use crate::voxel_app::binds::{action_for, canonical, At};
use crate::voxel_app::Play;
use mw_keymap::{Ride, Scene};
use mw_play::build_tool::BuildCommand as C;
use mw_ui::Action;

/// 场景判断用到的几个状态。
#[derive(Clone, Copy, Debug, Default)]
struct Now {
    f3: bool,
    map: bool,
    window: bool,
    console: bool,
    riding: bool,
    flying: bool,
}

/// 越靠前的状态越先认。指挥台在认键之前就自己接走了键盘，这里认它是给提示条用。
fn pick(now: Now) -> Scene {
    if now.f3 {
        Scene::Debug
    } else if now.map {
        Scene::Map
    } else if now.window {
        Scene::Window
    } else if now.console {
        Scene::Console
    } else if now.riding {
        // 车、船、飞行器分开认键是载具那一步的事。
        Scene::Vehicle(Ride::Ground)
    } else if now.flying {
        Scene::Flight
    } else {
        Scene::Play
    }
}

impl Play {
    /// 当前按键场景，和是否在飞。
    pub(crate) fn key_scene(&self) -> At {
        let flying = self.game.flying();
        let scene = pick(Now {
            f3: self.overlay.f3_held(),
            map: self.overlay.map.open,
            window: self.vui.ui.open(),
            console: self.command.active(),
            riding: self.game.riding().is_some() || self.game.driving().is_some(),
            flying,
        });
        (scene, flying)
    }

    /// `chord` 绑着按动作执行的键时处理掉它，返回是否已经用掉。
    pub(in crate::voxel_app) fn bound_key(&mut self, chord: &str, at: &At, repeat: bool) -> bool {
        let keys = &self.vui.ui.ui.settings.keys;
        let Some(a) = action_for(keys, chord, at).filter(|a| canonical(*a).is_none()) else {
            return false;
        };
        if !self.bound_ready(a) {
            return false;
        }
        if !repeat {
            self.run_bound(a);
        }
        true
    }

    /// 这个动作现在能不能执行。
    fn bound_ready(&self, a: Action) -> bool {
        let in_play = self.locked && !self.vui.ui.open() && !self.overlay.captures();
        match a {
            Action::MapRecenter => self.overlay.map.open && !self.overlay.wp_ui.is_open(),
            Action::Debug(_) => in_play,
            Action::ChatEnter => in_play && !self.game.vitals_view().dead,
            Action::SelectClear
            | Action::BlueprintRotate
            | Action::BlueprintMirror
            | Action::BuildMaterials => in_play,
            _ => false,
        }
    }

    /// 执行一个没有原键的动作；现在做不了返回 `false`。
    pub(in crate::voxel_app) fn run_bound(&mut self, a: Action) -> bool {
        if !self.bound_ready(a) {
            return false;
        }
        match a {
            Action::MapRecenter => self.overlay.map.recenter(),
            Action::Debug(combo) => self.overlay.debug_combo(combo),
            Action::ChatEnter => {
                self.overlay.chat.open("");
                self.load_chat_names();
            }
            Action::SelectClear => self.game.request_build(C::Clear),
            Action::BlueprintRotate => self.game.request_build(C::Rotate),
            Action::BlueprintMirror => self.game.request_build(C::Mirror),
            Action::BuildMaterials => self.game.request_build(C::Materials),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_topmost_state_decides_the_scene() {
        let mut now = Now::default();
        assert_eq!(pick(now), Scene::Play);
        now.flying = true;
        assert_eq!(pick(now), Scene::Flight);
        now.riding = true;
        assert_eq!(pick(now), Scene::Vehicle(Ride::Ground));
        now.console = true;
        assert_eq!(pick(now), Scene::Console);
        now.window = true;
        assert_eq!(pick(now), Scene::Window);
        now.map = true;
        assert_eq!(pick(now), Scene::Map);
        now.f3 = true;
        assert_eq!(pick(now), Scene::Debug);
    }
}
