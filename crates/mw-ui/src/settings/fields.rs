//! 玩家设置的字段枚举、档位常量以及滑块 / 开关读写方法。

use super::Settings;
use crate::keybinds::accessibility::HoldMode;

/// 可在设置页中展示与编辑的设置字段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// 视距（区块）。
    RenderDistance,
    /// 细节距离（区块）。
    DetailDistance,
    /// 垂直视野（度）。
    Fov,
    /// 鼠标灵敏度。
    Sensitivity,
    /// 界面缩放（0 为自动）。
    GuiScale,
    /// 总音量。
    Volume,
    /// 垂直同步。
    Vsync,
    /// 帧率上限（0 为不限）。
    FpsCap,
    /// 显示帧率。
    ShowFps,
    /// 准星信息面板。
    LookPanel,
    /// 物品高级提示。
    AdvancedTips,
    /// 开发者探针（重启生效）。
    DevProbe,
    /// 潜行 / 飞行下降的按住或切换模式。
    SneakMode,
    /// 疾跑的按住或切换模式。
    SprintMode,
    /// 反转鼠标垂直视角。
    InvertMouseY,
    /// 反转手柄垂直视角。
    InvertPadY,
    /// 切换式攻击 / 挖掘。
    ToggleAttack,
    /// 切换式使用 / 放置。
    ToggleUse,
    /// 手柄摇杆径向死区。
    StickDeadzone,
    /// 手柄扳机数字触发阈值。
    TriggerThreshold,
}

/// 帧率上限的档位，最后一档 0 表示不限。
pub const FPS_CAPS: [u32; 9] = [30, 60, 90, 120, 144, 165, 240, 360, 0];

/// 设置字段与界面显示标签。
pub const FIELDS: [(Field, &str); 20] = [
    (Field::RenderDistance, "视距"),
    (Field::DetailDistance, "细节距离"),
    (Field::Fov, "视野"),
    (Field::Sensitivity, "鼠标灵敏度"),
    (Field::GuiScale, "界面缩放"),
    (Field::Volume, "总音量"),
    (Field::Vsync, "垂直同步"),
    (Field::FpsCap, "帧率上限"),
    (Field::ShowFps, "显示帧率"),
    (Field::LookPanel, "准星信息面板"),
    (Field::AdvancedTips, "物品高级提示"),
    (Field::DevProbe, "开发者探针（重启生效）"),
    (Field::SneakMode, "潜行模式"),
    (Field::SprintMode, "疾跑模式"),
    (Field::InvertMouseY, "反转鼠标纵向"),
    (Field::InvertPadY, "反转手柄纵向"),
    (Field::ToggleAttack, "切换式攻击 / 挖掘"),
    (Field::ToggleUse, "切换式使用 / 放置"),
    (Field::StickDeadzone, "摇杆死区"),
    (Field::TriggerThreshold, "扳机触发阈值"),
];

fn flip_hold(mode: &mut HoldMode) {
    *mode = match *mode {
        HoldMode::Hold => HoldMode::Toggle,
        HoldMode::Toggle => HoldMode::Hold,
    };
}

fn on_off(v: bool) -> String {
    if v { "开" } else { "关" }.into()
}

fn mode_text(mode: HoldMode) -> String {
    match mode {
        HoldMode::Hold => "按住",
        HoldMode::Toggle => "切换",
    }
    .into()
}

impl Settings {
    /// 字段是否为开关 / 两态切换控件。
    pub fn is_toggle(f: Field) -> bool {
        matches!(
            f,
            Field::Vsync
                | Field::ShowFps
                | Field::LookPanel
                | Field::AdvancedTips
                | Field::DevProbe
                | Field::SneakMode
                | Field::SprintMode
                | Field::InvertMouseY
                | Field::InvertPadY
                | Field::ToggleAttack
                | Field::ToggleUse
        )
    }

    /// 翻转开关或两态切换字段。
    pub fn toggle(&mut self, f: Field) {
        match f {
            Field::Vsync => self.vsync = !self.vsync,
            Field::ShowFps => self.show_fps = !self.show_fps,
            Field::LookPanel => self.look_panel = !self.look_panel,
            Field::AdvancedTips => self.advanced_tips = !self.advanced_tips,
            Field::DevProbe => self.dev_probe = !self.dev_probe,
            Field::SneakMode => flip_hold(&mut self.accessibility.sneak_mode),
            Field::SprintMode => flip_hold(&mut self.accessibility.sprint_mode),
            Field::InvertMouseY => {
                self.accessibility.invert_mouse_y = !self.accessibility.invert_mouse_y
            }
            Field::InvertPadY => self.accessibility.invert_pad_y = !self.accessibility.invert_pad_y,
            Field::ToggleAttack => {
                self.accessibility.toggle_attack = !self.accessibility.toggle_attack
            }
            Field::ToggleUse => self.accessibility.toggle_use = !self.accessibility.toggle_use,
            _ => {}
        }
    }

    /// 滑块位置，0 至 1。开关返回 0 或 1。
    pub fn fraction(&self, f: Field) -> f32 {
        match f {
            Field::RenderDistance => (self.render_distance as f32 - 2.0) / 30.0,
            Field::DetailDistance => (self.detail_distance as f32 - 2.0) / 30.0,
            Field::Fov => (self.fov - 50.0) / 60.0,
            Field::Sensitivity => (self.sensitivity - 0.1) / 2.9,
            Field::GuiScale => self.gui_scale.round().clamp(0.0, 3.0) / 3.0,
            Field::Volume => self.master_volume,
            Field::Vsync => self.vsync as u8 as f32,
            Field::FpsCap => {
                let i = FPS_CAPS
                    .iter()
                    .position(|c| *c == self.fps_cap)
                    .unwrap_or(FPS_CAPS.len() - 1);
                i as f32 / (FPS_CAPS.len() - 1) as f32
            }
            Field::ShowFps => self.show_fps as u8 as f32,
            Field::LookPanel => self.look_panel as u8 as f32,
            Field::AdvancedTips => self.advanced_tips as u8 as f32,
            Field::DevProbe => self.dev_probe as u8 as f32,
            Field::SneakMode => (self.accessibility.sneak_mode == HoldMode::Toggle) as u8 as f32,
            Field::SprintMode => (self.accessibility.sprint_mode == HoldMode::Toggle) as u8 as f32,
            Field::InvertMouseY => self.accessibility.invert_mouse_y as u8 as f32,
            Field::InvertPadY => self.accessibility.invert_pad_y as u8 as f32,
            Field::ToggleAttack => self.accessibility.toggle_attack as u8 as f32,
            Field::ToggleUse => self.accessibility.toggle_use as u8 as f32,
            Field::StickDeadzone => (self.accessibility.stick_deadzone / 0.5).clamp(0.0, 1.0),
            Field::TriggerThreshold => {
                ((self.accessibility.trigger_threshold - 0.1) / 0.85).clamp(0.0, 1.0)
            }
        }
    }

    /// 按 0 至 1 的滑块比例写入数值字段。
    pub fn set_fraction(&mut self, f: Field, t: f32) {
        let t = t.clamp(0.0, 1.0);
        match f {
            Field::RenderDistance => self.render_distance = (2.0 + t * 30.0).round() as u32,
            Field::DetailDistance => self.detail_distance = (2.0 + t * 30.0).round() as u32,
            Field::Fov => self.fov = (50.0 + t * 60.0).round(),
            Field::Sensitivity => self.sensitivity = ((0.1 + t * 2.9) * 20.0).round() / 20.0,
            // 四档：自动、1×、2×、3×。
            Field::GuiScale => self.gui_scale = (t * 3.0).round(),
            Field::Volume => self.master_volume = (t * 20.0).round() / 20.0,
            Field::FpsCap => {
                let i = (t * (FPS_CAPS.len() - 1) as f32).round() as usize;
                self.fps_cap = FPS_CAPS[i];
            }
            Field::StickDeadzone => {
                self.accessibility.stick_deadzone = ((t * 0.5) * 100.0).round() / 100.0;
            }
            Field::TriggerThreshold => {
                self.accessibility.trigger_threshold = ((0.1 + t * 0.85) * 100.0).round() / 100.0;
            }
            Field::Vsync
            | Field::ShowFps
            | Field::LookPanel
            | Field::AdvancedTips
            | Field::DevProbe
            | Field::SneakMode
            | Field::SprintMode
            | Field::InvertMouseY
            | Field::InvertPadY
            | Field::ToggleAttack
            | Field::ToggleUse => {}
        }
    }

    /// 字段当前值的界面显示文本。
    pub fn value_text(&self, f: Field) -> String {
        match f {
            Field::RenderDistance => format!("{} 区块", self.render_distance),
            Field::DetailDistance => format!("{} 区块", self.detail_distance),
            Field::Fov => format!("{}°", self.fov),
            Field::Sensitivity => format!("{:.2}", self.sensitivity),
            Field::GuiScale if self.gui_scale <= 0.0 => "自动".into(),
            Field::GuiScale => format!("{}×", self.gui_scale),
            Field::Volume => format!("{}%", (self.master_volume * 100.0).round()),
            Field::FpsCap => match self.fps_cap {
                0 => "不限".into(),
                n => format!("{n}"),
            },
            Field::Vsync => on_off(self.vsync),
            Field::ShowFps => on_off(self.show_fps),
            Field::LookPanel => on_off(self.look_panel),
            Field::AdvancedTips => on_off(self.advanced_tips),
            Field::DevProbe => on_off(self.dev_probe),
            Field::SneakMode => mode_text(self.accessibility.sneak_mode),
            Field::SprintMode => mode_text(self.accessibility.sprint_mode),
            Field::InvertMouseY => on_off(self.accessibility.invert_mouse_y),
            Field::InvertPadY => on_off(self.accessibility.invert_pad_y),
            Field::ToggleAttack => on_off(self.accessibility.toggle_attack),
            Field::ToggleUse => on_off(self.accessibility.toggle_use),
            Field::StickDeadzone => format!("{:.2}", self.accessibility.stick_deadzone),
            Field::TriggerThreshold => format!("{:.2}", self.accessibility.trigger_threshold),
        }
    }
}
