//! 手柄按键场景与指挥台手柄动作定义（从 `gamepad.rs` 拆出）。

use super::super::console::ConsoleAction;
use mw_keymap::Scene;
use serde::{Deserialize, Serialize};

/// 手柄按键场景：步行、飞行、驾驶与指挥台各自独立的按键语义。
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum PadScene {
    /// 步行（及通用动作回落）。
    #[default]
    Walk,
    /// 飞行或失重漂浮，未覆盖的动作沿用步行绑定。
    Flight,
    /// 驾驶载具或骑乘（地面 / 水上 / 空中）。
    Vehicle,
    /// 坐进指挥台俯视施工。
    Console,
}

impl PadScene {
    /// 全部手柄场景 Tab 的固定顺序。
    pub const ALL: [PadScene; 4] = [
        PadScene::Walk,
        PadScene::Flight,
        PadScene::Vehicle,
        PadScene::Console,
    ];

    /// 从通用按键场景映射到对应手柄场景。
    pub fn from_scene(scene: &Scene) -> Self {
        match scene {
            Scene::Flight => Self::Flight,
            Scene::Vehicle(_) => Self::Vehicle,
            Scene::Console => Self::Console,
            _ => Self::Walk,
        }
    }

    /// 场景分页签的 i18n 键。
    pub fn label_key(self) -> &'static str {
        match self {
            PadScene::Walk => "key.scene.play",
            PadScene::Flight => "key.scene.flight",
            PadScene::Vehicle => "key.scene.vehicle",
            PadScene::Console => "key.scene.console",
        }
    }
}

/// 指挥台场景下的手柄动作（`Leave` 对应键盘写死的 Esc）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PadConsoleAction {
    /// 视角左转。
    TurnLeft,
    /// 视角右转。
    TurnRight,
    /// 标记 / 按住拖框。
    Select,
    /// 下挖。
    Dig,
    /// 加高。
    Fill,
    /// 离开指挥台。
    Leave,
}

impl PadConsoleAction {
    /// 全部指挥台手柄动作的固定顺序。
    pub const ALL: [PadConsoleAction; 6] = [
        Self::TurnLeft,
        Self::TurnRight,
        Self::Select,
        Self::Dig,
        Self::Fill,
        Self::Leave,
    ];

    /// 持久化用的稳定标识。
    pub fn id(self) -> &'static str {
        match self {
            Self::TurnLeft => "console_turn_left",
            Self::TurnRight => "console_turn_right",
            Self::Select => "console_select",
            Self::Dig => "console_dig",
            Self::Fill => "console_fill",
            Self::Leave => "console_leave",
        }
    }

    /// 界面显示名的 i18n 键。
    pub fn name_key(self) -> &'static str {
        match self {
            Self::TurnLeft => "key.action.console_turn_left",
            Self::TurnRight => "key.action.console_turn_right",
            Self::Select => "key.action.console_select",
            Self::Dig => "key.action.console_dig",
            Self::Fill => "key.action.console_fill",
            Self::Leave => "ui.pad.console.leave",
        }
    }

    /// 对应的指挥台通用动作；`Leave` 返回 `None`。
    pub fn to_console(self) -> Option<ConsoleAction> {
        match self {
            Self::TurnLeft => Some(ConsoleAction::TurnLeft),
            Self::TurnRight => Some(ConsoleAction::TurnRight),
            Self::Select => Some(ConsoleAction::Select),
            Self::Dig => Some(ConsoleAction::Dig),
            Self::Fill => Some(ConsoleAction::Fill),
            Self::Leave => None,
        }
    }
}
