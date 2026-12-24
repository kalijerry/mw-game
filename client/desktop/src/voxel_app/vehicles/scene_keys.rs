//! 载具驾驶场景归属与仪表按键提示生成（从登记表读取当前键位）。
use super::super::Play;
use mw_keymap::Ride;
use mw_play::Craft;
use mw_ui::i18n::tr;
use mw_ui::keybinds::gamepad::PadBinds;
use mw_ui::keybinds::pad_adapter::InputPromptMode;
use mw_ui::vehicle_hud::VehicleKeyPrompt;
use mw_ui::{key_label, KeyBinds, VehicleAction, VehicleRole};

/// `mw-transport` 中小船的生物种类名；矿车与坐骑都归地面场景。
const BOAT_ACTOR_KIND: &str = "base:boat";

/// 方块载具所属的驾驶场景。
pub(in crate::voxel_app) fn ride_for_craft(craft: Craft) -> Ride {
    match craft {
        Craft::Car => Ride::Ground,
        Craft::Boat => Ride::Water,
        Craft::Lifter | Craft::Plane => Ride::Air,
    }
}

/// 生物台账载具（小船、矿车、坐骑）所属的驾驶场景。
pub(in crate::voxel_app) fn ride_for_actor_kind(kind: &str) -> Ride {
    match kind {
        BOAT_ACTOR_KIND => Ride::Water,
        _ => Ride::Ground,
    }
}

/// 当前载具的某个操控角色在当前提示模式下的键名。
pub(in crate::voxel_app) fn craft_role_label(
    craft: Craft,
    role: VehicleRole,
    mode: InputPromptMode,
    keys: &KeyBinds,
    pad: &PadBinds,
) -> String {
    let ride = ride_for_craft(craft);
    let Some(action) = VehicleAction::for_ride(ride, role) else {
        return String::new();
    };
    match mode {
        InputPromptMode::KeyboardMouse => key_label(keys.vehicle_key(action)),
        InputPromptMode::Gamepad => mode.action_label(action.fallback_action(), keys, pad),
    }
}

/// 从登记表按载具种类生成平视 HUD 按键提示项。
pub(in crate::voxel_app) fn craft_key_prompts(
    craft: Craft,
    mode: InputPromptMode,
    keys: &KeyBinds,
    pad: &PadBinds,
) -> Vec<VehicleKeyPrompt> {
    let key = |role| craft_role_label(craft, role, mode, keys, pad);
    let (up, down) = match craft {
        Craft::Car | Craft::Boat => ("desk.dash.brake", None),
        Craft::Lifter => ("desk.dash.up", Some("desk.dash.down")),
        Craft::Plane => ("desk.dash.nose_up", Some("desk.dash.nose_down")),
    };
    let mut prompts = vec![
        VehicleKeyPrompt {
            key: format!("{}/{}", key(VehicleRole::Forward), key(VehicleRole::Back)),
            label: tr("desk.dash.go"),
        },
        VehicleKeyPrompt {
            key: format!("{}/{}", key(VehicleRole::Left), key(VehicleRole::Right)),
            label: tr("desk.dash.turn"),
        },
        VehicleKeyPrompt {
            key: key(VehicleRole::Up),
            label: tr(up),
        },
    ];
    if let Some(d) = down {
        prompts.push(VehicleKeyPrompt {
            key: key(VehicleRole::Down),
            label: tr(d),
        });
    }
    prompts.push(VehicleKeyPrompt {
        key: key(VehicleRole::Leave),
        label: tr("desk.dash.leave"),
    });
    prompts
}

/// 从登记表按载具种类生成底部文字仪表盘的按键提示行。
pub(in crate::voxel_app) fn dash_key_line(
    craft: Craft,
    mode: InputPromptMode,
    keys: &KeyBinds,
    pad: &PadBinds,
) -> String {
    craft_key_prompts(craft, mode, keys, pad)
        .into_iter()
        .map(|p| format!("{} {}", p.key.replace('/', " "), p.label))
        .collect::<Vec<_>>()
        .join(" · ")
}

impl Play {
    /// 当前正在驾驶或骑乘的场景；不在载具上返回 `None`。
    pub(in crate::voxel_app) fn current_ride(&self) -> Option<Ride> {
        if let Some(dash) = self.game.vehicle_dash() {
            return Some(ride_for_craft(dash.craft));
        }
        if self.game.driving().is_some() {
            // 方块载具首帧尚未取得仪表快照时，先按地面场景兜底。
            return Some(Ride::Ground);
        }
        let id = self.game.riding()?;
        let kind = self
            .game
            .actor_record(id)
            .and_then(|rec| self.game.actor_kind_table().name(rec.kind));
        Some(kind.map_or(Ride::Ground, ride_for_actor_kind))
    }
}
