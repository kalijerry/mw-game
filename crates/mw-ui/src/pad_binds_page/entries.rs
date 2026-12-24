//! 手柄改键页按场景分页的条目定义与读写辅助。

use crate::keybinds::gamepad::{PadBinds, PadButton, PadConsoleAction, PadScene};
use crate::keybinds::{Action, ACTIONS};

/// 手柄改键页里的单个绑定目标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadTarget {
    /// 步行 / 飞行 / 驾驶场景下的通用动作。
    Game(Action),
    /// 指挥台场景下的手柄动作。
    Console(PadConsoleAction),
}

/// 改键页列表行：`(目标, 可选场景专用名称 i18n 键)`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PadRow {
    pub target: PadTarget,
    pub label_override: Option<&'static str>,
}

const fn game(action: Action) -> PadRow {
    PadRow {
        target: PadTarget::Game(action),
        label_override: None,
    }
}

const fn vehicle(action: Action, label_key: &'static str) -> PadRow {
    PadRow {
        target: PadTarget::Game(action),
        label_override: Some(label_key),
    }
}

const fn console(action: PadConsoleAction) -> PadRow {
    PadRow {
        target: PadTarget::Console(action),
        label_override: None,
    }
}

const WALK_ROWS: &[PadRow] = &[
    game(Action::Jump),
    game(Action::Sneak),
    game(Action::Sprint),
    game(Action::Attack),
    game(Action::Use),
    game(Action::PickBlock),
    game(Action::SwapHands),
    game(Action::Drop),
    game(Action::ToggleMode),
    game(Action::Inventory),
    game(Action::Recipes),
    game(Action::Chat),
    game(Action::Command),
    game(Action::Map),
    game(Action::HideHud),
    game(Action::DebugInfo),
    game(Action::Screenshot),
];

const FLIGHT_ROWS: &[PadRow] = &[
    game(Action::Dash),
    game(Action::Jump),
    game(Action::Sneak),
    game(Action::Sprint),
    game(Action::Attack),
    game(Action::Use),
    game(Action::PickBlock),
    game(Action::SwapHands),
    game(Action::Drop),
    game(Action::Inventory),
    game(Action::Map),
];

const VEHICLE_ROWS: &[PadRow] = &[
    vehicle(Action::Jump, "ui.pad.vehicle.brake_up"),
    vehicle(Action::Sprint, "ui.pad.vehicle.down"),
    vehicle(Action::Sneak, "ui.pad.vehicle.leave"),
];

const CONSOLE_ROWS: &[PadRow] = &[
    console(PadConsoleAction::TurnLeft),
    console(PadConsoleAction::TurnRight),
    console(PadConsoleAction::Select),
    console(PadConsoleAction::Dig),
    console(PadConsoleAction::Fill),
    console(PadConsoleAction::Leave),
];

pub(super) fn rows_for(scene: PadScene) -> &'static [PadRow] {
    match scene {
        PadScene::Walk => WALK_ROWS,
        PadScene::Flight => FLIGHT_ROWS,
        PadScene::Vehicle => VEHICLE_ROWS,
        PadScene::Console => CONSOLE_ROWS,
    }
}

pub(super) fn action_name(action: Action) -> String {
    ACTIONS
        .iter()
        .find(|entry| entry.0 == action)
        .map_or_else(String::new, |entry| crate::i18n::tr(entry.1))
}

impl PadRow {
    pub(super) fn label(self) -> String {
        if let Some(key) = self.label_override {
            return crate::i18n::tr(key);
        }
        match self.target {
            PadTarget::Game(a) => action_name(a),
            PadTarget::Console(c) => crate::i18n::tr(c.name_key()),
        }
    }

    pub(super) fn button(self, binds: &PadBinds, scene: PadScene) -> Option<PadButton> {
        match self.target {
            PadTarget::Game(a) => binds.button_of_in(scene, a),
            PadTarget::Console(c) => binds.console_button(c),
        }
    }
}

pub(super) fn rebind_row(
    binds: &mut PadBinds,
    scene: PadScene,
    row: PadRow,
    button: PadButton,
) -> Option<String> {
    let rows = rows_for(scene);
    match row.target {
        PadTarget::Game(action) => binds.rebind_in(scene, action, button).map(|other| {
            rows.iter()
                .find(|r| r.target == PadTarget::Game(other))
                .map_or_else(|| action_name(other), |r| r.label())
        }),
        PadTarget::Console(action) => binds
            .rebind_console(action, button)
            .map(|other| crate::i18n::tr(other.name_key())),
    }
}
