//! 自带动作归哪个场景，以及全局保留键、跨场景放行和提示条的主要动作。

use super::Action;
use mw_keymap::{Keymap, Ride, Scene};

/// 这些固定键只有全局动作能绑；Esc 另由按键页拦下当作取消。
const RESERVED: [&str; 4] = ["Escape", "F9", "Enter", "NumpadEnter"];

/// 键位跟着玩家走、但不许场景层盖掉的全局动作。
const GUARDED: [Action; 8] = [
    Action::HideHud,
    Action::Screenshot,
    Action::DebugInfo,
    Action::Fullscreen,
    Action::Chat,
    Action::Command,
    Action::PlayerList,
    Action::Map,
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
            a if GUARDED.contains(&a) => Scene::Global,
            _ => Scene::Play,
        }
    }
}

/// 把场景规则写进刚建好的登记表。
pub(super) fn register(map: &mut Keymap) {
    for chord in RESERVED {
        map.reserve(chord);
    }
    for action in GUARDED {
        map.guard(&action.id());
    }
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
}
