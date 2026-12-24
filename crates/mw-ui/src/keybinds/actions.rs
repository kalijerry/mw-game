//! 底座自带动作的清单与默认键。

/// 底座自带、可以改键的动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Forward,
    Back,
    Left,
    Right,
    Jump,
    Sneak,
    Sprint,
    Inventory,
    Recipes,
    SwapHands,
    Drop,
    ToggleMode,
    /// F1：隐藏或显示全部 HUD。
    HideHud,
    /// F3：调试信息。
    DebugInfo,
    /// 打开引擎调试器（另一个窗口），默认 F9。
    OpenDebugger,
    /// F6：开发者探针面板。
    ProbePanel,
    /// F7：准星信息面板。
    LookPanel,
    /// 快捷栏第 n 格，0 至 8。
    Slot(u8),
    /// 打开聊天。
    Chat,
    /// 打开聊天并输入 `/`。
    Command,
    /// 打开全屏地图。
    Map,
    /// 攻击 / 挖掘，默认鼠标左键。
    Attack,
    /// 使用 / 放置，默认鼠标右键。
    Use,
    /// 截图，默认 F2。
    Screenshot,
    /// 选取准星对着的方块或物品，默认鼠标中键。
    PickBlock,
    /// 全屏切换，默认 F11。
    Fullscreen,
    /// 切换视角，默认 F5。
    CameraView,
    /// 按住显示联机玩家列表，默认 Tab。
    PlayerList,
    /// 对准星指着的东西打开交互菜单，默认 R。
    Interact,
    /// 按住弹出轮盘，默认 V。
    Wheel,
    /// 动作搜索，默认 P。
    Palette,
    /// 框选记角（潜行时清除），默认 N。
    SelectCorner,
    /// 把选区记成蓝图，默认 G。
    BlueprintCopy,
    /// 按蓝图放置，默认 H。
    BlueprintPaste,
    /// 把复制的配方套给选区里的机器，默认 J。
    ApplyRecipe,
    /// 飞行时按住朝准星冲刺，默认左 Alt。
    Dash,
    /// 按住弹出飞行速度条，默认 X。
    FlySpeed,
    /// 按住临时放大小地图，默认 Z。
    MapEnlarge,
    /// 小地图看得更近，默认 I。
    MapZoomIn,
    /// 小地图看得更远，默认 O。
    MapZoomOut,
    /// 打开小地图信息栏的设置，默认 Y。
    MapInfo,
}

/// 动作、界面名称的 i18n 键和默认键。
pub const ACTIONS: [(Action, &str, &str); 49] = [
    (Action::Forward, "key.action.forward", "KeyW"),
    (Action::Back, "key.action.back", "KeyS"),
    (Action::Left, "key.action.left", "KeyA"),
    (Action::Right, "key.action.right", "KeyD"),
    (Action::Jump, "key.action.jump", "Space"),
    (Action::Sneak, "key.action.sneak", "ShiftLeft"),
    (Action::Sprint, "key.action.sprint", "ControlLeft"),
    (Action::Inventory, "key.action.inventory", "KeyE"),
    (Action::Recipes, "key.action.recipes", "KeyK"),
    (Action::SwapHands, "key.action.swap_hands", "KeyF"),
    (Action::Drop, "key.action.drop", "KeyQ"),
    (Action::ToggleMode, "key.action.toggle_mode", "KeyC"),
    (Action::HideHud, "key.action.hide_hud", "F1"),
    (Action::DebugInfo, "key.action.debug_info", "F3"),
    (Action::ProbePanel, "key.action.probe_panel", "F6"),
    (Action::OpenDebugger, "key.action.open_debugger", "F9"),
    (Action::LookPanel, "key.action.look_panel", "F7"),
    (Action::Slot(0), "key.action.slot_1", "Digit1"),
    (Action::Slot(1), "key.action.slot_2", "Digit2"),
    (Action::Slot(2), "key.action.slot_3", "Digit3"),
    (Action::Slot(3), "key.action.slot_4", "Digit4"),
    (Action::Slot(4), "key.action.slot_5", "Digit5"),
    (Action::Slot(5), "key.action.slot_6", "Digit6"),
    (Action::Slot(6), "key.action.slot_7", "Digit7"),
    (Action::Slot(7), "key.action.slot_8", "Digit8"),
    (Action::Slot(8), "key.action.slot_9", "Digit9"),
    (Action::Chat, "key.action.chat", "KeyT"),
    (Action::Command, "key.action.command", "Slash"),
    (Action::Map, "key.action.map", "KeyM"),
    (Action::Attack, "key.action.attack", "MouseLeft"),
    (Action::Use, "key.action.use", "MouseRight"),
    (Action::Screenshot, "key.action.screenshot", "F2"),
    (Action::PickBlock, "key.action.pick_block", "MouseMiddle"),
    (Action::Fullscreen, "key.action.fullscreen", "F11"),
    (Action::CameraView, "key.action.camera_view", "F5"),
    (Action::PlayerList, "key.action.player_list", "Tab"),
    (Action::Interact, "key.action.interact", "KeyR"),
    (Action::Wheel, "key.action.wheel", "KeyV"),
    (Action::Palette, "key.action.palette", "KeyP"),
    (Action::SelectCorner, "key.action.select_corner", "KeyN"),
    (Action::BlueprintCopy, "key.action.blueprint_copy", "KeyG"),
    (Action::BlueprintPaste, "key.action.blueprint_paste", "KeyH"),
    (Action::ApplyRecipe, "key.action.apply_recipe", "KeyJ"),
    (Action::Dash, "key.action.dash", "AltLeft"),
    (Action::FlySpeed, "key.action.fly_speed", "KeyX"),
    (Action::MapEnlarge, "key.action.map_enlarge", "KeyZ"),
    (Action::MapZoomIn, "key.action.map_zoom_in", "KeyI"),
    (Action::MapZoomOut, "key.action.map_zoom_out", "KeyO"),
    (Action::MapInfo, "key.action.map_info", "KeyY"),
];
