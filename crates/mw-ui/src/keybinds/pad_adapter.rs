//! 手柄适配器状态机：输入提示模式自动切换、热插拔断连重置、右摇杆视角与扳机滞回。
//!
//! 纯逻辑、零外部依赖，可跨平台单元测试；桌面端轮询后端只需提供 [`PadState`] 快照。
#![forbid(unsafe_code)]

use super::accessibility::Accessibility;
use super::gamepad::{radial_deadzone, NavDir, PadBinds, PadButton, PadConsoleAction, PadScene};
use super::{key_label, Action, KeyBinds};
mod hysteresis;

/// 全部通用手柄按键的固定顺序，与 [`PadState::buttons`] 一一对应。
pub const ALL_BUTTONS: [PadButton; 16] = [
    PadButton::South,
    PadButton::East,
    PadButton::West,
    PadButton::North,
    PadButton::LeftBumper,
    PadButton::RightBumper,
    PadButton::LeftTrigger,
    PadButton::RightTrigger,
    PadButton::LeftStick,
    PadButton::RightStick,
    PadButton::DpadUp,
    PadButton::DpadDown,
    PadButton::DpadLeft,
    PadButton::DpadRight,
    PadButton::Select,
    PadButton::Start,
];

fn button_index(button: PadButton) -> usize {
    ALL_BUTTONS.iter().position(|&b| b == button).unwrap_or(0)
}

/// 界面按键提示模式，按最近一次有效输入设备自动切换。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputPromptMode {
    /// 键盘与鼠标提示。
    #[default]
    KeyboardMouse,
    /// 手柄通用方位提示（不绑定特定品牌名称）。
    Gamepad,
}

impl InputPromptMode {
    /// 返回动作在当前提示模式下的通用中文显示名。
    pub fn action_label(self, action: Action, keys: &KeyBinds, pad: &PadBinds) -> String {
        match self {
            InputPromptMode::KeyboardMouse => key_label(keys.key(action)),
            InputPromptMode::Gamepad => pad
                .button_of(action)
                .map_or_else(|| crate::i18n::tr("ui.pad.unbound"), |b| b.label()),
        }
    }
}

/// 单帧手柄原始状态快照。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadState {
    /// 当前是否有手柄处于连接状态。
    pub connected: bool,
    /// 16 个通用按键的数字按下状态，顺序同 [`ALL_BUTTONS`]。
    pub buttons: [bool; 16],
    /// 左摇杆原始轴值 `(x, y)`，`x` 向右为正，`y` 向前/上为正。
    pub left_stick: (f32, f32),
    /// 右摇杆原始轴值 `(x, y)`，`x` 向右为正，`y` 向下为正（由 `invert_pad_y` 控制反转）。
    pub right_stick: (f32, f32),
    /// 左扳机模拟量，`0.0..=1.0`。
    pub left_trigger: f32,
    /// 右扳机模拟量，`0.0..=1.0`。
    pub right_trigger: f32,
}

impl PadState {
    /// 读取指定按键的数字按下状态。
    pub fn pressed(&self, button: PadButton) -> bool {
        self.buttons[button_index(button)]
    }

    /// 设置指定按键的数字按下状态。
    pub fn set_button(&mut self, button: PadButton, down: bool) {
        self.buttons[button_index(button)] = down;
    }
}

/// [`PadAdapter::update`] 产出的单帧整形结果。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PadFrame {
    /// 经径向死区处理后的左摇杆移动向量 `(right, forward)`。
    pub move_axis: (f32, f32),
    /// 经径向死区、`invert_pad_y` 与速度缩放后的右摇杆视角增量 `(dx, dy)`。
    pub look_delta: (f32, f32),
    /// 本帧从松开变为按下的按键（含经滞回转换的扳机）。
    pub pressed: Vec<PadButton>,
    /// 本帧从按下变为松开的按键（含经滞回转换的扳机）。
    pub released: Vec<PadButton>,
    /// 本帧保持按下的全部按键（含经滞回转换的扳机）。
    pub held: Vec<PadButton>,
    /// 左右肩键触发的快捷栏步进：`-1` 上一格，`+1` 下一格。
    pub hotbar_step: i32,
    /// 开始键本帧是否刚按下（用于暂停菜单）。
    pub pause_pressed: bool,
    /// 若本帧检测到手柄由连接变为断开，则为 `true`（已重置内部状态）。
    pub disconnected: bool,
}

impl PadFrame {
    /// 查询步行场景绑定的动作在本帧是否刚按下。
    pub fn action_pressed(&self, binds: &PadBinds, action: Action) -> bool {
        self.action_pressed_in(binds, PadScene::Walk, action)
    }

    /// 查询指定场景绑定的动作在本帧是否刚按下。
    pub fn action_pressed_in(&self, binds: &PadBinds, scene: PadScene, action: Action) -> bool {
        binds
            .button_of_in(scene, action)
            .is_some_and(|b| self.pressed.contains(&b))
    }

    /// 查询步行场景绑定的动作在本帧是否处于按住状态。
    pub fn action_held(&self, binds: &PadBinds, action: Action) -> bool {
        self.action_held_in(binds, PadScene::Walk, action)
    }

    /// 查询指定场景绑定的动作在本帧是否处于按住状态。
    pub fn action_held_in(&self, binds: &PadBinds, scene: PadScene, action: Action) -> bool {
        binds
            .button_of_in(scene, action)
            .is_some_and(|b| self.held.contains(&b))
    }

    /// 查询指挥台动作绑定的手柄按键在本帧是否刚按下。
    pub fn console_pressed(&self, binds: &PadBinds, action: PadConsoleAction) -> bool {
        binds
            .console_button(action)
            .is_some_and(|b| self.pressed.contains(&b))
    }

    /// 查询指挥台动作绑定的手柄按键在本帧是否刚松开。
    pub fn console_released(&self, binds: &PadBinds, action: PadConsoleAction) -> bool {
        binds
            .console_button(action)
            .is_some_and(|b| self.released.contains(&b))
    }

    /// 查询指挥台动作绑定的手柄按键在本帧是否处于按住状态。
    pub fn console_held(&self, binds: &PadBinds, action: PadConsoleAction) -> bool {
        binds
            .console_button(action)
            .is_some_and(|b| self.held.contains(&b))
    }

    /// 若本帧十字键刚按下，返回对应的网格导航方向。
    pub fn nav_dir(&self) -> Option<NavDir> {
        self.pressed.iter().find_map(|b| match b {
            PadButton::DpadUp => Some(NavDir::Up),
            PadButton::DpadDown => Some(NavDir::Down),
            PadButton::DpadLeft => Some(NavDir::Left),
            PadButton::DpadRight => Some(NavDir::Right),
            _ => None,
        })
    }
}

/// 默认扳机滞回宽度：按下阈值 `threshold`，松开阈值 `(threshold - hysteresis).max(0.0)`。
const DEFAULT_HYSTERESIS: f32 = 0.08;
/// 默认右摇杆视角旋转速度（逻辑增量 / 秒）。
const DEFAULT_LOOK_SPEED: f32 = 180.0;

fn finite_clamp(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

fn trigger_active(value: f32, prev: bool, threshold: f32, hysteresis: f32) -> bool {
    let v = finite_clamp(value, 0.0, 1.0, 0.0);
    let release = (threshold - hysteresis).max(0.0);
    if prev {
        v > release
    } else {
        v >= threshold
    }
}

/// 设备无关的手柄适配器状态机。
#[derive(Clone, Debug)]
pub struct PadAdapter {
    /// 当前活跃的按键提示模式。
    pub prompt_mode: InputPromptMode,
    scene: PadScene,
    connected: bool,
    prev_buttons: [bool; 16],
    suppressed: [bool; 16],
    triggers: [bool; 2],
    hysteresis: f32,
    look_speed: f32,
}

impl Default for PadAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl PadAdapter {
    /// 创建默认配置的手柄适配器。
    pub fn new() -> Self {
        Self {
            prompt_mode: InputPromptMode::KeyboardMouse,
            scene: PadScene::Walk,
            connected: false,
            prev_buttons: [false; 16],
            suppressed: [false; 16],
            triggers: [false; 2],
            hysteresis: DEFAULT_HYSTERESIS,
            look_speed: DEFAULT_LOOK_SPEED,
        }
    }

    /// 配置扳机滞回宽度（限幅到 `0.0..=0.4`）。
    pub fn with_hysteresis(mut self, hysteresis: f32) -> Self {
        self.hysteresis = finite_clamp(hysteresis, 0.0, 0.4, DEFAULT_HYSTERESIS);
        self
    }

    /// 配置右摇杆满偏转时的视角增量速度（每秒）。
    pub fn with_look_speed(mut self, speed: f32) -> Self {
        self.look_speed = if speed.is_finite() && speed >= 0.0 {
            speed
        } else {
            DEFAULT_LOOK_SPEED
        };
        self
    }

    /// 当前是否有手柄处于连接状态。
    pub fn is_connected(&self) -> bool {
        self.connected
    }
}
