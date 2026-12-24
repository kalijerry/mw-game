//! 自带动作归哪个场景、跨场景放行和提示条的主要动作。

use super::{Action, KeyBinds};
use mw_keymap::{Keymap, Ride, Scene};

/// 除背包、快捷栏外，这些在任何场景都按得出来，归全局层。
const ANYWHERE: [Action; 9] = [
    Action::HideHud,
    Action::Screenshot,
    Action::DebugInfo,
    Action::Fullscreen,
    Action::Chat,
    Action::Command,
    Action::PlayerList,
    Action::Map,
    Action::OpenDebugger,
];

impl Action {
    /// 动作在哪个场景生效。
    pub fn scene(self) -> Scene {
        match self {
            Action::Inventory
            | Action::SwapHands
            | Action::Slot(_)
            | Action::ProbePanel
            | Action::LookPanel => Scene::Global,
            Action::Dash | Action::FlySpeed => Scene::Flight,
            Action::Debug(_) => Scene::Debug,
            Action::MapRecenter => Scene::Map,
            Action::ChatEnter => Scene::Global,
            a if ANYWHERE.contains(&a) => Scene::Global,
            _ => Scene::Play,
        }
    }
}

impl KeyBinds {
    /// 处在 `scene` 时按下 `chord` 触发哪个自带动作。
    pub fn action_at(&self, chord: &str, scene: &Scene, flying: bool) -> Option<Action> {
        let def = self.keymap().resolve(chord, scene, flying)?;
        Action::from_id(&def.id)
    }
}

/// 把场景规则写进刚建好的登记表。
pub(super) fn register(map: &mut Keymap) {
    for ride in [Ride::Ground, Ride::Water, Ride::Air] {
        for action in [Action::CameraView, Action::Interact] {
            map.share(&action.id(), Scene::Vehicle(ride));
        }
    }
    let ids = |actions: &[Action]| actions.iter().map(|a| a.id()).collect::<Vec<_>>();
    for (scene, actions) in [
        (
            Scene::Play,
            &[
                Action::Inventory,
                Action::Interact,
                Action::Wheel,
                Action::Palette,
                Action::Map,
            ][..],
        ),
        (
            Scene::Flight,
            &[Action::Jump, Action::Sneak, Action::Dash, Action::FlySpeed][..],
        ),
    ] {
        let ids = ids(actions);
        map.set_primary(scene, &ids.iter().map(String::as_str).collect::<Vec<_>>());
    }
    for (ride, actions) in [
        (
            Ride::Ground,
            &[
                super::VehicleAction::GroundForward,
                super::VehicleAction::GroundLeft,
                super::VehicleAction::GroundBrake,
                super::VehicleAction::GroundLeave,
            ][..],
        ),
        (
            Ride::Water,
            &[
                super::VehicleAction::WaterForward,
                super::VehicleAction::WaterLeft,
                super::VehicleAction::WaterBrake,
                super::VehicleAction::WaterLeave,
            ][..],
        ),
        (
            Ride::Air,
            &[
                super::VehicleAction::AirForward,
                super::VehicleAction::AirUp,
                super::VehicleAction::AirDown,
                super::VehicleAction::AirLeave,
            ][..],
        ),
    ] {
        let ids: Vec<String> = actions.iter().map(|a| a.id()).collect();
        map.set_primary(
            Scene::Vehicle(ride),
            &ids.iter().map(String::as_str).collect::<Vec<_>>(),
        );
    }
}
