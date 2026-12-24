//! 俯视指挥台工程工具坞动作分发与只读状态快照（独立于 `command.rs` 以遵守 300 行红线）。
use super::{Command, Play};
use mw_command::Area;
use mw_crew::MAX_LAYERS;
use mw_play::CrewStatusView;
use mw_ui::{key_label, ConsoleAction as Do, KeyBinds, CONSOLE_ACTIONS};

/// 底部工程工具坞可点击交互事件（与键盘快捷键完全等价）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::voxel_app) enum CommandDockAction {
    Order(Do),
    StepLayers(i32),
    ToggleTop,
    Close,
}

/// 工程工具坞与侧边状态卡渲染所需的只读快照。
#[derive(Clone, Debug, Default)]
pub(in crate::voxel_app) struct CommandDockSnapshot {
    pub marks: usize,
    pub area_size: Option<[i32; 2]>,
    pub layers: i32,
    pub cut: Option<i32>,
    pub keeps: bool,
    pub crew: CrewStatusView,
    /// 各动作当前绑定键的显示名，按 [`CONSOLE_ACTIONS`] 的顺序；没绑是空串。
    pub keys: Vec<String>,
}

impl CommandDockSnapshot {
    /// 按钮上的键帽文字。
    pub(super) fn keycap(&self, a: Do) -> &str {
        self.keys.get(a as usize).map_or("", String::as_str)
    }
}

/// 指挥台各动作实际绑定的键名。
pub(super) fn keycaps(binds: &KeyBinds) -> Vec<String> {
    CONSOLE_ACTIONS
        .iter()
        .map(|a| match binds.console_key(a.0) {
            "" => String::new(),
            k => key_label(k),
        })
        .collect()
}

impl Command {
    /// 汇总当前框选尺寸、层数、切面与工程队状态，供工具坞绘制。
    pub(in crate::voxel_app) fn dock_snapshot(
        &self,
        cut: Option<i32>,
        keeps: bool,
        crew: CrewStatusView,
        binds: &KeyBinds,
    ) -> Option<CommandDockSnapshot> {
        let v = self.view.as_ref()?;
        let area_size = match (v.drag, v.hover) {
            (Some(a), Some(b)) => Some(Area::drag([a[0], a[2]], [b[0], b[2]]).size()),
            _ => self.marks.areas().last().map(Area::size),
        };
        Some(CommandDockSnapshot {
            marks: self.marks.areas().len(),
            area_size,
            layers: self.layers(),
            cut,
            keeps,
            crew,
            keys: keycaps(binds),
        })
    }
}

impl Play {
    /// 可选工具坞动作快捷分发。
    pub(in crate::voxel_app) fn finish_dock(&mut self, action: Option<CommandDockAction>) {
        if let Some(a) = action {
            self.command_dock_action(a);
        }
    }

    /// 分发来自底部工程工具坞鼠标点击的操作（与快捷键双通道完全等价）。
    pub(in crate::voxel_app) fn command_dock_action(&mut self, action: CommandDockAction) {
        match action {
            CommandDockAction::Order(key) => self.command_order(key),
            CommandDockAction::StepLayers(delta) => {
                let next = (self.command.extra_layers + delta).clamp(0, MAX_LAYERS - 1);
                self.command.extra_layers = next;
            }
            CommandDockAction::ToggleTop => {
                if let Some(v) = &mut self.command.view {
                    v.rig.toggle_top();
                }
            }
            CommandDockAction::Close => self.close_command(),
        }
    }
}
