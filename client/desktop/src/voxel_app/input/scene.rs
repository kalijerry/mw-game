//! 当前处在哪个按键场景，驾驶动作到移动输入的映射，以及没有原键、按动作直接执行的那些键。

use crate::voxel_app::binds::{action_for, canonical, translate, At};
use crate::voxel_app::Play;
use mw_keymap::{Ride, Scene};
use mw_play::build_tool::BuildCommand as C;
use mw_ui::{Action, KeyBinds, VehicleAction, VehicleRole, VEHICLE_ACTIONS};
use winit::keyboard::KeyCode;

/// 场景判断用到的几个状态。
#[derive(Clone, Copy, Debug, Default)]
struct Now {
    f3: bool,
    map: bool,
    window: bool,
    console: bool,
    riding: Option<Ride>,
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
    } else if let Some(ride) = now.riding {
        Scene::Vehicle(ride)
    } else if now.flying {
        Scene::Flight
    } else {
        Scene::Play
    }
}

/// 驾驶动作映射成现有移动输入所认的键，玩法层不改。
pub(crate) fn canonical_vehicle(action: VehicleAction) -> KeyCode {
    match action.role() {
        VehicleRole::Forward => KeyCode::KeyW,
        VehicleRole::Back => KeyCode::KeyS,
        VehicleRole::Left => KeyCode::KeyA,
        VehicleRole::Right => KeyCode::KeyD,
        VehicleRole::Up => KeyCode::Space,
        VehicleRole::Down => KeyCode::ControlLeft,
        VehicleRole::Leave => KeyCode::ShiftLeft,
    }
}

/// 在驾驶场景里查 `chord`（及去修饰键后的单键）是否命中该场景的驾驶动作。
fn vehicle_action_for(binds: &KeyBinds, chord: &str, ride: Ride) -> Option<VehicleAction> {
    let plain = mw_keymap::split_chord(chord).3;
    let alias = match plain {
        "NumpadEnter" => "Enter",
        "NumpadDivide" => "Slash",
        _ => plain,
    };
    [chord, plain, alias]
        .iter()
        .find_map(|k| binds.vehicle_at(k, ride))
}

/// 驾驶场景下的键位翻译：先认本驾驶场景的动作，未命中的话避免落回步行动作抢走驾驶原键。
pub(crate) fn translate_for(
    binds: &KeyBinds,
    raw: KeyCode,
    chord: &str,
    at: &At,
) -> Option<KeyCode> {
    if let Scene::Vehicle(ride) = at.0 {
        if let Some(va) = vehicle_action_for(binds, chord, ride) {
            return Some(canonical_vehicle(va));
        }
        let key = translate(binds, raw, chord, at)?;
        let owned = VEHICLE_ACTIONS
            .iter()
            .any(|row| row.3 == ride && canonical_vehicle(row.0) == key);
        return (!owned).then_some(key);
    }
    translate(binds, raw, chord, at)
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
            riding: self.current_ride(),
            flying,
        });
        (scene, flying)
    }

    /// 结合当前场景翻译物理键；驾驶场景下先把驾驶动作映射为现有移动输入。
    pub(in crate::voxel_app) fn translate_key(
        &self,
        raw: KeyCode,
        chord: &str,
        at: &At,
    ) -> Option<KeyCode> {
        translate_for(&self.vui.ui.ui.settings.keys, raw, chord, at)
    }

    /// `chord` 绑着按动作执行的键时处理掉它，返回是否已经用掉。
    pub(in crate::voxel_app) fn bound_key(&mut self, chord: &str, at: &At, repeat: bool) -> bool {
        let keys = &self.vui.ui.ui.settings.keys;
        if let Scene::Vehicle(ride) = at.0 {
            if vehicle_action_for(keys, chord, ride).is_some() {
                return false;
            }
        }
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
        now.riding = Some(Ride::Ground);
        assert_eq!(pick(now), Scene::Vehicle(Ride::Ground));
        now.riding = Some(Ride::Water);
        assert_eq!(pick(now), Scene::Vehicle(Ride::Water));
        now.riding = Some(Ride::Air);
        assert_eq!(pick(now), Scene::Vehicle(Ride::Air));
        now.console = true;
        assert_eq!(pick(now), Scene::Console);
        now.window = true;
        assert_eq!(pick(now), Scene::Window);
        now.map = true;
        assert_eq!(pick(now), Scene::Map);
        now.f3 = true;
        assert_eq!(pick(now), Scene::Debug);
    }

    #[test]
    fn rebinding_air_down_leaves_walk_sprint_and_shared_keys_alone() {
        let mut binds = KeyBinds::default();
        binds
            .keymap_mut()
            .bind(&VehicleAction::AirDown.id(), "KeyZ");
        let air = (Scene::Vehicle(Ride::Air), false);
        let walk = (Scene::Play, false);
        let ground = (Scene::Vehicle(Ride::Ground), false);
        let water = (Scene::Vehicle(Ride::Water), false);

        // 空中场景：新键映射成下降原键（ControlLeft），原键空出不再触发下降。
        assert_eq!(
            translate_for(&binds, KeyCode::KeyZ, "KeyZ", &air),
            Some(KeyCode::ControlLeft)
        );
        assert_eq!(
            translate_for(&binds, KeyCode::ControlLeft, "ControlLeft", &air),
            None
        );
        // 步行场景：疾跑仍是 ControlLeft，不受空中场景改键影响。
        assert_eq!(
            translate_for(&binds, KeyCode::ControlLeft, "ControlLeft", &walk),
            Some(KeyCode::ControlLeft)
        );
        // 地面和水上场景不受空中场景改键影响，放行的 F5 切视角与 R 交互也照常可用。
        for at in [ground, water, air] {
            assert_eq!(
                translate_for(&binds, KeyCode::F5, "F5", &at),
                Some(KeyCode::F5)
            );
            assert_eq!(
                translate_for(&binds, KeyCode::KeyR, "KeyR", &at),
                Some(KeyCode::KeyR)
            );
        }
    }

    #[test]
    fn rebinding_ground_leave_does_not_leak_walk_sneak() {
        let mut binds = KeyBinds::default();
        binds
            .keymap_mut()
            .bind(&VehicleAction::GroundLeave.id(), "KeyX");
        let ground = (Scene::Vehicle(Ride::Ground), false);
        let water = (Scene::Vehicle(Ride::Water), false);
        let walk = (Scene::Play, false);

        assert_eq!(
            translate_for(&binds, KeyCode::KeyX, "KeyX", &ground),
            Some(KeyCode::ShiftLeft)
        );
        assert_eq!(
            translate_for(&binds, KeyCode::ShiftLeft, "ShiftLeft", &ground),
            None
        );
        assert_eq!(
            translate_for(&binds, KeyCode::ShiftLeft, "ShiftLeft", &water),
            Some(KeyCode::ShiftLeft)
        );
        assert_eq!(
            translate_for(&binds, KeyCode::ShiftLeft, "ShiftLeft", &walk),
            Some(KeyCode::ShiftLeft)
        );
    }

    #[test]
    fn ground_water_and_air_forward_can_be_rebound_independently() {
        let mut binds = KeyBinds::default();
        binds
            .keymap_mut()
            .bind(&VehicleAction::GroundForward.id(), "ArrowUp");
        let ground = (Scene::Vehicle(Ride::Ground), false);
        let water = (Scene::Vehicle(Ride::Water), false);
        let air = (Scene::Vehicle(Ride::Air), false);

        assert_eq!(
            translate_for(&binds, KeyCode::ArrowUp, "ArrowUp", &ground),
            Some(KeyCode::KeyW)
        );
        assert_eq!(translate_for(&binds, KeyCode::KeyW, "KeyW", &ground), None);
        assert_eq!(
            translate_for(&binds, KeyCode::KeyW, "KeyW", &water),
            Some(KeyCode::KeyW)
        );
        assert_eq!(
            translate_for(&binds, KeyCode::KeyW, "KeyW", &air),
            Some(KeyCode::KeyW)
        );
    }
}
