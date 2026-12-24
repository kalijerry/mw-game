//! 手柄按键定义、摇杆径向死区、手柄改键表与界面网格焦点导航。
//!
//! 仅描述设备无关的通用布局与纯逻辑，不依赖窗口库或手柄后端。

use super::{Action, ACTIONS};
use mw_keymap::Scene;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
mod default_binds;
mod scenes;
pub use scenes::{PadConsoleAction, PadScene};

/// 通用手柄按键标识，使用方位与功能命名，不绑定特定品牌。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PadButton {
    /// 南面键（下方主按键）。
    South,
    /// 东面键（右侧主按键）。
    East,
    /// 西面键（左侧主按键）。
    West,
    /// 北面键（上方主按键）。
    North,
    /// 左肩键。
    LeftBumper,
    /// 右肩键。
    RightBumper,
    /// 左扳机。
    LeftTrigger,
    /// 右扳机。
    RightTrigger,
    /// 左摇杆按下。
    LeftStick,
    /// 右摇杆按下。
    RightStick,
    /// 十字键上。
    DpadUp,
    /// 十字键下。
    DpadDown,
    /// 十字键左。
    DpadLeft,
    /// 十字键右。
    DpadRight,
    /// 选择键。
    Select,
    /// 开始键。
    Start,
}

impl PadButton {
    /// 按键的通用本地化显示名。
    pub fn label(self) -> String {
        let key = match self {
            PadButton::South => "key.pad.south",
            PadButton::East => "key.pad.east",
            PadButton::West => "key.pad.west",
            PadButton::North => "key.pad.north",
            PadButton::LeftBumper => "key.pad.left_bumper",
            PadButton::RightBumper => "key.pad.right_bumper",
            PadButton::LeftTrigger => "key.pad.left_trigger",
            PadButton::RightTrigger => "key.pad.right_trigger",
            PadButton::LeftStick => "key.pad.left_stick",
            PadButton::RightStick => "key.pad.right_stick",
            PadButton::DpadUp => "key.pad.dpad_up",
            PadButton::DpadDown => "key.pad.dpad_down",
            PadButton::DpadLeft => "key.pad.dpad_left",
            PadButton::DpadRight => "key.pad.dpad_right",
            PadButton::Select => "key.pad.select",
            PadButton::Start => "key.pad.start",
        };
        crate::i18n::tr(key)
    }
}

/// 对二维摇杆输入施加径向死区，并将 `[deadzone, 1.0]` 平滑重映射到 `[0.0, 1.0]`。
///
/// 非有限值（如 NaN、无穷大）会被视为 `0.0`，输入分量会限幅到 `[-1.0, 1.0]`，
/// 输出向量幅度不超过 `1.0`。
pub fn radial_deadzone(x: f32, y: f32, deadzone: f32) -> (f32, f32) {
    let axis = |v: f32| {
        if v.is_finite() {
            v.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    };
    let (x, y) = (axis(x), axis(y));
    let dz = if deadzone.is_finite() {
        deadzone.clamp(0.0, 0.99)
    } else {
        0.0
    };
    let mag = x.hypot(y);
    if mag <= dz || mag == 0.0 {
        return (0.0, 0.0);
    }
    let factor = ((mag.min(1.0) - dz) / (1.0 - dz)) / mag;
    (x * factor, y * factor)
}

/// 默认手柄绑定：左/右肩键留给快捷栏前后循环，开始键留给暂停菜单。
const DEFAULT_BINDS: [(Action, PadButton); 13] = [
    (Action::Jump, PadButton::South),
    (Action::Sneak, PadButton::East),
    (Action::SwapHands, PadButton::West),
    (Action::Inventory, PadButton::North),
    (Action::Sprint, PadButton::LeftStick),
    (Action::PickBlock, PadButton::RightStick),
    (Action::Use, PadButton::LeftTrigger),
    (Action::Attack, PadButton::RightTrigger),
    (Action::Drop, PadButton::DpadDown),
    (Action::Recipes, PadButton::DpadUp),
    (Action::Chat, PadButton::DpadRight),
    (Action::HideHud, PadButton::DpadLeft),
    (Action::Map, PadButton::Select),
];

/// 飞行场景默认覆盖绑定：其余同步行，右摇杆按下冲刺。
const DEFAULT_FLIGHT_BINDS: [(Action, PadButton); 1] = [(Action::Dash, PadButton::RightStick)];

/// 驾驶场景默认绑定：下键刹车/上升，左摇杆按下下降，右键下车。
const DEFAULT_VEHICLE_BINDS: [(Action, PadButton); 3] = [
    (Action::Jump, PadButton::South),
    (Action::Sprint, PadButton::LeftStick),
    (Action::Sneak, PadButton::East),
];

/// 指挥台场景默认绑定：肩键转视角，下键标记，左键挖，上键填，右键离开。
const DEFAULT_CONSOLE_BINDS: [(PadConsoleAction, PadButton); 6] = [
    (PadConsoleAction::TurnLeft, PadButton::LeftBumper),
    (PadConsoleAction::TurnRight, PadButton::RightBumper),
    (PadConsoleAction::Select, PadButton::South),
    (PadConsoleAction::Dig, PadButton::West),
    (PadConsoleAction::Fill, PadButton::North),
    (PadConsoleAction::Leave, PadButton::East),
];

fn action_id(action: Action) -> String {
    let static_name = match action {
        Action::Forward => "forward",
        Action::Back => "back",
        Action::Left => "left",
        Action::Right => "right",
        Action::Jump => "jump",
        Action::Sneak => "sneak",
        Action::Sprint => "sprint",
        Action::Crawl => "crawl",
        Action::Inventory => "inventory",
        Action::Recipes => "recipes",
        Action::SwapHands => "swap_hands",
        Action::Drop => "drop",
        Action::ToggleMode => "toggle_mode",
        Action::HideHud => "hide_hud",
        Action::DebugInfo => "debug_info",
        Action::ProbePanel => "probe_panel",
        Action::OpenDebugger => "open_debugger",
        Action::LookPanel => "look_panel",
        Action::Slot(n) => return format!("slot_{n}"),
        Action::Chat => "chat",
        Action::Command => "command",
        Action::Map => "map",
        Action::Attack => "attack",
        Action::Use => "use",
        Action::Screenshot => "screenshot",
        Action::PickBlock => "pick_block",
        Action::Fullscreen => "fullscreen",
        Action::CameraView => "camera_view",
        Action::PlayerList => "player_list",
        Action::Interact => "interact",
        Action::Wheel => "wheel",
        Action::Palette => "palette",
        Action::SelectCorner => "select_corner",
        Action::BlueprintCopy => "blueprint_copy",
        Action::BlueprintPaste => "blueprint_paste",
        Action::ApplyRecipe => "apply_recipe",
        Action::Dash => "dash",
        Action::FlySpeed => "fly_speed",
        Action::MapEnlarge => "map_enlarge",
        Action::MapZoomIn => "map_zoom_in",
        Action::MapZoomOut => "map_zoom_out",
        Action::MapInfo => "map_info",
        // 手柄默认表里没有的动作，直接用登记表的名字。
        other => return other.id().trim_start_matches("mw:").to_string(),
    };
    static_name.to_string()
}

/// 手柄按键绑定表，按场景与稳定的动作标识存储，缺省字段反序列化时回落为默认绑定。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PadBinds {
    /// 步行（及通用回落）场景：动作标识到通用手柄按键的映射。
    bindings: BTreeMap<String, PadButton>,
    /// 其他场景（飞行覆盖 / 驾驶 / 指挥台）的独立映射。
    scenes: BTreeMap<PadScene, BTreeMap<String, PadButton>>,
}

impl Default for PadBinds {
    fn default() -> Self {
        Self::default_binds()
    }
}

/// 界面网格导航方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavDir {
    /// 向上移动一行。
    Up,
    /// 向下移动一行。
    Down,
    /// 向左移动一格。
    Left,
    /// 向右移动一格。
    Right,
}

/// 手柄在网格界面中的焦点状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridFocus {
    /// 当前焦点所在格子的下标。
    pub index: usize,
    /// 每行列数。
    pub cols: usize,
    /// 格子总数。
    pub len: usize,
    /// 是否在边界处循环跳转。
    pub wrap: bool,
}
