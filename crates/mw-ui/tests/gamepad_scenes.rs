//! 场景手柄集成测试：三场景默认绑定、同键各自触发、跨场景独立改键与旧 JSON 兼容。

use mw_keymap::{Ride, Scene};
use mw_ui::keybinds::gamepad::{PadBinds, PadButton, PadConsoleAction, PadScene};
use mw_ui::Action;

#[test]
fn defaults_match_parent_draft_across_all_scenes() {
    let binds = PadBinds::default_binds();

    // 步行：下键跳、右键潜行、左扳机用、右扳机打、选择键地图。
    assert_eq!(
        binds.button_of_in(PadScene::Walk, Action::Jump),
        Some(PadButton::South)
    );
    assert_eq!(
        binds.button_of_in(PadScene::Walk, Action::Sneak),
        Some(PadButton::East)
    );
    assert_eq!(
        binds.button_of_in(PadScene::Walk, Action::Use),
        Some(PadButton::LeftTrigger)
    );
    assert_eq!(
        binds.button_of_in(PadScene::Walk, Action::Attack),
        Some(PadButton::RightTrigger)
    );
    assert_eq!(
        binds.button_of_in(PadScene::Walk, Action::Map),
        Some(PadButton::Select)
    );
    assert_eq!(
        binds.button_of_in(PadScene::Walk, Action::PickBlock),
        Some(PadButton::RightStick)
    );
    assert_eq!(binds.button_of_in(PadScene::Walk, Action::Dash), None);

    // 飞行：同步行，右摇杆按下冲刺（覆盖步行取方块）。
    assert_eq!(
        binds.button_of_in(PadScene::Flight, Action::Dash),
        Some(PadButton::RightStick)
    );
    assert_eq!(
        binds.action_of_in(PadScene::Flight, PadButton::RightStick),
        Some(Action::Dash)
    );
    assert_eq!(
        binds.button_of_in(PadScene::Flight, Action::PickBlock),
        None
    );
    assert_eq!(
        binds.button_of_in(PadScene::Flight, Action::Jump),
        Some(PadButton::South)
    );

    // 驾驶：下键刹车/上升，左摇杆按下下降，右键下车；不触发步行攻击/使用。
    assert_eq!(
        binds.button_of_in(PadScene::Vehicle, Action::Jump),
        Some(PadButton::South)
    );
    assert_eq!(
        binds.button_of_in(PadScene::Vehicle, Action::Sprint),
        Some(PadButton::LeftStick)
    );
    assert_eq!(
        binds.button_of_in(PadScene::Vehicle, Action::Sneak),
        Some(PadButton::East)
    );
    assert_eq!(binds.button_of_in(PadScene::Vehicle, Action::Attack), None);
    assert_eq!(binds.button_of_in(PadScene::Vehicle, Action::Use), None);
    assert_eq!(
        binds.button_of_in(PadScene::Vehicle, Action::Map),
        Some(PadButton::Select)
    );

    // 指挥台：肩键转视角，下键标记，左键挖，上键填，右键离开。
    assert_eq!(
        binds.console_button(PadConsoleAction::TurnLeft),
        Some(PadButton::LeftBumper)
    );
    assert_eq!(
        binds.console_button(PadConsoleAction::TurnRight),
        Some(PadButton::RightBumper)
    );
    assert_eq!(
        binds.console_button(PadConsoleAction::Select),
        Some(PadButton::South)
    );
    assert_eq!(
        binds.console_button(PadConsoleAction::Dig),
        Some(PadButton::West)
    );
    assert_eq!(
        binds.console_button(PadConsoleAction::Fill),
        Some(PadButton::North)
    );
    assert_eq!(
        binds.console_button(PadConsoleAction::Leave),
        Some(PadButton::East)
    );

    assert_eq!(PadScene::from_scene(&Scene::Play), PadScene::Walk);
    assert_eq!(PadScene::from_scene(&Scene::Flight), PadScene::Flight);
    assert_eq!(
        PadScene::from_scene(&Scene::Vehicle(Ride::Air)),
        PadScene::Vehicle
    );
    assert_eq!(PadScene::from_scene(&Scene::Console), PadScene::Console);
}

#[test]
fn same_button_maps_to_distinct_actions_in_three_scenes_and_rebinds_independently() {
    let mut binds = PadBinds::default_binds();

    assert_eq!(
        binds.action_of_in(PadScene::Walk, PadButton::West),
        Some(Action::SwapHands)
    );
    assert_eq!(
        binds.console_action_of(PadButton::West),
        Some(PadConsoleAction::Dig)
    );
    assert_eq!(
        binds.action_of_in(PadScene::Vehicle, PadButton::South),
        Some(Action::Jump)
    );
    assert_eq!(
        binds.console_action_of(PadButton::South),
        Some(PadConsoleAction::Select)
    );

    // 仅在飞行改 Dash，不影响步行 PickBlock。
    assert_eq!(
        binds.rebind_in(PadScene::Flight, Action::Dash, PadButton::East),
        Some(Action::Sneak)
    );
    assert_eq!(
        binds.button_of_in(PadScene::Flight, Action::Dash),
        Some(PadButton::East)
    );
    assert_eq!(
        binds.button_of_in(PadScene::Flight, Action::Sneak),
        Some(PadButton::RightStick)
    );
    assert_eq!(
        binds.button_of_in(PadScene::Walk, Action::Sneak),
        Some(PadButton::East)
    );
    assert_eq!(
        binds.button_of_in(PadScene::Walk, Action::PickBlock),
        Some(PadButton::RightStick)
    );

    // 仅在驾驶把下车改到北面键，不影响步行背包或指挥台加高；驾驶里北面键优先识别为下车。
    assert_eq!(
        binds.rebind_in(PadScene::Vehicle, Action::Sneak, PadButton::North),
        None
    );
    assert_eq!(
        binds.action_of_in(PadScene::Vehicle, PadButton::North),
        Some(Action::Sneak)
    );
    assert_eq!(
        binds.button_of_in(PadScene::Walk, Action::Inventory),
        Some(PadButton::North)
    );
    assert_eq!(
        binds.console_button(PadConsoleAction::Fill),
        Some(PadButton::North)
    );

    // 仅在指挥台互换 Dig/Fill，其他场景不受影响。
    assert_eq!(
        binds.rebind_console(PadConsoleAction::Dig, PadButton::North),
        Some(PadConsoleAction::Fill)
    );
    assert_eq!(
        binds.console_button(PadConsoleAction::Dig),
        Some(PadButton::North)
    );
    assert_eq!(
        binds.console_button(PadConsoleAction::Fill),
        Some(PadButton::West)
    );

    // 仅重置驾驶场景，指挥台与飞行改动保持不变。
    binds.reset_scene(PadScene::Vehicle);
    assert_eq!(
        binds.button_of_in(PadScene::Vehicle, Action::Sneak),
        Some(PadButton::East)
    );
    assert_eq!(
        binds.console_button(PadConsoleAction::Dig),
        Some(PadButton::North)
    );
    assert_eq!(
        binds.button_of_in(PadScene::Flight, Action::Dash),
        Some(PadButton::East)
    );

    // JSON 往返与旧扁平格式兼容。
    let json = serde_json::to_string(&binds).unwrap();
    let loaded: PadBinds = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded, binds);

    let legacy: PadBinds = serde_json::from_str(r#"{"bindings":{"jump":"East"}}"#).unwrap();
    assert_eq!(
        legacy.button_of_in(PadScene::Walk, Action::Jump),
        Some(PadButton::East)
    );
    assert_eq!(
        legacy.console_button(PadConsoleAction::Dig),
        Some(PadButton::West)
    );
}
